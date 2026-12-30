# Fix report — server lane (kazanok-bughunt-1230/fix-server)

Scope: `crates/cooker-server/`, `crates/cooker-tg/` only. 17 CONFIRMED server T-items fixed
(T-001, T-002, T-004, T-005, T-006, T-007, T-008, T-009, T-010, T-011, T-030, T-031, T-032,
T-033, T-034, T-036, T-037). KI-2 / T-094, T-080, T-096, T-099, T-100 left untouched
(owner-gated); no version bumps; DECISIONS.md semantics kept (multi-dish plan model, sync LWW).

## VERIFY (Docker, rust:1.99-bookworm)

Command (via `D:/Ai/scripts/win/winproc.py run --mem-mb 4096`, hidden):
`docker run --rm -v D:/Ai/projects/cooker:/src -w /src -e CARGO_TARGET_DIR=/tmp/target rust:1.99-bookworm cargo test -p cooker-server -p cooker-tg`

Result: **RC 0** —
- `cooker-server` bin unit tests: **44 passed, 0 failed, 0 ignored**
- `cooker-tg` lib unit tests: **16 passed, 0 failed, 0 ignored**
- `cooker-tg` tests/live.rs: 0 passed, 1 ignored (pre-existing live smoke)
- doc-tests: 0
Total: **60 passed, 0 failed, 1 ignored** (baseline was 77 workspace; server-tg lane now +8 server and +1 tg tests).

## Per-T changes and regression tests

