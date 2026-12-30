package space.nazarii.kazanok

import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.doubleOrNull
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import space.nazarii.kazanok.data.LocalStore
import space.nazarii.kazanok.data.MonthStats
import space.nazarii.kazanok.data.Op
import space.nazarii.kazanok.data.Planned
import space.nazarii.kazanok.data.ShopRow
import space.nazarii.kazanok.data.Slice
import space.nazarii.kazanok.data.Sync
import space.nazarii.kazanok.data.applySnapshot
import space.nazarii.kazanok.data.bootstrapPlanOps
import space.nazarii.kazanok.data.bootstrapState
import space.nazarii.kazanok.data.isDuplicateDish
import space.nazarii.kazanok.data.normalizeRestoredPlan
import space.nazarii.kazanok.data.planAddDay
import space.nazarii.kazanok.data.planAddOp
import space.nazarii.kazanok.data.planAddPayload
import space.nazarii.kazanok.data.queueReceipt
import space.nazarii.kazanok.data.shopRowKey
import space.nazarii.kazanok.data.snapshotPayload
import space.nazarii.kazanok.ui.portionsLabel
import space.nazarii.kazanok.ui.syncStamp
import java.io.File
import java.nio.file.Files
import java.time.LocalDateTime
import java.time.ZoneId
import java.util.Locale
import java.util.concurrent.atomic.AtomicInteger

/** Regression tests for the 2026-12-30 audit fixes (T-003, T-016..T-021, T-045..T-051). */
class AndroidFixesTest {

    private fun tempStore(): Pair<LocalStore, File> {
        val dir = Files.createTempDirectory("kazanok-test").toFile()
        return LocalStore.forDir(dir) to dir
    }

    // T-003: backup must post the real plan/shopping rows, not "{}"
    @Test
    fun `snapshot payload carries plan and shopping arrays`() {
        val (store, dir) = tempStore()
        try {
            store.setPlan(listOf(Planned("2026-12-30", "borsch", 2.0, slugs = listOf("borsch", "soup"))))
            store.setShopping(listOf(ShopRow(name = "Milk", qty = 2.0, cid = "c-1")))
            val payload = snapshotPayload(store.plan(), store.shopping())
            assertNotEquals("{}", payload)
            val doc = Json.parseToJsonElement(payload).jsonObject
            assertEquals(1, doc.getValue("plan").jsonArray.size)
            assertEquals(1, doc.getValue("shopping").jsonArray.size)
            assertEquals("borsch", doc.getValue("plan").jsonArray[0].jsonObject.getValue("slug").jsonPrimitive.content)
        } finally {
            dir.deleteRecursively()
        }
    }

    // T-046: restore keeps multi-dish slugs, normalizes old rows, clears the stale queue and cursor
    @Test
    fun `restore applies snapshot and reconciles sync state`() {
        val (source, dir1) = tempStore()
        val (target, dir2) = tempStore()
        try {
            source.setPlan(listOf(Planned("2026-12-30", "borsch", 2.0, slugs = listOf("borsch", "soup"))))
            source.setShopping(listOf(ShopRow(name = "Milk", cid = "c-1")))
            val payload = snapshotPayload(source.plan(), source.shopping())

            target.setOps(listOf(Op(opId = "stale", entity = "plan", key = "2026-12-31")))
            target.setLastRev(42L)
            assertEquals(2, applySnapshot(target, payload))
            assertEquals(listOf("borsch", "soup"), target.plan().single().slugs)
            assertEquals("Milk", target.shopping().single().name)
            assertTrue("stale queue must be cleared", target.ops().isEmpty())
            assertEquals("cursor must reset for re-bootstrap", 0L, target.lastRev())
        } finally {
            dir1.deleteRecursively()
            dir2.deleteRecursively()
        }
    }

    @Test
    fun `old snapshot row without slugs falls back to its slug`() {
        val (store, dir) = tempStore()
        try {
            val old = """{"plan":[{"date":"2026-01-01","slug":"x","portions":1}],"shopping":[]}"""
            assertEquals(1, applySnapshot(store, old))
            assertEquals(listOf("x"), store.plan().single().slugs)
            assertEquals(listOf("y"), normalizeRestoredPlan(listOf(Planned("2026-01-02", "y"))).single().slugs)
        } finally {
            dir.deleteRecursively()
        }
    }

