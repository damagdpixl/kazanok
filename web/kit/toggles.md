# Toggles kit — checkboxes, switches, stepper

CSS-only controls for the shopping list. No JS, no webfonts, no images; the only inline graphic is the tick SVG in `.ck-chk-bought`. Link `toggles.css` and copy markup from `toggles-demo.html`.

| # | Class | Pattern | Source | Author | Licence | Lines |
|---|-------|---------|--------|--------|---------|-------|
| 1 | `.ck-chk-bought` | Tactile "bought" checkbox: stroke-drawn tick, pop on check | [uiverse.io/UmangLadha/big-sheep-9](https://uiverse.io/UmangLadha/big-sheep-9) | Umang Ladha | MIT | 12 |
| 2 | `.ck-chk-row` | Shopping row that strikes its name through and dims the quantity | [uiverse.io/JkHuger/warm-panther-74](https://uiverse.io/JkHuger/warm-panther-74) | JkHuger | MIT | 14 |
| 3 | `.ck-sw-pantry` | iOS-style pantry switch; label swaps between "треба купити" and "є вдома" | [uiverse.io/zanina-yassine/afraid-eel-50](https://uiverse.io/zanina-yassine/afraid-eel-50) | Yassine Zanina | MIT | 14 |
| 4 | `.ck-chk-step` | Quantity stepper 1–10; minus/plus are labels for neighbouring radios | [hyperui.dev/…/inputs](https://www.hyperui.dev/components/application/inputs) | Mark Mead | MIT | 13 |
| 5 | `.ck-chk-del` | Delete in two taps: idle → confirm panel → deleted with undo | [uiverse.io/seyed-mohsen-mousavi/warm-dingo-23](https://uiverse.io/seyed-mohsen-mousavi/warm-dingo-23) | Seyed Mohsen Mousavi | MIT | 14 |
| 6 | `.ck-chk-all` | Bulk "select all" master + list; master freezes and overrides row marks while on | [uiverse.io/della11/brave-bulldog-67](https://uiverse.io/della11/brave-bulldog-67) | della11 | MIT | 27 |

Uiverse publishes all elements under MIT (site footer and every element page). HyperUI is MIT (`github.com/markmead/hyperui`).

## What changed from the source

- **Stepper (4)** — the HyperUI quantity input uses Tailwind + Alpine buttons; this is a CSS-only rewrite where each value is a radio and the +/- labels point at the neighbouring radio. Same geometry: 44px ends, tabular centre.
- **Delete (5)** — the source is a danger button; the idle → armed → gone state machine, the in-cell swap and the undo are added. Three radios, so the second tap cannot silently un-check the armed state.
- **Bulk (6)** — the source is a grocery checklist; the master checkbox, the label swap and the row override are added. The master is a visual override: CSS cannot check other inputs.
- **All six** — repainted for the Cooker dark surface, 44px targets, amber `:focus-visible` at 2px, transitions capped at 180ms.

## Limitations

- `.ck-chk-all` is presentational: CSS cannot check other inputs. While the master is on, rows are inert (pointer-events off) and drawn as selected; a real app must persist the bulk state itself.
- No indeterminate master: CSS `:indeterminate` needs the DOM property set by JS, so the demo starts with no rows selected instead of faking a partial state.
- `.ck-chk-del` and `.ck-chk-step` are radio groups. Keyboard: Tab reaches the checked radio, arrows move the state, Space confirms; the visible labels are pointer shortcuts. Deleting is a UI state, not data removal.
- `:has()` is used for the switch chip and the focus rings (Chrome 105+, Safari 15.4+, Firefox 121+). The stepper range is markup-bound: change 1–10 by editing the ten radio groups.

## Rejected

- FreeFrontend `css-checkboxes` / `css-toggle-switches`: cards link to CodePen pens with no stated licence — skipped under the unclear-licence rule.
- Pure CSS (`purecss.com`) stepper, confirm and checkbox patterns: good mechanics, but the terms are a "free to use" grant rather than a named licence, which RULES.md §3 drops; rebuilt from MIT sources instead.
- Uiverse reposts marked "Original Creator … reposted from an external origin" (e.g. `elijahgummer/friendly-wombat-2`): no first-party grant — skipped.
