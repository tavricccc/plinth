// Runs the desktop sync engine against this worker: node test/engine.mjs
import { spawn } from "node:child_process";
import { fileURLToPath } from "node:url";

import { createTestHarness } from "wrangler";

const token = "engine-test-token";
const server = createTestHarness({
  workers: [
    {
      configPath: fileURLToPath(new URL("../wrangler.jsonc", import.meta.url)),
      secrets: { PLINTH_API_TOKEN: token },
    },
  ],
});
const { url } = await server.listen();
await server.getWorker().applyD1Migrations("DB");
// The server runs in this process, so cargo must not block it.
const cargo = spawn(
  "cargo",
  ["test", "-p", "plinth-app", "syncs_through_the_worker", "--", "--ignored", "--nocapture"],
  {
    cwd: fileURLToPath(new URL("../../..", import.meta.url)),
    env: { ...process.env, PLINTH_SYNC_TEST_URL: url.href, PLINTH_SYNC_TEST_TOKEN: token },
    stdio: "inherit",
  },
);
process.exitCode = await new Promise((resolve) => cargo.on("close", resolve));
await server.close();