| T | Change | Regression test(s) | Fails on old code |
|---|---|---|---|
| T-001 | `api.rs::require_auth` only accepts `COOKER_DEV_KEY` as bearer when `!st.cfg.prod`; `auth_dev` returns 404 in prod. | `api::tests::prod_rejects_dev_key_and_dev_route` (prod harness: bearer key → 401, `/api/auth/dev` → 404, real session still 200); existing non-prod `logout_revokes_the_session_but_the_dev_key_still_works` stays green. | old: key bearer 200, dev route 200 |
| T-002 | `sync.rs` plan add reads `deleted_at_ms` and starts an empty list when tombstoned; tombstone paths (sync + `api.rs::plan_del`) clear `slugs`/`slug`. | `sync::tests::plan_tombstone_does_not_resurrect_deleted_dishes` (borsch+soup, whole-day delete, add salad → `slugs==["salad"]`, `slug=="salad"`); `api::tests::plan_add_after_delete_starts_a_fresh_day` (same via `POST/DELETE /api/plan`). | old: resurrected `borsch,soup,salad` |
| T-004 | `sync.rs` `server_data`/`row_json` plan arms select `slug, slugs, portions, deleted_at_ms` and emit `{slug: first, slugs: [...], portions}` via `plan_data`; push add and `api.rs::plan_set` store `slug = list[0]`; pre-0004 rows with empty `slugs` fall back to `[slug]`. | `sync::tests::plan_sync_data_carries_all_slugs` (push borsch+soup: push result, pull row, conflict response all carry `slugs==["borsch","soup"]`, `slug=="borsch"`); `api::tests::plan_add_after_delete_starts_a_fresh_day` asserts stored `slug=="borsch"` for borsch+soup. Updated pre-existing `sync::tests::revision_order_beats_clock_skew` expected `slug` from `"soup"` (old last-dish rule) to `"borsch"` + `slugs==["borsch","soup"]`, matching triage T-004. | old: no `slugs` key; `slug` was last added |
| T-005 | `receipts.rs::patch`: items replacement is one `db.tx` (delete + inserts atomic), carries existing per-line `confidence` by name (or body value), preserves OCR scores; `total` updates only when body has `total`, or recomputes from items only when `items` supplied, otherwise stored total untouched (Run2 item-edit recompute kept). | `receipts::tests::patch_keeps_total_on_metadata_edits_and_recomputes_for_items` (total 100 + items 10+5: `{store}` keeps 100; `{total:50}` → 50; `{items:[...]}` → 10, confidence 0.5 preserved for "A", 1.0 default for "C"). | old: `{store}` clobbered total to 15; confidence reset to 1.0 |
| T-006 | `bot.rs::plan_text` filters `p.deleted_at_ms IS NULL` and renders every dish title of the day (slugs split, fallback slug); `bot.rs::shop_text` rows + pending count filter `deleted_at_ms IS NULL`; `api.rs::shopping_generate` plan read filters `deleted_at_ms IS NULL`. `plan_text`/`shop_text` now take `&Db` for testability. | `bot::tests::plan_and_shop_text_ignore_tombstones_and_show_all_dishes` (multi-dish day shows "Борщ, Суп"; tombstoned day/item excluded; pending count "(1)"); `api::tests::shopping_generate_skips_tombstoned_days` (tombstoned day generates [] and control live day generates items). | old: tombstoned day/item shown; only first dish in /plan; tombstoned day generated shopping |
| T-007 | `vault.rs`: extracted `remove_recipe(db, slug)` — one `db.tx`: delete recipe, select plan rows matching `slug`/`slugs`, drop only that slug; update `slugs`+`slug=list[0]`, tombstone when list empties (never hard-delete); `refresh` cleanup loop calls it. | `vault::tests::removing_a_recipe_only_drops_that_dish_from_a_day` (borsch,soup day → soup; single-borsch day tombstoned with `slugs=""`; unrelated day untouched; removing soup tombstones day, row count stays 1). | old: `DELETE FROM plan WHERE slug=?` removed whole day row / left dangling slugs |
| T-008 | `bot.rs::BotStore::redeem_invite` one `db.tx`: `UPDATE invites ... WHERE used_by IS NULL AND kind='user' AND (expires_at_ms=0 OR expires_at_ms>=now_ms)`; user INSERT in same tx; returns true only if both succeed. Bot-created invites keep `expires_at_ms=0`. | `bot::tests::redeem_invite_checks_expiry_and_is_atomic` (expired and kind='owner' refused with no user row and invite unused; valid code → true, user row + used_by set; second redeem false). | old: expired accepted; no kind check; non-atomic |
| T-009 | `cooker-tg/src/lib.rs`: request/body/download errors use `reqwest::Error::without_url()` via `map_err`, so the `/bot<token>/` URL never appears in errors/logs; method/path still named. | `cooker-tg` `tests::request_errors_do_not_leak_the_bot_token` (alarmer connection error to `127.0.0.1:1` for `get_me` and `download_file`: `{err:#}` has no token substring, still contains method/path). | old: `with_context` Display included URL with token |
| T-010 | `api.rs::auth_register`: `st.login.fail(&email)` on weak-password/duplicate/bad-code rejections (not on 429); `st.login.clear(&email)` on successful register and login (`auth.rs::LoginLimiter::clear` added); duplicate email pre-checked in tx plus UNIQUE-constraint mapped to 400 "email exists" (never 500). | `api::tests::register_duplicate_is_400_and_bad_codes_are_rate_limited` (dup email fresh invite → 400; 10 bad codes → 429 on 11th; 9 failures + successful login + 1 fail still allowed); `auth::tests::login_limiter_blocks_the_sixth_failure` extended with `clear`. | old: dup 500; bad codes never counted; no clear |
| T-011 | `api.rs`: extracted `safe_rel_path` rejecting `..`, `\`, leading `/`, empty and non-`Normal` components; used by `/assets/{*path}` and `/photos/{*name}` (Windows `Path::join` root-discard guard). | `api::tests::path_guard_rejects_traversal_variants` (`\..\..\Windows\win.ini`, `\Windows\win.ini`, `..%2Fsecret`, `../secret`, `dishes/../../secret`, `/etc/passwd`, "" rejected; `dishes/borsch.webp`, `credits.json` accepted). | old guards accepted backslash forms (Windows-only runtime; static test) |
| T-030 | `api.rs::require_auth` sets `Cache-Control: private, no-store` on protected responses that don't already set a header (handlers' stricter headers like snapshot "no-store"/receipt-photo kept; public asset routes untouched). | `api::tests::authenticated_api_responses_are_not_cacheable` (bootstrap/plan/shopping/sync/pull/receipts all `private, no-store`; `/assets/...` still `public, max-age=604800, immutable`). | old: no header on authenticated JSON |
| T-031 | `auth.rs::load_or_create_secret(&Db)` replaces hardcoded fallback in `main.rs`: generates+persists 32-byte hex on first boot; invalid/empty stored hex returns an error (startup fails), never `cooker-fallback-secret`. | `auth::tests::stored_secret_must_be_valid_hex` (absent → 32 bytes persisted+reused, ≠ fallback; invalid hex → Err). | old: used hardcoded key silently |
| T-032 | `api.rs::shopping_patch`: `qty` presence handled (`null` → SQL NULL, number → value), `name`/`qty` updates touch `updated_at`, unknown shopping id → 404; `api.rs::receipts_patch`/`receipts_delete` pre-check existence → 404 (was 500/200-false). | `api::tests::shopping_patch_qty_null_and_not_found_are_handled` (qty:null → null + updated_at moves; unknown shopping PATCH, receipt PATCH/DELETE → 404). | old: qty:null ignored, updated_at stale, 500/ok:false |
| T-033 | `receipts.rs::prune` orphan sweep covers `.jpg/.jpeg/.png/.pdf/.json` regardless of who created them, and stale `tg-*` temp files (>1 h old) with no referencing row; fresh `tg-*` and referenced files kept. | `receipts::tests::prune_sweeps_all_receipt_extensions_and_stale_temp_files` (orphan.pdf/orphan.json/stale tg-* removed; fresh tg-* and referenced jpg kept). | old: only non-tg `.jpg` swept; pdf/json/tg accumulated |
| T-034 | `snapshot.rs`: extracted `store_snapshot_row` (insert + retention delete + commit, returns old paths); `create` unlinks old files *after* the commit, logs unlink errors without failing the request. | `snapshot::tests::failed_commit_keeps_old_snapshot_files` (injects a deterministic COMMIT failure via a deferred FK on a raw test connection: old files still exist); `snapshot::tests::committed_snapshot_returns_old_paths_for_caller_cleanup` (success: old paths returned post-commit, unlink is caller's job). Note: the failure-injection test targets the extracted helper (old code unlinked inline before commit). | old: unlinked inside tx before commit |
| T-036 | `bot.rs`: `tg_temp_name()` uses microseconds + process atomic counter, so same-second photos never collide; temp file removed after `ingest` reads it. | `bot::tests::tg_temp_names_do_not_collide` (two consecutive names distinct, both `tg-*.jpg`). | old: second-resolution name collided |
| T-037 | `api.rs::diag`: disabled in prod (404, no log); non-prod log line truncated to `DIAG_CAP=2048` chars via `diag_line`. | `api::tests::diag_line_is_capped` (5000-char body → len `diag: ` + 2048, prod → None); `api::tests::diag_is_disabled_in_prod_and_accepts_non_prod` (prod POST → 404; non-prod 1 MB body → 204). | old: full unbounded body printed, prod enabled |

## Files changed

- `crates/cooker-server/src/api.rs` — T-001, T-002, T-004 (plan_set), T-006 (shopping_generate), T-010, T-011, T-030, T-032, T-037 + tests.
- `crates/cooker-server/src/auth.rs` — `LoginLimiter::clear`, `load_or_create_secret`, tests (T-010, T-031).
- `crates/cooker-server/src/bot.rs` — T-006, T-008, T-036 + tests.
- `crates/cooker-server/src/main.rs` — T-031 wiring.
- `crates/cooker-server/src/receipts.rs` — T-005, T-033 + tests.
- `crates/cooker-server/src/snapshot.rs` — T-034 + tests.
- `crates/cooker-server/src/sync.rs` — T-002, T-004 + tests (and updated one existing test to the T-004 `slug=first` rule).
- `crates/cooker-server/src/vault.rs` — T-007 + test.
- `crates/cooker-tg/src/lib.rs` — T-009 + test.
- `docs/audit-2026-12-30/fix-server.md` — this report.

## Open / caveats

- T-011 is Windows-only at runtime (Linux container never joins backslashes); covered by a pure helper unit test, not an HTTP test.
- T-034's commit-failure test uses a test-local SQLite schema with a deferred FK to force a real COMMIT error; the production schema's `snapshots` FK is not deferrable, so the HTTP path is still covered by the existing roundtrip/retention test plus the helper success test.
- T-001 changes prod behaviour per HANDOFF-auth #6: `COOKER_DEV_KEY` no longer authenticates in prod (owner should be told; `docker-compose.homelab.yml` still forwards the key — deploy config is out of lane and owner-gated).
- Did not implement KI-2/telegram verify (owner-gated), did not touch T-080 dedupe or T-096 invite format (NEEDS-OWNER), no version bump.
- No git commit/checkout/reset/stash performed; my scope files staged by name only.
