# Deep review — kazanok bug-hunt working tree (2026-12-30)

Scope: full working-tree diff against `HEAD dffc6af` (`git diff HEAD`, 53 tracked files,
+2794/-538) plus untracked new files (`AndroidFixesTest.kt`, `PlanOps.kt`, `Snapshot.kt`,
`crates/cooker-core/tests/`, audit docs) and `docs/audit-2026-12-30/triage.md`, `DECISIONS.md`.
Read-only review; no code edits, no git state changes, no test suites re-run by this reviewer
(runtime claims below are from static reading of the code; the lane handoffs' own test runs
were read, not repeated).

## Verdict

**Not merge-ready.** The server, rust-core, ocr-web and build-docs lanes are largely sound, but
the android lane's `LocalStore` serialization rewrite and the bootstrap multi-dish sync path
introduce blocking defects (silent loss of the queued-op log, loss of cached stats, loss of
pre-upgrade local data, and multi-dish bootstrap dishes dropped by base_rev conflict). One
rust-core change (nutrition unweighable guard) also regresses common recipes.

Counts: **S1: 2 confirmed · S2: 4 confirmed · S3: 8 notes** (confirmed defects vs style/test notes
marked per item).

---

## S1 — must fix (data loss / core function broken)

### 1. S1 (confirmed) — `commitServer` wipes the whole queued-op log on every sync
`android/app/src/main/java/space/nazarii/kazanok/data/LocalStore.kt:97`
`setOps` stores `ops` through the reified `put` → `encodeToJsonElement(List<Op>)` → a `JsonArray`
(LocalStore.kt:65,150-151). `commitServer` then reads it with
`doc["ops"]?.jsonPrimitive?.content` (line 97). `jsonPrimitive` on a `JsonArray` throws
(ClassCastException/IllegalArgumentException in kotlinx.serialization), the `runCatching` swallows
it and returns `emptyList()`, and line 99 writes `doc["ops"] = []` minus the committed op.
Effect: on the first `applyServer` of a drain, every other queued offline edit (other days,
shopping rows, further ops in the same batch) is silently deleted. Old code stored `ops` as a
string, so `jsonPrimitive.content` happened to work; the new representation broke it. No test
calls `commitServer` (`AndroidFixesTest.kt` only tests `applySnapshot`, `planAddDay`, etc.).
Fix: decode from the element itself (`StoreJson.decodeFromJsonElement(ListSerializer(Op.serializer()), doc["ops"])`
or `decodeFromString<List<Op>>(doc["ops"]?.toString() ?: "[]")`) and add a regression test that
queues two ops, commits one, and asserts the other survives.

### 2. S1 (confirmed) — `.json`-string → JSON-element rewrite drops all pre-upgrade local data
`LocalStore.kt:146-148` (and the `put` rewrite at :150-151)
On `HEAD`, `plan`/`shopping`/`ops`/`receipts:*`/`receiptQueue` were written as **JSON strings**
(`doc.put(key, StoreJson.encodeToString(value))`). The new `get<T>` decodes
`read()[key]?.toString()`. For a legacy string value `read()[key]` is a `JsonPrimitive` whose
`toString()` returns the quoted JSON string (`"\"[{...}]\""`), which does not decode as
`List<Planned>` → `runCatching` → `fallback = emptyList()`. Effect on every installed device
upgrading from 1.2.5: `plan()` and `shopping()` come back empty, `ops()` comes back empty
(queued unsynced edits are permanently lost), `receiptQueue()` empty (queued receipt photos
orphaned). `lastRev` is a JSON number and survives, so the next pull can only repair rows the
server already has; local-only rows and unsynced ops are gone. No migration or legacy-string
branch exists, and no test feeds a `HEAD`-format `user.json`.
Fix: in `get<T>` accept both shapes (`JsonPrimitive(isString) → content`, else `toString()`), or
migrate legacy string entries on first read; add a fixture test with a `HEAD`-format document.

