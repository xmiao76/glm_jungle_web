import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";

/**
 * How the engine worker reaches the page, by build mode:
 *
 * - `site` (the default) is served over HTTP. The worker is a file of its own, loaded
 *   only when the game needs it.
 * - `singlefile` is one HTML file with nothing beside it, for `release/index.html`.
 *   The worker's source is inlined in the page.
 *
 * Both start from `src/engineWorker.ts`; only the import differs.
 */
const workerEntry = (mode: string) =>
  fileURLToPath(
    new URL(mode === "singlefile" ? "./src/engineWorker.inline.ts" : "./src/engineWorker.url.ts", import.meta.url),
  );

export default defineConfig(({ mode }) => ({
  // Everything the page loads is relative to the page, so the site works from any path.
  base: "./",
  resolve: {
    alias: { "@engine-worker": workerEntry(mode) },
  },
  build: {
    target: "es2022",
    sourcemap: false,
  },
  worker: {
    format: "es" as const,
  },
}));
