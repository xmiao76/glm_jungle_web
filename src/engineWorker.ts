/**
 * The engine's own thread. It loads the engine's WebAssembly and answers the page's
 * requests for moves; the messages are the ones `crates/jungle-entry/src/protocol.rs`
 * defines, and this file only carries them.
 */
import init, { start_worker } from "../generated/worker/worker.js";
import wasmUrl from "../generated/worker/worker_bg.wasm?url";
import { bytesAt, messageOf } from "./bytes";

try {
  await init({ module_or_path: await bytesAt(wasmUrl) });
  start_worker();
} catch (error) {
  // The page's message for an engine that cannot answer, which sends the game to the
  // page's own thread.
  postMessage({ type: "error", id: null, message: `The engine could not start: ${messageOf(error)}` });
}
