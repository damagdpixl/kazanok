# Kazanok Android 1.1 — plan

Date: 2026-12-01. Inputs: `HANDOFF-kazanok-1.1.md`, `docs/HANDOFF-auth.md`,
`docs/PLAN-android-1.0.md`, `ROADMAP.md`, and the code itself. Every "verified" line below was
read or run on 2026-12-01, not recalled.

Target: the 1.1 release of the native Android client plus the Rust server. The theme is **two
devices, one account, no silent data loss**; invites and Telegram make a second account possible
without email infrastructure.

## Owner decisions (2026-12-01)

| # | Decision |
|---|---|
| 1 | Invite code keeps the **existing 6-char Crockford** format (`inv_AB12CD`) — the bot already mints and redeems it |
| 2 | Telegram delivery for the auth bot is a **webhook** on `kazanok.nazarii.space` |
| 3 | Receipt upload limit is **32 MB** (photo or PDF), downscaled before OCR |
| 4 | Sync conflicts are shown as a **toast when a local edit is overwritten** |
| 5 | Build order: **sync foundation → Android sync → invites/Telegram → async OCR** |

Auth bot verified 2026-12-01 with `getMe`: `@Kazanok_auth_bot`, id `9254398860`, name `Kazanok_auth`.
The token and username now live in `.env` as `KAZANOK_AUTH_BOT_TOKEN` / `KAZANOK_AUTH_BOT_USER`
(replacing the shared `@GodzinyWyplaty_auth_bot`). The old shared-bot row is no longer used by
Kazanok.

**Security follow-up:** the new token was pasted into chat, so it is exposed to every transcript
copy. Rotate it in `@BotFather` (`/revoke`) before the 1.1.0 release, then replace one line in
`.env`. No code change is needed.

## Execution status — 2026-12-02 (read before touching code)

P1 code exists in the working tree, uncommitted, and **does not compile**. Verified by
`cargo test -p cooker-server --no-run`: 20 errors, two root causes.

| # | Blocker | Location | Fix |
|---|---|---|---|
| 1 | `ApiErr` has no `Debug`, so every `.unwrap()` in the new tests fails (18 errors) | `api.rs:27` | `#[derive(Debug)]` on `ApiErr` |
| 2 | `Db::tx<T, E>` leaves `E` unconstrained when the closure returns `Ok(())` (2 errors) | `api.rs:784` (closure at `api.rs:731`), `sync.rs:146` (closure at `sync.rs:134`) | annotate the closure: `\|tx\| -> Result<(), ApiErr>` / `-> Result<(Vec<Value>, i64), ApiErr>` |

Uncommitted P1 work: `sync.rs` (new, 7 tests), `db.rs` (`tx`, `now_ms`, migration 0003, version 3),
`api.rs` (3 sync routes + 256 KB body limit, `plan` tombstones, `shopping.cid`, `shopping_generate`
diff-and-patch), `main.rs` (`mod sync`), `infra/migrations/0003_sync.sql`.

Order of work from here — each step ends green before the next starts:

1. **P1 green** — ✅ done 2026-12-07: `#[derive(Debug)]` on `ApiErr`, explicit `Db::tx` closure return
   types, `revision_order_beats_clock_skew` rewritten (a direct SQL write is itself a logged change).
   `cargo test --workspace` → 70 tests, 0 failures.
   **Critic verdict FIX-FIRST** (`reports/council/1.1-sync-critic.md`): `pull_rows` returns the global
   `MAX(changes.id)` as the cursor while `rows` is page-limited, so a truncated page silently skips
   every key below the max — reproduced with `limit=1` (2 of 3 days never delivered). Fix: cursor =
   last row id in the page; add `pull_pages_do_not_skip_rows`. Do this before P2.
2. **P2 Android client** — ✅ done 2026-12-07: one op log with per-key coalescing, `lastRev`/`accountId`
   in the document, UUIDv7 `cid`, push-then-pull drain on cold start and per edit, conflict toast +
   `files/conflicts/`, account-switch wipe, Settings sync card. Verified on emulator-5554 against a
   1.1 server on a throwaway DB: push → `rev 2`, pull → `lastRev 2`, stale push → conflict, local row
   saved, next drain `ops: 0`, `lastRev: 3` (`reports/1.1-sync-qa.md`). Two test-only edits
   (`Api.BASE`, `usesCleartextTraffic`) were reverted; `assembleRelease` is green.
   Repo fix: `.gitignore` `data/` → `/data/` — the pattern was ignoring the whole Android client
   source layer `android/.../kazanok/data/` (Api/Sync/LocalStore/Models/TokenStore/Seed were never
   committed).
