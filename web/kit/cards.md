# Cooker card kit — provenance

Six harvested patterns, adapted to Cooker's dark glass theme. All code is CSS only, no fonts, images or JS. Every element page below shows **MIT License** in Uiverse's own licence block; source URLs are kept verbatim in each component header in `cards.css`.

| Component | Source | Author | Why it fits Cooker | What changed |
|---|---|---|---|---|
| `recipe-emoji-card` | https://uiverse.io/dovatgabriel/smooth-fish-45 | Gabriel (Uiverse) | Product card with a cover area, title and price → dish cover, name and time/servings in the recipe grid and today's card. | Photo box replaced by an emoji + `--h` hue gradient; white surface → dark glass; 22px radius; hover lift kept. |
| `shopping-row` | https://uiverse.io/naufal_3198/cold-moose-88 | Kepin Kepinn (Uiverse) | Checkbox + label list row is exactly the shopping-list interaction, including the struck-through done state. | Light checklist → dark row; native checkbox restyled to a 44×44 hit target with a 26px box; added leading-checkbox/trailing-quantity split and `font-variant-numeric`. |
| `spend-stat-card` | https://uiverse.io/Yaya12085/silent-donkey-69 | Yaya Mohamed (Uiverse) | Compact label / large number / small note matches the month-spend total on Today and Receipts. | Grey border → Cooker glass surface; amber accent for the delta; value uses tabular numerals. |
| `plan-scroll-strip` | https://freefrontend.com/css-scroll-effects/ (snippet "Horizontal Scrolling with position: sticky", original https://codepen.io/inescodes/pen/KKaowNX) | inescodes (CodePen) | Horizontal scroller for planned dishes; the source's `overflow-x` + sticky/snap idea gives a native, JS-free swipe strip. | Sticky photo deck → `scroll-snap-type: x mandatory` strip of emoji tiles; each item is a 44px-tall button with a 44px emoji well; hidden scrollbar, no photos. |
| `receipt-detail-row` | https://uiverse.io/SivarajRathinam/curly-rabbit-26 | Sivaraj Rathinam (Uiverse) | Accordion header/content pair maps onto a receipt item that expands to show parsed meta. | Radio-driven accordion → native `<details>/<summary>` (still zero JS); rotated chevron kept; added price column and meta chips; 56px summary row. |
| `empty-state-card` | https://uiverse.io/ZstarPanda0210/wise-monkey-27 | Pnda (Uiverse) | Notification card's icon/title/message/action structure is the empty-receipts / empty-search state. | Success card → dashed amber empty state with emoji icon, short Ukrainian hint and a 44px action; green palette → Cooker amber. |

Licence trail: MIT, as displayed on each Uiverse element page (copyright to the author named above). The FreeFrontend roundup labels the sticky-scroll snippet MIT and links to the original CodePen; author credited by CodePen handle because no real name is published there.

## Rejections

- Uiverse `ilkhoeri/red-sloth-16` ("Time lines") and `Cybercom682/empty-wolverine-58` (alerts) — Tailwind-only generated CSS, unreadable as a standalone ≤45-line CSS component.
- FreeFrontend "Trip Invoice Card with Slotted Ticket Effect" (Ritika Agrawal) — depends on remote Cloudinary images, violates the no-assets / no-runtime-network rule.
- Uiverse `MuhammadHasann/fast-badger-70` ("Explosive Growth") — permanent rotating-gradient border animation conflicts with Cooker's reduced-motion rule and adds no list-row value.
