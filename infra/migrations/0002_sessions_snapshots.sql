-- 0002: device sessions and whole-state snapshots (1.0 backup).
--
-- Bearer tokens are random 32-byte hex; only their sha256 is stored, so a database copy cannot
-- be replayed. A row with revoked_at set is dead even if the token still exists on a phone.

CREATE TABLE sessions (
  token_hash TEXT PRIMARY KEY,
  user_id INTEGER NOT NULL REFERENCES users(id),
  device TEXT,
  created_at TEXT NOT NULL,
  last_seen TEXT NOT NULL,
  revoked_at TEXT
);
CREATE INDEX idx_sessions_user ON sessions(user_id);

-- One row per uploaded backup; `path` is the file under <data>/snapshots/<user>/.
CREATE TABLE snapshots (
  id INTEGER PRIMARY KEY,
  user_id INTEGER NOT NULL REFERENCES users(id),
  path TEXT NOT NULL,
  bytes INTEGER NOT NULL,
  gzip INTEGER NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL
);
CREATE INDEX idx_snapshots_user ON snapshots(user_id, id);
