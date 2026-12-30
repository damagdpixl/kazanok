# KNOWN ISSUES — Kazanok 1.1 (reviewed 2026-12-07, after push `faa8884`)

Sources: `reports/review-1.1-test-2026-12-07.md`, `reports/1.1-sync-critic.md`,
`reports/1.1-test-2026-12-07*.md`, `docs/PLAN-android-1.1.md`, plus a code read of
`sync.rs` / `0003_sync.sql` / `Sync.kt` on the pushed tree.

Severity: **S1** = blocks the 1.1 release, **S2** = must be closed before 1.1.1, **S3** = 1.2 backlog.

## S1 — release blockers

| ID | Status (2026-12-30) | Issue | Evidence | Fix | Owner |
|---|---|---|---|---|---|
| K1 | **RESOLVED** (KNOWNISSUES Closed) | Prod `kazanok.nazarii.space` still runs the **1.0** image, so `/api/sync/*` answers the SPA HTML and a 1.1 client shows `HTTP 200 … not JSON` | Originally `curl https://kazanok.nazarii.space/api/health` → `{"ok":true,"recipes":46,"version":"0.1.0"}`; now prod health reports **1.2.5** (`PROGRESS.md` 2026-12-17/18) | deploy the 1.1 server (PC build → `docker save` → homelab `docker load`); migration 0003 runs on start, take a copy of `cooker.db` first | owner (SSH is off by hand) — done |
| K2 | open — owner action | The auth bot token was pasted into chat, so it is in every transcript copy | `docs/PLAN-android-1.1.md` «Security follow-up» | BotFather `/revoke` → new token → one line in `.env` (no code change) | owner |

## S2 — close before 1.1.1

| ID | Status (2026-12-30) | Issue | Evidence | Fix sketch | Effort |
|---|---|---|---|---|---|
| K3 | **FIXED** (KNOWNISSUES Closed) | `changes` and `sync_ops` grow forever — the only unbounded tables, on the hot path of every pull | Originally `grep -rn "DELETE FROM changes" crates/` → nothing; now retention prune is implemented and covered by a passing test (audit §2.1, KNOWNISSUES Closed) | extend the daily prune: delete `changes` older than N days or beyond the newest 5 000 ids per user, same for `sync_ops` | ~20 lines + 1 test |
| K4 | open | A process kill between `applyServer` and `dropOp` leaves the op queued → the same conflict toast repeats on every drain | `Sync.kt` pushAll: `applyServer(...)` then `store.dropOp(...)` as separate document writes | drop the op in the **same** `setOps` write that applies the row (single `update` block) | ~10 lines |
| K5 | open | D1 (sign-in) never re-run — the only reason D is not fully green | `reports/1.1-test-2026-12-07.md` D1 BLOCKED (harness); note: Android sign-in + sync against prod was later exercised 2026-12-18 (`PROGRESS.md`) | retest with the recipe: `keyevent 4` → `uiautomator dump` → tap fresh bounds | 10 min |
| K6 | open | D6–D8 untested: kill mid-drain, airplane mode, account switch | same | run the three cases from `docs/TEST-PLAN-1.1.md` | 30 min |
| K7 | open | E1–E2 (two-device convergence) untested — needs a second emulator/phone | same | start a second AVD (`-avd niagara -port 5556`) or use a handset | 30 min |
| K8 | open | F1–F2 (1.0 APK against the 1.1 server) untested | same | install `android/dist/kazanok-1.0.0.apk`, add/remove a plan day | 15 min |

## S3 — 1.2 backlog

| ID | Status (2026-12-30) | Issue | Fix sketch |
|---|---|---|---|
| K9 | open | `merge()` skips a key that has a queued op; if that op keeps conflicting, the local row never updates | after 3 consecutive conflicts on one key, drop the op and keep the server row |
| K10 | **FIXED** (KNOWNISSUES Closed) | Login rate limit 5 / 15 min per email can lock out a second device of the same owner | raised to 10 (`LOGIN_LIMIT = 10`, `auth.rs:123`, post-doc `f35bb80`); cosmetic: test name still says "sixth" |
| K11 | open | `GET /api/sync/state` returns the global max rev; a client that uses it as a pull cursor skips pending rows | document it as "current server rev", or return the last consumed rev per user |
| K12 | **PARTIAL — resolved: invite registration + receipt photo upload; open: Telegram verify (KI-2)** | Missing 1.1 features: invite registration (P3), Telegram webhook verify (P4), receipt photo upload + OCR job (P5) | invite registration (`2f373d8`/D-1.2-invite) and receipt photo upload (`aaa1f85`/D-1.2-photos) implemented; Telegram verify still open (KI-2, O-tg-transport) |
| K13 | open — owner call | Open decisions: invite format, webhook vs polling, photo size cap, conflict UI | owner call, then implement |

## Proposed order

1. **K1 + K2** — owner actions; until K1 is done no 1.1 APK can be tested against prod.
2. **K4 + K3** — small, both touch the sync hot path; one commit, one test each.
3. **K5 → K6 → K8 → K7** — close the test matrix; each is a run, not a code change.
4. **K9–K11** — 1.2 hardening, cheap.
5. **K12–K13** — features, after the 1.1.x patch is out.

## Not issues (checked and fine)

- Cursor truncation (the review blocker) — fixed and covered by `pull_pages_do_not_skip_rows`.
- Migration 0003 on a legacy DB — verified: v3, rows kept, `cid` backfilled, `changes` empty.
- Clippy — clean on the pushed tree.
- Secrets in the repo — `git grep` over `HEAD` finds none; `.env` and `reports/screens/` are ignored.