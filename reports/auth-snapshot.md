# Auth sessions, snapshot backup, photo hardening

## What changed

### Migration 0002 (`infra/migrations/0002_sessions_snapshots.sql`)

- `sessions(token_hash TEXT PRIMARY KEY, user_id, device, created_at, last_seen, revoked_at)`.
  `token_hash` is sha256 hex of the bearer; the token itself is never stored.
- `snapshots(id, user_id, path, bytes, gzip, created_at)` + `idx_snapshots_user(user_id, id)`.
- `db.rs` registers the file in `MIGRATIONS`; `user_version` is now 2. A fresh database goes
  `schema.sql` (v0) → 0001 → 0002; the existing PC database is at v0 and migrates on boot.

### Login / logout (`api.rs`, `auth.rs`)

- `POST /api/auth/login` `{email,password,device?}` → `{token,user:{id,email,name}}`.
  Email is matched `COLLATE NOCASE` (lower-cased in the handler). Argon2id verification runs in
  `spawn_blocking`. An unknown email is verified against a random dummy hash built once with the
  same `m=19456,t=2,p=1` params, so a miss costs the same work as a wrong password; both answer
  `401 {"error":{"code":401,"message":"invalid credentials"}}`.
- Tokens are 32 random bytes hex (64 chars). The session row stores `auth::token_hash(token)`.
- `POST /api/auth/logout` hashes the presented bearer and sets `revoked_at`; always `200
  {"ok":true}` so a retry is harmless and the response cannot confirm a token existed.
- `require_auth` accepts, in order: the configured dev key used directly as a bearer (unchanged),
  the existing stateless Telegram token, a session token (`revoked_at IS NULL`), then the
  non-prod `x-dev-key` header. `POST /api/auth/dev` is untouched.
- Login rate limit: 5 failed attempts per email per 15 minutes, sliding window, in memory
  (`auth::LoginLimiter`). A blocked attempt answers `429` before any hashing. A successful login
  does not clear the failure window.
- `sessions.last_seen` moves on authenticated requests at most once per hour; the comparison
  parses the stored RFC3339 timestamp (offset-safe across DST).

### Snapshots (`snapshot.rs`, new)

- `POST /api/snapshot` takes the raw body (2 MB cap on the route via `DefaultBodyLimit`, plus a
  handler check). Gzip is detected by magic bytes, not the header. The payload must parse as
  JSON. Stored as `<data>/snapshots/<user_id>/<YYYYMMDDTHHMMSS.micro>.json[.gz]` exactly as
  uploaded, plus the `snapshots` row; insertion, retention delete and file unlink happen in one
  SQLite transaction. Retention keeps the newest three rows per user.
- `GET /api/snapshot/latest` reads the newest file, gunzips when needed (16 MB post-gunzip cap)
  and answers `application/json` + `Cache-Control: no-store`.
- `GET /api/snapshot/list` returns up to three `{created_at,bytes}`, newest first.

### Photos (`photos.rs`, `api.rs`)

- Stored name is the full sha256 hex (`<64 hex>.webp`), not the first 32 chars.
- `photos::delete` checks `recipe_photos.path` after removing the row and only unlinks the blob
  when no row still references it. Identical bytes on two recipes now share one file safely.
- Receipt photos: new authenticated `GET /api/receipts/{id}/photo` (owner-scoped query, reads the
  stored path, MIME from the extension) with `Cache-Control: private, no-store`. Receipt files
  live under `<data>/receipts` and are not reachable from the public `/photos/{name}` route.
- Recipe photos stay on the public immutable `/photos/{name}` route. That route is name-agnostic,
  so rows already storing a legacy 32-char name keep working; no data migration needed.

## Verification (real output)

Test copy of the live PC database (v0), server on `:8797`:

```bash
S="C:/Users/Admin/AppData/Local/hermes/cache/scratch/cooker-auth-snap"
rm -rf "$S"; mkdir -p "$S"; cp data/cooker.db "$S/cooker.db"
COOKER_DATA_DIR="$S" COOKER_DB_PATH="$S/cooker.db" PORT=8797 HOST=127.0.0.1 \
  COOKER_BOT_TOKEN= ./target/debug/cooker-server.exe
```

Boot on the copy (migration + owner seed from `.env`):

```text
vault: 46 recipes parsed, 1 warnings
bot: COOKER_BOT_TOKEN not set — running API only
cooker-server listening on http://127.0.0.1:8797
health 200 {"ok":true,"recipes":46,"version":"0.1.0"}
user_version 2
sessions 0
snapshots 0
owner [(485547096, 'damagdpixl@proton.me', 485547096, 'owner', '$argon2id$v=19$m=19456,t=...')]
```

Login uses the owner email/password from `.env` (never printed):

```text
POST /api/auth/login -> 200
  token_len=64 user={'email': 'damagdpixl@proton.me', 'id': 485547096, 'name': 'owner'}
POST /api/auth/login (wrong password) -> 401 {"error":{"code":401,"message":"invalid credentials"}}
  failure 2 -> 401
  failure 3 -> 401
  failure 4 -> 401
  failure 5 -> 401
  correct password -> 429 {"error":{"code":429,"message":"too many attempts, try again later"}}
```

Dev key (web client path) and session lifecycle:

```text
POST /api/auth/dev -> 200
GET /api/bootstrap with dev token -> 200
GET /api/bootstrap with session token -> 200
POST /api/auth/logout -> 200 {"ok":true}
GET /api/bootstrap after logout -> 401 {"error":{"code":401,"message":"auth required"}}
```

