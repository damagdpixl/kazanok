package space.nazarii.kazanok.data

import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject

/** F25a: no duplicate check, but adding a dish already on the day warns the user. */
fun isDuplicateDish(day: Planned?, slug: String): Boolean = day?.slugs?.contains(slug) == true

/** Adds [slug] to the day while keeping the day's portions and revision intact. */
fun planAddDay(day: Planned?, date: String, slug: String): Planned {
    val slugs = (day?.slugs ?: emptyList()) + slug
    return Planned(
        date = date,
        slug = slugs.first(),
        portions = day?.portions ?: 1.0,
        rev = day?.rev ?: 0L,
        slugs = slugs,
    )
}

/** The sync op payload for adding one dish; portions mirror the local row, never 1.0 blindly. */
fun planAddPayload(day: Planned?, slug: String) = buildJsonObject {
    put("slug", JsonPrimitive(slug))
    put("portions", JsonPrimitive(day?.portions ?: 1.0))
}

/** The plan add op Plan.add queues: one op per dish so offline multi-dish adds all reach the server. */
fun planAddOp(day: Planned?, key: String, slug: String): Op = Op(
    opId = uuid7(),
    entity = "plan",
    key = key,
    baseRev = day?.rev ?: 0L,
    payload = planAddPayload(day, slug),
    createdAt = System.currentTimeMillis(),
)

/** LazyColumn key: the uuid7 cid is unique even when two rows share a name. */
fun shopRowKey(row: ShopRow): String = row.cid
