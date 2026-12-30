# Repair — android lane (kazanok-bughunt-1230/repair-android)

Fixed the six S1/S2 android findings from `review-deep.md` / `review-wide.md` in
`D:/Ai/projects/cooker/android`. No server/rust/docs edits, no version bump, `keystore.properties`
never read, no git commit/checkout/reset/stash. Only `android/app/src/` and this report written
(plus the required out-of-repo handoff copy).

## Per-finding change, test, evidence

### 1. S1 — `LocalStore.get<T>` drops legacy HEAD-format string-encoded values
- **Change** (`data/LocalStore.kt`): new `elementText()` accepts both shapes — a
  `JsonPrimitive(isString)` is unquoted via `.content`, any other element uses `.toString()`.
  `get<T>` now decodes that text, so a 1.2.5 `user.json` (`plan`/`shopping`/`ops`/`receipts:*`/
  `receiptQueue` stored as JSON strings, `stats:*` likewise) still decodes; new writes keep the
  JSON-element format.
- **Test** (`AndroidFixesTest.legacy user json document decodes every stored list and stats`):
  writes a HEAD-format `user.json` fixture (string-encoded plan with 2 slugs, shopping, 2 ops,
  receipts, receiptQueue, stats; numeric `lastRev`; `theme`) and asserts every getter returns the
  data, then commits one legacy op and asserts the other survives.
- **Old-code evidence**: pre-repair `get<T>` decoded `read()[key].toString()`, which for a legacy
  `JsonPrimitive` string is the quoted JSON (`"[{...}]"`), so `StoreJson.decodeFromString` threw
  `Expected start of the array '['` and `runCatching` returned `emptyList()`. Reproduced in the
  temporary proof test: `old get decodes legacy string FAILED` with `JsonDecodingException`.

### 2. S1 — `commitServer` wipes the queued-op log
- **Change** (`data/LocalStore.kt`): `decodeOps()` reads `doc["ops"]` as a JSON element
  (`JsonPrimitive(isString)` legacy string or `decodeFromJsonElement(ListSerializer(Op.serializer()), element)`)
  instead of `jsonPrimitive.content`, which threw on the `JsonArray` written by `setOps`. Only the
  committed `opId` is removed. `commitServer` also gains optional same-key rebase args (used by
  finding 3).
- **Test** (`AndroidFixesTest.commitServer keeps other queued ops`): queues 2 ops, commits one,
  asserts the other remains; plus the legacy-fixture test commits one of two legacy ops and keeps
  the second.
- **Old-code evidence**: `JsonElement.jsonPrimitive` on a `JsonArray` threw inside `runCatching`,
  yielding `ops = []`; the proof run showed `old commitServer keeps queued ops FAILED`.

### 3. S2 — `bootstrapPlanOps` multi-dish add self-conflicts on shared `baseRev`
- **Change** (`data/Sync.kt`): server `sync.rs` only accepts one `slug` per plan add (appends it),
  so a full-`slugs` payload is not supported. Fix chains revisions instead: `pushAll` now sends at
  most one op per `entity|key` per batch (`batchFor`), and `applyServer`/`commitServer` re-base any
  still-queued ops for that entity+key on the `rev` returned by the just-applied op (atomic with
  apply/drop in one document write). Consecutive adds on one day are therefore applied one at a
  time and all append to the server list; no self-conflict toast.
- **Test** (`AndroidFixesTest.bootstrap pushes every dish and server ends with all slugs`): drives
  `Sync.drainLoop` (new internal injectable transport) against `FakeSyncServer`, which mirrors
  `sync.rs` `base_rev`/append/conflict/pull semantics. Asserts server day == `[borsch, soup]`,
  local plan == `[borsch, soup]` with portions 2.0, zero conflicts, queue empty. The old shape-only
  `bootstrap plan ops cover every slug of a day` test no longer asserts the buggy shared
  `baseRev == 7L`; resulting data is asserted by the drain test.
- **Old-code evidence**: two ops with `baseRev` 0 in one batch: first applied, second answered
  `conflict` with one-slug server data; `applyServer` overwrote local with one dish
  (`old bootstrap leaves both dishes on the server FAILED`).

