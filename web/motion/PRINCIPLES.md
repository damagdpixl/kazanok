# Cooker motion principles

Ten rules for a one-handed, 390px cooking app. Source: LottieFiles
`motion-design-skill` (MIT, © 2025 LottieFiles). Quoted table values keep the
source wording; everything else is this app's decision.

## Personality (one paragraph)

Cooker moves like a **warm kitchen**, not a dashboard — call it *Kitchen*: a
Premium body ("Duration 350-600ms", "cubic-bezier(0.4, 0, 0.2, 1)", "Overshoot
0%") slowed for calm ("sine ease-in-out", 500-1000ms) and scaled to mobile
(0.8x). Warmth is weight and softness — a paper sheet, a tap that answers at
once and settles slowly — never bounce. This forbids playful squash-stretch
and springy overshoot on controls, energetic expo snaps and large
displacement, corporate uniform dashboard stagger, linear spatial movement,
opacity-only state changes, parallax, and two competing heroes. Dark mode:
keep amplitude 10-20% lower than the tables, because bright-on-dark hits harder.

## The ten rules

1. **Answer the finger first.** "Press/tap <150ms"; "Tooltip / micro-feedback
   80-120ms". Our press is 90ms — mobile 0.8x of the micro tier. No state
   change waits for an animation to finish.

2. **Enter slow, leave faster.** "Entrance = base (100%). Exit = 65-75% of
   entrance" — entrances "30-50% longer than exits". Sheet in 340ms; an exit
   hook, if we ever add one, lands near 230ms.

3. **One curve per direction.** "Entrance=ease-out | Exit=ease-in |
   On-screen=ease-in-out | Looping=sine | Rotation/progress=linear". Enter
   `cubic-bezier(.22,1,.36,1)`, exit `cubic-bezier(.3,0,1,1)` (MD3 Accelerate).

4. **No linear spatial movement.** "NEVER linear for spatial movement. Linear
   only for: rotation, progress bars, timers." Our 1.8s skeleton sweep is the
   one linear motion, and it is a progress bar, not a moving object.

5. **Two properties, never three.** "One = direct. Two = polished. Three+ =
   potentially overwhelming"; "Two properties is the sweet spot". A card
   enters in 220ms with translateY 6px + opacity; a press is scale + shadow.

6. **Respect distance.** "50px=0.8x | 100px=1.0x | 200px=1.3x"; "No motion
   travels >1/3 screen without intermediate keyframe". The sheet covers most
   of the glass, so it rides `cubic-bezier(.32,.72,0,1)` with a 62% keyframe
   and a few px of settle, not one unbroken slide.

7. **Mobile budget.** Mobile is "0.8x", "reduce stagger budgets by 30%", and
   "avoid parallax". The 22ms step sits inside "Micro cascade 20-40ms";
   only the first 12 rows animate; total delay stays under the hard "<500ms".

8. **One hero per beat.** "With 3+ animated elements, max 1/3 active
   simultaneously"; "Max 2-3 elements in active motion simultaneously". In a
   12-row grid at most 4 rows move at once, 22ms apart — stagger, never sync.

9. **Overshoot is a spice.** "Paper (cards, sheets) 1.0x, 3-5% overshoot";
   "Feedback 2-5%, Success 5-10%, Error 0%, Premium 0%". The sheet and the
   140ms ✓ get a few percent; a destructive confirm gets none.

10. **Motion yields to the user.** "Remove spatial movement, keep opacity,
    remove spring easing, reduce duration 50%+"; "prefers-reduced-motion
    alternative provided". index.html already clamps to .01ms, and the
    signature layer turns animation and transition off outright — every
    state stays readable without movement.
