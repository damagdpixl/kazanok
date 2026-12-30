# Scout report — OCR sidecar (`ocr/`) + web Mini App (`web/`), 2026-12-30

Read-only bug hunt for `nginx`/kazanok run `kazanok-bughunt-1230`. Scope:
`ocr/pipeline.py`, `ocr/server.py`, `ocr/tests/`, `ocr/README.md`, `web/index.html`,
`web/motion2/`, `web/assets/`. No code edited. Baseline docs read first:
`DECISIONS.md`, `KNOWNISSUES.md`, `GOTCHAS.md`, `SPEC.md` (§4.2, §5, §9), `README.md`,
`D:/Ai/reports/bugs-godziny-kazanok-2026-12-16.md` §2.

Baseline verified today: `ocr/.venv/Scripts/python.exe -m pytest ocr/tests -q` →
**13 passed in 10.19s** (audit §2 baseline of 13 passed confirmed; README's "7 tests" is stale).
Worktree remained clean after the run (`git status --short` empty).

## Re-verification of audit 2026-12-16 §2 claims touching OCR/web

| Claim | Today | Evidence |
|---|---|---|
| OCR pytest 13 passed | **CONFIRMED** | 13 passed in 10.19s, `ocr/.venv/Scripts/python.exe -m pytest ocr/tests -q` |
| README test counts stale (K-V2) | **CONFIRMED** | `ocr/README.md:108-119` shows 7 tests; `README.md:155` says 7; actual suite has 13 |
| OCR proven on synthetic fixture only (K-S5) | **CONFIRMED** | tests build synthetic PNGs + saved OCR text/e-paragon fixtures; no real photo; `ocr/README.md:95` says so |
| K-V1 plan tombstone / sync, K-V2 server counts | out of this scout's scope | server/sync code not audited here |

## Findings — VERIFIED

| ID | Sev | File:line | Defect | Concrete repro / evidence |
|---|---|---|---|---|
| OW-1 | S2 | `ocr/pipeline.py:31, 241-262, 219-224` | `MONEY` regex does not allow a space thousands separator, so Polish amounts ≥ 1000 zł are truncated (total and item price/name wrong). README explicitly claims spaces are handled (`ocr/README.md:75`). | `parse_total(["SUMA PLN 1 234,56"])` → `234.56`; `parse_total(["TOTAL 1 234,56"])` → `None` (TOTAL_EXACT misses it, TOTAL_KEYS has no TOTAL); `parse_items(["ROWER GORSKI 1 234,56"])` → name `"ROWER GORSKI 1"`, price `234.56`. Control: `parse_total(["SUMA PLN 1234,56"])` → `1234.56`. |
| OW-2 | S2 | `ocr/pipeline.py:148-152, 219-220` | `SKIP` matching is plain substring, so any product line containing a skipped token is silently dropped. `KARTA` matches Polish product `KARTACZE` (also a risk for other stems). | `parse_items(["KARTACZE 500G 5,99"])` → `[]`; `parse_items(["KARTACZE 1 x 5,99 5,99C"])` → `[]`. |
| OW-3 | S2 | `web/index.html:2903-2919` | `uploadReceipt()` has `try/finally` but **no `catch`**: a failed upload (HTTP 5xx, network, OCR error) throws an unhandled rejection, never sets `is-fail`, never toasts an error. Only `finally` clears `is-scanning` after 600 ms, so the user sees “Розпізнаю чек…” then nothing. | Static path: `api('/api/receipts', {method:'POST', body:fd})` rejection at line 2910 skips lines 2911-2916 and exits via `finally` 2917-2919; compare the photo-upload handler at 2506-2514 which does catch/toast. |
| OW-4 | S2 | `web/index.html:2586-2601, 2622-2628, 2685-2692, 2697-2710, 2736-2743, 2750-2761, 2867-2878, 2884-2898` | Mutation handlers disable buttons before `await api(...)` and have no `catch`/re-enable: on API failure controls stay disabled forever (e.g. “Додаю…”, “Зберігаю…”, “Виконую…”/DEL), unhandled rejections; the shopping add form also clears `input.value` at line 2754 before the request, losing typed input on failure. | Static: `save.disabled = true` 2868 then `await api` 2872 with no catch; `cta.disabled = true` 2587 → `await` 2596; `b.disabled = true` 2623 → `await` 2624; add form `input.value=''` 2754 → `await` 2755. Only photo upload (2506, 2524) and `confirmSheet` (2338) handle errors. |
| OW-5 | S3 | `web/index.html:2970-2975` | First load failure (non-401, e.g. 500/network) rethrows out of `render()` after `load()`, leaving the skeleton permanently on screen; no error message or retry. | `try { await load(); } catch (e) { if (!authNeeded) throw e; }` — `load()` rejects on any `api()` error (2170); render exits before building a screen. |
| OW-6 | S3 | `ocr/pipeline.py:476-477` | Operator-precedence bug in e-paragon `raw_text`: `([name_line] + items + [TOTAL]) if total is not None else [name_line]` means that when `total is None`, **all item/header lines are dropped** (`raw_text == ""`). | `analyze_eparagon(b'{"body":[{"sellLine":{"name":"MLEKO","quantity":1,"total":329}}],"header":[]}')["raw_text"]` → `''`. |
| OW-7 | S3 | `ocr/pipeline.py:437-441, 478-490` | E-paragon `sumInCurrency` with missing/None total fields returns `total = 0.0` (via `_grosze(None)`), and an empty/unknown e-paragon JSON returns `confidence: 1.0`; contract says `null` when not found, never invented (`ocr/README.md:51`, SPEC §4.2). | `analyze_eparagon(...{"sumInCurrency":{"fiscalTotal":None}}...)[total]` → `0.0`. `analyze_eparagon(b'{"body":[],"header":[]}')` → `confidence 1.0`, `total None`, `items []`. |
| OW-8 | S3 | `ocr/pipeline.py:400-402, 449-450` | `_html_text` only handles `&nbsp;` and `&quot;`; `&amp;`, `&lt;`, numeric entities leak into `raw_text`/header-derived text. | `analyze_eparagon` header `"<b>Sklep &amp; Co</b> &lt;x&gt;"` → `raw_text` contains `"Sklep &amp; Co &lt;x&gt;"`. |
| OW-9 | S3 | `ocr/pipeline.py:309-316` | `parse_time` validates the hour but not minutes/seconds; malformed OCR time produces an invalid time string. | `parse_time("Data 28/11/2026 12:99:99")` → `"12:99"`. |
| OW-10 | S3 | `ocr/server.py:30-37` | Multipart parser accepts only parts whose `Content-Type` maintype is `image`: a multipart PDF or e-paragon JSON part (`application/pdf`, `application/json`) is rejected `400 "no image part"`, even though README documents multipart input for `/ocr` and PDF/JSON receipts are supported. | `server._source(b'--X\\r\\nContent-Disposition: form-data; name="file"; filename="r.pdf"\\r\\nContent-Type: application/pdf\\r\\n\\r\\n%PDF-1.4 test\\r\\n--X--\\r\\n', 'multipart/form-data; boundary=X')` → `ValueError: no image part`; same body with `image/jpeg` returns bytes. |
| OW-11 | S3 | `web/index.html:2106-2136` | Dev key in `?key=` is removed from the URL only after a successful token exchange; if `/api/auth/dev` fails or throws, the secret stays in address bar/browser history (line 2128-2132 inside the success path). | Static: `if (devKey) { ... history.replaceState(...key deleted...) }` runs only after `res.ok` and `j.token`. |
| OW-12 | S3 | `ocr/README.md:43, 55, 72, 75` + `ocr/tests/test_ocr.py:108` | README parsing/contract drifts from code: NIP is documented with dashes kept (`526-104-48-67`) but code/test return digits only (`5261044867`); timeout documented 10 s but default is 120 s (`server.py:17`); “spaces/comma handled” for totals is false (OW-1); time documented “first HH:MM” while code prefers `HH:MM:SS`. | Compare lines cited with `parse_nip("NIP: 526-104-48-67")` → `"5261044867"`, `server.TIMEOUT` default 120. |

## Findings — SUSPECTED (plausible from code; needs schema/owner or runtime confirmation)

| ID | Sev | File:line | Hypothesis | Why suspected / what would confirm |
|---|---|---|---|---|
| OW-S1 | S3 | `ocr/server.py:63-70` | Negative `Content-Length` is not rejected: `int(header)` accepts `-1`, passes the `> MAX_BYTES` check, then `self.rfile.read(-1)` reads until EOF and can hang a handler thread (no socket timeout). | Static only; needs raw-socket request `Content-Length: -1` to confirm. Loopback-only sidecar limits exposure. |
| OW-S2 | S3 | `ocr/server.py:18, 77-79, 89-91` | `POOL.submit(...).result(timeout=TIMEOUT)` does not cancel the worker on timeout; timed-out OCR/photo jobs continue in the 2-worker pool (and OCR is serialised behind `_engine_lock`), so abandoned jobs can queue later requests and cause repeated 504s. | Static; would reproduce only with >120 s OCR/photo jobs. |
| OW-S3 | S3 | `ocr/pipeline.py:421-424, 435` | `discountLine` assumes positive `value`: a negative discount value (schema allows signed?) is *added* to the line (`_line - (-x)`), inflating the item price. | Verified behavior `value=-100` on 499 → 599; real e-paragon schema sign unknown (fixture uses positive 330). |
| OW-S4 | S3 | `ocr/pipeline.py:416-419, 435` | Storno `sellLine` only negates `qty`; `_line` is clamped with `max(0.0, ...)`, so a negative storno total becomes price 0.0 rather than a negative-credit line. | Fixture has `isStorno: false` only; needs a real storno e-paragon sample. |
| OW-S5 | S3 | `ocr/pipeline.py:400-402, 449-450` | If a real e-paragon variant sends `headerTextLines` as an array, `_html_text` calls `re.sub` on a list → `TypeError` → 422. Fixture uses a string. | Confirmed `list` input raises `TypeError: expected string or bytes-like object, got 'list'`; schema variant unconfirmed. |
| OW-S6 | S3 | `web/index.html:2144-2172` | Concurrent 401 handling in `load()`'s `Promise.all` can race: one handler's `localStorage.removeItem('cooker_token')` may delete the token another handler just stored, and in `?key=` dev flow the first handler strips `key` from the URL before the second's `ensureAuth()` reads it → spurious auth screen. | Static interleaving only; Telegram path likely re-auths via `initData`, dev-key path more exposed. Needs browser/server race reproduction. |
| OW-S7 | S3 | `web/index.html:2807-2814, 2842-2844` | Receipt list/detail assume non-null `store`/`day`: `r.store.slice(0,1)` / `hue(r.store)` and `b.day.localeCompare(a.day)` throw or render NaN/empty if legacy/partial rows have NULL columns (Rust `receipts::get` returns these as `Option`). | Static; normal ingest sets `НЕВІДОМО`/today, so needs a DB row with NULL store/day. |
| OW-S8 | S3 | `web/index.html:2831-2901` | Web receipt detail ignores per-line `confidence` returned by the API (Rust defaults 1.0, Android flags <0.6 per commit `0da56da`); weak OCR rows are not flagged in the web Mini App. | Feature-parity gap / possible omission; no owner decision found in DECISIONS/SPEC §5 requiring web flagging. |
| OW-S9 | S3 | `ocr/pipeline.py:351-360, 405-490` | `/ocr` with `{"image_path": "..."}` reads any local file path and, for a valid e-paragon JSON, returns its parsed `raw_text`; sidecar has no auth. Mitigated by loopback-only binding (`server.py:100,105`; compose publishes `127.0.0.1:8801`). | Security hygiene only under local-access threat model; not reachable from the public tunnel. |

No XSS / escaping findings in shipped web code: `web/index.html` builds DOM via `h()` with `document.createTextNode`/`setAttribute`; no `innerHTML`/`insertAdjacentHTML`/`eval` in `index.html` (grep clean). `style` only gets numeric hue; `src`/`href` are fixed prefixes plus server slug. `web/motion2/*-demo.html` use `innerHTML` with static literals (comments say so) and are not served by `cooker-server` (`web/assets` is the asset root), so they are dev artifacts, not prod XSS.

## By-design / owner-gated / documented limits — NOT bugs (do not change)

- **Fiscal QR carries store/NIP/date/total only; items are OCR-only and editable** — `SPEC.md` §9.4, `GOTCHAS.md:30-32`; `pipeline.py` not parsing QR is intentional.
- **Confidence < 0.5 → manual entry; QR adds +0.15 capped 1.0, missing total halves** — SPEC §4.2, `ocr/README.md:59-62`; code matches.
- **OCR real thermal accuracy unmeasured** — README known limit 2, KI-8/K-S5; pytest proves synthetic fixture only (confirmed).
- **8 MB OCR cap vs 32 MB receipt upload** — owner open decision `O-photo-size` (`DECISIONS.md:27`); sidecar rejects >8 MB (`pipeline.py:27`, `server.py:67`) while server accepts 32 MB upload and falls back to manual receipt (`receipts.rs:38-47`). Do not change the cap before owner call; note only.
- **No lemmatiser / duplicate ingredient lines** — README limits 1 & 4; not OCR/web scope.
- **Sidecar has no auth and binds loopback; compose publishes `127.0.0.1:8801` only** — SPEC §4.2 / docker-compose, by design (except OW-S9 hygiene note).
- **Web `?demo=1` mock mode and `?key=` dev login** — documented dev paths (`README.md:39-40`); Telegram SDK external script is the intended integration.
- **Motion2 demo HTML `innerHTML`** — static literals only, not shipped/served; no user data.
- **No build step, one-file Mini App** — SPEC §5 / README layout, by design.

## Not checked / limits

- Did not run a live browser/emulator against `cooker-server`; web findings are static code-path analysis (HTML/JS read in full; line numbers cited).
- Did not run Docker OCR image or real receipt OCR; sidecar findings verified with in-process Python using `ocr/.venv/Scripts/python.exe`.
- Server/sync (K-V1 etc.) and Android are other scouts' scope; only cross-checked Rust callers (`receipts.rs`, `photos.rs`, `api.rs` auth/receipts) to verify contracts.
