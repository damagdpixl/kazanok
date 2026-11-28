# Cooker UI kit — acceptance rules

Six scouts (buttons, cards, inputs, toggles, loaders, nav) feed `web/kit/`; this file is the filter for what they may submit and the scorecard for the redesign. `web/index.html` is evidence of the constraints — dark, phone, Ukrainian, 44px, system fonts — not a look to copy: its default glass and gradient shell is the legacy being left behind. The app renders data with `textContent`/`createElement`; no snippet may require `innerHTML`.

## 1. Reject list — never enters the kit

- **Glassmorphism as the default surface** — `backdrop-filter` on every card samples the backdrop per layer; stacked blurs over a scrolling list drop frames and dissolve text edges. Ceiling: one functional blur (sticky tab bar or sheet scrim), never on a list.
- **Neon glow stacks** — multiple saturated `box-shadow`/`drop-shadow` layers expand the paint area, halo the type, and fake elevation this flat tool never uses; one shadow token, zero colored glow.
- **3D and skeuomorphic showpieces** — perspective, bevels and realistic materials add a composited layer per card, desync the hit area from the visual, and collapse at 360px; depth must mean tappability or it is a lie.
- **`@property` holo gradients** — animating a registered custom property forces style recalc and paint every frame; WebKit/Telegram iOS interpolation is inconsistent, so the "holo" flickers and drains the battery.
- **JS-dependent effects** — parallax, tilt, cursor followers and rAF loops need listeners the screen renderer replaces on every navigation; they detach, double-bind, and leave the component broken without JS.
- **Pattern or texture behind text** — dots, noise and grids change local contrast glyph by glyph, cannot be measured with one ratio, and moiré at 1× DPR; type sits on a flat measured surface.
- **Animated backgrounds** — moving gradients and particles keep the compositor awake, drain a phone left open on the counter, distract from the dish, and reduce to a dead frame for reduced-motion users.
- **Hover-only affordances** — a phone has no hover; if the only cue is `:hover`, the control is undiscoverable, and the webview's synthesized first-tap hover can swallow the tap.
- **Sub-44px targets** — a thumb contact patch is ~9mm; 44 CSS px is the floor, and 24px icon buttons or 12px close crosses cause mis-taps in a list.
- **Low-contrast "aesthetic" text** — sub-4.5:1 grey disappears under kitchen glare at arm's length; the palette already clears it (`--dim` #a3acbe on #0b0c10 = 8.6:1), so weak text is a choice, not a constraint.
- **External fonts and images** — a network request adds FOUT and layout shift, breaks the offline/demo path, leaks the user's IP to a CDN, and fails the no-network rule; use the system stack, inline SVG and CSS shapes.

## 2. Accept list — all 8, no exceptions

- **CSS-only** — no `<script>`, no `on*` handler, no library; state lives in `:checked`, `:has`, `aria-pressed`, `open` or a class the app already toggles.
- **No network** — no `@import`, `url(https://…)`, webfont, remote image or CDN; inline SVG and CSS shapes only. A small data URI is local and allowed.
- **44px** — the visible box may be 26px, but the tappable box is ≥44×44 and not shrunk by `transform` or clipped by an ancestor.
- **`:focus-visible`** — a 2px `--acc` ring at 2px offset, never clipped; `outline:none` without a replacement is an automatic fail.
- **`prefers-reduced-motion`** — motion collapses to instant under `reduce`; no infinite animation survives the media query.
- **Works at 360px** — no horizontal overflow, no clipped label, no fixed width over 328px inside the 16px gutter; long Ukrainian words use `overflow-wrap:anywhere`.
- **Text contrast ≥4.5:1** — measured against the real composited surface, not the token in isolation; 14px muted copy must clear 4.5:1, large display type included.
- **One clear state change** — one property changes per interaction (`background`, `transform`, a tick, a thumb), it is reversible, and the new state reads without a label.

## 3. Attribution and licence

```css
/* @component <name> | source <site> · <licence> | author <handle> | use <screen>: <action> */
```

First line of every snippet, before any selector. `source` carries origin and licence because the line has no fifth field; a licence that does not fit here is not a licence. Keep only MIT, ISC, BSD-2/3, Apache-2.0, CC0/public domain. Drop GPL/AGPL, CC-BY-NC, "free to use", and a platform name with no author grant. No identifiable author or licence → delete before scoring: the licence trail is the reason — an unattributed snippet has no permission to copy, and every later fork, repo or handoff inherits the gap. Attribution survives rewriting: keep the line and say `adapted` in `use`.

