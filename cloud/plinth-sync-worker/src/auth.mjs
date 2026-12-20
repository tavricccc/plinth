import { createHash, timingSafeEqual } from "node:crypto";

const digest = (text) => createHash("sha256").update(text).digest();

/**
 * Checks `Authorization` against the comma-separated `tokens`. WebDAV clients that only offer a
 * user name and a password can send the token as the password.
 */
export function isAuthorized(request, tokens) {
  const [scheme, value = ""] = (request.headers.get("Authorization") ?? "").split(/\s+/, 2);
  let given = null;
  if (/^bearer$/i.test(scheme)) {
    given = value;
  } else if (/^basic$/i.test(scheme)) {
    const pair = Buffer.from(value, "base64").toString("utf8");
    given = pair.slice(pair.indexOf(":") + 1);
  }
  if (!given) return false;
  const actual = digest(given);
  return (tokens ?? "")
    .split(",")
    .map((token) => token.trim())
    .filter(Boolean)
    .reduce((found, token) => timingSafeEqual(actual, digest(token)) || found, false);
}
