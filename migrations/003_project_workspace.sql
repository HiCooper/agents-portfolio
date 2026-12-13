ALTER TABLE projects ADD COLUMN workspace TEXT;
UPDATE meta SET value = '3' WHERE key = 'schema_version';
