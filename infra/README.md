# Cooker infra — runbook

Two containers, one named network, one loopback-only Cloudflare quick tunnel.

| Service | Image | Host port | Purpose |
|---|---|---|---|
| `cooker` | `infra/Dockerfile.server` (Rust, glibc) | `127.0.0.1:8790` | axum API + embedded Mini App + bot long-poll |
| `ocr` | `infra/Dockerfile.ocr` (Python 3.12) | `127.0.0.1:8801` | receipt QR/OCR sidecar, calls nothing outside |

Both bind to loopback: the tunnel is the only public door. `TZ=Europe/Warsaw` in both
(rust image ships `tzdata`, otherwise TZ would silently mean UTC).

## Prerequisites

- Docker Desktop (WSL2 backend) with `C:` shared.
- `cloudflared` on `PATH` (`winget install Cloudflare.cloudflared`), or set `CLOUDFLARED=/path/to/cloudflared.exe`.
- The vault folder exists: `C:\Users\Admin\Documents\Obsidian\Default\40 Cooking`.
- `.env` at the repo root (`cp .env.example .env`, then fill it). The homelab compose also forwards `COOKER_OWNER_EMAIL` / `COOKER_OWNER_PASSWORD` (owner login seed) and cloudflared needs `TUNNEL_TOKEN`.

## First start

```bash
cd D:/Ai/projects/cooker
cp .env.example .env          # once, then edit
docker compose up -d --build
docker compose ps             # ocr must become "healthy" before cooker starts
curl -s http://127.0.0.1:8790/api/health
```

Rebuild only the app after a code change: `docker compose up -d --build cooker`.
Logs: `docker compose logs -f cooker`.

## Tunnel + Mini App menu button

```bash
python infra/tunnel_up.py
```

It runs exactly one `cloudflared tunnel --url http://127.0.0.1:8790 --no-autoupdate`,
reads the `https://*.trycloudflare.com` URL from its output, writes it to
`data/tunnel_url.txt`, then calls Bot API `setChatMenuButton` (web_app, «Cooker»,
`<url>/#/today`) and `setMyCommands` (`/plan /shop /receipt /menu`), and prints the
`getChatMenuButton` read-back so the registration is proven, not assumed.

- Re-running is safe: a stored URL that still answers HTTP 200 is reused and nothing is restarted.
- Before starting a tunnel it kills cloudflared processes whose command line mentions `:8790` — other tunnels on this PC are left alone.
- The tunnel is detached: it keeps running after the script exits, and writes to `data/tunnel.log`.
- Quick-tunnel URLs are ephemeral. If cloudflared dies or the PC reboots, run the script again and the bot button is re-pointed. Until then the old button opens a dead URL.
- It refuses to register a URL whose origin is not serving — start the stack first.
- `python infra/tunnel_up.py --self-test` checks the URL/port parsers and the `.env` parser offline.

Stop it by killing the PID logged in `data/tunnel.log` (`taskkill /PID <pid>`). Do not use
`taskkill /IM cloudflared.exe` — that also kills the named tunnels running on this PC.

## Dev run without Docker

```bash
cd D:/Ai/projects/cooker
cargo run -p cooker-server        # from the repo root: .env uses relative ./data paths
```

The server reads `.env` itself. If it ever stops doing that, export the values with quotes —
the vault path contains spaces, so `source .env` breaks on that line:

```bash
export COOKER_VAULT_DIR="C:/Users/Admin/Documents/Obsidian/Default/40 Cooking"
```

The OCR sidecar can also run on the host (`COOKER_OCR_URL=http://127.0.0.1:8801` is the dev default):

```bash
pip install -r ocr/requirements.txt
python ocr/server.py          # OCR_HOST/OCR_PORT override host/port
```

The image's `CMD` is `python server.py` and sets `OCR_HOST=0.0.0.0` — the sidecar's own default
(`127.0.0.1`) would be unreachable from the `cooker` container. **If the entrypoint is renamed,
edit `infra/Dockerfile.ocr` or add `command:` to the `ocr` service**, otherwise the container
exits at start.