3. **P3 invites** — `POST /api/auth/register`, `kind`/`expires_at_ms` on `invites`, `used_by` after the
   user insert, bot mint gated to `owner`/`admin`.
4. **P4 Telegram webhook** — `tg_nonces`/`tg_updates`, `nonce + device_secret`, `setWebhook` on boot.
   Blocker before release: rotate the token pasted in chat via BotFather `/revoke`, one `.env` line.
5. **P5 receipts** — 32 MB cap, `receipt_jobs` + 2 s worker, `202` + `GET /api/receipts/{id}`.
6. **P6 release** — `versionCode 3`, CHANGELOG, APK to GitHub Releases, post-release QA on the homelab build.

Not started at all: P2, P3, P4, P5. Do not report 1.1 as done on the strength of P1.

## Verified facts this plan is built on

| # | Fact | Evidence |
|---|---|---|
| 1 | Baseline tests are green: server 12/12, bot crate 15/15 | `cargo test -p cooker-server`, `cargo test -p cooker-tg`, 2026-12-01 |
| 2 | `db::now()` is **local-time** RFC3339; there is no UTC/millisecond clock helper | `crates/cooker-server/src/db.rs:137` |
| 3 | `plan` is `(user_id, day)` PK with **no** `updated_at`; delete is a hard `DELETE` | `infra/migrations/0001_multi_user.sql:23-33`, `api.rs:plan_del` |
| 4 | `shopping` / `pantry` / `receipts` carry a TEXT `updated_at` in local RFC3339 | `0001_multi_user.sql:52-69`, `receipts` |
| 5 | There are **no** `/api/sync/*` endpoints; the client only pushes per-entity ops | `api.rs:router`, `android/.../data/Sync.kt` |
| 6 | The bot long-polls (`poll_forever`) and already has `/invite`, 6-char Crockford, `invites` table | `crates/cooker-tg/src/invite.rs`, `bot.rs:76` |
| 7 | `receipts_post` is **synchronous**: the HTTP request waits for OCR (up to 180 s) | `api.rs:848`, `receipts.rs:138` |
| 8 | OCR rejects files over **8 MB**; the pipeline downscales to 1600 px | `ocr/pipeline.py:27`, `ocr/server.py:67` |
| 9 | Cloudflare's proxy read timeout is 100 s, so a slow OCR can return 524 with no receipt row | known CF limit; `receipts_post` waits inline |
| 10 | Android is a single `:app` module: JSON document store, per-entity op queues, no Room/WorkManager/Ktor | `android/app/build.gradle`, `LocalStore.kt`, `Sync.kt` |
| 11 | The auth bot exists and answers `getMe`; the local `.env` had the old shared bot | run 2026-12-01, `.env` key check |
| 12 | `reports/council/` is gitignored; `HANDOFF-*.md` is now gitignored too | `.gitignore` |
| 13 | The owner row is `id = tg_id = 485547096`, `tg_id NOT NULL`, email set | live DB read, 2026-12-01 |
| 14 | `users.id` is `AUTOINCREMENT` after 485547096; one unused invite exists | `0001_multi_user.sql`, live DB read |

## Scope

**In 1.1**

1. Server-side sync for `plan` and `shopping`: client ids, server revisions, tombstones, idempotent
   push, cursor pull, per-user isolation.
2. Android client: one op log, UUIDv7 client ids, pull-on-start, conflict toast, last-sync line.
3. Registration by invite code for email+password accounts; invite TTL, single use, email channel.
4. Telegram device confirmation and password reset through `@Kazanok_auth_bot` (webhook), using the
   `nonce + device_secret` design from `HANDOFF-auth.md` — **not** the nonce-only draft.
5. Receipt intake: 32 MB cap, async OCR (202 + poll), ownership checks on photo deletion.

**Out of 1.1** (explicit, so nobody re-opens it mid-build)

- Syncing recipes, pantry, stats, settings: recipes are still a shared read-only base, pantry has no
  Android screen, stats are derived, settings are device-local.
