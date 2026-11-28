# Lottie / motion scout — Cooker (2026-11-28)

Scope: offline Telegram Mini App embedded in the Rust binary; zero runtime network. This scout changed no app file. All 13 LottieFiles detail pages, all 12 JSON URLs below, the licence page and the GitHub/unpkg URLs were fetched with curl and returned HTTP 200 on 2026-11-28.

## Candidates — real bytes (GET, disk bytes; listing metadata matched every fetch)

| Name | Direct JSON URL | Author | Licence | Bytes | Play | Cooker placement |
|---|---|---|---|---|---|---|
| Check mark - Success animation | https://assets-v2.lottiefiles.com/a/66a6fd34-1151-11ee-84f6-2fb2b681b87c/TV0lKXuKyY.json | Victor Winnhed | Lottie Simple | 2 775 | one-shot | Чеки: receipt saved |
| Checkmark Burst | https://assets-v2.lottiefiles.com/a/b9252020-1162-11ee-bba4-474014dc1b7d/9GnerH6BFJ.json | Gene Guy | Lottie Simple | 2 976 | one-shot | План: dish cooked |
| Spoon Loader | https://assets-v2.lottiefiles.com/a/efe2eb70-117f-11ee-a4a6-6ba4ab8846bf/4g8aeizM6p.json | Tanjil Mahmud | Lottie Simple | 6 504 | loop | Рецепт: dish loading |
| Cooking Preloader | https://assets-v2.lottiefiles.com/a/a7e57be4-1175-11ee-b050-07327d6ece3d/ipEba8v2Ey.json | Deepesh Fagna | Lottie Simple | 6 697 | loop | План: generating week |
| Restaurant Food Loading | https://assets-v2.lottiefiles.com/a/b6a540ac-904f-11ee-9286-2bc689aa3dbc/fqObppQ5Jd.json | OumerSualih | Lottie Simple | 7 664 | loop | Рецепт: opening a dish |
| Loading or empty state | https://assets-v2.lottiefiles.com/a/436c41a8-1151-11ee-81e4-ab69365eeb27/8B5HdFVVwK.json | Lumbung Sembayu | Lottie Simple | 7 748 | loop | План: nothing planned |
| Food Prepared - Food app | https://assets-v2.lottiefiles.com/a/985dce44-1164-11ee-b0d6-5348aaee0ccf/nJEThQsE7i.json | Pathange Balaji Rao | Lottie Simple | 8 277 | one-shot | План: dish ready (2 baked WebP) |
| Empty Box Animation | https://assets-v2.lottiefiles.com/a/a134f83a-116e-11ee-9e7f-f7eaf8acce51/4H74piu5Kt.json | Aadesh Kulkarni | Lottie Simple | 10 765 | loop | Покупки: empty list (3 baked WebP) |
| Cooking loader | https://assets-v2.lottiefiles.com/a/dc289eba-1182-11ee-9b7b-df09ac721e7d/KN8a9kQBJW.json | Suhayra Sarwar | Lottie Simple | 11 972 | loop | Покупки: syncing list |
| Scanning Receipt | https://assets-v2.lottiefiles.com/a/47595c4a-1180-11ee-b6b7-5facfa790f30/JGgjhPKZsP.json | Rajan | Lottie Simple | 13 894 | one-shot | Чеки: OCR running |
| Receipt Printing | https://assets-v2.lottiefiles.com/a/9a2ef5e6-2cec-4fe3-a6f6-3e807c407529/UqhtOhXaRB.json | SUM | Lottie Simple | 23 694 | one-shot | Чеки: saved/print |
| Cooking Loop Animation | https://assets-v2.lottiefiles.com/a/5d8f0b2a-1182-11ee-b6f4-17b8e5365ddb/dWFN8014iQ.json | Jenny Sun | Lottie Simple | 336 291 | loop | Onboarding hero (too heavy) |

"Play" = intended use from title/frame count; Lottie JSON has no loop flag, the player decides. Bytes are the smaller of two listing variants; the larger ones are 1.1–1.4×.

## Licence and runtime (read, not assumed)

Lottie Simple License (FL 9.13.21), © 2021 Design Barn Inc., https://lottiefiles.com/page/license : free download/reproduce/modify/publish/distribute/display, commercial OK; any display/publication/distribution and any derivative must be under the same terms; attribution optional but if shown must be visible to end user; no compiling a competing service; AS IS. Every candidate's JSON-LD says this licence.
lottie-web v5.13.0 (MIT), https://github.com/airbnb/lottie-web — raw GitHub and unpkg bytes identical: `lottie.min.js` 305 704 (gzip 76 054), `lottie_light.min.js` 168 394 (gzip 46 410), `lottie_svg.min.js` 242 630, `lottie_light_canvas.min.js` 203 001. `lottie_light` is technically viable offline as a local file, but it is still 168 KB of JS.

