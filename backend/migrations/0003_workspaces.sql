-- A workspace is a separate page tree. Every page carries its workspace id;
-- children always share their parent's, which pages.rs enforces. Existing pages
-- land in the default workspace. No REFERENCES clause: SQLite refuses to add a
-- foreign key column with a non-NULL default, and a workspace with pages can
-- not be deleted (see workspaces.rs).
CREATE TABLE workspaces (
    id         TEXT PRIMARY KEY,
    name       TEXT NOT NULL,
    created_at INTEGER NOT NULL
);

INSERT INTO workspaces (id, name, created_at)
VALUES ('default', 'Personal', CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER));

ALTER TABLE pages ADD COLUMN workspace_id TEXT NOT NULL DEFAULT 'default';

CREATE INDEX idx_pages_workspace ON pages (workspace_id, deleted_at);
