# ROADMAP — Cooker → native Android app

Draft 2026-11-29, after the owner's answers: **native Kotlin/Compose from day one**, and **accounts
share one recipe base while personal additions stay personal**.

Grounded in the current code (`D:\Ai\projects\cooker`): 46 recipes, Rust server on the homelab behind
`cooker.nazarii.space`, 44 seeded photos, OCR sidecar.

## North star

A household recipe app that costs nothing to run and is fast to fill: no SaaS, no paid APIs, no
image-generation bills. A recipe arrives by pasting a prompt into any free chatbot, and the phone
works in a supermarket basement.

Order of priorities: **zero cost** → **fast adding of recipes** → **offline** → **pretty**.

## Where we are today

| Area | State | Limit for Android |
|---|---|---|
| Recipes | 46 markdown notes in the Obsidian vault, parsed to a `recipes` table (`slug` PK, `json` blob) | read-only API: no create/edit/delete |
| Identity | Telegram `initData` → signed bearer, plus an admin key; `users(tg_id, role)` | no email/password, no per-user data |
| Ownership | `plan`, `pantry`, `shopping` are **global**; only `receipts.created_by` exists | two accounts would share everything |
| Photos | 44 static WebP in `web/assets/dishes/<slug>.webp`, 2 dishes fall back to an emoji | not per recipe-row, not per account, no upload |
| Search / picker | the search grid shows photos, but the plan picker and search *rows* still render `.plan-emoji` | "no photos" where it matters (picker) |
| OCR | Python sidecar, 27–35 s per receipt on the t630 | fine, needs an async UX |
| Client | one `index.html`, paper theme, motion contract | installable as a PWA today; native shell missing |

## Decision (taken 2026-11-29): the DB only

The owner chose option **2**: recipes live in the database, the Obsidian vault is not part of the
runtime. `/api/refresh` imports the 46 notes once; nothing is written back. The shopping-note
write-back, its endpoint, the `vault_pull`/`vault_push` scripts and the scheduled task were removed
on 2026-11-29 — the database is the only store.

What that means concretely:

- `POST /api/refresh` stays as a **one-off import tool** (it parsed the 46 notes); after the migration
  the app never reads or writes `00 Cooking/…` again.
- The shopping-list write-back to `🛒Список покупок.md` is gone together with `/api/shopping/sync`,
  the two `vault_*.sh` scripts and the `cooker-vault-pull` scheduled task: the list lives in the app.
- Consequence to keep in mind: editing a recipe in Obsidian no longer affects the app, and the app no
  longer produces notes. One writer, one truth, no merge rules.

---

## Accounts: shared base + personal recipes (owner's model)

- Everyone sees **base** recipes (`recipes.owner_id IS NULL` — the 46 seeded ones) plus **their own**
  (`owner_id = me`).
- Editing a base recipe **copies it on write** (`owner_id = me`, `origin_slug` set), so the shared base
  never drifts under other accounts.
- Photos belong to the recipe row: a base recipe's photo is shared, a personal recipe's photos are the
  owner's.
- `plan` / `shopping` / `pantry` become per-user now; a shared household list is backlog #2.

```sql
ALTER TABLE recipes  ADD COLUMN owner_id INTEGER;          -- NULL = shared base
ALTER TABLE recipes  ADD COLUMN origin_slug TEXT;          -- set when copied from the base
ALTER TABLE recipes  ADD COLUMN created_at TEXT;
ALTER TABLE plan     ADD COLUMN user_id INTEGER NOT NULL DEFAULT 1;
ALTER TABLE shopping ADD COLUMN user_id INTEGER NOT NULL DEFAULT 1;
ALTER TABLE pantry   ADD COLUMN user_id INTEGER NOT NULL DEFAULT 1;
```

## P0 — Android skeleton, read-only (5–6 days)

No WebView wrapper. Kotlin + Compose + Material 3, min SDK 26.

- Modules: `:app`, `:core:design` (paper tokens from `HANDOFF-design.md`), `:core:data` (Ktor + Room,
  token in EncryptedSharedPreferences), `:feature:{today,recipes,recipe}`.
- Screens: Today, Recipes grid, Recipe. Read-only against `/api/bootstrap` and `/api/recipe/{slug}`;
  photos from `/assets/dishes/<slug>.webp`.
