import { createHash, timingSafeEqual } from "node:crypto";

const digest = (text) => createHash("sha256").update(text).digest();

const digests = (tokens) =>
  (tokens ?? "")
    .split(",")
    .map((token) => token.trim())
    .filter(Boolean)
    .map(digest);

/** SHA-256 of `given` if it is one of the comma-separated `tokens`, otherwise `null`. */
export function matchToken(given, tokens) {
  if (!given) return null;
  const actual = digest(given);
  const found = digests(tokens).reduce(
    (found, token) => timingSafeEqual(actual, token) || found,
    false,
  );
  return found ? actual.toString("hex") : null;
}

/** Whether a token with this SHA-256 is still among `tokens`. */
export const isCurrent = (sha256, tokens) =>
  digests(tokens).some((token) => token.toString("hex") === sha256);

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
  return matchToken(given, tokens) !== null;
}