    // T-047: two queued photos in the same millisecond must not share a filename
    @Test
    fun `queued receipt photos get unique files`() {
        val (store, dir) = tempStore()
        try {
            repeat(40) { queueReceipt(store, byteArrayOf(it.toByte())) }
            val names = store.receiptQueue()
            assertEquals(40, names.size)
            assertEquals(40, names.distinct().size)
            assertEquals(40, File(dir, "receipts").listFiles()?.size)
        } finally {
            dir.deleteRecursively()
        }
    }

    // T-048: duplicate dish on the same day is detected (warning), still allowed
    @Test
    fun `duplicate dish is detected from the day slugs`() {
        val day = Planned("2026-12-30", "borsch", slugs = listOf("borsch", "soup"))
        assertTrue(isDuplicateDish(day, "soup"))
        assertFalse(isDuplicateDish(day, "salad"))
        assertFalse(isDuplicateDish(null, "salad"))
    }

    // T-021: adding a dish must preserve the day's portions and revision
    @Test
    fun `adding a dish keeps the day portions`() {
        val day = Planned("2026-12-30", "borsch", 2.0, rev = 5L, slugs = listOf("borsch"))
        val next = planAddDay(day, "2026-12-30", "soup")
        assertEquals(listOf("borsch", "soup"), next.slugs)
        assertEquals("borsch", next.slug)
        assertEquals(2.0, next.portions, 0.0)
        assertEquals(5L, next.rev)
        val payload = planAddPayload(day, "soup")
        assertEquals("soup", payload.getValue("slug").jsonPrimitive.content)
        assertEquals(2.0, payload.getValue("portions").jsonPrimitive.content.toDouble(), 0.0)
        assertEquals(1.0, planAddDay(null, "2026-12-31", "salad").portions, 0.0)
    }

    // T-019: half-step portions keep their fraction
    @Test
    fun `portions label keeps fractional values`() {
        val previous = Locale.getDefault()
        try {
            Locale.setDefault(Locale.US)
            assertEquals("0.5", portionsLabel(0.5))
            assertEquals("1.5", portionsLabel(1.5))
            assertEquals("2", portionsLabel(2.0))
        } finally {
            Locale.setDefault(previous)
        }
    }

    // T-045: last sync shows a wall-clock timestamp, not the revision cursor
    @Test
    fun `sync stamp is a formatted timestamp`() {
        val ms = LocalDateTime.of(2026, 12, 30, 14, 5)
            .atZone(ZoneId.systemDefault()).toInstant().toEpochMilli()
        assertEquals("30.12.2026 14:05", syncStamp(ms))
        val (store, dir) = tempStore()
        try {
            assertEquals(0L, store.lastSyncAt())
            store.setLastSyncAt(ms)
            assertEquals(ms, store.lastSyncAt())
            store.setLastRev(42L)
            assertEquals("timestamp stays separate from rev", ms, store.lastSyncAt())
        } finally {
            dir.deleteRecursively()
        }
    }

    // Review 2026-12-30 S1: a HEAD-format user.json (lists/objects stored as JSON strings) must
    // still decode, otherwise every installed 1.2.5 device starts empty after the upgrade.
    @Test
    fun `legacy user json document decodes every stored list and stats`() {
        val dir = Files.createTempDirectory("kazanok-legacy").toFile()
        try {
            File(dir, "user.json").writeText(
                """
                {
                  "plan": "[{\"date\":\"2026-12-30\",\"slug\":\"borsch\",\"portions\":2.0,\"rev\":7,\"slugs\":[\"borsch\",\"soup\"]}]",
                  "shopping": "[{\"id\":0,\"name\":\"Milk\",\"qty\":1.5,\"cid\":\"c-1\"}]",
                  "ops": "[{\"opId\":\"legacy-op\",\"entity\":\"plan\",\"key\":\"2026-12-31\",\"baseRev\":3,\"deleted\":false,\"payload\":{\"slug\":\"soup\",\"portions\":1.0},\"createdAt\":123},{\"opId\":\"legacy-op-2\",\"entity\":\"plan\",\"key\":\"2027-01-01\",\"baseRev\":4,\"deleted\":false,\"payload\":{\"slug\":\"salad\",\"portions\":1.0},\"createdAt\":124}]",
                  "receipts:2026-12": "[{\"id\":1,\"store\":\"Shop\",\"total\":12.5}]",
                  "receiptQueue": "[\"q-1.jpg\"]",
                  "stats:2026-12": "{\"month\":\"2026-12\",\"total\":42.0}",
                  "lastRev": 42,
                  "theme": "dark"
                }
                """.trimIndent(),
            )
            val store = LocalStore.forDir(dir)
            assertEquals(listOf("borsch", "soup"), store.plan().single().slugs)
            assertEquals("Milk", store.shopping().single().name)
            assertEquals(listOf("legacy-op", "legacy-op-2"), store.ops().map { it.opId })
            assertEquals(1, store.receipts("2026-12").size)
            assertEquals(listOf("q-1.jpg"), store.receiptQueue())
            assertEquals(42.0, store.stats("2026-12")!!.total, 0.0)
            assertEquals(42L, store.lastRev())
            assertEquals("dark", store.theme())

            // Committing one legacy op must keep the other, not wipe the queue.
            store.commitServer("legacy-op", store.plan(), store.shopping())
            assertEquals(listOf("legacy-op-2"), store.ops().map { it.opId })
        } finally {
            dir.deleteRecursively()
        }
    }

