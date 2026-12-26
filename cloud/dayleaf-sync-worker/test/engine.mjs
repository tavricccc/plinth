// Runs the desktop sync engine against this worker: node test/engine.mjs
import { spawn } from "node:child_process";
import { fileURLToPath } from "node:url";

import { createTestHarness } from "wrangler";

const server = createTestHarness({
  workers: [
    {
      configPath: fileURLToPath(new URL("../wrangler.jsonc", import.meta.url)),
    },
  ],
});
const { url } = await server.listen();
await server.getWorker().applyD1Migrations("DB");
await fetch(new URL("/setup", url), {
  method: "POST",
  redirect: "manual",
  body: new URLSearchParams({ username: "tavric", password: "engine-test-password", confirm: "engine-test-password" }),
});
const login = await fetch(new URL("/v1/auth/login", url), {
  method: "POST",
  headers: { "Content-Type": "application/json" },
  body: JSON.stringify({ username: "tavric", password: "engine-test-password", device: "DesktopTest" }),
});
const { token } = await login.json();

// The server runs in this process, so cargo must not block it.
const cargo = spawn(
  "cargo",
  ["test", "-p", "dayleaf-app", "syncs_through_the_worker", "--", "--ignored", "--nocapture"],
  {
    cwd: fileURLToPath(new URL("../../..", import.meta.url)),
    env: { ...process.env, DAYLEAF_SYNC_TEST_URL: url.href, DAYLEAF_SYNC_TEST_TOKEN: token },
    stdio: "inherit",
  },
);
process.exitCode = await new Promise((resolve) => cargo.on("close", resolve));
await server.close();
