# Skeptic

**Position.** «Maximum animation» makes a cooking app worse. Every checkbox tap, portion change, or receipt re-render calls `app.replaceChildren()` (index.html:1895), discarding the DOM and mounting fresh nodes. Entrance animations therefore replay from zero after each action — the 340 ms sheet, the 140 ms tick, the 220 ms toast all restart. A 3-second «tick three items» flow becomes a 6-second parade of re-animating paper.

**Bullets**

- (a) DOM rebuild on every tap: `render()` replaces the whole app; `shoppingRow()` and `.check` rows are recreated on each checkbox. Keyframe animations on mount run every time, so checking six items fires six sheet entrances, six ticks, six toasts — alive to the designer, nauseating to the cook.
- (b) Low-end Android WebView drops frames on transform+opacity when >3 elements animate together. The current suite already pushes the 1/3 simultaneous ceiling (sheet + tick + toast + skeleton = 4 heroes). Adding more forces the compositor to fall back to paint, turning paper softness into jank.
- (c) Receipt OCR already takes 2–5 seconds on the sidecar; animating around a wait feels like a loading screen, not a tool. The skeleton shimmer (1.8 s linear) is the only motion that belongs there. Motion on fast actions (tick, plan picker) competes with the finger; motion on slow actions just delays the answer.

**Risk.** The current `prefers-reduced-motion` clamp (741–746) kills spatial motion and keeps opacity — but with DOM replace, even 0.01 ms keyframes restart, so the user sees *no* animation anyway. The paper theme loses its tactile promise; the app feels slower, not smoother.

**Surprise.** The honest ceiling is three animated elements. After the fourth (sheet + tick + toast + skeleton), the app reads as a demo, not a cooking tool. Users notice the motion before they notice the recipe.

**What to cut.** Drop the sheet entrance (`ck-sheet-in` / `.sheet` animation) — the bottom sheet is a tool, not a reveal. Drop the check tick animation (`ck-tick`) — a 140 ms pop that restarts on every rebuild confuses more than it confirms. Drop the toast exit animation (`ck-toast-out`) — it fires 2.5 s after mount; with DOM replace it often plays on a node already unmounted. Keep only the skeleton shimmer (it genuinely covers OCR wait) and the `:active` press scale on buttons/cards (answers the finger before paint). Every other keyframe is dead code that hurts on low-end.