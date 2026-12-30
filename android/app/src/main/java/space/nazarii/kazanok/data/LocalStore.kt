package space.nazarii.kazanok.data

import android.content.Context
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.setValue
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.decodeFromString
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.encodeToJsonElement
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull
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
class LocalStore private constructor(file: File) {

    constructor(context: Context) : this(File(context.filesDir, "user.json"))

    private val file = file
    private val lock = Any()
    private var cache: Map<String, JsonElement>? = null

    companion object {
        /** A store in an arbitrary directory, for JVM tests away from Android's Context. */
        fun forDir(dir: File): LocalStore = LocalStore(File(dir, "user.json"))
    }

    /** Bumped on every write; screens re-read the plain getters off this. */
    var rev by mutableIntStateOf(0)
        private set

    val dir: File get() = file.parentFile!!

    /** "auto", "light" or "dark"; unknown values fall back to auto. */
    fun theme(): String = read()["theme"]?.jsonPrimitive?.contentOrNull ?: "auto"

    fun setTheme(mode: String) = put("theme", mode)

    fun plan(): List<Planned> = get("plan", emptyList())
    fun setPlan(rows: List<Planned>) = put("plan", rows)

    fun shopping(): List<ShopRow> = get("shopping", emptyList())
    fun setShopping(rows: List<ShopRow>) = put("shopping", rows)

    /** The one op log: plan and shopping writes waiting for the server, one op per key. */
    fun ops(): List<Op> = get("ops", emptyList())
    fun setOps(ops: List<Op>) = put("ops", ops)

    /** Server revision the client has already consumed; 0 means "never synced". */
    fun lastRev(): Long = read()["lastRev"]?.jsonPrimitive?.longOrNull ?: 0L
    fun setLastRev(rev: Long) = put("lastRev", rev)

    /** Wall-clock time of the last successful drain; 0 means "never synced". */
    fun lastSyncAt(): Long = read()["lastSyncAt"]?.jsonPrimitive?.longOrNull ?: 0L
    fun setLastSyncAt(ms: Long) = put("lastSyncAt", ms)

    /** Account the local document belongs to; a different id means the document must be wiped. */
    fun accountId(): Long = read()["accountId"]?.jsonPrimitive?.longOrNull ?: 0L
    fun setAccountId(id: Long) = put("accountId", id)

    /**
     * Appends an op. A shopping row is one value, so a queued op for the same entity+key is
     * replaced. Plan ops are per dish (the server appends one slug per op), so two different
     * dishes added to one day offline must both stay queued; only the same dish action is
     * collapsed, and the older [Op.baseRev] survives so the batch is never rejected piecemeal.
     */
    fun enqueue(op: Op) {
        val current = ops()
        if (op.entity != "plan") {
            setOps(current.filterNot { it.entity == op.entity && it.key == op.key } + op)
            return
        }
        val slug = op.payload.slug()
        val sameAction = current.filter {
            it.entity == "plan" && it.key == op.key &&
                it.deleted == op.deleted && it.payload.slug() == slug
        }
        val baseRev = sameAction.minOfOrNull { it.baseRev } ?: op.baseRev
        setOps(current.filterNot { it in sameAction } + op.copy(baseRev = baseRev))
    }

    fun dropOp(opId: String) = setOps(ops().filterNot { it.opId == opId })

    /**
     * Applies the server's row and drops the op in **one** document write: a process kill between
     * the two would leave the op queued and repeat the same conflict toast on every drain.
     */
    fun commitServer(
        opId: String,
        plan: List<Planned>,
        shopping: List<ShopRow>,
        rebaseEntity: String? = null,
        rebaseKey: String? = null,
        rebaseRev: Long = 0L,
    ) = update { doc ->
        doc["plan"] = StoreJson.encodeToJsonElement(plan)
        doc["shopping"] = StoreJson.encodeToJsonElement(shopping)
        val ops = decodeOps(doc["ops"]).filterNot { it.opId == opId }.map { op ->
            // Another op for the same row is still queued: it was written against the pre-result
            // revision, so give it the revision the server just returned.
            if (rebaseEntity != null && op.entity == rebaseEntity && op.key == rebaseKey) {
                op.copy(baseRev = maxOf(op.baseRev, rebaseRev))
            } else op
        }
        doc["ops"] = StoreJson.encodeToJsonElement(ops)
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
        doc.keys.filter { it != "theme" && it != "lang" }.forEach { doc.remove(it) }
    }

    fun receipts(month: String): List<Receipt> = get("receipts:$month", emptyList())
    fun setReceipts(month: String, rows: List<Receipt>) = put("receipts:$month", rows)

    fun stats(month: String): MonthStats? {
        val text = elementText(read()["stats:$month"]) ?: return null
        return runCatching { StoreJson.decodeFromString<MonthStats>(text) }.getOrNull()
    }

    fun setStats(month: String, stats: MonthStats) = put("stats:$month", stats)

    fun receiptQueue(): List<String> = get("receiptQueue", emptyList())
    fun setReceiptQueue(names: List<String>) = put("receiptQueue", names)

    /** 1.0.0 kept the token in this document; move it to the Keystore once. */
    fun takeLegacyAccount(): Account? {
        val raw = synchronized(lock) { read()["account"] as? JsonObject } ?: return null
        val email = raw["email"]?.jsonPrimitive?.contentOrNull.orEmpty()
        val token = raw["token"]?.jsonPrimitive?.contentOrNull.orEmpty()
        val account = Account(email, token).takeIf { it.token.isNotBlank() }
        update { it.remove("account") }
        return account
    }

    private inline fun <reified T> get(key: String, fallback: T): T {
        val text = elementText(read()[key]) ?: return fallback
        return runCatching { StoreJson.decodeFromString<T>(text) }.getOrDefault(fallback)
    }

    private inline fun <reified T> put(key: String, value: T) =
        update { doc -> doc[key] = StoreJson.encodeToJsonElement(value) }

    /** Lists/objects are JSON elements; a 1.2.5 document stored the same value as a JSON string. */
    private fun elementText(element: JsonElement?): String? = when {
        element == null -> null
        element is JsonPrimitive && element.isString -> element.content
        else -> element.toString()
    }

    private fun decodeOps(element: JsonElement?): List<Op> {
        if (element == null) return emptyList()
        return runCatching {
            if (element is JsonPrimitive && element.isString) {
                StoreJson.decodeFromString<List<Op>>(element.content)
            } else {
                StoreJson.decodeFromJsonElement(ListSerializer(Op.serializer()), element)
            }
        }.getOrDefault(emptyList())
    }

    private fun JsonObject.slug(): String = this["slug"]?.jsonPrimitive?.contentOrNull.orEmpty()

    /** Numbers must stay JSON numbers: the reified overload would store them as strings. */
    private fun put(key: String, value: Number) = update { it[key] = JsonPrimitive(value) }

    private fun put(key: String, value: String?) = update { doc ->
        if (value == null) doc.remove(key) else doc[key] = JsonPrimitive(value)
    }

    private fun read(): Map<String, JsonElement> = synchronized(lock) {
        cache ?: runCatching { StoreJson.parseToJsonElement(file.readText()).jsonObject }
            .getOrElse { JsonObject(emptyMap()) }
            .also { cache = it }
    }

    private fun update(block: (MutableMap<String, JsonElement>) -> Unit) = synchronized(lock) {
        val next = read().toMutableMap()
        block(next)
        val frozen = JsonObject(next.toMap())
        val tmp = File(file.parentFile, "${file.name}.tmp")
        FileOutputStream(tmp).use { out ->
            out.write(frozen.toString().toByteArray())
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
        cache = frozen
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
