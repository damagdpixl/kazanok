#!/usr/bin/env python3
"""End-to-end auth check: mint a real initData payload with the bot token, exchange it for a
bearer token, then read /api/bootstrap through it.

Proves the HMAC path the Mini App uses in Telegram — without a phone. Run:

    python infra/e2e_auth.py http://127.0.0.1:8790
"""
import hashlib
import hmac
import json
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))
from tunnel_up import parse_env  # noqa: E402  same env parser as the tunnel launcher


def env() -> dict:
    return parse_env((ROOT / ".env").read_text(encoding="utf-8"))


def init_data(bot_token: str, user_id: int) -> str:
    fields = {
        "query_id": "AAF" + str(int(time.time())),
        "user": json.dumps({"id": user_id, "first_name": "Owner", "username": "owner"}, separators=(",", ":")),
        "auth_date": str(int(time.time())),
    }
    dcs = "\n".join(f"{k}={fields[k]}" for k in sorted(fields))
    secret = hmac.new(b"WebAppData", bot_token.encode(), hashlib.sha256).digest()
    digest = hmac.new(secret, dcs.encode(), hashlib.sha256).hexdigest()
    return "&".join(
        [f"{k}={urllib.parse.quote(v, safe='')}" for k, v in fields.items()] + [f"hash={digest}"]
    )


def tampered_init_data(bot_token: str, user_id: int) -> str:
    """Fresh auth_date with a corrupted HMAC: must fail the signature check, not freshness."""
    good = init_data(bot_token, user_id)
    head, _, digest = good.rpartition("hash=")
    flipped = ("0" if digest[:1] != "0" else "1") + digest[1:]
    return head + "hash=" + flipped


def post(url: str, body: dict, token: str | None = None) -> dict:
    data = json.dumps(body).encode()
    req = urllib.request.Request(url, data=data, headers={"Content-Type": "application/json"})
    if token:
        req.add_header("Authorization", "Bearer " + token)
    with urllib.request.urlopen(req, timeout=20) as resp:
        return json.loads(resp.read())


def get(url: str, token: str) -> dict:
    req = urllib.request.Request(url, headers={"Authorization": "Bearer " + token})
    with urllib.request.urlopen(req, timeout=20) as resp:
        return json.loads(resp.read())


def main() -> int:
    base = (sys.argv[1] if len(sys.argv) > 1 else "http://127.0.0.1:8790").rstrip("/")
    conf = env()
    token = conf["COOKER_BOT_TOKEN"]
    owner = int(conf.get("COOKER_OWNER_ID", "485547096"))

    try:
        ok = post(base + "/api/auth", {"init_data": init_data(token, owner)})
    except urllib.error.HTTPError as e:
        print("valid initData rejected with", e.code, e.read().decode("utf-8", "replace"))
        return 1
    if not ok.get("token"):
        print("valid initData accepted but returned no token:", ok)
        return 1
    print("control: valid initData accepted")

    try:
        bad = post(base + "/api/auth", {"init_data": tampered_init_data(token, owner)})
        print("tampered initData unexpectedly accepted:", bad)
        return 1
    except urllib.error.HTTPError as e:
        body = e.read().decode("utf-8", "replace")
        print("tampered initData rejected with", e.code, body)
        if e.code != 401 or "bad initData" not in body:
            print("expected 401 bad initData")
            return 1

    bearer = ok["token"]
    print("auth ok:", bool(bearer), "len", len(bearer), "user", ok.get("user"))
    boot = get(base + "/api/bootstrap", bearer)
    print("bootstrap: recipes", len(boot["recipes"]), "| plan", len(boot["plan"]), "| shopping", len(boot["shopping"]))
    first = boot["recipes"][0]
    print("first recipe:", first["emoji"], first["title"], first["time_text"])
    return 0 if bearer and len(boot["recipes"]) >= 40 else 1


if __name__ == "__main__":
    sys.exit(main())
