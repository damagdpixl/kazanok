# Receipt motion (motion2)

Load `receipt.css` after the app CSS. Add class `m-receipt` to the receipts screen
and the receipt-detail screen. Everything else is a state class; no app JS is added.
`receipt-demo.html` is the clickable 390px reference (demo JS only).

## Hooks

| Hook | Where | What it does |
| --- | --- | --- |
| `.m-receipt.is-scanning` | receipts screen | Capture keeps its dashed frame; `::before` dash travels 12px, `::after` 2px beam sweeps vertically, `.sub::after` shows three ink dots — all 1.6s loops. |
| `.m-receipt.is-ok` | receipts screen | First `.r-list > .receipt` (new receipts are unshifted) reveals once: `clip-path: inset(0 0 100% 0)` → full + 6px settle, 340ms. |
| `.m-receipt.is-fail` | receipts screen | Capture shakes ±4px, 2 cycles × 200ms; `.cap-ico::after` stamps "ПОМИЛКА", scale 1.2 → 1 in 200ms. |
| `.receipt.is-tearing` | the row being deleted | Two absolutely positioned paper halves (jagged `clip-path`) split ±10px and fade in 240ms; content fades too. |
| `.m-receipt-count` | detail `.total-card .big-money` span | Counts up once, 340ms. Set `style="--m-receipt-target:187"` (integer zł); keep the formatted text / `aria-label` for readers. |

Default (no hook): `.r-list > .receipt` rows enter at first paint, 220ms row-in,
20ms stagger per row, capped at 12 rows / 220ms total delay.

## Keeping list height stable during the tear

The tear touches only absolutely positioned pseudo-elements (`inset` left/right 0,
`height:50%`) and child opacity. Never set `height`, `padding`, `margin`, `border`
or `display:none` on `.receipt.is-tearing`: the row stays in flow at full height
until the app removes it on `animationend` (240ms). Reduced motion hides the
halves outright, so nothing shifts there either.

## Skipped / risks

- `web/motion2/RULES.md` and `CONTRACT.md` do not exist; used the fallback:
  transform/opacity/clip-path only, ≤320ms except the allowed 1.6s scan loop,
  reduced-motion, `m-receipt-*` prefix. Success is 340ms as specified.
- No JS in the app; no external assets. Decimal places are not animated
  (integer target + " zł" suffix) and `@property` needs a modern browser —
  older engines jump straight to the final number.
- Existing variant `.receipt::after` barcode styling is left alone outside a tear.
