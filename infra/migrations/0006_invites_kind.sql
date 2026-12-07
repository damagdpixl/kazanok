-- 0006 (1.2 P7, J34a): invites carry a kind and an expiry.
ALTER TABLE invites ADD COLUMN kind TEXT NOT NULL DEFAULT 'user';
ALTER TABLE invites ADD COLUMN expires_at_ms INTEGER NOT NULL DEFAULT 0;
