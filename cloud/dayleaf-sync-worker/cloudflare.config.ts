import { bindings, defineConfig, triggers } from "cf/config";

// What `cf deploy` uses. Tests and `npm run dev` read the same settings from wrangler.jsonc.
export default defineConfig({
  worker: {
    name: "dayleaf",
    compatibilityDate: "2026-12-01",
    compatibilityFlags: ["nodejs_compat"],
    entrypoint: "src/index.mjs",
    observability: { enabled: true },
    assets: {
      directory: "./public",
      binding: "ASSETS",
      run_worker_first: ["/", "/index.html"],
    },
    triggers: [triggers.scheduled({ schedule: "17 19 * * *" })],
    env: {
      TIME_ZONE: "Asia/Taipei",
      DB: bindings.d1({ name: "plinth-sync", id: "60baa5c7-fa00-4178-8fb1-1643577ca8f0" }),
      // Optional: only files over 1.4 MB need the bucket.
      BLOBS: bindings.r2({ name: "plinth-sync" }),
    },
  },
});
