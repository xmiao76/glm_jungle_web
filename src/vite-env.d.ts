/**
 * The engine worker as the build provides it: a file of its own, or source inlined in
 * the page. The Vite configuration decides which, by build mode.
 */
declare module "@engine-worker" {
  export function createEngineWorker(): Worker;
}