- Offline: bootstrap cached in Room, last known state with a "stale" chip.
- Login in P0 = the existing admin key behind a debug flag, so UI work is not blocked by P1.
- Acceptance: APK installs, 46 recipes with photos, airplane mode still shows them.

## P1 — Email + password accounts (5–6 days)

Data:
```sql
ALTER TABLE users ADD COLUMN email TEXT UNIQUE;          -- null for Telegram-only users
ALTER TABLE users ADD COLUMN pass_hash TEXT;             -- argon2id, null for Telegram-only
CREATE TABLE sessions(id TEXT PRIMARY KEY, user_id INTEGER NOT NULL,
                      created_at TEXT, expires_at TEXT, device TEXT);
```
API (all under the existing bearer scheme):
- `POST /api/auth/password` `{email, password, device}` → token (argon2id verify, constant-time).
- `POST /api/auth/password/register` — invite-code only in v1 (`invites` table already exists).
- `POST /api/auth/password/reset` → one-time code written to an admin-only table, the owner reads it
  in the app's admin sheet (no SMTP).
- `GET /api/me` — id, email, role, telegram linked?
- Linking: a logged-in Telegram user may attach an email+password to the same row.

Migration: the per-user columns from the section above (`recipes.owner_id`, `plan/shopping/pantry
.user_id`) land here; `receipts` keeps `created_by`. Backfill user_id = 1 so the current single-user
data stays visible to the owner.

Security: argon2id (m=19MiB, t=2, p=1), password ≥ 10 chars, no password in logs, 5 attempts per
15 min per IP+email, session revoke endpoint, tokens 30 days for the app / 7 days for a browser.

Acceptance: a second account logs in on a second phone, sees the base recipes, adds a personal one,
and the first account cannot see it.

## P2 — Adding recipes, zero cost (6–7 days)

Three paths, all free:

**A. Manual form** — title, kind (savory/sweet), time, servings, emoji (optional), ingredients
(name, qty, unit, category), steps, optional photo. Validation mirrors the parser's rules.

**B. Copy-prompt → free LLM → paste JSON (the fast path, zero cost).**
The app shows a button «Скопіювати промпт»; the owner pastes it into ChatGPT free / Gemini free /
any local model, then pastes the answer back into an import field. The prompt is fixed and asks for
exactly this shape:

```json
{"title":"Борщ","kind":"savory","time_min":90,"servings":4,"emoji":"🍲",
 "ingredients":[{"name":"буряк","qty":2,"unit":"pcs","category":"vegetables"}],
 "steps":["...","..."],
 "nutrition":{"kcal":210,"protein":8,"fat":9,"carbs":24}}
```
Importer: strips ``` fences, tolerates trailing prose, validates every field, refuses unknown
units/categories, shows a diff-style preview before saving, dedupes by normalised title.
API: `POST /api/recipes` (manual or JSON), `PATCH /api/recipes/{slug}`, `DELETE /api/recipes/{slug}`.

**C. Vault import** (owner only) — keep `/api/refresh` for the markdown notes; new recipes created in
the app additionally export to markdown so Obsidian stays usable.

Acceptance: adding a recipe from the phone takes < 60 s with no API key configured anywhere; a
malformed LLM answer is rejected with a field-level message, not a 500.

## P3 — Photos per recipe, per account (4–5 days)

```sql
CREATE TABLE recipe_photos(
  id INTEGER PRIMARY KEY, recipe_id TEXT NOT NULL, user_id INTEGER,
  path TEXT NOT NULL, width INTEGER, height INTEGER,
  bytes INTEGER, is_primary INTEGER NOT NULL DEFAULT 0, created_at TEXT);
