import { createHash } from "node:crypto";

import {
  Account,
  Sessions,
  bearerToken,
  cookieToken,
  isSameOrigin,
  sessionCookie,
} from "./auth.mjs";
import { Grants, LIFETIME } from "./grants.mjs";
import { consentPage, errorPage } from "./pages.mjs";

const RESOURCE_METADATA = "/.well-known/oauth-protected-resource";
const LOOPBACK = ["localhost", "127.0.0.1", "[::1]"];
const CLIENT_ID_LIMIT = 4000;
/** Seconds in which a refresh token works again, for agents that never received the answer. */
const RETRY = 60;

/** An error that is reported to the agent as JSON. */
class OAuthError extends Error {
  constructor(code, message) {
    super(message);
    this.code = code;
  }
}

const json = (body, status = 200) =>
  Response.json(body, { status, headers: { "Cache-Control": "no-store" } });

/**
 * OAuth 2.1 sign-in for MCP clients (claude.ai, ChatGPT, Claude Code, etc.). The user signs in
 * with their Dayleaf account on a page of this server. Returns `null` for requests to other routes.
 */
export async function handleOAuth(request, env) {
  const url = new URL(request.url);
  try {
    switch (`${request.method} ${url.pathname}`) {
      case `GET ${RESOURCE_METADATA}`:
      case `GET ${RESOURCE_METADATA}/mcp`:
        return json({
          resource: resourceOf(url.origin, vaultOf(url)),
          authorization_servers: [url.origin],
          bearer_methods_supported: ["header"],
        });
      case "GET /.well-known/oauth-authorization-server":
        return json({
          issuer: url.origin,
          authorization_endpoint: `${url.origin}/oauth/authorize`,
          token_endpoint: `${url.origin}/oauth/token`,
          registration_endpoint: `${url.origin}/oauth/register`,
          revocation_endpoint: `${url.origin}/oauth/revoke`,
          response_types_supported: ["code"],
          grant_types_supported: ["authorization_code", "refresh_token"],
          token_endpoint_auth_methods_supported: ["none"],
          code_challenge_methods_supported: ["S256"],
          scopes_supported: ["offline_access"],
          authorization_response_iss_parameter_supported: true,
        });
      case "POST /oauth/register":
        return json(register(await request.json().catch(() => null)), 201);
      case "GET /oauth/authorize":
      case "POST /oauth/authorize":
        return await authorize(request, url, env);
      case "POST /oauth/token":
        return json(await exchange(await form(request), url.origin, env));
      case "POST /oauth/revoke":
        return await revoke(await form(request), env);
      default:
        return null;
    }
  } catch (error) {
    if (!(error instanceof OAuthError)) throw error;
    return json({ error: error.code, error_description: error.message }, 400);
  }
}

/** Whether the bearer token of `request` was issued to an agent for `vault`. */
export async function isGranted(request, env, vault) {
  const token = bearerToken(request);
  if (!token) return false;
  const grant = await new Grants(env).find(token, "access");
  return grant !== null && grant.vault === vault;
}

/** `WWW-Authenticate` that leads agents to the sign-in. */
export function challenge(request) {
  const url = new URL(request.url);
  const { origin, search } = new URL(resourceOf(url.origin, vaultOf(url)));
  const error = request.headers.has("Authorization") ? 'error="invalid_token", ' : "";
  return `Bearer ${error}resource_metadata="${origin}${RESOURCE_METADATA}/mcp${search}"`;
}

/** Vault that an MCP address refers to. */
export const vaultOf = (url) => url.searchParams.get("vault") ?? "default";

/** MCP address of a vault. */
const resourceOf = (origin, vault) =>
  `${origin}/mcp${vault === "default" ? "" : `?vault=${encodeURIComponent(vault)}`}`;

function vaultOfResource(resource, origin) {
  if (!resource) return "default";
  const url = URL.canParse(resource) ? new URL(resource) : null;
  if (url?.origin !== origin || url.pathname !== "/mcp") {
    throw new OAuthError("invalid_target", `The resource is not ${origin}/mcp`);
  }
  return vaultOf(url);
}

const form = async (request) => {
  const data = await request.formData().catch(() => null);
  if (data === null) throw new OAuthError("invalid_request", "The body is not a form");
  return data;
};

const field = (data, name) => {
  const value = data.get(name);
  return typeof value === "string" ? value : "";
};

/**
 * Anybody may register, so a client ID proves nothing and needs no storage: it simply contains what
 * was registered.
 */
function register(body) {
  const uris = body?.redirect_uris;
  if (!Array.isArray(uris) || !uris.length || !uris.every(isUsableRedirect)) {
    throw new OAuthError("invalid_redirect_uri", "Redirects must use https or a loopback address");
  }
  const name = typeof body.client_name === "string" ? body.client_name.trim().slice(0, 80) : "";
  const id = Buffer.from(JSON.stringify({ name, uris })).toString("base64url");
  if (id.length > CLIENT_ID_LIMIT) {
    throw new OAuthError("invalid_client_metadata", "The redirects are too long");
  }
  return {
    client_id: id,
    client_id_issued_at: Math.floor(Date.now() / 1000),
    ...(name && { client_name: name }),
    redirect_uris: uris,
    grant_types: ["authorization_code", "refresh_token"],
    response_types: ["code"],
    token_endpoint_auth_method: "none",
  };
}

/** The registration contained in a client ID, or `null`. */
function clientOf(id) {
  if (!id || id.length > CLIENT_ID_LIMIT) return null;
  try {
    const { name, uris } = JSON.parse(Buffer.from(id, "base64url").toString());
    const valid = typeof name === "string" && Array.isArray(uris) && uris.every(isUsableRedirect);
    return valid ? { name, uris } : null;
  } catch {
    return null;
  }
}

