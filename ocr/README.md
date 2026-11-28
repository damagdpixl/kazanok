# OCR sidecar

Local, free receipt reader for the cooker project: Polish fiscal receipt QR first, PP-OCR text
recognition as fallback, deterministic field parser on top. No framework, no cloud, no runtime downloads.

```
POST http://127.0.0.1:8801/ocr     {"image_path": "..."} | multipart/form-data | raw image bytes
GET  http://127.0.0.1:8801/health  -> {"ok": true, "ocr": "rapidocr", "qr": "zxing"}
```

## Python and install (Windows, this host)

Python 3.14 is the only interpreter installed here (`py -0` lists 3.14 only; there is no 3.12), and every
wheel exists for it — `zxing-cpp` is cp312-abi3, `onnxruntime` ships cp314, `opencv-python` is cp37-abi3.
Verified interpreter: **3.14.10** at `C:\Users\Admin\AppData\Local\Programs\Python\Python314`.

```bash
cd ocr
py -3.14 -m venv .venv
./.venv/Scripts/python.exe -m pip install -r requirements.txt
```

`rapidocr-onnxruntime` **bundles its ONNX models inside the wheel** (det 2.4 MB, cls 0.6 MB, rec 11 MB,
~14 MB total) — the 100 MB in the plan was the PaddleOCR ecosystem, not this package. Nothing is
downloaded at runtime, nothing phones home: install once, then the sidecar works offline forever.
The `.venv` is ~310 MB on disk (onnxruntime + numpy + opencv).

## Run

```bash
./.venv/Scripts/python.exe server.py            # 127.0.0.1:8801
OCR_PORT=8802 ./.venv/Scripts/python.exe server.py
```

Docker (for infra/B6): `rapidocr-onnxruntime` depends on `opencv-python`, which needs `libGL.so.1` on
slim images — add `apt-get install -y libgl1 libglib2.0-0`, or install
`opencv-python-headless` in place of `opencv-python` (same `cv2` API; installing both into one venv
corrupts the shared `cv2` directory, so pick one). Only verified on Windows here.

## Response contract (SPEC §4.2)

```json
{"ok":true,"store":"BIEDRONKA","nip":"526-104-48-67","date":"2026-11-28","time":"14:32",
 "total":87.43,"qr_raw":null,"engine":"ocr","confidence":0.81,
 "items":[{"name":"MLEKO 2% 1L","qty":1.0,"unit":"pcs","price":3.29,"category":"dairy"}],
 "raw_text":"..."}
```

| Situation | HTTP | Body |
|---|---|---|
| success | 200 | `ok:true` + fields (`null` when not found — never invented) |
| missing `image_path` / bad JSON / no image part / empty body | 400 | `{"ok":false,"error":"..."}` |
| body over 8 MB | 413 | `{"ok":false,"error":"..."}` |
| unreadable image, missing file, OCR failure | 422 | `{"ok":false,"error":"Type: message"}` |
| OCR took longer than 10 s | 504 | `{"ok":false,"error":"ocr timeout"}` |
| unknown path | 404 | `{"ok":false,"error":"not found"}` |

`engine`: `qr` (QR decoded, no text), `ocr` (text only), `both`, `none`.
`confidence`: mean per-line OCR score, **+0.15 when the QR decoded** (capped at 1.0), **halved when no
`total` was found** → the caller's `< 0.5` manual-entry rule fires on receipts we could not read.
`qr_raw` keeps the raw payload verbatim. A Polish fiscal QR is a URL/compact sum, so it is *not*
interpreted into items — items always come from OCR or manual entry.

Status codes are informative; the JSON body is authoritative (`ok:false` + `error`).

## Parsing rules

- **Rows**: PP-OCR returns one box per text fragment, so fragments are grouped by y-centre (tolerance
  0.7 × line height) and joined left→right — `SUMA` + `PLN` + `87,43` becomes one line.
- **Store**: header keywords, diacritics-insensitive: BIEDRONKA, LIDL, KAUFLAUF→KAUFLAND, AUCHAN,
  CARREFOUR, ŻABKA, ROSS-→ROSSMANN, NETTO, DINO, STOKROTKA, GROSZEK, DELIKATESY.
- **NIP**: `NIP[: ]*([0-9-]{10,13})`, dashes kept (`526-104-48-67`).
- **Date**: `yyyy-mm-dd` or `dd-mm-yyyy` / `dd.mm.yyyy` / `dd/mm/yyyy`, validated with `datetime.date`.
  **Time**: first `HH:MM`.
- **Total**: largest amount on any line containing `SUMA`, `DO ZAPŁATY` or `RAZEM` (spaces/comma handled).
- **Items**: money = the last `d,dd` token on the line; unit-price column and `N x` quantity are stripped
  from the name; lines with SUMA/PTU/NIP/KASA/ROZLICZENIE/ZAPŁATA/GOTÓWKA/KARTA/VAT/RABAT/… are skipped;
  names need ≥ 3 letters. `qty` = 1, `unit` = "pcs" when the receipt has no explicit quantity.
- **Category** (built-in PL keyword dictionary, first match wins): `alcohol`, `hygiene`, `household`,
  `frozen`, `dairy`, `fish`, `meat`, `bakery`, `vegetables`, `fruit`, `sweets`, `snacks`, `drinks`,
  else `other`. Map to cooker-domain's vocabulary on the Rust side if B2 picks different names.

## Limits (known, on purpose)

- PP-OCR's dictionary is Chinese+Latin: Polish diacritics usually come back as plain letters
  (`ŻÓŁĆ` → `ZOLC`), which is why every keyword match is diacritics-insensitive. Item names may lose
  diacritics.
- One OCR model instance, serialised behind a lock (ONNX is CPU-bound): concurrent calls queue and can
  hit the 10 s timeout under load. Move OCR into a process pool only if that ever matters.
- Receipt lines whose price sits in a *different* column and vertically offset by more than half a line
  (rare damaged print) end up as separate rows; they are dropped rather than mis-priced.
- No image pre-processing (deskew, contrast, crop). Photos of crumpled receipts may score below 0.5 —
  that is the manual-entry path, by design.
- QR payload is stored, not parsed (see above). No QR → OCR only, no failure.
- Verified against the synthetic fixture only; real-photo accuracy is unmeasured.

## Tests (no network)

```bash
./.venv/Scripts/python.exe -m pytest tests -v
```

They build `tests/fixtures/receipt_synthetic.png` (BIEDRONKA header, NIP, `28-11-2026`, four item lines,
`SUMA PLN 87,43`) and `receipt_qr.png` (same receipt + zxing-generated QR), run the real zxing/ONNX
pipelines on them, and exercise the HTTP server on an ephemeral port: `/health`, raw-bytes POST,
`image_path` POST, garbage image → 422 + server still alive.

Last run on this host (Python 3.14.10, from the repo root):

```
platform win32 -- Python 3.14.10, pytest-9.2.0, pluggy-1.7.0
ocr/tests/test_ocr.py::test_health PASSED                                [ 14%]
ocr/tests/test_ocr.py::test_synthetic_receipt PASSED                     [ 28%]
ocr/tests/test_ocr.py::test_qr_bearing_image PASSED                      [ 42%]
ocr/tests/test_ocr.py::test_qr_only_image_does_not_invent_items PASSED   [ 57%]
ocr/tests/test_ocr.py::test_http_raw_bytes PASSED                        [ 71%]
ocr/tests/test_ocr.py::test_http_image_path PASSED                       [ 85%]
ocr/tests/test_ocr.py::test_unreadable_image_does_not_crash PASSED       [100%]
7 passed in 6.68s
```
