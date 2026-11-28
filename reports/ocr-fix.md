# OCR fix (2026-11-28)

## Why nothing worked

`ocr/server.py` had `TIMEOUT = 10.0` and the sidecar is CPU-only. A real phone photo of a Biedronka
receipt (1080×5764) needs **31–54 s** on the t630: 2400 px → 54 s, 1600 px → 31 s.
Every upload died with `{"ok": false, "error": "ocr timeout"}`, the server stored the photo with
`engine: "manual"` and an empty item list, and the UI showed a receipt with no items.

A second trap hid the retry: `POST /api/receipts` de-duplicates by the SHA-256 of the photo, so
re-uploading the same picture returns the *old, empty* receipt instantly — it looks like OCR ran
and failed again in one second.

## What changed

| File | Change |
|---|---|
| `ocr/pipeline.py` | `MAX_SIDE` (default 1600, env `OCR_MAX_SIDE`); images are downscaled before OCR |
| `ocr/server.py` | `TIMEOUT` from `OCR_TIMEOUT`, default **120 s** |
| `crates/cooker-server/src/receipts.rs` | OCR client timeout 30 s → **180 s** |
| `docker-compose*.yml` | `OCR_TIMEOUT=120`, `OCR_MAX_SIDE=1600`, `OMP_NUM_THREADS=4` for the sidecar |

Threads made no difference (31.3 s at default, 31.6 s at 4 threads) — the cost is one recognition
pass per text box (66 boxes), not tensor math.

## Parser: block reader instead of "last number on the line"

A Polish receipt is a block: `NAME 1.0 x 4,95 4,95C`, then `Discount -1,65`, then the net `3.3C`.
The old parser took the last money token as the price, which gave **134.87** on a bill printed as
**128.23**, invented items (`TAXED SALE`, `TOTAL`), lost the store and the total.

Now: discounts attach to the product above, the bare net line becomes the price, `TAXED SALE`/`PTU`/
`TOTAL`/`Saved!`/bank lines are skipped, `TOTAL 128,23` is read exactly, NIP is normalised to 10
digits, and Biedronka is recognised from `JERONIMO MARTINS` / NIP `7791011327`.

Regression fixture: `ocr/tests/fixtures/biedronka_2026-11-28.json` (raw OCR text kept once, 66 lines)
asserts 17 items, total 128.23, sum == total. `pytest ocr/tests` → **8 passed**.

## Verified end-to-end on the homelab

```
POST /api/receipts  (505 KB photo)  ->  27 s
engine: ocr | store: BIEDRONKA | date: 2026-11-28 | total: 128.23 | items: 17 | sum: 128.23
```

## Known limits

- 27–35 s per receipt on this CPU: the app shows «Розпізнаю чек…» for the whole wait.
- Categories come from the Polish keyword list; OCR-mangled names (`Ku fasz kasz grzkg`) land in
  «Інше» and need a manual fix in the receipt editor.
- If OCR fails, the photo is kept with `engine: manual` and the error string; the UI does not show
  that error yet (the receipt just opens empty).
- Same photo twice = same receipt (by design); to re-run OCR after a fix, delete the receipt first.