function isUsableRedirect(uri) {
  if (typeof uri !== "string" || !URL.canParse(uri)) return false;
  const { protocol, hostname, username, password } = new URL(uri);
  return (
    (protocol === "https:" || (protocol === "http:" && LOOPBACK.includes(hostname))) &&
    !username &&
    !password &&
    !uri.includes("#")
  );
}

/** Whether `uri` is `registered`. Programs on the user's computer pick a new port every time. */
function isSameRedirect(uri, registered) {
  if (uri === registered) return true;
  if (!isUsableRedirect(uri)) return false;
  const [a, b] = [new URL(uri), new URL(registered)];
  if (a.protocol !== "http:") return false;
  a.port = b.port = "";
  return a.href === b.href;
}

async function authorize(request, url, env) {
  const query = url.searchParams;
  const clientId = query.get("client_id");
  const client = clientOf(clientId);
  const redirectUri = query.get("redirect_uri") ?? "";
  // Never redirect to an address that the client did not register.
  if (!client?.uris.some((uri) => isSameRedirect(redirectUri, uri))) return errorPage();

  const answer = (params) => {
    const target = new URL(redirectUri);
    const state = query.get("state");
    const all = { ...params, ...(state !== null && { state }), iss: url.origin };
    for (const [name, value] of Object.entries(all)) target.searchParams.set(name, value);
    return target.href;
  };
  // 303 turns the POST into a GET, so credentials are never forwarded.
  const redirect = (params, extraHeaders = {}) =>
    new Response(null, {
      status: 303,
      headers: {
        Location: answer(params),
        "Cache-Control": "no-store",
        "Referrer-Policy": "no-referrer",
        ...extraHeaders,
      },
    });

  if (query.get("response_type") !== "code") return redirect({ error: "unsupported_response_type" });
  const codeChallenge = query.get("code_challenge") ?? "";
  if (query.get("code_challenge_method") !== "S256" || !/^[\w-]{43}$/.test(codeChallenge)) {
    return redirect({ error: "invalid_request", error_description: "PKCE with S256 is required" });
  }
  let vault;
  try {
    vault = vaultOfResource(query.get("resource"), url.origin);
  } catch (error) {
    return redirect({ error: error.code, error_description: error.message });
  }

  const account = await new Account(env).get();
  if (account === null) {
    const next = encodeURIComponent(url.pathname + url.search);
    return new Response(null, {
      status: 303,
      headers: { Location: `/setup?next=${next}`, "Cache-Control": "no-store" },
    });
  }

  const sessions = new Sessions(env);
  const webSession = await sessions.find(cookieToken(request), "web");

  let failed = false;
  if (request.method === "POST") {
    if (!isSameOrigin(request)) return errorPage();
    const data = await form(request);
    let approvedBy = null;
    let setCookie = null;

    if (webSession !== null && field(data, "mode") === "session") {
      approvedBy = account.username;
    } else {
      approvedBy = await new Account(env).verify(field(data, "username"), field(data, "password"));
      if (approvedBy !== null) {
        const created = await sessions.create("web", "瀏覽器");
        setCookie = sessionCookie(created.token, request);
      }
    }

    if (approvedBy !== null) {
      const code = await new Grants(env).create({
        clientId,
        clientName: client.name,
        approvedBy,
        vault,
        redirectUri,
        challenge: codeChallenge,
      });
      return redirect({ code }, setCookie ? { "Set-Cookie": setCookie } : {});
    }
    failed = true;
  }

  const { protocol, host } = new URL(redirectUri);
  return consentPage({
    name: client.name,
    host: protocol === "https:" ? host : null,
    vault,
    cancel: answer({ error: "access_denied" }),
    failed,
    signedInAs: webSession !== null ? account.username : null,
  });
}

/** Trades a code or a refresh token for new tokens. */
async function exchange(data, origin, env) {
  const grants = new Grants(env);
  const type = field(data, "grant_type");
  const kind = { authorization_code: "code", refresh_token: "refresh" }[type];
  if (!kind) throw new OAuthError("unsupported_grant_type", "Use a code or a refresh token");

  const token = field(data, kind === "code" ? "code" : "refresh_token");
  const grant = await grants.find(token, kind);
  if (grant === null || grant.clientId !== field(data, "client_id")) throw invalidGrant();
  if (kind === "code") {
    const verifier = createHash("sha256").update(field(data, "code_verifier")).digest("base64url");
    if (verifier !== grant.challenge || field(data, "redirect_uri") !== grant.redirectUri) {
      throw invalidGrant();
    }
  }
  const resource = field(data, "resource");
  if (resource && vaultOfResource(resource, origin) !== grant.vault) {
    throw new OAuthError("invalid_target", "The user approved another vault");
  }
  if (!(await new Account(env).exists()) || !(await grants.spend(token, kind === "refresh" ? RETRY : 0))) {
    await grants.revoke(grant.id);
    throw invalidGrant();
  }
  const { access, refresh } = await grants.issue(grant.id);
  return {
    access_token: access,
    token_type: "Bearer",
    expires_in: LIFETIME.access,
    refresh_token: refresh,
    scope: "offline_access",
  };
}

/** RFC 7009 token revocation. Always returns 200. */
async function revoke(data, env) {
  const token = field(data, "token");
  if (token) {
    const grants = new Grants(env);
    const id = await grants.findGrantId(token);
    if (id !== null) await grants.revoke(id);
  }
  return new Response(null, { status: 200, headers: { "Cache-Control": "no-store" } });
}

const invalidGrant = () => new OAuthError("invalid_grant", "Sign in again");