### 3. S1 (confirmed) — multi-dish bootstrap ops share one `base_rev` and self-conflict
`android/.../data/Sync.kt:300-315` (`bootstrapPlanOps`), used at `Sync.kt:93`;
server rule `crates/cooker-server/src/sync.rs:203-216`
`bootstrapPlanOps` emits one `plan` add op per slug, all with the same `baseRev` (the test at
`AndroidFixesTest.kt:174-187` asserts `baseRev == 7L` for both). `push_ops` applies ops
sequentially in one transaction (`sync.rs:141-143`); after the first add the key's `current`
changes, so the second op hits `current != op.base_rev` (`sync.rs:210`) and is answered
`conflict` with `data = server_data` containing only the first slug. `pushAll` then does
`applyServer` for the conflict (`Sync.kt:149-152`), overwriting the local multi-dish day with the
server's one-dish state. Net result: T-017 is not fixed — a local day `[a,b]` bootstraps to a
server and phone state of `[a]` only (and the user gets a spurious conflict toast).
Fix: chain `baseRev` (op N uses the rev returned by op N−1), or add a single full-list plan op
on the server, or have the server treat repeated adds from the same batch as sequential; the test
must assert the resulting server data, not just the op shapes.

### 4. S2 (confirmed, related to #3) — offline multi-dish adds lose earlier dishes before sync
`LocalStore.kt:83-86` (`enqueue` drops queued ops with the same entity+key) +
`Plan.kt:439-468` (`add` enqueues a single-slug payload) + `Sync.kt:133-156`
Add dish `a` then dish `b` to one day while offline: local row is `[a,b]`, `enqueue` deletes the
`a` op and keeps only the op that adds `b`. The push then sends one single-slug add, so the
server's list is `[b]` and `applyServer` overwrites the local day with `[b]` — dish `a` vanishes.
The mechanism is pre-existing, but the diff's T-004/T-017/T-021 fixes rely on it and leave
multi-dish sync broken end-to-end. At minimum the plan add payload must carry the full `slugs`
list (or `enqueue` must merge same-key plan adds), with a test covering two offline adds.

---

## S2 — must fix (regression / incorrect result)

### 5. S2 (confirmed) — `LocalStore.stats()` always returns `null` for newly written stats
`LocalStore.kt:128` vs `:131` / `:150-151`
`setStats` goes through the reified `put` → `encodeToJsonElement(MonthStats)` → `JsonObject`.
`stats()` reads `read()["stats:$month"]?.jsonPrimitive?.content`; `jsonPrimitive` on a
`JsonObject` throws, `runCatching` returns `null`. Consumers `Stats.kt:58,64` and
`Today.kt:65` therefore never see cached stats after a fetch; offline Stats/Today spending is
blank. (Legacy string-format stats only worked by accident of the old representation.)
Fix: `decodeFromString<MonthStats>(read()["stats:$month"]?.toString() ?: "")` and test
`setStats` → `stats` round-trip.

### 6. S2 (confirmed) — nutrition now returns `None` for common recipes with several to-taste lines
`crates/cooker-domain/src/nutrition.rs:58-60`
`unweighable` counts every unknown line whose `grams()` is `None` (`to_taste`, `pinch`,
`pack`, pcs without estimate), and `mostly_unweighable = unweighable * 2 >= lines` rejects at
**half** of all lines by count, independent of weight share. A normal recipe
`[Курка 200 g, Картопля 500 g, сіль за смаком, перець за смаком]` has 4 lines, 2 unweighable →
`2*2 >= 4` → all macros `None` even though 100 % of the weight is known. Same for any 2-line
recipe with one main ingredient plus salt. The existing 1-of-3 salt test still passes, which is
why the regression is invisible; the documented rule is an unknown **weight** share (≤30 %), and
a pinch of salt is not "mostly unknown". The actual T-015 case (bread by count with no weight, or
unknown bulk) is handled by the weight-share guard once an unweighable line is clearly one of few
lines or by excluding small seasoning units.
Fix: only count unweighable lines against the guard when the unit is not a seasoning
(`to_taste`/`pinch` by count should not veto when known weight dominates — e.g. keep the original
`unknown_weight / total` rule and count only `unknown` **food** lines with no weight, not
known-food seasonings), and add a 4-line 2-weighable-2-to-taste control test.

