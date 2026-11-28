# HANDOFF — Cooker design system, for copying into another app

Read this top to bottom, then follow §8 (copy checklist). Everything here is what actually
ships in `D:\Ai\projects\cooker\web\index.html` (2 968 lines, single file, no build step) and was
verified in Chromium at 390×844 against the running server.

The other app is expected to have its own screens and logic. **Copy the surface, not the business
logic** — see §11.

---

## 1. TL;DR

| What | Where | Why it matters |
|---|---|---|
| Theme (paper/stickers) | `web/index.html`, block `/* ===== theme: Стікери (warm Scandi paper) ===== */` | the whole look: tokens, cards, type |
| Contrast fixes | block `/* ===== theme-fixes: measured contrast + chrome (motion2 audit) ===== */` | 5 measured WCAG repairs, keep them |
| Motion tokens + press | block `/* ===== motion system (tokens + audited press/sheet/tick/toast) ===== */` | durations, easings, press, skeleton |
| 8 motion modules | block `/* ===== motion2 modules (8 independent files, merged) ===== */` + `web/motion2/*.css` | route, cards, check, sheet, numbers, receipt, load, nav |
| Paper fix | block `/* ===== paper fix: ... ===== */` | **the bug you will hit if you skip it** (§9.1) |
| Photos | `tools/fetch_photos.py`, `web/assets/dishes/` | free-licensed dish images, WebP + credits |
| Auth (if TG Mini App) | `crates/cooker-server/src/auth.rs`, `api.rs` | initData, admin bearer, no stale-token dead-end |

Blocks are delimited by these `/* ===== ... ===== */` markers, in that order, in one `<style>`.
Copy by **marker**, never by line number — the file grows.

---

## 2. The look in one paragraph

Warm cream paper with a dotted grid, everything drawn as a cut paper sticker: 2 px ink border,
3 px radius, hard **10 px offset ink shadow**, and a hand tilt of −1.2° (every second card tilts the
other way, +0.8°). Type is Trebuchet for body and a heavy rounded display face for headings. Accent
is burnt terracotta, secondary is sage olive, ink is near-black blue-grey. Nothing is glassy, nothing
blurs, no gradients except the cover art. Motion is slow-paper: 90 ms press, 180 ms settle, 320–340 ms
sheets, one thing at a time.

---

## 3. Tokens (copy verbatim)

```css
:root{
  color-scheme:light;
  --bg:#f6f1e7; --bg2:#efe8da;
  --cream:#f6f1e7; --paper:#fffaf0; --sand:#e8dfcc;
  --ink:#22252a; --muted:#565a50; --dim:#6b6f63;
  --sage:#6b7f5e; --sage-dk:#4f6044; --terra:#c4643f; --terra-ink:#a9502c;
  --acc:#a9502c; --acc2:#c4643f; --acc-ink:#fffaf0;
  --violet:#6b7f5e; --danger:#a33a24;
  --line:#22252a; --glass:transparent;
  --shadow:10px 10px 0 #22252a;
  --body:"Trebuchet MS",Verdana,"Segoe UI",sans-serif;
  --display:ui-rounded,"Segoe UI Black","Arial Black",Arial,sans-serif;
  --tabbar:79px;
}
body{
  font-family:var(--body); font-size:17px; line-height:1.55; color:var(--ink);
  background:radial-gradient(rgba(34,37,42,.075) 1px,transparent 1.2px) 0 0/22px 22px,var(--cream);
  -webkit-font-smoothing:auto;
}
```

**Contrast, measured on the live DOM** (do not "improve" these back): muted text `#565a50` on
`#f6f1e7` = **6.0:1**; `--dim` `#6b6f63` on paper = 4.6:1 (only for ≥14 px); disabled primary was
2.14:1 → raised to 5.33:1; skeleton edge 1.95:1 → 4.95:1; focus outline 3 px `#a9502c` = 4.82:1.
`#6b6f63` on peach `#f9ebde` fails at 4.40:1 — that is why the date line uses `--muted`.

Typography scale: page title 33 px / 900 / −.025em; card title 17 px / 900; body 17 px; meta
12.5–13 px; eyebrow 13 px, letter-spacing .1em, uppercase, `--muted`.

---

## 4. Core components (markup shape)