Snapshots:

```text
POST /api/snapshot -> 200 {"bytes":52,"created_at":"2026-11-29T02:32:53.315380100+01:00","gzip":false}
GET /api/snapshot/latest -> 200
content-type: application/json
cache-control: no-store
  body={"version":1,"recipes":[{"slug":"borsh"}],"plan":[]}

POST /api/snapshot (gzip 97 bytes) -> 200 {"bytes":97,...,"gzip":true}
GET latest -> 200 decompressed match = True

POST #3 -> 200
POST #4 -> 200
[{"bytes":13,"created_at":"2026-11-29T02:32:53.895078100+01:00"},
 {"bytes":13,"created_at":"2026-11-29T02:32:53.842822900+01:00"},
 {"bytes":97,"created_at":"2026-11-29T02:32:53.641985700+01:00"}]
GET /api/snapshot/list -> 200
  files on disk:
20261129T023253.641581.json.gz
20261129T023253.842364.json
20261129T023253.894694.json
  latest now: {"version":4}

POST /api/snapshot (2.1 MB) -> 413 Failed to buffer the request body: length limit exceeded
```

Receipt photo, with and without a bearer:

```text
GET /api/receipts/1/photo (no token) -> 401 {"error":{"code":401,"message":"auth required"}}
GET /api/receipts/1/photo (Bearer) -> 200
content-type: image/jpeg
cache-control: private, no-store
  sha256 served: b7d990549e29d3a31f3ae87cc6abe5f160b7e946aeeea04fcaa8dc1abf26ba18
  sha256 source: b7d990549e29d3a31f3ae87cc6abe5f160b7e946aeeea04fcaa8dc1abf26ba18
```

Legacy 32-char recipe photo row, and the receipt hash under the public route:

```text
  inserted legacy row: [(1, '/photos/0123456789abcdef0123456789abcdef.webp')]
GET /photos/0123456789abcdef0123456789abcdef.webp -> 200 body=legacy-webp
GET /photos/b7d990549e29d3a31f3ae87cc6abe5f160b7e946aeeea04fcaa8dc1abf26ba18.jpg -> 404
```

Database after the run:

```text
user_version 2
tables [..., 'recipe_photos', ..., 'sessions', ..., 'snapshots', ...]
sessions [('51cda8b3a640...', 64, 485547096, 'verify', 0, 1)]
snapshots [(2, 485547096, 97, 1, '2026-11-29T02:32:53.641985700+01:00', ...json.gz),
           (3, 485547096, 13, 0, '2026-11-29T02:32:53.842822900+01:00', ...json),
           (4, 485547096, 13, 0, '2026-11-29T02:32:53.895078100+01:00', ...json)]
```

The session row is revoked (`revoked_at IS NOT NULL = 1`, `last_seen = created_at` because the
bootstrap call came within the hour); receipt id 1 keeps its old `./data\receipts\b7d...jpg`
path and is served through the authenticated route.

## Tests

`cargo test --workspace` — 63 passed, 0 failed, 1 ignored (Telegram live):

```text
cooker-core        14 passed
cooker-domain       3 passed
cooker-domain tests 19 passed
cooker-server      12 passed
cooker-tg          15 passed
live.rs             0 passed, 1 ignored
```

New tests:

- `api::tests::login_ok_bad_password_and_rate_limit` — 200 + 64-char token, 401 generic text,
  five failures → 429.
- `api::tests::logout_revokes_the_session_but_the_dev_key_still_works` — session works, stale
  `last_seen` refreshes once and then stays, dev key as bearer still 200, logout → 401.
- `api::tests::snapshot_roundtrip_and_retention` — plain and gzip upload, latest round-trip,
  content-type/no-store, four uploads leave three list rows and three files.
- `api::tests::photo_store_uses_full_hash_and_delete_keeps_shared_blob` — 64-hex filename,
  identical bytes share one path, first delete keeps the blob, last delete unlinks it.
- `api::tests::receipt_photo_requires_a_bearer` — 401 without, 200 + `image/jpeg` +
  `private, no-store` with.
- `auth::tests::login_limiter_blocks_the_sixth_failure` — per-email limit.
- `db::tests::migrations_run_once_and_keys_are_per_user` — now asserts `user_version = 2` and
  that `sessions` / `snapshots` exist.

## Notes / risks

- Dependencies: `flate2` (gzip decode), `tower/util` (test-only `oneshot`). No other new crates.
- Sessions have no expiry of their own; only logout revokes them. If the owner wants idle/age
  timeouts, add `expires_at` to the table and check it in `session_user`.
- The rate limit is failed attempts only, per process. A restart forgives a lockout; a second
  server instance would keep its own counters. Two failures and a success is not a lockout,
  which matches password-guessing intent rather than a general request quota.
- The 2 MB rejection comes from axum's `DefaultBodyLimit` extractor before the handler, so it is
  plain text, not the `{"error":...}` envelope. The handler's own check uses the envelope.
- Snapshots are stored as uploaded: gzip stays gzip on disk and is decompressed on read
  (16 MB post-gunzip cap). A corrupt gzip file under `snapshots/` makes `latest` answer 500.
- `GET /photos/{name}` still serves any file present in `<data>/photos`; only recipe rows write
  there today. Receipt files live in `<data>/receipts` and are not routed publicly.
- `photos::store` writes the blob before inserting the row (pre-existing); a failed insert leaves
  an orphan file, which the 90-day prune does not collect.
