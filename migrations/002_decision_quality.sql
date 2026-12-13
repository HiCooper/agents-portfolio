ALTER TABLE decisions ADD COLUMN class TEXT NOT NULL DEFAULT 'general';
ALTER TABLE decisions ADD COLUMN outcome_json TEXT;
UPDATE meta SET value = '2' WHERE key = 'schema_version';
