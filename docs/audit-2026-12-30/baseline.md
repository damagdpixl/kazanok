# Pre-change baseline — 2026-12-30 (kazanok bug-hunt)

Captured before any fix, read-only on repo sources. All numbers below come from commands run on this host
(Windows 11, git-bash shell, Docker Desktop 29.10.1, 16 logical CPUs). Logs kept at `D:/Ai/tmp/baseline-logs/`.

## Repository state

```
$ cd /d/Ai/projects/cooker && git status --short --branch
## main...origin/main            # exit 0, 0 modified/untracked entries (clean)
$ git rev-parse HEAD
dffc6af2401d1908b4e908695510a020ce3ee640
$ git rev-parse --abbrev-ref HEAD
main
```

```
$ git log -3 --format='%h %ci %s'
dffc6af 2026-12-18 08:09:44 +0100 docs: Kazanok Android round (sign-in + push/pull sync against prod verified)
f1c1043 2026-12-18 05:22:29 +0100 docs: fix broken next: frontmatter value
9857743 2026-12-18 05:19:14 +0100 docs: owner decisions 2026-12-18 (KI-1 S1, Run2 semantics kept, 1.2.5 prod health)
```

Workspace members (`Cargo.toml`): `crates/cooker-core`, `crates/cooker-domain`, `crates/cooker-server`, `crates/cooker-tg`.

Capture time: 2026-12-30 ~01:27–01:37 UTC.

## Summary

| Suite | Command (as specified) | Exit | Result |
|---|---|---|---|
| Rust workspace | Docker `cargo test --workspace` (rust:1.99-bookworm) | 0 | 77 passed, 0 failed, 1 ignored |
| OCR pytest | `./.venv/Scripts/python.exe -m pytest tests -q` | 0 | 13 passed |
| Android unit | `gradle testDebugUnitTest --no-daemon` | 0 | 2 tests, 0 failed (UP-TO-DATE; forced rerun also green) |
| Android build | `gradle assembleDebug --no-daemon` | 0 | BUILD SUCCESSFUL, APK produced |

**Pre-existing failing tests: none found.** No failing test ids/signatures on HEAD `dffc6af`.

## Rust workspace

Command (run via `winproc.py run --mem-mb 4096`; output redirected inside `cmd.exe` because winproc detaches child stdout):

```
docker run --rm -v D:/Ai/projects/cooker:/src -w /src -e CARGO_TARGET_DIR=/tmp/target rust:1.99-bookworm cargo test --workspace
```

- Toolchain: `cargo 1.99.1 (5f94df478 2026-08-27)` (verified with `docker run --rm rust:1.99-bookworm cargo --version`, exit 0).
- Exit code: **0**. Log: `D:/Ai/tmp/baseline-logs/rust.log`.

Per-binary results (grep of `Running` / `test result:` lines):

| Binary / test target | Passed | Failed | Ignored |
|---|---|---|---|
| `cooker_core` unittests (src/lib.rs) | 14 | 0 | 0 |
| `cooker_parse` unittests (src/main.rs) | 0 | 0 | 0 |
| `cooker_domain` unittests (src/lib.rs) | 5 | 0 | 0 |
| `domain` integration (tests/domain.rs) | 19 | 0 | 0 |
| `cooker_server` unittests (src/main.rs) | 24 | 0 | 0 |
| `cooker_tg` unittests (src/lib.rs) | 15 | 0 | 0 |
| `live` integration (tests/live.rs) | 0 | 0 | 1 |
| doctests (4 crates) | 0 | 0 | 0 |
| **Total** | **77** | **0** | **1** |

No `FAILED`, `error[`, `panicked`, or `failures:` lines in the log. The 1 ignored test is the live integration
(test requires live Telegram/network; ignored by design).

## OCR pytest

```
$ cd /d/Ai/projects/cooker/ocr && ./.venv/Scripts/python.exe -m pytest tests -q
.............                                                            [100%]
13 passed in 6.25s
```

- Python: 3.14.7 (`.venv`). Exit code: **0**. Log: `D:/Ai/tmp/baseline-logs/ocr.log`.
- 13 passed, 0 failed, 0 skipped. **No failing test ids.**

## Android

Toolchain: JDK Temurin 17.0.20.1 at `C:/Users/Admin/AppData/Local/Android/jdk17`, Gradle 8.7 at
`/c/Users/Admin/.gradle/wrapper/dists/gradle-8.7-bin/bhs2wmbdwecv87pi65oeuq5iu/gradle-8.7/bin/gradle`,
invoked via `gradle.bat` under `winproc.py --mem-mb 4096` (JAVA_HOME set in batch wrapper; bash `export`/`set` inline was rejected by OMH guard and `cmd /c 'set ... &&'` had quoting issues).

### Unit tests

```
JAVA_HOME=C:/Users/Admin/AppData/Local/Android/jdk17 <gradle-8.7>/bin/gradle testDebugUnitTest --no-daemon
```

- Exit code: **0**. `BUILD SUCCESSFUL in 22s` (25 actionable tasks: 1 executed, 24 up-to-date — `:app:testDebugUnitTest UP-TO-DATE`).
- Test report `app/build/test-results/testDebugUnitTest/TEST-space.nazarii.kazanok.SeedTest.xml`:
  `tests="2" skipped="0" failures="0" errors="0"`.
  - `bundled seed holds 46 complete recipes`
  - `photos cover all but the known gaps and every dish can fall back to its emoji`
- Because the specified command reported UP-TO-DATE, a forced rerun was done to confirm execution:
  `gradle testDebugUnitTest --rerun-tasks --no-daemon` → exit **0**, `BUILD SUCCESSFUL in 1m 11s`
  (25 actionable tasks: 25 executed), XML `tests="2" failures="0" errors="0" timestamp="2026-12-30T01:36:47"`.
  Log: `D:/Ai/tmp/baseline-logs/android-test-rerun.log`.
- Only one unit-test source file exists: `android/app/src/test/java/space/nazarii/kazanok/SeedTest.kt`.

### assembleDebug

```
JAVA_HOME=C:/Users/Admin/AppData/Local/Android/jdk17 <gradle-8.7>/bin/gradle assembleDebug --no-daemon
```

- Exit code: **0**. `BUILD SUCCESSFUL in 11s` (37 actionable tasks: 1 executed, 36 up-to-date — `:app:assembleDebug UP-TO-DATE`).
- APK present: `android/app/build/outputs/apk/debug/app-debug.apk`, 42,156,096 bytes (mtime 2026-12-30 02:31 local).
- Log: `D:/Ai/tmp/baseline-logs/android-assemble.log`.

## Notes / caveats

- `D:/Ai/scripts/win/winproc.py run --mem-mb N -- <cmd>` — on this host the child's stdout is not visible to the caller's
  redirect (even `cmd /c echo hi` produced an empty file), so each run wrapped the real command in `cmd.exe /c` with
  in-child redirect to a log under `D:/Ai/tmp/baseline-logs/`. Exit codes reported are winproc's return of the child.
- Android build/test were UP-TO-DATE on the literal specified command (results valid for the unchanged HEAD tree);
  the `--rerun-tasks` run above re-executed all 25 tasks to confirm.
- No repo files were modified by this baseline step other than adding this file.
