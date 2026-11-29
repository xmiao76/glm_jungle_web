/**
 * Plays one match between two opened components, the way the Arena does: the referee
 * owns the position, each seat chooses an index from the sorted legal list, and both
 * seats render every revision.
 */
import { commit, forfeit, legalMoves, opening, toWire } from "./referee.js";

/**
 * One of the two seats.
 * @typedef {"red" | "blue"} Side
 */

/**
 * One frame as a component presents it.
 * @typedef {object} Frame
 * @property {number} Frame.width
 * @property {number} Frame.height
 * @property {Uint8Array} Frame.rgba four bytes per pixel, top row first
 * @property {number} Frame.revision the revision the component was rendering
 * @property {Side} Frame.seat
 */

/**
 * A component opened as a seat of a match, with what it has presented so far.
 * @typedef {object} Seat
 * @property {Side} Seat.name
 * @property {import("./loader.js").Player} Seat.player the component's `game` interface
 * @property {Frame[]} Seat.frames every frame presented so far
 * @property {string[]} Seat.problems everything wrong with those frames
 * @property {(revision: number) => void} Seat.at tells the seat which revision comes next
 * @property {(width: number, height: number, rgba: Uint8Array) => void} Seat.present
 *   the callback to hand the component as its `display`
 */

/**
 * One committed move, and how long choosing it took.
 * @typedef {object} Revision
 * @property {number} Revision.rev
 * @property {Side} Revision.side
 * @property {{ src: number, dst: number }} Revision.move
 * @property {number} Revision.ms
 * @property {boolean} Revision.capture
 * @property {boolean} Revision.jump
 */

/**
 * Why a seat forfeited.
 * @typedef {object} Forfeit
 * @property {Side} Forfeit.side
 * @property {"trap" | "invalid-move" | "timeout"} Forfeit.reason
 * @property {*} [Forfeit.error]
 * @property {number} [Forfeit.index]
 * @property {number} [Forfeit.ms]
 */

/**
 * A call that ran into its deadline.
 * @typedef {object} SlowCall
 * @property {Side} SlowCall.seat
 * @property {"render"} SlowCall.kind
 * @property {number} SlowCall.rev
 * @property {number} SlowCall.ms
 */

/**
 * The log of a played match.
 * @typedef {object} MatchResult
 * @property {import("./referee.js").Snapshot} MatchResult.state the final snapshot
 * @property {Revision[]} MatchResult.revisions
 * @property {Forfeit | null} MatchResult.forfeited
 * @property {SlowCall[]} MatchResult.slow
 * @property {boolean} MatchResult.cutOff true when the safety net ended the match
 * @property {{ red: number, blue: number }} MatchResult.frames frames presented by each seat
 * @property {string[]} MatchResult.problems everything wrong with those frames
 */

/**
 * @typedef {object} MatchOptions
 * @property {Seat} red
 * @property {Seat} blue
 * @property {number} budget the node budget of every move
 * @property {"easy" | "medium" | "hard"} [level]
 * @property {number} [seed]
 * @property {Side} [firstSide]
 * @property {number[]} [steps] the progress values each revision is rendered at
 * @property {{ red: boolean, blue: boolean }} [flipped] each seat's view
 * @property {number} [maxRevisions] a safety net
 * @property {{ move: number, render: number }} [deadlines] milliseconds
 */

/** What every frame must be: 448 by 576 pixels, four bytes each, fully opaque. */
export const FRAME = Object.freeze({ width: 448, height: 576, bytes: 448 * 576 * 4 });

/** The Arena's deadlines: five seconds per move, two per render. */
export const DEADLINES = Object.freeze({ move: 5_000, render: 2_000 });

/**
 * Checks a presented frame against the contract.
 *
 * @param {number} width
 * @param {number} height
 * @param {Uint8Array} rgba
 * @returns {string[]} everything wrong with the frame; empty when it is fine
 */
export function frameProblems(width, height, rgba) {
  const problems = [];
  if (width !== FRAME.width || height !== FRAME.height) {
    problems.push(`frame is ${width} by ${height}, not ${FRAME.width} by ${FRAME.height}`);
  }
  if (rgba.length !== FRAME.bytes) problems.push(`frame has ${rgba.length} bytes, not ${FRAME.bytes}`);
  if (rgba.length % 4 === 0 && rgba.some((byte, index) => index % 4 === 3 && byte !== 255)) {
    problems.push("a pixel is not opaque");
  }
  return problems;
}