```html
<main id="app">
  <div class="screen">                     <!-- one per route, gap:18px -->
    <header class="page-head"><h1>Заголовок</h1><p class="sub">підпис</p></header>

    <a class="card hero-card" href="#">
      <div class="cover"><span class="emoji">🍳</span><img class="photo" src="/assets/…webp" alt=""></div>
      <div class="hero-body"><div class="hero-meta"><span class="tag acc">Солоне</span></div>
        <h2>Назва</h2><span class="go">Дивитись →</span></div>
    </a>

    <section class="card pad"><h2 class="card-title">…</h2></section>

    <div class="grid">                     <!-- recipe grid -->
      <a class="card rcard" href="#"><div class="cover">…</div>
        <div class="rcard-body"><h3>Назва</h3><div class="meta">~30 хв · 4 порції</div></div></a>
    </div>

    <div class="card plan"><div class="plan-row">…</div></div>
    <div class="card group"><div class="group-head"><h2>Овочі</h2><span class="group-count">5</span></div>
      <div class="s-item"><button class="check on"><span class="box">✓</span></button>
        <div class="s-main"><span class="s-name">…</span><span class="s-qty">…</span></div>
        <button class="pantry"><span class="sw"></span><span>є вдома</span></button></div>
    </div>

    <button class="btn primary">Дія</button>
    <button class="tool"><span class="ico">✨</span><span>…</span><span class="chev">›</span></button>
  </div>
</main>
<nav class="tabs"><a class="tab" data-tab="today" aria-current="page">…</a></nav>
<div id="sheets"></div><div id="toasts"></div>
```

Rules that make it look right:

- **One card rule, everywhere.** `.card{position:relative;background:var(--paper);border:2px solid
  var(--ink);border-radius:3px;box-shadow:10px 10px 0 var(--ink);transform:rotate(var(--tilt,-1.2deg))}`.
  Alternate tilt: `.rcard:nth-child(2n),.qa:nth-child(2n){--tilt:.8deg}`.
- **No blur, no glass, no grey borders.** Border is always ink; separators are `1px solid
  rgba(34,37,42,.12)` or `2px dotted rgba(34,37,42,.3)` (the `.subhead` style).
- **Corners of the sticker**: `.hero-card::after` is the "сьогодні" sticker (rotate 5°, 3 px shadow).
  Use it for ≤1 badge per screen.
- **Buttons**: `.btn` 48 px min-height, 2 px ink border, **radius 3 px**, display face 900/16 px,
  `box-shadow:5px 5px 0 var(--ink)`; `:active{transform:translate(2px,2px);box-shadow:3px 3px 0}`
  (the slab collapses instead of scaling). `.btn.primary` = `--terra-ink` bg + `--paper` text;
  `.btn.ghost` = paper bg + ink text; `.btn.danger` = `--danger` bg + paper text.
  `.iconbtn` = 44×44, paper, 2 px ink, `3px 3px 0`.
- **Inputs**: `.input` 50 px, 2 px ink border, radius 3 px, `--cream` background,
  `box-shadow:inset 3px 3px 0 rgba(34,37,42,.08)`; focus keeps the inset and adds
  `0 0 0 3px var(--terra)`.
- **Check circle**: `.check .box` 28 px, `border-radius:50%`, 2 px ink, paper fill;
  `.on` = sage fill, `inset 0 0 0 2px var(--paper)` ring + `2px 2px 0` slab, `rotate:-5deg`.
- **Tab bar**: fixed, cream background, `border-top:2px solid ink`, `box-shadow:0 -7px 0 var(--sand)`,
  gap 5 px, `padding: 9px 7px calc(7px + env(safe-area-inset-bottom))`; each `.tab` is a 52 px paper
  card with 2 px ink border and `0 3px 0` slab, 13 px/700 label; active tab = `--sage-dk` background,
  paper text, `translateY(-3px)` and `0 6px 0` slab. `#app` reserves
  `calc(96px + env(safe-area-inset-bottom))`.
- **Sheet**: bottom, paper, 2 px ink border, `border-radius:6px 6px 0 0`; overlay is flat
  `rgba(34,37,42,.45)` with **no blur**; handle 44×4 px ink; title display 900/22 px.
- **Pill**: `--sand` background, 2 px ink border, radius 2 px, display 800/13 px.
- **Empty state**: emoji 34 px + bold title + one muted line + ghost button.

Class inventory (all defined in the theme block): `screen page-head sub eyebrow subhead link card
card-title pill pchip muted-line cover emoji hero-card hero-body hero-meta tag go qa qa-grid
big-money bar bar-top bar-track bar-fill grid rcard rcard-body meta rhero rhero-body seg seg-btn
ing ing-name ing-qty opt steps kbju k cta plan plan-row plan-day plan-dish plan-emoji plan-name
plan-empty plan-x tools tool add-form add-btn group group-head group-count s-item check box s-main
s-name s-qty pantry sw capture cap-ico r-list receipt store-dot r-main r-right detail item-ed
item-ed-row input chip chips search tabs tab overlay sheet handle sheet-title sheet-sub sheet-body
sheet-p sheet-btns pick pick-list empty sk toast demo-badge iconbtn topbar btn`.

---

## 5. Motion — copy the contract, not just the CSS

