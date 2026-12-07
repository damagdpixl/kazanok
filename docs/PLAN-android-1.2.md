# PLAN — Kazanok 1.2

Written 2026-12-07. Scope = the honest limits of 1.1 + the S3 backlog in `docs/ISSUES-1.1.md`.
Decisions: `docs/QUESTIONS-CHECKLIST.md` (ticked 2026-12-07, 37 of 41 answered).

## Decisions in force (ticked)

| Area | Decision |
|---|---|
| Release | deploy 1.1 now (A1a) · token rotation later (A2b) · branch `main` (A3a/K39a) · invite-only accounts (A4a) · releases on demand (K40a) · 1.2.0 signed off by council (K41b) |
| Sync 1.1.1 | keep the **5 000 newest** changes per user (B5c), same for `sync_ops` (B6a) · atomic op drop (B7a) · starvation guard after **3** conflicts (B8a) · login limit **10** (B9a) · `state` keeps global max + documented (B10a) |
| Tests | phone for E (C11b) · re-run D1 (C12a) · D6–D8 all (C13a) · F after the deploy (C14a) |
| Names | lemmatiser **yes**, all three languages (D15a/D16c), **at parse time** (D17c), rewrite + keep the raw form (D18a) · rename tool (G27a) |
| OCR | fix screen (E20a) · confidence marker (E21a) · real receipts: **not answered** (E19) · QR: **not answered** (E22) |
| Plan | **several dishes per day** (F23b) · no duplicate check (F24c) · warn on duplicates (F25a) |
| Prices | receipt total only (H28b) · **no** overspend line (H29b) · PLN (H30a) |
| Homelab | rsync the vault (I31a) via the deploy script (I32a), refresh nightly **and** on boot (I33c) |
| 1.1 leftovers | invite base32 (J34a) · 32 MB + OCR job (J36a) · 90-day receipts (J37a) · conflict list in Settings (J38b) · Telegram: **not answered** (J35) |

Not answered (defaults until you say otherwise): **E19** real receipts → synthetic only; **E22** QR → documented, OCR-or-typed; **G26** «сіль»/«солі» → merge by canonical form (follows D15a); **J35** Telegram → long polling.

## Execution status — 2026-12-07 (code complete, released)

| Slice | State | Evidence |
|---|---|---|
| 1.1.1 | done | `f35bb80` — prune 5 000/user, atomic op drop, login 10, contracts |
| P1 names | done | `99aa562` + canonical display on generated rows |
| P2 multi-dish | done | `f82f0a4` + `586e681` — migration 0004 `plan.slugs` |
| P3 OCR confidence | done | `0da56da` — migration 0005, ⚠ in the detail |
| P4 prices | done | `98a9209` — receipt total + currency, no overspend |
| P5 homelab | done | `494047f` — nightly refresh, `vault_age`, rsync |
| P7 leftovers | done | `aaa1f85` (32 MB, conflict list) + `2f373d8` (invites) |
| 1.2.0 release | done | `2bb154a`, APK `kazanok-1.2.0.apk` sha256 `87a3691f…`, GitHub release v1.2.0 |

Still open (verification, not code): D6–D8 (kill mid-drain, airplane mode, account switch), E1–E2 (two devices — a phone is now attached), and the 1.2 server deploy to the homelab (prod is on the 1.1 image).

## Principles

- The note stays the source of truth: every derived thing (canonical name, category, price) is computed, never written back into the note.
- Offline first: all 1.2 features work with no network; sync is an optimisation, not a dependency.
- One slice = one shippable APK. No slice depends on a later one.

## P1 — Names that read correctly (unblocks Q15–Q18, Q26–Q27)

**Problem:** «панчетти», «часнику» stay in the note's grammar; categories are per word, so a line can read oddly; «сіль» and «солі» never merge.

**Work**
1. `crates/cooker-domain/src/names.rs`: a rule-based normaliser (no dictionary download): strip Polish/Latin endings, map Ukrainian/Russian case endings to nominative, keep the raw form alongside.
2. `normalize_name` (already used for `norm`) becomes `canonical_name` — used by the shopping list and by merge, never by the note.
3. Merge by canonical name in `shopping_generate` and in the manual merge path; a rename tool on a shopping line (Q27).
4. Category from the canonical form, not the raw token.

**Acceptance:** 20 real ingredient lines from the vault normalise to a nominative that a native speaker accepts; «сіль»/«солі» produce one shopping line; the note text is byte-identical before/after.

**Risk:** morphology edge cases (pluralia tantum, «яйця»/«яєць»). Mitigation: keep the raw form, never lose information.

## P2 — Plan without double-counting (F23b, F24c, F25a)

**Decisions:** several dishes per day are allowed, no duplicate check, only a warning.

**Work**
1. Plan rows carry `servings`/`days_covered` (reuse `portions`); `shopping_generate` sums ingredients once per (dish, days_covered).
2. A day may hold many dishes; the UI lists them and warns when the same dish appears twice.
3. No dedup, no auto-split — the owner decides.

**Acceptance:** two dishes on one day both appear and their ingredients are summed once each; a repeated dish shows a warning, not a block; the note is unchanged.

## P3 — OCR that survives real paper (E20a, E21a; E19/E22 defaulted)

**Problem:** accuracy proven only on a synthetic fixture; the fiscal QR never carries line items (documented, OCR-or-typed).

**Work**
1. A review screen: items with a confidence flag, editable before saving; the raw OCR text kept.
2. Per-line confidence; below the threshold the line is marked, never silently dropped.
3. Document the QR limitation in `docs/contracts.md`.

**Acceptance:** the review screen fixes a deliberately broken line; no item is lost without a flag.

## P4 — Prices from the receipt total (H28b, H29b, H30a)

**Work:** store the receipt total per (user, date, PLN); no per-item prices, **no** overspend line.

**Acceptance:** a receipt total is stored and shown; nothing is computed from prices that do not exist.

## P5 — Homelab that can refresh (Q31–Q33)

**Work:** rsync the vault to the homelab in `infra/deploy_homelab.sh` (or a nightly cron), `/api/refresh` re-reads it, `/api/health` reports the vault age.

**Acceptance:** after deploy, `health` shows a fresh `vault_age`; `/api/refresh` returns 200 and the recipe count changes when a recipe is edited.

## P6 — Sync and data hygiene (carries K3, K4, K9–K11, Q37)

**Work:** prune `changes`/`sync_ops`, atomic op drop, starvation guard, rate-limit tweak, `state` semantics, receipt retention. All small, all covered by Rust tests.

**Acceptance:** `cargo test --workspace` green; a 10 000-change DB prunes on the daily task; the kill-mid-drain test (D6) passes.

## P7 — 1.1 features that slipped (Q34–Q38)

Invites (P3), Telegram webhook (P4), receipt photo upload + OCR job (P5), conflict list in Settings. Each is its own slice with its own APK.

## Order and gates

| Slice | Gate |
|---|---|
| 1.1.1 (K3, K4, K5–K8) | test matrix green, 1.1.1 APK on GitHub |
| P6 | after 1.1.1, no UI change |
| P1 | after P6; needs Q15–Q18 answered |
| P2 | after P1 (shares the shopping path) |
| P3 | needs real receipts (Q19) |
| P4 | only if Q28 = yes |
| P5 | needs Q31 = yes |
| P7 | parallel to P1–P3, different files |
| 1.2.0 | all slices in the owner's order, full test matrix, signed APK |

## Out of scope for 1.2

Multi-currency, a public recipe marketplace, receipt OCR on-device (no model budget), and a second card in the vault.