/**
 * Wraps an opened component as a seat of a match and records what it presents.
 *
 * @param {Side} name
 * @param {import("./loader.js").Player} player the component's `game` interface
 * @param {(seat: Side, frame: Frame, revision: number) => void} [onFrame] sees every frame
 * @returns {Seat}
 */
export function createSeat(name, player, onFrame) {
  let revision = 0;
  /** @type {Frame[]} */
  const frames = [];
  /** @type {string[]} */
  const problems = [];
  return {
    name,
    player,
    frames,
    problems,
    /** Tells the seat which revision the next frames belong to. */
    at(next) {
      revision = next;
    },
    present(width, height, rgba) {
      const found = frameProblems(width, height, rgba);
      problems.push(...found.map((problem) => `revision ${revision}: ${problem}`));
      const frame = { width, height, rgba, revision, seat: name };
      frames.push(frame);
      onFrame?.(name, frame, revision);
    },
  };
}

/**
 * Collects the settled frame of every revision of one seat. The seat is rendered at
 * `steps` progress values per revision; the last of them is the settled frame.
 *
 * @param {number} steps how many progress values each revision is rendered at
 * @returns {{ settled: Map<number, Frame>, onFrame: (frame: Frame) => void }}
 */
export function collectSettled(steps) {
  const seen = new Map();
  const settled = new Map();
  return {
    settled,
    onFrame(frame) {
      const count = (seen.get(frame.revision) ?? 0) + 1;
      seen.set(frame.revision, count);
      if (count === steps) settled.set(frame.revision, frame);
    },
  };
}

/**
 * Plays one match to a referee result, a forfeit or the safety net.
 *
 * @param {MatchOptions} options
 * @returns {Promise<MatchResult>} the final snapshot and a log of the match
 */
export async function playMatch(options) {
  const { red, blue, budget } = options;
  const level = options.level ?? "medium";
  const seed = options.seed ?? 1;
  const steps = options.steps ?? [1000];
  const flipped = options.flipped ?? { red: false, blue: false };
  const deadlines = { ...DEADLINES, ...options.deadlines };
  const seats = { red, blue };
  red.player.init({ seat: "red", difficulty: level, seed });
  blue.player.init({ seat: "blue", difficulty: level, seed });

  let match = opening(options.firstSide ?? "red");
  /** @type {Revision[]} */
  const revisions = [];
  /** @type {SlowCall[]} */
  const slow = [];
  /** @type {Forfeit | null} */
  let forfeited = null;

  const renderAll = () => {
    for (const progress of steps) {
      for (const seat of [red, blue]) {
        seat.at(match.state.rev);
        const started = performance.now();
        seat.player.render(toWire(match.state), flipped[seat.name], progress);
        const ms = performance.now() - started;
        if (ms > deadlines.render) slow.push({ seat: seat.name, kind: "render", rev: match.state.rev, ms });
      }
    }
  };
  renderAll();

  while (match.state.status === "playing" && match.state.rev < (options.maxRevisions ?? 4_000)) {
    const side = match.state.toPlay;
    const seat = seats[side];
    const legal = legalMoves(match.state);
    const before = match.state;
    const started = performance.now();
    let index;
    try {
      index = seat.player.chooseMove(toWire(before), legal.map(({ src, dst }) => ({ src, dst })), budget);
    } catch (error) {
      match = forfeit(match, side, "trap");
      forfeited = { side, reason: "trap", error };
      break;
    }
    const ms = performance.now() - started;
    if (!Number.isInteger(index) || index < 0 || index >= legal.length) {
      match = forfeit(match, side, "invalid-move");
      forfeited = { side, reason: "invalid-move", index };
      break;
    }
    if (ms > deadlines.move) {
      match = forfeit(match, side, "timeout");
      forfeited = { side, reason: "timeout", ms };
      break;
    }
    const move = legal[index];
    match = commit(match, move);
    revisions.push({
      rev: match.state.rev,
      side,
      move,
      ms,
      capture: before.board[move.dst] !== null,
      jump: Math.abs(move.dst - move.src) > 7,
    });
    renderAll();
  }
  return {
    state: match.state,
    revisions,
    forfeited,
    slow,
    cutOff: match.state.status === "playing",
    frames: { red: red.frames.length, blue: blue.frames.length },
    problems: [...red.problems, ...blue.problems],
  };
}
