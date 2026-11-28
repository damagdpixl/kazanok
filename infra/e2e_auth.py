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


def env() -> dict:
    out = {}
    for line in (ROOT / ".env").read_text(encoding="utf-8").splitlines():
        if "=" in line and not line.startswith("#"):
            k, v = line.split("=", 1)
            out[k.strip()] = v.strip()
    return out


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
        bad = post(base + "/api/auth", {"init_data": "user=%7B%7D&auth_date=1&hash=deadbeef"})
        print("bad initData unexpectedly accepted:", bad)
        return 1
    except urllib.error.HTTPError as e:
        print("bad initData rejected with", e.code)  # 401 is the pass condition

    ok = post(base + "/api/auth", {"init_data": init_data(token, owner)})
    bearer = ok.get("token", "")
    print("auth ok:", bool(bearer), "len", len(bearer), "user", ok.get("user"))
    boot = get(base + "/api/bootstrap", bearer)
    print("bootstrap: recipes", len(boot["recipes"]), "| plan", len(boot["plan"]), "| shopping", len(boot["shopping"]))
    first = boot["recipes"][0]
    print("first recipe:", first["emoji"], first["title"], first["time_text"])
    return 0 if bearer and len(boot["recipes"]) >= 40 else 1


if __name__ == "__main__":
    sys.exit(main())
