#!/usr/bin/env python3
"""Harvest free-licensed dish photos, verify them by eye-sized rules, and ship WebP thumbs.

Sources (all free, no paid API):
  openverse   https://api.openverse.org/v1/images/   (CC0 / PDM / CC-BY)
  wikimedia   Commons category members               (CC0 / PDM / CC-BY, BY-SA is refused)

Usage:
  python tools/fetch_photos.py --source openverse --dish borscht --query "borscht soup"
  python tools/fetch_photos.py --source wikimedia --dish borscht --category "Category:Borscht"
  python tools/fetch_photos.py --convert                       # all raw/<slug>/* -> <slug>.webp
  python tools/fetch_photos.py --convert --slug borscht

Every accepted image is recorded in web/assets/dishes/manifest.json and CREDITS.md; a photo
whose licence is not CC0/PDM/CC-BY is dropped, not "kept with a note".
"""
from __future__ import annotations

import argparse
import hashlib
import io
import json
import pathlib
import re
import sys
import urllib.parse
import urllib.request

from PIL import Image

ROOT = pathlib.Path(__file__).resolve().parent.parent
ASSETS = ROOT / "web" / "assets" / "dishes"
RAW = ASSETS / "raw"
MANIFEST = ASSETS / "manifest.json"
CREDITS = ASSETS / "CREDITS.md"
UA = {"User-Agent": "Cooker/0.1 (personal cooking app; photo credits kept in-app)"}

def get(url: str, timeout: int = 30) -> bytes:
    return urllib.request.urlopen(urllib.request.Request(url, headers=UA), timeout=timeout).read()


def get_json(url: str) -> dict:
    return json.loads(get(url))


def licence_ok(lic: str) -> bool:
    """CC0 / PDM / plain CC-BY (attribution) only. Share-alike, non-commercial and no-derivatives are refused."""
    low = lic.lower().replace("_", " ").replace("-", " ").strip()
    parts = set(re.split(r"[\s/]+", low))
    if parts & {"sa", "nc", "nd", "sharealike"}:
        return False
    if parts & {"cc0", "pdm", "pd", "public", "domain"}:
        return True
    return "by" in parts or "cc by" in low


def openverse(query: str, limit: int) -> list[dict]:
    url = "https://api.openverse.org/v1/images/?" + urllib.parse.urlencode(
        {"q": query, "license": "cc0,pdm,by", "page_size": limit, "mature": "false"}
    )
    out = []
    for r in get_json(url).get("results", []):
        lic = (r.get("license") or "").upper()
        if not licence_ok(lic):
            continue
        src = r.get("url") or r.get("thumbnail")
        if not src:
            continue
        out.append(
            {
                "url": src,
                "landing": r.get("foreign_landing_url"),
                "author": r.get("creator") or "unknown",
                "licence": f"{lic} {r.get('license_version') or ''}".strip(),
                "title": r.get("title") or "",
                "source": "openverse/" + (r.get("source") or "?"),
            }
        )
    return out


def wikimedia(category: str, limit: int) -> list[dict]:
    api = "https://commons.wikimedia.org/w/api.php?"
    params = {
        "action": "query",
        "format": "json",
        "generator": "categorymembers",
        "gcmtitle": category,
        "gcmtype": "file",
        "gcmlimit": str(limit),
        "prop": "imageinfo",
        "iiprop": "url|size|extmetadata",
        "iiurlwidth": "1000",
    }
    d = get_json(api + urllib.parse.urlencode(params))
    out = []
    for page in d.get("query", {}).get("pages", {}).values():
        info = (page.get("imageinfo") or [None])[0]
        if not info:
            continue
        md = info.get("extmetadata", {})
        lic = re.sub(r"<[^>]+>", "", md.get("LicenseShortName", {}).get("value", "")).strip()
        if not licence_ok(lic):
            continue
        author = re.sub(r"<[^>]+>", "", md.get("Artist", {}).get("value", "unknown")).strip()
        out.append(
            {
                "url": info.get("thumburl") or info["url"],
                "landing": info.get("descriptionurl"),
                "author": author[:120] or "unknown",
                "licence": lic,
                "title": page.get("title", ""),
                "source": "wikimedia",
            }
        )
    return out


