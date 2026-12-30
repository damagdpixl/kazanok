# Re-review — repaired kazanok working tree (2026-12-30)

Scope: re-review of the working tree after `repair-android` and `repair-rust-docs`.
Inspected `git diff HEAD -- android/app/src crates/cooker-domain README.md docs/BUILD.md KNOWNISSUES.md`
plus untracked `AndroidFixesTest.kt` and `PlanOps.kt`, against `review-deep.md`,
`review-wide.md`, server contract `crates/cooker-server/src/sync.rs`, and `DECISIONS.md`.
Read-only: no code edits, no git state changes, no test suites re-run by this node.

## Verdict

**Not merge-ready — 1 blocking S2 remains.** Both S1s (deep #1/#2 = wide #1/#2) and five of the
seven S2s are confirmed fixed in code with regression tests whose assertions fail on the old
implementation (checked statically against the pre-repair logic described in the reviews).
The nutrition unweighable guard (deep #6 = wide #7) is only partially fixed: the whitelist
approach still turns common recipes with a non-whitelisted to-taste ingredient (`олія`, `цукор`,
`олива`, …) into `None`, and it is a **new regression** relative to the pre-repair half-by-count
rule for recipes with ≥3 weighed lines plus one such to-taste line.

Repair diffs contain no secrets, no out-of-scope edits in the two repair scope sets, and no
`DECISIONS.md` contradictions (multi-dish D-1.2-plan, DB-only shopping D-2026-11-29-nosync,
KI-1 tombstone semantics all respected).

## Prior S1/S2 status

| Review item | Status | Evidence |
|---|---|---|
| deep S1 #1 / wide S1 #2 — `commitServer` wipes queued ops | **FIXED** | `LocalStore.kt:118-125` decodes via `decodeOps` (`:188-197`, `JsonPrimitive(isString)` or `decodeFromJsonElement(ListSerializer(Op.serializer()))`), drops only `opId`; regression test `AndroidFixesTest.kt:225-237` (two ops, commit one, other survives). |
| deep S1 #2 / wide S1 #1 — legacy 1.2.5 `user.json` decodes empty | **FIXED** | `LocalStore.kt:173-186` `elementText` accepts string-encoded legacy values and JSON elements; used by `get<T>` (`:173-176`), `stats` (`:153-156`), `decodeOps` (`:188-197`). Fixture test `AndroidFixesTest.kt:187-221` covers plan/shopping/ops/receipts/receiptQueue/stats/lastRev/theme and commit of one legacy op. `put` now writes JSON elements (`:178-179`), legacy reads still work. |
| deep S1 #3 / wide S2 #3 — bootstrap multi-dish self-conflict on shared `baseRev` | **FIXED** | Server contract confirmed: `sync.rs:210-215` conflict vs `:360-371` applied rev = per-key `MAX(changes.id)`; `sync.rs:168-169` requires a single `slug`, add appends (`:252-254`). Client now sends at most one op per `entity|key` per batch (`Sync.kt:154-160,188-196`), commits result and re-bases remaining same-key ops on the returned rev atomically (`Sync.kt:252-260`, `LocalStore.kt:118-124`); next batch carries the chained `baseRev`. End-to-end drain test against `FakeSyncServer` (mirrors `sync.rs`) `AndroidFixesTest.kt:283-300` asserts server + local `[borsch, soup]`, portions 2.0, zero conflicts. |
| deep S2 #4 / wide S2 #4 — offline multi-dish adds lost in `enqueue` | **FIXED** | `LocalStore.kt:87-100` collapses only same entity+key+deleted+slug for plan ops, keeping the older `baseRev`; `PlanOps.kt:27-35` per-dish `planAddOp`; `Plan.kt:105` uses it. Test `AndroidFixesTest.kt:255-279` does two offline adds and drains to server + local `[borsch, soup]`. `remove`/`add` and `setPortions` after an add remain ordered through batch chaining (`Sync.kt:188-196`, `LocalStore.kt:118-124`). |
| deep S2 #5 / wide S2 #6 — `stats()` always null | **FIXED** | `LocalStore.kt:153-156` uses `elementText` (legacy string or `JsonObject.toString()`); round-trip test `AndroidFixesTest.kt:241-251`; legacy string stats covered at `:199,211`. |
| deep S2 #6 / wide S2 #7 — nutrition guard rejects common recipes | **PARTIAL + NEW REGRESSION — blocking** | See finding S2-1. Salt/pepper case fixed with regression assertions (`crates/cooker-domain/tests/domain.rs:206-252`), but the guard is now stricter for non-whitelisted to-taste lines. |
| wide S2 #5 — stale test counts in README/BUILD/KNOWNISSUES | **FIXED (code/doc counts)** | `README.md:16,126,146,149,156,157` (106 passed / 8 ignored / 40 OCR), `docs/BUILD.md:16-19,30` (`#[ignore = "needs Obsidian vault"]`, no early-return wording), `KNOWNISSUES.md:25,64`. Static check in this tree: 114 `#[test]`/`#[tokio::test]` attrs − 8 `#[ignore]` = 106 passed, 8 ignored; OCR test defs = 40. Residual wording drift: finding S3-1. |

Prior S3 items re-checked in repair scope:
- deep #8 (`normalize_name` substring `krem ser` corrupts `krem serowy`): **FIXED** — `name.rs:122-137`
  collapses only whole token pairs; assertions in `tests/domain.rs` `cream_cheese_is_dairy`.
- deep #9 (`перець` sweet/bell pepper reclassification): **FIXED** — `data.rs:703-707` multiword
  aliases + `name.rs:111-121,142-154` longest multiword alias; assertions in
  `tests/domain.rs` `black_pepper_is_grocery_and_paprika_is_veg`.
- deep #12 (`docs/BUILD.md` T-041 wording/counts): **FIXED** (same lines as wide S2 #5).
- deep #13, #14 and review-wide #8–#14: unchanged, outside the two repair scopes (recorded as
  S3-2..S3-4 below).

## Findings

### S2-1 (blocking, new regression) — nutrition major-unweighable guard vetoes any non-whitelisted to-taste line
`crates/cooker-domain/src/nutrition.rs:13-27,61-67,78-80`

- `major_unweighable` is incremented for **every** line with `weight.is_none()` unless the food is
  one of eight whitelisted keys (`sol, pieprz, przyprawy, soda, cynamon, bazylia, koperek, natka`)
  and the unit is `to_taste`/`pinch` (`:13-27, :61-67`); `enough` now requires
  `major_unweighable == 0` (`:78-80`).
- Common known foods outside the whitelist still reach that branch, e.g. `олія → olej`
  (`data.rs:692`, macros `data.rs:571`), `олива → oliwa` (`data.rs:570`), `цукор → cukier`
  (`data.rs:687`, macros `data.rs:562`).
- Concrete regression vs pre-repair code: `[Курка 200 г, Картопля 500 г, Цибуля 100 г, Олія за
  смаком]` → 4 lines, 1 non-seasoning to-taste line. Old rule `unweighable*2 >= lines` = `2 >= 4`
  false and `unknown_weight/total = 0` → `Some`. New code: `major_unweighable = 1` → `None`, even
  though 100 % of weight is known. Same for any recipe with ≥3 weighed ingredients plus
  `олія/олива/цукор за смаком`.
- The review's requested rule (deep #6 / wide #7) was to count only unknown **food** bulk lines
  with no weight, not to whitelist eight seasonings; the current list still misses common cooking
  to-taste staples.
- Existing tests only cover `сіль`/`перець` (`tests/domain.rs:217-236`) so the regression is not
  caught. Fix direction (for the fixer, not applied here): count a line as major only when the
  food is unknown, or treat all `to_taste`/`pinch` units as non-bulk (or whitelist by unit) and
  add a control with `Олія за смаком`.

### S3-1 (doc wording, residual of wide S2 #5) — README still shows the vault mount as `rw`
`README.md:50` says "the vault folder → `/vault` **rw**", contradicting `README.md:65-67` and
`infra/README.md` (app treats the vault as read-only, D-2026-11-29-nosync). Non-blocking wording
drift; the repair updated the test counts but not this line.

### S3-2 (out of repair scope, still open) — `receipts::patch` total update outside the items tx
Deep #13 (`crates/cooker-server/src/receipts.rs`): unchanged; server lane not re-reviewed here.

### S3-3 (out of repair scope, still open) — redundant prefix condition in cooker-core
Deep #14 (`crates/cooker-core/src/lib.rs:29`): unchanged; cooker-core was not in repair scope.

### S3-4 (backlog, unchanged) — review-wide S3 #8–#14 server/core items
ASCII " - " fallback (`cooker-core/src/lib.rs:429-431`), `receipts::prune` suffix check
(`receipts.rs:439-460`), bot invite burn (`bot.rs:44-50`), `vault::remove_recipe` swallowed row
errors (`vault.rs:79-88`), `/photos/{*name}` nested path (`api.rs:1241-1245`), `shopping_patch`
qty coercion (`api.rs:872-884`), qty-first comma split. All unchanged; deferred/backlog, not
touched by the repair nodes.

## Checks and limits of this node

- Static verification only: all fix evidence above is from the current working tree plus the
  server contract source; no `cargo test`, `gradle testDebugUnitTest`/`assembleDebug`, or pytest
  was re-run here. Counts were verified by static grep (114 test attrs, 8 ignored, 40 OCR defs),
  matching the handoffs' reported Docker/Gradle/pytest runs.
- No secrets in the repair diff; no `DECISIONS.md` contradiction found.
- Emulator smoke is outside this node.
