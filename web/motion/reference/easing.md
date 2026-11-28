# Motion numbers Cooker can copy

Checked 2026-11-28. Every value is quoted from the page linked in its row; nothing here is from memory.
Scope: 390px dark Mini App, CSS only, `prefers-reduced-motion` mandatory.

## 1. Durations

| What changes in Cooker | ms | Source |
| --- | --- | --- |
| Press feedback — `.check .box` fill, icon `:active` | **70** (70–110) | [Carbon](https://www.carbondesignsystem.com/building-blocks/foundations/motion/overview) `duration-fast-01` "button and toggle" |
| Fade — toast out, row dim, scrim under a closing sheet | 110 | Carbon `duration-fast-02` "micro-interactions such as fade" |
| Toggle / chip / `.seg-btn` / `.pantry` select | 150 | Carbon `duration-moderate-01`; [M3 tokens](https://m3.material.io/styles/motion/easing-and-duration/tokens-specs) `short3` |
| Toast in, section expand, quantity stepper | 240 | Carbon `duration-moderate-02` "expansion, system communication, toast" |
| Tab switch / screen content swap | 250–300 | [Fluent](https://learn.microsoft.com/en-us/windows/apps/design/motion/timing-and-easing) `ControlNormalAnimationDuration` 250; M3 `medium2` 300 |
| Bottom sheet open (`.sheet` + overlay) | **400** | M3 `medium4` + caption "a FAB expanding into a Sheet uses a 400ms duration" |
| `.hero-card` → recipe detail, card to full screen | 500 | M3 `long2` + caption "a Card expanding to full screen uses a long 500ms" |
| Dismiss anything | 150–200 | M3 `short3` / `short4`, with `standard.accelerate` |
| Anything user-triggered | ≤600 | M3: >600 is "extra long… ambient transitions that don't involve user input" |
| Sheet scrim | not 700 | Carbon `slow-02` 700ms is "background dimming", i.e. a whole page, not a 400px sheet |

Carbon's sizing rule, same page: the larger the distance or size change, the longer the animation.

## 2. Curves

| Name | cubic-bezier | Where in Cooker | Source |
| --- | --- | --- | --- |
| out-quint | `cubic-bezier(0.22, 1, 0.36, 1)` | `.hero-card` / `.rcard` feed entrance (`--sig-ease-enter`) | [easings.net #easeOutQuint](https://easings.net/#easeOutQuint) |
| out-expo | `cubic-bezier(0.16, 1, 0.3, 1)` | sheet slides up, hero cover reveal, long travel | [easings.net #easeOutExpo](https://easings.net/#easeOutExpo) |
| out-cubic | `cubic-bezier(0.33, 1, 0.68, 1)` | opacity and colour under 200ms, tab cross-fade | [easings.net #easeOutCubic](https://easings.net/#easeOutCubic) |
| out-back | `cubic-bezier(0.34, 1.56, 0.64, 1)` | the one-shot receipt "ok" stamp; never on layout | [easings.net #easeOutBack](https://easings.net/#easeOutBack) |
| standard | `cubic-bezier(0.2, 0, 0, 1)` | checkbox, chip, pantry switch — small utility moves | [M3 tokens](https://m3.material.io/styles/motion/easing-and-duration/tokens-specs) |
| standard decelerate | `cubic-bezier(0, 0, 0, 1)` | anything entering: sheet, toast, dialog | M3 tokens |
| standard accelerate | `cubic-bezier(0.3, 0, 1, 1)` | anything leaving | M3 tokens |
| CSS `ease` | `cubic-bezier(0.25, 0.1, 0.25, 1)` | **not movement** — asymmetric, "accelerates more sharply"; colour/hover only | [MDN](https://developer.mozilla.org/en-US/docs/Web/CSS/easing-function) |

Material `emphasized` has **no CSS bezier**: the token table reads "N/A (use Standard as a fallback)", because its Android form is a two-segment path (`M 0,0 C 0.05,0 … C 0.208,0.82 …`). Writing `cubic-bezier(0.2, 0, 0, 1)` and calling it emphasized is wrong — that is `standard`.
Same page warns the easing+duration system "is no longer maintained"; components moved to spring physics. Treat §2 as the legacy transition set.

## 3. The one spring worth having

Motion's own generator, `motion@14.14.0`, `spring(0.3, 0.15)` (visual duration 300ms, bounce 0.15) prints **550ms** and an overshoot of 0.61% (max stop 1.0061). Bake the string; ship no JS.

```css
--ease-spring: linear(0, 0.1157, 0.3366, 0.5536, 0.7259, 0.8465, 0.9234, 0.9681, 0.9916, 1.0023, 1.0059, 1.0061, 1.005, 1.0035, 1.0023, 1.0014, 1.0007, 1);
transition: transform 550ms var(--ease-spring); /* sheet, check pop, toast */
```

Validated in Chromium: `CSS.supports('transition-timing-function', …)` is true and CSSOM expands it to 18 evenly spaced stops. Safari needs 17.2+ for `linear()` ([MDN](https://developer.mozilla.org/en-US/docs/Web/CSS/easing-function/linear)), so keep a `cubic-bezier` declaration line above it.

Use it on a transform that lands **once** on one element. Do not use it for: exits (the tail delays the next state), scrims or opacity (overshoot is invisible at best), colour, staggered list entrances (they need a curve plus delay), or anything a thumb can re-trigger mid-flight — a spring interrupted 40ms in looks like a stutter, not physics.

Two traps: visual duration ≠ runtime — `spring(0.5, 0.2)` prints **900ms** at v14.14.0, not 500 (the docs' own example still says 800ms). And Apple's matching parameters are not these: its model is (duration, bounce) with bounce −1…1, 0 = default/critically damped, ~0.15 "not very bouncy", ~0.3 "noticeable", above 0.4 "too exaggerated" ([WWDC23](https://developer.apple.com/videos/play/wwdc2023/10158/)).

## 4. Three numbers people get wrong

| Wrong | Right | Why |
| --- | --- | --- |
| Press feedback 150ms | **70ms** | Carbon gives 70ms to "button and toggle" micro-interactions; 150ms is small *expansion*. `.hero-card` and `.rcard` animate `:active` at `.15s ease` — twice too slow to feel attached to the thumb. |
| Sheet opens in 300ms | **400ms** | M3 caption on `medium4`: FAB → Sheet is 400ms, card → full screen 500ms. 300ms is `medium2`, "medium area of the screen". |
| "Apple says 300ms" | **Apple publishes no duration** | The HIG Motion page (read in full 2026-11-28) contains no millisecond value at all — only 30–60fps for games and a 0.2Hz oscillation warning. Apple's timing advice is a spring (duration + bounce), not a fixed ms. |

## 5. Reduced motion — policy

1. Reduce removes movement, never information: opacity may still change; translate, scale and spring may not.
2. One global rule, delay included (Chromium-verified: a 0ms duration with a 200ms delay still measures `opacity: 0` under `animation-fill-mode: both`; `-1ms` measures `1`): `*,*::before,*::after{animation-duration:.01ms!important;animation-delay:-1ms!important;animation-iteration-count:1!important;transition-duration:.01ms!important}`
3. Never `animation:none` — `both`-filled keyframes would leave the element at its `from` state.
4. Loops (`.ck-ocr-scanning` sweep, skeleton shimmer) stop at one iteration and show a static bar or block, not a frozen half-frame.
5. No motion carries meaning that text does not also carry — HIG: "make motion optional".
6. CSS-only and unconditional: not toggled from JS, not overridable per component.
