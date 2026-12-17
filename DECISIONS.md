# Decisions — cooker (Kazanok)

Index only — one line per decision, linking the artifact that locks it. Full
locked text lives in the linked files; do not transcribe them here. Superseded
rows stay, marked `superseded by …`. New decisions append at the bottom.

| ID | Date | Decision (one line) | Source |
|---|---|---|---|
| D-2026-11-28-spec | 2026-11-28 | 40 locked product answers: recipes from vault `.md` read live, write-back only shopping note (later removed, see D-2026-11-29-nosync), Ukrainian UI, Rust everywhere, axum+rusqlite, one-file Mini App, Python OCR sidecar, long-poll bot, PLN only | `SPEC.md` §1 |
| D-2026-11-28-council | 2026-11-28 | Council verdict adopted as defect list (vault-write hardening, `qty: null` intact, nutrition labelled ≈, QR carries no line items, sha256 photo dedupe, DB off Windows bind mount); scope-cut rejected | `SPEC.md` §9; `reports/council/{architect,skeptic,pragmatist,critic}.md` |
| D-2026-11-28-no-ssh | 2026-11-28 | Constraint at the time: SSH to homelab disabled, never attempt it; dev on this PC, homelab move is owner's rsync/git-pull — later superseded in practice by the sanctioned deploy script, see D-deploy | `SPEC.md` §7 constraint; `HANDOFF-kazanok-1.1.md` "Known Constraints" |
| D-2026-11-29-nosync | 2026-11-29 | `/api/shopping/sync` to vault removed entirely (owner: «вырезать совсем»); database is the only store | `SPEC.md` §4.3 struck row |
| D-1.0-auth | 2026-11-29 | 1.0 auth/snapshot/photos contract: email+Argon2id, opaque sessions, snapshot backup ≤2 MB, sha256 photo filenames with ref-count | `HANDOFF-kazanok-1.1.md` "What is Done"; `docs/HANDOFF-auth.md`; `reports/auth-snapshot.md` |
| D-1.1-sync | 2026-12-07 | Per-record sync with `base_rev` conflicts replaces whole-pair LWW wording; cursor-truncation blocker fixed and tested; migration 0003 on legacy DB verified | `docs/ISSUES-1.1.md` "Not issues"; `reports/1.1-sync-qa.md`; `infra/migrations/0003_sync.sql` |
| D-1.2-plan | 2026-12-07 | 1.2 plan model is multi-dish per day (migration 0004); delete removes one dish by slug and tombstones only when the list empties — see GOTCHAS trap and KNOWNISSUES KI-1 | `docs/PLAN-android-1.2.md`; `infra/migrations/0004_plan_multi.sql`; commit `f82f0a4` (per audit) |
| D-1.2-invite | 2026-12-07 | Invite-only registration with expiring codes implemented (supersedes HANDOFF-1.1 "no new accounts / owner only") | commit `2f373d8`; `crates/cooker-server/src/api.rs:368,399`; audit §2.1 |
| D-1.2-photos | 2026-12-07 | Receipt photo upload Android+server, 32 MB, offline queue, Bearer required | commit `aaa1f85`; `android/.../data/Api.kt:79-95`; audit §2.1 |
| D-deploy | 2026-12-07 | Homelab deploy builds on this PC and ships images (`docker save` → `docker load`, `--no-build` there); vault ships by rsync or ssh-tar stream | `infra/deploy_homelab.sh`; commit `948b509`; `reports/homelab-deploy.md` |
| D-pilot-docs | 2026-12-16 | Project-docs pilot (owner D1–D6): pilot=cooker, canonical set at project root, `KNOWNISSUES.md` is a separate file (not GOTCHAS `## Open`), `PROGRESS.md` supersedes dated HANDOFF files for new entries | `D:/Ai/reports/harness-sync-design-2026-12-16.md` §1/§2/§6; report `D:/Ai/reports/cooker-pilot-2026-12-16.md` |

## Open (pending owner call — do not implement before deciding)

| ID | Question | Source |
|---|---|---|
| O-invite-format | Invite code format: 12-char base32 vs 8-char emoji (owner leaned emoji in chat, never recorded) | `HANDOFF-kazanok-1.1.md` "Open Decisions" 1; `docs/ISSUES-1.1.md` K13 |
| O-tg-transport | Telegram verification transport: webhook (needs public HTTPS, tunnel exists) vs polling (~2 s latency) | `HANDOFF-kazanok-1.1.md` "Open Decisions" 2; KNOWNISSUES KI-2 |
| O-photo-size | Receipt photo max size: OCR pipeline said 8 MB, uploads are 32 MB now — confirm the cap | `HANDOFF-kazanok-1.1.md` "Open Decisions" 3 |
| O-conflict-ui | Sync conflict UI: silent server-wins vs toast "Synced from server" | `HANDOFF-kazanok-1.1.md` "Open Decisions" 4 |
| O-KV1-class | K-V1 severity: S1 server bug (bare delete silently "applied", row stays live) vs S3 stale test — needs the resurrection symptom | `D:/Ai/reports/bugs-godziny-kazanok-2026-12-16.md` §2.2 K-V1; KNOWNISSUES KI-1 |
