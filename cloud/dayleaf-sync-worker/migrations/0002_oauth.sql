-- Agents that were let in through the sign-in page. `approved_by` is the SHA-256 of the access
-- token that was entered there: once that token is replaced, the grant is worthless.
CREATE TABLE grants (
  id TEXT PRIMARY KEY,
  client_id TEXT NOT NULL,
  approved_by TEXT NOT NULL,
  vault TEXT NOT NULL,
  redirect_uri TEXT NOT NULL,
  challenge TEXT NOT NULL
) WITHOUT ROWID;

-- Codes and tokens issued for a grant, stored as SHA-256. Spent ones are kept until they expire,
-- because using one a second time means that it was stolen.
CREATE TABLE grant_tokens (
  sha256 TEXT PRIMARY KEY,
  grant_id TEXT NOT NULL REFERENCES grants (id) ON DELETE CASCADE,
  kind TEXT NOT NULL CHECK (kind IN ('code', 'access', 'refresh')),
  expires_at INTEGER NOT NULL,
  spent_at INTEGER
) WITHOUT ROWID;
CREATE INDEX grant_tokens_by_grant ON grant_tokens (grant_id);
