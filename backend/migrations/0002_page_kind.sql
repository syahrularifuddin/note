-- The page kind lives in its own column so listings never parse page bodies.
-- pages.rs keeps it in sync with content.type on every create and body edit.
ALTER TABLE pages ADD COLUMN kind TEXT NOT NULL DEFAULT 'doc';

UPDATE pages SET kind = 'markdown'
WHERE json_valid(content) AND json_extract(content, '$.type') = 'markdown';