```
- `POST /api/recipes/{slug}/photo` (multipart, ≤ 12 MB) → normalise to 640×480 WebP q78 + a 160×160
  thumb, write under `/data/photos/<user>/<slug>-<hash>.webp`.
- `DELETE /api/recipes/{slug}/photo/{id}`; `POST .../primary`.
- `/assets` already serves files with immutable caching; photos go through a guarded route with an owner
  check, never a bare path.
- The 44 seeded photos become rows (`user_id NULL`, shared base) — one code path for everything.
- Quota: 200 MB per user, with usage shown in the app.
- Android: pick/camera intent, upload in the background with a progress row, retry on failure.

Acceptance: replace a seeded photo from the phone, see it on the second phone after a refresh,
and the old file is gone after `DELETE`.

## P4 — Fix the "no photos" (shipped 2026-11-29 on the web)

- Plan picker and plan rows now use the photo thumb (`thumbBox`), not the emoji stamp.
- Recipe screen has «Додати фото» / «Замінити фото» / «Прибрати фото»: a multipart upload the server
  normalises to 640×480 WebP through the sidecar and serves from `/photos/<hash>.webp`.
- `bootstrap` / `/api/recipe/{slug}` now return `photo` and `photo_id`, so the client never guesses a
  path and a dish without a photo falls back to its emoji.
- Still open for P3: per-account ownership, quota, thumbnails at 160 px, WorkManager retry on Android.

## P5 — Remaining screens (2–3 weeks)

Plan (move dishes between days), Shopping (offline-first, optimistic checkboxes, sync queue),
Receipts (camera → async OCR → editable items), Stats. WorkManager for uploads and OCR polling;
ML Kit barcode scanning lives here. Paper tokens come 1:1 from `HANDOFF-design.md`.

## P6 — Backlog: what else is worth adding

Ordered by daily value ÷ effort. Nothing here blocks the phases above.

| # | Feature | Why it earns its place | Effort |
|---|---|---|---|
| 1 | **Offline shopping list with sync** | supermarkets have no signal; the list is the daily tool | 3 d |
| 2 | **Share the list with the household** | two people shopping at once stop buying double | 2 d |
| 3 | **Pantry with expiry dates** | "what expires first" is how you stop wasting food | 2 d |
| 4 | **Auto-plan the week** (from recipes + pantry + time budget) | removes the weekly "what to cook" chore | 3 d |
| 5 | **Search by ingredients you have** | uses the pantry, not a text box | 2 d |
| 6 | **Cook mode**: big steps, keep-screen-on, timers per step | phone on the counter is the real use | 2 d |
| 7 | **Barcode scan → item** (ML Kit, offline DB of PL products) | fastest way to fill a list | 3 d |
| 8 | **Price history per item** from receipts | "was 4,95 last week" is a real saving | 2 d |
| 9 | **Weekly budget** with a live bar | uses data you already have | 1 d |
| 10 | **Favourites + "cook again"** | 46 recipes, you repeat 10 | 1 d |
| 11 | **Receipt → pantry** (one tap "these came home") | closes the loop between buying and cooking | 2 d |
| 12 | **Item-name cleanup** for OCR (`Ku fasz kasz grzkg`) — fuzzy match to a catalogue | makes receipts trustworthy | 2 d |
| 13 | **Units engine** (g/ml/pcs → packs) | the list says "2 шт" when you need "1 pack" | 2 d |
| 14 | **Notifications**: plan for tomorrow, list not synced, pantry expiring | the app should poke, not be opened | 1 d |
| 15 | **Import from a URL** (recipe sites, schema.org JSON-LD) — server-side fetch, no LLM | one tap for the internet's recipes | 2 d |
| 16 | **i18n pl/uk/ru + dark theme** | household members read different languages | 2 d |
| 17 | **Home-screen widget**: today's dish + list count | zero-tap answer | 1 d |
| 18 | **Backups**: nightly `sqlite3 .backup` + photos to cold storage | the homelab already has the disk | 1 d |
| 19 | **Photo of the cooked result** (shared, not per account) | the personal touch 44 stock photos can't give | 1 d |
| 20 | **Share a recipe as a card image** | sending a recipe to a friend in Telegram | 1 d |

Explicitly **not** planned: paid image generation, a public recipe social network, ads, cloud sync
through a third party, in-app purchases.

## Timeline if only evenings and weekends

P0 ~1 week · P1 ~1 week · P2 ~1.5 weeks · P3 ~1 week · P4 one evening · P5 2–3 weeks.
First usable build after **P0+P1+P2**: login, base recipes, add your own. P3 closes the photo loop.

## Verification gates (each phase)

- `cargo test --workspace` and `pytest ocr/tests` stay green; new endpoints get at least one test.
- Every phase ends with a real phone check on the homelab build (`infra/deploy_homelab.sh`), not a
  local demo.
- Data migrations are additive and idempotent; a second run must not change rows.
