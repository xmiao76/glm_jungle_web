/**
 * Starts the engine's own thread from a file of its own, for a site that is served over
 * HTTP: the worker is loaded only when the game needs it. A build that is one file has
 * nothing beside it, and uses `engineWorkerInPage.ts` instead; the Vite configuration
 * picks one by build mode.
 */
import workerUrl from "./engineWorker.ts?worker&url";

/** Starts the engine worker. Throws when the page or the browser does not allow one. */
export function createEngineWorker(): Worker {
  return new Worker(workerUrl, { type: "module", name: "jungle-engine" });
}
