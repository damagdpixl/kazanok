"""Polish fiscal-receipt reader: QR first, OCR fallback, deterministic field parser.

Everything runs locally: zxing-cpp decodes the QR, rapidocr-onnxruntime ships its
ONNX models inside the wheel, so no network call happens at runtime.
"""

import html as _html
import io
import json
import os
import re
import threading
import unicodedata
from pathlib import Path

from PIL import Image, ImageOps

try:
    import zxingcpp
except ImportError:  # keeps /health honest instead of crashing the process
    zxingcpp = None

try:
    from rapidocr_onnxruntime import RapidOCR
except ImportError:
    RapidOCR = None

MAX_BYTES = 8 * 1024 * 1024
# A phone photo of a receipt is 1080×5000+; the OCR only needs enough pixels to read print.
# Measured on the homelab (2-core-class CPU): 2400 px = 54 s, 1600 px = 31 s for the same receipt.
MAX_SIDE = int(os.environ.get("OCR_MAX_SIDE", "1600"))
# Polish amounts >= 1000 zł print with a space (or NBSP) thousands separator: `1 234,56`.
MONEY = re.compile(r"\d{1,3}(?:[ \u00a0]\d{3})+[.,]\d{2}(?!\d)|\d{1,5}[.,]\d{2}(?!\d)")
_engine = None
_engine_lock = threading.Lock()


def engines():
    return {"ocr": "rapidocr" if RapidOCR else "none", "qr": "zxing" if zxingcpp else "none"}


# --- image in ---------------------------------------------------------------

def load_image(src):
    """Path or raw bytes -> EXIF-upright RGB image. Raises on anything unreadable."""
    if isinstance(src, Image.Image):
        return src.convert("RGB")
    if isinstance(src, (bytes, bytearray)):
        if len(src) > MAX_BYTES:
            raise ValueError("image over 8 MB")
        im = Image.open(io.BytesIO(src))
    else:
        p = Path(src)
        if not p.is_file():
            raise ValueError("image_path not found")
        if p.stat().st_size > MAX_BYTES:
            raise ValueError("image over 8 MB")
        im = Image.open(p)
    im.load()
    im = ImageOps.exif_transpose(im).convert("RGB")
    if max(im.size) > MAX_SIDE:
        im.thumbnail((MAX_SIDE, MAX_SIDE), Image.LANCZOS)
    return im


# --- QR ---------------------------------------------------------------------

def decode_qr(img):
    if zxingcpp is None:
        return None
    try:
        found = zxingcpp.read_barcodes(img, formats=zxingcpp.BarcodeFormat.QRCode)
    except Exception:
        return None
    return found[0].text if found else None


# --- OCR --------------------------------------------------------------------

def _ocr(img):
    """One shared model instance; ONNX session calls are serialised."""
    global _engine
    import numpy as np

    with _engine_lock:
        if _engine is None:
            _engine = RapidOCR()
        result, _ = _engine(np.asarray(img)[:, :, ::-1])  # PIL is RGB, rapidocr wants BGR
    return result or []


def _rows(result):
    """RapidOCR returns one box per text fragment; a receipt line may be 2-3 of them."""
    # shortcut: fixed 0.7×line-height band, upgrade to column clustering if skewed photo rows merge
    frags = sorted(
        (sum(p[1] for p in box) / 4, max(p[1] for p in box) - min(p[1] for p in box), box[0][0], txt, float(score))
        for box, txt, score in result
    )
    rows = []
    for yc, h, x, txt, score in frags:
        if rows and abs(yc - rows[-1]["y"]) < max(h, rows[-1]["h"]) * 0.7:
            r = rows[-1]
            r["parts"].append((x, txt))
            r["score"] = min(r["score"], score)
        else:
            rows.append({"y": yc, "h": h, "parts": [(x, txt)], "score": score})
    return [(" ".join(t for _, t in sorted(r["parts"])), r["score"]) for r in rows]


def run_ocr(img):
    if RapidOCR is None:
        return []
    return _rows(_ocr(img))


# --- dish photo --------------------------------------------------------------

PHOTO_SIZE = (640, 480)
PHOTO_QUALITY = 78