    // Review 2026-12-30 S1: commitServer used jsonPrimitive on the ops JsonArray, swallowed the
    // cast error and wrote an empty queue, deleting every other pending offline edit.
    @Test
    fun `commitServer keeps other queued ops`() {
        val (store, dir) = tempStore()
        try {
            val a = Op(opId = "op-a", entity = "shopping", key = "cid-a", baseRev = 1)
            val b = Op(opId = "op-b", entity = "shopping", key = "cid-b", baseRev = 2)
            store.setOps(listOf(a, b))
            store.commitServer("op-a", emptyList(), listOf(ShopRow(name = "Milk", cid = "cid-a")))
            assertEquals(listOf("op-b"), store.ops().map { it.opId })
        } finally {
            dir.deleteRecursively()
        }
    }

    // Review 2026-12-30 S2: stats written through the reified put are a JsonObject, stats()
    // read only jsonPrimitive.content and always returned null.
    @Test
    fun `stats written as json object round-trip`() {
        val (store, dir) = tempStore()
        try {
            val stats = MonthStats(month = "2026-12", total = 123.5, byCategory = listOf(Slice("Їжа", 100.0)))
            store.setStats("2026-12", stats)
            assertEquals(stats, store.stats("2026-12"))
        } finally {
            dir.deleteRecursively()
        }
    }

    // Review 2026-12-30 S2 (#4): two offline adds on one day must both be queued and both reach
    // the server, instead of enqueue dropping the first dish.
    @Test
    fun `two offline plan adds for one day both reach the server`() = runBlocking {
        val (store, dir) = tempStore()
        try {
            val date = "2026-12-30"
            fun add(slug: String) {
                val day = store.plan().firstOrNull { it.date == date }
                store.setPlan(store.plan().filterNot { it.date == date } + planAddDay(day, date, slug))
                store.enqueue(planAddOp(day, date, slug))
            }
            add("borsch")
            add("soup")
            assertEquals(listOf("borsch", "soup"), store.plan().single().slugs)
            assertEquals(2, store.ops().size)

            val server = FakeSyncServer()
            val error = Sync.drainLoop(store, {}, server::push, server::pull)
            assertNull(error)
            assertEquals(listOf("borsch", "soup"), server.day(date))
            assertEquals(listOf("borsch", "soup"), store.plan().single().slugs)
            assertTrue(store.ops().isEmpty())
        } finally {
            dir.deleteRecursively()
        }
    }

    // Review 2026-12-30 S2 (#3): bootstrap emitted one add per dish with the same baseRev; the
    // server applied the first and conflicted the second, so the day ended with one dish.
    @Test
    fun `bootstrap pushes every dish and server ends with all slugs`() = runBlocking {
        val (store, dir) = tempStore()
        try {
            store.setPlan(listOf(Planned("2026-12-30", "borsch", 2.0, slugs = listOf("borsch", "soup"))))
            val server = FakeSyncServer()
            val conflicts = mutableListOf<String>()
            val error = Sync.drainLoop(store, { conflicts += it }, server::push, server::pull)
            assertNull(error)
            assertEquals(listOf("borsch", "soup"), server.day("2026-12-30"))
            assertEquals(listOf("borsch", "soup"), store.plan().single().slugs)
            assertEquals(2.0, store.plan().single().portions, 0.0)
            assertTrue("no self-conflict toast", conflicts.isEmpty())
            assertTrue(store.ops().isEmpty())
        } finally {
            dir.deleteRecursively()
        }
    }

