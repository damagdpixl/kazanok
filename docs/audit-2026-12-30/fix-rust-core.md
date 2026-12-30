# Rust-core fixes — kazanok bug hunt (2026-12-30)

Lane: `rust-core` (T-012..T-015, T-038..T-044) in `crates/cooker-core` and `crates/cooker-domain`.
No other crates or docs touched; no dependencies added; no version bumps.

## Result

All 11 CONFIRMED rust-core T-items fixed with regression tests. No T-item was invalid.

| T | Sev | Status | What changed | Regression test(s) |
|---|---|---|---|---|
| T-012 | S2 | done | `cooker-core/src/lib.rs`: `parse_ingredient` now returns `Vec<Ingredient>` and splits a bullet on ` + ` compounds and on `, ` when the left side is already a complete `name — amount` pair (`split_compound`); shared-name comma lists (`Сіль, чорний перець — за смаком`) stay one ingredient; `parse_note` emits a warning for an unsplittable compound left side (`unsplittable_compound`). Existing `parse_note` warns through `warnings`. | `cooker-core` unit: `tests::multi_ingredient_and_compound_bullets_split_into_all_ingredients`; integration: `tests/fixture_vault.rs::fixture_multi_ingredient_bullets_split` |
| T-013 | S2 | done | `cooker-domain/src/data.rs`: `перець` → `pieprz` (was `papryka`); added `паприка` → `papryka`. Black pepper is now grocery / 251 kcal and `PIEPRZ`-reconcilable; paprika stays veg. | `tests/domain.rs::black_pepper_is_grocery_and_paprika_is_veg`, `tests/domain.rs::black_pepper_reconciles_with_polish_pieprz` |
| T-014 | S2 | done | `cooker-domain/src/name.rs`: removed `е` from `OBLIQUE` (keeps neuter adjectives `куряче`/`вершкове`); `strip_one` no longer strips `-и`/`-і` after plural consonants `кцгхжчшщ` (`сосиски`, `огірки`, `печериці`, `кабачки`, `свіжі`); `KEEP` keeps `сметана/и/у/і/ою`. Genitive `часнику→часник` and existing `помідори→помідор` preserved. | `name::tests::canonical_name_keeps_nominative_plurals_and_adjectives` |
| T-015 | S2 | done | `cooker-domain/src/nutrition.rs`: counts unweighable unknown lines (`grams()` None); if unweighable lines are at least half of all lines (`unweighable * 2 >= lines`), `enough` is false → kcal/protein/fat/carbs `None`. Unknown-gram share guard unchanged. Existing salt-pinch test (1 of 3 lines unweighable) stays `Some`; chicken+bread (1 of 2) now `None`. | `tests/domain.rs::nutrition_refuses_when_a_major_unknown_line_cannot_be_weighed` |
| T-038 | S3 | done | `cooker-domain/src/name.rs`: added `ст`, `ч` to `MEASURES` (normalizer splits `ст. л.`/`ч. л.` on punctuation, so tokens are dropped like `tbsp`/`tsp`). | `name::tests::normalize_name_drops_ukrainian_spoon_abbreviations` |
| T-039 | S3 | done | `cooker-domain/src/name.rs` + `data.rs`: added `сиру→ser`; `normalize_name` folds the compound `krem ser`/`ser krem` to `ser`, so `крем-сир`/`крем-сиру` categorize as dairy while plain `крем` stays household. | `tests/domain.rs::cream_cheese_is_dairy` |
| T-040 | S3 | done | `cooker-domain/src/lib.rs`: package rounding skipped when the merged line has any `qty:null` contribution (`!line.unknown`). `ShoppingItem.qty` remains `f64` (public API shared with server); the known grams are carried (5.0) without inflation to a pack, `packages: None`, `note: "qty unknown"`. (Field is not `Option<f64>`, so the literal `null` representation is unchanged from the existing to_taste contract.) | `tests/domain.rs::mixed_unknown_need_is_never_rounded` |
| T-041 | S3 | done | `cooker-core/src/lib.rs`: the 7 real-vault tests are now `#[ignore = "needs Obsidian vault"]` (visible skip, not false pass). Added a committed fixture vault under `crates/cooker-core/tests/fixtures/vault/` (`🍽️ Меню блюд.md`, `Книга рецептів/борщ.md`, `суп.md`) and `tests/fixture_vault.rs` that always runs parser assertions via public `parse_vault`. | `tests/fixture_vault.rs::fixture_vault_parses_without_obsidian_vault` (+ 4 related fixture tests) |
| T-042 | S3 | done | `cooker-core/src/lib.rs`: `parse_servings` normalizes Latin `x`/`X`, Cyrillic `х`/`Х` and `*` to `×` before multiplying. | `tests::parse_servings_accepts_latin_and_cyrillic_x`; integration `fixture_servings_accept_latin_and_cyrillic_x` |
| T-043 | S3 | done | `cooker-core/src/lib.rs`: section matching accepts Russian prefixes `ингредиент`, `приготовлен`, `бюджетн`, `как подавать` alongside Ukrainian. | integration `tests/fixture_vault.rs::fixture_russian_headings_parse_ingredients_and_steps` |
| T-044 | S3 | done | `cooker-core/src/lib.rs`: `split_sep` accepts space-surrounded ASCII ` - ` as separator; `parse_amount` uses `strip_po` for case-insensitive `по ` / `По `. | unit `tests::parse_ingredient_accepts_ascii_hyphen_and_capital_po`; integration `fixture_ascii_hyphen_and_uppercase_po_parse` |

