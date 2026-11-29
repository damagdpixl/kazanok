# Receipt inputs: photo, e-paragon JSON, fiscal PDF

Date: 2026-11-29. Owner report: «ocr just added all to бакалія and just ser to молочні … can we add
option to add .json fiscal and .pdf fiscal paragons».

## What was wrong

1. **Categories were a 6-slot table.** `labels::ua_category` mapped dairy/meat/fish/veg/fruit/bakery
   and sent *everything else* — drinks, sweets, snacks, sauces, frozen, hygiene — to «Бакалія». So a
   Biedronka bill legitimately showed cola and crisps under 6 groats and cheese under dairy.
2. **The parser had no Polish discount line.** It only knew the English `DISCOUNT`, so `Opust -3,30`
   became a product row and the gross price was kept instead of the net one.
3. **The fiscal PDF has no text layer.** `pdftotext` returns 0 characters: the receipt text is drawn
   as vector paths and the only embedded image is the Biedronka logo strip. OCR of that image gives
   «Codziennie niskie ceny Biedronka» and nothing else.
4. **`parse_time` read `23:53` instead of `18:23`** — the printed stamp is `28/11/202618:23:53`, the
   date digits glue to the clock and `\b` blocks the `18` boundary.

## What changed

| Layer | Change |
|---|---|
| `crates/cooker-server/src/labels.rs` | 16 categories with emoji (`🥬 Овочі … 📦 Інше`), `ua_category` maps every parser key, `canonical_ua` matches with and without the emoji, two unit tests |
| `web/index.html` | `CATS` comes from `bootstrap.categories` (Rust list is the only source), file input accepts `image/*,.pdf,.json`, upload card renamed «Додати чек» |
| `ocr/pipeline.py` | `analyze()` sniffs the input: `%PDF` → PDF, `{`/`[` → e-paragon, else photo. `analyze_eparagon` reads `sellLine`/`discountLine`/`pack`/`sumInCurrency` (grosze → zł), `analyze_pdf` uses the text layer or rasterises the page at 2×`MAX_SIDE` with pypdfium2 |
| `ocr/pipeline.py` | Polish discounts (`OPUST`/`RABAT`, already-known `DISCOUNT`), SKIP list for `OPUSTY`, `UDZIELONO`, `W PROMOCJI`, `DO ZAPLATY`, `NUMER`, `DATA`; `KIET` stem; snacks/sauces/sweets tested before vegetables (`ChipsyPaprykowe` contains `PAPRYK`) |
| `crates/cooker-server/src/receipts.rs` | the upload keeps its real extension (`.jpg`/`.pdf`/`.json`) instead of always `.jpg` |
| `infra/*` | `vault_pull.sh`/`vault_push.sh` and the `cooker-vault-pull` scheduled task removed — see «Vault» below |

## Verified on the owner's Biedronka receipt

Both inputs produce the same ten rows and the printed total:

| Input | engine | items | sum | total | date/time |
|---|---|---|---|---|---|
| `2611287673163030.json` | `eparagon` | 10 | 128.23 | 128.23 | 2026-11-28 18:23 |
| `2611287673163030-fiscal (1).pdf` | `pdf-render` | 10 | 128.23 | 128.23 | 2026-11-28 18:23 |
| photo of the same bill (rendered page) | `ocr` | 10 | 128.23 | 128.23 | 2026-11-28 18:23 |

Categories: crisps → `snacks`, cola → `drinks`, chocolate → `sweets`, ranch → `sauces`, toast →
`bakery`, krakowska → `meat`, gouda → `dairy`, plastic-bag deposit → `other`.

## Vault

Owner decision 2026-11-29: the database is the only store. `/api/shopping/sync`, the note merge in
`vault.rs`, both sync scripts and the Windows scheduled task are removed; `/api/refresh` stays as the
one-shot note import.

## Unit price, not line total

Every reader in the app multiplies `price * qty` (`receipts.rs`, the stats screen, the item editor),
so a `4 x 19,98` line made the category totals double count. The parser now divides the line value
once: `price` is the unit price, `qty` stays as printed, a weighed line (`2,24 kg`) keeps `qty 1` and
the line value, and the unit price keeps 3 decimals because `19,98 / 4 = 4,995` rounds the bill up by
2 gr at two decimals. `price * qty` equals the printed total on the photo, JSON and PDF paths.

## Tests

`cargo test --workspace` — 10 suites ok. `pytest ocr/tests` — 12 passed, including the new
`test_eparagon_json_imports_exact_numbers`, `test_eparagon_rows_land_in_their_real_categories` and
`test_pdf_without_a_text_layer_is_rasterised_and_ocrd`.

## Limits

* The e-paragon JSON is the only lossless input; a photo still depends on the print quality.
* Unknown product names (OCR noise like `Ku fasz kasz grzkg`) land in «Інше» — the parser has no
  dictionary of Polish products beyond the stems listed in `CATEGORIES`.
* A PDF with neither a text layer nor a renderable page raises; the upload then keeps the file and
  asks for a manual entry.
