import { callTool, TOOLS } from "./tools.mjs";

const PROTOCOLS = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
const STRUCTURED_PROTOCOLS = new Set(["2025-11-25", "2025-06-18"]);

const INSTRUCTIONS = `The user's own Markdown notes, synced with their devices.
Folder conventions:
- 日記/YYYY-MM-DD.md: daily diary
- 日記/隨手記/YYYY-MM-DD.md: timestamped quick thoughts (HH:MM text)
- 待辦.md: default task inbox
- Task syntax: - [ ] text #tag @YYYY-MM-DD
Search or list first, read before changing, and prefer edit_note or append_note over rewriting a
whole note. Every change is kept for 90 days and can be read back through note_history.
Links between notes are written [[note name]].`;

/** Model Context Protocol over Streamable HTTP, without sessions: every request stands alone. */
export async function handleMcp(request, store, vault, { timeZone = "Asia/Taipei" } = {}) {
  if (request.method !== "POST") {
    return new Response(null, { status: 405, headers: { Allow: "POST" } });
  }
  const message = await request.json().catch(() => null);
  if (message?.jsonrpc !== "2.0" || typeof message.method !== "string") {
    return failure(message?.id ?? null, message === null ? -32700 : -32600, "Invalid request", 400);
  }
  if (message.id === undefined) return new Response(null, { status: 202 });

  const protocolHeader = request.headers.get("MCP-Protocol-Version") ?? "";
  const structured = STRUCTURED_PROTOCOLS.has(protocolHeader);

  const { id, method, params = {} } = message;
  switch (method) {
    case "initialize":
      return success(id, {
        protocolVersion: PROTOCOLS.includes(params.protocolVersion)
          ? params.protocolVersion
          : PROTOCOLS[0],
        capabilities: { tools: {} },
        serverInfo: { name: "dayleaf", title: "Dayleaf", version: "2.0.0" },
        instructions: INSTRUCTIONS,
      });
    case "ping":
      return success(id, {});
    case "tools/list":
      return success(id, { tools: TOOLS });
    case "tools/call": {
      const result = await callTool(store, vault, params.name, params.arguments ?? {}, {
        timeZone,
        structured,
      });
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
