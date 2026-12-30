"""Regression tests for the 2026-12-30 OCR/web audit (T-022, T-023, T-053..T-057, T-060, T-061)."""

import json
import socket
import threading

import pipeline
import server as sidecar


# --- T-022: space / NBSP thousands separator ---------------------------------

def test_t022_total_with_space_thousands():
    assert pipeline.parse_total(["SUMA PLN 1 234,56"]) == 1234.56
    assert pipeline.parse_total(["TOTAL 1 234,56"]) == 1234.56
    assert pipeline.parse_total(["SUMA PLN 1\u00a0234,56"]) == 1234.56
    # existing no-space behaviour stays intact
    assert pipeline.parse_total(["TOTAL 128,23"]) == 128.23
    assert pipeline.parse_total(["SUMA PLN 1234,56"]) == 1234.56


def test_t022_item_with_space_thousands():
    items = pipeline.parse_items(["ROWER GORSKI 1 234,56"])
    assert len(items) == 1
    assert items[0]["name"] == "ROWER GORSKI"
    assert items[0]["price"] == 1234.56
    assert items[0]["qty"] == 1
    # no-space unchanged
    plain = pipeline.parse_items(["MLEKO 2% 1L 4,99"])
    assert len(plain) == 1 and plain[0]["price"] == 4.99


# --- T-023: SKIP must match whole words ---------------------------------------

def test_t023_kartacze_is_not_karta():
    items = pipeline.parse_items(["KARTACZE 500G 5,99"])
    assert len(items) == 1
    assert "KARTACZE" in items[0]["name"] and items[0]["price"] == 5.99
    assert pipeline.parse_items(["KARTACZE 1 x 5,99 5,99C"])[0]["name"].startswith("KARTACZE")


def test_t023_real_skip_lines_still_skipped():
    assert pipeline.parse_items(["KARTA 50,00"]) == []
    assert pipeline.parse_items(["SUMA PLN 10,00"]) == []
    assert pipeline.parse_items(["ZAPLATA 50,00"]) == []
    assert pipeline.parse_items(["NIP: 526-104-48-67"]) == []


# --- T-053: e-paragon raw_text keeps items when total is absent ---------------

def test_t053_eparagon_raw_text_without_total():
    raw = json.dumps({
        "body": [{"sellLine": {"name": "MLEKO", "quantity": 1, "total": 329}}],
        "header": [{"headerText": {"headerTextLines": "<b>Sklep</b>"}}],
    }).encode()
    got = pipeline.analyze_eparagon(raw)
    assert got["total"] is None
    assert "MLEKO" in got["raw_text"]
    assert "Sklep" in got["raw_text"]


# --- T-054: missing e-paragon total is null, confidence is evidence-based -----

def test_t054_eparagon_missing_total_is_none():
    raw = b'{"body":[{"sumInCurrency":{"fiscalTotal":null}}],"header":[]}'
    got = pipeline.analyze_eparagon(raw)
    assert got["total"] is None
    assert got["confidence"] < 0.5


def test_t054_empty_eparagon_does_not_claim_certainty():
    got = pipeline.analyze_eparagon(b'{"body":[],"header":[]}')
    assert got["total"] is None
    assert got["items"] == []
    assert got["confidence"] < 0.5


def test_t054_valid_eparagon_keeps_confidence():
    raw = json.dumps({
        "body": [
            {"sellLine": {"name": "MLEKO", "quantity": 1, "total": 329}},
            {"sumInCurrency": {"totalWithPacks": 329}},
        ],
        "header": [],
    }).encode()
    got = pipeline.analyze_eparagon(raw)
    assert got["total"] == 3.29
    assert got["confidence"] == 1.0


# --- T-055: HTML entities unescaped -------------------------------------------

def test_t055_html_entities_bar_amp():
    raw = json.dumps({
        "body": [{"sellLine": {"name": "MLEKO", "quantity": 1, "total": 329}}],
        "header": [{"headerText": {"headerTextLines": "<b>Sklep &amp; Co</b> &lt;x&gt; &#38; syn"}}],
    }).encode()
    got = pipeline.analyze_eparagon(raw)
    assert "Sklep & Co <x> & syn" in got["raw_text"]
    assert "&amp;" not in got["raw_text"]


# --- T-061: headerTextLines as a list -----------------------------------------

def test_t061_header_text_lines_list():
    raw = json.dumps({
        "body": [{"sellLine": {"name": "MLEKO", "quantity": 1, "total": 329}}],
        "header": [{"headerText": {"headerTextLines": ["Sklep &amp; Co", "<i>Oddział 1</i>"]}}],
    }).encode()
    got = pipeline.analyze_eparagon(raw)
    assert "Sklep & Co" in got["raw_text"]
    assert "Oddział 1" in got["raw_text"]


# --- T-056: parse_time validates minutes/seconds ------------------------------

def test_t056_parse_time_rejects_invalid_fields():
    assert pipeline.parse_time("Data 28/11/2026 12:99:99") is None
    assert pipeline.parse_time("Data 28/11/202618:23:53") == "18:23"
    assert pipeline.parse_time("Data 28/11/2026 12:34:56") == "12:34"
    assert pipeline.parse_time("14:32") == "14:32"


# --- T-057: multipart accepts PDF / JSON parts --------------------------------

def _multipart(content_type, payload, filename="r.bin"):
    return (b"--X\r\nContent-Disposition: form-data; name=\"file\"; filename=\"" + filename.encode() +
            b"\"\r\nContent-Type: " + content_type.encode() + b"\r\n\r\n" + payload +
            b"\r\n--X--\r\n")


def test_t057_multipart_pdf_and_json_parts():
    pdf = sidecar._source(_multipart("application/pdf", b"%PDF-1.4 test", "r.pdf"),
                          "multipart/form-data; boundary=X")
    assert pdf == b"%PDF-1.4 test"
    js = sidecar._source(_multipart("application/json", b'{"body":[]}', "r.json"),
                         "multipart/form-data; boundary=X")
    assert js == b'{"body":[]}'


def test_t057_multipart_image_unchanged():
    img = sidecar._source(_multipart("image/jpeg", b"JPEGDATA", "r.jpg"),
                          "multipart/form-data; boundary=X")
    assert img == b"JPEGDATA"


def test_t057_multipart_unsupported_part_rejected():
    body = _multipart("text/plain", b"hello", "r.txt")
    try:
        sidecar._source(body, "multipart/form-data; boundary=X")
    except ValueError:
        pass
    else:
        raise AssertionError("text/plain part must be rejected")


# --- T-060: negative Content-Length is a 400 ----------------------------------

def test_t060_negative_content_length_returns_400():
    httpd = sidecar.make_server(port=0)
    threading.Thread(target=httpd.serve_forever, daemon=True).start()
    try:
        port = httpd.server_address[1]
        s = socket.create_connection(("127.0.0.1", port), timeout=10)
        s.sendall(b"POST /ocr HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: image/png\r\n"
                  b"Content-Length: -1\r\nConnection: close\r\n\r\nnot an image")
        s.shutdown(socket.SHUT_WR)          # old code reads until EOF; don't hang the test
        chunks = []
        while True:
            chunk = s.recv(4096)
            if not chunk:
                break
            chunks.append(chunk)
        s.close()
        resp = b"".join(chunks)
        status = int(resp.split(b"\r\n", 1)[0].split()[1])
        assert status == 400, resp[:200]
        assert b"bad Content-Length" in resp
    finally:
        httpd.shutdown()
        httpd.server_close()
