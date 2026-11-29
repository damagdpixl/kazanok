# Multi-user schema migration (0001)

## What changed

- `infra/migrations/0001_multi_user.sql` — one forward-only migration that rebuilds
  `users`, `plan`, `pantry`, `shopping`, `receipts`, `receipt_items`.
- `db.rs` — `migrate()` applies each `infra/migrations/*.sql` in order, inside a transaction,
  and stamps `PRAGMA user_version` in the same transaction. `schema.sql` stays the v0 baseline;
  both a fresh database and the existing one are upgraded by the migration.
- `users`: `id INTEGER PRIMARY KEY AUTOINCREMENT`, `tg_id` nullable + UNIQUE,
  `email TEXT COLLATE NOCASE UNIQUE`, `pass_hash TEXT`.
- `plan`: `PRIMARY KEY (user_id, day)`.
- `pantry`: `UNIQUE (user_id, norm)`; `norm` is no longer globally unique.
- `shopping`: `UNIQUE (user_id, id)`; `norm` is not unique.
- `receipts` / `receipt_items`: `user_id INTEGER NOT NULL REFERENCES users(id)` and
  `updated_at TEXT NOT NULL`.
- Every existing row was backfilled to `485547096` (COOKER_OWNER_ID). The one existing user
  row was remapped from `id=1` to `id=485547096` so the foreign keys are valid and token
  `uid` is the same account id.
- Owner password seeding: `ensure_owner` / `seed_owner_password` read
  `COOKER_OWNER_EMAIL` + `COOKER_OWNER_PASSWORD` (loaded from `.env` by the server), hash
  once with Argon2id (`m=19456,t=2,p=1`), and leave the existing hash untouched on later boots.
  No plaintext is stored or logged. No register endpoint was added; the `invites` table is
  unchanged.
- API/bot queries touching these tables now filter `user_id`; `shopping_generate` deletes
  only `WHERE user_id = ? AND source = 'план'`. `receipts::patch` checks ownership before
  touching items.

## Verification (real output)

Test copy, never the live file:

```bash
S="C:/Users/Admin/AppData/Local/hermes/cache/scratch/cooker-mig6"
cp data/cooker.db "$S/cooker.db"
COOKER_BOT_TOKEN= COOKER_DATA_DIR="$S" COOKER_DB_PATH="$S/cooker.db" \
  COOKER_DEV_KEY=test-dev-key PORT=8795 HOST=127.0.0.1 ./target/debug/cooker-server.exe
```

Pre-migration copy:

```text
pre {'user_version': 0, 'counts': {'users': 1, 'recipes': 46, 'plan': 3, 'pantry': 0, 'shopping': 29, 'receipts': 1, 'receipt_items': 4}}
```

First boot:

```text
boot1 health_http=200
{"ok":true,"recipes":46,"version":"0.1.0"}
boot1 bootstrap_http=200
boot1 bootstrap recipes 46 plan 3 shopping 29 pantry 0
boot1 user_version 1 counts {'users': 1, 'recipes': 46, 'plan': 3, 'pantry': 0, 'shopping': 29, 'receipts': 1, 'receipt_items': 4}
boot1 owner 485547096 email_matches_env True params $argon2id$v=19$m=19456,t=2,p=1$...
boot1 owners {'plan': '485547096', 'pantry': None, 'shopping': '485547096', 'receipts': '485547096', 'receipt_items': '485547096'}
boot1 fk_check []
```

Second boot, same command and same database copy:

```text
boot2 health_http=200
boot2 bootstrap_http=200
boot2 bootstrap recipes 46 plan 3 shopping 29 pantry 0
boot2 user_version 1 counts {'users': 1, 'recipes': 46, 'plan': 3, 'pantry': 0, 'shopping': 29, 'receipts': 1, 'receipt_items': 4}
boot2 idempotent True
```

Isolation check on a separate copy with a throwaway second user (id 2):

```text
owner sees rows 29 USER2_ONLY visible False
user2 sees rows 1 USER2_ONLY visible True
after owner generate: user2 rows 1 owner rows 29
after user2 generate: user2 rows 0 owner rows 29 owner_unchanged True
```

`cargo test --workspace`:

```text
cooker-core: 14 passed
cooker-domain: 3 unit + 19 integration passed
cooker-server: 6 passed
cooker-tg: 15 passed
1 Telegram live test ignored
```

API smoke on the migrated copy: `/api/plan`, `/api/shopping`, `/api/pantry`, `/api/receipts`
(both with and without `month`), `/api/stats` (both), and the pantry/plan/shopping/receipt
mutations all returned `200`.

The new `db::tests::migrations_run_once_and_keys_are_per_user` covers: fresh migration,
second boot, composite `(user_id, day)` plan key, per-user `(user_id, norm)` pantry key,
nullable `tg_id`, case-insensitive email uniqueness, Argon2id params, and one-shot seeding.
`receipts::tests::list_filters_by_user_and_optional_month` covers the optional month branch
and the user filter.

## Notes / risks

- `user_id` is `users.id`. Telegram accounts keep `users.id = tg_id` (the migration remaps the
  existing owner and `ensure_owner` / bot inserts explicit ids); password-only accounts use
  autoincrement ids.
- `receipts.created_by` and `recipe_photos.uploaded_by` still hold Telegram ids and were left
  as-is; only the new `user_id` columns are ownership keys.
- `vault::refresh` still removes plan rows by slug globally when a recipe disappears from the
  vault (content-level cleanup). `receipts::prune` remains a global 90-day retention job.
- `android/` and `docs/PLAN-android-1.0.md` were already dirty from another agent and were not
  touched. Nothing was committed.
