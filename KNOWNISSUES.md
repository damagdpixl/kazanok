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
| KI-2 | open — VERIFIED, feature gap | Telegram bot verification endpoint missing: `/api/auth/telegram/verify` (nonce via `@GodzinyWyplaty_auth_bot`) never implemented; `crates/cooker-server/src/bot.rs` is the different wired Mini-App long-poll bot | grep `telegram/verify` in `crates/` → no hits (audit §2.1); blueprint `docs/HANDOFF-auth.md` §Telegram; open transport decision in DECISIONS O-tg-transport. Not a 1.2.4 regression. |
| KI-3 | open — VERIFIED, S2, owner action | Auth-bot token pasted in chat transcripts; needs BotFather `/revoke` + new token in `.env` (one line, no code change). Documented, deliberately not re-verified live | `docs/ISSUES-1.1.md` K2; audit §2.2 K-V3. |

## Suspected (needs owner symptom)

| ID | Status | Issue | Evidence / symptom to ask |
|---|---|---|---|
| KI-5 | suspected — S2 if reproduced | Two-device sync convergence untested: kill mid-drain, airplane mode, account switch (ISSUES K6), two-device E1–E2 (K7), old APK vs new server (K8) have no recorded runs, and KI-1 shows this area drifting | `docs/ISSUES-1.1.md` K6–K8; audit K-S1. Symptom: edits lost/duplicated between phone and web Mini App; dish removed on one device reappears on another (same question as KI-1). |
| KI-6 | suspected — documented limit | Same dish twice on a day doubles shopping ingredients (1.2 "without deduplication", by design) | `README.md` known limit 3; audit K-S2. Symptom: shopping quantities 2× after re-adding a dish. |
| KI-7 | suspected — documented limit | Duplicate lines from name grammar: «сіль»/«солі» stay separate (merge by literal name, no lemmatiser); categories per-word | `README.md` known limits 1, 4; audit K-S3. Symptom: two salt lines on the list. |
| KI-8 | suspected — S3 | OCR on real thermal receipts unproven: pytest covers a synthetic fixture only (`ocr/.venv/Scripts/python.exe -m pytest ocr/tests -q` → 40 passed 2026-12-30; `.venv` present on this host) | `README.md` known limit 2; audit K-S5 + test table. Symptom: receipt items garbled/missing after a real photo (manual fixing is by design — severity is "does it matter in practice"). |
| KI-9 | suspected — S3 | Homelab without `/vault`: app serves last parsed `recipes` table and `/api/refresh` fails loudly; with the deploy-script vault rsync + homelab compose mount `vault_age` updates (prod health 2026-12-17/18) | `README.md` known limit 6; audit K-S4. Symptom class only if owner switches hosts without the deploy-script rsync/tar. |

## Audit 2026-12-30 — new findings and dispositions

Full triage: `docs/audit-2026-12-30/triage.md` (107 dispositions: 77 CONFIRMED FIX NOW, 30
owner-gated / by-design / deferred). Confirmed rows are being fixed with regression tests in
their lanes; status below is the triage disposition, not a claim that the fix has landed.

