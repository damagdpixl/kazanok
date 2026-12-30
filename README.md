# Cooker

Telegram Mini App over your Obsidian cookbook: browse 46 recipes, plan the week, generate the
shopping list (stored in SQLite), photograph receipts and see the month's spending. One Rust
binary (axum + rusqlite, the page is embedded), one Python OCR sidecar, Docker.

Owner decisions and the full contract: `SPEC.md` (40 locked answers + the council verdict).
Council reports: `reports/council/`.
Living project docs (read in this order): `PROGRESS.md` (current task + `next:` + log) →
`KNOWNISSUES.md` (open verified/suspected issues) → `GOTCHAS.md` (solved traps) →
`DECISIONS.md` (decision index linking SPEC/council). `HANDOFF-*.md` are frozen history.

## Layout

```
crates/cooker-core     vault .md → typed recipes (5 fixture-vault tests always on; 7 real-vault tests #[ignore])
crates/cooker-domain   shopping aggregation, package rounding, ≈КБЖУ, PL receipt categories, reconcile
crates/cooker-tg       Bot API client, long-poll, invite codes, command router
crates/cooker-server   axum API + static page + SQLite + bot wiring + receipt pipeline
ocr/                   Python sidecar: fiscal QR (zxing) + RapidOCR + Polish receipt parser
web/index.html         the Mini App, one file, no build step
infra/                 Dockerfiles, schema.sql, tunnel launcher, runbook
data/                  receipts (hashed .jpg), tunnel_url.txt, logs, archive/
```

## Run it (dev, this PC)

```bash
# 1. OCR sidecar
cd ocr && ./.venv/Scripts/python.exe server.py        # 127.0.0.1:8801

# 2. server (reads .env: token, owner id, vault path, dev key)
cargo run -p cooker-server                            # 127.0.0.1:8790

# 3. public HTTPS for Telegram + menu button
python infra/tunnel_up.py                             # writes data/tunnel_url.txt, sets the bot menu
```

Browser check without Telegram: `http://127.0.0.1:8790/?key=<COOKER_DEV_KEY>#/today`
(the key is exchanged for a 30-day bearer token; `<...>?demo=1` renders the mock data).

## Run it (Docker)

```bash
docker compose up -d --build      # cooker (8790) + ocr (8801), both loopback-only
docker compose logs -f cooker
```

Mounts: `./data → /data` (receipt photos, tunnel URL, logs), named volume `cooker-db → /db`
(SQLite does **not** live on the Windows bind mount), and the vault folder → `/vault` **rw**
(`40 Cooking` only). `docker compose down -v` deletes the database.

## Bot

* Token/owner live in `.env` (`COOKER_BOT_TOKEN`, `COOKER_OWNER_ID`) — never committed.
* Open `t.me/Cooker_sdfglkjhsdgkhjfl_bot` and press **Start** once: until the bot has a chat with
  you, Telegram refuses a chat-specific menu button (`Bad Request: user not found`).
* Commands: `/menu /plan /shop /receipt /stats /invite`. Photos of receipts work in the chat.
* `/invite` mints a single-use `t.me/<bot>?start=inv_XXXXXX` link; only ids that are in `users`
  pass `initData` auth.
* Weekly spending report: Monday 09:00 local, one message. Nothing else is pushed.

## Behaviour that protects your data

* **Shopping list** — stored in SQLite only; the vault is read-only to the app. `/api/shopping/sync`
  and its write-back into `🛒Список покупок.md` were removed by owner decision
  D-2026-11-29-nosync (`DECISIONS.md`).
