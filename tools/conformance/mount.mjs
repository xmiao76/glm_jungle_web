// Opens a component from its bytes as a seat of a match: prepares it, loads it and
// wires its display. Node only, because preparing writes files.
import { pathToFileURL } from "node:url";
import { open, release } from "./loader.js";
import { createSeat } from "./match.js";
import { prepare } from "./prepare.mjs";

/**
 * @param {object} options
 * @param {Uint8Array} options.bytes the component
 * @param {"red" | "blue"} options.side the seat the component will play
 * @param {string} options.root directory to prepare the component in
 * @param {string} options.tag names the instance; each call gets its own directory
 * @param {(frame: import("./match.js").Frame) => void} [options.onFrame] sees every frame
 * @returns {Promise<{ seat: import("./match.js").Seat, instance: import("./loader.js").Instance, id: string, stop: () => void }>}
 */
export async function mount({ bytes, side, root, tag, onFrame }) {
  const prepared = await prepare(new Uint8Array(bytes), root, tag);
  const player = {};
  const seat = createSeat(side, player, (_side, frame) => onFrame?.(frame));
  const instance = await open(pathToFileURL(prepared.directory).href, prepared.id, seat.present);
  Object.assign(player, instance.game);
  return {
    seat,
    instance,
    id: prepared.id,
    /** Stops the instance and forgets its display callback. */
    stop() {
      instance.stop();
      release(prepared.id);
    },
  };
}
