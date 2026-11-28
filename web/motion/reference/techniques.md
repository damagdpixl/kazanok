# Modern CSS-only motion — Cooker scout (checked 2026-11-28)

Scope: one HTML file, no JS, no assets, 390px Telegram WebView. Support = first fully supported version from caniuse/MDN BCD. Mini Apps run in the client WebView (docs.telegram-mini-apps.com/platform/about), so on iOS the Safari/WebKit row is the hard floor. Copyable patterns: freefrontend.com/css-scroll-driven/, freefrontend.com/view-transition-api/, uiverse.io/tags/css%20animation.

| # | Technique | What it buys in THIS app | Support today (Chrome/Safari/Firefox; iOS) | Fallback | Risk | Sketch |
|---|---|---|---|---|---|---|
| 1 | `animation-timeline: view()` | Recipe grid cards and Today spend card sharpen as they enter the scrollport | 115 / 26 / 159; iOS 26 | No animation; content already visible | Silent ignore; base `opacity:0` = blank cards; reduced-motion duration clamp does not stop scrubbing | S1 |
| 2 | Same-document View Transitions | Recipe list → detail: gradient cover morph into `.rhero` | 111 / 18 / 144; iOS 18 | Instant route swap (today's behavior) | Needs `document.startViewTransition()` (JS) and stable DOM; app replaces all of `#app` | S2 |
| 3 | `@property` registered custom props | Today `big-money` count-up + spend bars; Shopping completion ring | 85 / 16.4 / 128; iOS 16.4 (Baseline 2024) | Final value declared as CSS base — unregistered animation just snaps | If the only number is a CSS counter, old WebView can show 0; keep real text in DOM | S3 |
| 4 | `linear()` easing | Shape the OCR sweep / progress fill; a few-% settle on sheet entry | 113 / 17.2 / 112; iOS 17.2 (Baseline widely available 12/2023) | Standalone timing-function longhand with cubic-bezier before it | Shorthand `animation: ... linear(...)` is dropped whole; PRINCIPLES.md forbids springy overshoot on controls | S4 |
| 5 | `:has()` state motion | Shopping group count warms when any `.check.on`; recipe CTA disabled dims KBJU | 105 / 15.4 / 121; iOS 15.4 | Rule ignored; aria/DOM state still correct | Full re-render replaces nodes, so class changes cannot transition; use mount animations or persistent ancestors | S5 |
| 6 | `clip-path` reveals | Bottom-up wipe of recipe hero / Today hero cover — a distinct "dish placed" beat | Basic shapes 24 / 7 / 3.5; iOS 7 (caniuse overall partial for `path()`/`url()`) | Unclipped, fully visible cover | `path()`/`url()` variants not universal; clipping a card cuts its shadow; use `inset()`/`circle()` | S6 |
| 7 | `mask` + `conic-gradient` progress | Hollow completion ring on Shopping; spend donut on Today | Unprefixed `mask-image` 120 / 15.4 / 53 | Static full ring or plain `.bar-fill` | Missing `-webkit-mask-image` on iOS ≤15.3 renders a solid disc (false 100%); animated masks are costly | S7 |
| 8 | `prefers-reduced-motion` off switch | Global clamp already at index.html:367; needs timeline-aware variant | Universal | n/a | Duration `.01ms` alone leaves scrubbed timelines active; set `animation-timeline:none` too | S8 |

Sketches are ≤12-line skeletons, not drop-in code; they assume existing tokens (`--acc`, `--dim`). Container queries (Chrome 105 / Safari 16 / Firefox 110) can scale motion with `cqw`, but this app is a fixed ≤390px column — skipped, no second layout to respond to.

## Sketches

### S1 — scroll entrance (enhancement only)
```css
@supports ((animation-timeline: view()) and (animation-range: entry)) {
  .ck-enter { animation: ck-in linear both; animation-timeline: view(); animation-range: entry 0% cover 35%; }
  @keyframes ck-in { from { opacity: .35; transform: translateY(8px); } to { opacity: 1; transform: none; } }
}
@media (prefers-reduced-motion: reduce) { .ck-enter { animation: none; animation-timeline: none; } }
```

### S2 — view transition (JS-gated, shown for completeness)
```css
/* Requires document.startViewTransition(() => render()) — not available here. */
::view-transition-old(root) { animation: 180ms ease both ck-out; }
::view-transition-new(root) { animation: 220ms ease both ck-in; }
.rhero .cover { view-transition-name: recipe-cover; }
@keyframes ck-out { to { opacity: 0; } } @keyframes ck-in { from { opacity: 0; } }
```

### S3 — registered counter / progress
```css
@property --p { syntax: "<percentage>"; inherits: false; initial-value: 100%; }
.ck-ring { --p: 100%; background: conic-gradient(var(--acc) var(--p), rgba(255,255,255,.07) 0); border-radius: 50%; }
.ck-ring { animation: ck-fill 600ms ease both; }
@keyframes ck-fill { from { --p: 0%; } }
/* For counters: counter-reset: n var(--n); content: counter(n); — keep real text in DOM. */
```

### S4 — shaped timing function (longhand fallback)
```css
.ck-sweep { animation-duration: 1800ms; animation-timing-function: cubic-bezier(.2,.8,.2,1); }
@supports (animation-timing-function: linear(0,1)) {
  .ck-sweep { animation-timing-function: linear(0, .35 30%, .78 70%, 1); }
}
/* Progress only: PRINCIPLES.md forbids springy overshoot on controls. */
```

### S5 — `:has()`-driven state
```css
.ck-group:has(.check.on) .group-count { animation: ck-pop 220ms ease both; }
.cta:has(.btn[disabled]) ~ .kbju { opacity: .6; transition: opacity 150ms; }
@keyframes ck-pop { 50% { transform: scale(1.12); } }
```

### S6 — clip-path wipe
```css
.ck-wipe { animation: ck-wipe 520ms cubic-bezier(.22,1,.36,1) both; }
@keyframes ck-wipe { from { clip-path: inset(0 0 100% 0); } to { clip-path: inset(0); } }
@media (prefers-reduced-motion: reduce) { .ck-wipe { animation: none; } }
```

### S7 — hollow conic ring
```css
.ck-hollow { background: conic-gradient(var(--acc) 62%, rgba(255,255,255,.07) 0); border-radius: 50%; }
.ck-hollow { -webkit-mask-image: radial-gradient(closest-side, #000 76%, transparent 78%);
             mask-image: radial-gradient(closest-side, #000 76%, transparent 78%); }
```

### S8 — timeline-aware reduced motion
```css
@media (prefers-reduced-motion: reduce) {
  .ck-enter, .ck-wipe, .ck-ring, .ck-sweep { animation: none !important; }
  .ck-enter { animation-timeline: none !important; }
  .ck-press, .ck-group, .cta { transition: none !important; }
}
```

## Top 3 for Cooker

1. **clip-path cover wipe (S6)** — recipe detail opening and Today hero: a 520ms bottom-up reveal of the deterministic gradient cover, replacing the generic fade. Fits the "paper sheet, no bounce" personality; animation starts on node creation, so it survives `render()`. Old WebViews: nothing breaks — basic shapes work since Safari 7 / Chrome 24; never use `path()`/`url()` here.
2. **`@property` progress + count (S3)** — Today spend card (bars fill, `big-money` counts up on first load) and Shopping completion ring after a ✓. Progress is one of the few motions PRINCIPLES.md allows to be linear. Old WebViews (iOS ≤16.3): registration ignored, base `--p:100%` shows the final ring; keep the money amount as real DOM text so it can never read 0.
3. **`:has()` state motion (S5)** — Shopping groups: checking any item gives the count pill a single 220ms warmth pulse; recipe detail: disabled CTA dims KBJU without JS. Old WebViews (iOS ≤15.3): selector unsupported → whole rule dropped, so the UI is simply static; aria state and numbers remain correct.

## Do not use here

1. `animation-timeline: view()` as the **only** reveal (`opacity:0` base): Chrome <115 / Safari <26 / Firefox <159 ignore it silently, so iOS ≤18.7 users see blank cards that look broken. Safe only as the S1 `@supports` enhancement over visible content (Chrome guidance also requires checking `animation-range`).
2. Same-document View Transitions: `document.startViewTransition()` is JS, contradicts the one-file/no-JS rule, and fights full `#app` re-renders; iOS <18 / Firefox <144 flash instead of transitioning.
3. `interpolate-size: allow-keywords` / `calc-size()` for auto-height sheets: Chrome 129+, Safari TP only, Firefox none (caniuse 2026-11-28) — ignored means abrupt snap and possible clipping inside `.sheet{max-height:84dvh}`.
4. Unprefixed `mask: conic-gradient(...)` rings: iOS ≤15.3 needs `-webkit-mask-image`; without it the ring is a solid disc, falsely signalling "100% куплено". Declare both prefixes or fall back to `.bar-fill`.

Sources: caniuse.com (MDN BCD, 2026-11-28), developer.mozilla.org (`@property`, `linear()`, `:has()`, view transitions), developer.chrome.com/docs/modern-web-guidance/guides/ui-behaviors/scroll-entry-exit-effects, web.dev/blog/same-document-view-transitions-are-now-baseline-newly-available.
