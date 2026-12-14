-- Optional passphrase on a secret. The browser derives a proof from the
-- passphrase and the link key; only its hash is stored here. A reveal must
-- present the proof, and a few wrong tries delete the note, so someone who
-- intercepts the link cannot download the ciphertext to guess offline.
ALTER TABLE secrets ADD COLUMN auth_hash TEXT;
ALTER TABLE secrets ADD COLUMN attempts_left INTEGER NOT NULL DEFAULT 5;

-- Every create sweeps expired notes.
CREATE INDEX idx_secrets_expires ON secrets (expires_at);
