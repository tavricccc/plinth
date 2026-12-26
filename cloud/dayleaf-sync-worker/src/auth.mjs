import { createHash, randomBytes, randomUUID, timingSafeEqual } from "node:crypto";

const ITERATIONS = 100_000;
const KEY_BYTES = 32;
const SALT_BYTES = 16;
const WEB_SESSION_TTL = 7 * 86_400;
const TOUCH_INTERVAL = 60;
const COOKIE_NAME = "dayleaf_session";
// Used when the username does not match so timing stays indistinguishable.
const DUMMY_HASH = `pbkdf2$${ITERATIONS}$${"00".repeat(SALT_BYTES)}$${"00".repeat(KEY_BYTES)}`;

const now = () => Math.floor(Date.now() / 1000);
const sha256Hex = (text) => createHash("sha256").update(text).digest("hex");

async function derive(password, salt, iterations) {
  const key = await crypto.subtle.importKey(
    "raw",
    new TextEncoder().encode(password),
    "PBKDF2",
    false,
    ["deriveBits"],
  );
  const bits = await crypto.subtle.deriveBits(
    { name: "PBKDF2", hash: "SHA-256", salt, iterations },
    key,
    KEY_BYTES * 8,
  );
  return Buffer.from(bits);
}

/** Hashes a password with PBKDF2-SHA256 and a random salt. */
export async function hashPassword(password) {
  const salt = randomBytes(SALT_BYTES);
  const derived = await derive(password, salt, ITERATIONS);
  return `pbkdf2$${ITERATIONS}$${salt.toString("hex")}$${derived.toString("hex")}`;
}

/** Constant-time password check against a stored `pbkdf2$...` hash. */
export async function verifyPassword(password, stored) {
  const parts = (stored ?? "").split("$");
  if (parts.length !== 4 || parts[0] !== "pbkdf2") return false;
  const iterations = Number(parts[1]);
  if (!Number.isInteger(iterations) || iterations < 1 || iterations > 100_000) return false;
  const salt = Buffer.from(parts[2], "hex");
  const expected = Buffer.from(parts[3], "hex");
  if (salt.length !== SALT_BYTES || expected.length !== KEY_BYTES) return false;
  const actual = await derive(password, salt, iterations);
  return timingSafeEqual(actual, expected);
}

/** Validates a new username and password. Returns an error message or `null`. */
export function validateCredentials(username, password) {
  const name = (username ?? "").trim();
  if (!name || name.length > 64 || /[\r\n]/.test(name)) {
    return "帳號名稱需為 1 到 64 個字元。";
  }
  if (typeof password !== "string" || password.length < 8) {
    return "密碼至少需要 8 個字元。";
  }
  if (password.length > 256) {
    return "密碼太長。";
  }
  return null;
}

/** Single-owner account stored in D1. */
export class Account {
  constructor({ DB }) {
    this.db = DB;
  }

  get() {
    return this.db
      .prepare(
        "SELECT username, password_hash AS passwordHash, created_at AS createdAt, updated_at AS updatedAt FROM account WHERE id = 1",
      )
      .first();
  }

  async exists() {
    return (await this.get()) !== null;
  }

  /** Creates the single owner account. Returns `false` if one already exists. */
  async setup(username, password) {
    const clean = username.trim();
    const hash = await hashPassword(password);
    const time = now();
    const result = await this.db
      .prepare(
        "INSERT OR IGNORE INTO account (id, username, password_hash, created_at, updated_at) VALUES (1, ?, ?, ?, ?)",
      )
      .bind(clean, hash, time, time)
      .run();
    return (result.meta?.changes ?? 0) === 1;
  }

  /** Verifies `username` and `password`. Returns the stored username on success, else `null`. */
  async verify(username, password) {
    const account = await this.get();
    const clean = (username ?? "").trim().toLowerCase();
    const matchName = account !== null && clean === account.username.toLowerCase();
    const ok = await verifyPassword(password ?? "", matchName ? account.passwordHash : DUMMY_HASH);
    return matchName && ok ? account.username : null;
  }

  /** Updates the password after verifying `currentPassword`. */
  async changePassword(currentPassword, newPassword) {
    const account = await this.get();
    if (account === null) return false;
    if (!(await verifyPassword(currentPassword ?? "", account.passwordHash))) return false;
    const hash = await hashPassword(newPassword);
    await this.db
      .prepare("UPDATE account SET password_hash = ?, updated_at = ? WHERE id = 1")
      .bind(hash, now())
      .run();
    return true;
  }
}

