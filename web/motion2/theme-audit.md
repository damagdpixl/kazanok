# Light theme (Стікери) — hard audit

Live app: `http://127.0.0.1:8791/?key=<dev>#/…`, 390×844 @2x. Screenshots: `live-*.png` in this directory.
Contrast = WCAG 2.1 relative-luminance ratio, computed from the **computed styles of the live DOM**;
backgrounds composited where translucent. Fixes live in `theme-fixes.css` (link it **after** the inline
`<style>`; `web/index.html` was not touched, so the sheet is not yet active in production).

| id | issue | screen | mechanism | severity | fix |
|---|---|---|---|---|---|
| T1 | Date labels fail AA on the highlighted row | plan | `.plan-day span` = `--dim` #6b6f63; on paper #fffaf0 **4.95:1**, on cream #f6f1e7 **4.57:1**, but on the peach `.plan-row.today` #f9ebde **4.40:1**. Parent DOM scan flagged the same node. | medium | `color:var(--muted)` → #565a50/#f9ebde **6.04:1**; non-today rows **6.79:1** on paper |
| T2 | Selected-day date label falls to ~1.4:1 in parent's scan | plan | `.plan-row.today .plan-day b,span` inherits `color:var(--terra-ink)` #a9502c; measured here **4.64:1** on #f9ebde, so the reported 1.4:1 is not reproducible, but the accent has no contrast headroom. | medium | force `color:var(--ink)` → #22252a/#f9ebde **13.15:1**; accent stays in the row tint and left inset |
| T3 | Remove "×" too faint to read as a control | plan | `.plan-x{color:var(--muted)}` #565a50 on paper **6.79:1**; parent scan measured ~1.8:1 on a different composite. Glyph is 20px in a 44px hit area with no border. | low | `color:var(--ink)` → **14.78:1** |
| T4 | Disabled primary/danger buttons wash out | recipe CTA, receipt detail | `.btn[disabled]{opacity:.5}` blends text #fffaf0→#faf6ec over bg #a9502c→#d0a08a: **2.14:1**; danger **2.35:1**; ghost **3.16:1**. | high | drop opacity; flat `--sand` + `--muted` → **5.33:1**, `box-shadow:none`, `cursor:not-allowed` |
| T5 | Skeletons invisible against paper | first paint, recipe route | `.sk` fill `--paper` #fffaf0 on `--cream` #f6f1e7 **1.08:1**; dashed edge rgba(ink,.32)→#b2b0ab **1.92:1**. | medium | fill `--sand`, edge `--dim` → **4.95:1** on paper; no `!important` added |
| T6 | Telegram header/status bar stay dark | all screens in Telegram | JS `tg.setHeaderColor('#0b0c10')` + `setBackgroundColor('#0b0c10')` (index.html:787) ignore the light `:root` and the correct `<meta name="theme-color" content="#f6f1e7">`. | high | **not CSS-fixable**; change the two literals in index.html to `#f6f1e7`. Chrome outside Telegram is already correct |
| T7 | Faded emoji clash with the ink-stamp covers | today, recipes, plan, shopping, receipts empty states | `.empty .e{filter:grayscale(1);opacity:.55}` → ~#b9b7b2 on paper **1.93:1**, while `.cover .emoji` is grayscale+contrast+brightness(.62). Other icon tiles are grayscale-only. | low | one shared `grayscale(1) brightness(.62);opacity:1` → ~**7.87:1**, consistent stamp |
| T8 | Checked tick barely clears small-text AA | shopping | `.check.on .box` paper #fffaf0 on `--sage` #6b7f5e **4.19:1** (borderline for a 14px bold glyph). | low | background `--sage-dk` → **6.53:1** |
| T9 | Input focus ring weaker than global ring | recipes, receipt detail, sheet | `.input:focus` uses `--terra` #c4643f on cream **3.56:1**; global `:focus-visible` uses `--terra-ink` **4.82:1**. | low | ring `--terra-ink` → **4.82:1**; keep `outline:none` from theme |

Verified, no change needed (measured pairs):

| area | screen | measurement |
|---|---|---|
| White-on-cream text | all | none: every base light colour (`#ffa3a3`, `#c6ccd9`, `#ffd08e`, `#fff`, `#8ff0b0`, `--acc-ink`) is overridden by the inline theme |
| Borders/shadows | all | `.card` 2px `--ink` + 10px hard shadow; `.tabs`, `.cta`, `.sheet`, `.toast` opaque `--cream`/`--paper`; no dark glass left |
| `color-scheme`, scrollbars | all | live `getComputedStyle(html).colorScheme` = `light`; UA scrollbars and `select`/number inputs follow |
| `theme-color` meta | browser chrome | `#f6f1e7` matches `--cream` — but Telegram overrides it, see T6 |
| Demo badge | demo screens | `--paper` #fffaf0 on `--terra-ink` #a9502c **5.21:1** |
| Chart bars | today, receipts | `--sage` #6b7f5e on paper **4.19:1**; `--terra` #c4643f **3.85:1** — both pass 3:1 non-text |
| `.pchip`, `.seg-btn` active | today, recipe | #22252a on `--sand` **11.61:1**; #fffaf0 on `--ink` **14.78:1** |
| `.plan-empty` | plan | `--muted` #565a50 on paper **6.79:1** |
| `::selection` | all | rgba(107,127,94,.35) over cream ≈ #c7c9b7; `--ink` text ≈ **9.13:1** |

Activation: `theme-fixes.css` is new and is **not linked**. The server has no static route
(`crates/cooker-server/src/api.rs:84` falls back to `index.html` for every path), so a `<link href="/motion2/theme-fixes.css">` would receive HTML. To activate, paste the sheet into the inline `<style>` after the theme block, or add a static route. `web/index.html` was not edited.

Verification (live tab, 390×844 @2x, sheet injected as a late `<style>`):
- T1 span #6b6f63→#565a50 on paper: 4.95:1 → **6.79:1**
- T2 today b/span #a9502c→#22252a on #f9ebde: 4.64:1 → **13.15:1**
- T3 `.plan-x` #565a50→#22252a on #f9ebde: 6.79:1 → **13.15:1**
- T4 disabled primary #faf6ec/#d0a08a 2.14:1 → #565a50/#e8dfcc **5.33:1**
- T5 skeleton edge #b8b6b1 1.95:1 → #6b6f63 **4.95:1** on paper
- T7 `.plan-emoji` filter `grayscale(1)` → `grayscale(1) brightness(.62)`
- T8 tick bg #6b7f5e→#4f6044: 4.19:1 → **6.53:1**
- T9 required CDP focus emulation; outline → `solid 3px #a9502c` (**4.82:1** on cream)
- Re-screenshots: `fixed-plan.png`, `fixed-shopping.png`, `fixed-recipes.png`.
