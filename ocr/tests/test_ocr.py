"""End-to-end proof of the sidecar: synthetic Polish receipt -> real QR/ONNX pipelines."""

import json
import threading
from http.client import HTTPConnection
from pathlib import Path

import pytest
from PIL import Image, ImageDraw, ImageFont

import pipeline
import server as sidecar

FIXTURES = Path(__file__).parent / "fixtures"

# (left column, middle column, right-aligned column) — monospace-ish receipt layout
ROWS = [
    ("BIEDRONKA SP. Z O.O.", "", ""),
    ("ul. Targowa 12", "", "03-700 Warszawa"),
    ("NIP: 526-104-48-67", "", ""),
    ("PARAGON FISKALNY", "", ""),
    ("28-11-2026", "", "14:32"),
    ("", "", ""),
    ("MLEKO 2% 1L", "1 x 3,29", "3,29"),
    ("CHLEB ZYTNI 0,5KG", "", "4,49"),
    ("JAJKA L 10SZT", "", "12,99"),
    ("SER ZOLTY", "1 x 18,90", "18,90"),
    ("", "", ""),
    ("SUMA PLN", "", "87,43"),
    ("PTU A 5%", "", "4,16"),
    ("KASA 3", "", ""),
]
QR_PAYLOAD = "https://qr.example/fiscal/2026-11-28/87.43"


def _font(size):
    for name in ("consola.ttf", "arial.ttf", "DejaVuSans.ttf"):
        for root in ("C:/Windows/Fonts/", "/usr/share/fonts/truetype/dejavu/", "/usr/share/fonts/"):
            if Path(root, name).is_file():
                return ImageFont.truetype(root + name, size)
    return ImageFont.load_default(size=size)  # Pillow >= 10.1