## Files changed

- `crates/cooker-core/src/lib.rs`
- `crates/cooker-core/tests/fixture_vault.rs` (new)
- `crates/cooker-core/tests/fixtures/vault/🍽️ Меню блюд.md` (new)
- `crates/cooker-core/tests/fixtures/vault/Книга рецептів/борщ.md` (new)
- `crates/cooker-core/tests/fixtures/vault/Книга рецептів/суп.md` (new)
- `crates/cooker-domain/src/data.rs`
- `crates/cooker-domain/src/name.rs`
- `crates/cooker-domain/src/nutrition.rs`
- `crates/cooker-domain/src/lib.rs`
- `crates/cooker-domain/tests/domain.rs`
- `docs/audit-2026-12-30/fix-rust-core.md` (this report)

## VERIFY

Docker daemon was not running (`docker version` → `failed to connect to the docker API at npipe:////./pipe/dockerDesktopLinuxEngine`), so per the task's fallback I used the GNU host toolchain documented in `godzinywyplaty/docs/audit-2026-12-29/fix-core.md`:

```
cd D:/Ai/projects/cooker
RUSTC=.../stable-x86_64-pc-windows-gnu/bin/rustc.exe \
RUSTDOC=.../stable-x86_64-pc-windows-gnu/bin/rustdoc.exe \
CARGO_TARGET_DIR=D:/Ai/tmp/cooker-gnu-test \
cargo test --offline --target x86_64-pc-windows-gnu -p cooker-core -p cooker-domain
```

After fix (observed, exit 0):

- `cooker-core` unit: **10 passed; 0 failed; 7 ignored** (the 7 vault tests now visible as ignored)
- `cooker-core` `tests/fixture_vault.rs`: **5 passed; 0 failed**
- `cooker-core` bin unit: 0 passed
- `cooker-domain` unit: **7 passed; 0 failed**
- `cooker-domain` `tests/domain.rs`: **24 passed; 0 failed**
- doc-tests: 0
- **Total: 46 passed, 0 failed, 7 ignored.**

Before-fix proof: built the HEAD crate sources in a scratch workspace (`git archive HEAD crates/cooker-core crates/cooker-domain`, new tests copied on top; scratch removed afterwards):

- `cooker-core` old unit: 14 passed (7 vault tests silently self-skipped — T-041 baseline), 0 failed
- `cooker-core` `fixture_vault.rs`: **0 passed, 5 failed** (T-012, T-041, T-042, T-043, T-044)
- `cooker-domain` old unit: 5 passed
- `cooker-domain` `domain.rs` with new tests: **19 passed, 5 failed** (`black_pepper_is_grocery_and_paprika_is_veg`, `black_pepper_reconciles_with_polish_pieprz`, `cream_cheese_is_dairy`, `mixed_unknown_need_is_never_rounded`, `nutrition_refuses_when_a_major_unknown_line_cannot_be_weighed`)
- old-code public-API checks for T-014/T-038: **0 passed, 2 failed**
- No pre-existing test was removed or weakened; all 5 old domain unit tests and all 19 old domain integration tests still pass.

## Notes / caveats

- T-013 triage's exact example `reconcile("Перець чорний мелений", "PIEPRZ")` scores 0.5 under the existing heuristic (3 vs 1 tokens, threshold > 0.55), which is T-081 by-design; the regression test uses the 2-token `"чорний перець"` vs `"PIEPRZ"` (score 0.667, `bought=true`, old code score 0.0). Mapping fix itself is unchanged.
- T-040: `ShoppingItem.qty` is `f64` in the public API consumed by `cooker-server`; changing it to `Option<f64>` would break other crates outside this lane, so the merged line keeps the known grams and never rounds/packages when any contribution is null, with `note: "qty unknown"`.
- T-015: the unweighable guard is "at least half the lines unweighable" so the existing test with a pinch of salt (1 of 3 lines) stays `Some`; chicken+bread (1 of 2) is `None`.
- The 7 Obsidian-vault tests remain ignored on hosts without the vault (by design of T-041); fixture tests give always-on parser coverage.
- Files left unstaged/uncommitted in the shared worktree; no git commit/stash/reset performed. Scratch dirs under `D:/Ai/tmp/` were removed.
