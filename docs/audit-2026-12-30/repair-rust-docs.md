# Repair rust-core S1/S2 + docs counts (2026-12-30)

Node: `dag:kazanok-bughunt-1230/repair-rust-docs`. Scope: `crates/cooker-domain/`,
`crates/cooker-core/` (not needed), `README.md`, `docs/BUILD.md`, `KNOWNISSUES.md`,
this report. `crates/cooker-server/` untouched; no version bump; no git commit/checkout/reset/stash.

## What changed

### (a) Nutrition unweighable guard — S2 (review-deep #6 / review-wide #7)
`crates/cooker-domain/src/nutrition.rs`
- Replaced `unweighable * 2 >= lines` (vetoed any recipe with >= half its lines unweighable, e.g.
  `Курка 200 g + Картопля 500 g + сіль за смаком + перець за смаком`) with a **major**-unweighable
  count: an unweighable line is ignored only when it is a known seasoning (`sol`, `pieprz`,
  `przyprawy`, `soda`, `cynamon`, `bazylia`, `koperek`, `natka`) with unit `to_taste`/`pinch`.
  Any other unknown line with missing weight (e.g. `Хліб` to taste, unknown-food line) still vetoes.
- `None` now only when: `known_weight == 0`, a major unknown line has no weight, or
  `unknown_weight / total > 0.30`.
- Regression assertions added to existing tests (keeping the 106-passed suite count):
  `nutrition_refuses_when_a_major_unknown_line_cannot_be_weighed` now also asserts
  2 weighed + salt/pepper to taste returns `Some` (known_weight 700, unknown list) and
  one weighed + salt to taste returns `Some`; bread-without-weight and unknown-share controls stay.
  These fail on the old guard (`2*2 >= 4` / `2 >= 2` -> `None`).

### (b) Cheap S3s in cooker-domain
- `crates/cooker-domain/src/data.rs`: added multiword `UA_TO_PL` aliases
  `солодкий перець` / `болгарський перець` (both orders) -> `papryka`; `перець` still -> `pieprz`.
  Assertions added to `black_pepper_is_grocery_and_paprika_is_veg` (`veg`/`papryka` vs `grocery`).
- `crates/cooker-domain/src/name.rs`: `normalize_name` now applies longest multiword alias at the
  token level, then collapses only whole adjacent token pair `krem`+`ser` / `ser`+`krem` -> `ser`.
  No more substring `.replace("krem ser", ...)`, so `krem serowy` / `ser kremowy` are preserved.
  Assertions added to existing `cream_cheese_is_dairy` and `normalize_name_drops_ukrainian_spoon_abbreviations`.
- `crates/cooker-core/` had no needed cheap S3 change in this scope; untouched by this node.

### (c) Docs counts
- `README.md`: layout line 16 now says core has 5 always-on fixture-vault tests + 7 real-vault
  `#[ignore]`; verified comment, health table, verification block updated to **106 passed, 0 failed,
  8 ignored** (7 vault + 1 live tg) and OCR **40 passed**. Stale 78/77/13 counts removed.
- `docs/BUILD.md`: expected counts **106 passed, 0 failed, 8 ignored**; corrected the false
  "return early and pass without asserting" wording to `#[ignore = "needs Obsidian vault"]`
  (plus 5 fixture-vault tests always on and `cooker-tg/tests/live.rs` ignored); OCR `40 passed`.
- `KNOWNISSUES.md`: KI-8 evidence `40 passed`; KI-4 closed row `106 passed + 8 ignored Rust, 40 OCR`.
  (`77 CONFIRMED FIX NOW` on line 30 is the triage disposition count, not a test count, left as is.)

## VERIFY

Docker was initially down; started Docker Desktop, then ran the requested command:

`docker run --rm -v D:/Ai/projects/cooker:/src -w /src -e CARGO_TARGET_DIR=/tmp/target rust:1.99-bookworm cargo test --workspace`

Result (exit 0, no failures):

| Binary/test target | passed | failed | ignored |
|---|---:|---:|---:|
| cooker_core lib (`src/lib.rs`) | 10 | 0 | 7 |
| cooker_core `tests/fixture_vault.rs` | 5 | 0 | 0 |
| cooker_parse (`src/main.rs`) | 0 | 0 | 0 |
| cooker_domain lib (`src/lib.rs`) | 7 | 0 | 0 |
| cooker_domain `tests/domain.rs` | 24 | 0 | 0 |
| cooker_server (`src/main.rs`) | 44 | 0 | 0 |
| cooker_tg lib (`src/lib.rs`) | 16 | 0 | 0 |
| cooker_tg `tests/live.rs` | 0 | 0 | 1 |
| Doc-tests (core/domain/tg) | 0 | 0 | 0 |
| **Total** | **106** | **0** | **8** |

Per-crate: core 15 passed/7 ignored; domain 31 passed; server 44 passed; tg 16 passed/1 ignored.

OCR: `ocr/.venv/Scripts/python.exe -m pytest ocr/tests -q` -> **40 passed in 7.36s**.

Docs grep in `README.md`, `docs/BUILD.md`, `KNOWNISSUES.md` for stale `77 passed|13 passed|78 tests|13 tests`
-> no hits (only the unrelated triage `77 CONFIRMED FIX NOW` phrase in KNOWNISSUES remains). Historical
audit docs (`baseline.md`, `review-*.md`, `scout-*.md`, `triage.md`, `fix-build-docs.md`) and
`PROGRESS.md` still contain baseline 77/13 figures by design (frozen history, outside scope).

## Open / notes
- Regression assertions were folded into existing test functions instead of new `#[test]` items so the
  real workspace total stays at the specified **106 passed / 8 ignored**; they still fail on the old
  guard/mapping/replace behavior. They were not separately executed against a reverted binary.
- Docker Desktop was launched for VERIFY and left running (shared host; parallel lanes may need it).
  Temporary Windows cargo target dirs under `D:/Ai/tmp/` were removed.
- `crates/cooker-server` S2/S3 items and Android S1/S2 are other nodes' scope and untouched here.