---

## S3 — notes (quality, edge cases, non-blocking; confirmed where stated)

### 7. S3 (confirmed edge) — `remove_recipe` LIKE pattern not escaped
`crates/cooker-server/src/vault.rs:79-83`: ``LIKE '%,' || ?1 || ',%'`` treats `_` and `%` in a
slug as wildcards, so a slug containing `_` (allowed by filename-based slugs) could match and
drop another recipe's slug from a plan day. Current 46 slugs are hyphen-only, so no live impact.
Escape `%`/`_` with `ESCAPE` or filter in Rust by splitting `slugs`.

### 8. S3 (confirmed edge) — `normalize_name` substring replace can corrupt longer names
`crates/cooker-domain/src/name.rs:114-115`: `.replace("krem ser", "ser")` runs on the whole
joined string, so `krem serowy` → `serowy` and `ser kremowy` → `serowy`. Low frequency; better
to fold at the token level (`tokens == ["krem","ser"]`).

### 9. S3 (confirmed behaviour change) — `перець → pieprz` reclassifies sweet/bell pepper
`crates/cooker-domain/src/data.rs:703-704`: any compound containing `перець` (e.g.
`солодкий перець`, `болгарський перець`) now resolves to black pepper (grocery/pieprz) rather
than paprika/veg; triage mentioned an optional multiword alias that was not added. No current
recipe/fixture uses bell pepper, so not a live data bug, but the mapping geometry is a known
follow-up.

### 10. S3 (test quality) — T-034 snapshot regression test does not cover the production path
`crates/cooker-server/src/snapshot.rs:196-243`: the failure test calls the new helper
`store_snapshot_row`, which never unlinks anything, so "old files still exist" is trivially true
of any helper implementation that does not unlink; the old `create` body (inline unlink before
commit) is not executed and cannot compile against the helper. The real ordering (unlink after
commit in `create`) is untested. A test driving `create` with a hook/failing commit, or asserting
the helper returns paths and `create` unlinks after `?` succeeds, would pin the fix.

### 11. S3 (test quality) — android regression tests are mostly helper/source-text checks
`AndroidFixesTest.kt:237-251` greps `Receipts.kt`/`Stats.kt`/`Shopping.kt`/`Settings.kt`/`Sync.kt`
source for `withContext(Dispatchers.IO)` and marker strings instead of exercising the
dispatcher; T-049 tests `Sync.serialized` directly, not `drain`; T-003 tests `snapshotPayload`
helper, not `Api.snapshot`; T-018 tests `shopRowKey`, not the Compose list. They fail on old code
as static assertions but do not catch the functional defects in #1–#4 (none of which the suite
covers). Same for `test_web_static.py` (OCR lane): structural regex checks on `web/index.html`,
acknowledged in the lane handoff; markers are unique in the file so they target the right
handlers, and all functional JS paths (`catch`/`finally`, input retention, key strip order) are
still only statically asserted.

### 12. S3 (confirmed doc drift in newly added file) — `docs/BUILD.md` contradicts the T-041 fix and current counts
`docs/BUILD.md:16-19`: says the 7 vault tests "return early and pass without asserting (triage
T-041)", but T-041 changed them to `#[ignore = "needs Obsidian vault"]` (lib.rs tests); and the
"78 tests — 77 passed" / "13 passed" counts predate the tests added by this same diff (server,
core, domain, tg, OCR add ~35 tests; OCR suite is now 40). Not a code defect; the live doc should
say "ignored" and not hard-code baseline counts that this change invalidates.

### 13. S3 (quality note) — `receipts::patch` total update is outside the items transaction
`crates/cooker-server/src/receipts.rs:1108-1222` (diff): item replacement is one `db.tx`, but the
recomputed `total` UPDATE (lines ~1192-1221) runs in a separate `db.with` afterwards. A failure
between them leaves new items with the old total (low probability; DB is one mutex). Folding the
total update into the same tx would make T-005 fully atomic.

