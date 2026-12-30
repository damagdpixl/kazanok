# Changelog

## 1.2.5 — 2026-12-30

- Android 1.2.5 (versionCode 9): audit fixes — real snapshot backup payload, IO dispatchers for receipts/stats/generate, multi-dish sync bootstrap/enqueue + legacy LocalStore migration, fractional portions, translations, duplicate-dish warning, restore/sync-state reconciliation.
- Sync: slug-less/empty plan delete now tombstones the whole day (KI-1); `plan_del` clears the day (K-V12).

## 1.2.4 — 2026-12-16

- Generate shopping only for upcoming plan days, not the whole history.

## 1.2.3 — 2026-12-15

- No-plan message on generate; day card shows first dish +N.

## 1.2.2 — 2026-12-11

- Fresh install pulls plan; plan pushes keep all slugs; portions stepper.

## 1.2.1 — 2026-12-09

- Plan/Today sync fixes; vault shipped via tar-over-ssh in the deploy script.

## 1.2.0 — 2026-12-07

- Several dishes per day: `plan.slugs`, one row per day, no deduplication, warning only (F23b/F24c/F25a).
- Names that read correctly: `canonical_name()` (uk/ru/pl oblique endings, doubled-consonant guard), used for generated shopping lines (D15a/D16c/D17c/D18a).
- OCR: per-line confidence (migration 0005), weak rows flagged in the receipt detail (E20a/E21a).
- Prices: receipt total in PLN, no per-item prices, no overspend line (H28b/H29b/H30a).
- Homelab: nightly vault refresh, `vault_age` in `/api/health`, rsync of the vault in the deploy script (I31a/I32a/I33c).
- Invites: base32 codes with expiry, `POST /api/auth/register` consumes a code once (J34a/A4a).
- Receipt uploads up to 32 MB; conflict list in Settings (J36a/J38b).
- Sync 1.1.1: 5 000 newest changes per user, atomic op drop, login limit 10, `state.rev` documented.

## 1.1.0 — 2026-12-07

- Per-record sync with `base_rev` conflicts, snapshot backup, Keystore tokens, 7 screens, 4 locales.

## 1.0.0 — 2026-11-29

- First release: recipes, plan, shopping, receipts, stats, paper theme.
