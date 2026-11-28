# Cooker — motion + photos integration (2026-11-28)

All numbers below come from tool output in this session, not from memory.

## What shipped

| Area | Change | File |
|---|---|---|
| Static assets | `GET /assets/{*path}`, refuses `..`, immutable cache | `crates/cooker-server/src/api.rs` |
| Dev HTML | non-prod reads `web/index.html` from disk per request (no rebuild per CSS tweak) | `api.rs` |
| Theme | measured contrast fixes inlined (date 4.40→6.04:1, disabled 2.14→5.33:1, skeleton 1.95→4.95:1) | `web/index.html` |
| Header bar | `tg.setHeaderColor('#f6f1e7')` — was dark `#0b0c10` on a paper theme | `index.html:1659` |
| Motion CSS | 8 modules inlined: route, cards, check, sheet, numbers, receipt, load, nav | `web/index.html` |
| Old motion | killed `ck-sheet-in`, `ck-tick`, `ck-thumb`, `ck-toast-*` (they replayed on every `render()`) | `index.html` |
| Hooks | `MOTION` controller: route enter on key change only, `data-tap` per finger tap, sheet `is-open`/`is-closing`, toast `is-leaving`, `--tab-index`, `is-scrolled`, button `is-loading`/`is-done` | `index.html` |
| Receipts | `is-scanning` / `is-ok` / `is-fail` — OCR wait (1–8 s) now shows one honest state | `index.html` |
| Two-tap danger | `is-armed` + «Натисни ще раз» inside `confirmSheet` | `index.html` |
| Photos | 45 dish WebP (640×480, 1.55 MB total) + `manifest.json` + `CREDITS.md`; emoji stamp stays as fallback | `web/assets/dishes/`, `tools/fetch_photos.py` |
| Photo picks | every photo eyeballed via contact sheets (vision gate); `NONE` dishes keep the emoji | `tools/dishes.json` |

## Verified in Chromium 390×844 (real server, not demo)

- 46 recipe cards; only in-viewport photos decode (`loading=lazy`), 14 loaded at first paint.
- Tap on a shopping row: `data-tap="check"` lands on that row only; `m-check-stamp 180ms`,
  `m-check-qty 160ms`, `m-check-tick 90ms` all `finished` — nothing re-animates on the next render.
- Route change: `.screen.is-enter` + `#app.m-route.m-route-back`, 4 block animations, all done < 250 ms.
- Sheet: `is-open`, `m-sheet-in 0.32s`; close sets `is-closing`, node removed after 210 ms.
- Toast: `is-open` → `m-sheet-toast-in 0.18s`, `is-leaving` at 2.6 s, removed at 2.8 s.
- `/assets/probe.css` → 200 `text/css`; `/assets/../../.env` → 404.
- `cargo test --workspace`: 57 passed, 0 failed.

## Perf contract (measured by the probe task, headless Chrome @ 4× CPU)

| elements | property | dropped frames |
|---:|---|---:|
| 80 | transform + opacity | 0 % |
| 80 | box-shadow | 38.5 % |
| 40 | width | 24.4 % |

Rule kept: animate `transform`/`opacity` only, never `box-shadow`/`width`/`height`; ≤3 animated
elements at once; stagger 16–22 ms capped at 242 ms; every loop cancelable by
`html[data-motion="off"]` and `prefers-reduced-motion`.

## Known gaps

- Photos need a real login: an unauthenticated client used to fall back to 12 mock recipes,
  which is why the owner saw names but no photos. Fixed — any 401 now renders an honest «Вхід»
  screen, and the dev key works in prod when `COOKER_DEV_KEY` is set (compose passes it).
- 2 of 46 dishes have no photo: `kurytsa-s-ananasamy-pod-syrom-s-kashei`, `podlyvka-yz-utynykh-zheludochkov-s-hrechkoi`
  — the free pool had no usable image; emoji stamp shows instead.
- Photo set is CC0/PDM/CC-BY only (share-alike refused); attribution lives in `web/assets/dishes/CREDITS.md`,
  currently in English, not yet linked from a screen.
- `prefers-reduced-motion` was verified by rule inspection, not on a real device.
- Bot `Start` still not pressed by the owner → `initData` login unverified end-to-end.