    // T-017 shape check: every slug has an op; the resulting server data is asserted above.
    @Test
    fun `bootstrap plan ops cover every slug of a day`() {
        val row = Planned("2026-12-30", "a", 2.0, slugs = listOf("a", "b"))
        val ops = bootstrapPlanOps(row, 7L)
        assertEquals(2, ops.size)
        assertEquals(setOf("a", "b"), ops.map { it.payload.getValue("slug").jsonPrimitive.content }.toSet())
        assertTrue(ops.all { it.entity == "plan" && it.key == "2026-12-30" })
        assertTrue(ops.all { it.payload.getValue("portions").jsonPrimitive.content.toDouble() == 2.0 })

        val legacy = bootstrapPlanOps(Planned("2026-12-31", "x"), 0L)
        assertEquals(1, legacy.size)
        assertEquals("x", legacy.single().payload.getValue("slug").jsonPrimitive.content)
    }

    // T-050: bootstrap follows `more` across pages and accumulates revisions
    @Test
    fun `bootstrap follows more pages`() {
        val since = mutableListOf<Long>()
        val pages = mapOf(
            0L to """{"rev":5,"more":true,"rows":[{"entity":"plan","key":"2026-12-30","rev":5,"data":{}}]}""",
            5L to """{"rev":9,"more":false,"rows":[{"entity":"shopping","key":"c1","rev":7,"data":{}}]}""",
        )
        val pull = bootstrapState { s ->
            since += s
            pages.getValue(s)
        }
        requireNotNull(pull)
        assertEquals(listOf(0L, 5L), since)
        assertEquals(9L, pull.rev)
        assertEquals(2, pull.rows.size)
        assertEquals(5L, pull.revs["plan|2026-12-30"])
        assertEquals(7L, pull.revs["shopping|c1"])
    }

    // T-049: concurrent drains are serialized
    @Test
    fun `serialized work runs one at a time`() = runBlocking {
        val active = AtomicInteger(0)
        val max = AtomicInteger(0)
        val jobs = (1..2).map {
            launch {
                Sync.serialized {
                    val now = active.incrementAndGet()
                    max.accumulateAndGet(now) { a, b -> maxOf(a, b) }
                    delay(60)
                    active.decrementAndGet()
                }
            }
        }
        jobs.forEach { it.join() }
        assertEquals(1, max.get())
    }

    // T-018: same-name shopping rows have distinct LazyColumn keys
    @Test
    fun `shopping keys use unique cid for same-name rows`() {
        val a = ShopRow(id = 1, name = "Milk", cid = "cid-a")
        val b = ShopRow(id = 1, name = "Milk", cid = "cid-b")
        assertNotEquals(shopRowKey(a), shopRowKey(b))
        assertEquals("cid-a", shopRowKey(a))
    }

    // T-016: the three blocking calls run on Dispatchers.IO
    @Test
    fun `api calls are wrapped in Dispatchers IO`() {
        fun src(path: String) = File("src/main/java/space/nazarii/kazanok/ui/screens/$path").readText()
        assertTrue(src("Receipts.kt").contains("withContext(Dispatchers.IO) { Api.receipts("))
        assertTrue(src("Stats.kt").contains("withContext(Dispatchers.IO) { Api.stats("))
        assertTrue(src("Shopping.kt").contains("withContext(Dispatchers.IO) { Api.shoppingGenerate("))
        assertTrue(src("Shopping.kt").contains("key = { shopRowKey(it) }"))
        assertTrue(src("Settings.kt").contains("store.lastSyncAt()"))
        assertTrue(src("Settings.kt").contains("syncStamp(at)"))
        assertFalse(src("Settings.kt").contains("store.lastRev(),"))
        val sync = File("src/main/java/space/nazarii/kazanok/data/Sync.kt").readText()
        assertTrue(sync.contains("setLastSyncAt(System.currentTimeMillis())"))
        assertTrue(sync.contains("serialized {"))
    }

