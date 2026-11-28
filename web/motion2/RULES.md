# motion2 — performance + authoring rules

Measured: `perf-probe.html` (self-contained), CDP `Emulation.setCPUThrottlingRate(4)`, 390×844 @DPR2, HeadlessChrome 158. Throttling verified by a 3M-iteration benchmark (7.0 → 26.9 ms, 3.84×). p50 = median rAF delta; dropped = Σ max(0, round(delta/16.67)−1)/(frames+dropped) = missed vsyncs; median of 3 passes after 1 discarded warm-up. Table: **worse of two independent runs**. If throttling is unavailable the driver uses rate 1, labels the page "unthrottled", and these numbers are not comparable.

| elements | property | p50 frame ms | dropped frames % | verdict |
|---:|---|---:|---:|---|
| 20 | transform + opacity | 16.7 | 0 | PASS |
| 40 | transform + opacity | 16.7 | 0 | PASS |
| 80 | transform + opacity | 16.7 | 0 | PASS |
| 20 | box-shadow | 16.7 | 0 | PASS |
| 40 | box-shadow | 16.7 | 2.2 | PASS |
| 80 | box-shadow | 33.2 | 38.5 | FAIL |
| 20 | width | 16.7 | 9.9 | PASS |
| 40 | width | 16.7 | 24.4 | LIMIT |
| 80 | width | 49.9 | 67 | FAIL |

p50 sits at the 16.7 ms vsync floor; dropped is the signal. Run 2: shadow 80 = 16.1%, width 40 = 0%, width 80 = 24.7%, all transform = 0% — same ranking. No `will-change` in the probe.

## Properties
- Always: `transform`, `opacity` (0% dropped at 80).
- ≤20 elements: `background-color`, `border-color`, `color` (flat only), `box-shadow` blur ≤12px.
- Banned on visible/repeated elements: `width`, `height`, `top/left`, `margin`, `padding`, `font-size`, `filter`, `backdrop-filter`, large blur — change geometry before mount, not during.
- Max 2 properties per animation; never animate `display`/`visibility`.

## will-change
None by default. JS may set transient `will-change:transform,opacity` just before `is-enter`, cleared in the same `animationend`; max 8 elements; never in a CSS rule, on a container, or on a banned property.

## Concurrency
Max 8 animating elements per beat; one hero; ≤4 list rows; ≤20 elements for any non-compositor property; ≤3 loop instances. A new beat cancels the previous one.

## Duration caps
Press 80–90 ms · tick 140 · state 180 · card enter 220 · exit 65–75% of enter (≤160) · sheet 340 = hard ceiling. Enter > exit; `tokens.css` easings only (enter/exit/press/sheet); no new numbers. Never delay state, scroll or focus.

## Stagger
22 ms step, 242 ms cap, ≤12 items, skip offscreen; `--i` → `animation-delay:calc(var(--i)*var(--motion-stagger-step))`; never sync >3 rows.

## Three permitted infinite loops
1. Skeleton shimmer: `background-position`, 1.8 s linear (one group).
2. Busy spinner: `transform:rotate`, 2 s linear (sync / pull).
3. OCR scan: `transform:translateY`, 2.6 s ease-in-out alternate (never `top`).
No other loop; each stops when data arrives or the node leaves the viewport.

## Reduced motion / kill switch
Hard no-motion: loops static, hooks still toggle but CSS is a no-op, nothing stays at `opacity:0` (negative delay), focus rings untouched.

```css
@media (prefers-reduced-motion:reduce){*,*::before,*::after{
  animation-duration:.01ms!important;animation-iteration-count:1!important;
  animation-delay:-1ms!important;transition-duration:.01ms!important;
  transition-delay:0ms!important;scroll-behavior:auto!important}}
html[data-motion=off] *,html[data-motion=off] *::before,html[data-motion=off] *::after{
  animation:none!important;transition:none!important;will-change:auto!important;
  scroll-behavior:auto!important}
html[data-motion=off] :is(.is-enter,.is-open,.is-closing,.is-armed,.is-leaving,.is-scrolled,.is-sheet-open,.is-loading,.is-done,.is-curled,.is-rolling,.is-scanning,.is-ok,.is-fail,.is-tearing){opacity:1!important;transform:none!important}
```

```js
if (matchMedia('(prefers-reduced-motion: reduce)').matches ||
    new URLSearchParams(location.search).has('nomotion'))
  document.documentElement.dataset.motion = 'off';
```
