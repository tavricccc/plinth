import { callTool, TOOLS } from "./tools.mjs";

const PROTOCOLS = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

const INSTRUCTIONS = `The user's own Markdown notes, synced with their devices.
Search or list first, read before changing, and prefer edit_note or append_note over rewriting a
whole note. Every change is kept for 90 days and can be read back through note_history.
Links between notes are written [[note name]].`;

/** Model Context Protocol over Streamable HTTP, without sessions: every request stands alone. */
export async function handleMcp(request, store, vault) {
  if (request.method !== "POST") {
    return new Response(null, { status: 405, headers: { Allow: "POST" } });
  }
  const message = await request.json().catch(() => null);
  if (message?.jsonrpc !== "2.0" || typeof message.method !== "string") {
    return failure(message?.id ?? null, message === null ? -32700 : -32600, "Invalid request", 400);
  }
  if (message.id === undefined) return new Response(null, { status: 202 });

  const { id, method, params = {} } = message;
  switch (method) {
    case "initialize":
      return success(id, {
        protocolVersion: PROTOCOLS.includes(params.protocolVersion)
          ? params.protocolVersion
          : PROTOCOLS[0],
        capabilities: { tools: {} },
        serverInfo: { name: "dayleaf-notes", title: "Dayleaf", version: "1.0.0" },
        instructions: INSTRUCTIONS,
      });
    case "ping":
      return success(id, {});
    case "tools/list":
      return success(id, { tools: TOOLS });
    case "tools/call": {
      const result = await callTool(store, vault, params.name, params.arguments ?? {});
      return result === null
        ? failure(id, -32602, `Unknown tool: ${params.name}`)
        : success(id, result);
    }
    default:
      return failure(id, -32601, `Unknown method: ${method}`);
  }
}

const success = (id, result) => Response.json({ jsonrpc: "2.0", id, result });

const failure = (id, code, message, status = 200) =>
  Response.json({ jsonrpc: "2.0", id, error: { code, message } }, { status });
