# Scout report — cooker-core + cooker-domain (2026-12-30)

Scope: read-only bug hunt of `crates/cooker-core` (vault `.md` parsing) and
`crates/cooker-domain` (units/quantities, aggregation, package rounding, nutrition,
name grammar, reconcile). No code edits, no git state changes. Owner-recorded
decisions/limits from `DECISIONS.md`, `KNOWNISSUES.md`, `GOTCHAS.md`,
`docs/contracts.md`, `README.md` §Known limits, `SPEC.md`, `CHANGELOG.md`,
`docs/PLAN-android-1.2.md`, `docs/QUESTIONS-CHECKLIST.md` were read first.

Baseline: repo `D:/Ai/projects/cooker` at `dffc6af`, clean worktree.
Host toolchain note: fresh MSVC links fail because `/usr/bin/link.exe` (MSYS
coreutils `link`) shadows the MSVC linker (`link: missing operand after '\377\376'`),
so all Rust runs were done in Docker `rust:1.99-bookworm` with the repo source
mounted read-only and the host cargo registry mounted read-only.

## Verification method (what was actually run)

- `cooker-domain` crate alone: `cargo test --offline` → **5 unit + 19 integration
  passed, 0 failed**.
- `cooker-core` crate alone: `cargo test --offline` → **14 passed, 0 failed**, but
  **7 of the 14 tests self-skip** when the Obsidian vault path is absent (see RC-9).
- Two throwaway probe binaries were built *inside* the container from the mounted
  crate sources (no repo files touched), one calling `cooker_core::parse_vault` on
  synthetic notes, one calling `cooker_domain::{normalize_name, canonical_name,
  categorize, aggregate, nutrition, reconcile}`.
- The real vault folder is not present on this host. Domain probes used the parsed
  ingredient data already stored in `data/cooker.db` (46 recipes, 540 ingredient
  lines) as input; parser probes used synthetic notes reproducing the same line
  shapes.
- No `TODO/FIXME/XXX/todo!()/unimplemented!()` in either crate (grep empty).

## Findings

Severity meaning from the audit convention: S1 blocks release/data loss; S2 fix
before next release; S3 backlog. Status VERIFIED = code lines cited + concrete
run output in hand; SUSPECTED = plausible but not triggered by current vault data.

