#!/usr/bin/env python3
"""Cooker dev tunnel: one cloudflared quick tunnel + the Telegram Mini App menu button.

    python infra/tunnel_up.py              # reuse the live URL, else start a tunnel
    python infra/tunnel_up.py --self-test  # offline checks for the parsers

Stdlib only. Re-running is safe: a stored URL that still answers 200 is reused.
cloudflared is detached, so the tunnel survives this process; its output and every
step below go to data/tunnel.log.
"""
import json
import os
import re
import signal
import subprocess
import sys
import time
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DATA = ROOT / "data"
URL_FILE = DATA / "tunnel_url.txt"
LOG = DATA / "tunnel.log"
PORT = 8790
ORIGIN = f"http://127.0.0.1:{PORT}"
URL_RE = re.compile(r"https://[a-z0-9-]+\.trycloudflare\.com")
PORT_RE = re.compile(rf":{PORT}(?!\d)")
COMMANDS = [
    ("plan", "План на тиждень"),
    ("shop", "Список покупок"),
    ("receipt", "Додати чек"),
    ("menu", "Відкрити Cooker"),
]


def log(msg: str) -> None:
    DATA.mkdir(parents=True, exist_ok=True)
    with open(LOG, "a", encoding="utf-8") as fh:
        fh.write(f"{time.strftime('%Y-%m-%dT%H:%M:%S')} tunnel_up: {msg}\n")
    print(msg, flush=True)


def parse_env(text: str) -> dict:
    env = {}
    for raw in text.splitlines():
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        if line.startswith("export "):
            line = line[7:]
        key, sep, val = line.partition("=")
        if sep and key.strip():
            env[key.strip()] = val.strip().strip("\"'")
    return env


def load_env() -> dict:
    path = ROOT / ".env"
    env = parse_env(path.read_text(encoding="utf-8")) if path.exists() else {}
    for key in list(env):  # a real environment variable beats the file
        if key in os.environ:
            env[key] = os.environ[key]
    return env


def alive(url: str, timeout: int = 8) -> bool:
    try:
        with urllib.request.urlopen(f"{url}/", timeout=timeout) as resp:
            return resp.status == 200
    except Exception:  # any failure means "not usable"
        return False


def wait_alive(url: str, seconds: int) -> bool:
    deadline = time.time() + seconds
    while time.time() < deadline:
        if alive(url):
            return True
        time.sleep(2)
    return alive(url)


def bot(method: str, payload: dict, token: str):
    req = urllib.request.Request(
        f"https://api.telegram.org/bot{token}/{method}",
        data=json.dumps(payload).encode(),
        headers={"Content-Type": "application/json"},
    )
    with urllib.request.urlopen(req, timeout=20) as resp:
        body = json.load(resp)
    if not body.get("ok"):
        raise RuntimeError(f"{method} -> {body}")
    return body["result"]


def stray_pids() -> list:
    """cloudflared processes already pointed at our port (ours to kill; nobody else's)."""
    if os.name == "nt":
        script = (
            'Get-CimInstance Win32_Process -Filter "Name=\'cloudflared.exe\'" '
            '| ForEach-Object { "$($_.ProcessId) $($_.CommandLine)" }'
        )
        cmd = ["powershell", "-NoProfile", "-Command", script]
    else:
        cmd = ["ps", "-eo", "pid=,args="]
    try:
        out = subprocess.run(
            cmd, capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=30
        ).stdout
    except OSError:
        return []
    pids = []
    for line in out.splitlines():
        pid, _, cmdline = line.strip().partition(" ")
        if pid.isdigit() and "cloudflared" in cmdline and PORT_RE.search(cmdline):
            pids.append(int(pid))
    return pids


def kill_strays() -> None:
    for pid in stray_pids():
        try:
            os.kill(pid, signal.SIGTERM)
            log(f"killed stray cloudflared pid={pid}")
        except OSError as exc:
            log(f"cannot kill pid={pid}: {exc}")
    time.sleep(1)


