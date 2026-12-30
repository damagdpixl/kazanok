# Fix report — lane ocr-web (kazanok-bughunt-1230)

Scope written: `ocr/pipeline.py`, `ocr/server.py`, `ocr/tests/test_regressions.py`,
`ocr/tests/test_web_static.py`, `web/index.html`, this report. No git operations, no deps added.

## VERIFY

Command: `cd /d/Ai/projects/cooker/ocr && ./.venv/Scripts/python.exe -m pytest tests -q`

- After fixes: **40 passed in 10.65s** (baseline was 13 passed; +27 new regression tests).
- Old-code check (same two new test files run against `git show HEAD:` copies of
  `ocr/pipeline.py`, `ocr/server.py`, `web/index.html` in a temp dir, removed afterwards):
  **22 failed, 5 passed**. The 5 old-passing are controls (no-space amounts, valid e-paragon
  confidence, existing image multipart, text/plain rejection, devKey local capture). Every
  T-item's regression test failed on the old code.

## Per-T items

| T | Status | Change | Test | Old-code evidence |
|---|---|---|---|---|
| T-022 | fixed | `MONEY` and `TOTAL_EXACT` accept space/NBSP thousands groups (`1 234,56`); `_money`/`_money_loose` strip spaces/NBSP. | `test_regressions.py::test_t022_total_with_space_thousands`, `::test_t022_item_with_space_thousands` (`SUMA PLN 1 234,56`, `TOTAL 1 234,56`, NBSP, `ROWER GORSKI 1 234,56` → name `ROWER GORSKI`, price 1234.56; no-space controls). | 2 failed on old code (234.56 / None / name `ROWER GORSKI 1`). |
| T-023 | fixed | `SKIP` split into whole-word/phrase tokens (`_SKIP_RE` on non-alphanumeric boundaries) + `SKIP_PREFIX` (`DATA `, `STORE `, `ZAPLAT`, `FISKAL`, `PROMOC`); `parse_items` uses both. | `::test_t023_kartacze_is_not_karta`, `::test_t023_real_skip_lines_still_skipped` (`KARTACZE` parses; `KARTA 50,00`, `SUMA PLN 10,00`, `ZAPLATA`, `NIP:` still skipped). | `KARTACZE` failed (0 items) on old code; skip-line control passed. |
| T-024 | fixed | `uploadReceipt` adds `catch (e)` before `finally`: removes `is-ok`, adds `is-fail`, toasts `Не вдалося розпізнати чек`. | `test_web_static.py::test_t024_upload_receipt_catches_failure`. | failed on old code (no catch). |
| T-025 | fixed | All 8 listed mutation handlers wrapped in try/catch(/finally), re-enable disabled controls/restore labels, error toast; shopping add form clears input only after success; receipt delete resets armed state/label on failure; `MOTION.tap` cleared on failure. | `test_web_static.py::test_t025_{add_to_shopping,picker_add,shopping_check,pantry_toggle,generate,add_form_keeps_input_on_failure,save_receipt,delete_receipt}_recovers`. | 8 failed on old code (no catch / premature clear). |
| T-052 | fixed | `render()` load catch renders `emptyState('⚠️','Не вдалося завантажити',…,'Спробувати ще', retry)` instead of rethrowing; retry resets `state.loaded` and re-renders. Removes skeleton. | `test_web_static.py::test_t052_load_failure_renders_error_and_retry`. | failed on old code (`throw e` present). |
| T-053 | fixed | e-paragon `raw_text` parenthesised: header + item lines always kept, `TOTAL` line only when total is not None. | `test_regressions.py::test_t053_eparagon_raw_text_without_total`. | failed on old code (`raw_text == ""`). |
| T-054 | fixed | `_grosze` returns `None` on missing/None; line/discount `_line` fall back to 0.0 via `or 0.0`; `sumInCurrency` total only set from a present numeric field (`totalWithPacks` then `fiscalTotal`); e-paragon confidence `0.0` no items / `0.45` no total / `1.0` items+total. | `::test_t054_eparagon_missing_total_is_none`, `::test_t054_empty_eparagon_does_not_claim_certainty`, `::test_t054_valid_eparagon_keeps_confidence`. | 2 failed on old code (`total 0.0`, confidence 1.0); valid-fixture control passed. |
| T-055 | fixed | `_html_text` uses `html.unescape` after tag stripping (NBSP normalised to space). | `::test_t055_html_entities_bar_amp`. | failed on old code (`&amp;` leaked). |
| T-056 | fixed | `parse_time` iterates `HH:MM:SS` matches and validates hour<24, minute<60, second<60; falls back to existing `HH:MM` regex. | `::test_t056_parse_time_rejects_invalid_fields` (`12:99:99` → None; `18:23:53` → 18:23; `12:34:56` → 12:34; `14:32` → 14:32). | failed on old code (`12:99`). |
| T-057 | fixed | `server._source` multipart accepts `application/pdf` and `application/json` parts as well as `image/*`; unsupported parts still rejected. | `::test_t057_multipart_pdf_and_json_parts`, `::test_t057_multipart_image_unchanged`, `::test_t057_multipart_unsupported_part_rejected`. | PDF/JSON test failed on old code (`no image part`); controls passed. |
| T-058 | fixed | `ensureAuth` captures `devKey`, strips `key` from URL via `history.replaceState` before the `/api/auth/dev` fetch; removed success-only strip. | `test_web_static.py::test_t058_dev_key_stripped_before_fetch`, `::test_t058_dev_key_kept_in_local_variable`. | ordering test failed on old code (replaceState after fetch). |
| T-060 | fixed | `server.Handler` rejects `Content-Length < 0` with 400 before reading; class `timeout = TIMEOUT + 10` so a stalled client cannot pin a handler thread. | `test_regressions.py::test_t060_negative_content_length_returns_400` (raw socket sends `Content-Length: -1` + body, then SHUT_WR). | failed on old code (read body → 422, not 400). |
| T-061 | fixed | `_html_text` joins list/tuple `headerTextLines` with spaces (None → ""). | `::test_t061_header_text_lines_list`. | failed on old code (`TypeError`). |
| T-059 | **not changed** | `ocr/README.md` is outside this lane's write SCOPE, so it was not edited. | none (doc-only). | n/a |

