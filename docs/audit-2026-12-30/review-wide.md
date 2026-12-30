# Wide review — kazanok audit 2026-12-30 (working tree vs `HEAD dffc6af`)

Scope: surrounding code and cross-lane interactions around the audit fixes — `crates/`,
`android/`, `ocr/`, `web/`, `infra/`, docs/tests. Read-only on code; static review only (no
builds/tests re-run; lane handoffs' VERIFY runs are taken as reported). Working tree includes
staged + unstaged diffs and the parent-applied edits to `.dockerignore`, `.env.example`,
`CHANGELOG.md`, `ocr/README.md`.

## Verdict

**Not merge-ready.** Two introduced data-loss defects in the Android `LocalStore` rewrite and the
multi-dish bootstrap sync path are blocking; cross-lane doc counts are stale after parallel lanes
added tests, and the nutrition regression affects common recipes. Everything else is S3.

Counts: **S1: 2 · S2: 5 · S3: 7**.

---

## S1 — blocking (data loss / silent loss of user edits)

### 1. S1 — `LocalStore` rewrite cannot read pre-upgrade `user.json` (all cached lists decode empty)
`android/app/src/main/java/space/nazarii/kazanok/data/LocalStore.kt:146-148` (`get<T>`), `:150-151` (`put<T>`)

- On `HEAD`, every list/object was written as a **JSON string**: head `LocalStore.kt:132-135`
  `put(key, value: T) = put(key, StoreJson.encodeToString(value))`, which dispatches to
  `put(key, String?)` → `JSONObject.put(key, String)`. Existing `user.json` therefore looks like
  `{"plan":"[{\"date\":...}]","shopping":"[...]","ops":"[...]","lastRev":42,"theme":"auto"}`.
- New `get<T>` decodes `read()[key]?.toString()`. For a legacy `JsonPrimitive` holding that
  string, `JsonPrimitive.toString()` returns the **quoted** JSON string, which
  `StoreJson.decodeFromString<List<Planned>>` rejects (`Expected start of the array '['`); the
  `runCatching` swallows it and returns `fallback = emptyList()`.
- Effect on every installed 1.2.5 device: `plan()` (LocalStore.kt:57), `shopping()` (:60),
  `ops()` (:64), `receipts(month)` (:124), `receiptQueue()` (:133) all come back empty after the
  update. `lastRev()` is a JSON number (`:68`) and survives, so `Sync.drain` skips bootstrap
  (`Sync.kt:69`) and `pullAll` starts from the non-zero cursor (`Sync.kt:160-173`) — old rows are
  not re-fetched. The next local write (`setPlan(plan().filterNot{...}+new)` in `Plan.kt:102-104`)
  persists the empty-plus-new list, making it permanent locally. Queued ops/receipt photos are
  orphaned.
- No migration branch and no test uses a `HEAD`-format fixture (`AndroidFixesTest.kt` always uses
  fresh `LocalStore.forDir` dirs). Fix: in `get<T>` accept `JsonPrimitive(isString)` → decode
  `content`, else decode `toString()`; add a legacy-document regression test.

### 2. S1 — `LocalStore.commitServer` wipes the entire queued-op log on the first applied op
`android/app/src/main/java/space/nazarii/kazanok/data/LocalStore.kt:94-100` (line 97), `:65`, `:150-151`

- `setOps` stores `List<Op>` via the reified `put` → `StoreJson.encodeToJsonElement(List<Op>)` →
  a `JsonArray` (LocalStore.kt:65,150-151).
- `commitServer` reads it with `doc["ops"]?.jsonPrimitive?.content ?: "[]"` (line 97).
  `JsonElement.jsonPrimitive` on a `JsonArray` throws `IllegalArgumentException`; `runCatching`
  turns it into `emptyList()`, and line 99 writes `doc["ops"] = []` minus the committed op.
- `Sync.pushAll` calls `applyServer` → `commitServer` for **each** result (`Sync.kt:148,151,218`).
  After the first result, every other queued op is already gone:
  - >50 queued ops (e.g. long offline session): batch 1 carries ops 1..50 (`MAX_OPS = 50`,
    `Sync.kt:56,135`); `commitServer` on result 1 drops ops 2..N including 51..N, which are never
    pushed (loop exits when `ops` is empty, `Sync.kt:133-134`).
  - an early `return "sync: unknown status…"` (`Sync.kt:154`) or process kill mid-loop leaves the
    remaining queue already deleted.
  - bootstrap multi-dish: all bootstrap ops are wiped after the first result (see #3).
- Old representation was a string, so `jsonPrimitive.content` happened to work. No test calls
  `commitServer`. Fix: decode `doc["ops"]` as a `JsonElement` (`decodeFromJsonElement` or
  `toString()`), add a test that queues two ops and commits one.

---

## S2 — must fix (regression / incomplete fix / cross-lane conflict)

### 3. S2 — Multi-dish bootstrap still loses every dish after the first (T-017 fix self-conflicts)
`android/.../data/Sync.kt:300-315` (`bootstrapPlanOps`), used at `Sync.kt:92-93`; server rule
`crates/cooker-server/src/sync.rs:203-216`; client apply `Sync.kt:131-158,211-219`

- `bootstrapPlanOps` emits one `plan` add op per slug of a day, **all with the same `baseRev`**
  (`Sync.kt:300-307`). `AndroidFixesTest.kt:174-187` asserts both ops have `baseRev == 7L`.
- Server applies a push batch sequentially in one tx (`sync.rs:139-152`); after op 1 the row's
  latest change id moves, so op 2 sees `current != op.base_rev` (`sync.rs:203-216`) and is answered
  `"conflict"` with `data = server_data(...)` containing only the first dish (or existing row).
- `pushAll` handles `conflict` by `applyServer(...)` (`Sync.kt:149-152`), replacing the local
  day with that server data (`Sync.kt:211-219`). Net effect: a local day `["borsch","soup"]` is
  pushed to server/phone as `["borsch"]` only, plus a spurious conflict toast. T-017 is not fixed
  end-to-end. Fix options: chain `baseRev` per op from the previous result rev, or send the full
  `slugs`/portions shape as one plan op, or have `sync.rs` treat repeated adds from the same batch
  as sequential. Test must assert resulting server/pull data, not just op shape.

### 4. S2 — Queued same-key plan adds overwrite each other offline (multi-dish edits lost)
`LocalStore.kt:79-86` (`enqueue`), `Plan.kt:95-116` (`add`), `:142-166` (`remove`), `PlanOps.kt:10-25`

- `enqueue` deliberately drops any queued op with the same `entity+key` and keeps the new op.
  That was correct for the one-dish-per-day model but is wrong for the per-slug plan ops the audit
  emits (`planAddPayload` carries one slug, `PlanOps.kt:21-25`).
- Offline `add(day,a)` then `add(day,b)`: local row is `[a,b]` (`planAddDay`), but `enqueue` deletes
  the `a` op and keeps only `b` with `baseRev = day?.rev` (the pre-add rev, `Plan.kt:110`). On
  drain the server receives only `b`; `applyServer` then overwrites the local row with `[b]` — dish
  `a` is lost on both sides. Same class: `setPortions` after an offline `add` drops the add op;
  `remove` then `add` on a day collide on `baseRev` (`Plan.kt:131,159`).
- Also `remove` only ever removes `plan[date]?.slug` (the first dish) via
  `onRemove = { remove(date, plan[date.toString()]?.slug ?: …) }` (`Plan.kt:200`); combined with
  the collapsed first-dish card that is intentional for the UI, but `DayCard` gives no way to
  remove dish 2..N except one by one. Fix: carry the full slug list in the plan add/portions
  payload or merge same-key plan ops in `enqueue`; add a JVM test for two offline adds.

### 5. S2 — Cross-lane doc drift: test counts in README/KNOWNISSUES/BUILD are stale after this diff
`README.md:16,126,149,156-157`; `docs/BUILD.md:16-19,30`; `KNOWNISSUES.md:25,64`

- Current tree has **114 `#[test]`/`#[tokio::test]` attrs, 8 `#[ignore]`** (7 vault tests in
  `crates/cooker-core/src/lib.rs:776-858` + `crates/cooker-tg/tests/live.rs:8`) → expected
  **106 passed, 8 ignored** (`crates/cooker-core` 22, `cooker-domain` 31, `cooker-server` 44,
  `cooker-tg` 17). OCR tests are **40** (`test_ocr.py` 13 + `test_regressions.py` 15 +
  `test_web_static.py` 12).
- Stale statements:
  - `README.md:156` `# 78 tests: 77 passed + 1 ignored`; `:157` `# 13 tests`.
  - `README.md:149` "verified 2026-12-30: 13 passed"; `:126` verified comment `13 passed` /
    `77 passed / 1 ignored`.
  - `README.md:16` "`crates/cooker-core` … (14 tests against the real vault)" — the 7 real-vault
    tests are now `#[ignore]`; always-on parser coverage is 5 fixture tests in
    `crates/cooker-core/tests/fixture_vault.rs` (T-041).
  - `docs/BUILD.md:16-19` says "**78 tests — 77 passed, 0 failed, 1 ignored** (`cooker-tg/tests/live.rs`)"
    and then "The 7 vault tests … return early and pass without asserting (triage T-041)": both
    clauses contradict T-041 (`#[ignore = "needs Obsidian vault"]` is why they are now skipped,
    not early-return) and each other (1 vs 7 ignored). `docs/BUILD.md:30` `# 13 passed`.
  - `KNOWNISSUES.md:25` KI-8 "13 passed 2026-12-30"; `:64` "README counts updated (77 passed + 1
    ignored Rust, 13 OCR)".
- Root cause: build-docs lane wrote its count snapshot (T-064/T-073/T-066) before/while the other
  lanes added ~27 Rust and 27 OCR tests; the actual `cargo test --workspace` has never been run
  with the final tree (see "not verified"). Fix: update the live counts to 114/106+8 and 40 (or
  drop hard-coded totals from README/BUILD), and say "ignored, not silently passed" in BUILD.md.
  Lower-severity wording drift in the same docs: `README.md:48` still shows vault mount `**rw**`
  while `README.md:62-66`/`infra/README.md` say the app treats the vault as read-only.

### 6. S2 — `LocalStore.stats()` always returns `null` for newly written stats
`LocalStore.kt:127-129` vs `:131,150-151`; consumers `Stats.kt:58,64`, `Today.kt:65`

- `setStats` goes through reified `put` → `encodeToJsonElement(MonthStats)` → `JsonObject`.
- `stats(month)` reads `read()["stats:$month"]?.jsonPrimitive?.content` (line 128);
  `jsonPrimitive` on a `JsonObject` throws, `runCatching` yields `null`. Consumers never see the
  cache after `setStats`, so offline Stats/Today spending falls back to the error/empty state.
  (Legacy string-format stats only worked because `.content` returned the raw JSON text.)
  Fix: decode `read()["stats:$month"]?.toString()`, test `setStats`→`stats` round-trip.

### 7. S2 — Nutrition over-broad unweighable guard turns common recipes into `None`
`crates/cooker-domain/src/nutrition.rs:45-60`

- `unweighable` increments for every line whose `grams()` is `None` (to-taste/pinch/spices,
  pcs without piece estimate), and `mostly_unweighable = unweighable * 2 >= lines` rejects at
  **half the lines by count** (`:58`), independent of weight share.
- Known zero-calorie seasonings count: `сіль` maps to a known food (`data.rs:693`
  `("сіль","sol")`) but a `за смаком` line has `qty=None`, so `grams()` returns `None` (`:13`) and
  it lands in the `_` arm (`:45-51`).
- Concrete: `[Яйця 2 шт, сіль за смаком]` → lines=2, unweighable=1 → `2 >= 2` → all macros
  `None`; `[Курка 200 г, Картопля 500 г, сіль за смаком, перець за смаком]` → 4 lines, 2
  unweighable → `None` although 100 % of the weight is known. The existing 1-of-3 salt test
  (`crates/cooker-domain/tests/domain.rs:163-173`) passes, hiding the regression. T-015's target
  (unknown bulk like bread with no grams) should be counted only for unknown-food/unweighable
  bulk lines, not to-taste seasonings. Fix: gate the count guard on `food.is_none()` or exclude
  `Unit::ToTaste`/pinch from the count when known weight dominates; add a 4-line control test.

---

## S3 — backlog / edge cases / docs

### 8. S3 — ASCII `" - "` separator fallback truncates ingredient names containing hyphen text
`crates/cooker-core/src/lib.rs:429-431`, `:445-457`

`split_sep` now matches space-surrounded `" - "` (T-044). When the right side is not a parseable
amount, `parse_single` falls back to `split_sep(raw).map_or(raw, |(left,_)| left)` (line 430), so
`"Олія - рафінована"` becomes name `олія` (qty None, ToTaste) and drops `рафінована`; previously
(no ASCII split) the whole text stayed in the name. Only affects names with `" - "` where the
right side is not an amount. Guard the fallback to keep `raw` when `parse_amount(right)` is
`None`/the separator is not a name/amount pair.

### 9. S3 — `receipts::prune` orphan check uses `ends_with`, and counts failed unlinks
`crates/cooker-server/src/receipts.rs:439-440`, `:457-460`

- `referenced.iter().any(|r| r.ends_with(&name))` keeps an orphan whose filename is a suffix of
  any referenced path: with `.../abc.jpg` referenced, orphan `bc.jpg` is treated as referenced.
  T-033 expanded the sweep to all extensions, multiplying the false-keep surface. Compare exact
  `Path::file_name` equality instead.
- `removed += 1` runs even when `fs::remove_file` returns `Err` (open handle/permissions), so the
  returned count and the daily log overstate deletions.

### 10. S3 — Bot invite redeem returns `true` and burns the invite when the Telegram user already exists
`crates/cooker-server/src/bot.rs:44-50` (with `:35-40`)

`INSERT INTO users ... ON CONFLICT(tg_id) DO NOTHING` is a no-op for an existing user, but the
transaction still commits the `UPDATE invites SET used_by=...` (n=1) and returns `true`. T-008's
goal ("returns true only if both succeed") is not met for this case: the invite is consumed
without creating a user. Check `changes()==1` on the user insert (or pre-check existence) before
committing the invite.

### 11. S3 — `vault::remove_recipe` swallows row-read errors inside the transaction
`crates/cooker-server/src/vault.rs:79-88` (line 86)

`mapped.filter_map(|r| r.ok()).collect()` drops any row error while iterating plan references; the
recipe delete still commits, leaving plan rows pointing at the deleted slug. Propagate errors with
`collect::<rusqlite::Result<Vec<_>>>()?` (same pattern used elsewhere in vault.rs:62,141,200 is
pre-existing, but this loop is new).

### 12. S3 — `/photos/{*name}` guard is wider than before (accepts nested slash paths)
`crates/cooker-server/src/api.rs:1241-1245`, `:164-171`

Old guard refused `name.contains('/')`; `safe_rel_path` allows `a/b.jpg` (all `Component::Normal`).
Still confined under `photos_dir` (no traversal), but a route that previously served only flat
content-hash names now reads any nested file under the photos tree. Consider rejecting separators
for photo names specifically (as before), or document the change.

### 13. S3 — `shopping_patch` silently clears `qty` on any non-numeric value
`crates/cooker-server/src/api.rs:872-884`

`Value::Null => None; v => v.as_f64()` — a JSON string `"2"` or boolean `true` yields `None` and
writes SQL `NULL`, erasing the stored quantity, whereas a bad type should be a 400. Only `null`
and numbers should be accepted.

### 14. S3 — T-012 split still doesn't cover qty-first comma lists
`crates/cooker-core/src/lib.rs:47-68`, `:70-80`

`split_compound` splits on `, ` only when the left side is a complete `name — amount` pair
(`split_sep(left).is_some_and(...)`). A qty-first bullet like `"200 г борошна, 100 г цукру"` stays
one ingredient (`left_complete == false`, and `unsplittable_compound` requires `split_sep(right)`),
so the second ingredient and its qty are still dropped without a warning. Triage T-012 scoped the
comma split to name-first bullets and the real vault's multi bullets are covered, but a symmetric
qty-first rule (or warning) would close the remaining case.

---

## Cross-lane / integration checks (no defects found)

- Server multi-dish contract and Android client agree on `slugs`/`slug=first` shape:
  `api.rs:628-644` (`plan_rows`), `api.rs:653-712` (`plan_set`), `api.rs:714-756` (`plan_del`),
  `sync.rs:384-396` (`plan_data`), `sync.rs:237-267` (add/revive), `sync.rs:274-299` (delete) match
  `Sync.kt:222-232` (`planFrom`) and `Plan.kt:196` (`plan[date]?.slugs`). The remaining multi-dish
  failures are the baseRev/enqueue issues (#3, #4), not shape mismatches.
- `sync.rs` plan tombstone clearing (`slugs=''`, `slug=''`) and `vault::remove_recipe` agree with
  `api.rs:683-707`; triggers `0003_sync.sql:198-210` still log plan changes on every UPDATE.
- `sync::prune` is wired in `main.rs:92` and tested (`sync.rs:898-916`), so `docs/ISSUES-1.1.md`
  K3 "FIXED" is supported by code.
- `ocr/README.md` T-059 edits applied in the working tree (nip digits, 120 s timeout, 40 passed)
  match `pipeline.py`/`server.py` and the 40 collected tests.
- `.dockerignore` now excludes `web/assets/dishes/raw`, `чеки`, `android`, keystores; `Dockerfile.server`
  removes raw in the builder and copies runtime assets `--from=build`; `deploy_homelab.sh` runs
  compose from `DIR=/DATA/AppData/cooker` where `./vault` matches the rsync target; `Cargo.lock`
  is tracked and `--locked` is valid.
- `infra/e2e_auth.py` imports `tunnel_up.parse_env` (exists, `infra/tunnel_up.py:44-55`) and the
  fresh-`auth_date` + tampered-HMAC probe matches `api.rs:249` `401 "bad initData"`.
- `web/index.html` try/catch/finally changes keep the original state transitions; `?key=` strip
  before fetch is consistent with `ensureAuth`; no cross-file references broken by T-058/T-061.
- Corrected dispositions in `KNOWNISSUES.md` and `docs/ISSUES-1.1.md` match `triage.md`
  (77 CONFIRMED: server 17, rust-core 11, android 14, ocr-web 14, build-docs 21; 30 non-fix).

## Not verified by this node

- Did not run `cargo test --workspace`, OCR pytest, `gradle testDebugUnitTest`/`assembleDebug`,
  `docker compose config`, or any homelab/e2e probe; counts above are static grep results
  (`grep -rn '#\[test\]|#\[tokio::test\]' crates` = 114, `#\[ignore` = 8; OCR test defs = 40).
- Android (S1 #1/#2, S2 #3/#4/#6) and rust-core #7 are argued from code + existing tests; the
  lane suites are reported green by the handoffs because none of them exercise these paths.
- Emulator smoke is out of this node's scope.
