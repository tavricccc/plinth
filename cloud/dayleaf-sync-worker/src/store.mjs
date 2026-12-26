import { createHash, randomUUID } from "node:crypto";

import { decodeText, foldCase, titleOf } from "./text.mjs";

/** Largest file kept in D1, whose rows end at 2 MB; base64 adds a third. */
const D1_LIMIT = 1_400_000;
/** Largest file list that is stored ready to send; the limit of a row again. */
const MANIFEST_LIMIT = 1_900_000;
/** Largest file kept in R2: a Worker has 128 MB of memory. */
const R2_LIMIT = 50_000_000;
const DAY = 86_400;
const HISTORY_DAYS = 90;
const UNUSED_BLOB_DAYS = 7;

const NOTES = `b.storage = 'text' AND f.path NOT LIKE '.dayleaf/trash/%' AND (f.path LIKE '%.md' OR f.path LIKE '%.markdown' OR f.path LIKE '%.txt')`;
const FROM = "FROM files f JOIN blobs b ON b.sha256 = f.sha256";
const NOTE_COLUMNS = "f.path, f.sha256, f.modified_at AS modified, b.title, b.size";

const now = () => Math.floor(Date.now() / 1000);

/** Another writer was faster; read again and retry. */
export class VersionConflict extends Error {}
/** A commit names content that was never uploaded. */
export class MissingBlob extends Error {}
/** The file does not fit in the configured storage. */
export class TooLarge extends Error {}

/** Files of all vaults: current state, history and contents. */
export class Store {
  constructor({ DB, BLOBS }) {
    this.db = DB;
    this.bucket = BLOBS;
  }

  async version(vault) {
    const row = await this.#version(vault).first();
    return row.version;
  }

