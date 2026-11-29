/**
 * The engine worker as a file of its own, for a site that is served over HTTP.
 * A build that is one file uses `engineWorker.inline.ts` instead; the Vite
 * configuration picks one by build mode.
 */
import workerUrl from "./engineWorker.ts?worker&url";

/** Starts the engine worker. Throws when the page or the browser does not allow one. */
export function createEngineWorker(): Worker {
  return new Worker(workerUrl, { type: "module", name: "jungle-engine" });
}
