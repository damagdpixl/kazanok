"""Polish fiscal-receipt reader: QR first, OCR fallback, deterministic field parser.

Everything runs locally: zxing-cpp decodes the QR, rapidocr-onnxruntime ships its
ONNX models inside the wheel, so no network call happens at runtime.
"""

import io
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
MONEY = re.compile(r"\d{1,5}[.,]\d{2}(?!\d)")
_engine = None
_engine_lock = threading.Lock()


def engines():
    return {"ocr": "rapidocr" if RapidOCR else "none", "qr": "zxing" if zxingcpp else "none"}


# --- image in ---------------------------------------------------------------

def load_image(src):
    """Path or raw bytes -> EXIF-upright RGB image. Raises on anything unreadable."""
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
    return float(tok.replace(",", "."))


SKIP = ("SUMA", "PTU", "NIP", "KASA", "ROZLICZENIE", "ZAPLATA", "RESZTA", "GOTOWKA", "KARTA",
        "PODATEK", "PARAGON", "FISKAL", "SPRZEDAZ", "DZIEKUJE", "VAT", "RABAT", "PODSUMOWANIE", "BILANS",
        "NON-FISCAL", "TAXED SALE", "TOTAL", "SAVED", "YOUR SAVINGS", "CHANGE", "TRANSACTION",
        "CASH REGISTER", "THANK YOU", "STORE ", "UL.", "JERONIMO")

# A discount line belongs to the product above it; the bare number below it is the net price.
DISC_LINE = re.compile(r"^DISCOUNT\s*-?\s*(\d{1,3}[.,]\s?\d{1,2})")
NET_LINE = re.compile(r"^(\d{1,4}[.,]\d{1,2})\s*[A-F]?$")
TAX_LETTER = re.compile(r"(\d[.,]\d{2})[0-9]$")   # OCR turns the tax letter into a digit: 6,498 -> 6,49
QTY_X = re.compile(r"(\d{1,4}(?:[.,]\d{1,3})?)\s*[x×*]")


def _money_loose(tok):
    return float(tok.replace(",", ".").replace(" ", ""))


def _flush(pending, items):
    if not pending:
        return
    price = pending.get("net")
    if price is None:
        price = pending["price"] - pending["disc"] if pending.get("disc") else pending["price"]
    name = pending["name"]
    if sum(c.isalpha() for c in name) >= 3 and 0 < price < 10000:
        items.append({"name": name, "qty": pending["qty"], "unit": "pcs",
                      "price": round(price, 2), "category": categorize(name)})


def parse_items(lines):
    """A receipt line is a block: `NAME 1.0 x 4,95 4,95C`, then `Discount -1,65`, then the net `3.3C`.

    Measured on a real Biedronka receipt: taking the last money token as the price overstates the
    bill (134.87 vs the printed 128.23); the block reader lands on 128.23 with the 17 real lines.
    """
    items = []
    pending = None
    for raw in lines:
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
        if any(k in up for k in SKIP):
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
        pending = {"name": name, "qty": qty, "price": price}
    _flush(pending, items)
    return items


TOTAL_KEYS = ("SUMA", "DO ZAPLATY", "RAZEM")
TOTAL_EXACT = re.compile(r"^TOTAL\s+(\d{1,5}[.,]\d{2})$")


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
    m = re.search(r"\b([01]?\d|2[0-3]):([0-5]\d)\b", text)
    return f"{int(m.group(1)):02d}:{m.group(2)}" if m else None


CATEGORIES = [
    ("alcohol", ("PIWO", "WINO", "WODKA", "WHISKY", "GIN", "RUM")),
    ("hygiene", ("PASTA", "SZCZOTECZ", "SZAMPON", "MYDLO", "DEZODOR", "PODPASKI", "PIELUCH", "CHUSTECZKI")),
    ("household", ("PLYN", "PROSZEK", "WORKI", "PAPIER", "SERWETKI", "RECZNIK", "DOMESTOS", "LUDWIK", "ZMIEKCZACZ")),
    ("frozen", ("MROZON", "MROZONK", "LODY")),
    ("dairy", ("MLEK", "MASLO", "SER ", "SERKI", "JOGURT", "KEFIR", "SMIETAN", "TWAROG", "JOG", "MOZZAREL", "OSCYPEK")),
    ("fish", ("RYBA", "LOSOS", "TUNCZYK", "MAKREL", "SLEDZ", "KREWET")),
    ("meat", ("KURCZ", "WIEPRZ", "WOLOW", "MIELON", "KIELBAS", "SZYNKA", "PAROW", "BOCZEK", "SCHAB", "POLEDW", "INDYK", "MIESO", "GOLONK")),
    ("bakery", ("CHLEB", "BULK", "BAGIET", "ROGAL", "PICZYW", "KAJZER", "CHALKA", "PIECZYW")),
    ("vegetables", ("POMIDOR", "OGOREK", "CEBUL", "ZIEMNIAK", "MARCHEW", "PIETRUSZ", "KAPUST", "PAPRYK", "SALAT", "BURAK", "BROKUL", "CUKINI", "DYNIA", "POR ", "CZOSNEK", "AWOKADO", "PIECZARK")),
    ("fruit", ("JABLK", "BANAN", "POMARANCZ", "MANDARYNK", "GRUSZK", "TRUSKAWK", "WINOGRO", "CYTRYNA", "ARBUZ", "BRZOSKWIN", "SLIWK", "MALIN", "JAGOD")),
    ("sweets", ("CZEKOLAD", "CIASTK", "CIAST", "ZELKI", "CUKIERK", "PRALIN", "BATON", "WAFEL", "PIERNIK")),
    ("snacks", ("CHIPS", "KRAKERS", "ORZESZ", "PALUSZKI", "PRECEL", "CHRUPK")),
    ("drinks", ("WODA", "SOK", "COLA", "KAWA", "HERBATA", "NAPOJ", "CAPPUCC", "RED BULL", "PEPSI", "FANTA")),
]


def categorize(name):
    # shortcut: ~80 PL keyword stems, swap for cooker-domain's matcher once B2 publishes its vocabulary
    up = norm(name)
    return next((cat for cat, keys in CATEGORIES if any(k in up for k in keys)), "other")


# --- public API -------------------------------------------------------------

def analyze(src):
    img = load_image(src)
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
