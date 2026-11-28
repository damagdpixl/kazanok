# Cooker — motion audit

Source: LottieFiles `motion-design-skill` @ `d77a9fc` (vendored, read-only). Read: all 1533 lines of `web/index.html`.
Personality: **Corporate** (skill default for UI; dark glass + amber). Mobile modifier 0.8x → palette **90 / 180 / 340 ms**. Two curves: press `cubic-bezier(.2,.8,.2,1)`, enter/settle `cubic-bezier(.22,1,.36,1)`. Numbers match `web/motion/tokens.css` and `web/variants/motion.css` (press 90, base 180, sheet 340, exit `.3,0,1,1`, tick 140) so the merged layer carries one palette, not two.
Rule tags: **T** timing-easing-tables · **P** property-selection · **Q** quality-checklist · **X** entrance-exit · **F** state-feedback · **C** context-adaptation · **R** troubleshooting.

## The fact that decides half the verdicts

`render()` ends in `app.replaceChildren(el)` (l.1520); `shoppingRow()` rebuilds its nodes (l.1218, l.1229). A state class therefore arrives **on a brand-new element**, so any `transition` on that node never runs — the 150 ms declared on `.check .box` and `.pantry .sw::after` is dead code. Only three things can move here: `:active` while a node is held, `@keyframes` on a freshly mounted node, and JS timers. State motion must be keyframes, not transitions.

## Every motion present

| selector (line) | property | duration / easing | communicates | verdict | replacement |
|---|---|---|---|---|---|
| `.btn` (94) | transform, filter, background | 120 ms / 150 ms, `ease` | "pressable" | retune | press 90 ms, settle 180 ms; drop `filter`,`background` — T:button 120-180, P:filter = paint |
| `.btn:active` (96) | scale .985 | 120 ms `ease` | tap acknowledged | retune | `scale(.97)` 90 ms — F:corporate press .97/60 ms, T:press <150 |
| `.btn:hover` (359) | filter brightness 1.06 | 150 ms | pointer over | retune | 0 ms (transition dropped, highlight stays) — T:hover <100 ms |
| `.hero-card`, `.rcard` (123, 171) | transform, border-color | 150 ms `ease` | "opens a recipe" | retune | no press at all; add `scale(.985)` 80 ms / settle 180 ms — F:card press, C:touch <100 |
| `…:hover` (358) | translateY(-1px), border | 150 ms | desktop lift | retune | 90 ms on hover devices — T:hover <100 ms |
| `.seg-btn` (194) | background | 150 ms `ease` | "this portion count is on" | retune | gradient↔transparent is not interpolable (flips at 75 ms); use 180 ms `background-color`+`color` — P:state = colour + scale |
| `.chip[aria-pressed]` (169) | background, border, colour | **0 ms**, no transition | "filter on" | retune | 180 ms — Q:same interaction = same motion (vs `.seg-btn`) |
| `.check .box` (255) | background, border-color | 150 ms `ease` | "bought" | retune | never runs; keyframe `scale .82→1.06→1` 140 ms — F:success pop 5-10% |
| `.pantry` (261) | background | 150 ms | "already at home" | retune | never runs; keyframe the thumb instead — F:toggle |
| `.pantry .sw::after` (263, 266) | translateX(10px), background | 150 ms `ease` | switch threw | retune | never runs; keyframe `translateX(10px)` 180 ms on `.pantry.on` — F:toggle 120-180 |
| `.pick:hover`, `.tool:hover` (360) | background | 0 ms (no transition) | desktop hover | delete | touch-first; row has no press state — C:mobile = snappy only |
| `.toast` (346) / `toastin` (355) | translateY(8px), opacity | 200 ms `ease` | "message arrived" | retune | 220 ms `(.22,1,.36,1)`; exit is 0 ms (JS removes at 2800) → 160 ms at 2.5 s — X:enter ease-out, exit 65-75% |
| `.sk` (352) / `shimmer` (354) | background-position | 1400 ms, infinite, linear | "loading" | retune | 1800 ms; linear is correct — F:skeleton 1500-2000 |
| `.sheet` + `.overlay` (316, 320) | none | 0 ms | "surface opened" | retune | `translateY(100%)→0` 340 ms — T:modal 300-400, X:slide 200-350 |
| `.screen` route swap (1520) | none | 0 ms | "page changed" | keep | a 5-tab mini app gains nothing; out of block — C:mobile reduced |
| `.tab` (308-313) | colour, background | 0 ms | "current section" | retune | 180 ms colour/bg + `scale(.94)` 80 ms press — T:state 150-250 |
| `.iconbtn` (102) | none | 0 ms | back / dismiss | retune | `scale(.94)` 80 ms — F:press |
| `:focus-visible` (42) | outline | 0 ms | keyboard focus | keep | never animate or delay a focus ring — Q:accessibility |
| `prefers-reduced-motion` (367) | all | .01 ms, 1 iteration | "respect the setting" | keep | keep; `.sk` freezes mid-sweep, acceptable — Q:accessibility |

Static, not motion: `.search .ico::after` `rotate(-45deg)` (151) is geometry.

## Six worst offenders, in order

