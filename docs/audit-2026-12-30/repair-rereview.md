# Parent repair after rereview (2026-12-30)

Rereview S2-1 (`nutrition.rs` `major_unweighable` vetoed known to-taste condiments such as oil/sugar):

- `crates/cooker-domain/src/nutrition.rs`: replaced the broad "known food is never major" rule
  with `TO_TASTE_OK` (seasonings + `olej`/`oliwa`/`cukier`) so salt/pepper/oil/sugar to taste do
  not veto a weighed recipe, while bulk known foods (bread, meat) to taste still return `None`.
- `crates/cooker-domain/tests/domain.rs`: added control `[Курка 200 g, Картопля 500 g, Цибуля 100 g, Олія to_taste]` → `Some`, `known_weight == 800`.

Verified with GNU host toolchain (Docker daemon was down):

```
RUSTC=.../stable-x86_64-pc-windows-gnu/bin/rustc.exe \
RUSTDOC=.../stable-x86_64-pc-windows-gnu/bin/rustdoc.exe \
CARGO_TARGET_DIR=D:/Ai/tmp/cooker-gnu-test \
cargo test --offline --target x86_64-pc-windows-gnu -p cooker-domain
```

Observed: domain unit 7 passed, integration `tests/domain.rs` 24 passed, 0 failed.

S3 residual from rereview: `README.md:50` says vault mount `rw` — matches `docker-compose*.yml`
(no `:ro` flag); `README.md:65` describes app behaviour (vault read-only to the app), so both
statements are accurate; left unchanged.
