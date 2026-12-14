-- One-time secret notes. The browser encrypts before upload and keeps the key
-- in the share link's URL fragment, so this table only ever holds ciphertext.
CREATE TABLE secrets (
    id         TEXT PRIMARY KEY,
    user_id    TEXT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    ciphertext TEXT NOT NULL,
    expires_at INTEGER NOT NULL,
    created_at INTEGER NOT NULL
);
