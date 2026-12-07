# QUESTIONS — 41 decisions that unblock Kazanok 1.1 → 1.2

Written 2026-12-07. Answer in order; **A** blocks the release, **B–C** block 1.1.1, **D–K** shape 1.2.
Each line: question → why it matters → options (recommended first) → unblocks.

## A. Release blockers (answer first)

1. **Deploy the 1.1 server to the homelab now?** Prod is on the 1.0 image, so no 1.1 APK can sync.
   → *yes, I'll run `infra/deploy_homelab.sh` / no, later / no, I'll do it myself* → **K1**
2. **Rotate the auth bot token (pasted in chat)?** BotFather `/revoke`, then one line in `.env`.
   → *yes, I'll revoke and paste a new one / do it later* → **K2**
3. **Rename the default branch `master` → `main`?** The repo was created with `master`; that is why the push went there.
   → *yes, rename on GitHub and push `main` / keep `master` / I'll rename* → branch hygiene
4. **Who may create accounts?** Registration is still owner-only.
   → *invite-only (P3) / owner-only for now / open* → **K12**

## B. Sync hardening (1.1.1)

5. **`changes` retention:** how long to keep the change log?
   → *30 days / 90 days / keep 5 000 newest per user* → **K3**
6. **`sync_ops` retention:** same question for the idempotency table.
   → *same as changes / 7 days / unbounded* → **K3**
7. **Kill mid-drain (K4):** drop the op together with the row write (atomic) — any objection?
   → *yes, make it atomic / keep as is* → **K4**
8. **Starving key (K9):** after 3 consecutive conflicts on one key, drop the op and keep the server row?
   → *yes / after 5 / never, always keep the local row* → **K9**
9. **Login rate limit 5 / 15 min per email (K10):** raise it?
   → *10 / 5 is fine / key by IP+email* → **K10**
10. **`/api/sync/state` semantics (K11):** keep global max rev, or return the last consumed rev?
    → *keep global max + document it / return last consumed* → **K11**

## C. Test matrix (1.1.1)

11. **Second device for E1–E2:** a second emulator is enough — OK to run two AVDs?
    → *yes, two emulators / I'll bring a phone / skip E* → **K7**
12. **D1 retest:** run it with the fresh-bounds recipe and close it?
    → *yes / skip, I trust the earlier E2E* → **K5**
13. **D6–D8 (kill, airplane, account switch):** run all three?
    → *all / only account switch / skip* → **K6**
14. **F1–F2 (1.0 APK vs 1.1 server):** run before or after the 1.1 deploy?
    → *after deploy / before / skip* → **K8**

## D. Ingredient names and grammar (known limit 1)

15. **Lemmatiser:** add a small Ukrainian/Russian/Polish normaliser (nominative singular)?
    → *yes, 1.2 / no, keep the note's grammar / only for the shopping list* → 1.2 P1
16. **If yes:** which languages first?
    → *uk+ru / uk only / all three* → 1.2 P1
17. **Where to normalise:** at parse time (note stays as written) or only in the shopping list?
    → *shopping list only / both / parse time* → 1.2 P1
18. **Odd lines like «часнику»:** show the raw form with a hint, or silently rewrite?
    → *rewrite + keep raw in the note / rewrite silently / leave as is* → 1.2 P1

## E. OCR (known limit 2)

19. **Real receipts:** can you provide 5–10 crumpled thermal photos to test against?
    → *yes / no, synthetic only* → 1.2 P3
20. **Manual fix flow:** a screen to correct items before saving?
    → *yes, 1.2 / no, edit later in the list* → 1.2 P3
21. **Confidence:** show a low-confidence marker per line?
    → *yes / no* → 1.2 P3
22. **Fiscal QR:** it never carries line items — keep OCR-or-typed?
    → *yes, documented / invest in a parser (no public spec)* → 1.2 P3

## F. Plan model (known limit 3)

23. **One dish per day:** keep it, or allow several?
    → *keep one / allow many* → 1.2 P2
24. **A dish covering 2 days:** warn, skip, or auto-split ingredients?
    → *warn and skip the duplicate / auto-split / no check* → 1.2 P2
25. **Plan dedup:** block adding the same dish twice on purpose?
    → *warn / block / allow* → 1.2 P2

## G. Merging by name (known limit 4)

26. **«сіль» vs «солі»:** merge by canonical form (needs 15) or keep both lines?
    → *merge after 15 / keep both / merge by exact match only* → 1.2 P1
27. **Rename tool:** a way to rename one shopping line and merge?
    → *yes / no* → 1.2 P1

## H. Prices (known limit 5)

28. **Prices:** add a price source (manual per item / receipt total / none)?
    → *manual per item / receipt total only / none* → 1.2 P4
29. **«Overspend vs plan»:** show it once prices exist?
    → *yes / no* → 1.2 P4
30. **Currency:** PLN only, or multi-currency?
    → *PLN / PLN+UA / multi* → 1.2 P4

## I. Homelab `/vault` (known limit 6)

31. **Move the vault to the homelab (rsync) so `/api/refresh` works there?**
    → *yes / no, keep the parsed table / later* → 1.2 P5
32. **Who runs the rsync:** you or the deploy script?
    → *deploy script / me, manually* → 1.2 P5
33. **Refresh cadence:** on boot only, or nightly?
    → *nightly / on boot / both* → 1.2 P5

## J. 1.1 features still missing (P3/P4/P5)

34. **Invite format:** 12-char base32 or 8-char emoji?
    → *base32 / emoji / QR only* → **K12**
35. **Telegram verify:** webhook (needs the tunnel) or long polling?
    → *polling / webhook* → **K12**
36. **Receipt photo upload:** 32 MB cap and a background OCR job — OK?
    → *yes / 16 MB / 64 MB* → **K12**
37. **Receipts on the server:** keep 90-day retention?
    → *yes / 30 / 365* → 1.2 P6
38. **Conflict UI:** silent server-wins or a visible list of overwritten rows?
    → *silent + conflicts dir / visible list in Settings* → **K13**

## K. Process

39. **Branch model:** `master` or `main` for 1.1.x patches and 1.2?
    → *main / master / tags only* → process
40. **Release cadence:** patch on demand, or a monthly cut?
    → *on demand / monthly* → process
41. **Who signs off 1.2.0:** you, after the test matrix is green?
    → *yes / council first* → process