| ID | Sev | Status | File:line | Concrete repro (input → actual output) | Expected / impact |
|---|---|---|---|---|---|
| RC-1 | S2 | VERIFIED | `crates/cooker-core/src/lib.rs:269-273`, `:343-390`, `:352-357`, `:378-381` | Synthetic note bullet `- Лавровий лист — 1 шт., паприка — 1 ч. л.` → one `Ingredient { name:"лавровий лист", qty:1.0, unit:Pcs }`; "паприка — 1 ч. л." disappears; `parse_vault` returns **0 warnings**. Same for real DB rows: 6 multi-ingredient bullets (e.g. shaurma `Паприка — 2 ч. л., кмин — 1 ч. л., куркума — 1 ч. л.` keeps only paprika; pitstsa `Цукор — 0,5 ч. л., сіль — 1 ч. л.` keeps only sugar; solyanka `Перець горошком — 6 шт., сіль — за смаком` keeps only pepper) and 5 `+` compound-amount bullets (e.g. `4 жовтки + 1 ціле яйце` → qty 4 pcs; `2 ст. л. олії в тісто + 2–3 ст. л. на смаження` → 2 tbsp; `4 ст. л. борошна + 3 ст. л. на обвалювання` → 4 tbsp). | Second ingredient/amount silently lost from ingredients, shopping list and nutrition (no warning). `parse_ingredient` splits at the first dash and discards the leftover `rest`; one bullet yields one `Ingredient`. |
| RC-2 | S2 | VERIFIED | `crates/cooker-domain/src/data.rs:702` (`перець`→`papryka`), `:176` (`papryka`=veg), `:279` (`pieprz`=grocery); `crates/cooker-domain/src/lib.rs:204-206` | `categorize("чорний перець")` → `"veg"`; `categorize("Сіль, чорний перець")` → `"veg"`; `categorize("паприка")` → `"other"`. In the all-46-recipe aggregate, 25 lines contain перець/паприка: 15 black-pepper lines are tagged `veg` (e.g. "перець чорний мелений", "сіль, чорний перець", "лавровий лист і перець горошком"), 8 paprika/genitive lines are `other`. `reconcile` with shopping line "Перець чорний мелений" vs receipt "PIEPRZ" → `Match { shopping_index: None, score: 0.0, bought: false }` (category filter `veg != grocery` blocks it before `dice`). Nutrition lookup hits `papryka` 31 kcal/100 g instead of `pieprz` 251 kcal/100 g (`data.rs:590` vs `:629`). | Black pepper is shopped under vegetables, never reconciles with Polish `PIEPRZ`, and nutrition uses fresh-pepper macros. `перець` is mapped to Polish `papryka` (bell pepper, veg) unconditionally; `паприка` is missing from `UA_TO_PL`. |
| RC-3 | S2 | VERIFIED | `crates/cooker-domain/src/name.rs:177-180` (`OBLIQUE`), `:187-213` (`canonical_name`/`strip_one`); caller `crates/cooker-server/src/api.rs:893` | `canonical_name("куряче філе")` → `"куряч філе"`; `("вершкове масло")` → `"вершков масло"`; `("сметани 18%")` → `"сметан 18%"`; `("сосиски")` → `"сосиск"`; `("огірки")` → `"огірк"`; `("печериці")` → `"печериц"`; `("кабачки")` → `"кабачк"`; `("свіжі огірки")` → `"свіж огірк"`. Across the all-recipe aggregate, **122 of 298** generated line names are changed by `canonical_name`. | Valid nominative/plural/adjective forms are actively corrupted into non-words on generated shopping rows (contradicts CHANGELOG "Names that read correctly" and PLAN P1 acceptance "native speaker accepts"). This is different from README limit 1: the raw note grammar is correct here and the stripper makes it wrong. |
| RC-4 | S2 | VERIFIED | `crates/cooker-domain/src/nutrition.rs:12-22` (`grams` returns None), `:42-45` (`unknown_weight += weight.unwrap_or(0.0)`), `:49-50` | `nutrition([Курка 200 g, Хліб None to_taste], 1.0)` → `kcal=Some(330.0), known_weight=200, unknown=["Хліб"]`; `[Курка 200 g, Чарівний порошок None pack]` → `Some(330.0)`; control `[Курка 200 g, Чарівний порошок 300 g]` → `kcal=None`. Real recipe `haryachi-buterbrody` → `kcal=Some(1544.4)` even though its bread line (8 slices) is unparsed/unweighable (`unknown=["хліб", …]`). | "Unweighable" unknown ingredients contribute 0 to `unknown_weight`, so the ≤30 % `UNKNOWN_SHARE_LIMIT` guard never trips; a mostly-unknown recipe returns a numeric estimate that omits a major ingredient (under-count presented as coverage). |
| RC-5 | S3 | VERIFIED | `crates/cooker-domain/src/name.rs:30-87` (`MEASURES`), `:116-119` (`is_noise`), `:106` | `normalize_name("2 ст. л. олії")` → `"ст олії"`; `normalize_name("1 ч. л. солі")` → `"ч солі"`; `normalize_name("2–3 ст. л. на смаження")` → `"ст на смаження"`. Real normalized keys include `"солі для курки ч для картоплі"`, `"олії в тісто ст на смаження"`, `"борошна ст на обвалювання"` (3 lines). | Ukrainian spoon abbreviations `ст` / `ч` are not in `MEASURES` (list has Polish `lyzka` and canonical `tbsp`/`tsp`, not the forms the vault actually uses). The measure tokens leak into normalized keys, reducing merge/reconcile match quality. |
| RC-6 | S3 | VERIFIED | `crates/cooker-domain/src/data.rs:439` (`krem`→household), `:25` (`ser`→dairy), `:803-814` (`longest`); aliases `:793`, `:671` | `categorize("крем-сир")` → `"household"`; `categorize("крем-сиру")` → `"household"`; all-46 aggregate row `крем-сир 150 g household packages=Some(1)`. | `normalize_name` gives `"krem ser"`; `longest` picks `"krem"` (4 chars, household personal-care cream) over `"ser"` (3 chars, dairy), so cream cheese is shopped under household. |
| RC-7 | S3 | VERIFIED | `crates/cooker-domain/src/lib.rs:190` (`MATCH_THRESHOLD=0.55`), `:200-213`; `crates/cooker-domain/src/name.rs:160-173` (`dice`) | Plan "Mleko kokosowe" vs receipt "MLEKO 2% 1L" → `score=0.667, shopping_index=Some(0), bought=true` (wrong variant accepted). Plan "Куряче філе" vs receipt "FILET Z KURCZAKA" → `score=0.4, bought=false`; plan "Сир твердий" vs receipt "SER GOUDA PLASTRY 150G" → `score=0.4, bought=false` (real pairs missed). | Auto-reconciliation has systematic false positives (1 shared token / 1-vs-2 tokens = 0.667) and false negatives (1 shared token / 2-vs-2 or 2-vs-3 tokens = 0.5/0.4). Manual fix exists per SPEC, so S3. |
| RC-8 | S3 | VERIFIED | `crates/cooker-domain/src/lib.rs:89-107`, `:128-135`, `:143` | `aggregate([Сіль qty None g, Сіль 5 g], [])` → `Сіль qty=1000 g packages=Some(1) note=Some("qty unknown")`; `aggregate([Молоко None ml, Молоко 100 ml], [])` → `500 ml packages=Some(1) note=Some("qty unknown")`. Current vault has mixed None/known only for `pack` rows (`кріп 1 pack`, `свіжа зелень 0.5 pack`) which do not round. | A `qty:null` need merged with a known need gets rounded/converted and loses its null shape, contradicting SPEC §9.2 "`qty: null` … never rounded/converted". Guard only checks `line.qty > 0.0`, not `line.unknown`. |
| RC-9 | S3 | VERIFIED | `crates/cooker-core/src/lib.rs:677-695` (`vault_or_skip!`), tests `:697-790` | In Docker without `C:/Users/Admin/Documents/Obsidian/Default/00 Cooking/Книга рецептів`: `cargo test` prints `14 passed; 0 failed`, but the 7 vault tests (`parses_all_46_recipes`, `warnings_touch_at_most_six_files`, `borshch_is_two_and_a_half_hours`, `carbonara_has_a_200g_ingredient`, `every_recipe_is_cookable`, `slugs_are_unique`, `menu_section_decides_kind_and_emoji`) `return` from `vault_or_skip!` before asserting anything. | Vault parsing has zero effective automated coverage on any host/CI without the vault, while the run reports green. The audit's "cooker-core 14/14" is environment-dependent. |

