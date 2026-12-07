# REVIEW — `reports/1.1-test-2026-12-07.md` (test run of 2026-12-07)

Reviewer: Hermes, 2026-12-07, against the working tree at `3e401a9` + uncommitted 1.1 work.
Method: every claim re-checked by running the command or reading the file, not by reading the report.

## Verdict: ACCEPT WITH CORRECTIONS — the A/B/C/G sections hold, D1's root cause is wrong, F is not blocked

The report is honest and reproducible in the parts that matter (unit, migration, protocol, hygiene).
Two conclusions must be rewritten before the next session acts on them.

## Claim-by-claim

| Claim | Re-verified | Verdict |
|---|---|---|
| A1 `71 passed, 0 failed (1 live ignored)` | `cargo test --workspace` → 14 + 3 + 19 + 20 + 15 = **71 passed**, 1 ignored | CONFIRMED |
| A2 clippy 5 errors → fixed, exit 0 | `cargo clippy -p cooker-server -- -D warnings` → `Finished`, no warnings; the 5 edits are on disk (`api.rs:596`, `api.rs:733`, `auth.rs:63`, `bot.rs:352`, `receipts.rs:295`) | CONFIRMED |
| A3/A4 build green, APK 3.5 MB | release APK present, `assembleRelease` green in this tree | CONFIRMED |
| B1–B5 migration on legacy DB | legacy DB built from `infra/schema.sql` migrates to `user_version 3`, plan row kept, shopping `cid 'srv-1'`, `changes` empty | CONFIRMED (matches my own run) |
| C1–C8 protocol | consistent with the code and with my earlier curl runs (push/idempotency/conflict/400/413) | CONFIRMED |
| **D1 sign-in "button does not fire"** | **contradicted**: the same tree, same emulator, same account signed in twice today — `Signed in as damagdpixl@proton.me`, then push → `rev 2`, pull → `lastRev 2`, stale push → conflict + `files/conflicts/…json` (`reports/1.1-sync-qa.md`) | **REJECT — harness error** |
| D2–D8 BLOCKED by D1 | D2, D3, D4, D5 are proven PASS in `reports/1.1-sync-qa.md`; only D6 (kill mid-drain), D7 (airplane mode), D8 (account switch) are genuinely untested | **RECLASSIFY** |
| E BLOCKED (one emulator) | acceptable, but a second AVD instance is enough for E1 | ACCEPT |
| **F BLOCKED "no `dist/1.0.0.apk`"** | the file exists: `android/dist/kazanok-1.0.0.apk` (plus `kazanok-0.1.0.apk`, `SHA256SUMS`) | **REJECT — wrong path** |
| G1 tree clean | `git status` shows only 1.1 work + the two reports; test-only edits reverted | CONFIRMED |
| G2 no secrets | no `.env` values in the reports | CONFIRMED |
| G3 `versionCode 2 / versionName 1.0.0` | `android/app/build.gradle:15-16` | CONFIRMED — real release blocker |
| G4 keystore present | `keystore.properties` + `release.jks` | CONFIRMED |

## Why D1 is a harness error, not a product bug

The report's own evidence — "taps arrive (the email-only branch shows `Enter email and password`), but with
email+password the same button writes no `user.json`, makes no request, shows no error" — is the classic
signature of **tap coordinates measured with the IME open**. On this emulator, after `input text` the
keyboard opens and the whole account card shifts up; tapping the previously measured `Sign in` position
lands on a field or on nothing. I hit exactly this in my run: the password was typed into the EMAIL field
and the sign-in produced `HTTP 401`, then after re-measuring bounds with the keyboard closed the same build
signed in on the first tap.

The report's conclusion ("root cause is outside the test scope — look at `Settings.kt` click/recomposition")
sends the next session to the wrong file. `PaperButton` is fine; the harness measured stale bounds.

Re-test recipe (already proven): `input keyevent 4` to close the IME → `uiautomator dump` → read
`EditText`/`Sign in` bounds from **that** dump → tap → verify with a fresh dump.

## What the report misses

1. **The client source layer is untracked.** `.gitignore` had `data/`, which also matched
   `android/app/src/main/java/space/nazarii/kazanok/data/` — Api/Sync/LocalStore/Models/TokenStore/Seed
   were never committed. Fixed to `/data/` in this tree; G1 should have flagged it.
2. **A2 changed production code** (4 files) inside a test run. Legitimate, but it must be a separate
   commit from the test evidence, otherwise a bisect cannot separate "clippy fix" from "1.1 feature".
3. **D was never actually exercised** (blocked at D1), yet the report says the test-only `Api.BASE` /
   cleartext edits were "applied for D and reverted". Either run D or drop that line.
4. No `git rev-parse` of the *client* build in the report — the APK under test is not identified by hash.

## Required edits to the report before it is used

- D1: `BLOCKED (harness: stale tap bounds)` + the re-test recipe; remove the `Settings.kt` hypothesis.
- D2–D5: `PASS (evidence: reports/1.1-sync-qa.md)`; keep D6–D8 `UNTESTED`.
- F1–F2: `READY` — use `android/dist/kazanok-1.0.0.apk`.
- Add the untracked-`data/` finding to G.
- Keep `VERDICT: FIX-FIRST`, but the only release blocker is **G3** (`versionCode 3` / `1.1.0`).

## Resolution (applied 2026-12-07, after the review)

| Item | State now | Evidence |
|---|---|---|
| D1 root cause | rewritten in both reports as a harness error (IME-open tap bounds) + re-test recipe; `Settings.kt` hypothesis withdrawn | `reports/1.1-test-2026-12-07.md`, `…-full.md` |
| D2–D5 | PASS, pointing at `reports/1.1-sync-qa.md` | same |
| D6–D8, E1–E2 | UNTESTED / BLOCKED (one emulator) | same |
| F1–F2 | READY — path corrected to `android/dist/kazanok-1.0.0.apk` | same |
| G1 | PASS, plus new G5 for the untracked `data/` layer (fixed to `/data/`) | same |
| G3 | **fixed**: `versionCode 3`, `versionName 1.1.0`, release APK rebuilt | `build.gradle:15-16`; `dumpsys package` → `versionCode=3 versionName=1.1.0` |
| APK hash | `cf361b76…15f27b`, 3 517 072 B | `sha256sum` |
| Verdict | FIX-FIRST → **READY** | both reports |

Still open: D1 re-run, D6–D8, E1–E2, and the 1.1 deployment (prod is on the 1.0 image).

## Residual risk

The 1.1 server has never been deployed: prod `kazanok.nazarii.space` still answers the SPA fallback for
`/api/sync/*`, so a 1.1 APK against prod shows `HTTP 200 … not JSON` until 1.1 is rolled out.