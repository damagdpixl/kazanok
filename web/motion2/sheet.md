# m-sheet — hook notes

`sheet.css` loads after the app's `<style>`. It styles both the canonical
`m-sheet-*` classes and today's app classes (`.overlay .sheet`, `.toast`,
`.btn.danger`), so no markup change is needed for the look. Only the state
classes need JS; the app currently has none of them.

## Hooks

- `is-open` — on `.overlay` only, added right after insertion (not in rAF:
  background tabs throttle rAF): sheet 320ms paper curve + 4px settle; veil
  starts at 192ms (`calc(dur*.6)`), fades in 128ms, no blur; handle breathes
  once, opacity only.
- `is-closing` — replaces `is-open` on the overlay: veil 200ms, sheet 200ms ease-in,
  children fade 140ms so content is gone 60ms before the surface leaves.
- `is-armed` — on the danger button: +4px width (2px padding each side),
  ink/paper inversion + 4px danger ring, 180ms. JS swaps the label to
  «Натисни ще раз»; CSS cannot change text. Disarm on cancel/close (~4s).
- `is-leaving` — on `.toast`: 140ms fade + 6px lift, then remove the node.
- Default = final: with no state class the sheet, handle and toast are at
  their resting pose; no node is left invisible by a fill-mode.

## Removal timing — what must change in `index.html`

1. `openSheet` (line ~1266): after `sheetsEl.append(overlay)` add `is-open`
   to `overlay` synchronously (rAF is throttled in background tabs); leave the
   existing rAF for focus only.
2. `openSheet` `close()` (line ~1279): do **not** call `overlay.remove()`
   immediately. Remove `is-open`, add `is-closing`, then
   `setTimeout(() => overlay.remove(), 200)`; remove the key listener and
   restore focus in that timeout too (keep the dialog alive until then).
3. `confirmSheet` (line ~1302): `ok.onclick` must check `ok.classList.contains(
   'is-armed')`; first tap adds `is-armed` + swaps `textContent` and returns;
   second tap runs `fn()` and closes. Cancel and the 200ms close path must
   clear `is-armed`.
4. `toast` (line ~844): at 2660ms add `is-leaving`, remove at 2800ms instead
   of a bare `el.remove()`. The 120ms push needs no JS: `nth-last-child`
   offsets update when a node is appended or removed.

## Skipped

No drag gestures (CSS sees only `:active`, so the hint is press-only), no
sheet content scrolling changes, no focus trap changes, no app JS edits —
those are the four hooks above. Toasts are one line / ≤5 deep; long text
clips and deeper stacks overlap.
