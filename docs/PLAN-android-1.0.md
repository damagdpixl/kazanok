# Kazanok Android 1.0 — plan (draft, council in flight)

Date: 2026-11-29. Auth design, decisions and code-verified traps: [HANDOFF-auth.md](HANDOFF-auth.md).
Target: native Android client (Kotlin/Compose, Route B) for the Kazanok recipe app,
plus optional email+password accounts and sync on the existing homelab Rust server.

## Owner decisions (20 answers, 2026-11-29)

| # | Decision |
|---|---|
| 1 | Start with the APK; UI v2 of godzinywyplaty is unrelated maintenance |
| 2 | Target app: **Kazanok** (recipes, plan, shopping, pantry, receipts, stats) |
| 3 | **Route B** — native Compose port, not a WebView shell |
| 4 | Auth lives on the existing Rust server (`kazanok.nazarii.space`, SQLite) |
| 5 | Account is an **optional sync key**; the app works fully offline |
| 6 | Sync everything (plan, shopping, pantry, receipts, photos) in 1.0, with compressed payloads |
| 7 | Conflicts: last-write-wins per record + tombstones |
| 8 | Email verification/reset **via Telegram bot** `@Kazanok_auth_bot`, no SMTP |
| 9 | Sessions: opaque tokens in SQLite, stored hashed, instant revocation |
| 10 | Recipes: shared base for every account, editing a shared recipe forks a personal copy |
| 11 | Screens in 1.0: Today, Recipes, Plan, Shopping, Receipts, Stats, Settings/Account |
| 12 | Receipts: server-side OCR (same Polish parser); offline uploads queue |
| 13 | Recipes ship as text inside the APK; photos download over Wi-Fi |
| 14 | New keystore dedicated to Kazanok |
| 15 | Distribution: GitHub Releases + Obtainium |
| 16 | Languages: ru, uk, en, pl |
| 17 | Dark theme: Auto / Light / Dark, warm charcoal palette |
| 18 | Sync: pull on start, batched push after edits, WorkManager in background |
| 19 | Web version becomes a "download the APK" page after release |
| 20 | Timeline: one week, with polish and tests |

## Pre-committed position (written before the voices ran)

**Auth — password as credential, Telegram bot as device confirmation.** Email + password (argon2id)
is the primary credential because the owner asked for it and it survives losing the phone; the bot is
used for two things only: (a) confirming a new device at first login, (b) password reset. Flow:
`POST /auth/telegram/start` returns a one-time nonce and a `https://t.me/Kazanok_auth_bot?start=<nonce>`
deep link; the bot binds the nonce to the sender's Telegram id and replies "approved"; the client polls
`GET /auth/telegram/poll?nonce=…` once and receives a normal session token. The bot never prints the
token in the chat. Rejected for now: Telegram-only identity (no recovery path, and the owner wants
email), and password-only with no confirmation (nothing to lean on when a password leaks).

**Sync — per-record LWW with server revisions.** Server tables carry `(user_id, entity, entity_id,
updated_at, deleted_at, rev)`; `rev` is a per-user monotonic counter assigned by the server, so a phone
with a wrong clock cannot win a conflict. Push sends a batch; the server applies or rejects per record
and returns the new cursor. Pull is `?since=<cursor>`. Tombstones live 90 days. Photos never travel
inside JSON: they are content-addressed (`/photos/{sha256}.webp`) and synced as ids.

**Client — one module, Room as the source of truth.** Screens read Room, a `pending_ops` table queues
mutations, WorkManager drains it. Tokens in Android Keystore (AES-GCM) over DataStore. No JNI: there is
no numeric engine to justify Rust on the device.

**Risk I accept:** the Telegram-confirm flow adds the only moving part outside the app; if the bot is
down, a new device cannot log in (existing sessions keep working, and the deep link can be re-sent).

## Server work (Rust, `crates/cooker-server`)

| Area | Change |
|---|---|
| schema | `users(email, pass_hash, tg_id, created_at)`, `sessions(token_hash, user_id, device, created_at, last_seen, revoked_at)`, `tg_nonces(nonce_hash, user_id, device, purpose, created_at, used_at)`, `changes(user_id, entity, entity_id, rev, updated_at, deleted_at, payload)` + per-entity tables gain `user_id`, `updated_at`, `deleted_at` |
| auth | `POST /api/auth/register`, `/api/auth/login`, `/api/auth/logout`, `/api/auth/telegram/start`, `/api/auth/telegram/poll`, `POST /api/auth/reset/start`, `/api/auth/reset/confirm`; argon2id (m=19456,t=2,p=1); 5 attempts/15 min per email+IP |
| sync | `POST /api/sync/push`, `GET /api/sync/pull?since=`, `GET /api/sync/state`; per-record apply, server `rev` |
| media | `POST /api/photos` (WebP 640×480 + 160 thumb), `GET /api/photos/{sha}.webp`, immutable cache |
| tests | auth matrix (bad password, revoked token, replay nonce), sync LWW matrix (clock skew, tombstone, concurrent edit), photo dedupe |

## Android app (`android/` in the same repo)

```
android/
  app/                 Compose app, one module
    src/main/kotlin/space/nazarii/kazanok/
      data/            Room entities+dao, repos, sync client, token store
      ui/theme/        Paper tokens, light/dark, 4 locales
      ui/components/   PaperCard, slab button, switch, segmented, wheel picker, tab bar
      ui/screens/      Today, Recipes, RecipeDetail, Plan, Shopping, Receipts, Stats, Settings
  keystore/            git-ignored, new key for space.nazarii.kazanok
```

