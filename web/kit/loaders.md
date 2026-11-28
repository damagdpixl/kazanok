# Loader / skeleton / empty-state kit — Cooker

CSS-only components in `loaders.css`, demo in `loaders-demo.html`. Prefix `.ck-ld-*`. No JS, no fonts/images/network. Every animation stops under `prefers-reduced-motion` and leaves a readable static frame. Colours are scoped tokens, so the file drops into any dark surface.

| Pattern | Component | Source | Author | Licence | Adaptation |
|---|---|---|---|---|---|
| 3-line skeleton recipe card | `.ck-ld-skel` | [bundui/fat-jellyfish-70](https://uiverse.io/bundui/fat-jellyfish-70) | bundui | MIT | Tailwind pulse card rebuilt as four CSS blocks: 96 px cover + title/meta/meta lines (82/54/36 %), 1.8 s shimmer |
| Month-spend bar | `.ck-ld-bar` | [SteveBloX/wise-moose-53](https://uiverse.io/SteveBloX/wise-moose-53) | SteveBloX | MIT | Centred absolute bar becomes a normal-flow 10 px track; fill width from `--pct`, amber gradient, tabular amount row |
| Sync in progress | `.ck-ld-sync` | [Fernando-sv/quiet-zebra-41](https://uiverse.io/Fernando-sv/quiet-zebra-41) | Fernando-sv | MIT | 36 px/4 px border ring shrunk to 15 px/1.5 px inside a status pill; 2 s rotation, label added |
| Receipt scanning | `.ck-ld-ocr` | [Cksunandh/slippery-gecko-23](https://uiverse.io/Cksunandh/slippery-gecko-23) | Cksunandh | MIT | Receipt card reduced to a 76×96 paper with bars; amber scan beam added over it (2.6 s alternate) |
| Empty state + one CTA | `.ck-ld-empty` | [preet_7613/new-cougar-63](https://uiverse.io/preet_7613/new-cougar-63) | preet_7613 | MIT | Centred minimal-404 stack (art → title → copy) reused; bowl/steam drawn for Cooker and one amber CTA added |
| Pull-to-refresh spinner | `.ck-ld-pull` | [barisdogansutcu/light-rat-32](https://uiverse.io/barisdogansutcu/light-rat-32) | barisdogansutcu | MIT | SVG dashed circle at 24 px with a faint full track; 2 s rotation + 1.6 s dash ease, muted stroke instead of blue, static arc under reduce |

Licence basis: Uiverse publishes all UI elements under the MIT License (https://uiverse.io/). Each component header in `loaders.css` repeats source, author, licence and intended screen.

## Rejections

- freefrontend.com/css-loaders and /css-progress-bars: snippets are CodePen embeds with no explicit per-pen licence — skipped as unclear.
- Uiverse `SouravBandyopadhyay/rude-sloth-38` (hourglass) and `Deri-Kurniawan/popular-stingray-67` (3D cube): skeuomorphic showpieces, rejected by `RULES.md` §1.3 — composited layers, no fit for a one-hand kitchen screen.
- Uiverse `Sophiek9h/black-pug-58` and `imtausef/brown-penguin-16` (retro TV 404s): flashy, light-theme illustrations that pull attention from the next action; the quiet minimal-404 card was used instead.

## Known limits

- Shortcut: no JS, so the app owns the state switch — the skeleton is replaced when data arrives, and `.ck-ld-pull` is shown by the refresh handler rather than by scroll position. Upgrade only if the kit needs self-contained behaviour.
- `.ck-ld-bar` expects `style="--pct:69%"` on the fill (0–100 %); the value is data, not an animation, so the bar is correct on first paint and with animation disabled.