### Evidence detail

**RC-1** — `parse_ingredient` first tries name-first (`split_sep` at first `—`/`–`,
`parse_amount(right)` returns `(qty, unit, rest)` but the caller binds `_` and drops
`rest` at `lib.rs:354`). There is no split on `,` or `+`, and `parse_note`
(`lib.rs:269-273`) pushes exactly one `Ingredient` per bullet. Multi-ingredient and
compound lines therefore partially parse silently. Full affected list in the
current 46 recipes:
`pasta-karbonara[2]`, `kurynye-nozhky-v-dukhovke-s-kartoshkoi[6]`, `pitstsa[3]`,
`shaurma[11]`, `okroshka[11]`, `podlyvka-yz-utynkih-zheludochkov-s-hrechkoi[9]`,
`solyanka[12]`, `kurytsa-v-slyvochnom-souse-s-hrybamy-s-makaronamy-yly-rysom[9]`,
`pitstsa[4]`, `mlyntsi[6]`, `syrnyky[3]` (plus `haryachi-buterbrody[0]`, whose
trailing `8 скибок` is not parsed at all; that one is allowed by SPEC's qty-null
rule and is listed under by-design).

**RC-2** — `data.rs:702` `("перець","papryka")` is applied per token by
`name::canonical`, so any Ukrainian token `перець` becomes `papryka`; `CATEGORIES`
then scores `papryka` (len 7, `veg`) above `sol` (len 3, grocery) in mixed lines.
`паприка` is absent from `UA_TO_PL` (`data.rs:665-801`), so it falls to `other`.
Server `best_category` (`api.rs:964-985`) returns early when whole-name category is
not `other`, so it does not rescue these rows.

**RC-3** — `OBLIQUE` (`name.rs:177-180`) includes single-character endings
`е`, `и`, `і`, `у`, `ю`; `strip_one` removes them whenever ≥4 chars remain and the
stem is not a doubled consonant. That is correct for genitive `часнику→часник`,
but wrong for nominative/plural/adjective forms (`куряче→куряч`, `вершкове→вершков`,
`сосиски→сосиск`, `огірки→огірк`, `сметану→сметан`). `api.rs:893` feeds this
straight into the generated shopping row `name`.

**RC-4** — `nutrition()` computes `total = known_weight + unknown_weight`. For an
unknown ingredient with a known unit/qty (test `Чарівний порошок 300 g`) weight is
Some(300) and enters `unknown_weight`, tripping `None` correctly. For an
unweighable ingredient (`qty None`, or unit `pack`/`pinch`/`to_taste`, or `pcs`
with no piece estimate) `grams()` is `None` and `unknown_weight += 0.0`, so the
share stays 0 and `enough` is true whenever any known gram exists.

