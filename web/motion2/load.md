# Cooker Motion2 Load Module

## Hooks (class triggers the app toggles)

| Hook | Target | App sets/removes |
|------|--------|------------------|
| `.m-load-skel` | skeleton card | added on first render / data fetch; removed when real content arrives |
| `.m-load-empty` | empty state wrapper | present when list has 0 items |
| `.m-load-pulse` | CTA in empty state | auto-applied by component; stops after **3 cycles** |
| `.m-load-btn.is-loading` | generate/sync button | set on click, removed when request resolves |
| `.m-load-btn.is-done` | generate/sync button | added after progress wipe for 120 ms, then removed |
| `.m-load-pull-tab.is-curled` | pull-to-refresh tab | set by gesture handler while pulled > threshold |
| `.m-load-fade` | real content wrapper | added on insert; crossfades opacity 0→1 in 160ms; skeleton and content share the same grid cell → no layout shift |

## Rule: Attention pulses must never loop forever

`.m-load-pulse` uses `animation-iteration-count: 3`. The keyframe (`m-load-attention`) is a single scale pulse (0% → 50% → 100%). After 3 cycles the browser stops the animation and the element stays at `transform: scale(1)`. No JS cleanup needed; the rule is enforced by CSS.

## What was skipped / known limits

- **Cross-browser `animation-iteration-count`**: works in all targets; no fallback.
- **Skeleton stagger beyond 4 cards**: `:nth-child(n+5)` get no delay (pulse in unison). Acceptable — grid shows ≤4 on 390px.
- **Real pull gesture**: demo uses click; real impl listens to `touchmove`/`wheel` on scroll container and adds `.is-curled` when `deltaY < -threshold`.
- **Progress line duration 1.2s**: request-bound, not a fixed ui transition; scales compositor-only via `transform: scaleX()` — safe.
- **No RTL-specific rules** — content is Ukrainian LTR only.