def normalize_photo(src):
    """Any phone photo -> 640×480 WebP (centre-cropped, quality 78): ~25-40 KB per dish card."""
    im = load_image(src)
    tw, th = PHOTO_SIZE
    ratio = max(tw / im.width, th / im.height)
    im = im.resize((max(tw, round(im.width * ratio)), max(th, round(im.height * ratio))), Image.LANCZOS)
    left = (im.width - tw) // 2
    top = (im.height - th) // 2
    im = im.crop((left, top, left + tw, top + th))
    out = io.BytesIO()
    im.save(out, "WEBP", quality=PHOTO_QUALITY, method=6)
    return out.getvalue()


# --- parsing ----------------------------------------------------------------

_DIA = str.maketrans("ŁłŃńÓóŚśŹźŻżĆćĘęĄą", "LlNnOoSsZzZzCcEeAa")


def norm(s):
    """Uppercase, diacritics stripped: OCR and keyword matching agree on 'ZAPŁATY'/'ZAPLATY'."""
    return unicodedata.normalize("NFKD", s.translate(_DIA)).encode("ascii", "ignore").decode().upper()


def _money(tok):
    return float(tok.replace(",", ".").replace(" ", "").replace("\u00a0", ""))


# Whole tokens/phrases: matched on non-alphanumeric boundaries so `KARTACZE` is not `KARTA`.
SKIP = ("SUMA", "PTU", "NIP", "KASA", "ROZLICZENIE", "RESZTA", "GOTOWKA", "KARTA",
        "PODATEK", "PARAGON", "SPRZEDAZ", "DZIEKUJE", "VAT", "RABAT", "PODSUMOWANIE", "BILANS",
        "OPUSTY", "UDZIELONO", "W TYM", "NUMER", "CENA", "WARTOSC", "NAZWA",
        "NON-FISCAL", "TAXED SALE", "TOTAL", "SAVED", "YOUR SAVINGS", "CHANGE", "TRANSACTION",
        "CASH REGISTER", "THANK YOU", "UL.", "JERONIMO")
# Tokens designed as prefix/stem matches (`DATA 28/11...`, `STORE 123`, `ZAPŁATA`, `FISKALNY`).
SKIP_PREFIX = ("DATA ", "STORE ", "ZAPLAT", "FISKAL", "PROMOC")
_SKIP_RE = re.compile(r"(?<![A-Z0-9])(?:" + "|".join(re.escape(k) for k in SKIP) + r")(?![A-Z0-9])")

# A discount line belongs to the product above it; the bare number below it is the net price.
DISC_LINE = re.compile(r"^(?:DISCOUNT|OPUST|RABAT)\s*-?\s*(\d{1,3}[.,]\s?\d{1,2})")
NET_LINE = re.compile(r"^(\d{1,4}[.,]\d{1,2})\s*[A-F]?$")
TAX_LETTER = re.compile(r"(\d[.,]\d{2})[0-9]$")   # OCR turns the tax letter into a digit: 6,498 -> 6,49
QTY_X = re.compile(r"(\d{1,4}(?:[.,]\d{1,3})?)\s*[x×*]")


def _money_loose(tok):
    return float(tok.replace(",", ".").replace(" ", "").replace("\u00a0", ""))


def _unit_and_qty(qty, line_total):
    """The app multiplies price by qty, so a weighed line (2.24 kg) keeps the line value and qty 1.

    Rounding a unit price to grosze drifts the bill by a cent or two; integer quantities are exact.
    """
    q = qty or 1
    if abs(q - round(q)) > 0.01:
        return 1.0, round(line_total, 2)
    # 3 decimals: 19,98 / 4 = 4,995 and rounding that to grosze overshoots the bill by 2 gr
    return q, round(line_total / q, 3)


