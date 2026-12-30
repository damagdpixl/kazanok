# Build and test commands — Cooker (Kazanok)

Commands run from the repository root unless noted. These are the working entry points on the
development host (Windows + git-bash); the dated `HANDOFF-kazanok-1.1.md` is frozen history and
still mentions `./gradlew` and `docs/BUILD.md` from before this file existed.

## Rust workspace

The host has no MSVC linker, so the test route is Docker (image `rust:1.99-bookworm`; the server
image builder uses `rust:1.99-slim-bookworm`):

```bash
docker run --rm -v "D:/Ai/projects/cooker":/src -w /src rust:1.99-bookworm cargo test --workspace
```

Expected: **106 passed, 0 failed, 8 ignored** — 7 vault tests in `crates/cooker-core` marked
`#[ignore = "needs Obsidian vault"]` (the always-on parser coverage is the 5 fixture-vault tests in
`crates/cooker-core/tests/fixture_vault.rs`) plus `crates/cooker-tg/tests/live.rs` (live Telegram
API smoke, also `#[ignore]`).

Dev server (host linker/MSVC required for a local build):

```bash
cargo run -p cooker-server
```

## OCR sidecar (Python)

```bash
ocr/.venv/Scripts/python.exe -m pytest ocr/tests -q     # 40 passed, synthetic fixture
ocr/.venv/Scripts/python.exe ocr/server.py              # 127.0.0.1:8801
```

On Linux/macOS use `ocr/.venv/bin/python`. Fresh venv: `python -m venv ocr/.venv` then
`pip install -r ocr/requirements.txt`.

## Android

There is **no Gradle wrapper** in the repo (`android/gradlew` absent); scripts call `gradle` from
`PATH` (unpinned). Needs Android SDK + JDK 17.

```bash
cd android
gradle assembleDebug          # -> app/build/outputs/apk/debug/app-debug.apk
gradle testDebugUnitTest
```

Signed release (requires `android/keystore.properties` and `JAVA_HOME`):

```bash
bash android/scripts/build_all.sh    # gradle assembleRelease + dist/kazanok-<version>.apk + SHA256SUMS
```

`android/scripts/release.sh` creates the GitHub release and is owner-gated.

## Docker stack (dev)

```bash
docker compose config -q               # parse/validate compose files
docker compose up -d --build           # cooker (127.0.0.1:8790) + ocr (127.0.0.1:8801)
docker compose logs -f cooker
curl -s http://127.0.0.1:8790/api/health
```

Vault bind source is `C:/Users/Admin/Documents/Obsidian/Default/40 Cooking` (see
`docker-compose.yml`).

## Deploy to homelab (owner-gated)

```bash
bash infra/deploy_homelab.sh           # builds images here, rsync/tar vault to /DATA/AppData/cooker/vault, restarts
```

Do not run this from an audit or docs pass; it changes prod. The homelab compose
(`docker-compose.homelab.yml`) mounts `./vault` relative to `/DATA/AppData/cooker`.

## Auth e2e probe

```bash
python infra/e2e_auth.py http://127.0.0.1:8790
```

Mints a valid `init_data` (control), then a fresh `auth_date` with a corrupted HMAC (must return
`401 bad initData`), then reads `/api/bootstrap`.

## Photo tools

```bash
python tools/fetch_photos.py --convert
python tools/fetch_photos.py --manifest
```