**RC-5** — `MEASURES` contains Polish full words and canonical unit names but not
the Ukrainian abbreviations used by the notes (`ст.`/`ч.`). `normalize_name` splits
on `.`, drops `л` (in `MEASURES`) but keeps `ст` and `ч`.

**RC-6** — `UA_TO_PL` maps Ukrainian `крем`→`krem` and `сир`→`ser`; `longest` picks
the longer key `krem` regardless of word meaning. CATEGORIES' `krem` is the
household/personal-care cream row; the dairy `ser` row loses.

**RC-7** — `dice` returns `2·common/(len_a+len_b)`. Threshold is strict `>0.55`.
1 common token with lengths 1+2 → 0.667 (accept), 2+2 → 0.5 (reject), 2+3 → 0.4
(reject). Product-variant words (`kokosowe`, `gouda`, `filet`) are not penalized
beyond denominator dilution and no token weights or variant guard exists.

**RC-8** — In `aggregate`, `line.unknown` is tracked but the package branch only
checks `line.qty > 0.0`. A merged line whose `qty` came partly from a `None` need
still rounds to a package size/sets `packages`, while `note` remains `"qty unknown"`.

**RC-9** — `vault_or_skip!` expands to `match vault() { Some(v)=>v, None=>return }`.
The test appears "ok" with no assertion executed; another host running without the
vault sees identical green output.

## By-design / owner-gated (not counted as new bugs)

| Area | Evidence / doc | Why not a bug |
|---|---|---|
| No lemmatiser; note grammar kept; merge by literal normalized name (`сіль`/`солі`, `сметана`/`сметани`, `молоко`/`молока` stay separate; genitives miss categories/food table) | `README.md:110-118` known limits 1 & 4; `GOTCHAS.md:88-96`; `KNOWNISSUES.md` KI-7; `docs/questions-checklist` G26 left unticked | Explicit documented/owner-accepted limit. Observed in aggregate: 151/298 all-recipe lines category `other`, duplicate salt/milk lines. PLAN P1 (`docs/PLAN-android-1.2.md:43-55`) had asked for a parse-time lemmatiser and canonical merge; shipped code only added display `canonical_name` and README limit 4 records the outcome — note as scope/plan drift, not a new defect to fix without owner call. |
| `qty: null` when quantity text cannot be parsed (`raw` preserved) | `SPEC.md:101-102`, §9.2; `GOTCHAS.md:95-97` | Explicit contract. E.g. `Хліб — багет або тостовий, 8 скибок` → `qty=None, unit=to_taste, raw` preserved. (RC-1 covers dropped second ingredients and partial amounts, not this null rule.) |
| Same dish twice on one day doubles shopping ingredients; no dedup | `KNOWNISSUES.md` KI-6; `README.md:116-117` limit 3; `DECISIONS.md` D-1.2-plan | Owner decision ("no deduplication"); `aggregate` sums each supplied need. |
| Pantry semantics: `qty=None` excludes product even if unit differs; full need kept unless pantry qty ≥ need (no partial subtraction) | `crates/cooker-domain/src/lib.rs:30` doc, `:149-155`; `crates/cooker-domain/src/lib.rs:26-33` | Documented simple model; `PantryItem` doc says `None` still excludes the product. |
| Package rounding: smallest pack that fits, else `ceil(qty/biggest)` whole biggest packs; no combination optimization; only when package unit == base unit and qty>0 | `crates/cooker-domain/src/lib.rs:157-171`, `:129-135`; `data.rs:462-503` | Commented rule; tests assert it. E.g. 350 g cheese → 2×300 g (600 g), not 300+150. |
| `tbsp→15 ml`, `tsp→5 ml`, `kg→g`, `l→ml`; spoons for dry goods become ml, no density conversion | `crates/cooker-domain/src/lib.rs:173-182` | Stated base-unit rule; no density data in scope. |
| Nutrition is approximate (ml≈g, `≈` display, `unknown[]`, water counts toward `known_weight` at 0 kcal) | `crates/cooker-domain/src/nutrition.rs:1-9`, `:18`, `:37-39`; `SPEC.md` §9.3 | Documented approximation; only the unweighable-weight hole (RC-4) violates the stated "mostly unknown → None" rule. |
| Reconcile is heuristic + manual fix in UI | `SPEC.md:42`, `web`/Android manual fix; `crates/cooker-domain/src/lib.rs:189-191` | Threshold/token overlap is a heuristic by design; RC-7 documents concrete mis-scores, manual correction exists. |
| No prices, PLN only, no overspend | `README.md:119`; `DECISIONS.md` H28b/H29b/H30a | Not modelled. |
| Owner-gated open items (invite format, TG transport, photo cap, conflict UI, G26) | `DECISIONS.md:21-29`; `docs/QUESTIONS-CHECKLIST.md:173-180` | Need owner call; untouched. |
| Dictionary coverage gaps (`кріп`, `петрушка`, `зелень`, `базилік`, `паприка`, many genitives → `other`) | `README.md:112-113`; `GOTCHAS.md:88-92` | Part of documented no-lemmatiser/per-word category limit. Reported separately only where a mapping is actively wrong (RC-2, RC-6). |