* **Receipts** — three inputs, one parser: a photo (QR gives store/NIP/date/total, line items come
  from OCR), an e-paragon `.json` (exact items, discounts and deposit), or a fiscal `.pdf` (rendered
  with pypdfium2 and OCR'd when the page has no text layer). Items are always editable.
  Photos are stored by content hash (the same receipt twice = one row) and pruned after 90 days
  together with their rows; orphan files are swept too.
* **Nutrition** — computed from a 155-row per-100 g table; unknown ingredients are listed, `None`
  is shown as «—», never as 0. Labelled «≈».
* **Auth** — `initData` HMAC (check-string excludes `hash` and `signature`), 24 h freshness,
  stateless 30-day bearer token, owner allowlist + invites.

## Dish photos (free-licensed, no paid generation)

`tools/fetch_photos.py` harvests CC0/PDM/CC-BY candidates from Openverse (and Wikimedia
categories), refuses share-alike, and converts the picked photo to a 640×480 WebP:

```bash
python tools/fetch_photos.py --source openverse --dish borshch --query "borscht red beet soup"
python tools/fetch_photos.py --convert            # raw/<slug>/chosen.jpg -> <slug>.webp
python tools/fetch_photos.py --manifest           # manifest.json + CREDITS.md
```

44 of 46 dishes have a photo (1.55 MB total); the rest fall back to the emoji stamp. Every pick was
gated by eye on a contact sheet — the free pool contains good shots and junk alike, so nothing is
deployed unreviewed. Credits: `web/assets/dishes/CREDITS.md`.

## Motion

Eight CSS modules in `web/motion2/` are inlined into `web/index.html`; they read tokens only and are
driven by hooks the app sets, never by DOM insertion:

| hook | set when | effect |
|---|---|---|
| `.screen.is-enter` + `#app.m-route-{fwd,back}` | route key change only | 120–140 ms block rise + fade |
| `data-tap="check|uncheck|pantry"` | the row the finger touched | stamp, strike, switch squash — once |
| `.overlay.is-open` / `.is-closing` | sheet open / close | 320 ms paper in, 200 ms out |
| `.toast.is-open` / `.is-leaving` | mount / 2.6 s later | 180 ms in, 140 ms out |
| `is-scanning` / `is-ok` / `is-fail` | receipt upload | one honest OCR state, no fake loop |
| `is-loading` / `is-done` | "generate from plan" | button busy → settle |

Contract: `web/motion2/{RULES.md,CONTRACT.md}` (measured: 80 elements animating transform+opacity =
0 % dropped frames; `box-shadow` at 80 = 38 %, `width` at 40 = 24 % — both banned).

## Known limits (honest list)

1. Ingredient names keep the note's grammar («панчетти», «часнику»): no lemmatiser, and a shopping
   line can read oddly. Categories are derived per word, so they are right more often than the names.
2. OCR accuracy is proven only on a synthetic receipt fixture; a crumpled thermal print will need
   manual fixes. The fiscal QR never carries line items, so items are OCR-or-typed by design.
3. Plan supports several dishes per day and does not deduplicate: adding the same dish twice
   doubles its ingredients (KI-6).
4. Merging is not done in the vault (the app never writes it), and shopping lines keep the note's
   grammar: «сіль» and «солі» stay two lines.
5. No prices in the vault: «overspend vs plan» has no price source and is not shown.
6. On the homelab the vault is shipped by `infra/deploy_homelab.sh` to `/DATA/AppData/cooker/vault`
   and bind-mounted as `/vault`, so nightly refresh works. On a host without that mount the app
   serves the last parsed `recipes` table and `/api/refresh` fails loudly (KI-9).

## Architecture / health
<!-- verified: 2026-12-30 OCR pytest via ocr/.venv/Scripts/python.exe -m pytest ocr/tests -q -> 40 passed; Docker rust:bookworm cargo test --workspace 2026-12-30 -> 106 passed / 0 failed / 8 ignored; prod health 2026-12-17 -> {"ok":true,"recipes":46,"vault_age":1030,"version":"1.2.5"}; vault folder on this host is 40 Cooking. Build/test commands: docs/BUILD.md. -->

```mermaid
flowchart LR
  ANDROID["Android app"]
  WEB["Web Mini App (embedded web/index.html)"]
  TUNNEL(("Cloudflare Tunnel<br/>kazanok.nazarii.space"))
  SRV["Rust cooker-server :8790<br/>snapshot / auth / photos APIs"]
  DB[("SQLite: dev named volume cooker-db → /db/cooker.db; homelab /data/db/cooker.db")]
  OCR["OCR Python pipeline :8801<br/>receipts (zxing + RapidOCR)"]
  ANDROID -->|"HTTPS + Bearer token"| TUNNEL
  WEB -->|"same-origin API via tunnel"| TUNNEL
  TUNNEL -->|"public HTTPS ingress to 127.0.0.1:8790"| SRV
  SRV -->|"reads/writes users, recipes, plan, receipts"| DB
  SRV -->|"POST /ocr receipt photo"| OCR
```

| Node | Type | Run | Health command | Expected |
|---|---|---|---|---|
| Android app (`android/`) | client | `cd android && gradle assembleDebug` (debug) / `bash android/scripts/build_all.sh` (signed release; no Gradle wrapper in repo) | APK exists at `android/app/build/outputs/apk/debug/app-debug.apk` (or `release/app-release.apk`) after build | build exit 0 |
| Rust cooker-server (`crates/cooker-server`, :8790) | service (prod: homelab container) | `cargo run -p cooker-server` (dev) / `docker compose up -d --build` | `cargo test --workspace` (Docker route on this host — no MSVC) | green — Docker 2026-12-30: 106 passed, 0 failed, 8 ignored (7 vault + 1 live tg; KI-1/K-V12 fixed, shipped in 1.2.5) |
| Rust cooker-server (prod health) | service (prod) | homelab via `bash infra/deploy_homelab.sh` (PC builds, `docker save` → `docker load`, `--no-build`) | `curl -s https://kazanok.nazarii.space/api/health` | `200 {"ok":true,"recipes":46,...}` — verified 2026-12-17 after 1.2.5 deploy: `{"ok":true,"recipes":46,"vault_age":1030,"version":"1.2.5"}` |
| SQLite `/data/db/cooker.db` | store (homelab) / named volume `cooker-db → /db` in dev compose | started with cooker-server | `curl -s https://kazanok.nazarii.space/api/health` (proxy: recipes served from DB) + `docker compose logs -f cooker` | `ok:true`, no `SQLITE_BUSY`/`SQLITE_IOERR` in logs (not run against a local stack in pilot) |
| OCR Python pipeline (`ocr/`, :8801) | sidecar | `ocr/.venv/Scripts/python.exe ocr/server.py` (dev: `cd ocr && ./.venv/Scripts/python.exe server.py`) | `ocr/.venv/Scripts/python.exe -m pytest ocr/tests -q` | all pass — verified 2026-12-30: 40 passed (`.venv` present on this host); sidecar `GET /health` → `{"ok":true,"ocr":"rapidocr","qr":"zxing"}` per `SPEC.md` §4.2 |
| Cloudflare Tunnel `kazanok.nazarii.space` | external | `python infra/tunnel_up.py` | `curl -s https://kazanok.nazarii.space/api/health` | same `200 ok:true` through the public URL — verified 2026-12-16 pilot |
| Local Docker stack (cooker + ocr) | services (dev) | `docker compose up -d --build` | `docker compose ps` then `curl -s http://127.0.0.1:8790/api/health` | `ocr` healthy before `cooker` starts; health `{"ok":true,"recipes":46,...}` (not run in pilot) |

## Verification (what "working" means here)

```bash
cargo test --workspace                     # 106 passed + 8 ignored (7 vault + 1 live tg; Docker route, docs/BUILD.md)
ocr/.venv/Scripts/python.exe -m pytest ocr/tests   # 40 tests, synthetic fixture
curl -s localhost:8790/api/health          # {"ok":true,"recipes":46,...}
curl -s <tunnel>/api/health                # same through the public URL
```
UI screenshots of every tab with live data: `web/live-*.png`.

## License

MIT — see [LICENSE](LICENSE).
