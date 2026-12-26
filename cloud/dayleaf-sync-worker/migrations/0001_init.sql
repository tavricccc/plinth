-- File contents, addressed by SHA-256. `storage` says what `body` holds:
-- 'text' (searchable), 'base64', or 'r2' (the key of the object in the bucket).
CREATE TABLE blobs (
  sha256 TEXT PRIMARY KEY,
  size INTEGER NOT NULL,
  storage TEXT NOT NULL CHECK (storage IN ('text', 'base64', 'r2')),
  title TEXT,
  body TEXT,
  touched_at INTEGER NOT NULL
);

-- One row per change of a vault. The primary key is the lock: two writers that started from the
-- same version cannot both insert the next one.
CREATE TABLE commits (
  vault TEXT NOT NULL,
  version INTEGER NOT NULL,
  author TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  PRIMARY KEY (vault, version)
) WITHOUT ROWID;

-- Current files of every vault.
CREATE TABLE files (
  vault TEXT NOT NULL,
  path TEXT NOT NULL,
  sha256 TEXT NOT NULL REFERENCES blobs (sha256),
  modified_at INTEGER NOT NULL,
  PRIMARY KEY (vault, path)
) WITHOUT ROWID;
CREATE INDEX files_by_blob ON files (sha256);

-- The file list of the newest version as it is sent to devices. They ask for it every minute, and
-- one row costs far less than reading all files.
CREATE TABLE manifests (
  vault TEXT PRIMARY KEY,
  version INTEGER NOT NULL,
  body TEXT NOT NULL
) WITHOUT ROWID;

-- What each commit did to each path; `sha256` is NULL for a deletion.
CREATE TABLE revisions (
  vault TEXT NOT NULL,
  path TEXT NOT NULL,
  version INTEGER NOT NULL,
  sha256 TEXT REFERENCES blobs (sha256),
  PRIMARY KEY (vault, path, version)
) WITHOUT ROWID;
CREATE INDEX revisions_by_blob ON revisions (sha256);
