/**
 * Starts the engine's own thread from source inside the page's script, for a build that
 * is one file with nothing beside it. A site that is served uses
 * `engineWorkerFile.ts` instead; the Vite configuration picks one by build mode.
 *
 * The worker is a classic script, made into a file on the fly. That is the one kind of
 * worker every browser this was tried in would start from a page opened from the file
 * system: Chrome and Edge refuse a module worker made that way on such a page, although
 * they allow it in a site that is served. A page opened from a file is how the release is
 * played without a server, so that is the kind it gets.
 */
import EngineWorker from "./engineWorker.ts?worker&inline";

/** Starts the engine worker. Throws when the page or the browser does not allow one. */
export function createEngineWorker(): Worker {
  return new EngineWorker({ name: "jungle-engine" });
}
