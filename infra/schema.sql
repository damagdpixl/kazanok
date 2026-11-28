-- Cooker schema v1 (SQLite, WAL). Applied idempotently at startup.
PRAGMA journal_mode=WAL;
PRAGMA foreign_keys=ON;

CREATE TABLE IF NOT EXISTS schema_version (version INTEGER NOT NULL);

CREATE TABLE IF NOT EXISTS users (
  id INTEGER PRIMARY KEY,
  tg_id INTEGER UNIQUE NOT NULL,
  name TEXT,
  role TEXT NOT NULL DEFAULT 'member',
  created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS invites (
  code TEXT PRIMARY KEY,
  created_by INTEGER,
  used_by INTEGER,
  used_at TEXT,
  created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS recipes (
  slug TEXT PRIMARY KEY,
  title TEXT NOT NULL,
  emoji TEXT,
  kind TEXT NOT NULL,
  time_min INTEGER,
  servings REAL NOT NULL DEFAULT 2,
  sort INTEGER NOT NULL DEFAULT 0,
  json TEXT NOT NULL,
  parsed_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS plan (
  day TEXT PRIMARY KEY,
  slug TEXT NOT NULL,
  portions REAL NOT NULL DEFAULT 1.0
);

CREATE TABLE IF NOT EXISTS pantry (
  id INTEGER PRIMARY KEY,
  name TEXT NOT NULL,
  norm TEXT NOT NULL UNIQUE,
  qty REAL,
  unit TEXT,
  updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS shopping (
  id INTEGER PRIMARY KEY,
  name TEXT NOT NULL,
  norm TEXT NOT NULL,
  qty REAL,
  unit TEXT,
  category TEXT,
  source TEXT NOT NULL DEFAULT 'manual',
  done INTEGER NOT NULL DEFAULT 0,
  note TEXT,
  updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS receipts (
  id INTEGER PRIMARY KEY,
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
  created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS receipt_items (
  id INTEGER PRIMARY KEY,
  receipt_id INTEGER NOT NULL REFERENCES receipts(id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  qty REAL,
  unit TEXT,
  price REAL,
  category TEXT,
  matched_shopping_id INTEGER
);
CREATE INDEX IF NOT EXISTS idx_receipt_items_receipt ON receipt_items(receipt_id);
CREATE INDEX IF NOT EXISTS idx_receipts_day ON receipts(day);

CREATE TABLE IF NOT EXISTS settings (
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_shopping_done ON shopping(done);
CREATE INDEX IF NOT EXISTS idx_plan_day ON plan(day);

-- Dish photos. `path` is the public URL (`/photos/<hash>.webp`); files live under <data>/photos.
CREATE TABLE IF NOT EXISTS recipe_photos (
  id INTEGER PRIMARY KEY,
  recipe_id TEXT NOT NULL,
  path TEXT NOT NULL,
  bytes INTEGER,
  is_primary INTEGER NOT NULL DEFAULT 0,
  uploaded_by INTEGER,
  created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_photo_recipe ON recipe_photos(recipe_id, is_primary);
