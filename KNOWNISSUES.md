# Known issues — cooker (Kazanok)

Separate file per pilot decision D1 (design §5 recommended merging into
GOTCHAS `## Open`; owner overrode to a separate file). Status: `open` /
`suspected`. **VERIFIED** = test output or static code/doc evidence in hand.
**SUSPECTED** = plausible from code/history, needs an owner symptom to confirm.
Primary evidence for all rows: `D:/Ai/reports/bugs-godziny-kazanok-2026-12-16.md`
§2 (audit, 2026-12-16) unless linked otherwise. Severity letters are the audit's
guess (S1 blocks release/data loss, S2 before next release, S3 backlog/doc).

## Open (VERIFIED)

| ID | Status | Issue | Evidence / repro |
|---|---|---|---|
| KI-1 | FIXED 2026-12-16 (closed, see Closed) | Red test `sync::tests::plan_delete_is_a_tombstone_and_revives`: delete push reports `"applied"` but pull returns `deleted == false`. **Classified S1 compat bug** (not just stale test): slug-less legacy deletes silently kept the row live. Fixed: slug-less/empty delete now tombstones the whole day (`sync.rs` plan-delete arm) + new regression test `plan_delete_by_slug_keeps_other_dishes`. Docker `cargo test -p cooker-server --bin cooker-server`: **23 passed, 0 failed**. Committed `393242c`; **shipped in 1.2.5** (`6e6291c`, deployed to homelab 2026-12-17 — prod health reports `1.2.5`).
| KI-2 | open — VERIFIED, feature gap | Telegram bot verification endpoint missing: `/api/auth/telegram/verify` (nonce via `@GodzinyWyplaty_auth_bot`) never implemented; `crates/cooker-server/src/bot.rs` is the different wired Mini-App long-poll bot | grep `telegram/verify` in `crates/` → no hits (audit §2.1); blueprint `docs/HANDOFF-auth.md` §Telegram; open transport decision in DECISIONS O-tg-transport. Not a 1.2.4 regression. |
| KI-3 | open — VERIFIED, S2, owner action | Auth-bot token pasted in chat transcripts; needs BotFather `/revoke` + new token in `.env` (one line, no code change). Documented, deliberately not re-verified live | `docs/ISSUES-1.1.md` K2; audit §2.2 K-V3. |
| KI-4 | open — VERIFIED, S3 docs | Stale status docs: HANDOFF-1.1 items marked unimplemented are done (LWW sync, invites, photo upload); `README.md` test counts (57/7) lag actuals; `docs/BUILD.md` is referenced by `HANDOFF-kazanok-1.1.md` artifact tree but does not exist (found in pilot, 2026-12-16) | Audit §2.1 table + K-V2; pilot health run recorded in `PROGRESS.md` 2026-12-16 DONE line. |

## Suspected (needs owner symptom)

| ID | Status | Issue | Evidence / symptom to ask |
|---|---|---|---|
| KI-5 | suspected — S2 if reproduced | Two-device sync convergence untested: kill mid-drain, airplane mode, account switch (ISSUES K6), two-device E1–E2 (K7), old APK vs new server (K8) have no recorded runs, and KI-1 shows this area drifting | `docs/ISSUES-1.1.md` K6–K8; audit K-S1. Symptom: edits lost/duplicated between phone and web Mini App; dish removed on one device reappears on another (same question as KI-1). |
| KI-6 | suspected — documented limit | Same dish twice on a day doubles shopping ingredients (1.2 "without deduplication", by design) | `README.md` known limit 3; audit K-S2. Symptom: shopping quantities 2× after re-adding a dish. |
| KI-7 | suspected — documented limit | Duplicate lines from name grammar: «сіль»/«солі» stay separate (merge by literal name, no lemmatiser); categories per-word | `README.md` known limits 1, 4; audit K-S3. Symptom: two salt lines on the list. |
| KI-8 | suspected — S3 | OCR on real thermal receipts unproven: pytest covers a synthetic fixture only (audit: 13 passed 2026-12-16 via `ocr/.venv/Scripts/python.exe -m pytest ocr/tests -q`; pilot today NOT RUN — `.venv` absent on this host right now) | `README.md` known limit 2; audit K-S5 + test table. Symptom: receipt items garbled/missing after a real photo (manual fixing is by design — severity is "does it matter in practice"). |
| KI-9 | suspected — S3 | Homelab without `/vault`: app serves last parsed `recipes` table and `/api/refresh` fails loudly; `vault_age` in prod health shows the nightly refresh currently works | `README.md` known limit 6; audit K-S4. Symptom class only if owner switches hosts without the deploy-script rsync/tar. |

## Closed (do not re-open without new evidence)

- KI-1 / K-V1 slug-less plan delete silently live — **fixed 2026-12-16, deployed 2026-12-17 as 1.2.5** (see KI-1 row).

- ISSUES-1.1 K1 (prod on 1.0, sync answered SPA HTML) — **resolved**: prod health
  2026-12-16 `{"ok":true,"recipes":46,"version":"1.2.1"}` (pilot re-verified,
  `vault_age: 45444`).
- ISSUES-1.1 K3 (sync retention prune) and K10 (login limit 5) — appear fixed
  post-doc by `f35bb80` (`LOGIN_LIMIT = 10`, `auth.rs:123`; prune test passes),
  per audit §2.1. Cosmetic leftover: test name `login_limiter_blocks_the_sixth_failure`
  (`auth.rs:186`) is stale wording for limit 10.
- HANDOFF-1.1 unimplemented list (LWW sync, invite registration, receipt photo
  upload) — implemented, see audit §2.1 and DECISIONS D-1.2-invite/D-1.2-photos.
  Only the Telegram verify item remains open (KI-2).
