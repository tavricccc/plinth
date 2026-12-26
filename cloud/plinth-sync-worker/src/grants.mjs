import { createHash, randomBytes, randomUUID } from "node:crypto";

/** Seconds that a token of each kind is valid. */
export const LIFETIME = { code: 60, access: 3600, refresh: 90 * 86_400 };
const TOUCH_INTERVAL = 60;

const now = () => Math.floor(Date.now() / 1000);
const hash = (token) => createHash("sha256").update(token).digest("hex");

/** Agents that may use the notes, and the codes and tokens they were given. */
export class Grants {
  constructor({ DB }) {
    this.db = DB;
  }

  /** Records an approval and returns the code that the agent exchanges for tokens. */
  async create({ clientId, clientName = "", approvedBy, vault, redirectUri, challenge }) {
    const id = randomUUID();
    const time = now();
    const code = this.#token(id, "code");
    await this.db.batch([
      this.db
        .prepare(
          `INSERT INTO grants (id, client_id, client_name, approved_by, vault, redirect_uri, challenge, created_at, last_used_at)
           VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)`,
        )
        .bind(id, clientId, clientName, approvedBy, vault, redirectUri, challenge, time, time),
      code.insert,
    ]);
    return code.token;
  }

  /** A new access and refresh token for grant `id`. */
  async issue(id) {
    const access = this.#token(id, "access");
    const refresh = this.#token(id, "refresh");
    await this.db.batch([
      access.insert,
      refresh.insert,
      this.db.prepare("UPDATE grants SET last_used_at = ? WHERE id = ?").bind(now(), id),
    ]);
    return { access: access.token, refresh: refresh.token };
  }

  #token(id, kind) {
    const token = randomBytes(32).toString("base64url");
    const insert = this.db
      .prepare("INSERT INTO grant_tokens (sha256, grant_id, kind, expires_at) VALUES (?, ?, ?, ?)")
      .bind(hash(token), id, kind, now() + LIFETIME[kind]);
    return { token, insert };
  }

  /** The grant that `token` belongs to, or `null` if it is unknown, expired or of another kind. */
  async find(token, kind) {
    const time = now();
    const row = await this.db
      .prepare(
        `SELECT g.id, g.client_id AS clientId, g.client_name AS clientName, g.approved_by AS approvedBy,
           g.vault, g.redirect_uri AS redirectUri, g.challenge, g.last_used_at AS lastUsedAt
         FROM grant_tokens t JOIN grants g ON g.id = t.grant_id
         WHERE t.sha256 = ? AND t.kind = ? AND t.expires_at > ?`,
      )
      .bind(hash(token), kind, time)
      .first();
    if (row !== null && kind === "access" && time - row.lastUsedAt >= TOUCH_INTERVAL) {
      await this.db
        .prepare("UPDATE grants SET last_used_at = ? WHERE id = ?")
        .bind(time, row.id)
        .run();
      row.lastUsedAt = time;
    }
    return row;
  }

  /** Finds the grant ID for any token kind (used for RFC 7009 revocation). */
  async findGrantId(token) {
    if (!token) return null;
    const row = await this.db
      .prepare("SELECT grant_id AS id FROM grant_tokens WHERE sha256 = ?")
      .bind(hash(token))
      .first();
    return row?.id ?? null;
  }

  /** Marks `token` as used. False if it already was, more than `grace` seconds ago. */
  async spend(token, grace = 0) {
    const time = now();
    const first = await this.db
      .prepare(
        "UPDATE grant_tokens SET spent_at = ? WHERE sha256 = ? AND spent_at IS NULL RETURNING sha256",
      )
      .bind(time, hash(token))
      .first();
    if (first !== null) return true;
    const row = await this.db
      .prepare("SELECT spent_at AS at FROM grant_tokens WHERE sha256 = ?")
      .bind(hash(token))
      .first();
    return row !== null && time - row.at < grace;
  }

  /** Active grants that still have at least one unexpired access or refresh token. */
  async list() {
    const time = now();
    const { results } = await this.db
      .prepare(
        `SELECT g.id, g.client_name AS clientName, g.vault, g.created_at AS createdAt, g.last_used_at AS lastUsedAt
         FROM grants g
         WHERE EXISTS (
           SELECT 1 FROM grant_tokens t
           WHERE t.grant_id = g.id AND t.kind IN ('access', 'refresh') AND t.expires_at > ?
         )
         ORDER BY g.last_used_at DESC`,
      )
      .bind(time)
      .all();
    return results;
  }

  /** Ends a grant together with all its tokens. */
  async revoke(id) {
    await this.db.prepare("DELETE FROM grants WHERE id = ?").bind(id).run();
  }

  async collectGarbage(time = now()) {
    await this.db.batch([
      this.db.prepare("DELETE FROM grant_tokens WHERE expires_at <= ?").bind(time),
      this.db.prepare(
        "DELETE FROM grants WHERE NOT EXISTS (SELECT 1 FROM grant_tokens t WHERE t.grant_id = grants.id)",
      ),
    ]);
  }
}
