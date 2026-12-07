package space.nazarii.kazanok.data

import android.content.Context
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.setValue
import kotlinx.serialization.decodeFromString
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.JsonObject
import org.json.JSONObject
import java.io.File
import java.io.FileOutputStream
import java.nio.file.Files
import java.nio.file.StandardCopyOption

/** The one signed-in identity; the token is a bare bearer issued by /api/auth/login. */
data class Account(val email: String, val token: String, val id: Long = 0)

/**
 * User data: one JSON document in files/user.json.
 * Writes go to a temp file, are fsynced, then renamed over the old file, so a kill mid-write
 * leaves either the previous document or the new one — never a truncated one.
 * The token is not here: it lives encrypted in [TokenStore].
 */
class LocalStore(context: Context) {

    private val file = File(context.filesDir, "user.json")
    private val lock = Any()
    private var cache: JSONObject? = null

    /** Bumped on every write; screens re-read the plain getters off this. */
    var rev by mutableIntStateOf(0)
        private set

    val dir: File get() = file.parentFile!!

    /** "auto", "light" or "dark"; unknown values fall back to auto. */
    fun theme(): String = read().optString("theme", "auto")

    fun setTheme(mode: String) = put("theme", mode)

    fun plan(): List<Planned> = get("plan", emptyList())
    fun setPlan(rows: List<Planned>) = put("plan", rows)

    fun shopping(): List<ShopRow> = get("shopping", emptyList())
    fun setShopping(rows: List<ShopRow>) = put("shopping", rows)

    /** The one op log: plan and shopping writes waiting for the server, one op per key. */
    fun ops(): List<Op> = get("ops", emptyList())
    fun setOps(ops: List<Op>) = put("ops", ops)

    /** Server revision the client has already consumed; 0 means "never synced". */
    fun lastRev(): Long = read().optLong("lastRev", 0L)
    fun setLastRev(rev: Long) = put("lastRev", rev)

    /** Account the local document belongs to; a different id means the document must be wiped. */
    fun accountId(): Long = read().optLong("accountId", 0L)
    fun setAccountId(id: Long) = put("accountId", id)

    /**
     * Appends an op, dropping any queued op for the same entity+key and keeping the older
     * [Op.baseRev]: a second tap on one row must not queue a batch the server rejects piecemeal.
     */
    fun enqueue(op: Op) {
        val kept = ops().filterNot { it.entity == op.entity && it.key == op.key }
        setOps(kept + op)
    }

    fun dropOp(opId: String) = setOps(ops().filterNot { it.opId == opId })

    /**
     * Applies the server's row and drops the op in **one** document write: a process kill between
     * the two would leave the op queued and repeat the same conflict toast on every drain.
     */
    fun commitServer(opId: String, plan: List<Planned>, shopping: List<ShopRow>) = update { doc ->
        doc.put("plan", StoreJson.encodeToString(plan))
        doc.put("shopping", StoreJson.encodeToString(shopping))
        val ops = StoreJson.decodeFromString<List<Op>>(doc.optString("ops", "[]"))
        doc.put("ops", StoreJson.encodeToString(ops.filterNot { it.opId == opId }))
    }

    /** Names of the overwritten rows kept on disk, newest first (1.2 P7, J38b). */
    fun conflicts(): List<String> = runCatching {
        File(dir, "conflicts").listFiles()?.sortedByDescending { it.name }?.map { it.name } ?: emptyList()
    }.getOrDefault(emptyList())

    /** Overwritten local row, kept on disk so a conflict toast is recoverable; 5 newest survive. */
    fun saveConflict(label: String, row: JsonObject) {
        runCatching {
            val dir = File(dir, "conflicts").apply { mkdirs() }
            File(dir, "${System.currentTimeMillis()}-$label.json").writeText(row.toString())
            dir.listFiles()?.sortedBy { it.name }?.dropLast(5)?.forEach { it.delete() }
        }
    }

    /**
     * A different account signed in on this phone: the plan, list and queue belong to the previous
     * user and must not be pushed into the new one. Theme and language are device settings and stay.
     */
    fun wipeAccount() = update { doc ->
        val keys = mutableListOf<String>()
        val it = doc.keys()
        while (it.hasNext()) keys.add(it.next())
        keys.forEach { key ->
            if (key != "theme" && key != "lang") doc.remove(key)
        }
    }

    fun receipts(month: String): List<Receipt> = get("receipts:$month", emptyList())
    fun setReceipts(month: String, rows: List<Receipt>) = put("receipts:$month", rows)

    fun stats(month: String): MonthStats? =
        runCatching { StoreJson.decodeFromString<MonthStats>(read().optString("stats:$month")) }.getOrNull()

    fun setStats(month: String, stats: MonthStats) = put("stats:$month", stats)

    fun receiptQueue(): List<String> = get("receiptQueue", emptyList())
    fun setReceiptQueue(names: List<String>) = put("receiptQueue", names)

    /** 1.0.0 kept the token in this document; move it to the Keystore once. */
    fun takeLegacyAccount(): Account? {
        val raw = synchronized(lock) { read().optJSONObject("account") } ?: return null
        val account = Account(raw.optString("email"), raw.optString("token")).takeIf { it.token.isNotBlank() }
        update { it.remove("account") }
        return account
    }

    private inline fun <reified T> get(key: String, fallback: T): T =
        runCatching { StoreJson.decodeFromString<T>(read().optString(key)) }.getOrDefault(fallback)

    private inline fun <reified T> put(key: String, value: T) =
        put(key, StoreJson.encodeToString(value))

    /** Numbers must stay JSON numbers: the reified overload would store them as strings. */
    private fun put(key: String, value: Number) = update { it.put(key, value) }

    private fun put(key: String, value: String?) = update {
        if (value == null) it.remove(key) else it.put(key, value)
    }

    private fun read(): JSONObject = synchronized(lock) {
        cache ?: runCatching { JSONObject(file.readText()) }
            .getOrElse { JSONObject() }
            .also { cache = it }
    }

    private fun update(block: (JSONObject) -> Unit) = synchronized(lock) {
        val next = JSONObject(read().toString())
        block(next)
        val tmp = File(file.parentFile, "${file.name}.tmp")
        FileOutputStream(tmp).use { out ->
            out.write(next.toString().toByteArray())
            out.fd.sync()
        }
        // shortcut: the directory itself is not fsynced (java.io cannot), so a power cut may drop the
        // rename; the old file survives. Upgrade to a WAL/Room-sized store when lists get edited offline.
        Files.move(
            tmp.toPath(),
            file.toPath(),
            StandardCopyOption.REPLACE_EXISTING,
            StandardCopyOption.ATOMIC_MOVE,
        )
        cache = next
        rev++
    }
}

/** Theme override stored locally; "auto" follows the phone. */
enum class ThemeMode {
    Auto, Light, Dark;

    companion object {
        fun from(value: String): ThemeMode = when (value) {
            "light" -> Light
            "dark" -> Dark
            else -> Auto
        }
    }
}
