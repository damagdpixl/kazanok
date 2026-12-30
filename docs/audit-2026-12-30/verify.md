# Independent verification — kazanok bug hunt (2026-12-30)

Node: `dag:kazanok-bughunt-1230/verify`. Working tree: `D:/Ai/projects/cooker`,
HEAD `dffc6af2401d1908b4e908695510a020ce3ee640` + uncommitted audit changes (staged, unstaged
and untracked files all present). Read-only on code; this file is the only repo file written.

CRITERION bugs-fixed #f23fe6: met - read triage.md (107 dispositions: 77 FIX NOW = server 17, rust-core 11, android 14, ocr-web 14, build-docs 21; 30 owner-gated/by-design/deferred listed untouched), all five fix-*.md + repair-*.md + review-deep/wide/rereview/repair-rereview; every FIX NOW T-id has a fix and regression test with old-code fail evidence in the lane reports; T-059 README drift and T-071 CHANGELOG applied by parent; rereview S1s and S2s repaired (incl. post-rereview nutrition.rs TO_TASTE_OK control in tests/domain.rs, observed passing in the Rust run below); no unresolved S1/S2 remains in the current tree
CRITERION rust-tests #f23fe6: met - docker run --rm -v D:/Ai/projects/cooker:/src -w /src -e CARGO_TARGET_DIR=/tmp/target rust:1.99-bookworm cargo test --workspace (winproc run --mem-mb 4096, exit 0): 106 passed, 0 failed, 8 ignored (7 cooker_core real-vault #[ignore] + 1 cooker_tg live), per-target core 10+5, parse 0, domain 7+24, server 44, tg 16, doctests 0; baseline had 0 failures, no new failures
CRITERION ocr-tests #f23fe6: met - cd /d/Ai/projects/cooker/ocr && ./.venv/Scripts/python.exe -m pytest tests -q (winproc, exit 0): 40 passed in 6.33s (baseline 13; +27 regression tests in tests/test_regressions.py and tests/test_web_static.py)
CRITERION android-tests #f23fe6: met - gradle testDebugUnitTest --rerun-tasks --no-daemon (winproc, exit 0): BUILD SUCCESSFUL 45s, report XML AndroidFixesTest tests=20 failures=0 errors=0 + SeedTest tests=2 failures=0 errors=0; gradle assembleDebug --no-daemon (exit 0): BUILD SUCCESSFUL 13s, app-debug.apk 42,156,096 bytes rebuilt 03:51
CRITERION emulator-smoke #f23fe6: met - verified handoff docs/audit-2026-12-30/emulator-smoke.md + emulator-shots/: 27 non-empty PNGs, grep -c "FATAL EXCEPTION" = 0 on logcat-final-dump.txt (11,361 lines) and logcat-run-540x1200.txt (16,610 lines), installed/launched on AVD niagara and key offline flows exercised with honest not-exercisable list (sign-in, server sync, camera OCR, widget); caveat: smoke was run on the fix-android APK (03:09) that predates repair-android LocalStore/Sync changes — the current rebuilt debug APK was not re-smoked on the emulator

## Evidence detail

### Tree state
- `git rev-parse HEAD` → `dffc6af2401d1908b4e908695510a020ce3ee640`.
- `git status --short`: 53 tracked files modified/added (staged and/or unstaged) + untracked
  `AndroidFixesTest.kt`, `PlanOps.kt`, `Snapshot.kt`, `crates/cooker-core/tests/`, and audit docs.
- Out-of-active-scope changes are the parent-applied files flagged in the dispatch:
  `.dockerignore` (excludes raw photos, vault, android, keystore material), `.env.example`
  (`40 Cooking` path + empty owner/tunnel vars), `CHANGELOG.md` (1.2.1–1.2.5 summaries),
  `ocr/README.md` (T-059 drift: digits-only NIP, 120 s timeout, valid HH:MM:SS, test docs).
  No secrets: `.env.example` values are empty/placeholders; `keystore.properties`/`*.jks` are
  only referenced in `.dockerignore`.
- No git commit/checkout/reset/stash was run by this node.

