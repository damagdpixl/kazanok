# Cooker on the homelab — deploy notes (2026-11-28)

Host: `damagdserver` (HP t630, Debian, 192.168.0.109), SSH alias `hpt630`.
Public entry: **https://cooker.nazarii.space** through a named Cloudflare tunnel.

## What is where

| Piece | Location |
|---|---|
| Repo | `/DATA/AppData/cooker` (copied from the PC, `target/`, `.git`, `data/` excluded) |
| Compose | `/DATA/AppData/cooker/docker-compose.homelab.yml` |
| Secrets | `/DATA/AppData/cooker/.env` (+ `TUNNEL_TOKEN` appended) |
| App data / receipts | `/DATA/AppData/cooker/data` (uid 1000) |
| SQLite | `/DATA/AppData/cooker/data/db/cooker.db` — bind mount is fine: ext4, the 9p/WAL caveat was Windows-only |
| Vault (source) | `/home/damagdpixl/Documents/Obsidian Vault/00 Cooking` |
| App port | `127.0.0.1:8790` (loopback only), OCR `127.0.0.1:8801` |
| Tunnel | Cloudflare tunnel `cooker`, id `365464f0-06cb-4cad-b3df-7f85d201a6b3`, connector container `cooker-tunnel` (`network_mode: host`) |
| DNS | `cooker.nazarii.space` CNAME → `365464f0-….cfargotunnel.com`, proxied |

Containers run as **uid 1000 (`damagdpixl`)** so the vault and `data/` stay writable by the same
user that owns them; the image's default uid 10001 cannot write into the vault.

## Build here, run there (owner rule)

The t630 never compiles Rust. `infra/deploy_homelab.sh` does the whole loop:

```bash
bash infra/deploy_homelab.sh          # build on this PC -> docker save | ssh docker load -> up --no-build
bash infra/deploy_homelab.sh --ocr    # same, forcing the OCR image to rebuild
```

`docker-compose.homelab.yml` therefore has **no `build:` sections** — images arrive by `docker load`
and are started with `--no-build`. `docker save` preserves the image's creation time, so an image
listing that says "8 hours ago" on the server usually means "built 8 hours ago on the PC".

## Commands

```bash
bash infra/deploy_homelab.sh                                          # ship + restart
ssh hpt630 'docker logs --tail 50 cooker'
ssh hpt630 'docker compose -f /DATA/AppData/cooker/docker-compose.homelab.yml ps'
```

Tunnel config lives in Cloudflare (remote-managed): `GET /accounts/<account>/cfd_tunnel/<id>/configurations`.
Ingress: `cooker.nazarii.space → http://127.0.0.1:8790`, then `http_status:404`.

## Vault: two copies, pulled every 15 minutes

The app reads and writes the server-side vault. The PC copy (`C:\Users\Admin\Documents\Obsidian\Default\00 Cooking`)
is what Obsidian on the desktop shows, and LiveSync feeds the phone from the PC's CouchDB — the
homelab vault has the plugin but no CouchDB credentials configured, so it is **not** a sync peer.

Therefore:

- `infra/vault_pull.sh` — Windows scheduled task **cooker-vault-pull**, every 15 min; copies
  homelab → PC with `--keep-newer-files` (a newer local edit is never clobbered). Exit code 2 from
  `tar` means "nothing newer", so the script treats it as success.
- `infra/vault_push.sh` — run by hand after editing recipes in Obsidian on the PC (same newest-wins rule).

Known limit: if a recipe is edited on the PC and pushed while the app also edits the shopping list,
the newest file wins per file — no merge. The two writers touch different files by design.

## Moving off the quick tunnel

The old `*.trycloudflare.com` URL and the PC container are only a fallback. Once
`cooker.nazarii.space` answers, the bot menu button is repointed there, and the PC container
(`docker stop cooker` on the PC) is no longer needed except for development.

Done on 2026-11-28: PC container stopped, PC `cloudflared` stopped, bot menu button set to
`https://cooker.nazarii.space/#/today`.

## Cloudflare behaviour worth knowing

Requests with a script UA (`Python-urllib/3.x`) to `/api/auth` can get **403** from Cloudflare's bot
protection while the same request from a browser gets **200**. Verify the auth path from a browser
context, not with python/curl defaults; if a real client ever hits the 403, add a WAF *skip* rule for
`cooker.nazarii.space` rather than loosening the app.
