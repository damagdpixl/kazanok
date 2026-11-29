# HANDOFF — Kazanok auth: decisions, design and gotchas

Audience: the next agent (or the owner in six months). Companion to `docs/PLAN-android-1.0.md` and
`docs/council/apk-*.md`. Everything under "Gotchas" was verified against the code in this repo, not
recalled. Keep this file out of the public repo? No — it contains no secrets, only design and traps.

**Auth bot:** `@GodzinyWyplaty_auth_bot` (id 9282972515), shared with the godzinywyplaty project.
The token lives only in `.env` as `KAZANOK_AUTH_BOT_TOKEN` (`KAZANOK_AUTH_BOT_USER` holds the
username). Never put the token in a document, a test fixture, the repo, a log line or a chat message.
`getMe` was verified on 2026-11-29: username `GodzinyWyplaty_auth_bot`, name `GodzinyWyplaty_auth`,
no commands registered, no pending updates.

## 1. Decisions locked by the owner (2026-11-29)

| # | Decision |
|---|---|
| 1 | The account is an **optional sync key**, never a gate: the app works fully offline on bundled data |
| 2 | Auth server is the existing Rust service (`kazanok.nazarii.space`, SQLite) — no second service, no Firebase |
| 3 | **1.0 has exactly one account: the owner.** No registration, no invites, no Telegram login gate |
| 4 | Owner credential: email `damagdpixl@proton.me`, password from `.env`, **argon2id** hash in the DB only |
| 5 | Sessions are **opaque tokens** (32 random bytes) stored as sha256 in SQLite; revocation is instant |
| 6 | `COOKER_DEV_KEY` keeps working during development and is **disabled in PROD** once email+password login works |
| 7 | 1.0 ships **snapshot backup** (`POST /api/snapshot`, newest 3, restore on a new phone); per-record sync is 1.1 |
| 8 | 1.1 adds: registration by invite code, Telegram device confirmation/reset, per-record LWW sync with tombstones |
| 9 | Snapshot payload is JSON without photos (~50–200 KB); a ZIP with photos is 1.1 |

## 2. The auth flow as designed

### 1.0 — owner only

```
client → POST /api/auth/login  {email, password}
server → argon2id verify (spawn_blocking), 5 attempts / 15 min per email
       → 32 random bytes hex (the only time the token exists in plaintext)
       → sessions(token_hash=sha256(token), user_id, device, created_at, last_seen, revoked_at)
       → {token, user:{id,email}}
client → Authorization: Bearer <token>  on every call
server → require_auth: sha256(token) lookup WHERE revoked_at IS NULL  OR  dev-key match
client → POST /api/auth/logout  → revoked_at = now
```

### 1.1 — Telegram confirmation and reset (not built yet)

The owner's idea — «пользователь вводит email+пароль и получает кнопку входа через бота» — is kept,
but the first draft of it **was an account-takeover path** and must not be implemented as written.

**Broken draft (do not build):** `POST /auth/telegram/start` mints a nonce; the bot binds it to whoever
sends `/start <nonce>`; `GET /auth/telegram/poll?nonce=…` returns a session token to whoever polls
first. The nonce *is* the credential: a leaked password starts the login, the attacker forwards the
`t.me` link to the victim ("confirm this device"), the victim taps, and the session goes to the
attacker's poller. Password reset used the same voucher. «The bot never prints the token» is
irrelevant — the voucher leaks, not the token. The nonce also sat in a query string, so Cloudflare
logs, browser history and screenshots retain it.

**Correct design (two extra fields, same endpoints):**

1. `POST /auth/telegram/start` → server stores `(nonce_hash, device_secret_hash, user_id, purpose,
   expires_at)` and returns **both** the nonce and the `device_secret` to the requesting client only.
2. The client shows `https://t.me/GodzinyWyplaty_auth_bot?start=<nonce>`; the bot, on `/start`,
   looks the account up by `tg_id`, shows IP + device + time and asks for an explicit confirm, then
   sets `confirmed_at` in one `UPDATE … WHERE used_at IS NULL` statement.
3. `POST /auth/telegram/poll` (POST, never GET) with `{nonce, device_secret}` → the server compares
   the secret hash, consumes the row atomically, returns the session token once.
4. TTL 5 minutes; one nonce = one session; a second poll returns 409 without minting.
5. Reset only accepts a nonce whose target account's `tg_id` equals the sender's id; a mismatch is a
   silent no-op plus an alert to the owner.
6. Registration (1.1) stays invite-only: without SMTP, email is a username and the first person to
   claim an address owns it.

## 3. Gotchas verified against this code

1. **`receipts::prune` deletes receipts older than 90 days and unlinks their files, hourly**
   (`main.rs`, `receipts.rs`). Today that is a view policy. The moment a client mirrors deletions it
   becomes a remote data-loss command. Sync must distinguish *user erasure* (propagates, payload NULL,
   media unlinked) from *retention expiry* (server-only, never propagates).
2. **`shopping_generate` used to delete plan-derived rows without a user filter.** Fixed in
   `0001_multi_user.sql`; never reintroduce a `DELETE` here without `user_id = ?`.
