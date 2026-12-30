# Fix — android lane (kazanok-bughunt-1230/fix-android)

All 14 CONFIRMED android items (T-003, T-016..T-021, T-045..T-051) implemented in
`D:/Ai/projects/cooker/android`. No Gradle dependencies added, `versionName`/`versionCode`
untouched, `keystore.properties` not read. No git commit/checkout/reset/stash performed.

## Per-T changes and tests

| T | Change | Regression test (AndroidFixesTest unless noted) | Evidence |
|---|---|---|---|
| T-003 | `Api.snapshot(token, body)` now takes a real body; new `data/Snapshot.kt` `snapshotPayload()` serializes `{"plan":[...],"shopping":[...]}` from the store, and `Settings.kt` backup button sends it (inside `withContext(IO)`). | `snapshot payload carries plan and shopping arrays` — payload != `{}`, both arrays non-empty, slug preserved. | Fails on old code (old `Api.snapshot` posted literal `"{}"` / no payload builder). |
| T-016 | `Receipts.kt` `Api.receipts`, `Stats.kt` `Api.stats`, `Shopping.kt` `Api.shoppingGenerate` wrapped in `withContext(Dispatchers.IO)`. | `api calls are wrapped in Dispatchers IO` — reads the three source files and asserts the `withContext(Dispatchers.IO) { Api.*(` wrappers. | Fails on old code (bare `Api.*` calls). |
| T-017 | `Sync.bootstrap` builds one plan op per slug via `bootstrapPlanOps(row, baseRev)` (same `baseRev`, falls back to `slug` for legacy rows) and writes them with `store.setOps` (enqueue would collapse same-key ops); conflict snapshot includes `slugs`. | `bootstrap plan ops cover every slug of a day` — slugs `["a","b"]` → 2 ops both baseRev 7, payloads `a`,`b`, portions preserved; legacy row → 1 op. | Fails on old code (single op for `row.slug`). |
| T-018 | `Shopping.kt` LazyColumn key switched to `shopRowKey(it)` = `row.cid` (uuid7, unique for same-name rows; blank cids already assigned in add/bootstrap). | `shopping keys use unique cid for same-name rows` — two `ShopRow(name="Milk", cid=a/b)` produce distinct keys; plus static assertion `key = { shopRowKey(it) }`. | Fails on old code (`name.lowercase()+id` duplicate). |
| T-019 | `ui/Format.kt` `portionsLabel()`; `Plan.kt` card uses `"×" + portionsLabel(portions)`; `Today.kt` plural uses `portionsLabel` with `%1$s` plurals (updated in all locales) and selects plural count from integer vs fractional. | `portions label keeps fractional values` — 0.5→`0.5`, 1.5→`1.5`, 2.0→`2` (Locale.US). | Fails on old code (`toInt()` truncated). |
| T-020 | Added the 14 missing keys (`sync_*`, `conflicts_*`, `portions_*`, `shopping_no_plan`) to `values-en`, `values-pl`, `values-ru` and `values-uk` (uk file was also missing them). | `locale string keys match default` — parses all `values*/strings.xml` string+plural names; every locale set equals default (118 keys). | Fails on old code (14 missing in each locale). |
| T-021 | `data/PlanOps.kt` `planAddDay()` / `planAddPayload()`; `Plan.add` carries `day.portions` and `day.rev` into the new `Planned` and into the op payload instead of `1.0`. | `adding a dish keeps the day portions` — day at 2.0 + add → row portions 2.0, op payload portions 2.0, slugs append. | Fails on old code (portions reset to 1.0). |
| T-045 | `LocalStore.lastSyncAt()/setLastSyncAt()`; `Sync.drain` records `System.currentTimeMillis()` on success; `Settings.kt` shows `syncStamp(at)` (dd.MM.yyyy HH:mm) or `sync_never`, no longer `lastRev()`. | `sync stamp is a formatted timestamp` — `syncStamp` output equals `30.12.2026 14:05`; store round-trip keeps timestamp separate from rev; static assertions `lastSyncAt()`/`syncStamp(at)`/no `lastRev(),`. | Fails on old code (displayed revision cursor). |
| T-046 | `data/Snapshot.kt` `normalizeRestoredPlan()` fills empty `slugs` from `slug`; `applySnapshot(store, body)` applies plan/shopping, clears queued ops and resets `lastRev` to 0 so next drain re-bootstraps from restored rows. `Settings.restore` delegates to it. | `restore applies snapshot and reconciles sync state` + `old snapshot row without slugs falls back to its slug` — stale op queue cleared, lastRev 0, multi-slug kept, old row gets `slugs=["x"]`. | Fails on old code (ops/lastRev untouched, empty slugs). |
| T-047 | `queueReceipt` uses `receiptQueueName()` = `q-${uuid7()}.jpg`. | `queued receipt photos get unique files` — 40 rapid calls → 40 distinct queue names and 40 files. | Fails on old code (same-ms `q-<ms>.jpg` collisions overwrite one file). |
| T-048 | `PlanOps.isDuplicateDish(day, slug)`; `Plan.add` shows non-blocking Toast with new `plan_duplicate` string (added in all 5 locale files) when already present, still adds (F25a no duplicate check). | `duplicate dish is detected from the day slugs` — true for existing slug, false otherwise/null. | Fails on old code (always silently added, no predicate). |
| T-049 | `Sync.serialized` wraps `drain` in a process-wide `Mutex` (`drainLock.withLock`). | `serialized work runs one at a time` — two concurrent `Sync.serialized` coroutines observe max concurrency 1. | Fails on old code (no serialization; concurrent drains). |
| T-050 | `Sync.bootstrapState(pull)` loops `/api/sync/pull` following `more`, accumulating revs/rows and final cursor (cap 100 pages); `bootstrap` uses it. | `bootstrap follows more pages` — fake pull with `more=true` then `false`: assert `since` calls `[0,5]`, 2 rows, rev 9, both revs mapped. | Fails on old code (single page, ignored `more`). |
| T-051 | `plan_sub` updated in `values`, `values-uk`, `values-en`, `values-pl`, `values-ru` to multi-dish wording. | `plan subtitle is multi-dish in every locale` — no stale "one dish a day"/"одна страва на день"/"одно блюдо в день"/"jedno danie dziennie". | Fails on old code (stale copy). |

