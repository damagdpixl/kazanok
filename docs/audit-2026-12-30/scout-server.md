# Scout report — cooker-server + cooker-tg (read-only bug hunt)

Date: 2026-12-30. Scope: `crates/cooker-server`, `crates/cooker-tg`, `infra/e2e_auth.py`
(read-only; no code edits). Workspace HEAD `dffc6af` (1.2.5). Severity follows the
2026-12-16 audit rubric: S1 blocks release/data loss, S2 before next release, S3 backlog.

**VERIFIED** = code lines in hand + either executed repro output or direct static evidence.
**SUSPECTED** = static reasoning only, intentionally not executed.

## Verification performed (evidence)

- Read `DECISIONS.md`, `KNOWNISSUES.md`, `GOTCHAS.md`, `docs/contracts.md`,
  `docs/HANDOFF-auth.md`, `D:/Ai/reports/bugs-godziny-kazanok-2026-12-16.md` §2.
- Read all 12 server sources, all 4 `cooker-tg` sources + tests, `infra/e2e_auth.py`,
  `infra/schema.sql`, migrations `0001`–`0006`, `docker-compose.yml`, `Dockerfile.server`,
  and the Android sync consumer (`android/.../data/Sync.kt`) for the sync contract check.
- SQLite repro (in-memory, exact SQL/columns from `sync.rs`/`api.rs`/`bot.rs`), output:
  - `after tombstone row (slugs, deleted_at_ms): ('borsch,soup', 111)`
  - `after re-add dish 'salad': ('salad', 'borsch,soup,salad', None)` → SR-2
  - `bot /shop rows (no deleted filter): [('Milk',)]` / `API deleted filter: []` → SR-5
  - `shopping_generate plan query sees tombstoned plan: [('salad', 'borsch,soup,salad')]` → SR-5
  - `receipt total after PATCH {store:...} recompute (was 100): 15.0` → SR-4
- `grep -rn "telegram" crates/` → no `/api/auth/telegram/verify` implementation (KI-2
  re-confirmed open).
- `cargo test -p cooker-server --bin cooker-server --offline` on this host: **not runnable** —
  MSYS `link` shadows `link.exe` (`link: extra operand ... rcgu.o`), same toolchain break as the
  2026-12-16 audit. Rust execution/regression run is left to the run's baseline node.

## Findings (prioritized)

