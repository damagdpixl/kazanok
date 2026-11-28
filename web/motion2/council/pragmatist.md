# Pragmatist

## Position
The contract isn't a motion spec, it's an ownership map. Tokens are the only numbers modules may print; the app alone decides *when* motion happens. Eight modules get namespaced keys; everything else stays shared. Past that is merge debt.

## 3 bullets
- **Token ladder.** One source: `motion/tokens.css` — 90/180/240/340 ms, `--motion-ease-*`, 22 ms stagger capped at 242 ms. Modules read tokens by name; writing a duration or curve is a reject. Three existing namespaces (`--motion-*`, `--ease-*`, `--sig-ease-*`) are how the last merge split.
- **Naming.** Keyframes `m2-*`, classes `m2__*`, one scope class `m2-<id>` on `#app`; no globals, no `!important`.
- **JS surface.** Four lines: `#app` gets `data-route` on hashchange; `openSheet()` adds `closing` before `overlay.remove()`; `toast()` mount/unmount stays the hook; `shoppingRow` toggles `.on` before the PATCH so the tick runs on the live node.

## Risk
`render()` wipes `#app` on every hash change *and* every API writeback, so `nth-child` stagger replays mid-conversation. Press already has two owners: theme `translate(2px,2px)` vs motion `scale(.985)`. Without one winner, eight modules ship eight contradictory `:active` patches.

## Surprise
A motion system already ships (`ck-motion`, line 695): 90/180/340 ms, `ck-tick`, `ck-sheet-in`, `ck-toast-in/out`. Most is dead code — checks and pantry toggles call `render()`, which discards the node before the keyframe runs. The numbers and curves exist; nothing mounts them.

## Contract
Five rules; anything else in a module file is rejected on review.

1. **No new numbers.** Durations, easings, delays only from tokens, by name. Reading `--motion-*` yes, writing no.
2. **Scope.** Parent puts `m2-<id>` on `#app`; modules style only within it. No bare `.btn`/`.card`/`.check`, no `!important`.
3. **One press.** Exactly one `:active` transform app-wide: `scale(var(--motion-press-scale,.985))` at `--motion-press`.
4. **Entrance = route change.** Parent adds `m2-enter` once per key change; no DOM-insertion stagger.
5. **One sheet.** Use the existing `.overlay`/`.sheet`; open 340 ms, close instant unless `closing` ships.

**10-minute win:** toggle `.on` in `shoppingRow` before the API call. The 140 ms `ck-tick` already ships; today `render()` discards the node so it never plays. One line, visible on every check tap.

Skipped: no new CSS was written or mounted; the scheme is enforced by review only, pending the parent's merge gate. Risk: the `closing` flag needs one JS line in `openSheet()` or sheet exit stays instant.