def _flush(pending, items):
    if not pending:
        return
    total = pending.get("net")
    if total is None:
        total = pending["price"] - pending["disc"] if pending.get("disc") else pending["price"]
    name = pending["name"]
    # The app stores the unit price everywhere and multiplies by qty (receipts.rs, stats, editing),
    # so a line total has to be divided once, here, instead of at every reader.
    qty, unit = _unit_and_qty(pending["qty"], total)
    if sum(c.isalpha() for c in name) >= 3 and 0 < total < 10000:
        items.append({"name": name, "qty": qty, "unit": "pcs",
                      "price": unit, "category": categorize(name),
                      # 1.2 P3: per-line OCR confidence, so the review screen can flag weak rows
                      "confidence": round(float(pending.get("score", 1.0)), 2)})


def parse_items(lines):
    """A receipt line is a block: `NAME 1.0 x 4,95 4,95C`, then `Discount -1,65`, then the net `3.3C`.

    Measured on a real Biedronka receipt: taking the last money token as the price overstates the
    bill (134.87 vs the printed 128.23); the block reader lands on 128.23 with the 17 real lines.
    """
    items = []
    pending = None
    for entry in lines:
        raw, score = entry if isinstance(entry, tuple) else (entry, 1.0)
        line = TAX_LETTER.sub(r"\1", raw.strip())
        up = norm(line)
        if not up:
            continue
        disc = DISC_LINE.match(up)
        if disc:
            if pending:
                pending["disc"] = _money_loose(disc.group(1))
            continue
        net = NET_LINE.match(up)
        if net and pending:
            pending["net"] = _money_loose(net.group(1))
            _flush(pending, items)
            pending = None
            continue
        if any(k in up for k in SKIP_PREFIX) or _SKIP_RE.search(up):
            continue
        hits = list(MONEY.finditer(line))
        if not hits:
            continue
        price = _money(hits[-1].group())
        head = line[: hits[-1].start()].strip()
        earlier = list(MONEY.finditer(head))
        if earlier:  # 'NAME 1 x 3,29 3,29' — drop the unit-price column
            head = head[: earlier[-1].start()].strip()
        qty = 1.0
        x = QTY_X.search(head)               # '1.0 x 66°6' — the tail is OCR noise, keep the qty
        if x:
            qty = _money_loose(x.group(1))
            head = head[: x.start()].strip()
        name = re.sub(r"\s+[A-F]$", "", head).strip(" .-*")
        _flush(pending, items)
        pending = {"name": name, "qty": qty, "price": price, "score": score}
    _flush(pending, items)
    return items


TOTAL_KEYS = ("SUMA", "DO ZAPLATY", "RAZEM")
TOTAL_EXACT = re.compile(r"^TOTAL\s+(\d{1,3}(?:[ \u00a0]\d{3})*[.,]\d{2})$")


def parse_total(lines):
    # 'TOTAL 128,23' is the printed bill; 'TOTAL PTU' and 'TAXED SALE' are not.
    for line in lines:
        m = TOTAL_EXACT.match(norm(line).strip())
        if m:
            return _money_loose(m.group(1))
    best = None
    for line in lines:
        up = norm(line)
        if "TOTAL PTU" in up:
            continue
        if not any(k in up for k in TOTAL_KEYS):
            continue
        for m in MONEY.finditer(line):
            v = _money(m.group())
            if 0 < v <= 20000 and (best is None or v > best):
                best = v
    return best


STORES = {"BIEDRONKA": "BIEDRONKA", "LIDL": "LIDL", "KAUFLAUF": "KAUFLAND", "KAUFLAND": "KAUFLAND",
          "AUCHAN": "AUCHAN", "CARREFOUR": "CARREFOUR", "ZABKA": "ŻABKA", "ROSS": "ROSSMANN",
          "NETTO": "NETTO", "DINO": "DINO", "STOKROTKA": "STOKROTKA", "GROSZEK": "GROSZEK",
          "DELIKATESY": "DELIKATESY"}


def parse_store(text):
    up = norm(text)
    hit = next((name for key, name in STORES.items() if key in up), None)
    if hit:
        return hit
    # Chains that never print their trade name: Biedronka receipts name Jeronimo Martins.
    if "JERONIMO MARTINS" in up or "7791011327" in re.sub(r"\D", "", text):
        return "BIEDRONKA"
    return None


def parse_nip(text):
    m = re.search(r"NIP\s*:?\s*([0-9\- ]{10,15})", norm(text))
    if not m:
        return None
    digits = re.sub(r"\D", "", m.group(1))
    return digits[:10] if len(digits) >= 10 else None