def build_fixture(path, qr=None):
    font = _font(32)
    W, LH, PAD = 820, 48, 40
    H = 2 * PAD + LH * len(ROWS) + (240 if qr else 0)
    im = Image.new("RGB", (W, H), "white")
    d = ImageDraw.Draw(im)
    y = PAD
    for left, mid, right in ROWS:
        d.text((PAD, y), left, font=font, fill="black")
        if mid:
            d.text((W // 2 - 20, y), mid, font=font, fill="black")
        if right:
            d.text((W - PAD, y + LH // 2), right, font=font, fill="black", anchor="rm")
        y += LH
    if qr:
        import numpy as np
        import zxingcpp

        code = zxingcpp.create_barcode(qr, zxingcpp.BarcodeFormat.QRCode)
        qim = Image.fromarray(np.asarray(zxingcpp.write_barcode_to_image(code, scale=6)))
        im.paste(qim, (PAD, y + 20))
    path.parent.mkdir(parents=True, exist_ok=True)
    im.save(path)
    return path


@pytest.fixture(scope="session")
def receipt_png():
    return build_fixture(FIXTURES / "receipt_synthetic.png")


@pytest.fixture(scope="session")
def qr_png():
    return build_fixture(FIXTURES / "receipt_qr.png", qr=QR_PAYLOAD)


@pytest.fixture(scope="module")
def port():
    httpd = sidecar.make_server(port=0)
    threading.Thread(target=httpd.serve_forever, daemon=True).start()
    yield httpd.server_address[1]
    httpd.shutdown()


def _call(port, method, path, body=None, ctype="image/png"):
    conn = HTTPConnection("127.0.0.1", port, timeout=60)
    conn.request(method, path, body=body, headers={"Content-Type": ctype} if body else {})
    resp = conn.getresponse()
    data = json.loads(resp.read())
    conn.close()
    return resp.status, data


def test_health(port):
    status, data = _call(port, "GET", "/health")
    assert status == 200
    assert data == {"ok": True, "ocr": "rapidocr", "qr": "zxing"}


def test_synthetic_receipt(receipt_png):
    out = pipeline.analyze(str(receipt_png))
    text = out["raw_text"]
    assert out["ok"] is True
    assert out["store"] == "BIEDRONKA"
    assert out["nip"] == "5261044867"   # digits only: receipts print it dashed, the app stores one form
    assert out["date"] == "2026-11-28"
    assert out["time"] == "14:32"
    assert out["total"] == 87.43
    assert out["engine"] == "ocr"
    assert out["confidence"] >= 0.5
    assert len(out["items"]) >= 2
    names = " | ".join(i["name"] for i in out["items"])
    assert "MLEKO" in names and "CHLEB" in names
    milk = next(i for i in out["items"] if "MLEKO" in i["name"])
    assert milk["qty"] == 1 and milk["price"] == 3.29 and milk["category"] == "dairy"
    cheese = next(i for i in out["items"] if "SER" in i["name"])
    assert cheese["qty"] == 1 and cheese["price"] == 18.90
    assert "SUMA" not in names and "PTU" not in names  # money/tax lines never become items
    assert "BIEDRONKA" in text


def test_qr_bearing_image(qr_png):
    out = pipeline.analyze(str(qr_png))
    assert out["qr_raw"] == QR_PAYLOAD
    assert out["engine"] in ("qr", "both")  # receipt text is on the same image, so 'both'
    assert out["total"] == 87.43  # OCR still supplies the fields the QR does not carry


def test_qr_only_image_does_not_invent_items(tmp_path):
    import numpy as np
    import zxingcpp

    code = zxingcpp.create_barcode(QR_PAYLOAD, zxingcpp.BarcodeFormat.QRCode)
    Image.fromarray(np.asarray(zxingcpp.write_barcode_to_image(code, scale=8))).save(tmp_path / "qr.png")
    out = pipeline.analyze(str(tmp_path / "qr.png"))
    assert out["engine"] == "qr" and out["qr_raw"] == QR_PAYLOAD
    assert out["items"] == [] and out["total"] is None


def test_http_raw_bytes(port, receipt_png):
    status, data = _call(port, "POST", "/ocr", receipt_png.read_bytes())
    assert status == 200
    assert data["ok"] is True and data["total"] == 87.43


def test_http_image_path(port, receipt_png):
    body = json.dumps({"image_path": str(receipt_png)}).encode()
    status, data = _call(port, "POST", "/ocr", body, "application/json")
    assert status == 200 and data["store"] == "BIEDRONKA"


def test_unreadable_image_does_not_crash(port):
    status, data = _call(port, "POST", "/ocr", b"definitely not an image")
    assert status == 422
    assert data["ok"] is False and data["error"]
    assert _call(port, "GET", "/health")[0] == 200  # still serving


def test_real_biedronka_receipt_parses_to_the_printed_total():
    """Regression fixture: a phone photo of a Biedronka receipt (OCR text saved once).

    Before the block reader the same text produced 134.87 and lost the store/total; the receipt
    prints TOTAL 128,23 over 17 lines, and the parser must land exactly there.
    """
    data = json.loads((FIXTURES / "biedronka_2026-11-28.json").read_text(encoding="utf-8"))
    text = data["raw_text"]
    lines = text.splitlines()

    items = pipeline.parse_items(lines)
    total = pipeline.parse_total(lines)

    assert len(items) == 17
    assert total == 128.23
    assert round(sum(i["price"] for i in items), 2) == total
    assert pipeline.parse_store(text) == "BIEDRONKA"
    assert pipeline.parse_nip(text) == "7791011327"
    assert all(i["name"] and i["price"] > 0 for i in items)


def test_normalize_photo_makes_a_card_sized_webp():
    """The Rust server never touches pixels: the sidecar must answer a 640×480 WebP for any input."""
    import io

    src = io.BytesIO()
    Image.new("RGB", (1200, 800), (200, 120, 60)).save(src, "JPEG")
    out = pipeline.normalize_photo(src.getvalue())

    assert out[:4] == b"RIFF" and out[8:12] == b"WEBP"
    with Image.open(io.BytesIO(out)) as im:
        assert im.size == (640, 480)
        assert im.format == "WEBP"


# --- fiscal e-paragon JSON and PDF -------------------------------------------------

FIX = Path(__file__).parent / "fixtures"


def test_eparagon_json_imports_exact_numbers():
    from pipeline import analyze

    got = analyze((FIX / "eparagon_biedronka.json").read_bytes())
    assert got["engine"] == "eparagon"
    assert got["store"] == "BIEDRONKA"
    assert got["nip"] == "7791011327"
    assert got["date"] == "2026-11-28" and got["time"] == "18:23"
    assert got["total"] == pytest.approx(128.23)
    assert len(got["items"]) == 10
    # price is the unit price (the app multiplies by qty), and discounts land on their own line
    assert sum(i["price"] * i["qty"] for i in got["items"]) == pytest.approx(got["total"], abs=0.005)
    # the deposit the shop adds is not a product but still a line on the bill
    assert any("kaucja" in i["name"].lower() for i in got["items"])


def test_eparagon_rows_land_in_their_real_categories():
    from pipeline import analyze

    items = {i["name"]: i["category"] for i in analyze((FIX / "eparagon_biedronka.json").read_bytes())["items"]}
    assert items["ChipsyPaprykowe150g"] == "snacks"
    assert items["NapGazPepsiZero1,75l"] == "drinks"
    assert items["CzekMleNussbOrze100g"] == "sweets"
    assert items["SosRanchRoleski290g"] == "sauces"
    assert items["Tost Maślany 500g"] == "bakery"
    assert items["KiełKraTarcz330 g"] == "meat"
    assert items["Ser Gouda Świat1kg"] == "dairy"
    assert items["But Plastik kaucja"] == "other"


def test_pdf_without_a_text_layer_is_rasterised_and_ocrd(monkeypatch):
    import io

    import pipeline

    pytest.importorskip("pypdf")
    pytest.importorskip("pypdfium2")
    # Pillow writes the page as a single image and no text layer — the shape of a fiscal PDF
    buf = io.BytesIO()
    Image.new("RGB", (220, 589), "white").save(buf, "PDF")
    seen = {}

    def fake_image(raw):
        seen["width"] = getattr(raw, "width", None) or len(raw)
        return {"ok": True, "engine": "ocr", "total": 12.34, "items": [], "store": "X",
                "date": None, "time": None, "nip": None, "qr_raw": None,
                "confidence": 0.5, "raw_text": ""}

    monkeypatch.setattr(pipeline, "analyze_image", fake_image)
    got = pipeline.analyze(buf.getvalue())
    assert got["engine"] == "pdf-render"
    assert got["total"] == 12.34
    assert seen["width"] > 200  # the page was rasterised at a supersampled scale


def test_items_carry_per_line_confidence():
    from pipeline import parse_items
    lines = [("MLEKO 2% 1L 4,99", 0.42), ("CHLEB 3,49", 0.95)]
    items = parse_items(lines)
    assert items, "the fixture must parse"
    assert all("confidence" in i for i in items)
    assert min(i["confidence"] for i in items) < 0.6, "the weak line must be visible"
