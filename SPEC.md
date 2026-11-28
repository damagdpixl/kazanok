# Cooker — Telegram Mini App for recipes, weekly plan, shopping list and receipts

Status: build in progress. Source of truth for decisions: this file. Every subagent reads it before writing code.
Method: gstack pipeline (vendor/gstack) — think → plan (council) → build → review → test → ship → reflect.

## 1. Locked product decisions (owner answers, 2026-11-28)

| # | Decision |
|---|---|
| Scope | Recipes + weekly plan + auto shopping list + receipts & spending + **OCR from photo** |
| Recipes source | Read `.md` files from the Obsidian vault directly + "Оновити" button (no copy) |
| Vault write-back | **Only** `🛒Список покупок.md`, with in-app confirmation. Everything else read-only |
| `Рецепти тижня.md` | Delete (content moved into the app) |
| UI language | Ukrainian |
| Hosting | Dev build: this PC (Docker). Later: homelab (rsync of the whole disk covers backups — no app-level backups) |
| Receipt OCR | Local & free: Polish fiscal QR first, OCR fallback |
| Receipt data | Line items + categories + link to plan/shopping list |
| Receipt semantics | Receipt = fact (spend), vault shopping list = plan; app reconciles them |
| Budget | Month stats only, **no limits** in v1 |
| Receipt photos | Keep locally, compressed |
| Receipt retention | **3 months** (photos + items pruned by a daily job) |
| Visual | Dark "glass + gradients", big cards (Linear/Things-like), emoji+gradient covers, no photo assets |
| Navigation | Bottom tabs: Сегодня / Рецепти / План / Покупки / Чеки |
| Recipe screen | Portions ×1 / ×2 / ×4, "додати в список покупок", approximate КБЖУ (labelled ≈) |
| Nutrition | Approximate kcal/protein/fat/carbs computed from a built-in per-100 g ingredient table — never invented numbers |
| Access | Invite codes (like the owner's other bots) + Telegram `initData` verification; owner id `485547096` |
| Storage | SQLite + JSON export |
| Language/runtime | **Rust everywhere it fits** |
| Server stack | `axum` + `tokio` + **`rusqlite` (sync, behind `spawn_blocking`)** |
| Frontend | One `index.html` + vanilla JS, **no build step**, embedded into the binary |
| OCR | Python sidecar inside the same image (223 MB-ish), Rust calls it over localhost HTTP |
| Vault mount | Only `00 Cooking/` mounted **rw** into the container (`/vault`) |
| Bot updates | Long-poll inside the Rust service (no webhook) |
| Plan model | One dish per day, 7-day view, no breakfast/lunch/dinner slots |
| Shopping list | Aggregate ingredients of the plan, merge duplicates, normalise to g/ml/pcs, round up to buyable packages |
| Pantry | Simple "what's already at home" list; those items are excluded from the generated list |
| Сегодня tab | What to cook today + quick receipt capture + month spend |
| Receipt entry | Photo in Telegram chat **and** in the Mini App |
| Categories | Polish product-name dictionary → category, manually editable |
| Stores | Auto-detected from receipt name/NIP, no fixed list |
| Currency | PLN only |
| Reconciliation | Auto name matching + manual fix, shows bought/not-bought and overspend vs plan |
| Notifications | Weekly spending report only |
| Bot name | **Cooker** — @Cooker_sdfglkjhsdgkhjfl_bot |

## 2. Runtime topology

```
Telegram ──long-poll──► cooker-server (Rust, axum) ──HTTP──► ocr-service (Python, 127.0.0.1:8801)
      ▲                        │
      │                        ├── /vault  (bind mount, rw, only 00 Cooking)
      └── Mini App (index.html)│── /data/cooker.db (SQLite)
           (embedded, served   │── /data/receipts/*.jpg (3-month retention)
            by the same port)  └── static assets embedded in binary
Cloudflare quick tunnel ──► 127.0.0.1:8790 (public HTTPS for the WebApp + menu button)
```

Ports: server **8790**, OCR sidecar **8801** (loopback only). Container name `cooker`.

## 3. Repository layout and file ownership

```
projects/cooker/
  SPEC.md                      (this file, owner: parent)
  crates/cooker-core/          Rust lib: vault parser, models          → agent B1
  crates/cooker-domain/        Rust lib: shopping/packages/nutrition/receipt matching → agent B2
  crates/cooker-tg/            Rust lib: Telegram long-poll, invites, commands → agent B3
  crates/cooker-server/        Rust bin: axum, rusqlite, API, embedding  → parent (wave B)
  ocr/                         Python sidecar (QR + OCR + parser)      → agent B4
  web/index.html               Mini App (single file, no build)        → agent B5
  infra/                       Dockerfile, compose, tunnel launcher, README → agent B6
  vendor/gstack/               reference methodology (read-only)
  .env                         BOT_TOKEN, OWNER_ID, paths (never committed)
```

Rule: an agent writes **only inside its own directory**. No cross-directory edits; if a contract looks
wrong, say so in the completion note instead of editing someone else's file.

## 4. Data contracts

### 4.1 Parsed recipe (produced by `cooker-core`, consumed by everything)

```json
{
  "slug": "pasta-karbonara",
  "file": "Паста Карбонара.md",
  "emoji": "🍝",
  "title": "Паста Карбонара",
  "kind": "savory|sweet",
  "time_text": "~30 хв",
  "time_min": 30,
  "portions_text": "2 особи × 2 дні",
  "servings": 4,
  "ingredients": [{"raw":"Спагеті — 200 г","name":"спагеті","qty":200.0,"unit":"g","optional":false}],
  "steps": ["1. ..."],
  "tips": ["..."],
  "tags": ["паста"]
}
```

Unit vocabulary: `g`, `ml`, `pcs`, `tbsp`, `tsp`, `pinch`, `to_taste`, `pack`.
Quantity text that cannot be parsed stays `qty: null` with `raw` preserved — never invented.

### 4.2 OCR sidecar API (`ocr/`)

`POST http://127.0.0.1:8801/ocr` with `{"image_path": "/data/receipts/abc.jpg"}` or raw bytes; response:

```json
{"ok":true,"store":"BIEDRONKA","nip":"...","date":"2026-11-28","time":"14:32","total":87.43,
 "qr_raw":"...","engine":"qr|ocr|both","items":[{"name":"MLEKO 2% 1L","qty":1,"unit":"pcs","price":3.29,"category":"dairy"}],
 "confidence":0.0,"raw_text":"..."}
```

`GET /health` → `{"ok":true,"ocr":"rapidocr","qr":"zxing"}`. Must degrade to OCR-only when the QR is
absent/unreadable and to manual entry when OCR confidence is low (`confidence < 0.5`).

### 4.3 HTTP API (produced by `cooker-server`, consumed by `web/index.html`)

All routes under `/api`, JSON, bearer auth except `/api/auth`. Token via `Authorization: Bearer <t>`.

| Method | Path | Purpose |
|---|---|---|
| POST | `/api/auth` | `{init_data}` → `{token,user}`; verifies Telegram HMAC, allowlist/invite only |
| POST | `/api/auth/dev` | dev-only login with `X-Dev-Key` (`.env`), disabled when `PROD=1` |
| GET | `/api/bootstrap` | recipes list + plan + shopping + month totals in one payload |
| POST | `/api/refresh` | re-parse `/vault`, returns counts and parse warnings |
| GET | `/api/recipe/{slug}` | full recipe + nutrition estimate |
| GET/POST/DELETE | `/api/plan` | `{date,slug}`; returns 7-day plan |
| GET | `/api/shopping` | current list (generated + manual items, with done flags) |
| POST | `/api/shopping/generate` | `{dates:[...]}` → aggregated list, pantry excluded |
| PATCH | `/api/shopping/{id}` | `{done:bool}`, `{qty:..}`, `{name:..}` |
| POST | `/api/shopping/sync` | writes `🛒Список покупок.md`; requires `{confirm:true}`. **Merge by item name** (owner decision 2026-11-28): existing line updated/marked, new line appended, manual notes and the `# **Меню:**` block never touched. Merge by item name; never rewrite the whole block |
| GET/POST/DELETE | `/api/pantry` | pantry items |
| POST | `/api/receipts` | multipart photo → OCR draft, returns receipt draft |
| GET | `/api/receipts?month=YYYY-MM` | receipts + items |
| PATCH | `/api/receipts/{id}` | edit store/date/total/items/categories |
| DELETE | `/api/receipts/{id}` | delete receipt + photo |
| GET | `/api/stats?month=YYYY-MM` | totals by category/store/day, vs plan estimate |

Errors: `{"error":{"code":"...","message":"..."}}`, HTTP 4xx/5xx. No stack traces to the client.

### 4.4 SQLite schema (`/data/cooker.db`, WAL)

```sql
users(id INTEGER PRIMARY KEY, tg_id INTEGER UNIQUE NOT NULL, name TEXT, role TEXT DEFAULT 'member', created_at TEXT);
invites(code TEXT PRIMARY KEY, created_by INTEGER, used_by INTEGER, used_at TEXT, created_at TEXT);
recipes(slug TEXT PRIMARY KEY, title TEXT, emoji TEXT, kind TEXT, time_min INTEGER, servings INTEGER, json TEXT, parsed_at TEXT);
plan(day TEXT PRIMARY KEY, slug TEXT NOT NULL, portions REAL DEFAULT 1.0);
pantry(id INTEGER PRIMARY KEY, name TEXT UNIQUE, qty REAL, unit TEXT, updated_at TEXT);
shopping(id INTEGER PRIMARY KEY, name TEXT, qty REAL, unit TEXT, category TEXT, source TEXT, done INTEGER DEFAULT 0, note TEXT, updated_at TEXT);
receipts(id INTEGER PRIMARY KEY, store TEXT, nip TEXT, day TEXT, total REAL, currency TEXT DEFAULT 'PLN', photo TEXT, qr_raw TEXT, engine TEXT, created_by INTEGER, created_at TEXT);
receipt_items(id INTEGER PRIMARY KEY, receipt_id INTEGER REFERENCES receipts(id) ON DELETE CASCADE, name TEXT, qty REAL, unit TEXT, price REAL, category TEXT, matched_shopping_id INTEGER);
settings(key TEXT PRIMARY KEY, value TEXT);
```

Timestamps: ISO-8601 UTC. Money: REAL is acceptable at this scale (2 decimals, PLN).

## 5. UI specification (web/index.html)

- Telegram WebApp SDK loaded and guarded (`window.Telegram?.WebApp`), page works in a plain browser for testing.
- Theme: dark by default, "glass" cards (`backdrop-filter: blur(20px)`), gradient accents per dish emoji
  (deterministic hue from slug), 8 px spacing scale, 17 px base text, tap targets ≥ 44 px, sticky bottom
  tab bar with 5 tabs, safe-area padding, no spinners without a skeleton.
- Screens: Сегодня (dish of the day, quick receipt, month spend), Рецепти (search + filter sweet/savory,
  big cards, emoji gradient covers), Рецепт (portions ×1/×2/×4, ingredients, steps, ≈КБЖУ, "додати в
  список"), План (7 day rows, pick dish via bottom sheet), Покупки (grouped by category, checkboxes,
  pantry toggles, "згенерувати", "синхронізувати з vault" with confirm), Чеки (capture/upload, list,
  detail with editable items and categories, month stats with bars).
- All server data rendered with `textContent`/`createElement`; never `innerHTML` with user data.
- Numbers: `1 234,56 zł`, spaces around `/`, no fake loading bars.

## 6. Verification gates (a claim of "done" needs the command output)

1. `cargo test --workspace` green, `cargo build --release` clean.
2. `python -m pytest ocr/tests` green (synthetic receipt fixture, no network).
3. `docker compose up -d --build` → `curl -s localhost:8790/api/health` → `{"ok":true}`.
4. `/api/bootstrap` returns 46 recipes after `POST /api/refresh` against the real vault.
5. Quick tunnel URL returns the page (200, > 20 kB) and `setChatMenuButton` reads back the web_app.
6. A real receipt photo goes end-to-end (OCR → draft → saved row) — verified by `curl` output, not by claim.
7. Screenshot of each tab read back with vision before "slick UI" is claimed.

## 7. Non-goals for v1

Meal-slot planning (breakfast/lunch/dinner), budgets/limits, multi-language UI, recipe editing in-app,
nutrition precision, receipt share/export beyond JSON, multi-currency, cloud backups, iOS/Android native.

**Constraint (owner, 2026-11-28): SSH to the homelab is disabled — never attempt it.** Dev build runs on
this PC; the later homelab move is the owner's own rsync/git-pull job, assisted only through files we ship.

## 8. Council question (open at dispatch time)

The plan's weakest joint: turning 46 free-form Ukrainian `.md` notes into reliable structured data without
an LLM at runtime, and keeping the receipt↔shopping reconciliation honest. Parent's pre-committed position:
**strict deterministic parser + visible parse warnings + manual fix-up in the UI**, no runtime LLM; a
one-time LLM structuring pass is acceptable only if it lands as a checked-in JSON fixture that the parser
validates against.

## 9. Council verdict (2026-11-28, four voices — reports in `reports/council/`)

Raw positions are in `reports/council/{architect,skeptic,pragmatist,critic}.md`. Scope stays as the owner
decided (40 answers); the voices are used as a defect list, not as a re-scoping tool.

**Adopted (with the mechanism):**
1. **Vault write hardened** — read → sha256 → merge by normalised item name → re-read and refuse on drift
   (409) → temp file in the same directory + fsync + rename with retries → one `.bak`. Lines outside
   `- [ ]` items are never rewritten; the `# **Меню:**` trailer is untouched. *(Architect, Critic)*
2. **`qty: null` flows intact** — 55 of 540 ingredient lines (10 %) carry no number; they reach the UI as
   raw text, are never rounded or converted, and never enter nutrition sums. *(Architect, Pragmatist)*
3. **Nutrition is labelled as coverage** — `≈`, per serving, with `unknown[]`; `None` renders as «—», never 0.
   *(Architect, Critic)*
4. **Receipts: QR = total/NIP/date only** — items are OCR-only and always editable; the fiscal QR provably
   carries no line items, so the UI never pretends otherwise. *(all four)*
5. **Idempotency for the replayed long-poll** — receipts deduplicated by photo sha256, invites redeemed with
   `UPDATE … WHERE used_by IS NULL`, plan writes are upserts. *(Critic)*
6. **`initData` check-string drops `hash` *and* `signature`**; `auth_date` window 24 h; bearer token is
   stateless HMAC with 30-day expiry. *(Critic)*
7. **Retention prunes by `created_at`, not by the OCR day**, and also sweeps orphan photos. *(Critic)*
8. **Photo hashes as filenames** — the same receipt uploaded twice resolves to one row. *(Critic)*
9. **DB stays off the Windows bind mount**: compose puts SQLite in a named volume (`/db`), photos and the
   tunnel URL stay on the bind mount (`/data`). *(Critic — WAL corruption on 9p/virtiofs)*
10. **Counts are explicit**: `Книга рецептів/` holds 47 notes = 46 recipes + `тимчасова нотатка.md`;
    `/api/refresh` returns recipes **and** warnings, and never deletes the cache when the vault is missing.
    *(Architect — this is also the homelab fallback: the homelab has no `/vault`, so `recipes` survives)*

**Rejected, with reasons:**
- *Cut OCR, nutrition, receipts, invites, 5 tabs, weekly report* (Skeptic) — the owner decided these in the
  40-answer round; the mitigations above remove the "silent wrong number" risk it was pointing at.
- *Copy the vault instead of reading live* (Skeptic) — live read is the owner's decision; the missing-vault
  fallback in (10) covers the homelab case.
- *One crate instead of four* (Pragmatist) — the four crates already exist, are green and have disjoint
  ownership; merging them now is churn, not savings.
- *Drop pantry / invites* (Pragmatist) — both are already implemented and cost nothing at runtime.
- *Refuse to boot on `getUpdates` 409* (Critic) — a second poller is the Hermes gateway's own bot, not this
  token; the client backs off 3/6/12/24/30 s and logs `poll #N`, which is enough for one owner.