def _date(y, mo, d):
    from datetime import date
    try:
        return date(int(y), int(mo), int(d)).isoformat()
    except ValueError:
        return None


def parse_date(text):
    for m in re.finditer(r"(\d{4})-(\d{2})-(\d{2})", text):
        if _date(*m.groups()):
            return _date(*m.groups())
    for m in re.finditer(r"(\d{2})[-./](\d{2})[-./](\d{4})", text):
        d, mo, y = m.groups()
        if _date(y, mo, d):
            return _date(y, mo, d)
    return None


def parse_time(text):
    # 'Data 28/11/202618:23:53' — the date digits glue to the clock, so a plain \b regex lands on
    # the '23:53' tail. Prefer a full HH:MM:SS stamp, validating every field (OCR can misread).
    for m in re.finditer(r"(\d{1,2}):(\d{2}):(\d{2})", text):
        h, mi, s = int(m.group(1)), int(m.group(2)), int(m.group(3))
        if h < 24 and mi < 60 and s < 60:
            return f"{h:02d}:{mi:02d}"
    m = re.search(r"\b([01]?\d|2[0-3]):([0-5]\d)\b", text)
    return f"{int(m.group(1)):02d}:{m.group(2)}" if m else None


CATEGORIES = [
    # Order matters: the first matching stem wins. A packet of "ChipsyPaprykowe" contains "PAPRYK"
    # (paprika), so snacks/sweets/sauces have to be tested before vegetables.
    ("alcohol", ("PIWO", "WINO", "WODKA", "WHISKY", "GIN", "RUM")),
    ("hygiene", ("PASTA", "SZCZOTECZ", "SZAMPON", "MYDLO", "DEZODOR", "PODPASKI", "PIELUCH", "CHUSTECZKI")),
    ("household", ("PLYN", "PROSZEK", "WORKI", "PAPIER", "SERWETKI", "RECZNIK", "DOMESTOS", "LUDWIK", "ZMIEKCZACZ")),
    ("frozen", ("MROZON", "MROZONK", "LODY")),
    ("snacks", ("CHIPS", "KRAKERS", "ORZESZ", "PALUSZKI", "PALUSZK", "PRECEL", "CHRUPK", "KEKS")),
    ("sauces", ("SOS", "KETCHUP", "MAJONEZ", "MUSTARD", "PRZYPRAW", "OCET")),
    ("sweets", ("CZEKOLAD", "CZEK", "CIASTK", "CIAST", "ZELKI", "CUKIERK", "PRALIN", "BATON", "WAFEL", "PIERNIK")),
    ("dairy", ("MLEK", "MASLO", "SER ", "SERKI", "JOGURT", "KEFIR", "SMIETAN", "TWAROG", "JOG", "MOZZAREL", "OSCYPEK")),
    ("fish", ("RYBA", "LOSOS", "TUNCZYK", "MAKREL", "SLEDZ", "KREWET")),
    ("meat", ("KURCZ", "WIEPRZ", "WOLOW", "MIELON", "KIELBAS", "KIEL", "SZYNKA", "PAROW", "BOCZEK",
              "SCHAB", "POLEDW", "INDYK", "MIESO", "GOLONK", "KIET")),
    ("bakery", ("CHLEB", "TOST", "BULK", "BAGIET", "ROGAL", "PICZYW", "KAJZER", "CHALKA", "PIECZYW")),
    ("drinks", ("WODA", "SOK", "COLA", "KAWA", "HERBATA", "NAPOJ", "NAPG", "CAPPUCC", "RED BULL",
                "PEPSI", "FANTA", "SPRITE", "ENERG")),
    ("vegetables", ("POMIDOR", "OGOREK", "CEBUL", "ZIEMNIAK", "MARCHEW", "PIETRUSZ", "KAPUST", "PAPRYK",
                    "SALAT", "BURAK", "BROKUL", "CUKINI", "DYNIA", "POR ", "CZOSNEK", "AWOKADO", "PIECZARK")),
    ("fruit", ("JABLK", "BANAN", "POMARANCZ", "MANDARYNK", "GRUSZK", "TRUSKAWK", "WINOGRO", "CYTRYNA",
               "ARBUZ", "BRZOSKWIN", "SLIWK", "MALIN", "JAGOD")),
]