  #version(vault) {
    return this.db
      .prepare("SELECT coalesce(max(version), 0) AS version FROM commits WHERE vault = ?")
      .bind(vault);
  }

  /** Version and all files of a vault, read at the same moment. */
  async snapshot(vault) {
    const [version, files] = await this.db.batch([
      this.#version(vault),
      this.db
        .prepare(
          `SELECT f.path, f.sha256, b.size, f.modified_at AS modified ${FROM} WHERE f.vault = ?`,
        )
        .bind(vault),
    ]);
    return { version: version.results[0].version, files: files.results };
  }

  /** The newest file list as JSON, with its version. */
  async manifest(vault, validator) {
    const stored = await this.db
      .prepare(
        `WITH latest AS (SELECT coalesce(max(version), 0) AS version FROM commits WHERE vault = ?1)
         SELECT latest.version, CASE WHEN latest.version = ?2 THEN NULL ELSE m.body END AS body FROM latest LEFT JOIN manifests m
           ON m.vault = ?1 AND m.version = latest.version`,
      )
      .bind(vault, validator)
      .first();
    if (stored.version === validator) return { version: validator, body: null };
    if (stored.body !== null) return stored;
    if (stored.version === 0) return { version: 0, body: '{"version":1,"files":{}}' };

    const { version, files } = await this.snapshot(vault);
    const entries = files.map((file) => [
      file.path,
      { blobHash: file.sha256, size: file.size, modifiedUnix: file.modified },
    ]);
    const body = JSON.stringify({ version: 1, files: Object.fromEntries(entries) });
    if (version > 0 && Buffer.byteLength(body) <= MANIFEST_LIMIT) {
      await this.db
        .prepare(
          `INSERT INTO manifests (vault, version, body) VALUES (?, ?, ?)
           ON CONFLICT (vault) DO UPDATE SET version = excluded.version, body = excluded.body
           WHERE excluded.version > version`,
        )
        .bind(vault, version, body)
        .run();
    }
    return { version, body };
  }

  /**
   * Applies `changes` (`{ path, sha256, modified }`, with `sha256: null` to delete) on top of
   * `base`, completely or not at all, and returns the new version. `purged` lists the items that
   * left Recently Deleted for good (`{ path, original }`); their history goes with them.
   */
  async commit(vault, base, author, changes, purged = []) {
    const version = base + 1;
    const rows = JSON.stringify(changes);
    let results;
    try {
      results = await this.db.batch([
        this.db
          .prepare("INSERT INTO commits (vault, version, author, created_at) VALUES (?, ?, ?, ?)")
          .bind(vault, version, author, now()),
        this.db
          .prepare(
            `DELETE FROM files WHERE vault = ?1 AND path IN
               (SELECT value ->> 'path' FROM json_each(?2) WHERE value ->> 'sha256' IS NULL)`,
          )
          .bind(vault, rows),
        this.db
          .prepare(
            `INSERT INTO files (vault, path, sha256, modified_at)
             SELECT ?1, value ->> 'path', value ->> 'sha256', value ->> 'modified'
             FROM json_each(?2) WHERE value ->> 'sha256' IS NOT NULL
             ON CONFLICT (vault, path) DO UPDATE
             SET sha256 = excluded.sha256, modified_at = excluded.modified_at`,
          )
          .bind(vault, rows),
        this.db
          .prepare(
            `INSERT INTO revisions (vault, path, version, sha256)
             SELECT ?1, value ->> 'path', ?3, value ->> 'sha256' FROM json_each(?2)`,
          )
          .bind(vault, rows, version),
        ...(purged.length ? [this.#forget(vault, purged)] : []),
      ]);
    } catch (error) {
      if (/UNIQUE constraint failed: commits/.test(error.message)) throw new VersionConflict();
      if (/FOREIGN KEY constraint failed/.test(error.message)) throw new MissingBlob();
      throw error;
    }
    if (purged.length) {
      const hashes = results.at(-1).results.map((row) => row.sha256).filter(Boolean);
      await this.#dropBlobs(
        "sha256 IN (SELECT value FROM json_each(?))",
        JSON.stringify([...new Set(hashes)]),
      );
    }
    return version;
  }

  /**
   * Deletes the revisions of purged items: those in the trash, those at the original path up to the
   * deletion, and those under earlier names. A rename shows as the same content leaving one path and
   * arriving at another in one version. A newer note at the same path keeps its own history.
   */
  #forget(vault, purged) {
    return this.db
      .prepare(
        `WITH RECURSIVE
         trashed (path, original, version) AS (
           SELECT value ->> 'path', value ->> 'original',
             (SELECT min(version) FROM revisions WHERE vault = ?1 AND path = value ->> 'path')
           FROM json_each(?2)
         ),
         doomed (path, version) AS (
           SELECT original, version FROM trashed
           UNION
           SELECT gone.path, gone.version
           FROM doomed d
           JOIN revisions r ON r.vault = ?1 AND r.path = d.path AND r.version < d.version
           JOIN blobs b ON b.sha256 = r.sha256 AND b.size > 0
           JOIN revisions old ON old.sha256 = r.sha256 AND old.vault = ?1
             AND old.version < r.version AND old.path <> r.path
           JOIN revisions gone ON gone.vault = ?1 AND gone.path = old.path
             AND gone.version = r.version AND gone.sha256 IS NULL
         )
         DELETE FROM revisions WHERE vault = ?1 AND (
           path IN (SELECT path FROM trashed)
           OR (path, version) IN (
             SELECT r.path, r.version FROM doomed d
             JOIN revisions r ON r.vault = ?1 AND r.path = d.path
               AND (r.version < d.version OR (r.version = d.version AND r.sha256 IS NULL))
           )
         ) RETURNING sha256`,
      )
      .bind(vault, JSON.stringify(purged));
  }

  /** Deletes the contents that match `condition` and that no file or revision refers to. */
  async #dropBlobs(condition, value) {
    const { results } = await this.db
      .prepare(
        `DELETE FROM blobs WHERE ${condition}
           AND NOT EXISTS (SELECT 1 FROM files f WHERE f.sha256 = blobs.sha256)
           AND NOT EXISTS (SELECT 1 FROM revisions r WHERE r.sha256 = blobs.sha256)
         RETURNING storage, body`,
      )
      .bind(value)
      .all();
    const keys = results.filter((row) => row.storage === "r2").map((row) => row.body);
    for (let i = 0; i < keys.length; i += 1000) {
      await this.bucket?.delete(keys.slice(i, i + 1000));
    }
  }

  /** Whether `sha256` is stored. Keeps it for another week, since it is about to be used. */
  async hasBlob(sha256) {
    const row = await this.db
      .prepare("UPDATE blobs SET touched_at = ? WHERE sha256 = ? RETURNING size")
      .bind(now(), sha256)
      .first();
    return row !== null;
  }

  /** Contents of `sha256` as something `Response` accepts, or `null`. */
  async blob(sha256) {
    const row = await this.db
      .prepare("SELECT storage, body FROM blobs WHERE sha256 = ?")
      .bind(sha256)
      .first();
    if (row === null) return null;
    if (row.storage === "text") return row.body;
    if (row.storage === "base64") return Buffer.from(row.body, "base64");
    return (await this.bucket?.get(row.body))?.body ?? null;
  }

  /** Stores `bytes` and returns their SHA-256. */
  async putBlob(bytes, expected) {
    const sha256 = createHash("sha256").update(bytes).digest("hex");
    if (expected !== undefined && sha256 !== expected) return null;
    const small = bytes.byteLength <= D1_LIMIT;
    const text = small ? decodeText(bytes) : null;
    let storage = "text";
    let body = text;
    if (text === null) {
      storage = this.bucket ? "r2" : "base64";
      if (storage === "base64" && !small) {
        throw new TooLarge("Files over 1.4 MB need an R2 bucket; see the README");
      }
      if (bytes.byteLength > R2_LIMIT) throw new TooLarge("Files over 50 MB are not synced");
      // Every upload gets its own key, so the cleanup of an old copy cannot hit a new one.
      body = this.bucket ? `${sha256}/${randomUUID()}` : Buffer.from(bytes).toString("base64");
      await this.bucket?.put(body, bytes);
    }
    const row = await this.db
      .prepare(
        `INSERT INTO blobs (sha256, size, storage, title, body, touched_at)
         VALUES (?, ?, ?, ?, ?, ?)
         ON CONFLICT (sha256) DO UPDATE SET touched_at = excluded.touched_at
         RETURNING CASE storage WHEN 'r2' THEN body END AS key`,
      )
      .bind(sha256, bytes.byteLength, storage, text === null ? null : titleOf(text), body, now())
      .first();
    if (storage === "r2" && row.key !== body) await this.bucket.delete(body);
    return sha256;
  }

  /** The note at `path` with its text, ignoring letter case if there is no exact match. */
  note(vault, path) {
    return this.db
      .prepare(
        `SELECT ${NOTE_COLUMNS}, b.body ${FROM}
         WHERE f.vault = ?1 AND ${NOTES} AND f.path = ?2 COLLATE NOCASE
         ORDER BY f.path = ?2 DESC LIMIT 1`,
      )
      .bind(vault, path)
      .first();
  }

  /**
   * Path of a file other than `except` that keeps `path` from being created: one at the same path,
   * ignoring letter case, one where `path` needs a folder, or one in a folder named `path`.
   */
  async blocking(vault, path, except = "") {
    const row = await this.db
      .prepare(
        `SELECT path FROM files WHERE vault = ?1 AND path <> ?3 AND (
           lower(path) = ?2
           OR substr(?2, 1, length(path) + 1) = lower(path) || '/'
           OR substr(lower(path), 1, length(?2) + 1) = ?2 || '/'
         ) LIMIT 1`,
      )
      .bind(vault, foldCase(path), except)
      .first();
    return row?.path ?? null;
  }

  /** Newest notes first. */
  async notes(vault, { folder, limit, offset }) {
    const { results } = await this.db
      .prepare(
        `SELECT ${NOTE_COLUMNS} ${FROM}
         WHERE f.vault = ?1 AND ${NOTES} AND substr(f.path, 1, length(?2)) = ?2
         ORDER BY f.modified_at DESC, f.path LIMIT ?3 OFFSET ?4`,
      )
      .bind(vault, folder, limit, offset)
      .all();
    return results;
  }

  /** All active text notes with their text bodies. */
  async allNotes(vault, folder = "") {
    const { results } = await this.db
      .prepare(
        `SELECT ${NOTE_COLUMNS}, b.body ${FROM}
         WHERE f.vault = ?1 AND ${NOTES} AND substr(f.path, 1, length(?2)) = ?2
         ORDER BY f.path`,
      )
      .bind(vault, folder)
      .all();
    return results;
  }

  /** Notes that contain every term in their text or path; matches in the title come first. */
  async search(vault, terms, { folder, limit }) {
    const params = terms.map((term) => foldCase(term));
    const at = (i) => `?${i + 4}`;
    const matches = params.map(
      (_, i) => `(instr(lower(b.body), ${at(i)}) OR instr(lower(f.path), ${at(i)}))`,
    );
    const rank = params.map(
      (_, i) => `(instr(lower(coalesce(b.title, '') || f.path), ${at(i)}) > 0)`,
    );
    const { results } = await this.db
      .prepare(
        `SELECT ${NOTE_COLUMNS}, b.body ${FROM}
         WHERE f.vault = ?1 AND ${NOTES} AND substr(f.path, 1, length(?2)) = ?2
           AND ${matches.join(" AND ")}
         ORDER BY ${rank.join(" + ")} DESC, f.modified_at DESC LIMIT ?3`,
      )
      .bind(vault, folder, limit, ...params)
      .all();
    return results;
  }

  /** Changes of one path, newest first; `sha256` is `null` where it was deleted. */
  async history(vault, path, limit) {
    const { results } = await this.db
      .prepare(
        `SELECT r.version, r.sha256, c.author, c.created_at AS at, b.size
         FROM revisions r
         JOIN commits c ON c.vault = r.vault AND c.version = r.version
         LEFT JOIN blobs b ON b.sha256 = r.sha256
         WHERE r.vault = ? AND r.path = ? ORDER BY r.version DESC LIMIT ?`,
      )
      .bind(vault, path, limit)
      .all();
    return results;
  }

  /** Text of `path` as of `version`, or `null`. */
  async textAt(vault, path, version) {
    const row = await this.db
      .prepare(
        `SELECT b.body FROM revisions r JOIN blobs b ON b.sha256 = r.sha256
         WHERE r.vault = ? AND r.path = ? AND r.version = ? AND b.storage = 'text'`,
      )
      .bind(vault, path, version)
      .first();
    return row?.body ?? null;
  }

  /** Drops history older than 90 days and contents nothing refers to any more. */
  async collectGarbage(time = now()) {
    const cutoff = time - HISTORY_DAYS * DAY;
    await this.db.batch([
      this.db
        .prepare(
          `DELETE FROM revisions WHERE (vault, version) IN
             (SELECT vault, version FROM commits WHERE created_at < ?)`,
        )
        .bind(cutoff),
      // The newest commit stays: it holds the version number.
      this.db
        .prepare(
          `DELETE FROM commits WHERE created_at < ? AND version <
             (SELECT max(version) FROM commits newer WHERE newer.vault = commits.vault)`,
        )
        .bind(cutoff),
    ]);
    await this.#dropBlobs("touched_at < ?", time - UNUSED_BLOB_DAYS * DAY);
  }
}