- Room, WorkManager, Ktor, a second Gradle module.
- Personal recipes, recipe photo quotas, the household shared list.
- QR code rendering for invites: 1.1 ships a share sheet with the link and the 6-char code; QR waits.
- The home-screen widget / quick-add tile (ROADMAP backlog #17).
- Web-client login; the web keeps the dev key until it gets its own login screen.

## Pre-committed position (written before the voices ran)

1. **Sync is not blind last-write-wins.** The server assigns the only order that matters —
   `changes.id`, a per-database monotonic integer. A client push carries `base_rev`, the revision it
   last saw for that row; a stale `base_rev` is rejected with the current server row instead of
   silently overwriting it. Wall clocks never decide.
2. **Only `plan` and `shopping` are bidirectional.** `plan` has a natural key (`day`), `shopping`
   gets a client-generated `cid`; neither needs a rebuilt integer PK. Receipts do not enter the
   sync log at all: OCR creates them server-side and `GET /api/receipts` is already authoritative.
3. **No Room, no WorkManager.** The existing atomic JSON store already survives a kill; 1.1 adds a
   single append-only op log and a `last_rev` cursor. Push runs on app start, after each edit and on
   a manual retry; pull runs on start and screen resume.
4. **Invites reuse the 6-char Crockford code.** New work is TTL, single-use semantics for the email
   channel, and an invite screen — not a new alphabet.
5. **The auth bot moves to a webhook; the Cooker bot keeps polling.** Two bots, two transports, no
   shared loop.

**Main risk I accept:** a toast on every overwritten local edit can become noise if the same account
edits one row on two devices within seconds. Mitigation: the toast is per conflict response, not per
pull, and the Settings screen keeps the durable last-sync line.

## P1 — Server sync foundation

### Schema (`infra/migrations/0003_sync.sql`)

```sql
-- One order for every edit: an append-only log. LWW is defined by `id`, never by a phone clock.
CREATE TABLE changes (
  id         INTEGER PRIMARY KEY AUTOINCREMENT,
  user_id    INTEGER NOT NULL,
  entity     TEXT    NOT NULL,           -- 'plan' | 'shopping'
  entity_key TEXT    NOT NULL,           -- plan: day; shopping: cid
  op         TEXT    NOT NULL,           -- 'put' | 'delete'
  at_ms      INTEGER NOT NULL
);
CREATE INDEX idx_changes_user ON changes(user_id, id);

-- Idempotency: a retried batch must not apply twice.
CREATE TABLE sync_ops (
  user_id INTEGER NOT NULL,
  op_id   TEXT    NOT NULL,
  result  TEXT    NOT NULL,              -- the JSON result returned the first time
  at_ms   INTEGER NOT NULL,
  PRIMARY KEY (user_id, op_id)
);

ALTER TABLE plan     ADD COLUMN updated_at_ms INTEGER NOT NULL DEFAULT 0;
ALTER TABLE plan     ADD COLUMN deleted_at_ms INTEGER;
ALTER TABLE shopping ADD COLUMN cid TEXT;
ALTER TABLE shopping ADD COLUMN deleted_at_ms INTEGER;

UPDATE shopping SET cid = 'srv-' || id WHERE cid IS NULL;
UPDATE plan SET updated_at_ms = CAST(strftime('%s','now') AS INTEGER) * 1000;

CREATE UNIQUE INDEX idx_shopping_cid ON shopping(user_id, cid);
CREATE INDEX idx_plan_live     ON plan(user_id, day)     WHERE deleted_at_ms IS NULL;
CREATE INDEX idx_shopping_live ON shopping(user_id, cid) WHERE deleted_at_ms IS NULL;
```

`invites` gains the email channel and a TTL (see P3); `receipt_jobs` arrives in P5.

**Scope of the log: `plan` and `shopping` only.** Receipts are created server-side by OCR and the
existing `GET /api/receipts` already returns the authoritative list, so putting them in `changes`
buys nothing in 1.1 and would force retention pruning to emit tombstones. The list endpoint drops a
pruned receipt; no sync row is involved.

### Triggers

Triggers, not handler code, write the log — a forgotten `INSERT INTO changes` is a silent lost
update. Millisecond timestamps come from SQLite so a trigger needs no Rust:

```sql
CREATE TRIGGER plan_ai AFTER INSERT ON plan BEGIN
  INSERT INTO changes(user_id, entity, entity_key, op, at_ms)
  VALUES (NEW.user_id, 'plan', NEW.day,
          CASE WHEN NEW.deleted_at_ms IS NULL THEN 'put' ELSE 'delete' END,
          CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER));
END;
-- plan_au: same body on UPDATE
-- shopping_ai / shopping_au: entity 'shopping', key NEW.cid, op by deleted_at_ms
-- shopping_ad: entity 'shopping', key OLD.cid, op 'delete'  (safety net; handlers soft-delete)
```

`shopping_ad` matters: `shopping_generate` hard-`DELETE`s today, and with no delete trigger another
device keeps the rows and re-pushes them under new cids. The P2 fix removes the hard delete; the
trigger stays as the belt-and-braces path.

### API

```
GET  /api/sync/state                 -> {"rev": 57, "server_ms": 1764...}
GET  /api/sync/pull?since=<rev>&limit=200
     -> {"rev": 57, "more": false,
         "rows": [{"entity":"plan","key":"2026-12-01","rev":56,"deleted":false,
                   "data":{"slug":"borsch","portions":2}},
                  {"entity":"shopping","key":"0193...","rev":55,"deleted":true,
                   "data":null}]}
POST /api/sync/push
     {"ops":[{"op_id":"01J...","entity":"plan","key":"2026-12-01","base_rev":42,
              "deleted":false,"data":{"slug":"borsch","portions":2}}]}
     -> {"rev":58,"results":[{"op_id":"01J...","status":"applied","rev":58,"data":{...}},
                             {"op_id":"01J...","status":"conflict","rev":57,"data":{...}}]}
```

Rules:

- `pull` selects the **latest change per key** where `changes.id > since`, ordered by `id`, limited;
  one row per key. Rows and cursor come from **one** `db.with` closure: `rev` is
  `MAX(changes.id) WHERE user_id = ?` at that instant (0 when the user has no changes). Computing
  the cursor in a second lock acquisition lets a concurrent push advance it past an unseen change,
  and a global max leaks other accounts' write volume.
- `push` runs one transaction per batch. For each op: if `sync_ops` has the `op_id`, return the
  stored result; else compare `base_rev` with `COALESCE(MAX(changes.id) for that key, 0)`. On a
  match, apply the write (upsert / tombstone), let the trigger log it, store the result and return
  the new rev. On a mismatch, write nothing and return the server row.
- **`Db::tx(&self, f)` is new and required.** `Db::with` takes the mutex per call (`db.rs:35-37`),
  so a batch written through several `with` calls is not atomic no matter what the test asserts.
  `tx` grabs the mutex once, opens `unchecked_transaction`, commits on `Ok`, rolls back on `Err`;
  push, invite redemption, generation and the OCR job claim all use it.
- Body cap on `/api/sync/push` is `DefaultBodyLimit::max(256 * 1024)`, at most 50 ops per batch;
  a key over 200 chars, an unknown entity or an unknown recipe slug is `400`, never dropped.
- `base_rev = 0` means "new row". A conflict on `base_rev = 0` means somebody else created it first.
- `plan` writes stay compatible with the 1.0 client: `plan_get` filters `deleted_at_ms IS NULL`, and
  `plan_del` becomes an `UPDATE ... SET deleted_at_ms = ...` instead of `DELETE`.
- **Revive is explicit.** `plan_set`'s upsert sets `deleted_at_ms = NULL` next to `slug`/`portions`;
  without it the tombstone survives the write, `plan_get` keeps hiding the day and `plan_au` re-logs
  `delete` — a deleted day would be dead forever (Critic, l.180 vs `api.rs:495`).

### Tests (Rust)

| Test | Asserts |
|---|---|
| `push_is_idempotent` | the same `op_id` twice yields one row and identical results |
| `stale_base_rev_conflicts` | no write, server row returned, rev unchanged |
| `pull_is_user_scoped` | user B never sees user A's changes, even with `since=0` |
| `plan_delete_is_a_tombstone` | pull returns `deleted:true`; a later set revives the day |
| `revision_order_beats_clock_skew` | writing `updated_at` backwards does not reorder edits |
| `batch_is_atomic` | a bad op leaves the whole batch unapplied |

## P2 — Android sync client

### Data shape

- `PlanRow(day, slug, portions, rev)` and `ShopRow(id, cid, name, qty, unit, done, rev)` —
  `cid` is generated once per row (`UUIDv7` as lowercase hex, ~15 lines, no dependency).
- `Op(opId, entity, key, baseRev, deleted, payload, createdAt)` in a single `ops` array; the
  `planOps`/`shopOps` queues collapse into it. The receipt upload queue is a different thing
  (pending photos) and stays where it is.
- **One op per key.** Appending an op drops any queued op with the same `entity + key` and keeps the
  older `baseRev`; a second tap on the same row must not queue a batch the server rejects piecemeal.
- `lastRev: Long` and `accountId: Long` in the JSON document.

### Flow

```
edit → write local row (optimistic) → append Op(baseRev = row.rev)
           ↓
Sync.drain(): push ≤50 ops → apply results (applied: set rev; conflict: replace row + toast)
           → pull since lastRev → merge rows (deleted → remove) → save lastRev
```

Merge rule: a pulled row wins over a local row **only when the local row has no pending op** for the
same key; otherwise the op is pushed first and the server decides. This is what keeps the
"user typed it" case from being overwritten by its own echo.

**First sync after the upgrade is a special case.** Live prod currently has 2 plan rows and **0
shopping rows** while the phone holds 29 (verified 2026-12-01); a plain pull would leave them
stranded and a plain `base_rev=0` push would toast away the local plan days that collide. So when
`lastRev` is absent: pull once, then for every local row append an op with `baseRev = server rev of
that key` (0 when the key is new), and write the server's version of a colliding row to
`files/conflicts/` before pushing. The phone's state is the one the owner has been using; it wins
the bootstrap, visibly.

- Drains run on cold start and when a screen resumes; an edit only schedules a **push** (debounced
  500 ms) and clears its own op on `applied`. A pull per tap costs a round trip per keystroke-batch
  and makes the cursor race the phone's own writes.
- Failure keeps the ops and shows the existing inline error, not a dialog. An op leaves the queue
  only on an explicit `applied`/`conflict` result; a Cloudflare 524 after the server applied the
  batch leaves it queued, and `sync_ops` makes the retry return the stored result instead of
  writing twice.
- **Account switch wipes the document.** `Session.signIn` currently swaps only the token, while
  `files/user.json` is unnamespaced: an invited person signing in on the owner's phone would inherit
  his plan, list and queued ops and push them into her account. If `accountId` differs from the
  signed-in user, clear the document (ops included) before the first drain.
- `Settings` gets one line: «Остання синхронізація: 12:34 · 3 зміни» plus a manual «Синхронізувати».
- Conflict toast text: «Запис оновлено з іншого пристрою» + the row name. The response replaces the
  local row, drops its queued op and writes the overwritten row to `files/conflicts/<ts>.json`
  (keep 5), so the toast fires once per conflict and the loser is recoverable, not gone.
- `shopping_generate` is **diff-and-patch on the server**: match the new aggregate to existing rows
  by `cid = 'gen-' || norm`, refresh `qty`/`unit` while keeping `done`, tombstone rows that are no
  longer needed, insert new ones — all in one transaction. Today it hard-`DELETE`s and re-inserts
  outside a transaction (`api.rs:710-733`), which wipes `done`/`qty` on every other device and
  leaves ghosts because there is no `shopping_ad` trigger. The client merges the returned list by
  `cid` and never clears its queue.
- The edit sheet holds a `ShopRow` snapshot (`Shopping.kt:69`); before saving it re-checks the
  row's current `rev` and drops the edit with a toast if a pull replaced the row underneath it.

### Tests

- JVM unit tests for merge: tombstone removes a row; conflict replaces it; pending op beats a pull;
  two pulls are idempotent.
- Manual two-device script (emulator + phone) recorded in `reports/1.1-sync-qa.md`.

## P3 — Invite registration

Existing: 6-char Crockford, `inv_` deep link, `/invite` in the bot, `invites(code, created_by,
used_by, used_at, created_at)`.

### Schema additions

```sql
ALTER TABLE invites ADD COLUMN expires_at_ms INTEGER;
ALTER TABLE invites ADD COLUMN kind TEXT NOT NULL DEFAULT 'tg';      -- set at mint: 'tg' | 'email' | 'any'
ALTER TABLE invites ADD COLUMN used_kind TEXT;                        -- set at redemption, audit only
UPDATE invites SET expires_at_ms = CAST(strftime('%s','now') AS INTEGER) * 1000 + 86400000
  WHERE used_at IS NULL AND expires_at_ms IS NULL;
```

`kind` describes what the inviter minted, not what the redeemer did — writing it at redemption would
mean the channel is unknown until the code is spent. Bot-minted codes default to `any`;
`used_kind` records the actual path.

**A code has one door.** `poll_forever`'s redemption (`cooker-tg/src/lib.rs:257`) must add
`AND kind IN ('tg','any')`; `POST /api/auth/register` must add `AND kind IN ('email','any')`.
Without that, an email invite forwarded into a Telegram chat silently creates a second Telegram
account instead of binding the email one. `Store::create_invite` gains `(kind, ttl_ms)`, and the
trait gains `can_mint(tg_id) -> bool` for the owner/admin check.

### API

`POST /api/auth/register` `{email, password, invite, device}`

1. Normalise the email; require `@`, ≤254 chars; password 10–200 chars.
2. Rate-limit on `reg:<email>` with the existing limiter.
3. Hash argon2id on `spawn_blocking` (outside the DB lock).
4. In one transaction: reject if the email exists (`409`); insert the user, **then**
   `UPDATE invites SET used_by=<new users.id>, used_at=?, used_kind='email'
    WHERE code=? AND used_by IS NULL AND (expires_at_ms IS NULL OR expires_at_ms > ?)`;
   if 0 rows → `400 invite_invalid`, and the rollback removes the just-inserted user. `used_by` is
   always `users.id`; the Telegram path gets that for free because it inserts `id = tg_id`. Writing
   `used_by` before the user exists cannot bind an AUTOINCREMENT id (Critic, §P3 step 4).
5. Return `201 {token, user:{id,email}}` — the same shape as login, so the app reuses one path.

Bot: `/invite` stays, but only a `role IN ('owner','admin')` sender may mint; the reply carries the
code, the `t.me/Kazanok_auth_bot?start=inv_<code>` link, and the TTL.

### Android

- Settings → «Запросити доступ»: opens a sheet with the code, a share intent (link + code), and a
  "copy" button. No QR in 1.1.
- Login screen gains «Зареєструватися за кодом»: email, password, invite. On success it lands on
  Today with an empty personal plan.

### Tests

| Test | Asserts |
|---|---|
| `register_once` | second use of the same code returns `400` |
| `register_tampered` | a valid-code-shaped but unknown code returns `400` |
| `register_expired` | an expired code returns `400` |
| `register_duplicate_email` | `409`, no user row created |
| `invite_is_atomic` | two concurrent registrations with one code create one user |

## P4 — Telegram device confirmation and reset (webhook)

### Tables

```sql
CREATE TABLE tg_nonces (
  nonce_hash     TEXT PRIMARY KEY,
  secret_hash    TEXT NOT NULL,
  user_id        INTEGER NOT NULL,
  purpose        TEXT NOT NULL,        -- 'device' | 'reset'
  device         TEXT,
  ip             TEXT,
  created_at_ms  INTEGER NOT NULL,
  expires_at_ms  INTEGER NOT NULL,
  confirmed_at_ms INTEGER,
  used_at_ms     INTEGER
);
CREATE TABLE tg_updates (update_id INTEGER PRIMARY KEY, at_ms INTEGER NOT NULL);
```

`tg_updates` makes a Telegram retry (same `update_id`) a no-op.

### Flow (the fixed design from `HANDOFF-auth.md`)

Precondition verified 2026-12-01: the owner's row has `id = tg_id = 485547096` and `tg_id NOT NULL`,
so `start` works for him today. Accounts created through P3 have `tg_id NULL`; `start` returns
`409 telegram_not_linked` for them until a link flow lands in 1.2. The 1.1 fallback is
`seed_owner_password` (`main.rs:56`): change `COOKER_OWNER_PASSWORD` in `.env`, restart, and the
owner password is re-hashed on boot.

1. `POST /api/auth/telegram/start` `{email, password, purpose, device}` → verify the password with
   the login limiter; require `users.tg_id` (else `409 telegram_not_linked`). Return **both**
   `nonce` and `device_secret` plus `link` and `expires_in: 300`. Only hashes are stored.
2. The bot receives `/start <nonce>` over the webhook: looks the account up by `tg_id`, shows IP,
   device and time, and asks for an explicit inline-button confirm. A nonce whose target `tg_id`
   differs from the sender is a silent no-op plus an alert to the owner.
3. `POST /api/auth/telegram/poll` `{nonce, device_secret}` → `202 pending` until confirmed; then one
   atomic `UPDATE ... WHERE used_at_ms IS NULL AND confirmed_at_ms IS NOT NULL ... RETURNING` mints
   the session; a second poll is `409 consumed`. Expired is `410`.
4. `POST /api/auth/reset/confirm` `{nonce, device_secret, new_password}` → re-hash argon2id, revoke
   every existing session, return a fresh one.
5. TTL 5 minutes, one nonce = one session, both values never appear in a URL.

### Webhook server

- Public route `POST /api/bot/{path}` where `path` is a random value from `KAZANOK_AUTH_BOT_PATH`;
  the handler also checks `X-Telegram-Bot-Api-Secret-Token` against
  `KAZANOK_AUTH_BOT_WEBHOOK_SECRET` in constant time. Both must match.
- Handler dedupes on `update_id`, answers `200` immediately, and spawns the reply/edit work.
- On boot, if the token and public URL are set, call `setWebhook` idempotently with
  `allowed_updates=["message","callback_query"]`, then log `getWebhookInfo.last_error_message`.
- The existing Cooker bot keeps `poll_forever`; the auth bot never polls.
- `GET /api/bot/state` (authenticated) returns `pending_update_count` and the last error for the
  Settings debug row.

### Tests

- `poll_requires_nonce_and_secret` — wrong secret `403`, missing `confirmed_at` `202`.
- `poll_consumes_once` — second call `409`.
- `webhook_replay_ignored` — same `update_id` twice changes nothing.
- `reset_revokes_sessions` — old token `401` after a reset.
- Live check: owner taps the real button, the app polls once, `getWebhookInfo` shows 0 errors.

## P5 — Receipt intake: 32 MB, async OCR, ownership

### Schema

```sql
CREATE TABLE receipt_jobs (
  id            INTEGER PRIMARY KEY,
  user_id       INTEGER NOT NULL,
  receipt_id    INTEGER NOT NULL,
  status        TEXT NOT NULL DEFAULT 'pending',  -- pending|running|done|failed
  attempts      INTEGER NOT NULL DEFAULT 0,
  error         TEXT,
  created_at_ms INTEGER NOT NULL,
  started_at_ms INTEGER,
  finished_at_ms INTEGER
);
CREATE INDEX idx_receipt_jobs_status ON receipt_jobs(status, id);
```

### Behaviour

- `POST /api/receipts` writes the photo, inserts a `receipts` row with `engine='pending'`, inserts a
  job, returns `202 {id, status:"pending"}` in milliseconds.
- One background worker (a single `tokio::spawn` loop, 2 s tick) claims `pending` jobs one at a time,
  calls the sidecar, fills the items and sets `done`/`failed`. On boot it resets `running` to
  `pending` with `attempts += 1`.
- `GET /api/receipts/{id}` (new route) returns the receipt with its items and the job status; the
  Android screen polls every 2 s for up to 3 minutes and shows a "Розпізнаю…" card.
- The 8 MB OCR cap becomes **34 MB** in `ocr/pipeline.py` and `ocr/server.py`; the sidecar's
  `MAX_SIDE=1600` downscale already bounds the pixel work.
- The receipts route gets its own `DefaultBodyLimit::max(33 * 1024 * 1024)`; the global 12 MB limit
  stays for every other route.
- `photos::delete` and `recipe_photo_delete` verify `uploaded_by IS NULL OR uploaded_by = uid`.
- `receipts::prune` stays a hard delete but excludes in-flight jobs:
  `... AND id NOT IN (SELECT receipt_id FROM receipt_jobs WHERE status IN ('pending','running'))`.
  Receipts are not in the change log (§P1 scope), so a prune cannot emit a user tombstone; the list
  endpoint simply stops returning the row. `receipts.rs:396-401` loses its blanket sweep.

### Tests

- `receipt_upload_over_limit_is_413` (33 MB body).
- `receipt_job_pending_then_done` (stub sidecar).
- `receipt_job_restart_resets_running`.
- `prune_leaves_changes_untouched` — a pruned receipt vanishes from `GET /api/receipts` and the
  `changes` table has no row for it.

## P6 — Release 1.1.0

- `versionCode 3`, `versionName "1.1.0"`.
- CHANGELOG entry, README update, `ЗВІТ.md` append (per drive rule 15).
- Release APK to GitHub Releases (Obtainium), keep the keystore rule: the same `release.jks` or
  updates die (`HANDOFF-auth.md` gotcha 12).
- Post-release QA on the homelab build, not a local demo.

## Acceptance (the handoff's "not verified" list, now testable)

| # | Claim | How it is proven |
|---|---|---|
| 1 | Two devices converge | edit plan offline on the phone, edit the same day online in the emulator, connect: both show the same row, `changes` has two puts, the loser gets a toast |
| 2 | Telegram confirms and verifies | real button tap → `poll` returns a token; replay → `409`; wrong secret → `403` |
| 3 | Receipt photo → items | 12 MB PDF → `202`, poll → `done`, items array populated |
| 4 | Invite validates | valid → `201`; tampered/expired/reused → `400` |
| 5 | Snapshot restores without loss | 10 plan items + 15 shopping rows → backup → clear app data → restore → same counts |
| 6 | No cross-user leak | a second account's `pull?since=0` returns zero rows of the first |
| 7 | Retention is not a remote delete | a pruned receipt disappears from the list but produces no user-delete tombstone |

## Risk register

| # | Risk | Mitigation |
|---|---|---|
| 1 | Migration 0003 runs on a live DB with WAL | copy `cooker.db` to `data/backups/<date>/` before deploy; migrate in one transaction; boot log prints the new `user_version` |
| 2 | Webhook path/secret leaks into logs or a screenshot | random path + header secret; never log the URL; Settings shows only "webhook ok" |
| 3 | 32 MB uploads × one mutexed SQLite connection | one ingest at a time (worker), body limit per route, 413 before fs write |
| 4 | Toast noise on two devices | one toast per conflict response; durable line in Settings |
| 5 | `shopping_generate` deletes and re-adds rows | diff-and-patch by `cid = 'gen-' || norm` in one transaction; `done` survives, no hard delete, no ghost rows |
| 6 | Rev cursor meets retention pruning | receipts are not in `changes`; prune hard-deletes only after excluding in-flight jobs |
| 7 | Token pasted in chat | rotate in BotFather before release, replace one `.env` line |
| 8 | A second account signs in on the owner's phone | wipe `files/user.json` when `accountId` changes, before the first drain |
| 9 | A Cloudflare 524 hides an applied push | an op leaves the queue only on `applied`/`conflict`; `sync_ops` makes the retry a stored-result replay |

## Council review (2026-12-01)

Four voices ran before any code; full text in `reports/council/1.1-*.md`.

| Voice | Position |
|---|---|
| Skeptic | Drop per-record sync; ship one revisioned whole document + async receipts; drop invites/Telegram |
| Pragmatist | P1+P2+P5, cut P4; fix `shopping_generate`, the edit sheet's stale `rev`, per-edit pulls, account switch |
| Critic | As written it fails its own tests: dead `plan` tombstone, permanent ghost rows, invite ordering, phantom P5 columns, cursor race |
| Architect | Whole-document `sync_docs` with one `Db::tx`; 409 + conflicts file; no `changes`, no triggers |

**Owner decision:** keep the per-record plan and P1–P5 as scoped. Whole-document sync is not adopted.

**Adopted into the phases above:** `Db::tx` for batch atomicity; cursor and rows in one lock;
`plan_set` clears `deleted_at_ms`; `shopping_generate` diffs by `cid` in one transaction; invite
`used_by` is bound after the user insert; receipts stay out of the change log; Android clears the
document on account switch, keeps one op per key, pushes per edit but pulls on start/resume, and
writes the overwritten row to `files/conflicts/`; 256 KB / 50 ops limits.

**Rejected:** replacing per-record sync with whole-document sync; dropping P4 to 1.2; Room,
WorkManager, Ktor. The wording of the owner's scope decision is recorded, not re-litigated.

**Open questions closed:** `base_rev` stays (owner); one op log with coalescing wins over three
queues; the webhook stays; P3+P4 stay in 1.1; `shopping_generate` is diff-and-patch.

**One unresolved design risk:** `plan` rows have no client id, so a delete raced by an offline
create on the same day resolves as last-server-write with a toast and a conflicts file, not a
merge. Accepted for 1.1; a per-day history is 1.2.
