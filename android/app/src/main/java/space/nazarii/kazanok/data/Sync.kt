package space.nazarii.kazanok.data

import android.content.Context
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.security.SecureRandom

/** Signed-in state, loaded once at cold start; Compose reads it directly. */
object Session {
    var account by mutableStateOf<Account?>(null)
        private set

    val token: String? get() = account?.token

    fun load(context: Context, store: LocalStore) {
        val tokens = TokenStore(context)
        account = tokens.load() ?: store.takeLegacyAccount()?.also { tokens.save(it) }
    }

    fun signIn(context: Context, account: Account) {
        TokenStore(context).save(account)
        this.account = account
    }

    fun signOut(context: Context) {
        TokenStore(context).save(null)
        account = null
    }
}

/**
 * Per-record sync (1.1): one op log, pushed then pulled. The server owns the order — a push carries
 * the revision the row had when it was edited, and a stale one comes back as a conflict instead of
 * overwriting. A pulled row wins over a local one only when that key has no queued op.
 */
object Sync {

    /** The server caps a batch at 50 ops; never send more. */
    const val MAX_OPS = 50

    /** Push everything queued, then pull everything new. Returns the first error, or null. */
    suspend fun drain(store: LocalStore, token: String, onConflict: (String) -> Unit = {}): String? =
        withContext(Dispatchers.IO) {
            // First sync after the 1.0 upgrade: the phone's rows are the ones the owner has been
            // using, so they are pushed with the server's revision as base and win visibly.
            if (store.lastRev() == 0L && store.ops().isEmpty()) bootstrap(store, token)
            pushAll(store, token, onConflict) ?: pullAll(store, token)
        }

    private fun bootstrap(store: LocalStore, token: String) {
        val body = runCatching { Api.syncPull(token, 0, 500) }.getOrNull() ?: return
        val obj = runCatching { JSONObject(body) }.getOrNull() ?: return
        val revs = HashMap<String, Long>()
        val rows = obj.optJSONArray("rows") ?: JSONArray()
        for (i in 0 until rows.length()) {
            val r = rows.getJSONObject(i)
            revs[r.optString("entity") + "|" + r.optString("key")] = r.optLong("rev")
        }

        store.plan().forEach { row ->
            val base = revs["plan|${row.date}"] ?: 0L
            if (base != 0L) store.saveConflict(
                "plan-${row.date}",
                buildJsonObject {
                    put("date", JsonPrimitive(row.date))
                    put("slug", JsonPrimitive(row.slug))
                    put("portions", JsonPrimitive(row.portions))
                },
            )
            store.enqueue(
                Op(
                    opId = uuid7(),
                    entity = "plan",
                    key = row.date,
                    baseRev = base,
                    payload = buildJsonObject {
                        put("slug", JsonPrimitive(row.slug))
                        put("portions", JsonPrimitive(row.portions))
                    },
                    createdAt = System.currentTimeMillis(),
                ),
            )
        }

        var renamed = false
        val list = store.shopping().map { row ->
            if (row.cid.isBlank()) {
                renamed = true
                row.copy(cid = uuid7())
            } else row
        }
        if (renamed) store.setShopping(list)
        list.forEach { row ->
            val base = revs["shopping|${row.cid}"] ?: 0L
            store.enqueue(
                Op(
                    opId = uuid7(),
                    entity = "shopping",
                    key = row.cid,
                    baseRev = base,
                    payload = buildJsonObject {
                        put("name", JsonPrimitive(row.name))
                        row.qty?.let { put("qty", JsonPrimitive(it)) }
                        if (row.unit.isNotBlank()) put("unit", JsonPrimitive(row.unit))
                        put("category", JsonPrimitive(row.category))
                        put("source", JsonPrimitive(row.source))
                        put("done", JsonPrimitive(row.done))
                    },
                    createdAt = System.currentTimeMillis(),
                ),
            )
        }
        // a fresh install must also take the server's rows, not only its revisions
        merge(store, rows)
        store.setLastRev(obj.optLong("rev", 0L))
    }

    private fun pushAll(store: LocalStore, token: String, onConflict: (String) -> Unit): String? {
        while (true) {
            val ops = store.ops()
            if (ops.isEmpty()) return null
            val batch = ops.take(MAX_OPS)
            val body = runCatching {
                Api.syncPush(token, JSONArray(batch.map { opJson(it) }))
            }.getOrElse { return it.message ?: "sync push failed" }
            val results = runCatching { JSONObject(body).optJSONArray("results") }.getOrNull()
                ?: return "sync: response has no results"
            if (results.length() != batch.size) {
                return "sync: ${results.length()} results for ${batch.size} ops"
            }
            for (i in 0 until results.length()) {
                val op = batch[i]
                val res = results.getJSONObject(i)
                when (res.optString("status")) {
                    "applied" -> applyServer(store, op, res.optJSONObject("data"), res.optLong("rev"))
                    "conflict" -> {
                        store.saveConflict(conflictLabel(op), op.payload)
                        applyServer(store, op, res.optJSONObject("data"), res.optLong("rev"))
                        onConflict(conflictLabel(op))
                    }
                    else -> return "sync: unknown status ${res.optString("status")}"
                }
            }
        }
    }

    private fun pullAll(store: LocalStore, token: String): String? {
        var since = store.lastRev()
        while (true) {
            val body = runCatching { Api.syncPull(token, since) }
                .getOrElse { return it.message ?: "sync pull failed" }
            val obj = runCatching { JSONObject(body) }.getOrNull() ?: return "sync: pull is not JSON"
            val rows = obj.optJSONArray("rows") ?: JSONArray()
            val rev = obj.optLong("rev", since)
            merge(store, rows)
            store.setLastRev(rev)
            // An empty page still advances the cursor; `more` only keeps the loop alive.
            if (rows.length() == 0 || !obj.optBoolean("more", false)) return null
            since = rev
        }
    }

