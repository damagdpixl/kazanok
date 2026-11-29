# Device QA — sign in and snapshot backup (Kazanok 1.0.0, emulator-5554)

Date: 2026-11-29. Runner: OpenCode CLI (`opencode/hy4-flash-free`) with parent verification.

## Result

**PASS.** The 1.0.0 release signs in on a real emulator, creates a server snapshot, and restores it
without a crash.

## What the CLI found, and why it was not a server bug

The CLI stopped at `Sign-in failed: HTTP 401 /api/auth/login` and wrote a blocker report. Independent
check: `curl -X POST https://kazanok.nazarii.space/api/auth/login` with the same owner credentials
from `.env` returned a 64-hex session token and 46 recipes from `/api/bootstrap` — so the server and
the seeded hash were fine. The emulator then briefly showed **pl.godzinywyplaty** as the foreground
activity (`dumpsys activity activities | grep topResumedActivity`), a second installed app; after
`am force-stop pl.godzinywyplaty` and an explicit launch of `space.nazarii.kazanok/.MainActivity`,
typing the password with the device-shell `&` escaped as `\&` signed in on the first attempt.
Conclusion: the 401 was a device-input/app-focus artifact, not an auth defect. No code was changed.

## Verified steps

| Step | Evidence |
|---|---|
| Account state before | `The account is optional: plan, shopping and receipts work offline.` + Sign in button |
| Login | `Signed in as damagdpixl@proton.me` + Sign out button; screenshot `reports/screens/cli-login-kazanok.png` |
| Snapshot baseline | `GET /api/snapshot/list` → 1 entry, 90 B (the earlier curl probe) |
| Back up now | UI: `Backup created: 2026-11-29T04:29:53.684954097+01:00`; screenshot `reports/screens/cli-backup.png` |
| Snapshot after | 2 entries: 2 B at `2026-11-29T04:29:53.684954097+01:00` and 90 B at `2026-11-29T03:09:22.478056975+01:00` — one more, and the `created_at` matches the UI |
| Restore latest | tapped; no error text, no crash; screenshot `reports/screens/cli-restore.png` |
| logcat | no FATAL / AndroidRuntime crash lines |

Secrets (owner password, dev key, bot token) were read from the git-ignored `.env` at runtime and are
not present in this report or in any screenshot.

## Limit

The emulator had no local plan/shopping data, so the uploaded snapshot was 2 bytes (`{}`). This
proves the transport and the server retention path, not a data round-trip with real rows. That test
needs a device with an edited plan.

## Cleanup

`docs/cli-task-1.md` (the CLI brief) was removed after the run per the delegation playbook.
Screenshots live in the git-ignored `reports/screens/` directory.
