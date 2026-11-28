# check.css — checking things off

Motion only. Load **after** the theme; the resting look stays the theme's. Prefix
`m-check-*`, ceiling 320 ms, no loops, transform/opacity except one paint-only exception
(the strike wipes with `background-size`: no reflow, no text metric change). Reduced
motion snaps to the final frame.

## Hooks (attribute → what plays)

| element | attribute | meaning |
|---|---|---|
| `.s-item` | `data-tap="check"` | this tap just checked this row |
| `.s-item` | `data-tap="uncheck"` | this tap just unchecked it |
| `.s-item` | `data-tap="pantry"` | this tap toggled «є вдома» on it |
| `.group`  | `data-tap="group-done"` | this tap completed the group |

check → stamp 180 ms (1.25→1, −8°→0, 2% bite), ink ring 180 ms (opacity only), strike
220 ms (60 ms later, left→right), qty → 60% at 160 ms (90 ms later), counter 90 ms.
uncheck → 120 ms reverse: .9→1 recoil, strike retracts, qty back; no stamp, no ring.
pantry → thumb squash 2 px over 140 ms (reversed when switching off), label 90 ms.
group done → header wobble 1° + ✓ badge, one overshoot, 260 ms. Also retires the theme's
per-render `ck-tick`/`ck-thumb` and its −5° static tilt: nothing pops on its own.

## The replay rule (why it plays once)

The shop screen rebuilds the whole list on every tap, so anything keyed to state
(`.check.on`, `.s-name.done`) would replay for every checked row on every render. So state
paints its **final frame with no animation**: a merely re-rendered checked row is still.
Motion is keyed only to `data-tap` — the event, not the state.

One shot: the tap handler writes `data-tap` on the row (or group) it touched *and hands
that fact to the render*, which consumes it (`tap = null` right after the rebuild). The
new node is born with the attribute, so the animation plays on insert exactly once; the
next render — another tap, sync, toast, refresh — carries no attribute and stays silent.
Never set it from `done`, or an already checked list stamps itself on every paint.

Demo proof: tap rows → one stamp each; «Перемалювати без тапу» → zero animations.

## Skipped

- **Wiring the hook into the app**: one attribute per tap (`row.dataset.tap`,
  `group.dataset.tap`) — no animation code, no timers; without it the module is silent.
- Row press/hover (the stamp is the feedback), haptics (the app already calls
  `tap('light')`), staggering (one row = one interaction; the 60/90 ms sequence is it),
  reordering checked rows (a list moving under the thumb loses your place).
- A tilted strike breaks on two-line names; the wipe tiles per line box (`1lh`, 2023+
  browsers — older ones fall back to one middle line).
- Announcing «group done» to AT (the ✓ is decorative), and the counter tick, which
  assumes its text changes: `index.html` prints a static total, so show `done/total`
  like the demo or drop that rule.