### Rust (Docker)
Command (hidden + 4096 MiB cap via `winproc.py run --mem-mb 4096 --timeout 1800`):
`docker run --rm -v D:/Ai/projects/cooker:/src -w /src -e CARGO_TARGET_DIR=/tmp/target rust:1.99-bookworm cargo test --workspace`
→ exit 0; log `D:/Ai/tmp/verify-rust.log`.
- cooker_core lib: 10 passed, 7 ignored; cooker_core fixture_vault.rs: 5 passed
- cooker_parse: 0; cooker_domain lib: 7 passed; domain tests/domain.rs: 24 passed
- cooker_server: 44 passed; cooker_tg lib: 16 passed; cooker_tg live.rs: 1 ignored
- doctests: 0; **total 106 passed, 0 failed, 8 ignored**.
- Baseline (baseline.md): 77 passed, 0 failed, 1 ignored. Growth = new regression tests + the 7
  Obsidian-vault tests converted to visible `#[ignore]` (T-041). No pre-existing failure to exempt.

### OCR
`cd /d/Ai/projects/cooker/ocr && ./.venv/Scripts/python.exe -m pytest tests -q`
→ exit 0, `40 passed in 6.33s` (log `D:/Ai/tmp/verify-ocr.log`). Baseline was 13 passed.

### Android
Gradle 8.7, JDK17 `C:/Users/Admin/AppData/Local/Android/jdk17`, `--no-daemon`:
- `gradle testDebugUnitTest --rerun-tasks --no-daemon` → exit 0, BUILD SUCCESSFUL in 45s,
  25 tasks executed; XML: AndroidFixesTest tests=20/skipped=0/failures=0/errors=0,
  SeedTest tests=2/skipped=0/failures=0/errors=0 (22 tests total). Only Kotlin warnings.
- `gradle assembleDebug --no-daemon` → exit 0, BUILD SUCCESSFUL in 13s; APK
  `android/app/build/outputs/apk/debug/app-debug.apk` 42,156,096 bytes (mtime 03:51).
- Log `D:/Ai/tmp/verify-android-all.log`.

### Docs / review disposition
- triage.md: 77 CONFIRMED FIX NOW; 10 NEEDS-OWNER, 10 DESIGN, 10 DEFERRED left unchanged and
  listed (KNOWNISSUES.md audit table).
- fix-server.md (17 T), fix-rust-core.md (11), fix-android.md (14), fix-ocr-web.md (13 + T-059
  parent-applied), fix-build-docs.md (21, blocked items later parent-applied); each lists
  regression test and old-code failure evidence.
- review-deep.md (S1 2, S2 4, S3 8) and review-wide.md (S1 2, S2 5, S3 7): all S1 and S2
  addressed by repair-android.md and repair-rust-docs.md; rereview.md's remaining open S2-1
  (nutrition to-taste veto) was fixed after rereview per repair-rereview.md (`TO_TASTE_OK`
  whitelist incl. olej/oliwa/cukier + `Олія to_taste` control) and that test passes in the
  current Docker run. Remaining items are S3 backlog only.
- Bug-fixed verification boundary: old-code fail proofs were produced by the lane nodes
  (scratch HEAD archives / pre-repair proof tests); this node did not re-run reverted code
  (checkout prohibited) and relied on those handoffs plus the green current suites.

### Emulator smoke evidence (pre-repair APK caveat)
- docs/audit-2026-12-30/emulator-smoke.md documents install/launch on AVD `niagara` (Android 14),
  flows (Today, Recipes/detail, Plan add/portions, Shopping add/check, Settings theme/language,
  signed-out sync section, empty-password validation, Receipts, Stats), and the not-exercisable
  list (owner sign-in, server sync/snapshot, camera OCR, Niagara widget absent from manifest).
- Re-checked on disk: `emulator-shots/` has 27 non-empty PNGs, 0 zero-byte PNGs;
  `grep -c "FATAL EXCEPTION"` = 0/11,361 lines and 0/16,610 lines.
- Caveat: that run used the APK built at 03:09 from fix-android's worktree. repair-android
  (LocalStore/Sync/stats fixes) landed at ~03:42; the APK rebuilt by this node at 03:51 has not
  been installed/smoked on an emulator. Its fixes are covered by the 22 JVM unit tests only.

### Cleanup
- No emulator/container was started by this node. Docker Desktop was started hidden to run the
  Rust suite and left running (shared host; no containers remain — `docker run --rm`).
- Scratch files: `D:/Ai/tmp/verify-rust.log`, `verify-rust-wrapper.log`, `verify-ocr.log`,
  `verify-android-test.log`, `verify-android-all.log`, `verify-android-test.cmd`,
  `verify-android-all.cmd`.