## The vault mount on Windows

```
C:/Users/Admin/Documents/Obsidian/Default/40 Cooking  ->  /vault  (rw)
```

- Only `40 Cooking/` is mounted; the rest of the vault is invisible to the app.
- The path is written twice — `docker-compose.yml` (bind source) and `.env` (`COOKER_VAULT_DIR`, used by non-Docker runs). Change both or the container keeps reading the old folder.
- Writes come from the container as uid 10001 through Docker Desktop's file sharing and land as normal Windows files. The vault is read-only to the app: `/api/shopping/sync` was removed (owner decision D-2026-11-29-nosync), so `🛒Список покупок.md` is never modified by Cooker; the database is the only store for shopping items.
- If Docker Desktop says "file sharing is not enabled for C:", enable it in Settings → Resources → File sharing.

## Bot token rotation

1. BotFather → `/mybots` → Cooker → API Token → Revoke, copy the new token.
2. Put it in `.env` as `COOKER_BOT_TOKEN=...`.
3. `docker compose up -d cooker` — a recreate, not a restart; `restart` keeps the old environment.
4. `python infra/tunnel_up.py` — the menu button URL does not change but re-registering proves the new token works (`getChatMenuButton` read-back).

Revoking the token also invalidates any `initData` signed by the old bot; users reopen the Mini App and it re-authenticates.

## Receipts: where they live, how they are pruned

- Photos: `data/receipts/<sha256>.<ext>` on the host (bind mount `./data:/data`), stored by content hash and compressed on save. The `ocr` container sees the same folder read-only, because the server hands it `image_path` values.
- Rows: `receipts` + `receipt_items` in SQLite — dev compose keeps it in the named volume `cooker-db` at `/db/cooker.db`; the homelab keeps it at `/data/db/cooker.db`.
- Retention: 90 days (`receipts::prune`, `receipts.rs`). The daily job deletes receipts older than 90 days, and with them the photo file and the `receipt_items` rows (FK `ON DELETE CASCADE`). Deleting a receipt in the UI removes its photo too; orphan files are swept as well.
- Manual backup = copy `data/`. Nothing else is stateful.

## Troubleshooting

| Symptom | Cause / fix |
|---|---|
| `docker compose` errors on `env_file` | `.env` missing — `cp .env.example .env`. |
| `cooker` exits with `GLIBC_2.xx not found` | Builder and runtime glibc diverged: keep the builder on `-slim-bookworm` to match `debian:bookworm-slim`. |
| `SQLITE_BUSY` / `SQLITE_IOERR` / very slow writes | Historical (dev compose already uses the named volume `cooker-db` at `/db`): SQLite WAL must not live on a Windows bind mount. On a host mounting `./data` from Windows without the named volume, switch SQLite to a named volume. |
| Tunnel URL answers 502 | Origin down: `docker compose ps`, `curl 127.0.0.1:8790/api/health`. |
| `ocr` unhealthy forever | Its `/health` is not up or the entrypoint is wrong — `docker compose logs ocr`. |
| Bot button opens an old URL | cloudflared restarted; run `python infra/tunnel_up.py`. |

`PROD=0` in `.env` keeps `POST /api/auth/dev` (header `X-Dev-Key`) enabled. That key is a full
login and the tunnel is public: set `PROD=1` whenever the app is reachable from the internet
for more than your own debugging.

## Later: named tunnel instead of a quick tunnel

A zone exists for this (`nazarii.space`, active, free plan) and the account already runs four
named tunnels, so a stable `cooker.nazarii.space` is a drop-in replacement later: create a
tunnel, point its ingress at `http://127.0.0.1:8790`, add the DNS CNAME, and replace the
`start_tunnel()` call with `cloudflared tunnel run <name>` — everything after the URL parse
(menu button, commands) stays as is.
