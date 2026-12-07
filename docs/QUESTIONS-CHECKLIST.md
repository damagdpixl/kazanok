# QUESTIONS CHECKLIST — tick one box per question

How to use: put `[x]` on the option you choose (leave the rest `[ ]`), write anything extra on the `note:` line.
Nothing here is implemented yet — this is only for collecting decisions.

---

## A. Release blockers

### 1. Deploy the 1.1 server to the homelab now? (K1 — prod is on the 1.0 image)
- [x] A1a — Yes, deploy 1.1 now
- [ ] A1b — Later
- [ ] A1c — I will do it myself
- note: 

### 2. Rotate the auth bot token (it was pasted in chat)? (K2)
- [ ] A2a — Yes, I will revoke it in BotFather and give a new one
- [x] A2b — Later
- note:

### 3. Rename the default branch `master` → `main`?
- [x] A3a — Yes, rename on GitHub and push `main`
- [ ] A3b — Keep `master`
- [ ] A3c — I will rename it myself
- note: 

### 4. Who may create accounts?
- [x] A4a — Invite-only (P3)
- [ ] A4b — Owner-only for now
- [ ] A4c — Open registration
- note: 

---

## B. Sync hardening (1.1.1)

### 5. `changes` retention — how long to keep the change log? (K3)
- [ ] B5a — 30 days
- [ ] B5b — 90 days
- [x] B5c — Keep the 5 000 newest per user
- note: 

### 6. `sync_ops` retention (K3)
- [x] B6a — Same as `changes`
- [ ] B6b — 7 days
- [ ] B6c — Unbounded
- note: 

### 7. Kill mid-drain: drop the op together with the row write (atomic)? (K4)
- [x] B7a — Yes, make it atomic
- [ ] B7b — Keep as is
- note: 

### 8. Starving key: after 3 consecutive conflicts on one key, drop the op and keep the server row? (K9)
- [x] B8a — Yes, after 3
- [ ] B8b — After 5
- [ ] B8c — Never, always keep the local row
- note: 

### 9. Login rate limit 5 / 15 min per email — raise it? (K10)
- [x] B9a — 10
- [ ] B9b — 5 is fine
- [ ] B9c — Key by IP + email
- note: 

### 10. `/api/sync/state` semantics (K11)
- [x] B10a — Keep global max rev + document it
- [ ] B10b — Return the last consumed rev
- note: 

---

## C. Test matrix (1.1.1)

### 11. Second device for E1–E2 — two emulators OK? (K7)
- [ ] C11a — Yes, two emulators
- [x] C11b — I will bring a phone
- [ ] C11c — Skip E
- note: 

### 12. Re-run D1 (sign-in) with the fresh-bounds recipe and close it? (K5)
- [x] C12a — Yes
- [ ] C12b — Skip, I trust the earlier E2E
- note: 

### 13. D6–D8 (kill mid-drain, airplane mode, account switch) — run all? (K6)
- [x] C13a — All three
- [ ] C13b — Only account switch
- [ ] C13c — Skip
- note: 

### 14. F1–F2 (1.0 APK vs 1.1 server) — before or after the 1.1 deploy? (K8)
- [x] C14a — After the deploy
- [ ] C14b — Before
- [ ] C14c — Skip
- note: 

---

## D. Ingredient names and grammar (known limit 1)

### 15. Add a lemmatiser (normalise to nominative singular)?
- [x] D15a — Yes, in 1.2
- [ ] D15b — No, keep the note's grammar
- [ ] D15c — Only for the shopping list
- note: 

### 16. Which languages first?
- [ ] D16a — Ukrainian + Russian
- [ ] D16b — Ukrainian only
- [x] D16c — All three (uk + ru + pl)
- note: 

### 17. Where to normalise?
- [ ] D17a — Shopping list only
- [ ] D17b — Both (note + list)
- [x] D17c — At parse time
- note: 

### 18. Odd lines like «часнику» — show raw with a hint, or rewrite silently?
- [x] D18a — Rewrite + keep the raw form in the note
- [ ] D18b — Rewrite silently
- [ ] D18c — Leave as is
- note: 

