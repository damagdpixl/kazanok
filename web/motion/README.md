# Motion files

Three files, one direction of dependency — never the reverse:

1. `motion/tokens.css` — **tokens**. Values only, no selectors: duration scale,
   easing set, stagger step, semantic shorthands. The single source of numbers.
2. `motion/signature.css` — **signature**. The 90% case: three signature
   moments (feed entrance, OCR lifecycle, sheet choreography) on real classes.
3. `motion/AUDIT.md` — **audited overrides**. Line-by-line verdicts on today's
   CSS; any override must still pass the six checks below.

`motion/PRINCIPLES.md` is the *why* behind all three, not a fourth layer.
Load order: `index.html` `<style>` → `tokens.css` → `signature.css` → overrides.

## Quality checklist — 6 yes/no

- [ ] Purpose: does this motion give feedback, guide attention, or signal state?
- [ ] One hero per beat — is no more than 1/3 of elements moving at once?
- [ ] Duration matches the element-type table; entrance longer than exit?
- [ ] Directional easing: ease-out in, ease-in out, no linear spatial movement?
- [ ] Two properties max, transform + opacity, no layout-triggering animation?
- [ ] Reduced-motion kills spatial movement, and stagger total stays <500ms?

Source: LottieFiles/motion-design-skill (MIT) — vendor/motion-design-skill/LICENSE.