def start_tunnel():
    exe = os.environ.get("CLOUDFLARED", "cloudflared")
    DATA.mkdir(parents=True, exist_ok=True)
    offset = LOG.stat().st_size if LOG.exists() else 0
    flags = 0
    if os.name == "nt":
        flags = 0x00000008 | 0x00000200  # DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP
    try:
        with open(LOG, "ab", buffering=0) as sink:
            proc = subprocess.Popen(
                [exe, "tunnel", "--url", ORIGIN, "--no-autoupdate"],
                stdin=subprocess.DEVNULL,
                stdout=sink,
                stderr=sink,
                creationflags=flags,
                start_new_session=os.name != "nt",
            )
    except OSError as exc:
        log(f"cannot run {exe!r}: {exc} (install cloudflared or set CLOUDFLARED)")
        return None

    deadline = time.time() + 45
    while time.time() < deadline:
        if proc.poll() is not None:
            log(f"cloudflared exited with {proc.returncode}; see {LOG}")
            return None
        match = URL_RE.search(LOG.read_bytes()[offset:].decode("utf-8", "replace"))
        if match:
            log(f"cloudflared pid={proc.pid} url={match.group(0)}")
            return match.group(0)
        time.sleep(0.5)
    proc.kill()
    log(f"no tunnel URL within 45s; see {LOG}")
    return None


def register(url: str, token: str, owner: str) -> None:
    chat = int(owner) if owner.isdigit() else None
    payload = {"menu_button": {"type": "web_app", "text": "Cooker", "web_app": {"url": f"{url}/#/today"}}}
    if chat:
        payload["chat_id"] = chat
    bot("setChatMenuButton", payload, token)
    bot("setMyCommands", {"commands": [{"command": c, "description": d} for c, d in COMMANDS]}, token)
    read_back = bot("getChatMenuButton", {"chat_id": chat} if chat else {}, token)
    log(f"menu button read-back: {json.dumps(read_back, ensure_ascii=False)}")


def self_test() -> int:
    assert URL_RE.search("INF |  https://brave-lion-fox.trycloudflare.com  | 2026").group(0) == (
        "https://brave-lion-fox.trycloudflare.com"
    )
    assert not URL_RE.search("https://api.cloudflare.com/client/v4")
    assert PORT_RE.search("cloudflared tunnel --url http://127.0.0.1:8790 --no-autoupdate")
    assert not PORT_RE.search("cloudflared tunnel --url http://127.0.0.1:87900")
    assert parse_env("# c\nA=1\nB='two'\nexport C=\"3\"\n\n") == {"A": "1", "B": "two", "C": "3"}
    print("self-test ok")
    return 0


def main() -> int:
    env = load_env()
    token = env.get("COOKER_BOT_TOKEN", "")
    owner = env.get("COOKER_OWNER_ID", "")
    if not token:
        log("COOKER_BOT_TOKEN missing: cp .env.example .env and fill it in")
        return 2

    cached = URL_FILE.read_text(encoding="utf-8").strip() if URL_FILE.exists() else ""
    if cached and alive(cached):
        log(f"reusing live tunnel {cached}")
        url = cached
    else:
        if cached:
            log(f"stored url is dead, restarting: {cached}")
        kill_strays()
        url = start_tunnel()
        if not url:
            return 1
        if not wait_alive(url, 45):
            log(f"{ORIGIN} is not serving — start it first: docker compose up -d")
            kill_strays()
            return 1
        URL_FILE.write_text(url + "\n", encoding="utf-8")
        log(f"wrote {URL_FILE.relative_to(ROOT)}")

    try:
        register(url, token, owner)
    except Exception as exc:
        log(f"telegram api failed: {exc}")
        return 1
    print(f"MINI_APP_URL={url}/#/today")
    return 0


if __name__ == "__main__":
    sys.exit(self_test() if "--self-test" in sys.argv else main())
