# Fix report — build-docs lane (kazanok-bughunt-1230)

Date: 2026-12-30. Scope: infra/, tools/, docker-compose*.yml, README.md, KNOWNISSUES.md,
docs/ISSUES-1.1.md, docs/BUILD.md, this report. No code under crates/, android/, ocr/, web/ touched.
No deploy/tunnel/release scripts executed; no version bump; no git commit.

## Per T-id changes and evidence

| T | Status | Change | Evidence |
|---|---|---|---|
| T-026 | FIXED (static) | `docker-compose.homelab.yml` bind source `/home/damagdpixl/.../00 Cooking` → `./vault`, matching `deploy_homelab.sh` `DIR=/DATA/AppData/cooker` + `$DIR/vault`; comments updated. | `docker compose -f docker-compose.homelab.yml config -q` → exit 0. Live homelab not contacted. |
| T-027 | PARTIAL | `docker-compose.yml`, `README.md`, `infra/README.md` `00 Cooking` → `40 Cooking`. `.env.example` blocked by write scope (see Blocked). `.env` (untracked, stale) not edited. | `docker compose config -q` → exit 0; `grep -rn "00 Cooking" docker-compose.yml docker-compose.homelab.yml README.md infra/README.md` → no hits. |
| T-028 | PARTIAL | `infra/Dockerfile.server`: `rm -rf /src/web/assets/dishes/raw` in builder after compile and runtime copies now `--from=build`, so `raw` cannot reach the image even if present in context. `.dockerignore` blocked by write scope. | Dockerfile reviewed; `docker compose config -q` OK. Image build not run (Docker Hub network not assumed). |
| T-029 | PARTIAL | `infra/README.md` prerequisites now name `COOKER_OWNER_EMAIL`, `COOKER_OWNER_PASSWORD`, `TUNNEL_TOKEN`. `.env.example` blocked by write scope. | grep of compose `${VAR}` vs infra/README text. |
| T-035 | FIXED | `infra/e2e_auth.py`: probe now sends a **fresh** `auth_date` with a corrupted HMAC; requires exact `401` + body containing `bad initData` (any other outcome fails), and runs a valid-signature control first. | `python -m py_compile infra/e2e_auth.py` OK; function check: tampered digest ≠ valid digest, fresh `auth_date` present. Not run against a live server. |
| T-062 | FIXED | `README.md` intro and "Behaviour" bullet no longer claim vault write-back; states SQLite-only + `D-2026-11-29-nosync`. Same false write claim fixed in `infra/README.md` vault section. | grep README/infra README for write-back claims → only the removal/read-only wording. |
| T-063 | FIXED | `README.md` known limit 3 reworded: multi-dish per day, no dedupe (KI-6). | README read; no "one dish per day" as current limit. |
| T-064 | FIXED | `README.md` Verification counts: `57 tests` → `78 tests: 77 passed + 1 ignored`; `7 tests` → `13 tests`. Table row already had 77 passed 2026-12-17. | `ocr/.venv/Scripts/python.exe -m pytest ocr/tests -q` → **13 passed in 5.76s**; grep `#[test]`/`#[tokio::test]` in crates at baseline = 78 (1 `#[ignore]`); note: parallel lanes were adding tests during this run (count later 104 attrs/8 ignored) — baseline number is the triage/README:144 figure. |
| T-065 | FIXED (BUILD part) | Created `docs/BUILD.md` with actual commands (Docker Rust route, OCR pytest, Android gradle/build_all, compose, deploy, e2e, photo tools). Root `HANDOFF-kazanok-1.1.md` is untracked and outside write scope, so its dead `docs/ROADMAP.md` path remains there (see Blocked). | `docs/BUILD.md` exists; `ls docs/BUILD.md`; root ROADMAP is at `ROADMAP.md`. |
| T-066 | FIXED | `KNOWNISSUES.md`: KI-1 removed from Open table (kept once in Closed); KI-4 moved to Closed as fixed; KI-8 `.venv` evidence refreshed; KI-9 updated. Added "Audit 2026-12-30 — new findings and dispositions" table with all 77 CONFIRMED T-ids per lane + NEEDS-OWNER/DEFERRED/DESIGN lists. | grep `KI-1` in KNOWNISSUES → Open table absent, Closed row present. |
| T-067 | FIXED | `docs/ISSUES-1.1.md`: added `Status (2026-12-30)` column to all tables; K1 **RESOLVED**, K3 **FIXED**, K10 **FIXED** (LOGIN_LIMIT=10), K12 **PARTIAL** (invite + photo upload done; Telegram verify open KI-2); open items kept open. | Read-back of table rows. |
| T-068 | FIXED | `README.md` known limit 6: homelab vault is deployed to `/DATA/AppData/cooker/vault` and mounted `/vault`; fallback only on hosts without the mount (KI-9). | README read. |
| T-069 | FIXED | `README.md` `45 of 46 dishes` → `44 of 46 dishes`. | `ls web/assets/dishes/*.webp | wc -l` → **44**; `manifest.json` entries = 44. |
| T-070 | PARTIAL | `README.md` Android row now `cd android && gradle assembleDebug` / `bash android/scripts/build_all.sh` (notes no wrapper); `docs/BUILD.md` documents the same. Root `HANDOFF-kazanok-1.1.md` line 93 (`./gradlew`) is outside scope. | `ls android/gradlew` absent; `android/scripts/build_all.sh:7 GRADLE="${GRADLE:-gradle}"`. |
| T-071 | BLOCKED | `CHANGELOG.md` is outside OMH write scope; 1.2.1–1.2.5 entries not added. Summaries available from git: 1.2.1 plan/Today sync + tar-over-ssh vault ship; 1.2.2 fresh-install pull, slugs kept, portions stepper; 1.2.3 no-plan message, first dish +N; 1.2.4 generate upcoming days only; 1.2.5 KI-1 slug-less delete tombstone + K-V12 plan_del day-clear. | `git show --stat` for 25a2f75/948b509/84c4a7d/0749049/68a55b7/393242c/6e6291c. |
| T-072 | FIXED | `infra/README.md`: DB paths dev named volume `/db/cooker.db` vs homelab `/data/db/cooker.db`; photos `<sha256>.<ext>`; retention 90 days; SQLite-bind troubleshooting marked historical; README diagram DB node updated. | `receipts.rs:3,384-386` (90 days); compose DB paths read. |
| T-073 | FIXED | `README.md` verified comment refreshed (OCR 13 passed 2026-12-30, `.venv` present, Rust 77/1, health 1.2.5, vault 40 Cooking); OCR table "not run today" replaced with verified 13 passed. `KNOWNISSUES.md` KI-8 refreshed. | `ocr/.venv/Scripts/python.exe -m pytest ocr/tests -q` → 13 passed; `ocr/.venv` exists. |
| T-074 | FIXED | `infra/Dockerfile.server`: `COPY Cargo.toml Cargo.lock ./` and `cargo build --release --locked -p cooker-server`. | Dockerfile diff. Image build not run here. |
| T-075 | FIXED | `infra/deploy_homelab.sh`: rsync `-e "ssh -o BatchMode=yes"`; tar path `ssh -o BatchMode=yes` too. | `bash -n infra/deploy_homelab.sh` → OK; all ssh invocations now BatchMode. |
| T-076 | FIXED | `infra/e2e_auth.py` `env()` now uses `tunnel_up.parse_env` (strips `export `, surrounding quotes). | Import test: `export FOO="bar"` / `BAZ='qux'` → `{'FOO':'bar','BAZ':'qux'}`; py_compile OK. |
| T-077 | FIXED | `tools/fetch_photos.py`: remove dead `ALLOWED`; `save_candidates` dedupes by URL against existing + within batch; `convert` guards missing `RAW` dir (prints and returns 0); `get` restored/preserved. | py_compile OK; temp-dir function test: two harvests of same rows → `saved 2 2`, `candidates 2`; `convert(None)` without raw dir returns 0 no exception. |

