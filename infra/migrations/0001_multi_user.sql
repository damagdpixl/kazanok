-- 0001: single-tenant keys -> per-user keys.
--
-- `user_id` is `users.id`; for Telegram accounts that is the tg_id (mapped below), which is
-- also the id carried by bearer tokens. Forward-only: the runner stamps PRAGMA user_version.
-- Every existing row belongs to the only account in the old database, COOKER_OWNER_ID.

-- users: tg_id becomes optional, password login gets email/pass_hash, ids are never reused.
CREATE TABLE users_new (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  tg_id INTEGER UNIQUE,
  email TEXT COLLATE NOCASE UNIQUE,
  pass_hash TEXT,
  name TEXT,
  role TEXT NOT NULL DEFAULT 'member',
  created_at TEXT NOT NULL
);
INSERT INTO users_new (id, tg_id, name, role, created_at)
  SELECT COALESCE(tg_id, id), tg_id, name, role, created_at FROM users;
DROP TABLE users;
ALTER TABLE users_new RENAME TO users;

-- plan: one row per (user, day).
CREATE TABLE plan_new (
  user_id INTEGER NOT NULL REFERENCES users(id),
  day TEXT NOT NULL,
  slug TEXT NOT NULL,
  portions REAL NOT NULL DEFAULT 1.0,
  PRIMARY KEY (user_id, day)
);
INSERT INTO plan_new (user_id, day, slug, portions)
  SELECT 485547096, day, slug, portions FROM plan;
DROP TABLE plan;
ALTER TABLE plan_new RENAME TO plan;

-- pantry: norm is unique per user, not globally.
CREATE TABLE pantry_new (
  id INTEGER PRIMARY KEY,
  user_id INTEGER NOT NULL REFERENCES users(id),
  name TEXT NOT NULL,
  norm TEXT NOT NULL,
  qty REAL,
  unit TEXT,
  updated_at TEXT NOT NULL,
  UNIQUE (user_id, norm)
);
INSERT INTO pantry_new (id, user_id, name, norm, qty, unit, updated_at)
  SELECT id, 485547096, name, norm, qty, unit, updated_at FROM pantry;
DROP TABLE pantry;
ALTER TABLE pantry_new RENAME TO pantry;

-- shopping: ids stay client-facing; ownership is the (user_id, id) key.
CREATE TABLE shopping_new (
  id INTEGER PRIMARY KEY,
  user_id INTEGER NOT NULL REFERENCES users(id),
  name TEXT NOT NULL,
  norm TEXT NOT NULL,
  qty REAL,
  unit TEXT,
  category TEXT,
  source TEXT NOT NULL DEFAULT 'manual',
  done INTEGER NOT NULL DEFAULT 0,
  note TEXT,
  updated_at TEXT NOT NULL,
  UNIQUE (user_id, id)
);
INSERT INTO shopping_new (id, user_id, name, norm, qty, unit, category, source, done, note, updated_at)
  SELECT id, 485547096, name, norm, qty, unit, category, source, done, note, updated_at FROM shopping;
DROP TABLE shopping;
ALTER TABLE shopping_new RENAME TO shopping;

-- receipts gain an owner and a touch timestamp.
CREATE TABLE receipts_new (
  id INTEGER PRIMARY KEY,
  user_id INTEGER NOT NULL REFERENCES users(id),
  store TEXT,
  nip TEXT,
  day TEXT,
  total REAL,
  currency TEXT NOT NULL DEFAULT 'PLN',
  photo TEXT,
  qr_raw TEXT,
  engine TEXT,
  confidence REAL,
  created_by INTEGER,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);
INSERT INTO receipts_new
  (id, user_id, store, nip, day, total, currency, photo, qr_raw, engine, confidence, created_by, created_at, updated_at)
  SELECT id, 485547096, store, nip, day, total, currency, photo, qr_raw, engine, confidence, created_by, created_at, created_at
  FROM receipts;
CREATE TABLE receipt_items_new (
  id INTEGER PRIMARY KEY,
  receipt_id INTEGER NOT NULL REFERENCES receipts_new(id) ON DELETE CASCADE,
  user_id INTEGER NOT NULL REFERENCES users(id),
  name TEXT NOT NULL,
  qty REAL,
  unit TEXT,
  price REAL,
  category TEXT,
  matched_shopping_id INTEGER,
  updated_at TEXT NOT NULL
);
INSERT INTO receipt_items_new
  (id, receipt_id, user_id, name, qty, unit, price, category, matched_shopping_id, updated_at)
  SELECT ri.id, ri.receipt_id, 485547096, ri.name, ri.qty, ri.unit, ri.price, ri.category,
         ri.matched_shopping_id,
         COALESCE((SELECT r.created_at FROM receipts r WHERE r.id = ri.receipt_id),
                  strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
  FROM receipt_items ri;
DROP TABLE receipt_items;
DROP TABLE receipts;
-- SQLite rewrites receipt_items_new's foreign key when receipts_new is renamed.
ALTER TABLE receipts_new RENAME TO receipts;
ALTER TABLE receipt_items_new RENAME TO receipt_items;

-- Indexes from the v0 schema, recreated on the rebuilt tables.
CREATE INDEX IF NOT EXISTS idx_receipt_items_receipt ON receipt_items(receipt_id);
CREATE INDEX IF NOT EXISTS idx_receipts_day ON receipts(day);
CREATE INDEX IF NOT EXISTS idx_shopping_done ON shopping(done);
CREATE INDEX IF NOT EXISTS idx_plan_day ON plan(day);
