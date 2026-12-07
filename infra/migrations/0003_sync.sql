-- 0003: per-record sync for `plan` and `shopping`.
--
-- The only order that matters is `changes.id`, an append-only integer sequence assigned by SQLite.
-- A phone clock never decides. `plan` has a natural key (`day`); `shopping` gets a client `cid`.
-- Receipts stay out: OCR creates them server-side and `GET /api/receipts` is authoritative.

CREATE TABLE changes (
  id         INTEGER PRIMARY KEY AUTOINCREMENT,
  user_id    INTEGER NOT NULL,
  entity     TEXT    NOT NULL,           -- 'plan' | 'shopping'
  entity_key TEXT    NOT NULL,           -- plan: day; shopping: cid
  op         TEXT    NOT NULL,           -- 'put' | 'delete'
  at_ms      INTEGER NOT NULL
);
CREATE INDEX idx_changes_user ON changes(user_id, id);

-- Idempotency: a retried batch must return the first result, not apply twice.
CREATE TABLE sync_ops (
  user_id INTEGER NOT NULL,
  op_id   TEXT    NOT NULL,
  result  TEXT    NOT NULL,
  at_ms   INTEGER NOT NULL,
  PRIMARY KEY (user_id, op_id)
);

ALTER TABLE plan     ADD COLUMN updated_at_ms INTEGER NOT NULL DEFAULT 0;
ALTER TABLE plan     ADD COLUMN deleted_at_ms INTEGER;
ALTER TABLE shopping ADD COLUMN cid TEXT;
ALTER TABLE shopping ADD COLUMN deleted_at_ms INTEGER;

-- Give every legacy row a stable identity before the unique index goes on. Generated rows keep a
-- `gen-<norm>` cid so a later `shopping_generate` can match them instead of re-inserting.
UPDATE shopping SET cid = 'srv-' || id
  WHERE cid IS NULL AND source <> 'план';
UPDATE shopping SET cid = 'gen-' || norm
  WHERE cid IS NULL AND source = 'план';
-- Two generated rows with the same norm would violate the index; suffix the later one.
UPDATE shopping SET cid = cid || '-' || id
  WHERE cid IN (SELECT cid FROM shopping GROUP BY user_id, cid HAVING COUNT(*) > 1);

UPDATE plan SET updated_at_ms = CAST(strftime('%s','now') AS INTEGER) * 1000;

CREATE UNIQUE INDEX idx_shopping_cid ON shopping(user_id, cid);
CREATE INDEX idx_plan_live     ON plan(user_id, day)     WHERE deleted_at_ms IS NULL;
CREATE INDEX idx_shopping_live ON shopping(user_id, cid) WHERE deleted_at_ms IS NULL;

-- Triggers, not handlers, write the log: a forgotten INSERT is a silent lost update.
-- Millisecond timestamps come from SQLite so a trigger needs no Rust.
CREATE TRIGGER plan_ai AFTER INSERT ON plan BEGIN
  INSERT INTO changes(user_id, entity, entity_key, op, at_ms)
  VALUES (NEW.user_id, 'plan', NEW.day,
          CASE WHEN NEW.deleted_at_ms IS NULL THEN 'put' ELSE 'delete' END,
          CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER));
END;

CREATE TRIGGER plan_au AFTER UPDATE ON plan BEGIN
  INSERT INTO changes(user_id, entity, entity_key, op, at_ms)
  VALUES (NEW.user_id, 'plan', NEW.day,
          CASE WHEN NEW.deleted_at_ms IS NULL THEN 'put' ELSE 'delete' END,
          CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER));
END;

CREATE TRIGGER shopping_ai AFTER INSERT ON shopping BEGIN
  INSERT INTO changes(user_id, entity, entity_key, op, at_ms)
  VALUES (NEW.user_id, 'shopping', COALESCE(NEW.cid, 'srv-' || NEW.id),
          CASE WHEN NEW.deleted_at_ms IS NULL THEN 'put' ELSE 'delete' END,
          CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER));
END;

CREATE TRIGGER shopping_au AFTER UPDATE ON shopping BEGIN
  INSERT INTO changes(user_id, entity, entity_key, op, at_ms)
  VALUES (NEW.user_id, 'shopping', COALESCE(NEW.cid, 'srv-' || NEW.id),
          CASE WHEN NEW.deleted_at_ms IS NULL THEN 'put' ELSE 'delete' END,
          CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER));
END;

-- Safety net: handlers soft-delete, but a hard DELETE (a future refactor, a manual fix) must not
-- leave other devices re-pushing the row under a new cid forever.
CREATE TRIGGER shopping_ad AFTER DELETE ON shopping BEGIN
  INSERT INTO changes(user_id, entity, entity_key, op, at_ms)
  VALUES (OLD.user_id, 'shopping', COALESCE(OLD.cid, 'srv-' || OLD.id), 'delete',
          CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER));
END;
