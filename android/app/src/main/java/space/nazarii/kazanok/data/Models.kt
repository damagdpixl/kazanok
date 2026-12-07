package space.nazarii.kazanok.data

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject

/** One JSON reading, shared by the API decoder and the local document. */
val StoreJson = Json {
    ignoreUnknownKeys = true
    encodeDefaults = true
}

/** A planned day: the server stores one dish per (user, day). [rev] is the server revision last seen. */
@Serializable
data class Planned(
    val date: String,
    val slug: String,
    val portions: Double = 1.0,
    val rev: Long = 0,
    /** 1.2: several dishes per day; [slug] is the first one. */
    val slugs: List<String> = emptyList(),
)

/**
 * One queued write in the single op log. [key] is the plan day or the shopping `cid`; [baseRev] is
 * the revision the row had when the edit was made, so the server can refuse a stale overwrite.
 */
@Serializable
data class Op(
    val opId: String,
    val entity: String,
    val key: String,
    val baseRev: Long = 0,
    val deleted: Boolean = false,
    val payload: JsonObject = JsonObject(emptyMap()),
    val createdAt: Long = 0,
)

/** Shopping row as GET /api/shopping returns it; [id] 0 means "not on the server yet". */
@Serializable
data class ShopRow(
    val id: Long = 0,
    val name: String,
    val qty: Double? = null,
    val unit: String = "",
    val category: String = "Інше",
    val source: String = "вручну",
    val done: Boolean = false,
    val cid: String = "",
    val rev: Long = 0,
)

@Serializable
data class ReceiptItem(
    val name: String = "",
    val qty: Double? = null,
    val price: Double? = null,
    val category: String? = null,
    /** 1.2 P3: OCR confidence of this line; below 0.6 the UI flags it. */
    val confidence: Double = 1.0,
)

@Serializable
data class Receipt(
    val id: Long = 0,
    val store: String? = null,
    val day: String? = null,
    val total: Double? = null,
    /** 1.2 P4: PLN only — the receipt total is the single price source. */
    val currency: String = "PLN",
    val engine: String? = null,
    @SerialName("created_at") val createdAt: String? = null,
    val items: List<ReceiptItem> = emptyList(),
)

@Serializable
data class Slice(val name: String = "", val value: Double = 0.0)

@Serializable
data class MonthStats(
    val month: String = "",
    val total: Double = 0.0,
    @SerialName("by_category") val byCategory: List<Slice> = emptyList(),
    @SerialName("by_store") val byStore: List<Slice> = emptyList(),
)