def categorize(name):
    # shortcut: ~80 PL keyword stems, swap for cooker-domain's matcher once B2 publishes its vocabulary
    up = norm(name)
    return next((cat for cat, keys in CATEGORIES if any(k in up for k in keys)), "other")


# --- public API -------------------------------------------------------------

def analyze(src):
    raw = src if isinstance(src, (bytes, bytearray)) else Path(src).read_bytes()
    head = raw[:1024].lstrip()
    # A fiscal receipt can arrive three ways: the printed photo, the e-paragon JSON, or the fiscal
    # PDF. The first two carry exact data; the PDF often has no text layer at all.
    if raw[:5] == b"%PDF-":
        return analyze_pdf(raw)
    if head[:1] in (b"{", b"["):
        return analyze_eparagon(raw)
    return analyze_image(raw)


def analyze_image(raw):
    img = load_image(raw)
    qr = decode_qr(img)
    lines = run_ocr(img)
    texts = [t for t, _ in lines]
    text = "\n".join(texts)
    total = parse_total(texts)
    conf = sum(s for _, s in lines) / len(lines) if lines else 0.0
    if qr:
        conf = min(1.0, conf + 0.15)
    if total is None:
        conf *= 0.5
    return {
        "ok": True,
        "store": parse_store(text),
        "nip": parse_nip(text),
        "date": parse_date(text),
        "time": parse_time(text),
        "total": total,
        "qr_raw": qr,
        "engine": "both" if qr and text else "qr" if qr else "ocr" if text else "none",
        "confidence": round(conf, 2),
        "items": parse_items(texts),
        "raw_text": text,
    }


# --- e-paragon JSON / fiscal PDF ---------------------------------------------

def _grosze(v):
    """The e-paragon keeps money in grosze (integers); missing/None stays None (never invented)."""
    try:
        return round(float(v) / 100.0, 2)
    except (TypeError, ValueError):
        return None


def _html_text(value):
    if isinstance(value, (list, tuple)):
        value = " ".join("" if v is None else str(v) for v in value)
    s = re.sub(r"<[^>]+>", " ", value or "")
    s = _html.unescape(s).replace("\u00a0", " ")
    return re.sub(r"\s+", " ", s).strip()