/** Device tokens and browser management sessions stored in D1. */
export class Sessions {
  constructor({ DB }) {
    this.db = DB;
  }

  async create(kind, label = "") {
    const id = randomUUID();
    const token = randomBytes(32).toString("base64url");
    const time = now();
    const clean = (label ?? "").trim().slice(0, 80) || (kind === "device" ? "裝置" : "瀏覽器");
    const expiresAt = kind === "web" ? time + WEB_SESSION_TTL : null;
    await this.db
      .prepare(
        `INSERT INTO sessions (id, sha256, kind, label, created_at, last_used_at, expires_at)
         VALUES (?, ?, ?, ?, ?, ?, ?)`,
      )
      .bind(id, sha256Hex(token), kind, clean, time, time, expiresAt)
      .run();
    return { id, token };
  }

  async find(token, kind) {
    if (!token) return null;
    const time = now();
    const row = await this.db
      .prepare(
        `SELECT id, kind, label, created_at AS createdAt, last_used_at AS lastUsedAt, expires_at AS expiresAt
         FROM sessions
         WHERE sha256 = ? AND kind = ? AND (expires_at IS NULL OR expires_at > ?)`,
      )
      .bind(sha256Hex(token), kind, time)
      .first();
    if (row === null) return null;
    if (time - row.lastUsedAt >= TOUCH_INTERVAL) {
      await this.db
        .prepare("UPDATE sessions SET last_used_at = ? WHERE id = ?")
        .bind(time, row.id)
        .run();
      row.lastUsedAt = time;
    }
    return row;
  }

  async list(kind) {
    const time = now();
    const { results } = await this.db
      .prepare(
        `SELECT id, label, created_at AS createdAt, last_used_at AS lastUsedAt
         FROM sessions
         WHERE kind = ? AND (expires_at IS NULL OR expires_at > ?)
         ORDER BY last_used_at DESC`,
      )
      .bind(kind, time)
      .all();
    return results;
  }

  async revoke(id) {
    await this.db.prepare("DELETE FROM sessions WHERE id = ?").bind(id).run();
  }

  async revokeByToken(token) {
    if (!token) return;
    await this.db.prepare("DELETE FROM sessions WHERE sha256 = ?").bind(sha256Hex(token)).run();
  }

  async collectGarbage(time = now()) {
    await this.db
      .prepare("DELETE FROM sessions WHERE expires_at IS NOT NULL AND expires_at <= ?")
      .bind(time)
      .run();
  }
}

/** Extracts the bearer token from `Authorization`, or `null`. */
export function bearerToken(request) {
  const [, token] = (request.headers.get("Authorization") ?? "").match(/^bearer\s+(\S+)$/i) ?? [];
  return token ?? null;
}

/** Whether `request` carries a valid device session token. */
export async function isDeviceAuthorized(request, env) {
  const token = bearerToken(request);
  if (!token) return false;
  return (await new Sessions(env).find(token, "device")) !== null;
}

/** Reads the `dayleaf_session` cookie from `request`, or `null`. */
export function cookieToken(request) {
  const raw = request.headers.get("Cookie") ?? "";
  for (const part of raw.split(";")) {
    const eq = part.indexOf("=");
    if (eq === -1) continue;
    if (part.slice(0, eq).trim() === COOKIE_NAME) {
      return part.slice(eq + 1).trim() || null;
    }
  }
  return null;
}

/** Builds a `Set-Cookie` header for the browser management session. */
export function sessionCookie(token, request) {
  const secure = new URL(request.url).protocol === "https:" ? "; Secure" : "";
  return `${COOKIE_NAME}=${token}; Path=/; HttpOnly; SameSite=Lax; Max-Age=${WEB_SESSION_TTL}${secure}`;
}

/** Builds a `Set-Cookie` header that clears the browser session. */
export function clearSessionCookie(request) {
  const secure = new URL(request.url).protocol === "https:" ? "; Secure" : "";
  return `${COOKIE_NAME}=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0${secure}`;
}

/** Checks that a browser POST comes from the same origin (CSRF guard). */
export function isSameOrigin(request) {
  const fetchSite = request.headers.get("Sec-Fetch-Site");
  if (fetchSite) return fetchSite === "same-origin" || fetchSite === "none";
  const origin = request.headers.get("Origin");
  if (!origin || origin === "null") return true;
  return origin === new URL(request.url).origin;
}
