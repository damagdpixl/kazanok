-- 0005 (1.2 P3): keep the OCR confidence of each receipt line, so the client can flag weak rows.
ALTER TABLE receipt_items ADD COLUMN confidence REAL NOT NULL DEFAULT 1.0;
