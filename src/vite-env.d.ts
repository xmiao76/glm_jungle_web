/**
 * How the page starts the engine worker. The build picks one of two entries with the same
 * shape, by its mode: `src/engineWorkerFile.ts` for a site that is served, and
 * `src/engineWorkerInPage.ts` for a build that is one file.
 */
declare module "@engine-worker" {
  export function createEngineWorker(): Worker;
}
