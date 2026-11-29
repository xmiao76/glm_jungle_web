/**
 * Opens prepared component instances in Node or in a browser page.
 *
 * `prepare.mjs` turns a component into a directory of ES modules whose only external
 * import is a `display.js` that routes `present` to a callback registered here under
 * the instance's id. Each instance has its own id, so instances of one file never share
 * anything.
 */

/** @type {Map<string, (width: number, height: number, rgba: Uint8Array) => void>} */
const displays = new Map();
globalThis.__jungleDisplays = displays;

/**
 * @typedef {object} Player
 * @property {() => object} info
 * @property {(settings: { seat: "red" | "blue", difficulty: string, seed: number }) => void} init
 * @property {(state: object, legal: { src: number, dst: number }[], nodeBudget: number) => number} chooseMove
 * @property {(state: object, flipped: boolean, progress: number) => void} render
 *
 * @typedef {object} Instance
 * @property {Player} game the exported `game` interface
 * @property {() => void} stop permanently stops the instance
 */

/**
 * Opens one instance of a prepared component.
 *
 * @param {string} url the prepared directory, without a trailing slash
 * @param {string} id the instance id the directory was prepared with
 * @param {(width: number, height: number, rgba: Uint8Array) => void} present receives every frame
 * @returns {Promise<Instance>}
 */
export async function open(url, id, present) {
  displays.set(id, present);
  const module = await import(`${url}/component.js`);
  return { game: module.game, stop: () => module._util.stop() };
}

/** Forgets the display callback of an instance. */
export function release(id) {
  displays.delete(id);
}
