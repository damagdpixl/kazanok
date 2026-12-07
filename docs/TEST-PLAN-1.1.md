# TEST PLAN — Kazanok 1.1 (server sync + Android client)

Written 2026-12-07 for the **next session**. Read `docs/PLAN-android-1.1.md` (scope, decisions) and
`reports/1.1-sync-qa.md` (what is already proven) first — this document does not restate them.

Goal of the next session: **execute this plan and produce `reports/1.1-test-<date>.md`** with real
command output for every case. A case is PASS only with the printed evidence, not with a claim.

## 0. Ground rules for the executing session

- Do **not** deploy, do not touch the homelab, do not run `git commit`/`push` unless the owner asks.
- Never print `.env` values (owner password, dev key, bot token). Read them into shell variables.
- Test on a **throwaway DB** and the **emulator**, never on the live homelab DB.
- If a case fails: fix the root cause, re-run the case, and record both the failure and the fix.
  Stop the whole run only for an external blocker (no emulator, no JDK, prod down).
- Record every case as a table row: `id | command | expected | actual | PASS/FAIL | evidence path`.
- Screenshots go to `reports/screens/` (gitignored). Reports go to `reports/` (committed, no secrets).

## 1. Environment (verified 2026-12-07 on this host)

```bash
export JAVA_HOME=C:/Users/Admin/AppData/Local/Android/jdk17
export GRADLE=/d/tools/gradle-8.7/bin/gradle
export ADB="$LOCALAPPDATA/Android/Sdk/platform-tools/adb.exe"
export EMU="$LOCALAPPDATA/Android/Sdk/emulator/emulator.exe"
cd /d/Ai/projects/cooker
# .env holds COOKER_OWNER_EMAIL, COOKER_OWNER_PASSWORD, COOKER_DEV_KEY — read, never echo
```

Start the emulator (AVD `niagara`, cold boot):

```bash
"$EMU" -avd niagara -no-snapshot-load -no-boot-anim &   # background
"$ADB" wait-for-device
for i in $(seq 1 40); do [ "$("$ADB" shell getprop sys.boot_completed | tr -d '\r')" = 1 ] && break; sleep 3; done
```

Run a local 1.1 server on a throwaway DB (port 8790):

```bash
export COOKER_DB_PATH="$TMPDIR/test-<date>.db" COOKER_DATA_DIR="$TMPDIR" HOST=0.0.0.0 PORT=8790 \
       COOKER_DEV_KEY="$(grep '^COOKER_DEV_KEY=' .env | cut -d= -f2- | tr -d '\r')" \
       COOKER_OWNER_EMAIL="$(grep '^COOKER_OWNER_EMAIL=' .env | cut -d= -f2- | tr -d '\r')" \
       COOKER_OWNER_PASSWORD="$(grep '^COOKER_OWNER_PASSWORD=' .env | cut -d= -f2- | tr -d '\r')"
cargo run -p cooker-server        # background; /api/health must answer {"ok":true,...}
```

Point the debug APK at that server: `Api.BASE = "http://10.0.2.2:8790"` **and**
`android:usesCleartextTraffic="true"` in the manifest — both are test-only, revert them before
`assembleRelease` and re-run the release build to prove the tree is clean.

## 2. Test cases

### A. Static / unit (fast, always first)

| ID | Command | Expected |
|---|---|---|
| A1 | `cargo test --workspace` | every crate `test result: ok`, 0 failed (baseline 2026-12-07: 70 tests) |
| A2 | `cargo clippy -p cooker-server -- -D warnings` | no warnings (record if the repo has none yet) |
| A3 | `cd android && $GRADLE compileDebugKotlin --offline` | `BUILD SUCCESSFUL` |
| A4 | `cd android && $GRADLE assembleRelease --offline --no-daemon` | `BUILD SUCCESSFUL`, APK in `app/build/outputs/apk/release/` |

### B. Migration 0003 on a legacy database (no prod access needed)

Build a legacy (pre-0001) DB from `infra/schema.sql` with real rows, then let the server migrate it.
Verified 2026-12-07: the server brings it to `user_version 3`, the plan row keeps its day under
`user_id 485547096`, the shopping row gets `cid 'srv-1'`, and `changes` stays empty (historical rows
are not changes — expected, not a bug).

```bash
export SCRATCH="$LOCALAPPDATA/hermes/cache/scratch"
python - <<'PY'
import sqlite3, pathlib, os
db = pathlib.Path(os.environ["SCRATCH"]) / "legacy.db"
db.unlink(missing_ok=True)
c = sqlite3.connect(db)
c.executescript(pathlib.Path("infra/schema.sql").read_text(encoding="utf-8"))
c.execute("INSERT INTO users (id,tg_id,name,role,created_at) VALUES (485547096,485547096,'owner','owner','x')")
c.execute("INSERT INTO plan (day,slug,portions) VALUES ('2026-12-01','borshch',2)")
c.execute("INSERT INTO shopping (name,norm,qty,unit,category,source,done,updated_at) \
           VALUES ('Milk','milk',2,'l','Молочне','вручну',0,'x')")
c.commit(); print("legacy rows ready, user_version", c.execute("PRAGMA user_version").fetchone()[0])
PY
# run the server in a FRESH shell: exported COOKER_* vars persist in the terminal session
COOKER_DB_PATH="$SCRATCH/legacy.db" COOKER_DATA_DIR="$SCRATCH" COOKER_OWNER_EMAIL=… \
COOKER_OWNER_PASSWORD=… COOKER_DEV_KEY=… HOST=127.0.0.1 PORT=8792 cargo run -p cooker-server
```

