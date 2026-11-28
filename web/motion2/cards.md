# motion2 / cards — hooks & rules

Load `cards.css` after the app `<style>`. Opt-in layer; no JS in the app.

## Hooks — motion2/CONTRACT.md only
- `is-enter` on `.screen` — first-paint gate for the card stagger and `.ing` reveal; add in `renderRecipes()` / `renderRecipe()` before first paint, remove on `animationend`. Leave it off afterwards or filtering re-runs the stagger.
- `is-exit` on a dismissed `.rcard`; `is-enter` on re-mounted survivors (120ms re-settle); both removed on `animationend` / with the node.
- `is-press` on `.card` — press; `:active` is the extra zero-JS path until the app wires pointer events.
- `is-stagger` + `--i` on rows — `:nth-child` supplies `--i` when no JS runs; an inline `--i` wins.
- Hosts are the existing `.rcard`, `.hero-card`, `.cover .emoji`, `.ing`, `.ing-qty`; every keyframe keeps `--tilt`.

## Replay rule
- Entrance selectors **must** be scoped to the screen-level `.is-enter`: `.is-enter .rcard:nth-child(-n+8)` and `.is-enter .ing-list > .ing`. `replaceChildren()` makes fresh nodes on every filter and every portion tap; unscoped animations replay on every keystroke.
- `.ing-qty` is deliberately **not** scoped: its flip is the feedback for ×1/×2/×4.
- Entrances and settle use `backwards` fill (final state comes from app CSS); only `is-exit` uses `forwards`, so a leaver stays hidden until the DOM removal.
- Delay is `calc(var(--i) * step)`: 20ms card, 14ms qty, 16ms row; `nth-child(n+8)` flattens later delays (max 140/98/112ms). Also works under `html[data-motion=off]` — every hook becomes a no-op.
- Deviations from RULES.md: task-fixed 240ms card enter (not 220) and 20ms card step (not 22); easings come from tokens.css with local fallbacks so the demo runs standalone.

## Search filtering
`fill()` replaces children synchronously. A real exit needs a 90ms hold: add `is-exit` to leavers, `replaceChildren(keep)` at 90ms, then `is-enter` on survivors for 120ms. The demo does this; the app does not (no JS allowed).

## Skipped / limits
- No `box-shadow` transition: the 10px hard shadow is a `::before` ink slab; press moves the card +2px and the slab −2px (apparent 10px → 6px). `.rcard` gets `overflow:visible` so the slab is not clipped; keep the base 2px border/radius identical.
- No empty-state exit, no КБЖУ number tween (plain text; would need JS), no infinite float, no hover rules (phone has no hover).
- `index.html` untouched — add `<link rel="stylesheet" href="motion2/cards.css">` after its `<style>` to enable.
