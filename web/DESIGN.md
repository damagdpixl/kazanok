# Cooker — Mini App design notes

Dark glass + gradients, Linear/Things-like. System font stack only (no webfonts): `-apple-system, "Segoe UI Variable", Roboto`.
17px base / 1.5 line-height, 8px spacing scale, 22px cards, 44px minimum targets. Max content width 640px.
Palette: bg `#0b0c10`, ink `#f5f7fb`, muted `#a3abbd`, amber CTA `#f5b454` on `#241303` ink, violet store bars.
Surfaces: layered radial tints + `rgba(255,255,255,.075→.032)` glass with 20px blur. Each dish gets a deterministic hue from its slug (`--h` + two radial gradients + emoji cover).

Applied rules from ui-ux-pro-max `ux-guidelines.csv`:

- #2 Sticky navigation — fixed tab bar never obscures content (bottom padding reserves it).
- #3 Active state — current tab carries `aria-current="page"` plus amber pill.
- #4 Back button — every detail screen has a ← control back to its list.
- #9 Reduced motion — `prefers-reduced-motion` disables all animations and transitions.
- #10 Loading states — first render and recipe fetch show skeleton blocks, never a spinner.
- #15 Z-index management — documented layers: tabs 30 < CTA/sheets 40–50 < demo badge 60.
- #17 Fixed positioning — content padding accounts for tab bar, recipe CTA and demo bar.
- #20 Viewport units — sheets and layout use `dvh`, not `vh`.
- #22 Touch target size — all interactive elements are ≥44×44px (audited in DOM).
- #66 Touch friendly — same audit on mobile viewport 390×844, zero violations.
- #104 Target size (minimum) — checkbox, pantry switch and × buttons each get a 44px hit area.
- #28 Focus states — global `:focus-visible` amber ring, never removed.
- #32 Loading buttons — async primary actions disable and relabel while awaiting.
- #33 Error feedback — API failure flips to mock data and shows the «демо-дані» badge.
- #35 Confirmation dialogs — vault sync has an explicit overwrite sheet; delete needs a second tap.
- #36 Color contrast — ink/muted on bg pass AA; amber buttons use dark ink.
- #37 Color only — kind chips carry text; bars always pair with amount labels.
- #40 ARIA labels — every icon-only control and input has an accessible name.
- #43 Form labels — inputs expose `aria-label`; select options carry visible text.
- #41 Keyboard navigation — native links/buttons, Esc closes sheets, Tab is trapped inside.
- #57 Input types — search, number (`inputmode=decimal`), file with `accept=image/* capture=environment`.
- #69 Horizontal scroll — page `scrollWidth` equals viewport; only chips scroll horizontally.
- #72 Line height — 1.5 body text, 1.15–1.3 headings.
- #79 Empty states — each screen explains the empty case and offers the next action.
- #90 No results — empty recipe search offers «Скинути пошук».
- #111 Long token wrapping — recipe/store names use `overflow-wrap:anywhere`.
- #115 Chip collection reflow — filter chips scroll instead of truncating labels.
- #141 Modal dialog focus — sheet moves focus in, traps Tab, restores focus on close.
