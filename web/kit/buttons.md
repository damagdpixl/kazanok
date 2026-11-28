# Cooker button kit — attribution & adaptation notes

All six components come from Uiverse element pages. Uiverse states on the element pages: *"All content (UI elements) on this site are published under the [MIT License](https://opensource.org/license/mit)."* Author names below are the names shown on those pages. The CSS in `buttons.css` is adapted, not copied verbatim; the comment above each component is the licence trail and must stay intact.

| Component | Source | Author | Why it fits Cooker | What changed from the original |
|---|---|---|---|---|
| `ck-btn-press` | https://uiverse.io/mi-series/wicked-sloth-7 | Md Mainul Islam Satabddo | Primary recipe CTA: the 4 px drop-and-lift gives a phone tap real physical feedback | Dropped the cursive font, rotate and 5 px shadow lip; kept translate-on-press, switched to Cooker amber vars and added focus ring / reduced motion |
| `ck-btn-quiet` | https://uiverse.io/adamgiebl/rude-bear-14 | Adam Giebl | «Скасувати» in sheets — present but quieter than the amber CTA | Replaced violet 2 px border/inset sweep with amber border and a 44 px inset fill contained to the button; hover only on hover-capable devices |
| `ck-btn-danger` | https://uiverse.io/cssbuttons-io/stupid-impala-51 | cssbuttons.io | «Видалити чек»: destructive intent is visible, the X icon became a native `<details>` two-tap confirm | Removed the sliding 150 px hover icon and fixed widths; rebuilt as `<details>` + confirm button so the second tap is CSS-only, recoloured to muted translucent red |
| `ck-btn-sync` | https://uiverse.io/prikshit_1236/new-owl-91 | X man (@prikshit_1236) | «Синхронізувати з vault» needs a visible in-flight and done state while the file is rewritten | Dropped Poppins, glossy gradients, 3D transforms and the broken CSS-only checkbox reset; kept the bottom progress sweep, now driven by `aria-busy` / `data-state` with a 44 px target |
| `ck-btn-icon` | https://uiverse.io/Jedi-hongbin/modern-sloth-8 | hongbin | 44 px ← back and ✕ close controls in recipe/receipt top bars | Removed fixed 100 px width, white fill and drop-shadow; kept the arrow nudge on hover, now 44×44 px on dark glass with a focus ring |
| `ck-btn-chip` | https://uiverse.io/adamgiebl/shaggy-grasshopper-91 | Adam Giebl | Inline «Додати в список» for ingredients — pill shape matches existing filter chips | Swapped green gradient and decorative glow for the Cooker amber outline; added `aria-pressed` ✓ state and a shallower press shadow |

`ck-btn-sync` was found via the FreeFrontend gallery (https://freefrontend.com/css-buttons/), whose per-gallery snippets do not publish a clear licence line. The gallery links to the Uiverse original, so the kit credits that MIT source instead.

Rejected:
- https://uiverse.io/marcelodolza/stupid-vampirebat-24 — skewed neon-purple "Join" showpiece; fights the flat dark phone UI.
- https://uiverse.io/adamgiebl/lucky-donkey-6 — neumorphic light-surface look; needs a light background to read, so it breaks on Cooker's dark glass.
- https://freefrontend.com/code/2026-11-19-css-arrow-swap-button-with-expanding-circle-hover/ — 220 px expanding hover circle and fixed geometry are desktop-hover showpieces; per-gallery licence is also not stated (its Uiverse original is MIT, but the interaction is the wrong fit).

`buttons-demo.html` opens directly from disk (`@import url('buttons.css')` resolves relative to the file). No JS, no fonts, no images, no network calls at runtime.