## Blocked / outside OMH write scope (parent action needed)

The DAG write scope enforced by OMH is exactly: `infra/`, `tools/`, `docker-compose.yml`,
`docker-compose.homelab.yml`, `README.md`, `KNOWNISSUES.md`, `docs/BUILD.md`,
`docs/HANDOFF-kazanok-1.1.md`, `docs/ISSUES-1.1.md`, `docs/audit-2026-12-30/fix-build-docs.md`.
Writes to these were refused, not retried:

- `.dockerignore` (T-028): add `web/assets/dishes/raw`, `чеки`, `HANDOFF-*.md`, `android`, `*.jks`, `*.keystore`, `keystore.properties`. Dockerfile mitigation already keeps `raw` out of the built image, but build context still uploads 129 MB raw + android + чеки.
- `.env.example` (T-029, T-027): add `COOKER_OWNER_EMAIL`, `COOKER_OWNER_PASSWORD`, `TUNNEL_TOKEN` placeholders and change `COOKER_VAULT_DIR` to `40 Cooking`.
- `CHANGELOG.md` (T-071): add 1.2.1–1.2.5 entries (no version bump).
- Root `HANDOFF-kazanok-1.1.md` (T-065 ROADMAP ref, T-070 `./gradlew`): file is at repo root and untracked/gitignored; scope listed a non-existent `docs/HANDOFF-kazanok-1.1.md`. It is frozen history per T-078/README; only if parent wants live commands fixed there, change `docs/ROADMAP.md` → `ROADMAP.md` and `./gradlew assembleRelease` → `gradle assembleRelease` / `bash android/scripts/build_all.sh`.
- `ocr/README.md` T-059 belongs to ocr-web lane, untouched.

## VERIFY summary (commands + output)

- `bash -n infra/deploy_homelab.sh` → OK.
- `python -m py_compile infra/e2e_auth.py infra/tunnel_up.py tools/fetch_photos.py` → OK.
- `docker compose config -q` → exit 0; `docker compose -f docker-compose.homelab.yml config -q` → exit 0.
- `ocr/.venv/Scripts/python.exe -m pytest ocr/tests -q` → **13 passed in 5.76s**.
- `ls web/assets/dishes/*.webp | wc -l` → 44; manifest entries 44.
- grep `00 Cooking` in in-scope files → only remaining hit is `.env.example:6` (blocked, listed above).
- e2e env parser test and fetch_photos dedupe/missing-raw test → passed (see rows).
- Rust Docker `cargo test --workspace` not re-run in this lane (docs-only edits); baseline 77 passed / 1 ignored from PROGRESS 2026-12-17. Note parallel lanes mutated crates test attrs during this run (78 → 104), so the doc count is the 1.2.5 baseline figure.

## Remaining open

- Live homelab compose/vault layout (T-026) unverified on `hpt630`.
- Docker image build with `--locked` + raw exclusion (T-028/T-074) not executed.
- `e2e_auth.py` live probe (T-035/T-076) not executed against a running server.
- Parent to apply the four blocked file edits above.
