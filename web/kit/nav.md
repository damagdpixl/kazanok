# Cooker navigation kit — source ledger

Six CSS-only patterns harvested from open-source UI elements and adapted to the
dark Cooker surface (`--ck-*` tokens mirror `web/index.html`). No JS, no runtime
network, no external fonts/images. Every Uiverse element page states the site-wide
[MIT License](https://opensource.org/license/mit) ("All content (UI elements) on
this site are published under the MIT License"); the author below is the credited
creator of the individual element.

| # | Component | Prefix | Source | Author | Licence | Adapted use |
|---|-----------|--------|--------|--------|---------|-------------|
| 1 | Bottom tab bar, strong active chip | `.ck-nav-tabs`, `.ck-nav-tab` | [mymiamo/yellow-rattlesnake-26](https://uiverse.io/mymiamo/yellow-rattlesnake-26) | mymiamo | MIT | 5 destinations; active tab = icon + label + tinted chip; 56px targets, safe-area bottom |
| 2 | Expanding pill tab bar | `.ck-nav-pillbar`, `.ck-nav-pill` | [zanina-yassine/curly-shrimp-52](https://uiverse.io/zanina-yassine/curly-shrimp-52) | zanina-yassine | MIT | secondary segmented control; active pill grows to 2.6fr and reveals its label |
| 3 | Bottom sheet, grab handle + sticky actions | `.ck-sheet-*`, `.ck-btn*` | [Yaya12085/foolish-dog-36](https://uiverse.io/Yaya12085/foolish-dog-36) | Yaya12085 | MIT | overlay + 44px grab handle, scrolling body, action row pinned outside the scroll area |
| 4 | Toast stack without jumping | `.ck-toast-stack`, `.ck-toast` | [PriyanshuGupta28/sour-rat-57](https://uiverse.io/PriyanshuGupta28/sour-rat-57) | PriyanshuGupta28 | MIT | absolutely positioned column-reverse stack; only `transform`/`opacity` animate, >3 fade out |
| 5 | Sticky header shrinking on scroll | `.ck-nav-shrink`, `.ck-nav-large` | [mamyapro123/funny-gecko-82](https://uiverse.io/mamyapro123/funny-gecko-82) (tag `sticky`) | mamyapro123 | MIT | `position:sticky` 52px bar + large title scrolling under it; scroll-driven veil where supported |
| 6 | Segmented breadcrumb + back header | `.ck-nav-crumbs`, `.ck-nav-back` | [Admin12121/shy-gecko-42](https://uiverse.io/Admin12121/shy-gecko-42) (tag `header`) | Admin12121 | MIT | recipe header: 44px back button, CSS `›` separators, ellipsis on the current crumb |

`nav-demo.html` is standalone (links only `nav.css`), 390px wide, Ukrainian copy,
and opens the sheet with `:target` instead of JS.

## Rejections

- `freefrontend.com/css-sticky-header` (Jhey): embedded CodePens have no explicit licence on the aggregator page → skipped, used Uiverse sticky element instead.
- `freefrontend.com/css-breadcrumbs` (mandynicole): "Beveled Chevron" demo has no stated code licence → skipped, used Uiverse header element instead.
- `freefrontend.com/css-tab-bars` (Chris Bolson / Una Kravets, anchor-positioned sliders): Chrome-only and no per-snippet licence → skipped, used CSS-only pill expansion instead.
