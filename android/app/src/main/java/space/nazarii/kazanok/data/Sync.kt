package space.nazarii.kazanok.data

import android.content.Context
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.doubleOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull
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

    private val drainLock = Mutex()

    /** Serializes drains so two screens on cold start cannot push/commit the same ops twice. */
    internal suspend fun <T> serialized(block: suspend () -> T): T = drainLock.withLock { block() }

    /** Push everything queued, then pull everything new. Returns the first error, or null. */
    suspend fun drain(store: LocalStore, token: String, onConflict: (String) -> Unit = {}): String? =
        serialized {
            withContext(Dispatchers.IO) {
                drainLoop(
                    store = store,
                    onConflict = onConflict,
                    push = { ops ->
                        val array = JSONArray()
                        ops.forEach { array.put(opJson(it)) }
                        Api.syncPush(token, array)
                    },
                    pull = { since -> Api.syncPull(token, since) },
                )
            }
        }

    /**
     * Drain with injectable transport: [push] sends one batch of ops and returns the JSON body of
     * `/api/sync/push`, [pull] returns one page of `/api/sync/pull`. The JSON parsing here is
     * kotlinx-only so the whole push/pull/merge flow can be driven from a JVM test.
     */
    internal fun drainLoop(
        store: LocalStore,
        onConflict: (String) -> Unit,
        push: (List<Op>) -> String,
        pull: (Long) -> String,
    ): String? {
        // First sync after the 1.0 upgrade: the phone's rows are the ones the owner has
        // been using, so they are pushed with the server's revision as base and win visibly.
        if (store.lastRev() == 0L && store.ops().isEmpty()) bootstrap(store, pull)
        val error = pushAll(store, onConflict, push) ?: pullAll(store, pull)
        if (error == null) store.setLastSyncAt(System.currentTimeMillis())
        return error
    }

    private fun bootstrap(store: LocalStore, pull: (Long) -> String) {
        val state = bootstrapState { since -> pull(since) } ?: return
        val revs = state.revs
        val newOps = mutableListOf<Op>()

        store.plan().forEach { row ->
            val base = revs["plan|${row.date}"] ?: 0L
            if (base != 0L) store.saveConflict(
                "plan-${row.date}",
                buildJsonObject {
                    put("date", JsonPrimitive(row.date))
                    put("slug", JsonPrimitive(row.slug))
                    put("slugs", JsonArray(row.slugs.map { JsonPrimitive(it) }))
                    put("portions", JsonPrimitive(row.portions))
                },
            )
            // 1.2: a multi-dish day is pushed as one add per slug so no dish is dropped.
            newOps += bootstrapPlanOps(row, base)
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
            newOps += Op(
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
            )
        }
        // setOps, not enqueue: one day's multi-dish bootstrap is several ops on the same key.
        store.setOps(newOps)
        // a fresh install must also take the server's rows, not only its revisions
        merge(store, state.rows)
        store.setLastRev(state.rev)
    }

    private fun pushAll(store: LocalStore, onConflict: (String) -> Unit, push: (List<Op>) -> String): String? {
        while (true) {
            val ops = store.ops()
            if (ops.isEmpty()) return null
            // At most one op per row per batch: the server applies a batch sequentially, so the
            // next op for the same row only gets a valid baseRev from this op's result rev.
            val batch = batchFor(ops)
            val body = runCatching { push(batch) }.getOrElse { return it.message ?: "sync push failed" }
            val results = runCatching {
                StoreJson.parseToJsonElement(body).jsonObject["results"] as? JsonArray
            }.getOrNull() ?: return "sync: response has no results"
            if (results.size != batch.size) {
                return "sync: ${results.size} results for ${batch.size} ops"
            }
            for (i in results.indices) {
                val op = batch[i]
                val res = results[i].jsonObject
                val status = res.str("status")
                val data = res["data"] as? JsonObject
                val rev = res["rev"]?.jsonPrimitive?.longOrNull ?: 0L
                when (status) {
                    "applied" -> applyServer(store, op, data, rev)
                    "conflict" -> {
                        store.saveConflict(conflictLabel(op), op.payload)
                        applyServer(store, op, data, rev)
                        onConflict(conflictLabel(op))
                    }
                    else -> return "sync: unknown status $status"
                }
            }
        }
    }

    /** One op per entity+key, in queue order, capped at [MAX_OPS]. */
    private fun batchFor(ops: List<Op>): List<Op> {
        val seen = HashSet<String>()
        val out = ArrayList<Op>(minOf(ops.size, MAX_OPS))
        for (op in ops) {
            if (out.size >= MAX_OPS) break
            if (seen.add("${op.entity}|${op.key}")) out += op
        }
        return out
    }

    private fun pullAll(store: LocalStore, pull: (Long) -> String): String? {
        var since = store.lastRev()
        while (true) {
            val body = runCatching { pull(since) }
                .getOrElse { return it.message ?: "sync pull failed" }
            val obj = runCatching { StoreJson.parseToJsonElement(body).jsonObject }.getOrNull()
                ?: return "sync: pull is not JSON"
            val rows = (obj["rows"] as? JsonArray)?.mapNotNull { it as? JsonObject } ?: emptyList()
            val rev = obj["rev"]?.jsonPrimitive?.longOrNull ?: since
            merge(store, rows)
            store.setLastRev(rev)
            // An empty page still advances the cursor; `more` only keeps the loop alive.
            val more = obj["more"]?.jsonPrimitive?.booleanOrNull ?: false
            if (rows.isEmpty() || !more) return null
            since = rev
        }
    }

    /** A queued op for the key means the server has not seen this edit yet: it decides, not the pull. */
    private fun merge(store: LocalStore, rows: List<JsonObject>) {
        val pending = store.ops()
        val plan = store.plan().toMutableList()
        val shopping = store.shopping().toMutableList()
        var touched = false
        for (row in rows) {
            val entity = row.str("entity")
            val key = row.str("key")
            if (pending.any { it.entity == entity && it.key == key }) continue
            val rev = row["rev"]?.jsonPrimitive?.longOrNull ?: 0L
            val data = row["data"] as? JsonObject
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
     * Any other op still queued for the same row is re-based on [rev], so a batch that adds two
     * dishes to one day is applied one op at a time instead of self-conflicting.
     */
    private fun applyServer(store: LocalStore, op: Op, data: JsonObject?, rev: Long) {
        val plan = store.plan().filterNot { it.date == op.key }.toMutableList()
        val shopping = store.shopping().filterNot { it.cid == op.key }.toMutableList()
        when (op.entity) {
            "plan" -> if (data != null) plan.add(planFrom(data, op.key, rev))
            "shopping" -> if (data != null) shopping.add(shopFrom(data, op.key, rev))
        }
        store.commitServer(op.opId, plan, shopping, op.entity, op.key, rev)
    }

    /** 1.2: a day holds several dishes; [Planned.slugs] must survive every write. */
    private fun planFrom(data: JsonObject, key: String, rev: Long): Planned {
        val slugs = data["slugs"] as? JsonArray
        val list = slugs?.mapNotNull { (it as? JsonPrimitive)?.contentOrNull } ?: emptyList()
        return Planned(
            date = key,
            slug = data.str("slug"),
            portions = data["portions"]?.jsonPrimitive?.doubleOrNull ?: 1.0,
            rev = rev,
            slugs = if (list.isNotEmpty()) list else listOf(data.str("slug")),
        )
    }

    private fun shopFrom(data: JsonObject, cid: String, rev: Long) = ShopRow(
        name = data.str("name"),
        qty = data["qty"]?.takeIf { it !is JsonNull }?.jsonPrimitive?.doubleOrNull,
        unit = data.str("unit"),
        category = data.str("category").ifEmpty { "Інше" },
        source = data.str("source").ifEmpty { "вручну" },
        done = data["done"]?.jsonPrimitive?.booleanOrNull ?: false,
        cid = cid,
        rev = rev,
    )

    private fun JsonObject.str(name: String): String = this[name]?.jsonPrimitive?.contentOrNull.orEmpty()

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

/** One bootstrap pull: per-row server revisions, all rows, and the final cursor. */
internal data class BootstrapPull(val revs: Map<String, Long>, val rows: List<JsonObject>, val rev: Long)

/**
 * Pages through `/api/sync/pull` until `more` is false, accumulating every row and revision.
 * Returns null on a failed or malformed page. Capped so a stuck `more` cannot loop forever.
 */
internal fun bootstrapState(pull: (since: Long) -> String): BootstrapPull? {
    val revs = HashMap<String, Long>()
    val all = mutableListOf<JsonObject>()
    var since = 0L
    var lastRev = 0L
    var pages = 0
    while (pages < 100) {
        val body = runCatching { pull(since) }.getOrNull() ?: return null
        val obj = runCatching { StoreJson.parseToJsonElement(body).jsonObject }.getOrNull() ?: return null
        val rows = (obj["rows"] as? JsonArray) ?: JsonArray(emptyList())
        rows.forEach { element ->
            val row = element.jsonObject
            val entity = row["entity"]?.jsonPrimitive?.contentOrNull.orEmpty()
            val key = row["key"]?.jsonPrimitive?.contentOrNull.orEmpty()
            revs["$entity|$key"] = row["rev"]?.jsonPrimitive?.longOrNull ?: 0L
            all += row
        }
        val rev = obj["rev"]?.jsonPrimitive?.longOrNull ?: since
        lastRev = rev
        val more = obj["more"]?.jsonPrimitive?.booleanOrNull ?: false
        if (rows.isEmpty() || !more) return BootstrapPull(revs, all, lastRev)
        since = rev
        pages++
    }
    return BootstrapPull(revs, all, lastRev)
}

/**
 * One plan add op per dish of the day, all sharing [baseRev]; a legacy row falls back to [Planned.slug].
 * The server appends one slug per op, so pushAll sends these one at a time and re-bases each
 * following op on the previous result's revision.
 */
internal fun bootstrapPlanOps(row: Planned, baseRev: Long): List<Op> {
    val slugs = (if (row.slugs.isEmpty()) listOf(row.slug) else row.slugs).filter { it.isNotBlank() }
    return slugs.map { slug ->
        Op(
            opId = uuid7(),
            entity = "plan",
            key = row.date,
            baseRev = baseRev,
            payload = buildJsonObject {
                put("slug", JsonPrimitive(slug))
                put("portions", JsonPrimitive(row.portions))
            },
            createdAt = System.currentTimeMillis(),
        )
    }
}

/** Keeps a receipt photo on disk until a token can send it; false when it could not be written. */
fun queueReceipt(store: LocalStore, bytes: ByteArray): Boolean = runCatching {
    val dir = File(store.dir, "receipts").apply { mkdirs() }
    val name = receiptQueueName()
    File(dir, name).writeBytes(bytes)
    store.setReceiptQueue(store.receiptQueue() + name)
    true
}.getOrDefault(false)

/** Collision-free queue name: two photos in the same millisecond must not overwrite one file. */
internal fun receiptQueueName(): String = "q-${uuid7()}.jpg"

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