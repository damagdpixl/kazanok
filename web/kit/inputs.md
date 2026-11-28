# Input/search/chip kit — Cooker

CSS-only components in `inputs.css`, demo in `inputs-demo.html`. Prefixes: `.ck-in-*` (fields), `.ck-chip-*` (chips), `.ck-seg-*` (segmented control). No JS, no fonts/images/network. All controls ≥44 px, keyboard focus via `:focus-visible`.

| Pattern | Component | Source | Author | Licence | Adaptation |
|---|---|---|---|---|---|
| Search + CSS icon + clear | `.ck-in-search` | [alexruix/slippery-frog-10](https://uiverse.io/alexruix/slippery-frog-10) | Alex Ruiz (@alexruix) | MIT | Icon drawn with borders; clear is a `type=reset` button shown via `:has(:not(:placeholder-shown))` |
| Numeric quantity + steppers | `.ck-in-qty` | [vinodjangid07/pretty-octopus-33](https://uiverse.io/vinodjangid07/pretty-octopus-33) | Vinod Jangid (@vinodjangid07) | MIT | Native `number` spinner enlarged to a 44 px target; unit label alongside |
| Segmented control | `.ck-seg` | [Pradeepsaranbishnoi/slimy-warthog-37](https://uiverse.io/Pradeepsaranbishnoi/slimy-warthog-37) | Pradeep Saran (@Pradeepsaranbishnoi) | MIT | Radio + label pair, `:checked` fills with the Cooker accent, focus ring on the label |
| Removable chips | `.ck-chip` | [mihocsaszilard/rare-fox-73](https://uiverse.io/mihocsaszilard/rare-fox-73) | Szilard Mihocs (@mihocsaszilard) | MIT | Pill surface from the source card, 44 px `×` button with `aria-label` |
| Inline add-product row | `.ck-in-add` | [Yaya12085/yellow-goat-62](https://uiverse.io/Yaya12085/yellow-goat-62) | Yaya12085 | MIT | Form row: text field + round unit button + accent submit button |
| Select / date field | `.ck-in-field` | [Javierrocadev/nasty-jellyfish-18](https://uiverse.io/Javierrocadev/nasty-jellyfish-18) | Javier Rocamora (@Javierrocadev) | MIT | Same surface/radius as text inputs; CSS chevron, date picker indicator transparent overlay |

Licence basis: Uiverse states "All content (UI elements) on this site are published under the MIT License" (https://uiverse.io/). Each component header in `inputs.css` repeats source, author and licence.

## Rejections

- freefrontend.com/css-input-text and freefrontend.com/css-tags snippets link to CodePen posts with no explicit licence — skipped per "unclear licences".
- Uiverse `Galahhad/breezy-wolverine-23` (search) carries a long inline SVG and a `/` shortcut kbd that needs a keydown listener — over the 40-line/JS-free budget.
- Uiverse `Javierrocadev/chatty-ladybug-95` (form) is Tailwind-only — would add utility-class dependencies instead of standalone CSS.

## Known limits

- Shortcut: the stepper uses the browser's native number spinner, so its +/- look varies by browser; upgrade to JS buttons if exact artwork is required.
- The search clear button is a form `type=reset`; it resets every field in its form (demo keeps it in a dedicated form).
- Shortcut: chip `×` and the add-row buttons are presentational in the CSS-only demo; the host app supplies their handlers.