3. **The schema was single-tenant at key level**: `plan.day` was the PK and `pantry.norm` /
   `shopping.norm` were globally UNIQUE, so a second user overwrote the first silently. Now composite
   keys — any new synced table needs `(user_id, …)` in its key from day one.
4. **`photos::store` truncated sha256 to 32 hex chars, overwrote files and unlinked without refcount**,
   while `/photos/*` answered `public, max-age=604800, immutable`. Receipt photos must never live in
   that namespace: they are personal data and Cloudflare keeps them at the edge for a week.
5. **`require_auth` accepted `COOKER_DEV_KEY` in production** and mapped it to the owner. It stays for
   development only; flip it off in PROD in the same deploy that ships password login.
6. **`updated_at` was local-time RFC3339.** Two devices in different offsets, or across the DST
   fall-back, order edits wrongly. Any conflict logic needs server-assigned UTC epoch milliseconds.
7. **Server-assigned INTEGER ids cannot merge offline-created rows.** If sync lands in 1.1, ids become
   client-generated (UUIDv7) and every operation carries an `op_id` so a retried batch is idempotent.
8. **One mutexed SQLite connection.** Argon2id verification (19 MiB) must run on `spawn_blocking` or a
   handful of logins stalls the whole API; `sessions.last_seen` must not be written on every request.
9. **Behind the Cloudflare Tunnel every request's peer address is the tunnel.** Rate limiting by IP
   alone collapses into a global lockout — key it on the email, and never trust `CF-Connecting-IP`
   without an explicit trusted-proxy check.
10. **Cloudflare ignores `Authorization` in its cache key.** Every authenticated response needs
    `Cache-Control: no-store, private`; the Telegram poll must be POST; tokens and nonces never go in
    a URL.
11. **`allowBackup` defaults to true on Android.** A Keystore-encrypted token file restores to a new
    phone *without* the Keystore key, so decrypt throws or silently logs the user out. Either exclude
    the token file from backup or handle the decrypt failure as "signed out".
12. **Losing `android/keystore/release.jks` ends updates for every installed user** (Obtainium refuses
    a different signature). Keep two offline copies; the cert SHA-256 is
    `3ac0720081e4a7913482460171e5055fd35f8e80a2e01d16ecca6a0dc613c258`.
13. **`users.id` reuse.** Deleted ids must never be handed out again (AUTOINCREMENT) or a new account
    inherits the old account's rows.
14. **The web client keeps using the dev key** until password login ships. Both clients must work
    during the transition; do not delete `/api/auth/dev` before the web has a login screen.

## 4. What exists today

- `infra/migrations/0001_multi_user.sql` + the `PRAGMA user_version` runner in `db.rs`; owner seeded
  once from `.env` with argon2id `m=19456,t=2,p=1`; every query user-scoped.
- `crates/cooker-server/src/auth.rs` — Telegram `initData` verification (web mini app) and the
  stateless bearer used by the web client; `auth_dev` in `api.rs`.
- Not built yet: `POST /api/auth/login`, `POST /api/auth/logout`, `sessions`, `POST /api/snapshot`,
  `GET /api/snapshot/latest` — in flight in the same session that wrote this file.

## 5. Verification recipe

```bash
# bot is alive and is the right one
curl -s "https://api.telegram.org/bot$KAZANOK_AUTH_BOT_TOKEN/getMe" | jq '.result.username'

# login + a protected call + logout
T=$(curl -s -X POST https://kazanok.nazarii.space/api/auth/login -H 'content-type: application/json' \
     -d "{\"email\":\"$COOKER_OWNER_EMAIL\",\"password\":\"$COOKER_OWNER_PASSWORD\"}" | jq -r .token)
curl -s -H "authorization: Bearer $T" https://kazanok.nazarii.space/api/bootstrap | jq '.recipes|length'
curl -s -X POST -H "authorization: Bearer $T" https://kazanok.nazarii.space/api/auth/logout
curl -s -o /dev/null -w '%{http_code}\n' -H "authorization: Bearer $T" https://kazanok.nazarii.space/api/bootstrap   # must be 401

# snapshot roundtrip
curl -s -X POST -H "authorization: Bearer $T2" -H 'content-type: application/json' \
     --data-binary @backup.json https://kazanok.nazarii.space/api/snapshot
curl -s -H "authorization: Bearer $T2" https://kazanok.nazarii.space/api/snapshot/latest | jq '.plan|length'
```

## 6. Open items for 1.1

- Registration by invite code minted in the bot (`/invite`), one code = one account.
- Telegram confirmation for a new device with the `device_secret` design above.
- Password reset through the bot, only to the account's own `tg_id`.
- Per-record sync: client UUIDv7 ids, `op_id` idempotency, `base_rev` conflict check, tombstones that
  are never pruned, a per-user cursor that is not derived from a pruned table, `410 reset_required`
  when a client is older than the tombstone floor.
- Move `receipts::prune` behind an explicit "retention expiry" reason that never propagates.
- RODO: `GET /account/export` (snapshot is already 90 % of it) and `DELETE /account` that wipes every
  table, every blob and returns `410 account_deleted` so the phone wipes its copy.
