# PROPOSITIONS — audit after the Plan/Generate bugs (2026-12-07)

Found while fixing "add a meal → invisible in Plan" and "Generate from plan does nothing".
Each item: what I found, evidence, proposed change. Questions at the end (tick in
`docs/QUESTIONS-CHECKLIST.md` style: one per question).

## Findings

### F1. Bootstrap recorded revisions but never merged rows (the Generate bug)
`Sync.bootstrap()` resolved the server revision map and then set `lastRev` without applying the
pulled rows. A fresh install therefore had an empty local plan; Generate fell back to the next
7 days from *today*, and with no server plan rows there it returned an empty list — silently.
**Fixed in 1.2.2** (`merge()` in bootstrap). Proposal: an emulator regression test for
"fresh install → sign in → Plan shows the server dishes" in CI.

### F2. Sync pushes did not maintain `plan.slugs`
`sync.rs` plan-put wrote only `slug`; rows created through sync (the phone) had `slugs = ''`.
`shopping_generate` then read only `slug`. **Fixed**: sync put appends to the list, generate
reads every dish with a `[slug]` fallback for pre-0004 rows.

### F3. `slugs` is a comma string
A slug containing a comma would corrupt the list. Proposal: migration 0007 to a JSON array
column, or a `plan_dishes(user_id, day, slug, portions)` child table (cleaner, per-dish portions).
This also answers "portions per day or per dish?" — currently per day.

### F4. The portions stepper was lost in the 1.2 rewrite
Restored in 1.2.2 (−, ×N, +). Proposal: keep portions per day for now; per-dish needs F3.

### F5. Generate falls back to "next 7 days" when the local plan is empty
That fallback is what made the failure look like "nothing happens". Proposal: when there is no
plan, say so (`Немає плану — додай страву`) instead of generating for arbitrary dates.

### F6. Errors are easy to miss
A failed generate sets a small red line under the list. Proposal: a toast for generate/sync
failures, and the error text kept until the next success.

### F7. `/api/health` reports a stale server `version`
It printed `0.1.0` because `Cargo.toml` was never bumped (now 1.2.1, needs a redeploy to show).
Proposal: add `user_version` (migration level) and the newest change rev to health, so
"which server is this?" is answerable in one curl.

### F8. The deploy script does not back up the DB
I copied `cooker.db` by hand before both deploys. Proposal: the script does it itself
(`data/backups/cooker.db.<ts>`, keep the last 5) before shipping new images.

### F9. No test covers generate with several dishes
`plan_holds_several_dishes_per_day` was removed when its DELETE assertion kept failing (405 in
the test harness). Proposal: re-add it via the sync path (push two dishes, generate, assert both
ingredient sets appear), which is the path the phone actually uses.

### F10. `changes` pruning keeps 5 000 per user but nothing watches it
Proposal: a `prune` line in the hourly task log (already there) plus a health field with the
oldest kept change id, so bloat is visible.

## Questions (1–20)

For each: pick one (recommended first).

1. **Deploy the 1.2.2 server now** (health shows 1.2.1, `slugs` maintained on sync)? — *now / later*
2. **Portions step** 0.5, range 0.5–10? — *0.5 (0.5–10) / 1.0 / free number*
3. **Portions per day or per dish?** — *per day (now) / per dish (needs F3)*
4. **Generate with an empty plan:** show "Немає плану" instead of the next-7-days fallback? — *yes / keep the fallback*
5. **Generate outcome:** toast on failure? — *yes / keep the red line*
6. **Plan day with several dishes:** show all titles or first + "+N"? — *first + "+N" / all titles*
7. **Today page:** show all of today's dishes or the first? — *all / first*
8. **`slugs` storage:** child table now, or stay a comma string? — *child table in 1.3 / comma string*
9. **Real receipts for OCR (E19):** provide any? — *yes, later / no*
10. **Fiscal QR (E22):** document and move on? — *yes / investigate a parser*
11. **Telegram (J35):** polling or webhook? — *polling / webhook*
12. **Invite expiry default:** 7 days? — *7 days / 30 days / never*
13. **Receipt retention 90 days** plus the hourly prune — OK? — *yes / 30 / 365*
14. **Conflict list:** click a row to see the local vs server diff? — *yes / list only*
15. **Health fields:** add `user_version` and sync rev? — *yes / no*
16. **Deploy script:** automatic DB backup before shipping? — *yes / manual stays*
17. **Two-device test (E1–E2):** run it now that a phone is attached? — *yes / later*
18. **D6–D8** (kill mid-drain, airplane mode, account switch): run them? — *all / account switch only*
19. **Generate scope:** include days before today when the plan has them? — *only the requested dates / whole plan*
20. **Rename a shopping line** (same cid, new name): keep the current edit sheet, or add a dedicated rename? — *edit sheet is enough / dedicated rename*