Files: `web/motion2/{route,cards,check,sheet,numbers,receipt,load,nav}.css` + `theme-fixes.css`,
plus tokens from `web/motion/tokens.css`. All are inlined into `index.html`; read the `.md` next to
each CSS (`route.md`, `cards.md`, `check.md`, `sheet.md`, …) for the hook notes.

Durations (tokens): `--motion-instant:80ms --motion-press:90ms --motion-quick:120ms
--motion-base:180ms --motion-slow:350ms --motion-dur-sheet:340ms`; easings
`--motion-ease-press:cubic-bezier(.2,.8,.2,1)`, `--motion-ease-enter:cubic-bezier(.22,1,.36,1)`,
`--motion-ease-exit:cubic-bezier(.3,0,1,1)`, `--motion-ease-sheet:cubic-bezier(.32,.72,0,1)`.
Stagger 16–22 ms, capped at 242 ms.

**The JS writes hooks; CSS never guesses.** Minimal set the app must fire:

| hook | host | when |
|---|---|---|
| `.screen.is-enter` + `#app.m-route{m-route-fwd\|back}` | screen / app | **only when the route key changes**, not on every render; remove at +260 ms |
| `data-tap="check|uncheck|pantry"` | the shopping row **rebuilt by the same render** | set before `render()`, consumed once inside the row builder |
| `.overlay.is-open` → `.is-closing` | sheet | add synchronously after append; on close swap class and remove the node at +210 ms |
| `.toast.is-open` → `.is-leaving` | toast | `is-leaving` at 2600 ms, node removed at 2800 ms |
| `is-loading` / `is-done` | action button | around the awaited request; `is-done` removed at +140 ms |
| `is-scanning` / `is-ok` / `is-fail` | screen root | around OCR |
| `--tab-index` | `.tabs` | in `setActive()`; the ink indicator slides by it |
| `is-scrolled` | `body` | scrollY > 8 |

Five rules (measured, not taste):

1. Animate **transform and opacity only**. Measured at 4× CPU throttle, 390×844: 80 elements animating
   transform+opacity → **0 % dropped frames**; 80 elements animating `box-shadow` → **38.5 %**; 40
   elements animating `width` → **24.4 %**. `box-shadow`, `width`, `height`, `top/left` are banned.
