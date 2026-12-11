-- Each account gets its own notebook. Workspaces carry the owner; pages and
-- their subtrees are scoped through their workspace, uploads directly.
--
-- 'owner' is the password login. Everything that existed before this migration
-- belongs to it, which is what the column defaults do; new rows always name
-- their user explicitly. A Google account is a row with its email.
CREATE TABLE users (
    id         TEXT PRIMARY KEY,
    email      TEXT UNIQUE,
    created_at INTEGER NOT NULL
);

INSERT INTO users (id, email, created_at)
VALUES ('owner', NULL, CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER));

ALTER TABLE workspaces ADD COLUMN user_id TEXT NOT NULL DEFAULT 'owner';
ALTER TABLE uploads ADD COLUMN user_id TEXT NOT NULL DEFAULT 'owner';
ALTER TABLE sessions ADD COLUMN user_id TEXT NOT NULL DEFAULT 'owner';

CREATE INDEX idx_workspaces_user ON workspaces (user_id);
