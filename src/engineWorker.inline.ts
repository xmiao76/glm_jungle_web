/**
 * The engine worker from source inlined in the page, for a build that is one file
 * with nothing beside it. A site that is served uses `engineWorker.url.ts` instead;
 * the Vite configuration picks one by build mode.
 */
import EngineWorker from "./engineWorker.ts?worker&inline";

/** Starts the engine worker. Throws when the page or the browser does not allow one. */
export function createEngineWorker(): Worker {
  return new EngineWorker({ name: "jungle-engine" });
}
