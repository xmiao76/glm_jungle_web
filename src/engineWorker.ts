/**
 * The engine's own thread. It loads the engine's WebAssembly and answers the page's
 * requests for moves; the messages are the ones `crates/jungle-entry/src/protocol.rs`
 * defines, and this file only carries them.
 *
 * The module is left to its glue to fetch, from where the build put it beside this
 * script: in a site, a file of its own; in a build that is one file, inside the script
 * itself, as a data URL.
 */
import init, { start_worker } from "../generated/worker/worker.js";
import { messageOf } from "./bytes";

/**
 * Loads the engine and starts answering. There is no top-level `await` here: the build
 * that is one file runs this as a classic script, which has none.
 */
async function run(): Promise<void> {
  try {
    await init();
    start_worker();
  } catch (error) {
    // The page's message for an engine that cannot answer, which sends the game to the
    // page's own thread.
    postMessage({ type: "error", id: null, message: `The engine could not start: ${messageOf(error)}` });
  }
}

void run();
