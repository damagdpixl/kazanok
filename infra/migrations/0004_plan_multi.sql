-- 0004: several dishes per day (owner decision F23b).
-- One row per day keeps the sync key stable; the dishes live in `slugs`.
ALTER TABLE plan ADD COLUMN slugs TEXT NOT NULL DEFAULT '';
UPDATE plan SET slugs = slug WHERE slugs = '';