1. **One duration and one curve for the whole app.** `.hero-card`, `.rcard`, `.seg-btn`, `.check .box`, `.pantry`, `.pantry .sw::after` all declare 150 ms `ease`; `.btn` 120/150 — six surfaces, zero hierarchy. R:"same easing everywhere → no personality"; a brand needs 3 durations and one signature curve. Fix: 90 press / 180 state / 340 sheet, two curves.
2. **State motion that cannot physically run.** `.check` and `.pantry` animate through a `render()` that discards the node (l.1520, 1218, 1229), so every check and every toggle is a hard cut while the CSS claims 150 ms. Q:"same interaction = same animation"; F:toggle 120-180 ms. Fix: keyframes on mount.
3. **No press state on anything a thumb touches.** The single `:active` in 1533 lines is `.btn` (l.96). Cards answer only inside `@media (hover:hover)` (l.357), which never matches in Telegram on iOS/Android — the app's primary surfaces are inert under a finger. F:corporate press 60 ms; C:mobile touch feedback <100 ms. Fix: `scale(.985)` in 80 ms.
4. **The bottom sheet teleports.** `openSheet` (l.891) appends `.overlay` + `.sheet` with no animation: every plan picker, every confirm, every destructive dialog appears in 0 ms — the largest surface change in the app is the only one with no motion. T:modal 300-400 ms; X:slide in 200-350 ms, ease-out. Fix: 340 ms from `translateY(100%)`.
5. **Two segmented controls, two behaviours, one of them fake.** `.seg-btn` declares 150 ms but transitions into a gradient (non-interpolable, flips at 75 ms); `.chip` three rules away changes with no transition at all. Q:"consistent: same interaction = same motion". Fix: 180 ms `background-color` + `color` on both.
6. **The toast has a beginning and no end.** 200 ms `ease` in (slow start, wrong direction for an entrance), then it vanishes at 2800 ms when `setTimeout` removes it (l.472) and the stack jumps 50 px (42 px toast + 8 px gap, measured). X:"exit 65-75% of entrance", "toast dismiss 180 ms ease-in", T:enter = ease-out. Fix: 220 ms emphasized in, 160 ms accelerate out at 2.5 s.

## Apply list

Append after the base `<style>` in `web/index.html`. Only `.btn .card .tab .check .sheet .toast .sk`; no `:root` tokens (`tokens.css` owns those); keyframes prefixed `ck-`. Amplitudes differ on purpose: buttons 3%, cards 1.5%.

```css
/* ck-motion — press 90ms · state 180ms · sheet 340ms
   press  cubic-bezier(.2,.8,.2,1)     fast in, no drift
   enter  cubic-bezier(.22,1,.36,1)    decelerate
   exit   cubic-bezier(.3,0,1,1)       accelerate              */

/* 1 · press: 3% down in 90ms, settle back in 180ms. Never one duration. */
.btn,.tab,a.card,button.card{
  -webkit-tap-highlight-color:transparent;
  transition:transform 180ms cubic-bezier(.22,1,.36,1),
             background-color 180ms cubic-bezier(.2,.8,.2,1),
             border-color 180ms cubic-bezier(.22,1,.36,1),
             color 180ms cubic-bezier(.2,.8,.2,1);
}
@media (hover:hover){
  a.card:hover,button.card:hover{transition-duration:90ms}
}
.btn:active{transform:scale(.97);transition-duration:90ms}
a.card:active,button.card:active{transform:scale(.985);transition-duration:80ms}
.tab:active{transform:scale(.94);transition-duration:80ms}

/* 2 · sheet: enters from below in 340ms. The app has no exit hook, so none is faked. */
@keyframes ck-sheet-in{from{transform:translateY(100%)}to{transform:none}}
.sheet{animation:ck-sheet-in 340ms cubic-bezier(.32,.72,0,1) both}

/* 3 · check: the list re-renders, so the tick is a keyframe on the new node. */
@keyframes ck-tick{0%{transform:scale(.82)}60%{transform:scale(1.06)}100%{transform:none}}
.check.on .box{animation:ck-tick 140ms cubic-bezier(.22,1,.36,1) both}

/* 4 · toast: 220ms in, 160ms out at 2.5s; JS still removes it at 2.8s. */
@keyframes ck-toast-in{from{opacity:0;transform:translateY(8px)}to{opacity:1;transform:none}}
@keyframes ck-toast-out{to{opacity:0;transform:translateY(-4px)}}
.toast{animation:ck-toast-in 220ms cubic-bezier(.22,1,.36,1) both,
                 ck-toast-out 160ms cubic-bezier(.3,0,1,1) 2500ms forwards}

/* 5 · skeleton: 1.8s sweep; the existing `shimmer` keyframe already loops correctly. */
.sk{animation-duration:1800ms}
```

Not in the block, deliberately: `.overlay` veil fade (outside the agreed selector set — add `.overlay{animation:ck-veil 180ms cubic-bezier(.22,1,.36,1) both}` if no sibling file ships it), `.pantry .sw::after` keyframe, `.seg-btn`/`.chip` colour transition, `.iconbtn` press. Those are in the table; folding them in would collide with the parallel motion files.
