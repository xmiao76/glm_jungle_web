// Makes sure the WebAssembly tests have something to test: the release component, the
// fixture opponent and the page's engine worker exist, or are built from the current
// sources.
import { existsSync } from "node:fs";
import { resolve } from "node:path";
import { run } from "../../tools/lib/process.mjs";
import { buildComponents } from "../../tools/components.mjs";
import { releaseFilename } from "../../tools/lib/identity.mjs";

/** The release component as the build writes it. */
export const releasePath = resolve("generated/components", releaseFilename());
/** The fixture opponent, committed with the conformance host. */
export const fixturePath = resolve("tools/conformance/fixture-opponent.wasm");
/** The page's engine worker, as the build writes it. */
export const workerWasmPath = resolve("generated/worker/worker_bg.wasm");

export default async function setup() {
  if (!existsSync(releasePath) || !existsSync(fixturePath)) await buildComponents();
  if (!existsSync(workerWasmPath)) {
    await run(process.execPath, ["tools/wasm-build.mjs", "--worker-only"]);
  }
}