    /** A queued op for the key means the server has not seen this edit yet: it decides, not the pull. */
    private fun merge(store: LocalStore, rows: JSONArray) {
        val pending = store.ops()
        val plan = store.plan().toMutableList()
        val shopping = store.shopping().toMutableList()
        var touched = false
        for (i in 0 until rows.length()) {
            val row = rows.getJSONObject(i)
            val entity = row.optString("entity")
            val key = row.optString("key")
            if (pending.any { it.entity == entity && it.key == key }) continue
            val rev = row.optLong("rev")
            val data = row.optJSONObject("data")
            touched = true
            when (entity) {
                "plan" -> {
                    plan.removeAll { it.date == key }
                    if (data != null) plan.add(planFrom(data, key, rev))
                }
                "shopping" -> {
                    shopping.removeAll { it.cid == key }
                    if (data != null) shopping.add(shopFrom(data, key, rev))
                }
            }
        }
        if (touched) {
            store.setPlan(plan)
            store.setShopping(shopping)
        }
    }

    /**
     * Writes the server's row over the local one, drops the op and gives the row the revision just
     * seen — all in one document write (a kill between the writes repeats the conflict forever).
     */
    private fun applyServer(store: LocalStore, op: Op, data: JSONObject?, rev: Long) {
        val plan = store.plan().filterNot { it.date == op.key }.toMutableList()
        val shopping = store.shopping().filterNot { it.cid == op.key }.toMutableList()
        when (op.entity) {
            "plan" -> if (data != null) plan.add(planFrom(data, op.key, rev))
            "shopping" -> if (data != null) shopping.add(shopFrom(data, op.key, rev))
        }
        store.commitServer(op.opId, plan, shopping)
    }

    /** 1.2: a day holds several dishes; [Planned.slugs] must survive every write. */
    private fun planFrom(data: JSONObject, key: String, rev: Long): Planned {
        val slugs = data.optJSONArray("slugs")
        val list = if (slugs == null) emptyList() else (0 until slugs.length()).map { slugs.getString(it) }
        return Planned(
            date = key,
            slug = data.optString("slug"),
            portions = data.optDouble("portions", 1.0),
            rev = rev,
            slugs = if (list.isNotEmpty()) list else listOf(data.optString("slug")),
        )
    }

    private fun shopFrom(data: JSONObject, cid: String, rev: Long) = ShopRow(
        name = data.optString("name"),
        qty = if (data.isNull("qty")) null else data.optDouble("qty"),
        unit = data.optString("unit"),
        category = data.optString("category", "Інше"),
        source = data.optString("source", "вручну"),
        done = data.optBoolean("done", false),
        cid = cid,
        rev = rev,
    )

    /** Uploads queued receipt photos; returns how many got through before the first failure. */
    suspend fun receipts(store: LocalStore, token: String): Int = withContext(Dispatchers.IO) {
        var sent = 0
        while (true) {
            val name = store.receiptQueue().firstOrNull() ?: return@withContext sent
            val file = File(store.dir, "receipts/$name")
            val bytes = runCatching { file.readBytes() }.getOrNull()
            if (bytes == null) {
                store.setReceiptQueue(store.receiptQueue().drop(1))
                continue
            }
            runCatching { Api.receiptUpload(token, bytes, name) }.onFailure { return@withContext sent }
            file.delete()
            store.setReceiptQueue(store.receiptQueue().drop(1))
            sent++
        }
        sent
    }
}

/** Keeps a receipt photo on disk until a token can send it; false when it could not be written. */
fun queueReceipt(store: LocalStore, bytes: ByteArray): Boolean = runCatching {
    val dir = File(store.dir, "receipts").apply { mkdirs() }
    val name = "q-${System.currentTimeMillis()}.jpg"
    File(dir, name).writeBytes(bytes)
    store.setReceiptQueue(store.receiptQueue() + name)
    true
}.getOrDefault(false)

private fun opJson(op: Op): JSONObject = JSONObject().apply {
    put("op_id", op.opId)
    put("entity", op.entity)
    put("key", op.key)
    put("base_rev", op.baseRev)
    put("deleted", op.deleted)
    put("data", JSONObject(op.payload.toString()))
}

private fun conflictLabel(op: Op): String =
    if (op.entity == "plan") "plan-${op.key}" else "shopping-${op.key.take(8)}"

private val random = SecureRandom()

/**
 * UUIDv7 as lowercase hex: a 48-bit millisecond prefix, version 7, then random bits. Sortable by
 * creation time and dependency-free; ~15 lines instead of a library.
 */
fun uuid7(): String {
    val ms = System.currentTimeMillis()
    val b = ByteArray(16)
    for (i in 0..5) b[i] = (ms ushr (8 * (5 - i))).toByte()
    b[6] = 0x70.toByte()
    b[7] = (random.nextInt(64) or 0x80).toByte()
    val tail = ByteArray(8)
    random.nextBytes(tail)
    System.arraycopy(tail, 0, b, 8, 8)
    val hex = b.joinToString("") { "%02x".format(it.toInt() and 0xff) }
    return "${hex.take(8)}-${hex.slice(8..11)}-${hex.slice(12..15)}-${hex.slice(16..19)}-${hex.takeLast(12)}"
}