# m-nav — chrome/tab-bar/press motion

Append `nav.css` **after** the final `<style>` in `web/index.html` (paper theme is the last theme block).
No JS, no markup changes in the app; `nav-demo.html` shows every hook with local JS only.

## Hooks the parent wires

| hook | set on | meaning |
|---|---|---|
| `--tab-index` | `.tabs` | unitless 0…4; slides the 2px ink rule (`220ms`) via `translateX` |
| `.is-scrolled` | `body` (or `.page-head`) | fallback end state: title `scale(.86)`, subtitle `opacity:0` |
| `.is-sheet-open` | `body` (or `.tabs`) | bar rises 4px via `translateY`; `bottom`/`height`/safe-area padding untouched |
| `--m-nav-count`, `--m-nav-gap`, `--m-nav-pad` | `.tabs` / `:root` | underline geometry; defaults 5 / 5px / 7px match the current theme |

`aria-current="page"` on `.tab` stays the source of truth for which tab is active; `--tab-index`
only positions the rule. Set both in `setActive()` (`index.html:1845`). In `openSheet()`/`close()`
(`:1266`) toggle `.is-sheet-open`; on `scroll` toggle `.is-scrolled`.

## Scroll-timeline fallback rule

`@supports (animation-timeline: scroll())` → `animation-timeline: scroll(root block)` with
`animation-range: 0 140px` (title) / `0 90px` (subtitle), `animation-duration: auto`, fill `both`.
`@supports not (…)` → same end state via `.is-scrolled` + 160ms/120ms transitions. Animations beat
plain declarations, so a stray `.is-scrolled` cannot double-shrink the title in supporting browsers.
`prefers-reduced-motion` cancels animations, transitions and spatial end states.

## Haptics

Full contract is a comment at the end of `nav.css`: reuse `tap()`/`note()` (`index.html:789-790`),
one call per committed state change; demo deliberately emits none.

## Skipped

No app JS/markup edit, no sheet enter/exit rework, no shadow *transition* (it snaps, so only
transform/opacity animate), no haptic calls emitted, no scroll-timeline polyfill, no retheme of the
active tab, no Telegram-client verification.
