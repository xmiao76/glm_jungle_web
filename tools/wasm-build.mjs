// Builds the WebAssembly the page runs. The whole release, the site and the single
// file, is `node tools/build.mjs`; this is the part of it that compiles, for a quick
// check after a change to the shell or the engine.
//
//   node tools/wasm-build.mjs          the release build
//   node tools/wasm-build.mjs --dev    a debug build, for quick local checks
//   node tools/wasm-build.mjs --worker-only
import { buildPageWasm } from "./lib/wasm.mjs";

await buildPageWasm({
  dev: process.argv.includes("--dev"),
  workerOnly: process.argv.includes("--worker-only"),
});
