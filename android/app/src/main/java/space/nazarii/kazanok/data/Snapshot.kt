package space.nazarii.kazanok.data

import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.decodeFromString
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.jsonObject

/** The document POST /api/snapshot stores and GET /api/snapshot/latest returns. */
@Serializable
private data class SnapshotDoc(val plan: List<Planned>, val shopping: List<ShopRow>)

/** Body for the backup button: the same `plan`/`shopping` arrays restore() reads back. */
fun snapshotPayload(plan: List<Planned>, shopping: List<ShopRow>): String =
    StoreJson.encodeToString(SnapshotDoc(plan, shopping))

/** Pre-1.2 rows had no `slugs`; a restored row must still render its one dish. */
fun normalizeRestoredPlan(rows: List<Planned>): List<Planned> = rows.map { row ->
    if (row.slugs.isEmpty() && row.slug.isNotBlank()) row.copy(slugs = listOf(row.slug)) else row
}

/**
 * Applies a snapshot payload and reconciles sync state: the stale queue and cursor belong to the
 * state that was just replaced, so they are reset and the next drain re-bootstraps from the
 * restored rows. Returns how many rows were applied; throws on an unknown shape.
 */
fun applySnapshot(store: LocalStore, body: String): Int {
    val doc = StoreJson.parseToJsonElement(body).jsonObject
    var applied = 0
    (doc["plan"] as? JsonArray)?.let { array ->
        val rows = StoreJson.decodeFromJsonElement(ListSerializer(Planned.serializer()), array)
        store.setPlan(normalizeRestoredPlan(rows))
        applied += rows.size
    }
    (doc["shopping"] as? JsonArray)?.let { array ->
        val rows = StoreJson.decodeFromJsonElement(ListSerializer(ShopRow.serializer()), array)
        store.setShopping(rows)
        applied += rows.size
    }
    if (applied > 0) {
        store.setOps(emptyList())
        store.setLastRev(0)
    }
    return applied
}
