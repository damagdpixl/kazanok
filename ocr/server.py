"""HTTP sidecar on 127.0.0.1:8801 — stdlib only.

POST /ocr  {"image_path": "..."} | multipart/form-data | raw image bytes
GET  /health
"""

import json
import os
from concurrent.futures import ThreadPoolExecutor
from email.parser import BytesParser
from email.policy import default
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

import pipeline

# A receipt on the homelab CPU takes ~31 s (1600 px, 66 text boxes). 10 s made every upload fail.
TIMEOUT = float(os.environ.get("OCR_TIMEOUT", "120"))
POOL = ThreadPoolExecutor(max_workers=2)


def _source(body, ctype):
    if "application/json" in ctype:
        try:
            data = json.loads(body or b"{}")
        except json.JSONDecodeError:
            raise ValueError("invalid JSON")
        if not isinstance(data, dict) or not data.get("image_path"):
            raise ValueError("image_path required")
        return data["image_path"]
    if ctype.startswith("multipart/"):
        msg = BytesParser(policy=default).parsebytes(
            b"Content-Type: " + ctype.encode() + b"\r\nMIME-Version: 1.0\r\n\r\n" + body
        )
        for part in msg.walk():
            if part.get_content_maintype() == "image" or part.get_content_type() in (
                    "application/pdf", "application/json"):
                return part.get_payload(decode=True)
        raise ValueError("no image, PDF or JSON part")
    if not body:
        raise ValueError("empty body")
    return body


class Handler(BaseHTTPRequestHandler):
    server_version = "cooker-ocr/1.0"
    # A stalled client (e.g. a bad Content-Length) must not hold a handler thread forever.
    timeout = TIMEOUT + 10

    def _send(self, code, payload):
        body = json.dumps(payload, ensure_ascii=False).encode()
        self.send_response(code)
        self.send_header("Content-Type", "application/json; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        if self.path.rstrip("/") != "/health":
            return self._send(404, {"ok": False, "error": "not found"})
        self._send(200, {"ok": True, **pipeline.engines()})

    def do_POST(self):
        path = self.path.rstrip("/")
        if path not in ("/ocr", "/photo"):
            return self._send(404, {"ok": False, "error": "not found"})
        try:
            length = int(self.headers.get("Content-Length") or 0)
        except ValueError:
            return self._send(400, {"ok": False, "error": "bad Content-Length"})
        if length < 0:
            return self._send(400, {"ok": False, "error": "bad Content-Length"})
        if length > pipeline.MAX_BYTES:
            return self._send(413, {"ok": False, "error": "body over 8 MB"})
        try:
            src = _source(self.rfile.read(length), self.headers.get("Content-Type", ""))
        except ValueError as e:
            return self._send(400, {"ok": False, "error": str(e)})
        if path == "/photo":
            # Dish photo: resize/crop to the card aspect and answer with WebP bytes, so the Rust
            # server needs no image codec of its own.
            try:
                body = POOL.submit(pipeline.normalize_photo, src).result(timeout=TIMEOUT)
            except TimeoutError:
                return self._send(504, {"ok": False, "error": "photo timeout"})
            except Exception as e:
                return self._send(422, {"ok": False, "error": f"{type(e).__name__}: {e}"[:300]})
            self.send_response(200)
            self.send_header("Content-Type", "image/webp")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
            return
        try:
            result = POOL.submit(pipeline.analyze, src).result(timeout=TIMEOUT)
        except TimeoutError:
            return self._send(504, {"ok": False, "error": "ocr timeout"})
        except Exception as e:  # unreadable image, missing file, OCR blow-up
            return self._send(422, {"ok": False, "error": f"{type(e).__name__}: {e}"[:300]})
        self._send(200, result)

    def log_message(self, fmt, *args):
        print(f"{self.address_string()} {fmt % args}", flush=True)


def make_server(host="127.0.0.1", port=8801):
    return ThreadingHTTPServer((host, port), Handler)


def main():
    host = os.environ.get("OCR_HOST", "127.0.0.1")
    port = int(os.environ.get("OCR_PORT", "8801"))
    httpd = make_server(host, port)
    print(f"ocr sidecar on http://{host}:{port}", flush=True)
    httpd.serve_forever()


if __name__ == "__main__":
    main()