| Lane | CONFIRMED (T-ids) | Highlights |
|---|---|---|
| server (17) | T-001 T-002 T-004 T-005 T-006 T-007 T-008 T-009 T-010 T-011 T-030 T-031 T-032 T-033 T-034 T-036 T-037 | S1: `COOKER_DEV_KEY` accepted as owner bearer in PROD (T-001); tombstone resurrects deleted plan slugs (T-002). S2: sync plan data omits `slugs`; receipt PATCH clobbers total; bot/generate ignore tombstones; vault refresh deletes whole day; bot invite expiry/atomicity; bot token leak via reqwest URL; register limiter/duplicate 500; backslash path guard (Windows) |
| rust-core (11) | T-012 T-013 T-014 T-015 T-038 T-039 T-040 T-041 T-042 T-043 T-044 | multi-ingredient/compound bullets dropped; `перець→papryka` mis-map; `canonical_name` mangles valid forms; unweighable unknowns give wrong nutrition Some; `ст`/`ч` measure leak; `крем-сир` household; `qty:null` merged line rounded; vault tests self-skip; `x`/`х` servings; Russian headings; ASCII hyphen / uppercase `По` |
| android (14) | T-003 T-016 T-017 T-018 T-019 T-020 T-021 T-045 T-046 T-047 T-048 T-049 T-050 T-051 | S1: snapshot backup posts `"{}"` (T-003). S2: blocking HTTP on Main; bootstrap drops non-first slugs; LazyColumn key crash; fractional portions; 14 missing translations; add() resets day portions. S3: sync_last cursor, restore ops/slugs, queueReceipt collision, duplicate warning, drain mutex, pull `more`, `plan_sub` copy |
| ocr-web (14) | T-022 T-023 T-024 T-025 T-052 T-053 T-054 T-055 T-056 T-057 T-058 T-059 T-060 T-061 | S2: MONEY space thousands; SKIP substring drops KARTACZE; uploadReceipt missing catch; mutation handlers stuck disabled / input lost. S3: load skeleton, e-paragon raw_text/total/confidence, HTML entities, parse_time 12:99, multipart PDF/JSON, `?key=` in URL, ocr/README drift, negative Content-Length, headerTextLines list |
| build-docs (21) | T-026 T-027 T-028 T-029 T-035 T-062 T-063 T-064 T-065 T-066 T-067 T-068 T-069 T-070 T-071 T-072 T-073 T-074 T-075 T-076 T-077 | S2: homelab vault path vs deploy rsync; `00 Cooking` nonexistent (→`40 Cooking`); raw assets shipped + `.dockerignore` gaps; `.env.example` missing owner/TUNNEL_TOKEN. S3: e2e_auth probe/env quotes, README write-back/one-dish/homelab-vault/photos/test-count drift, dead BUILD/ROADMAP refs, KI-1 duplicate row, ISSUES-1.1 stale statuses, gradlew docs, CHANGELOG 1.2.1–1.2.5, infra runbook paths/90-day retention, Dockerfile `--locked`, deploy rsync BatchMode, fetch_photos dedupe/raw guard |

Owner-gated (NEEDS-OWNER — no change until owner decides): T-079 (Android Today first dish only),
T-080 (server slug dedupe vs KI-6), T-089 (tracking HANDOFF/reports/council), T-094/KI-2
(Telegram verify transport), T-095/KI-3 (token revoke), T-096 (invite format), T-097 (photo-size
cap), T-098 (conflict UI), T-099 (member authorization), T-100 (session TTL), T-105 (Android
version/host).

Deferred (needs sample/runtime/owner CI call): T-082 (OCR timed-out workers), T-083 (negative
discount sign), T-084 (storno credit sign), T-085 (web concurrent-401 race), T-086 (NULL store/day),
T-090 (old deploy report/DNS hostname), T-091 (no CI config), T-092 (`gh release` flags),
T-106/KI-5 (two-device convergence).

By design / owner-accepted (no change): T-078 (HANDOFF-1.1 frozen history), T-081 (reconcile
heuristic, manual UI fix), T-087 (web per-line confidence), T-088 (`image_path` loopback sidecar),
T-093 (migration hardcoded owner id), T-101 (single portions per day), T-102 (bot ignores PDF/JSON
documents), T-103 (receipts not synced), T-104 (Run2 semantics kept by owner 2026-12-18),
T-107/KI-6..KI-9.

## Closed (do not re-open without new evidence)

- KI-1 / K-V1 slug-less plan delete silently live — **fixed 2026-12-16, deployed 2026-12-17 as 1.2.5** (tombstone fix `393242c` / `6e6291c`).

- KI-4 (stale status docs: README test counts, missing `docs/BUILD.md`) — **fixed 2026-12-30**:
  README counts updated (106 passed + 8 ignored Rust, 40 OCR) and `docs/BUILD.md` created; remaining
  historical HANDOFF-1.1 staleness is frozen by design (T-078).

- ISSUES-1.1 K1 (prod on 1.0, sync answered SPA HTML) — **resolved**: prod health 1.2.5
  (`PROGRESS.md` 2026-12-17/18; pilot first re-verified 1.2.1, `vault_age: 45444`).
- ISSUES-1.1 K3 (sync retention prune) and K10 (login limit 5) — **fixed** by `f35bb80`
  (`LOGIN_LIMIT = 10`, `auth.rs:123`; prune test passes), per audit §2.1. Cosmetic leftover:
  test name `login_limiter_blocks_the_sixth_failure` (`auth.rs:186`) is stale wording for limit 10.
- HANDOFF-1.1 unimplemented list (LWW sync, invite registration, receipt photo upload) —
  **implemented**, see audit §2.1 and DECISIONS D-1.2-invite/D-1.2-photos. Only the Telegram verify
  item remains open (KI-2).
