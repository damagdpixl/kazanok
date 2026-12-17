# Gotchas — cooker (Kazanok)

Solved traps only: `symptom → cause → fix`. Still-open items live in
`KNOWNISSUES.md` (separate file, pilot D1) — this file explains the trap
pattern so the next agent does not re-derive it. Read headings at task start.

## Sync / plan model

- **Tombstone semantics changed in 1.2** → delete push now removes one dish by
  `slug` read from `op.data` and only tombstones when the dish list empties
  (`crates/cooker-server/src/sync.rs:266-290`); a pre-1.2 whole-day delete
  (`data = Null`) leaves `deleted_at_ms` unset and pull derives `deleted` from
  `data.is_null()` (`sync.rs:507`). Current Android sends `{"slug": …}`
  (`android/.../ui/screens/Plan.kt:159-160`). → Never assume "delete = tombstone":
  check the payload shape; the open classification/fix is KI-1 in `KNOWNISSUES.md`.
- **Plan-model changes break sync invariants a few releases later** → dish visible
  on Today but not Plan (`25a2f75`), fresh install not pulling plan + pushes
  dropping slugs (`84c4a7d`), generate using whole history (`68a55b7`), tombstone
  test broken by the same 1.2 change. → Any plan-model edit must re-check push/pull
  round-trip per record, not just compile + UI.
- **Cursor truncation on pull (solved)** → review blocker in 1.1; fixed and covered
  by `pull_pages_do_not_skip_rows`; migration `0003_sync.sql` on a legacy DB verified
  (v3, rows kept, `cid` backfilled, `changes` empty) — `docs/ISSUES-1.1.md` "Not issues".
- **Kill between apply and drop-op repeats the conflict toast** → `Sync.kt` pushAll
  applied then dropped the op in separate document writes (ISSUES K4). → Drop the op
  in the same write that applies the row.

## Receipts / OCR pipeline

- **Fiscal QR never carries line items** (all four council voices) → QR gives
  store/NIP/date/total only; items are OCR-only and always editable in UI, degrade
  to manual entry when confidence < 0.5 (`SPEC.md` §4.2, §9.4).
- **Three receipt inputs, one parser** → photo (QR + OCR items), e-paragon `.json`
  (exact items/discounts/deposit), fiscal `.pdf` (pypdfium2 render + OCR when the
  page has no text layer) — `README.md` "Behaviour that protects your data";
  evidence `reports/receipts-formats.md`, `reports/ocr-fix.md`.
- **OCR proof is synthetic-only** → pytest passes a synthetic fixture (`README.md`
  known limit 2; audit K-S5); a crumpled thermal print needs manual item fixes by
  design. Do not claim real-receipt accuracy from pytest.
- **Same receipt twice = one row** → photos stored by sha256 content hash, pruned
  after 90 days with their rows, orphan files swept (`README.md` Receipts §).

## Deploy / homelab / infra

- **Homelab builds nothing** → PC builds (`cargo build --release`, `docker save`),
  homelab only `docker load` + `up -d --no-build --force-recreate`
  (`infra/deploy_homelab.sh`, `HANDOFF-kazanok-1.1.md` constraints; note `SPEC.md`
  §7 originally said SSH disabled — the deploy script is the sanctioned path now,
  it uses `ssh -o BatchMode=yes hpt630`; verify before first use in a session).
- **SQLite must not live on the Windows bind mount** → WAL corrupts/is slow on
  9p/virtiofs (`SQLITE_BUSY`/`SQLITE_IOERR`); compose puts DB in named volume
  (`cooker-db → /db`), photos/tunnel URL stay on `./data → /data`
  (`infra/README.md` Troubleshooting; `SPEC.md` §9.9). `docker compose down -v`
  deletes the database.
- **Vault path is written twice** → `docker-compose.yml` bind source and
  `.env` `COOKER_VAULT_DIR`; change both or the container reads the old folder.
  Deploy script vault default (`40 Cooking`) differs from infra runbook
  (`00 Cooking`) — check `.env`/compose before shipping the vault
  (`infra/README.md` "The vault mount on Windows"; `infra/deploy_homelab.sh:23`).
- **`source .env` breaks on the vault path** → spaces in the path; export with
  quotes instead (`infra/README.md` dev-run section).
- **Token rotation needs a recreate, not a restart** → `restart` keeps the old
  environment; use `docker compose up -d cooker` after editing `.env`
  (`infra/README.md` "Bot token rotation").
- **Tunnel script kills only `:8790` cloudflared** → never `taskkill /IM
  cloudflared.exe` (kills this PC's named tunnels too); stop by PID in
  `data/tunnel.log` (`infra/README.md` tunnel section).
- **GLIBC mismatch kills the cooker container** → builder and runtime glibc must
  both be bookworm (`-slim-bookworm` builder matching `debian:bookworm-slim`)
  (`infra/README.md` Troubleshooting).
- **Homelab has no live vault by default** → app serves last parsed `recipes`
  table and `/api/refresh` fails loudly; move the folder (rsync/tar via deploy
  script) before switching hosts (`README.md` known limit 6; `SPEC.md` §9.10).

## Auth / bot

- **`initData` check-string excludes `hash` AND `signature`**, 24 h freshness,
  stateless 30-day bearer (`SPEC.md` §9.6) — including `signature` in the
  check-string is the classic silent-401.
- **Bot menu button needs a prior chat** → open `t.me/Cooker_..._bot`, press Start
  once, else `Bad Request: user not found` (`README.md` Bot §).
- **CLI-drawn-the-wrong-app 401 (solved, device artifact)** → sign-in QA first
  reported HTTP 401 because `pl.godzinywyplaty` was foreground on the emulator;
  manual curl with the same credentials returned token + 46 recipes
  (`HANDOFF-kazanok-1.1.md` "Last Verified QA"). → On a device 401, verify which
  app is foreground before blaming the server.

## Data-shaping traps (documented limits, not bugs)

- **No lemmatiser** → ingredient names keep note grammar («панчетти», «часнику»);
  merge-by-name keeps «сіль»/«солі» as two lines until renamed (`README.md`
  known limits 1, 4).
- **Same dish twice on a day doubles shopping quantities** → 1.2 plan does not
  deduplicate by design (`README.md` known limit 3; audit K-S2).
- **`qty: null` must flow intact** → 55/540 ingredient lines have no number; they
  reach UI as raw text, never rounded/converted, never in nutrition sums
  (`SPEC.md` §9.2); nutrition `None` renders «—», never 0.