## Verdict: vendor 0 JSONs, 0 runtime

Rule: ship Lottie only if the motion is impossible in ≤3 KB of CSS/SVG **and** a player is already paid for. In this app every candidate is a micro-interaction, and the player is the dominant cost: smallest checkmark 2 775 + `lottie_light` 168 394 = 171 169 B raw versus a 1 130 B self-contained CSS/SVG example below — and `web/kit/loaders.css` already covers skeleton, sync, OCR scan, empty bowl and pull refresh. A 40 KB JSON that plays once loses to 2 KB of CSS here: the raw bytes are baked into the Rust binary (no CDN shortcut; `lottie_light` gzips to 46 410 B but still needs the JS), and every extra JS loop is a WebView failure mode. No files were downloaded into `web/motion/lottie/`.

## Offline alternative (15 lines; paste into `web/kit/loaders.css`, not index.html)

```html
<!doctype html><meta name="viewport" content="width=device-width,initial-scale=1">
<style>
/* @component done-tick | source lottiefiles · Lottie Simple License (NOT vendored) | author Victor Winnhed | use receipts: saved, CSS rewrite */
:root{color-scheme:dark;background:#0b0c10;color:#f5f7fb;font:14px system-ui}
.pulse{display:grid;gap:12px;place-items:center;padding:20px}
.tick{width:56px;height:56px;fill:none;stroke:#f5b454;stroke-width:5;stroke-linecap:round;stroke-linejoin:round;stroke-dasharray:40;stroke-dashoffset:40;animation:draw .4s ease-out forwards}
@keyframes draw{to{stroke-dashoffset:0}}
.pan{width:24px;height:24px;border:3px solid rgba(255,255,255,.16);border-top-color:#f5b454;border-radius:50%;animation:spin .9s linear infinite}
@keyframes spin{to{transform:rotate(1turn)}}
@media(prefers-reduced-motion:reduce){.tick,.pan{animation:none}.tick{stroke-dashoffset:0}}
</style>
<div class="pulse">
<svg class="tick" viewBox="0 0 40 40" role="img" aria-label="Збережено"><path d="M8 21l9 9 16-18"/></svg>
<div class="pan" role="img" aria-label="Завантаження страви"></div>
</div>
```

System fonts, inline SVG, no script, no network, reduced-motion safe — matches `web/kit/RULES.md` (CSS-only, no JS-dependent effects, no external images).

## Rejected, with mechanism

1. CDN player (`<script src="https://cdn…/lottie.min.js">`): a runtime network call — impossible offline and an IP leak; vendoring it instead still costs 168 394 B of JS for a 2 775 B tick. Kit rule: no JS-dependent effects.
2. Cooking Loop Animation (336 291 B; 735 frames @24 fps, 7 nested precomps) and Scan a receipt (326 689 B; verified 200): 300× the CSS cost, parse/decompress on every WebView start, no reduced-motion story. Not a micro-interaction.
3. Empty Box Animation (3 base64 WebP bitmaps inside the JSON) and Food Prepared (2): bitmaps baked into the asset cannot be recoloured to the dark/amber kit, blur when scaled, and add decode/memory cost. "Free JSON" is not the same as vector.

Licence was checked, not the blocker: Simple License permits embedding but imposes same-terms distribution; `web/kit/RULES.md` only accepts MIT/ISC/BSD/Apache/CC0, so it would score 0–1 on the kit's licence gate even if size were fine.

## Could not verify

Playback/loop seams were not rendered in a Telegram WebView; "Play" is intent, not observed. No FPS/memory measurement. LottieFiles does not guarantee direct asset URLs are permanent. Only the first JSON variant of "Scan a receipt" was fetched (second variant unverified). Scratch downloads live in `projects/cooker/_scratch/motion/` and are not referenced by the app.

## Licence header to keep if policy ever changes

```
/*
 * <name> — <author>, <lottiefiles detail URL>
 * Lottie Simple License (FL 9.13.21), Copyright © 2021 Design Barn Inc.
 * https://lottiefiles.com/page/license
 * Display/publication/distribution and derivatives must use these same terms;
 * attribution optional; if shown, visible to the end user; provided AS IS.
 */
```
