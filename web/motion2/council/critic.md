### Position
Heavy animation in this single-file Telegram Mini App breaks its brutalist "Стікери" paper metaphor, creating layout thrashing, persistent layer leaks, and broken touch states on iOS WebKit.

### 3 Bullets
- **State Re-render Destruction**: Every check toggle or shopping item update triggers `render()` via `app.replaceChildren(el)`, re-triggering entrance animations on entire lists and destroying input focus.
- **Backdrop & Layer Bloat**: Fixed `.tabs` with `backdrop-filter: blur(24px)` combined with card transforms or `will-change: transform` forces layer rasterization on rotated 10px shadow cards, exhausting iOS GPU memory.
- **Cascade & Conflict Breakage**: Introducing heavy animations directly conflicts with inlined `.card` rotations (`rotate(var(--tilt))`), hard `10px 10px 0` ink shadows, and existing duration tokens.

### Risk
Card entrance animations using `animation-fill-mode: both` and `transform: none` permanently override author-level `:hover` tilt and `:active` scale states, permanently killing tactile press feedback.

### Surprise
Tapping backdrop in `openSheet` instantly calls `overlay.remove()` mid-flight during any closing animation, causing visual abruptness, while staggered card tokens leave items invisible if reduced-motion overrides fail.

### Must-Fix List & Mechanisms
1. **Replay-on-Re-render**: `renderShopping()` / `render()` calls `replaceChildren(el)` on state change, re-firing list staggering and causing blank flashes on every checkbox toggle.
2. **Removed Before Finished**: `openSheet` teardown (`overlay.remove()`) and async `confirmSheet` callbacks destroy nodes instantly, interrupting exit keyframes.
3. **GPU Memory Leak (`will-change`)**: Promoting rotated `.card` elements with `will-change: transform` forces persistent offscreen layer allocations for every recipe card on 390px viewports.
4. **Fixed Tab Bar + iOS Translate Glitches**: Animating page-level containers with `transform` creates a containing block that distorts fixed `.tabs` positioning and causes background `backdrop-filter` gray-outs.
5. **Animation Fill-Mode Invisibility**: `animation-fill-mode: both` ending on `transform:none` or `opacity:0` permanently locks elements out of hover/active state matching.
6. **`prefers-reduced-motion` Gaps**: JS-driven animations or WAAPI calls bypass CSS `@media (prefers-reduced-motion: reduce)` rules entirely, leaving motion active for sensitive users.
7. **Motion Inside Scroll Containers**: Applying scale or translate transforms to `.sheet` (which has `overflow: auto`) causes scroll-origin recalculation jank and touch momentum stutters.
8. **`overflow:hidden` Clipping**: Containers like `.hero-card`, `.rcard`, and `.group` with `overflow:hidden` clip any child elements trying to pop out via scale > 1 or swipe actions.
9. **`box-shadow` Repaint Storms**: Animating hard ink shadows (`--shadow: 10px 10px 0 #22252a`) via `box-shadow` instead of pseudo-element `translate` triggers full browser style recalculation and paint on every frame.
10. **Motion Block Inlined Conflicts**: New animation rules appended after line 744 collide with existing `.toast` dual-keyframe shorthands and override skeleton shimmer durations.