---

## E. OCR (known limit 2)

### 19. Can you provide 5–10 real crumpled thermal receipts to test against?
- [ ] E19a — Yes
- [ ] E19b — No, synthetic only
- note: i have one photo already uploaded use it if you need more do synthetic

### 20. A screen to fix items before saving?
- [x] E20a — Yes, in 1.2
- [ ] E20b — No, edit later in the list
- note: 

### 21. Show a low-confidence marker per line?
- [x] E21a — Yes
- [ ] E21b — No
- note: 

### 22. Fiscal QR never carries line items — keep OCR-or-typed?
- [ ] E22a — Yes, documented
- [ ] E22b — Invest in a parser (no public spec)
- note: explain better

---

## F. Plan model (known limit 3)

### 23. One dish per day — keep it, or allow several?
- [ ] F23a — Keep one
- [x] F23b — Allow many
- note: 

### 24. A dish that covers 2 days — warn, skip, or auto-split ingredients?
- [ ] F24a — Warn and skip the duplicate
- [ ] F24b — Auto-split
- [x] F24c — No check
- note: 

### 25. Block adding the same dish twice on purpose?
- [x] F25a — Warn
- [ ] F25b — Block
- [ ] F25c — Allow
- note: 

---

## G. Merging by name (known limit 4)

### 26. «сіль» vs «солі» — merge by canonical form (needs Q15) or keep both?
- [ ] G26a — Merge after Q15
- [ ] G26b — Keep both lines
- [ ] G26c — Merge by exact match only
- note: explain cause that lokks like the default ukrainian grammar forms

### 27. A rename tool for one shopping line (and merge)?
- [x] G27a — Yes
- [ ] G27b — No
- note: 

---

## H. Prices (known limit 5)

### 28. Add a price source?
- [ ] H28a — Manual per item
- [x] H28b — Receipt total only
- [ ] H28c — None
- note: 

### 29. Show «overspend vs plan» once prices exist?
- [ ] H29a — Yes
- [x] H29b — No
- note: 

### 30. Currency?
- [x] H30a — PLN only
- [ ] H30b — PLN + UAH
- [ ] H30c — Multi-currency
- note: 

---

## I. Homelab `/vault` (known limit 6)

### 31. Move the vault to the homelab (rsync) so `/api/refresh` works there?
- [x] I31a — Yes
- [ ] I31b — No, keep the parsed table
- [ ] I31c — Later
- note: 

### 32. Who runs the rsync?
- [x] I32a — The deploy script
- [ ] I32b — Me, manually
- note: 

### 33. Refresh cadence?
- [ ] I33a — Nightly
- [ ] I33b — On boot
- [x] I33c — Both
- note: 

---

## J. 1.1 features still missing (P3/P4/P5)

### 34. Invite format?
- [x] J34a — 12-char base32
- [ ] J34b — 8-char emoji
- [ ] J34c — QR only
- note: 

### 35. Telegram verify — webhook or polling?
- [ ] J35a — Long polling
- [ ] J35b — Webhook via the tunnel
- note: explain diff and reccomend whats better

### 36. Receipt photo upload — 32 MB cap and a background OCR job?
- [x] J36a — Yes
- [ ] J36b — 16 MB
- [ ] J36c — 64 MB
- note: 

### 37. Receipt retention on the server?
- [x] J37a — 90 days
- [ ] J37b — 30 days
- [ ] J37c — 365 days
- note: 

### 38. Conflict UI — silent server-wins or a visible list?
- [ ] J38a — Silent + conflicts dir
- [x] J38b — Visible list in Settings
- note: 

---

## K. Process

### 39. Branch model for 1.1.x and 1.2?
- [x] K39a — `main`
- [ ] K39b — `master`
- [ ] K39c — Tags only
- note: 

### 40. Release cadence?
- [x] K40a — On demand
- [ ] K40b — Monthly
- note: 

### 41. Who signs off 1.2.0?
- [ ] K41a — Me, after the test matrix is green
- [x] K41b — Council first
- note: 

---

## Notes (free text)

- 
- 
- 