### T-059 exact README edits still needed (for parent / a scope that includes `ocr/README.md`)

- Line 43 contract example: `"nip":"5261044867"` (digits only, no dashes).
- Line 55: timeout `120 s` (not 10 s).
- Line 72: NIP returns digits only; time prefers valid `HH:MM:SS` → `HH:MM`, else `HH:MM`.
- Line 75: total/item parsing now really handles space/NBSP thousands too (matches T-022).
- Lines 89: timeout text (`10 s`) → `120 s`.
- Lines 108-119: replace stale 7-test transcript with current suite output (40 passed after this lane).

## Files changed

- `ocr/pipeline.py` — MONEY/TOTAL_EXACT space thousands, SKIP whole-word/prefix split, parse_time validation, e-paragon `_grosze`/`_html_text`/total/confidence/raw_text.
- `ocr/server.py` — multipart PDF/JSON, negative Content-Length 400, handler socket timeout.
- `ocr/tests/test_regressions.py` (new) — OCR pipeline/server regression tests.
- `ocr/tests/test_web_static.py` (new) — structural regression checks for `web/index.html`
  (run standalone: `ocr/.venv/Scripts/python.exe -m pytest ocr/tests/test_web_static.py -q`).
- `web/index.html` — T-024, T-025, T-052, T-058.
- `docs/audit-2026-12-30/fix-ocr-web.md` — this report.

## Open / caveats

- T-059 (README drift) not applied because of the write SCOPE; exact edits listed above.
- Web tests are static structural checks (no jsdom/browser in repo); no browser runtime exercised.
- `ocr/README.md` still says 7 tests / 10 s timeout until T-059 is applied.
- No background jobs left running; temp old-code check dir removed.