| ID | Check | Expected |
|---|---|---|
| B1 | server boots on the legacy DB | no panic; log shows the migration; `PRAGMA user_version = 3` |
| B2 | `GET /api/plan` (dev key) | the 2026-12-01 row is still returned |
| B3 | `GET /api/shopping` | the Milk row is returned **with a non-empty `cid`** |
| B4 | `GET /api/sync/pull?since=0` | one `plan` row and one `shopping` row, each with `rev > 0` |
| B5 | duplicate `gen-<norm>` rows | insert two shopping rows with `source='план'` and the same norm before migrating → migration must not fail on the unique index |

### C. Server sync protocol (curl, local server)

Log in once and keep the token in a variable:

```bash
T=$(curl -s -X POST http://127.0.0.1:8790/api/auth/login -H 'content-type: application/json' \
     -d "{\"email\":\"$COOKER_OWNER_EMAIL\",\"password\":\"$COOKER_OWNER_PASSWORD\"}" \
     | python -c "import sys,json;print(json.load(sys.stdin)['token'])")
```

| ID | Request | Expected |
|---|---|---|
| C1 | `POST /api/sync/push` one plan op `base_rev 0` | `status:"applied"`, `rev 1` |
| C2 | same `op_id` again | identical body, still one `plan` row (idempotent) |
| C3 | same key with `base_rev 0` (stale) | `status:"conflict"`, server `data` returned, no write |
| C4 | `GET /api/sync/pull?since=0&limit=1` twice | first page 1 row + `more:true`, second page the rest, **no key lost** (regression for the cursor fix) |
| C5 | `POST /api/sync/push` 51 ops | `400` |
| C6 | `POST /api/sync/push` unknown entity / bad day / unknown slug | `400`, nothing applied |
| C7 | user B token + `pull?since=0` | `rows: []` (isolation) |
| C8 | `POST /api/sync/push` with 300 KB body | `413`/`400` by the 256 KB limit, not a panic |

### D. Android client end-to-end (emulator + local server)

Already proven once (see `reports/1.1-sync-qa.md`); re-run to confirm nothing regressed:

| ID | Steps | Expected |
|---|---|---|
| D1 | install debug APK → More → sign in | `Signed in as <email>`; `files/user.json` has numeric `accountId` |
| D2 | `Синхронізувати` on an empty account | `Синхронізовано`; `sync/state rev 0` |
| D3 | Shopping → add `Milk` qty 2 | server `/api/shopping` has the row; client `lastRev` equals server `rev`; `ops: []` |
| D4 | edit the row → `Milk2` | server row renamed, `rev` incremented |
| D5 | stale push from curl, then drain | row replaced by the server's value, `files/conflicts/<ts>-shopping-*.json` exists, toast shown |
| D6 | kill the app mid-drain (`adb shell am force-stop`) | next start re-drains; no duplicate row, `ops` empties |
| D7 | airplane mode on → edit → mode off | edit stays queued, then syncs; no error dialog |
| D8 | sign out, sign in as a second account | local plan/shopping of the first account is gone (wipe), theme/language kept |

### E. Two-device convergence (needs a second device or a second emulator instance)

| ID | Steps | Expected |
|---|---|---|
| E1 | two emulators, same account, same plan day edited offline on both, then online | both converge to one row; the loser gets the toast + a conflicts file; `changes` has two puts |
| E2 | shopping row `done` toggled on device A while B regenerates from plan | `done` survives the regeneration (diff-and-patch by `cid`) |

### F. 1.0 client compatibility (old APK against the 1.1 server)

| ID | Steps | Expected |
|---|---|---|
| F1 | install `dist/kazanok-1.0.0.apk`, sign in, add/remove a plan day | works; the day disappears after delete (server tombstone) |
| F2 | 1.0 shopping add/patch | works; rows come back with `cid` (extra field ignored) |

### G. Release hygiene

| ID | Check | Expected |
|---|---|---|
| G1 | `git status` before release | no test-only edits (`Api.BASE`, cleartext) left |
| G2 | secret scan of `reports/` + `docs/` against the values in `.env` (never echo them: `grep -rF "$(grep '^COOKER_OWNER_PASSWORD=' .env | cut -d= -f2-)" reports/ docs/`) | no hits in committed files |
| G3 | `versionCode`/`versionName` | `3` / `1.1.0` |
| G4 | APK signature | same keystore as 1.0.0 (`keystore.properties`), otherwise updates break |

## 3. Order of execution

1. A1–A4 (fast, catches build breakage).
2. B1–B5 (migration safety) — a failure here blocks everything.
3. C1–C8 (protocol) — a failure here blocks the client tests.
4. D1–D8 (client E2E).
5. E1–E2 if a second device exists; otherwise mark BLOCKED and say so.
6. F1–F2 (1.0 compatibility).
7. G1–G4 before any release talk.

## 4. Deliverable

`reports/1.1-test-<date>.md`:

- the case table (id | command | expected | actual | verdict | evidence),
- a short "what broke and what I changed" section,
- the exact commit/tag the run applies to (`git rev-parse --short HEAD`),
- a final line: `VERDICT: SHIP / FIX-FIRST / BLOCKED` with the blocking case ids.

## 5. Known blockers to expect (do not re-discover)

- Prod `kazanok.nazarii.space` still runs the **1.0** image → `/api/sync/*` returns the SPA HTML and the client shows `HTTP 200 … not JSON`. A 1.1 client cannot be tested against prod until 1.1 is deployed.
- The local test server has **0 recipes** unless the Obsidian vault exists → plan pushes answer `400 unknown recipe`. Either seed a vault or test plan writes with a Rust test.
- `adb shell input text` cannot type Cyrillic (NullPointerException) — use Latin names in UI tests.
- The emulator has a second app that sometimes steals focus; always `am force-stop space.nazarii.kazanok` + explicit `am start` before a UI case, and verify with `dumpsys activity activities | grep topResumedActivity`.