2. **Never animate on mount if the node is rebuilt.** If your framework re-renders the list on every
   tap, keyframes restart on every tap and the app feels broken. Either key motion to a per-tap marker
   (Cooker's `data-tap`) or animate a node that survives the render.
3. ≤3 animated elements at once; entrance stagger only on a route change.
4. `prefers-reduced-motion: reduce` must also zero `animation-delay` — Cooker's first bug was cards
   staying at `opacity:0` for up to 248 ms because only the duration was overridden.
5. Provide a kill switch `html[data-motion="off"]` that turns every module into `animation:none`.

Do **not** animate inside `overflow:auto` containers (sheet body), and never put `will-change` on
rotated cards — it pins a compositor layer per card.

---

## 6. Photos (free, licensed, offline)

`tools/fetch_photos.py` (no API key):

```bash
python tools/fetch_photos.py --source openverse --dish borshch --query "borscht red beet soup"
python tools/fetch_photos.py --source wikimedia --dish syrnyky --category "Category:Syrniki"
python tools/fetch_photos.py --convert     # raw/<slug>/chosen.jpg -> 640×480 WebP q78
python tools/fetch_photos.py --manifest    # manifest.json + CREDITS.md
```

Filters: CC0 / PDM / plain CC-BY only, **share-alike refused** (verify by re-reading `manifest.json`
licences after a harvest — one BY-SA slipped in from a pre-fix run and had to be replaced).

Picked photos are reviewed on a contact sheet before conversion — the free pool contains good shots
and junk, roughly half each. Result: 44 of 46 dishes, 1.5 MB total, ~25–35 KB each.

Markup: photo **under** the ink overlay, emoji stamp as fallback, class flips only on `load`:

```html
<div class="cover"><img class="photo" src="/assets/dishes/slug.webp" loading="lazy" decoding="async" alt=""><span class="emoji">🍳</span></div>
```
```css
.cover .photo{position:absolute;inset:0;width:100%;height:100%;object-fit:cover;z-index:0}
.cover.has-photo .emoji{display:none}
```
```js
img.addEventListener('load', () => cover.classList.add('has-photo'));
img.addEventListener('error', () => img.remove());
```

Server route (axum 0.8, ~25 lines, `GET /assets/{*path}`): reject `path.contains("..")`, map
extension → mime, `Cache-Control: public, max-age=604800, immutable`. HTML itself must be
`no-store` (§7.3).

---

## 7. Auth (only if the target is a Telegram Mini App)

Three things Cooker learned the hard way:

1. **initData has two valid HMAC variants.** Bot API 8.0 adds `signature`; some clients include it in
   the data-check-string, some do not. Compute both and accept either, otherwise one platform's
   users cannot log in. Exclude `hash` always; `auth_date` window ±1 day.
2. **Admin token as a plain bearer.** A configured secret accepted directly in
   `Authorization: Bearer …` (Console project's `ADMIN_TOKEN` pattern) means a phone/PC link works
   without a token exchange, `curl` works, and scripts work.
3. **No silent fallback to fake data, and no stale-token dead-end.** Cooker used to drop to 12 mock
   rows on any failed fetch — the owner saw a working app with the wrong content and no photos.
   Behaviour now: 401 → drop the stored token → retry initData (Telegram injects it up to ~3 s late,
   so retry 12×250 ms and again on `visibilitychange`) → only then show a login form. Serve the HTML
   with `Cache-Control: no-store, must-revalidate` so a WebView cannot restore an old build.

---

## 8. Copy checklist

1. Take the four `<style>` blocks by marker (§1) into the new app's single stylesheet, in the same
   order. Delete any pre-existing dark/glass theme first — the paper theme assumes it is the only one.
2. Reuse the class names from §4 as-is. Build one screen, look at it at 390×844 before writing others.
3. Copy `web/motion2/*.css` verbatim; wire the hooks from §5 in your render path. Start with
   `is-enter` + `data-tap` + sheet `is-open/is-closing`; those three carry 80 % of the feel.
4. Add photos: run `fetch_photos.py`, review a contact sheet, pick, convert, and ship `/assets`.
5. If Telegram: port the three points from §7.
6. Verify with §10. Do not declare done from a screenshot alone.

---

## 9. Pitfalls that actually bit (in order of pain)

1. **An inset `::before` slab eats the card's paper.** `cards.css` draws the shadow slab as
   `.card.rcard::before{inset:0;z-index:-1;background:var(--ink);transform:translate(10px,10px)}`.
   On a dark theme it is invisible; on paper it paints **above the card's own background** (negative
   z-index children paint above the parent background, not below), so every title becomes ink-on-ink.
   Fix that ships: `.card.rcard::before,.card.hero-card::before{display:none}` + the theme's
   `box-shadow` already draws the slab; press state compensates with `box-shadow:8px 8px 0`.
2. **Keyframe replay on re-render.** Checkboxes and toasts re-fired their entrance on every tap
   because the list was rebuilt. Fix: per-tap marker attribute, consumed once (see §5).
3. **`line-clamp:2` truncates real dish names** ("Куриные ножки в…"). 3 lines is the working value
   at 15.5 px in a 150–170 px column.
4. **`prefers-reduced-motion` without `animation-delay:0`** leaves elements invisible (§5 rule 4).
5. **Fixed tab bar + animated ancestor transform** detaches the bar mid-transition. Animate the
   screen's children, never `#app` itself.
6. **Stale build in a WebView** looks exactly like a broken feature. `no-store` on HTML, immutable on
   assets.
7. **Free photo licences**: share-alike and non-commercial are traps for a shipped app; filter at
   fetch time and assert after (`manifest.json`), not by eye.

---

## 10. Verification recipe (what "done" means)

```bash
curl -sD- -o /dev/null <url>/ | grep -i cache-control          # no-store on HTML
curl -s -o /dev/null -w "%{http_code}\n" <url>/assets/...webp   # 200, image/webp
curl -s --path-as-is -o /dev/null -w "%{http_code}\n" <url>/assets/../../.env   # 404
```
In the browser at 390×844 with cache disabled:
- tap a row: `row.dataset.tap` present, `row.getAnimations()` shows 3 one-shots, a second render shows **0**;
- change route: `.screen.is-enter` + `#app.m-route*`, `getAnimations()` all `finished` < 250 ms;
- open/close a sheet: `is-open` → `m-sheet-in 0.32s`, then `is-closing`, node gone at +210 ms;
- toast: `is-open` → `0.18s`, `is-leaving` at 2.6 s;
- photos: `document.querySelectorAll('.cover.has-photo').length` grows with scroll (lazy), and a
  dish without a file keeps its emoji.

---

## 11. What NOT to copy

- Cooker's vault parsing, shopping merge, OCR sidecar, plan model, receipts — business logic.
- `MOCK`/`demoApi` data (§7.3 explains why it is poison in production).
- The `?demo=1` badge and demo mode (useful while designing, remove before shipping).
- Ukrainian/Russian copy: keep the layout, translate the strings (the display face has no Cyrillic
  fallback problems, but check your language's letter widths at 33 px).
- `web/variants/*` (six rejected design directions) and `web/kit/*` (component catalogue) — reference
  material only.

---

Source of truth: `D:\Ai\projects\cooker\web\index.html`; per-module notes in `web/motion2/*.md`;
motion rules and measurements in `web/motion2/{RULES.md,CONTRACT.md}`; integration evidence in
`reports/integration-2026-11-28.md`; live screenshots in `reports/screens/`.