def analyze_eparagon(raw):
    """Polish e-paragon: `body[]` with sellLine / discountLine / pack / sumInCurrency."""
    data = json.loads(raw.decode("utf-8", "replace"))
    body = [n for n in (data.get("body") or []) if isinstance(n, dict)]
    items = []
    last = None
    for node in body:
        if "sellLine" in node:
            s = node["sellLine"] or {}
            name = re.sub(r"\s+[A-Z]$", "", (s.get("name") or "").strip()).strip()
            qty = _money_loose(str(s.get("quantity") or "1"))
            if s.get("isStorno"):
                qty = -qty
            items.append({"name": name, "qty": qty, "unit": "pcs", "_line": _grosze(s.get("total")) or 0.0,
                          "_disc": 0.0, "price": 0.0, "category": categorize(name)})
            last = len(items) - 1
        elif "discountLine" in node and last is not None:
            d = node["discountLine"] or {}
            if d.get("isDiscount", True):
                disc_val = _grosze(d.get("value"))
                if disc_val:
                    items[last]["_disc"] += disc_val
        elif "pack" in node:
            p = node["pack"] or {}
            name = (p.get("name") or "Opakowanie").strip()
            qty = _money_loose(str(p.get("quantity") or "1"))
            items.append({"name": name, "qty": qty, "unit": "pcs", "_line": _grosze(p.get("total")) or 0.0,
                          "_disc": 0.0, "price": 0.0, "category": categorize(name)})
            last = None

    # `total` in an e-paragon is the line value; every reader in the app multiplies price by qty.
    for it in items:
        it["qty"], it["price"] = _unit_and_qty(it["qty"], max(0.0, it.pop("_line") - it.pop("_disc")))

    total = None
    for node in body:
        s = node.get("sumInCurrency")
        if s:
            raw_total = s.get("totalWithPacks")
            if raw_total is None:
                raw_total = s.get("fiscalTotal")
            if raw_total is not None:
                got = _grosze(raw_total)
                if got is not None:
                    total = got

    header_text = ""
    nip = None
    stamp = None
    for h in data.get("header") or []:
        if not isinstance(h, dict):
            continue
        if "headerText" in h:
            header_text += " " + _html_text((h["headerText"] or {}).get("headerTextLines"))
        if "headerData" in h:
            hd = h["headerData"] or {}
            nip = hd.get("tin") or nip
            stamp = hd.get("date") or stamp
    for node in body:
        if node.get("fiscalFooter"):
            stamp = node["fiscalFooter"].get("date") or stamp

    day, clock = None, None
    if stamp:
        try:
            from datetime import datetime, timedelta, timezone
            dt = datetime.fromisoformat(stamp.replace("Z", "+00:00"))
            try:
                from zoneinfo import ZoneInfo
                dt = dt.astimezone(ZoneInfo("Europe/Warsaw"))
            except Exception:
                # shortcut: no tzdata (bare Windows) → fixed CET; the container has real tzdata,
                # upgrade only if a receipt ever lands an hour off in summer on a dev machine
                dt = dt.astimezone(timezone(timedelta(hours=1)))
            day, clock = dt.date().isoformat(), dt.strftime("%H:%M")
        except Exception:
            pass

    name_line = next((li for li in header_text.split("  ") if li.strip()), header_text.strip())
    text = "\n".join([name_line] +
                     [f"{i['name']} {i['qty']:g} x {i['price']:.2f}" for i in items] +
                     ([f"TOTAL {total:.2f}"] if total is not None else []))
    # Same honest-evidence rule as analyze_image: nothing parsed → 0, no total → weak confidence.
    confidence = 0.0 if not items else 0.45 if total is None else 1.0
    return {
        "ok": True,
        "store": parse_store(header_text),
        "nip": nip,
        "date": day,
        "time": clock,
        "total": total,
        "qr_raw": None,
        "engine": "eparagon",
        "confidence": confidence,
        "items": items,
        "raw_text": text,
    }


def analyze_pdf(raw):
    """Fiscal PDF: use its text layer when there is one, otherwise OCR the embedded page image."""
    try:
        from pypdf import PdfReader
    except ImportError:
        raise ValueError("pypdf missing in the sidecar image")
    reader = PdfReader(io.BytesIO(raw))
    text = "\n".join((page.extract_text() or "") for page in reader.pages).strip()
    if len(text) > 40:
        lines = [l for l in text.splitlines() if l.strip()]
        return {
            "ok": True,
            "store": parse_store(text),
            "nip": parse_nip(text),
            "date": parse_date(text),
            "time": parse_time(text),
            "total": parse_total(lines),
            "qr_raw": None,
            "engine": "pdf-text",
            "confidence": 0.9,
            "items": parse_items(lines),
            "raw_text": text,
        }
    # No text layer: the page is drawn text with a logo image on top, so the embedded image alone
    # is useless (it is just the header strip). Render the whole page and OCR that.
    try:
        import pypdfium2 as pdfium
    except ImportError:
        pdfium = None
    if pdfium is not None:
        doc = pdfium.PdfDocument(io.BytesIO(raw))
        page = doc[0]
        width_pt, height_pt = page.get_size()
        # Supersample to 2x MAX_SIDE and let `thumbnail` land on MAX_SIDE: a native small render
        # keeps hairlines the detector drops, while the LANCZOS downscale keeps 6 pt text readable.
        scale = min(8.0, max(3.0, 2.0 * MAX_SIDE / max(width_pt, height_pt)))
        got = analyze_image(page.render(scale=scale).to_pil().convert("RGB"))
        got["engine"] = "pdf-render"
        return got
    for page in reader.pages:
        for image in page.images:
            try:
                got = analyze_image(image.data)
                got["engine"] = "pdf-ocr"
                return got
            except Exception:
                continue
    raise ValueError("PDF has neither text nor an embedded image")