### 4. S2 — offline multi-dish plan adds lost in `enqueue`
- **Change** (`data/LocalStore.kt`): for `plan` ops, `enqueue` no longer drops all same-key ops; it
  collapses only the same dish action (`entity+key+deleted+payload.slug`), keeping the older
  `baseRev`. Shopping keeps replace-by-entity+key. `data/PlanOps.kt` gains `planAddOp()` and
  `Plan.kt` `add()` uses it so the production path queues per-dish adds.
- **Test** (`AndroidFixesTest.two offline plan adds for one day both reach the server`): mimics
  `Plan.add` twice offline (`planAddDay` + `planAddOp` + `enqueue`) → 2 ops queued, then
  `Sync.drainLoop` against `FakeSyncServer`: server and local both end with `[borsch, soup]`.
- **Old-code evidence**: old `enqueue` filtered out the first add, leaving one op → server/local
  `[soup]` (`old enqueue keeps two offline plan adds FAILED`).

### 5. S2 — `LocalStore.stats()` always null for new-format stats
- **Change** (`data/LocalStore.kt`): `stats()` uses `elementText()` (legacy string or
  `JsonObject.toString()`) before `decodeFromString<MonthStats>`.
- **Test** (`AndroidFixesTest.stats written as json object round-trip`): `setStats` → `stats`
  returns the same `MonthStats` (incl. `byCategory`); legacy string stats also covered by finding 1
  fixture test.
- **Old-code evidence**: `jsonPrimitive` on the stored `JsonObject` threw → `null`
  (`old stats decodes json object FAILED`).

### 6. Cheap android S3s from review-wide
- None applicable: review-wide S3 items #8–#14 are rust-core/server; no android S3 there.
  Review-deep S3 #11 (android test quality) is addressed in part by the new functional
  drain/commit/enqueue tests; no other android S3 code change made. The `Plan` UI "remove only
  first dish" note (review-wide S2 #4 tail) is left unchanged (not in this task's scope; later
  dishes remain removable one by one via the existing per-day slug logic).

## Files changed
- `android/app/src/main/java/space/nazarii/kazanok/data/LocalStore.kt`
- `android/app/src/main/java/space/nazarii/kazanok/data/Sync.kt`
- `android/app/src/main/java/space/nazarii/kazanok/data/PlanOps.kt`
- `android/app/src/main/java/space/nazarii/kazanok/ui/screens/Plan.kt`
- `android/app/src/test/java/space/nazarii/kazanok/AndroidFixesTest.kt`
- `docs/audit-2026-12-30/repair-android.md` (this report)

## VERIFY
Gradle 8.7 `--no-daemon` hidden via `D:/Ai/scripts/win/winproc.py run --mem-mb 4096 --timeout 1200`,
`JAVA_HOME=C:/Users/Admin/AppData/Local/Android/jdk17`:

- `gradle testDebugUnitTest --no-daemon`: **BUILD SUCCESSFUL** — **22 tests, 0 failures, 0 errors,
  0 skipped** (`AndroidFixesTest` 20, `SeedTest` 2; XML in
  `android/app/build/test-results/testDebugUnitTest/`).
- `gradle assembleDebug --no-daemon`: **BUILD SUCCESSFUL** — 37 tasks.
- APK: `D:/Ai/projects/cooker/android/app/build/outputs/apk/debug/app-debug.apk`
  (42,156,096 bytes).
- Old-code failure evidence: temporary `OldCodeProofTest` reproducing the 5 pre-repair paths ran
  `5 tests completed, 5 failed` (log-verified) and was deleted before the final green run
  (`app/src/test/.../OldCodeProofTest.kt` is not in the tree).

## Open / notes
- Android-side only; server `sync.rs` unchanged (still single-slug add, no full-`slugs` op).
- Emulator smoke / APK install is another node; not run here.
- `FakeSyncServer` is a test model of `sync.rs`, not the real server; real server contract was
  read from `crates/cooker-server/src/sync.rs` (lines 131–300).
