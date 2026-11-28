# motion2 — JS hook contract

CSS modules **consume** `is-*` classes only; JS owns every toggle. `web/index.html`
is never edited by a module. `html[data-motion="off"]` (`RULES.md`) makes all hooks no-ops.

| hook | host | add — exact moment | remove — exact moment |
|---|---|---|---|
| `is-enter` | first-paint `.screen` from `renderRecipes()`/`renderRecipe()` | same task as `replaceChildren`, before first paint | on `animationend` of that entrance; never re-add on filter/tap |
| `is-open` | `.overlay` (sheet) | synchronously after `sheetsEl.append(overlay)` — not in rAF | on dismissal, replaced by `is-closing` |
| `is-closing` | `.overlay` | on close, replacing `is-open`; keep dialog/focus alive | remove overlay, key listener, restore focus at +200 ms |
| `is-armed` | danger confirm button | first tap (JS also swaps the label) | second tap, cancel or close (max 4 s) |
| `is-leaving` | `.toast` | at 2660 ms by the toast timer | node removed at 2800 ms |
| `is-scrolled` | `body` or `.page-head` | on `scroll` once past the header threshold | on scroll back to top |
| `is-sheet-open` | `body` or `.tabs` | in `openSheet`, before its append | in `close()`, after the sheet leaves |
| `is-loading` | `.m-load-btn` | generate/sync click | when the request resolves |
| `is-done` | `.m-load-btn` | after the progress wipe | timer at +120 ms |
| `is-curled` | `.m-load-pull-tab` | pull gesture past threshold | on release/reset |
| `is-rolling` | `.m-numbers-money` | after new text is written, `data-old` set first | on `animationend`, before the next update |
| `is-scanning` | `.m-receipt` (receipts screen) | when OCR starts | when results or error land |
| `is-ok` | `.m-receipt` | after a new receipt is unshifted | on `animationend` |
| `is-fail` | `.m-receipt` | when capture/OCR fails | after two 200 ms cycles |
| `is-tearing` | the `.receipt` row being deleted | before the delete animation, row still in flow | node removed on `animationend` (240 ms) |
| `m-route`, `m-route-fwd`, `m-route-back` | `#app` | one frame before the screen swap in `render()`, only when the route key changed | timer at +260 ms |
| `m-route-out` | the leaving `.screen` | same frame, before `app.append(el)` | with that node at +90 ms |

1. A module may **not** invent a hook: append a row here (host, add, remove) first.
2. One-shot hooks are added once per mounted node; re-trigger only via remove → reflow → add.
3. Under kill switch hooks still toggle, CSS is a no-op, nothing stays at `opacity:0`, focus rings stay.
4. Duration/easing/stagger come from `web/motion/tokens.css`; never from a hook.
5. Hooks signal motion, not business state — model classes and ARIA remain JS-owned.