| ID | Sev | Status | File:line | Bug | Concrete repro / evidence |
|---|---|---|---|---|---|
| SR-1 | S1 | VERIFIED | `api.rs:481`, `api.rs:230-239`; `docker-compose.yml:22-24` | `COOKER_DEV_KEY` is still accepted as the owner bearer **and** `/api/auth/dev` works in `PROD=1`, contrary to locked decision `docs/HANDOFF-auth.md:22` (#6 "disabled in PROD once email+password login works") and gotcha #5 (`:84-85`). Compose forwards `COOKER_DEV_KEY` into the prod container while setting `PROD:"1"`. | `require_auth`: `let admin = raw_bearer.filter(|v| st.cfg.dev_key.as_deref() == Some(*v));` runs regardless of `st.cfg.prod`; `auth_dev` comment says prod allowed. `.env` on this host contains a value (`grep -c '^COOKER_DEV_KEY=.' .env` → `1`). With `PROD=1 COOKER_DEV_KEY=K`, `curl -H "Authorization: Bearer K" /api/bootstrap` returns 200 as owner. |
| SR-2 | S1 | VERIFIED | `sync.rs:267-284`, `sync.rs:236-259`; `api.rs:649-674`, `api.rs:610-631` | Tombstoning a plan day does not clear/inspect `slugs`, and the next add-dish op reads `slugs` without a `deleted_at_ms IS NULL` filter. Re-adding one dish to a deleted day **resurrects every previously deleted dish** and sets `deleted_at_ms=NULL`. Whole-day delete (`slug=""`) and delete-last-dish both leave stale `slugs`; `plan_set` and sync `plan:false` both append to the stale list. | SQLite repro above: after tombstone `slugs='borsch,soup'`, adding `salad` yields `slugs='borsch,soup,salad'`, `deleted_at_ms=NULL`. Same class as KI-1 (deleted dish reappears), on the add path. |
| SR-3 | S2 | VERIFIED | `sync.rs:399`, `sync.rs:465` (`server_data`/`row_json` plan arm); consumer `android/.../data/Sync.kt:218-227` | Sync plan `data` returns only `{slug, portions}` — never `slugs` — and `slug` is overwritten by the last-added dish (`sync.rs:254`), not the first in the list. Android's `planFrom` reads `data.slugs` and falls back to `listOf(data.slug)`, so **a multi-dish day pulled or conflict-resolved from the server collapses to one dish on the phone**. Web `/api/plan` (`api.rs:562-571`) returns `slugs`; sync does not. | Push two plan ops for `2026-12-01` (`borsch`, `soup`), then `GET /api/sync/pull`: `rows[0].data` is `{"slug":"soup","portions":…}` with no `"slugs"` key; `Sync.kt:226` then sets `slugs=listOf("soup")`. No sync test asserts multi-dish `data`. |
| SR-4 | S2 | VERIFIED | `receipts.rs:319-340` (patch total), `receipts.rs:283-318` | `PATCH /api/receipts/{id}` recomputes `total` as the item sum whenever the body lacks `total`, so patching any field (e.g. `store`, `day`) **overwrites a receipt's recorded total** with `SUM(price*qty)` (0 when items empty). Separately, `items` replacement deletes then re-inserts in separate `db.with` calls (no transaction), so a mid-way failure loses items and resets `confidence` to default 1.0. | SQLite repro: receipt total 100 with items 10+5; the "no total in body" branch computes `15.0` → `UPDATE receipts SET total=15`. |
| SR-5 | S2 | VERIFIED | `bot.rs:210-233` (plan), `bot.rs:235-259` (shop), `api.rs:847-868` (`shopping_generate` plan read) | Bot `/plan` and `/shop` queries omit `deleted_at_ms IS NULL`, so **tombstoned plan days and deleted shopping items are still shown** (and shop pending count is inflated). `/plan` also reads only `p.slug`, ignoring `slugs` (multi-dish days show one dish). `shopping_generate` reads the plan row without a deleted filter, so **generating a shopping list from a date that was deleted still adds its ingredients**. | SQLite repro above: deleted shopping row returned by bot query; deleted plan row returned by the generate query. Web/API equivalents (`api.rs:563,688`) do filter. |
| SR-6 | S2 | VERIFIED | `vault.rs:64-70` | On vault refresh, a recipe removed/renamed in Obsidian runs `DELETE FROM plan WHERE slug = ?1`. In the 1.2 multi-dish model that deletes the **entire day row** when the removed recipe is the primary `slug`, even if `slugs` holds other dishes; rows where the removed recipe is non-primary keep a dangling slug. Refresh is also row-by-row, not transactional. | Code: `c.execute("DELETE FROM plan WHERE slug = ?1", [&slug])` (no `slugs` check, no list rewrite). Rename/delete a recipe note whose day has two dishes → whole day lost from `/api/plan`. |
| SR-7 | S2 | VERIFIED | `bot.rs:29-53`, `bot.rs:55-73`, `bot.rs:187-195` | Bot invite handling diverges from the API: `redeem_invite` checks only `used_by IS NULL` — it ignores `expires_at_ms` and `kind` (migration 0006), so an expired invite still redeems via `/start inv_<code>`; the invite UPDATE and the user INSERT are separate `db.with` calls (not one transaction: a failed insert burns the code); bot-created invites get `expires_at_ms=0` (never expire). Any allowed member can trigger `cmd:invite`, and codes are stamped `created_by = owner_id`. | `api.rs:380-383` enforces expiry on `/api/auth/register`; the bot path (`cooker-tg/lib.rs:250-258` → `bot.rs:34-36`) has no expiry predicate. Code quotes above. |
| SR-8 | S2 | VERIFIED (static) | `crates/cooker-tg/src/lib.rs:58-66`, `:155-173`, `:226-233`; `bot.rs:111-113`, `:151-153` | The Telegram bot token is embedded in the request URL (`.../bot{token}/{method}`). `reqwest` errors render the URL, and the error is wrapped only with `"{method}: request failed"` / `"download {path}: request failed"`, then logged with `{e:#}` by `poll_forever` and `handle`. A network/TLS/DNS blip **prints the bot token to stderr/logs**. | `with_context(|| format!("{method}: request failed"))` does not redact the source error; `eprintln!("cooker-tg: poll #{fails} failed: {e:#}")` at lib.rs:231. Given KI-3 (token already pasted in chat), log leakage compounds exposure. |
| SR-9 | S2 | VERIFIED | `api.rs:358-363`, `api.rs:393-396`, `api.rs:47-50`; `auth.rs:133-165` | `/api/auth/register` calls `st.login.allow(email)` but never `st.login.fail(email)`, so failed/unknown invite-code attempts are never counted and the limiter never trips on guessing (and per-email keying is moot when rotating emails). Duplicate email hits the `UNIQUE COLLATE NOCASE` constraint and falls through `From<rusqlite::Error>` → **500** instead of 400 "email exists". Also a successful login does not clear `failures`, so prior failures linger for the window. | `auth_register` has no `.fail(` call anywhere (grep); `INSERT INTO users ... ?` error → `ApiErr(INTERNAL_SERVER_ERROR)`. `api.rs:286` allows, `auth_login:321` fails; success path at :325-338 never clears the map. |
| SR-10 | S2 | SUSPECTED (Windows only) | `api.rs:146-150`, `api.rs:1150-1154` | Public `/assets/{*path}` rejects `..` and leading `/` but not `\`; on Windows a root-relative path (`%5CWindows%5Cwin.ini`) makes `Path::join` discard `assets_dir` (absolute/root path replaces base). `/photos/{*name}` similarly checks `/` and `..` but not `\`, and always serves `image/webp`. Linux container deployment is unaffected (backslash is an ordinary filename byte there). | Code quotes; needs a live request on a Windows-native run to confirm axum `Path` percent-decodes `%5C` (it does for `Path<String>`). Flagged suspected because not executed here. |
| SR-11 | S3 | SUSPECTED | `api.rs` handlers (`bootstrap`, `plan_get`, `shopping_get`, `sync::pull/push`, `receipts_get`, `snapshot::list`, …); `docs/HANDOFF-auth.md:95-97` gotcha #10 | Authenticated JSON responses carry no `Cache-Control: no-store, private` header; only `/api/snapshot/latest` and `/api/receipts/{id}/photo` set `no-store`. Gotcha #10 records that Cloudflare ignores `Authorization` in its cache key, so any cache rule/Cache-Everything misconfiguration can serve one user's data to another. | `grep header::CACHE_CONTROL crates/cooker-server/src` hits only `index`, `asset`, `photo_file`, `snapshot::latest`, `receipt_photo`. Severity depends on Cloudflare cache rules (hence suspected). |
| SR-12 | S3 | VERIFIED | `main.rs:73` | If the stored `auth_secret` setting is ever not valid hex, startup silently uses the hardcoded `b"cooker-fallback-secret"` to sign stateless bearer tokens — a publicly known HMAC key for the token issuer. | `let secret = hex::decode(secret_hex).unwrap_or_else(|_| b"cooker-fallback-secret".to_vec());` — code at line 73. |
| SR-13 | S3 | VERIFIED | `api.rs:795-803`, `api.rs:804-824`, `api.rs:1090-1097`; `receipts.rs:262-264` | `PATCH /api/shopping/{id}` reads `qty` via `.and_then(as_f64)`, so explicit `{"qty": null}` is ignored and a quantity can never be cleared back to `null` via the web API (gotcha: `qty: null` must flow intact); `name`/`qty` updates also skip `updated_at`. Unknown shopping/receipt ids return **500** (`QueryReturnedNoRows` → `From<rusqlite::Error>` / `anyhow` → 500) instead of 404. | Code: `if let Some(qty) = body.get("qty").and_then(|v| v.as_f64())`; `receipts::patch` returns `anyhow!("receipt {id} not found")` mapped at `api.rs:41-45` to 500. |
| SR-14 | S3 | VERIFIED | `receipts.rs:35-47`, `receipts.rs:413-424` | Receipt upload writes the file before DB insert/OCR; the orphan sweep only deletes `*.jpg` and explicitly skips `tg-*`, so abandoned `.json`/`.pdf` receipt files and failed `tg-*` downloads accumulate forever. | Orphan predicate `if name.ends_with(".jpg") && !name.starts_with("tg-") && !referenced...`; ingest writes `{hash}.{ext}` at line 36 before `call_ocr`. |
| SR-15 | S3 | VERIFIED | `snapshot.rs:106-110` | Old snapshot files are unlinked **inside** the DB transaction, before `tx.commit()`; a failed commit leaves rows pointing at deleted files (the comment claims the opposite). Filesystem unlink also runs while holding the DB mutex. | Code: `for p in &old { std::fs::remove_file(p); } tx.commit()?;`. |
| SR-16 | S3 | VERIFIED | `infra/e2e_auth.py:66-74`; `auth.rs:61-66` | The e2e "bad initData" probe never exercises HMAC rejection: any `HTTPError` is treated as pass (`print("rejected with", e.code)`), and its payload uses `auth_date=1`, which is rejected by the freshness window before the signature check. A broken HMAC check would still pass this script. | `except urllib.error.HTTPError as e: print(... )` no code assertion; `auth_date=1` fails `-300..=86_400` at auth.rs:63. |
| SR-17 | S3 | VERIFIED | `bot.rs:149-154` | Bot receipt downloads use a seconds-resolution filename (`tg-%Y%m%d%H%M%S.jpg`); two photos in the same second overwrite each other's temp file before the read/ingest, risking the wrong receipt bytes being ingested. | Code at 149-154; restarted-offset replay can also reprocess old photos (designed at-least-once). |
| SR-18 | S3 | VERIFIED | `api.rs:139-142` | Public `POST /api/diag` writes the arbitrary JSON body to stderr with no auth and no length cap (up to the 32 MB global body limit) — cheap log-spam / disk pressure vector if the public tunnel is open. | `eprintln!("diag: {body}")` with route in `public` router (`api.rs:73`). |

## By-design / owner-gated / deferred (not changed, not bugs)

- **KI-2 Telegram verify (open, deferred)** — `/api/auth/telegram/verify` still absent
  (`grep -rn "telegram" crates/` → no server endpoint; only JS SDK in `web/index.html`).
  `docs/HANDOFF-auth.md:42-68` records the correct two-secret design and forbids the broken
  nonce-as-credential draft; transport decision `O-tg-transport` is still open (DECISIONS).
- **KI-3 auth-bot token pasted in chat** — owner action (BotFather `/revoke` + `.env`), not
  re-verified live (documented, deliberately untouched). Do not print it.
- **KI-1 (closed 1.2.5)** — re-verified in current code: sync slug-less/empty delete now
  tombstones the whole day (`sync.rs:262-291`, `sync.rs:635`) and API `plan_del` does the same
  (`api.rs:657-663`); tests `plan_delete_is_a_tombstone_and_revives`,
  `plan_delete_by_slug_keeps_other_dishes`, `plan_delete_slugless_clears_day_but_slug_removes_one`
  present. Not executed here (host linker broken); baseline node runs `cargo test --workspace`.
- **K9** (`merge()` skips a key with a queued op; ISSUES-1.1) — documented deferred.
- **K11 / `GET /api/sync/state` global rev** — documented contract in `docs/contracts.md`.
- **Invite format** — `crates/cooker-tg/src/invite.rs:7` uses 6-char Crockford base32, while
  `DECISIONS.md O-invite-format` is still open (12-char base32 vs 8-char emoji) and
  `/api/auth/register` accepts any code length (its test uses a 12-char code). Additionally the
  bot's `invite_code` only accepts exactly 6 chars (`invite.rs:26-30`), so a 12-char invite
  could not be redeemed via `/start`. Owner decision pending; not changed.
- **Authorization model for members** — no role checks: any authenticated member can
  `POST /api/refresh`, upload/delete dish photos for any recipe (`api.rs:1103-1147`,
  `photos::delete` checks only `recipe_id`), and mint invites via the bot (`bot.rs:187-195`).
  `recipes`/`recipe_photos` are global (not user-scoped) by schema; whether members are trusted
  household users is an owner call.
- **Sessions without TTL** — password sessions (`sessions` table) never expire; logout revokes
  only session tokens, not 30-day stateless Telegram bearer tokens (`auth.rs:89-108`). Looks
  intentional (stateless design) but worth an owner decision.
- **Bot ignores PDF/JSON receipt documents** — `cooker-tg/src/route.rs:62-72` only routes
  `image/*` documents; its unit test asserts a `application/pdf` document is `Ignore`, while
  `receipts::ingest` supports PDF/JSON uploads from the app. Test locks the behaviour in —
  treat as by-design unless the bot should accept fiscal PDFs.
- **Single `portions` per day** — plan add overwrites `portions` with the latest dish
  (`sync.rs:256`, `api.rs:628`); schema has one `portions` column per day (0004). Known model
  limitation.
- **`receipts` not synced** — deliberate (`sync.rs:6` comment: server-authoritative).
- **Single mutexed SQLite connection, blocking rusqlite on async workers** — documented
  shortcut (`db.rs:4-5`); not a bug, but register's Argon2 hash runs inside the DB tx holding
  the mutex (`api.rs:384-392`), a latency note only reachable with a valid unused invite.
- **Documented limits** — same dish twice doubles shopping (KI-6), no lemmatiser (KI-7), OCR
  synthetic-only proof (KI-8), homelab without `/vault` (KI-9) — unchanged by design.
