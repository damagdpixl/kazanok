# Architect — motion until it costs

## Position

Motion pays for a state change, not every render. Here `render()` calls `app.replaceChildren(el)` on hash changes *and* mutations; anything on `.screen`, `.rcard` or a number replays across 46 cards on each tap. The line is crossed when animation describes DOM work, not intent: repeated entrances, looping shimmers, rolling figures. On a mid-range WebView the cost is repainting hard shadows and rotations, not the tween — animate only `transform`/`opacity`, never `box-shadow` or `height`. Feedback starts within ~90ms; total stagger stays under 250ms; no loops on money or KBJU.

## Six moments worth choreographing

- **Route change (tabs, back):** 120ms opacity + 6px rise on the incoming screen only, keyed to the hash — not to every `render()`. No exit exists; do not fake one.
- **Check / plan pick:** keep the 140ms tick local to the box. Press 90ms, settle 180ms. Never re-animate the surrounding list.
- **Sheet + veil:** 340ms `translateY` for paper, 180ms veil; focus moves immediately, motion never gates input.
- **Receipt OCR (1–8s):** the only trust-critical moment — disable capture, label «Розпізнаю…», one discrete progress state, then a settle into the result. A looping sweep here reads as frozen.
- **Money / KBJU:** 180–220ms count-up *only when the value actually changes*, once, not on mount and not on re-render.
- **Toast:** existing 220ms in / 160ms out, capped at one or two visible; no bounce.

## Risk

A cascade on 46 cards plus full re-render means 46 delayed opacity starts after every tap: perceived lag, dropped frames, and stale-looking numbers. New `animation-delay` values must join the existing `prefers-reduced-motion` override or cards stay invisible.

## Surprise

The biggest "alive" win is static: `uploadReceipt()` has no pending state, so 1–8s look dead and a second tap can double-upload. The stagger tokens are unused — no card entrance is wired.

## One concrete change

In `render()` (index.html:1869), add `ck-enter` only when `key !== lastKey`, with one CSS rule: 120ms opacity + `translateY(6px)`, transform/opacity only. All mutation renders skip the class.

Skipped: no cascade, no JS animation engine, no per-card reveal; report/bot side unverified.
Risk: any future entrance added to `.screen` or `.rcard` will replay on every mutation.
