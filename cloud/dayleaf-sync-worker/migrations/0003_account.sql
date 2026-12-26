-- Single-owner account for this sync server. `id = 1` prevents any second account.
CREATE TABLE account (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  username TEXT NOT NULL,
  password_hash TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
) WITHOUT ROWID;

-- Signed-in devices (Desktop / iOS) and browser management sessions.
CREATE TABLE sessions (
  id TEXT PRIMARY KEY,
  sha256 TEXT NOT NULL UNIQUE,
  kind TEXT NOT NULL CHECK (kind IN ('device', 'web')),
  label TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  last_used_at INTEGER NOT NULL,
  expires_at INTEGER
) WITHOUT ROWID;
CREATE INDEX sessions_by_kind ON sessions (kind);

-- Drop any legacy API-key-approved grants before switching to account-based OAuth.
DELETE FROM grants;

-- Store client display name and activity timestamps so the owner can manage grants individually.
ALTER TABLE grants ADD COLUMN client_name TEXT NOT NULL DEFAULT '';
ALTER TABLE grants ADD COLUMN created_at INTEGER NOT NULL DEFAULT 0;
ALTER TABLE grants ADD COLUMN last_used_at INTEGER NOT NULL DEFAULT 0;
