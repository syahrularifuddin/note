-- Pages form a tree. `position` is a fixed-width base36 sort key, so a reorder
-- writes exactly one row (see src/position.rs) and ORDER BY position is stable.
CREATE TABLE pages (
    id           TEXT PRIMARY KEY,
    parent_id    TEXT REFERENCES pages(id) ON DELETE CASCADE,
    title        TEXT NOT NULL DEFAULT '',
    icon         TEXT,
    content      TEXT NOT NULL DEFAULT '{"type":"doc","content":[]}',
    content_text TEXT NOT NULL DEFAULT '',
    position     TEXT NOT NULL,
    version      INTEGER NOT NULL DEFAULT 1,
    created_at   INTEGER NOT NULL,
    updated_at   INTEGER NOT NULL,
    deleted_at   INTEGER,
    -- identifies one delete operation, so restoring a page does not resurrect
    -- descendants that were already in the trash before it was deleted
    trash_group  TEXT
);

CREATE INDEX idx_pages_parent ON pages (parent_id, position);
CREATE INDEX idx_pages_deleted ON pages (deleted_at);

-- Full-text search over title + derived plain text. External content keeps the
-- index in sync with triggers below, so the page row stays the only source.
CREATE VIRTUAL TABLE pages_fts USING fts5(
    title,
    content_text,
    content = 'pages',
    content_rowid = 'rowid',
    tokenize = 'unicode61 remove_diacritics 2'
);

CREATE TRIGGER pages_fts_insert AFTER INSERT ON pages BEGIN
    INSERT INTO pages_fts (rowid, title, content_text)
    VALUES (new.rowid, new.title, new.content_text);
END;

CREATE TRIGGER pages_fts_delete AFTER DELETE ON pages BEGIN
    INSERT INTO pages_fts (pages_fts, rowid, title, content_text)
    VALUES ('delete', old.rowid, old.title, old.content_text);
END;

CREATE TRIGGER pages_fts_update AFTER UPDATE ON pages BEGIN
    INSERT INTO pages_fts (pages_fts, rowid, title, content_text)
    VALUES ('delete', old.rowid, old.title, old.content_text);
    INSERT INTO pages_fts (rowid, title, content_text)
    VALUES (new.rowid, new.title, new.content_text);
END;

-- Session tokens are stored hashed: a leaked database cannot be used to log in.
CREATE TABLE sessions (
    token_hash TEXT PRIMARY KEY,
    created_at INTEGER NOT NULL,
    expires_at INTEGER NOT NULL
);

CREATE TABLE uploads (
    id         TEXT PRIMARY KEY,
    filename   TEXT NOT NULL,
    mime       TEXT NOT NULL,
    size       INTEGER NOT NULL,
    created_at INTEGER NOT NULL
);
