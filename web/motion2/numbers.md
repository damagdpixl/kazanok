# Numbers & counters motion (`numbers.css`)

CSS-only module, prefix `.m-numbers-*`. No JS in the app, no assets, no network.
Default state = final: every keyframe ends at the readable value; no `opacity:0` end state.

## Hooks

| Hook | Goes on | Motion |
|---|---|---|
| `.m-numbers-money` | `.big-money` total | 220ms roll: old slice (`data-old`) up 8px + fade, new value in from below |
| `.m-numbers-bars` | `.bars` container | 420ms `scaleX(0→1)` grow, 40ms stagger, first paint only |
| `.m-numbers-kbju` | `.kbju` block | 320ms `steps(12)` hand-tally appearance on `b` |
| `.m-numbers-qty` | `.ing-qty` / `.s-qty` span | 90ms scaleY flip on ×2/×4 portions |
| `.m-numbers-tick` | one `.bar` row | 90ms ink flash on the fill's `::after` end cap after a purchase |

## First paint vs update

- **First paint**: the app puts `.m-numbers-bars` / `.m-numbers-kbju` on the container at initial render. CSS runs those keyframes once, no JS motion code.
- **Update**: the app does **not** re-add first-paint classes (that would replay the grow). It writes the new text, then toggles `.is-rolling` (money, with `data-old` set first), `.m-numbers-tick` (updated bar row), or re-adds `.m-numbers-qty`. The class toggle is the only signal CSS gets that a value changed.
- Re-trigger rule: remove the class, force reflow (`void el.offsetWidth`), add it back — the demo does exactly this.

## Honest limit

CSS cannot read new values. `attr(data-old)` can *render* the previous string but cannot calculate or count; the `steps(12)` КБЖУ animation is a hand-tally illusion, not a counter. JS still owns `textContent` for money, КБЖУ, quantities and bar labels, plus the class toggles above. No JS counter was added to the app.

shortcut: no View Transitions / `@property` counting — unsupported in target webviews; upgrade only when all targets support it.