    // T-020: every locale has the same string/plural keys as the default locale
    @Test
    fun `locale string keys match default`() {
        val res = File("src/main/res")
        fun keys(file: File): Set<String> =
            Regex("""<(?:string|plurals) name="([^"]+)"""").findAll(file.readText())
                .map { it.groupValues[1] }.toSet()
        val base = keys(File(res, "values/strings.xml"))
        assertTrue(base.size >= 118)
        listOf("values-en", "values-pl", "values-ru", "values-uk").forEach { locale ->
            val missing = base - keys(File(res, "$locale/strings.xml"))
            assertEquals("$locale missing strings", emptySet<String>(), missing)
        }
    }

    // T-051: plan subtitle describes multi-dish days in every locale
    @Test
    fun `plan subtitle is multi-dish in every locale`() {
        val res = File("src/main/res")
        listOf("values", "values-en", "values-pl", "values-ru", "values-uk").forEach { locale ->
            val xml = File(res, "$locale/strings.xml").readText()
            val sub = Regex("""<string name="plan_sub">([^<]*)</string>""")
                .find(xml)?.groupValues?.get(1).orEmpty()
            assertTrue("$locale has plan_sub", sub.isNotBlank())
            listOf("одна страва на день", "одно блюдо в день", "one dish a day", "jedno danie dziennie")
                .forEach { stale -> assertFalse("$locale still says: $stale", sub.contains(stale, ignoreCase = true)) }
        }
    }
}

/**
 * In-memory model of the server's `/api/sync` contract (crates/cooker-server/src/sync.rs):
 * per-row `base_rev` check against the latest change id for that entity+key, plan adds append one
 * slug, deletes remove one slug and tombstone when the list empties, and every write is a row in
 * the pull log. Lets a JVM test drive Sync.drainLoop end to end without HTTP or org.json.
 */
private class FakeSyncServer {
    private class Day(var slugs: List<String>, var portions: Double)

    private var seq = 0L
    private val plan = HashMap<String, Day>()
    private val shopping = HashMap<String, JsonObject>()
    private val keyRev = HashMap<String, Long>()
    private val rows = mutableListOf<JsonObject>()

    fun day(date: String): List<String>? = plan[date]?.slugs

    private fun current(entity: String, key: String): Long = keyRev["$entity|$key"] ?: 0L

    private fun dataFor(entity: String, key: String): JsonObject? = when (entity) {
        "plan" -> plan[key]?.let { d ->
            buildJsonObject {
                put("slug", JsonPrimitive(d.slugs.firstOrNull() ?: ""))
                put("slugs", JsonArray(d.slugs.map { JsonPrimitive(it) }))
                put("portions", JsonPrimitive(d.portions))
            }
        }
        else -> shopping[key]
    }

    private fun apply(op: Op) {
        val rev = ++seq
        keyRev["${op.entity}|${op.key}"] = rev
        when (op.entity) {
            "plan" -> {
                val slug = op.payload["slug"]?.jsonPrimitive?.contentOrNull.orEmpty()
                val portions = op.payload["portions"]?.jsonPrimitive?.doubleOrNull ?: 1.0
                val day = plan[op.key]
                val list = (day?.slugs ?: emptyList()).toMutableList()
                if (op.deleted) {
                    list.removeAll { it == slug }
                    if (slug.isEmpty() || list.isEmpty()) plan.remove(op.key)
                    else {
                        day?.slugs = list
                        day?.portions = portions
                    }
                } else {
                    if (!list.contains(slug)) list.add(slug)
                    plan[op.key] = Day(list, portions)
                }
            }
            "shopping" -> if (op.deleted) shopping.remove(op.key) else shopping[op.key] = op.payload
        }
        rows += buildJsonObject {
            put("entity", JsonPrimitive(op.entity))
            put("key", JsonPrimitive(op.key))
            put("rev", JsonPrimitive(rev))
            val data = dataFor(op.entity, op.key)
            put("data", data ?: JsonNull)
        }
    }

    fun push(ops: List<Op>): String {
        val results = ops.map { op ->
            val current = current(op.entity, op.key)
            val status: String
            val rev: Long
            if (current != op.baseRev) {
                status = "conflict"
                rev = current
            } else {
                apply(op)
                status = "applied"
                rev = seq
            }
            buildJsonObject {
                put("op_id", JsonPrimitive(op.opId))
                put("status", JsonPrimitive(status))
                put("rev", JsonPrimitive(rev))
                val data = dataFor(op.entity, op.key)
                put("data", data ?: JsonNull)
            }
        }
        return buildJsonObject {
            put("rev", JsonPrimitive(seq))
            put("results", JsonArray(results))
        }.toString()
    }

    fun pull(since: Long): String {
        val fresh = rows.filter { (it["rev"]?.jsonPrimitive?.longOrNull ?: 0L) > since }
        return buildJsonObject {
            put("rev", JsonPrimitive(seq))
            put("more", JsonPrimitive(false))
            put("rows", JsonArray(fresh))
        }.toString()
    }
}