Supporting change: `LocalStore` now backs its JSON document with kotlinx.serialization (`Map<String, JsonElement>`)
instead of Android `org.json.JSONObject`, and gains `LocalStore.forDir(File)`; this is what let the
snapshot/restore/queue fixes be tested on the JVM without adding a test dependency. Public API is unchanged.

## Files changed
- `android/app/src/main/java/space/nazarii/kazanok/data/Api.kt`
- `android/app/src/main/java/space/nazarii/kazanok/data/LocalStore.kt`
- `android/app/src/main/java/space/nazarii/kazanok/data/Sync.kt`
- `android/app/src/main/java/space/nazarii/kazanok/data/Snapshot.kt` (new)
- `android/app/src/main/java/space/nazarii/kazanok/data/PlanOps.kt` (new)
- `android/app/src/main/java/space/nazarii/kazanok/ui/Format.kt`
- `android/app/src/main/java/space/nazarii/kazanok/ui/screens/{Settings,Plan,Today,Shopping,Receipts,Stats}.kt`
- `android/app/src/main/res/values{,-en,-pl,-ru,-uk}/strings.xml`
- `android/app/src/test/java/space/nazarii/kazanok/AndroidFixesTest.kt` (new)
- `docs/audit-2026-12-30/fix-android.md` (this report)

## VERIFY
Run hidden via `D:/Ai/scripts/win/winproc.py` (`run_bounded`, mem cap 4096, timeout 1200), with
`JAVA_HOME=C:/Users/Admin/AppData/Local/Android/jdk17`, Gradle 8.7 `--no-daemon`:

- `testDebugUnitTest`: **BUILD SUCCESSFUL** — 17 tests, 0 failures, 0 errors
  (`AndroidFixesTest` 15, `SeedTest` 2; XML in `app/build/test-results/testDebugUnitTest/`).
- `assembleDebug`: **BUILD SUCCESSFUL** — 37 tasks.
- APK: `D:/Ai/projects/cooker/android/app/build/outputs/apk/debug/app-debug.apk` (42,156,096 bytes).
- JVM emulator smoke was not part of this task; no emulator was started.

## Open / notes
- None of the 14 items left open. Server-side T-004 (`slugs` in sync plan data) is a separate lane; the
  Android side now sends per-slug plan ops and reads `data.slugs` with a `slug` fallback.
- Owner-gated android rows T-079 (Today first dish), T-098 (conflict UI), T-105 (version/host) were
  intentionally not touched.