def save_candidates(slug: str, rows: list[dict]) -> int:
    dest = RAW / slug
    dest.mkdir(parents=True, exist_ok=True)
    saved = 0
    for i, row in enumerate(rows):
        try:
            blob = get(row["url"])
        except Exception as exc:  # a dead link is normal in both APIs
            print(f"  [{slug}] {i}: download failed: {exc}")
            continue
        try:
            im = Image.open(io.BytesIO(blob))
            w, h = im.size
            if min(w, h) < 500:
                print(f"  [{slug}] {i}: too small {w}x{h}")
                continue
            im = im.convert("RGB")
        except Exception as exc:
            print(f"  [{slug}] {i}: not an image: {exc}")
            continue
        name = f"{i:02d}-{hashlib.sha1(blob).hexdigest()[:8]}.jpg"
        (dest / name).write_bytes(blob)
        row["file"] = str(pathlib.Path("raw") / slug / name)
        row["bytes"] = len(blob)
        row["size"] = f"{w}x{h}"
        saved += 1
    tmp = ASSETS / "_candidates.json"
    data = json.loads(tmp.read_text(encoding="utf-8")) if tmp.exists() else {}
    existing = data.setdefault(slug, [])
    seen = {r.get("url") for r in existing}
    fresh = []
    for r in rows:
        if not r.get("file") or r.get("url") in seen:
            continue
        seen.add(r.get("url"))
        fresh.append(r)
    existing.extend(fresh)
    tmp.write_text(json.dumps(data, ensure_ascii=False, indent=1), encoding="utf-8")
    return saved


def convert(slugs: list[str] | None) -> int:
    """Raw candidate -> 640x480 cover WebP. The chosen file is <slug>.jpg (picked by a human/agent)."""
    done = 0
    if slugs:
        dirs = [RAW / s for s in slugs]
    elif RAW.is_dir():
        dirs = sorted(p for p in RAW.iterdir() if p.is_dir())
    else:
        print(f"no raw candidates directory: {RAW}")
        return 0
    for slug_dir in dirs:
        slug = slug_dir.name
        chosen = slug_dir / "chosen.jpg"
        if not chosen.exists():
            continue
        im = Image.open(chosen).convert("RGB")
        target = (640, 480)
        ratio = max(target[0] / im.width, target[1] / im.height)
        im = im.resize((round(im.width * ratio), round(im.height * ratio)), Image.LANCZOS)
        left = (im.width - target[0]) // 2
        top = (im.height - target[1]) // 2
        im = im.crop((left, top, left + target[0], top + target[1]))
        out = ASSETS / f"{slug}.webp"
        im.save(out, "WEBP", quality=78, method=6)
        done += 1
        print(f"{slug}: {out.name} {out.stat().st_size // 1024} KB")
    return done


def write_manifest() -> None:
    cand = ASSETS / "_candidates.json"
    rows = json.loads(cand.read_text(encoding="utf-8")) if cand.exists() else {}
    manifest, credits = {}, ["# Photo credits", "",
                             "Free-licensed photos, resized to 640×480 WebP. Share-alike licences are refused.",
                             ""]
    for slug, items in rows.items():
        chosen = RAW / slug / "chosen.jpg"
        pick_file = RAW / slug / "pick.json"
        if not chosen.exists():
            continue
        pick = json.loads(pick_file.read_text(encoding="utf-8")).get("pick") if pick_file.exists() else None
        picked = next((r for r in items if pathlib.Path(r["file"]).name == pick), None) \
            or next((r for r in items if (RAW / slug / pathlib.Path(r["file"]).name).exists()), None)
        if not picked:
            continue
        manifest[slug] = {k: picked.get(k) for k in ("author", "licence", "source", "landing", "title")}
        credits.append(
            f"- **{slug}** — {picked['title'] or 'photo'} · {picked['author']} · "
            f"{picked['licence']} · [source]({picked['landing']})"
        )
    MANIFEST.write_text(json.dumps(manifest, ensure_ascii=False, indent=1), encoding="utf-8")
    CREDITS.write_text("\n".join(credits) + "\n", encoding="utf-8")
    print(f"manifest: {len(manifest)} dishes; credits: {CREDITS.relative_to(ROOT)}")


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--source", choices=["openverse", "wikimedia"])
    ap.add_argument("--dish")
    ap.add_argument("--query")
    ap.add_argument("--category")
    ap.add_argument("--limit", type=int, default=8)
    ap.add_argument("--convert", action="store_true")
    ap.add_argument("--slug", action="append")
    ap.add_argument("--manifest", action="store_true")
    a = ap.parse_args()

    if a.convert:
        return 0 if convert(a.slug) >= 0 else 1
    if a.manifest:
        write_manifest()
        return 0
    if not (a.source and a.dish):
        ap.print_help()
        return 2

    rows = (
        openverse(a.query or a.dish.replace("-", " "), a.limit)
        if a.source == "openverse"
        else wikimedia(a.category or f"Category:{a.dish}", a.limit)
    )
    print(f"{a.dish}: {len(rows)} licensed candidates")
    n = save_candidates(a.dish, rows)
    print(f"{a.dish}: saved {n} -> {RAW / a.dish}")
    return 0 if n else 1


if __name__ == "__main__":
    sys.exit(main())