## 4. Anti-AI-tell checklist

1. **One radius per layer** — 22 surface, 16 control, 999 pill; concentric nesting may shrink inward, but a screen never mixes 12/14/18 on the same layer.
2. **One accent** — amber `#f5b454` owns every primary action and selected state; violet, green and red are data/semantic only, never a second CTA.
3. **No emoji as icons** — emoji only as dish covers or empty-state art with `aria-hidden`; nav, buttons and field icons are inline stroke SVG.
4. **No gradient hero** — the first viewport is the dish, the money or the next action; dish/store gradients are allowed only as deterministic content identity, not as a decorative banner.
5. **Type pairing** — system sans for UI, `ui-monospace` only for receipt figures; headings 800 with negative tracking, body 400–600; no third family and no webfont.
6. **Tactile press** — every tappable surface answers within 90ms with a scale or background change, on touch as well as mouse; a hover lift alone is not a press.
7. **Real empty states** — name the absence and the next action in Ukrainian: «На сьогодні страва не обрана» + «Обрати в плані»; never "No data" or a lone illustration.
8. **Distinct identity per screen** — Чеки reads like a receipt (rule lines, store/date/total, tabular figures), План like a week grid with today marked, Покупки like a grouped checklist; five recolored card feeds is a fail.
9. **No lorem** — every string is real Ukrainian domain copy or a plausible value; "Lorem ipsum", "Item 1", "Title", "Description" are grounds to reject the whole screen.
10. **No pill spam** — pills only for filters, status and counts; metadata is plain text, and no card carries more than one pill row.
11. **Numbers aligned** — money and quantities are right-aligned with `font-variant-numeric: tabular-nums`, formatted `1 234,56 zł` with a decimal comma; columns never rag.
12. **State change visible** — the control itself shows the change (tick, fill, strike, thumb) before any toast; a toast may confirm, never substitute.

## 5. Scoring rubric

Score any snippet before it enters, and any screen after assembly. Ten lines, 0–2 each (max 20). Ship at ≥16 with no 0 on 2, 3 or 5; 12–15 = fix once; ≤11 or a 0 in licence, touch or contrast = drop.

1. **Fit** — 0 alien to the dark 360px shell · 1 neutral after restyling · 2 native without changes.
2. **Licence** — 0 no author/licence · 1 traceable but restrictive · 2 named author + permissive licence + line.
3. **Touch target** — 0 hover-only or <44px · 1 44px but cramped · 2 comfortable, clear press.
4. **Focus/AT** — 0 no visible focus · 1 ring but clipped or unnamed · 2 visible ring + accessible name.
5. **Contrast** — 0 body <3:1 · 1 3–4.5:1 · 2 ≥4.5:1 on the real surface.
6. **Motion** — 0 decorative/infinite · 1 one transition, no reduced-motion · 2 ≤180ms, purposeful, reduced-motion safe.
7. **State clarity** — 0 state invisible · 1 visible after a beat · 2 obvious at a glance, reversible.
8. **Hierarchy** — 0 flat or crowded · 1 readable · 2 clear primary/secondary/tertiary.
9. **Identity** — 0 generic AI card · 1 pleasant but anonymous · 2 unmistakably this screen's job.
10. **Weight** — 0 JS/network/heavy paint · 1 CSS but bloated · 2 small CSS, no dependency.

## 6. Worked examples

- **Accept — a checkbox with a 90ms tick (uiverse).** A 26px box inside a 44px label; `:checked` swaps the border/background and scales a CSS tick in 90ms; `:focus-visible` ring, reduced-motion snaps, no JS or network. Attribution: `/* @component check-tick | source uiverse · MIT | author <handle> | use shopping: mark bought */`. Score 19/20. Why: one state change, thumb-sized, reads at a glance.
- **Reject — a neon glass card.** `backdrop-filter` + three colored glows + a conic-gradient border + hover lift; no author or licence on the source. Four reject classes in one snippet; score 4/20; drop without rewriting. Why: blur over a scrolling list, glow muddies the type, and hover does nothing on a phone.
- **Rewrite — a JS segmented control.** A three-way portion selector with a JS-driven sliding thumb, gradient fill and no focus style. Reject as harvested; keep the geometry, rebuild with `aria-pressed` and a CSS `background` change. Score after rewrite 17/20. Why: the state model is right, the mechanism is wrong.