Build/release copied from `godzinywyplaty`: `scripts/build_all.sh` (assembleRelease → `dist/` +
SHA256SUMS), `scripts/release.sh` (GitHub Release for Obtainium), R8 rules, 16 KB page alignment is
irrelevant without native libs but the signing/versioning discipline stays.

## Open for the council

1. Auth: password + Telegram confirmation (mine), Telegram-only, or password-only?
2. Sync: per-record LWW with server revisions (mine), payload-level LWW, or full-document sync?
3. Does sync belong in 1.0 at all, given one week, four languages and a native port to write?

## Council verdict (2026-11-29)

**Architect:** Auth A, but the nonce as written is a session voucher: `/auth/telegram/poll?nonce=` hands a
session to whoever polls first. Fix costs two fields — `/start` returns `(nonce, device_secret)`, poll
requires both, and reset only accepts a nonce whose target `tg_id` equals the sender. Sync A's conflict
model is right; `rev` should be `changes.id`, tombstones never pruned, one transaction per batch. **Sync is
not 1.0 work** — it sits on top of Room/ops/WorkManager and lands in the days reserved for polish.

**Skeptic:** The requirement is a hypothesis (one user, no observed conflict). Cut accounts and sync; ship
against the existing invite code + bearer token and an ordered outbox. Also: "add `user_id`" is not a column
add — `plan.day` is the PK, `pantry.norm`/`shopping.norm` are UNIQUE, so it rebuilds every live table.

**Pragmatist:** Day 1 is the pipeline, not a screen. Cut Room (KSP not cached), multi-module, Ktor, the
photo-download job (**44 WebP = 1.5 MB — bake them in**), `POST /api/photos`, the pantry screen, charts, and
the Telegram device gate. Server order: fix migrations first, then auth, then sync — sync is the only item
allowed to slip, and it ships whole or not at all.

**Critic:** Worst findings, all verified against the code: `require_auth` still accepts `COOKER_DEV_KEY` in
prod; `receipts::prune` hard-deletes receipts >90 days **hourly** (with sync that is a remote data-loss
command); `shopping_generate` deletes plan-derived rows **without a user filter**; `photos::store` truncates
the hash to 128 bits, overwrites, and unlinks without refcount while `/photos/*` is public + immutable for 7
days; server-assigned INTEGER ids cannot merge offline-created rows (needs client UUIDs + `op_id`
idempotency); `updated_at` is local-time RFC3339 so DST/clock skew reorders edits; `users.tg_id NOT NULL
UNIQUE` cannot hold a password-only user; SQLite is one mutexed connection and argon2 on the axum worker
stalls it; `allowBackup` defaults true so Keystore ciphertext restores without its key.

### Where they agree

- The **nonce flow must be redesigned** before a line of it is written (secret + POST + 5-min TTL + atomic consume).
- **Migrations come first**; the current `schema.sql` cannot take `ALTER TABLE` on a second boot.
- **Photos are already half-built and half-broken** — bake the dish WebP, harden the upload path, never put
  receipt photos in the public immutable namespace.
- **Full sync is the last thing that can possibly land**, and its failure mode is silent data loss.

### Verdict

1. **Auth:** password + argon2id + opaque sessions, registration **invite-only** (the `invites` table exists;
   without SMTP an open registration lets whoever claims an address first own it). Telegram is the
   confirmation/reset channel with the `device_secret` design, not a per-login gate.
2. **Sync:** implement the *schema* for multi-user + client UUIDs + `op_id` in 1.0, and ship **one-way
   snapshot backup** (`POST /api/snapshot`, last 3 kept, restore on a new phone) as the 1.0 safety net.
   Per-record push/pull lands as 1.1 unless the owner says otherwise — it is the only item here that can
   destroy data without a crash.
3. **Client:** single `:app` module, atomic JSON store instead of Room, `HttpURLConnection` +
   `kotlinx.serialization`, dish photos baked in (1.5 MB), 7 screens, 4 locales, light/dark paper theme.

**Overridden by owner decision:** #6 ("sync everything in 1.0") and #12 (server OCR stays, no change) — #6 is
the one open question below.

### Locked after the round (owner, 2026-11-29)

| # | Decision |
|---|---|
| 21 | 1.0 ships **snapshot backup only**; per-record push/pull sync moves to 1.1 |
| 22 | 1.0 has **exactly one account — the owner's**; no registration and no invites until later |
| 23 | `COOKER_DEV_KEY` stays for development and is **disabled in PROD** the moment email+password login works |
| 24 | Owner account: `damagdpixl@proton.me`, password from `.env` (`COOKER_OWNER_EMAIL`/`COOKER_OWNER_PASSWORD`), argon2id hash in the DB only |
| 25 | Test device runs Android 16+ → minSdk 33 / target 34 unchanged (no native libs, so 16 KB pages are a non-issue) |
| 26 | Snapshot payload is **JSON without photos** (~50–200 KB); a ZIP with receipt photos waits for 1.1 |

That collapses 1.0 auth to: owner user seeded from `COOKER_OWNER_EMAIL`/`COOKER_OWNER_PASSWORD`
(argon2id), `POST /api/auth/login`, `POST /api/auth/logout`, opaque sessions hashed in SQLite, and
`POST /api/snapshot` + `GET /api/snapshot/latest` keeping the last three snapshots. The Telegram bot
and invite codes move to 1.1 together with registration and full sync.

