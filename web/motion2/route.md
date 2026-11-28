# m-route — hook notes

`route.css` loads after the app `<style>` (order with `cards.css` is irrelevant). The router already
renders one `.screen` per route inside `#app`, so every hook sits in `render()` (`index.html:1866`).

## Hooks — three classes on `#app`, one on the leaving screen

```js
let lastDepth = 0;                              // next to lastKey
const old = app.firstElementChild, depth = arg ? 1 : 0;
if (lastKey) {
  if (old) { old.classList.add('m-route-out'); setTimeout(() => old.remove(), 90); }
  app.classList.toggle('m-route-fwd', depth > lastDepth);
  app.classList.toggle('m-route-back', depth < lastDepth);
  app.classList.add('m-route');
  setTimeout(() => app.classList.remove('m-route', 'm-route-fwd', 'm-route-back'), 260);
}
app.append(el);
lastDepth = depth;
```

`replaceChildren` cannot be kept: it destroys the old node in the same frame, so there is nothing
left to fade. With no hold, the entrance still runs — the exit is the only loss.

## If a class is never removed

- `m-route` still on `#app` → the next data re-render (a checked shopping row, a pantry toggle)
  replays the full entrance with the stale direction. That is the exact re-trigger the rule bans.
- `m-route-out` still on a node → it is `position:absolute; z-index:1` and transparent, so
  `app.firstElementChild` is now a ghost: the next exit fades the ghost and the live screen
  disappears in one frame. Always remove it with the node.

## Direction map — depth is `arg ? 1 : 0`

| move | depth | class | motion |
|---|---|---|---|
| tab → tab (`today`↔`recipes`↔`plan`↔`shopping`↔`receipts`) | 0→0 | `m-route` | fade + 6px rise, no slide |
| list → detail (`recipes`→`recipe/x`, `receipts`→`receipts/7`) | 0→1 | `m-route-fwd` | enters from +8px, travels left |
| detail → list, back arrow, browser back, a tab | 1→0 | `m-route-back` | enters at −8px, travels right |
| first paint | — | none | nothing animates |

## Deliberately not animated

`.tabs` and `.demo-badge` sit outside `#app`, so no ancestor can carry them. The `.screen` root is
never transformed — that is what keeps the fixed `.cta` viewport-anchored; the CTA fades, it does
not move. `.grid` under `.is-enter` is left to `cards.css`, which already staggers its `.rcard`s.
Also skipped: shared-element morph from card to hero (needs measurements), scroll-position motion,
blur or scale on the whole page, and skeletons (`.sk` keeps its own sweep). Entrance uses the
individual `translate` property (Chrome 104+/Safari 14.1+) so the paper tilt survives; older
engines lose the slide but keep the fade.