## Suspected (not triggered by current vault data)

- **S-1 (S3)** `parse_servings` only recognises multiplication sign `×`
  (`crates/cooker-core/src/lib.rs:582-591`, `:585`). Synthetic `"2 особи x 2 дні"`
  (Latin `x`) or Cyrillic `х` returns `2.0` instead of `4.0`. All 46 current notes
  use U+00D7 (DB servings 4.0 / 2.0 as expected), so not triggered today.
- **S-2 (S3)** `parse_note` section matching is hard-coded to Ukrainian prefixes
  `інгредієнти`, `приготування`, `бюджетні`, `як подавати`
  (`crates/cooker-core/src/lib.rs:265-285`). A note with Russian headings
  (`## Ингредиенты`, `## Приготовление`) would yield zero ingredients/tips and no
  ingredient warning (only "no preparation steps" if steps empty). Current 46
  notes all have Ukrainian headings (every recipe has ≥8 ingredients in DB), so
  not triggered today.
- **S-3 (S3)** `split_sep` only accepts en/em dashes (`crates/cooker-core/src/lib.rs:392-400`)
  and `parse_amount` only lower-case `"по "` (`:412`). Synthetic `"Спагеті - 200 г"`
  becomes `qty=None, to_taste`; `"Перець — По 1/2 ч. л."` loses quantity. Vault
  uses `—` and lower-case `по`; not triggered today.

## Re-verification of `D:/Ai/reports/bugs-godziny-kazanok-2026-12-16.md` (core/domain rows)

| Audit claim | Re-check |
|---|---|
| "Cooker-core 14/14, cooker-domain 5+19/19" | Reproduced exact counts in Docker (`cooker-core` 14 passed; `cooker-domain` 5 unit + 19 integration passed). Caveat: 7 of the 14 core tests self-skip without the vault (RC-9), so "14/14" does not mean vault parsing was exercised. |
| "55 of 540 ingredient lines carry no number" | Current `data/cooker.db` has 46 recipes / 540 ingredient rows and **54** rows with `qty IS NULL`, not 55. One-row drift; either DB refresh time or audit miscount — not a code bug. |
| "Zero TODO/FIXME/XXX/todo!()/unimplemented!()" | Confirmed empty in `crates/cooker-core/src`, `crates/cooker-domain/src`, `crates/cooker-domain/tests`. |
| Vulnerability/format claims (K-V1, K-V2, server sync, auth, OCR, Android) | Out of this scope; not re-run. K-V1 lives in `crates/cooker-server`, untouched here. |

## Out-of-scope observations for other scouts (not RC findings)

- `crates/cooker-core` and `crates/cooker-domain` contain **no date/timezone logic**
  (no `chrono`/clock/SystemTime); dates live in the server DB/API.
- `crates/cooker-server/src/api.rs:827-876` (`shopping_generate`) reads
  `plan.slugs` but ignores the `plan.portions` column; recipe ingredients are summed
  at batch quantity with no plan/recipe portion scaling. Flag for server scout
  (portion semantics also noted in `docs/propositions.md` F3/Q3).
- `README.md:116-117` known limit 3 still says "Plan model is one dish per day"
  though 1.2 is multi-dish; doc staleness already tracked in KI-4.

## Reproduction commands (Docker, read-only source mount)

```bash
# domain tests
docker run --rm \
  -v "D:/Ai/projects/cooker/crates/cooker-domain:/src:ro" \
  -v scout-rust-core-target:/target -e CARGO_TARGET_DIR=/target \
  -e PATH=/usr/local/cargo/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin \
  -w /src rust:1.99-bookworm cargo test --offline

# core tests (needs host cargo registry for serde; copy source to work volume first)
docker run --rm \
  -v "C:/Users/Admin/.cargo/registry:/usr/local/cargo/registry:ro" \
  -v scout-core-work:/work \
  -e PATH=/usr/local/cargo/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin \
  -w /work rust:1.99-bookworm cargo test --offline
```

Probe binaries (`probe`, `coreprobe`) were created only inside the disposable
Docker work volumes; no project file was modified.