### 14. S3 (style/minimal-diff) — redundant prefix condition; `verified` comment updated to new facts
`crates/cooker-core/src/lib.rs:29` (diff): `section.starts_with("бюджетні") || section.starts_with("бюджетн")`
is redundant (`бюджетні` starts with `бюджетн`); harmless. `README.md` verified comment replaces
the historical evidence line rather than appending, so the old 2026-12-16 verification record is
gone from the file (tracked in git history); acceptable but a small information loss.

---

## FINDINGS NOT BLOCKING — items checked and found sound

- **Server T-001/T-002/T-004/T-005/T-006/T-007/T-008/T-009/T-010/T-011/T-030/T-031/T-032/T-033/T-036/T-037**:
  read the diff and the surrounding code (`db.tx` rolls back on `Err`, `sync::apply` conflict rule,
  `plan_del`/`plan_set`/`sync` tombstone clearing, `redeem_invite` expiry/kind/atomic tx,
  `without_url()` on all reqwest errors, register limiter fail/clear/duplicate 400, `safe_rel_path`
  Windows component checks, `Cache-Control` only when absent, `load_or_create_secret`,
  `qty:null` handling + 404s, orphan sweep + fresh `tg-*` protection, microseconds+counter temp
  names, capped/prod-disabled `/api/diag`). No defects found in these paths. `bot.rs` test and
  `auth.rs` test compile-time/semantics look right. `sync.rs` `revision_order_beats_clock_skew`
  update matches T-004's `slug = first` rule and DECISIONS D-1.2-plan/KI-1.
- **rust-core T-012/T-014/T-038/T-039/T-040/T-041/T-042/T-043/T-044**: parser splitting, `KEEP`
  and plural-consonant guard, measure tokens, `strip_po`/ASCII hyphen, `x/х` servings, Russian
  headings, `#[ignore]` vault tests + committed fixture, `!line.unknown` package guard all match
  triage minimal fixes; existing tests preserved (the `ing()` helper now asserts single-piece to
  catch accidental splits).
- **ocr-web T-022/T-023/T-024/T-025/T-052/T-053/T-054/T-055/T-056/T-057/T-058/T-060/T-061**:
  MONEY/TOTAL_EXACT space-thousands regex and `_money` stripping, SKIP whole-word + prefix split,
  e-paragon `_grosze`/`_html_text`/raw_text/confidence, `html.unescape`, `parse_time` validation,
  multipart PDF/JSON accepted by `_source` and routed by `analyze()` (`%PDF-` / `{,[` prefix),
  negative `Content-Length`, `MOTION.loading` re-enable + gen catch, `emptyState` signature
  matches `render()` call, dev-key strip before fetch. `ocr/README.md` T-059 drift was applied
  in the working tree (unstaged) by the parent after the lane was scoped out. No defects found.
- **build-docs T-026/T-027/T-028/T-029/T-062..T-077**: `.dockerignore`/`.env.example`/`CHANGELOG`
  now present in tree; homelab compose `./vault` resolves under `DIR=/DATA/AppData/cooker` where
  `deploy_homelab.sh` runs `docker compose` and rsyncs `$DIR/vault/`; Dockerfile `--locked` +
  raw removal before `COPY --from=build`; `parse_env` reuse; `BatchMode=yes`; `fetch_photos`
  dedupe/missing-raw guard. No defects found; docs marked with `(static)`/unverified live items
  in the handoff are not contradicted by the diff.
- **DECISIONS.md**: fixes stay inside D-1.2-plan (multi-dish, tombstone-on-empty),
  D-2026-11-29-nosync (docs now state DB-only), D-1.2-invite/photos, and keep T-104 Run2
  semantics (receipt items recompute total, `shopping_generate` scope). T-079/T-080/T-094/T-096/
  T-098/T-099/T-100/T-105 untouched as required.

## Checks this reviewer could not perform (read-only scope)
- Did not execute `cargo test --workspace`, OCR pytest, `gradle testDebugUnitTest`/`assembleDebug`,
  compose `config`, or any live homelab/e2e probe; runtime/CI status is taken from the lane
  handoffs, not re-observed. Emulator smoke is outside this node.
