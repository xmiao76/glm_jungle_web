// Cross-build parity: the standalone game's build of the engine and of its rules
// against the Arena's release component and the independent referee.
//
// The page's engine and the Arena's entrant are two WebAssembly builds of one Rust
// source: a wasm-bindgen module for the page's worker, and the release component. Given
// a node budget in place of its clock, the page's build must choose the move the
// component chooses, as deep and after as many positions. And the standalone rules must
// see every position of a game as the independent referee does: the same legal moves,
// and the same position, counters and outcome after the same moves.
import { mkdirSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import init, { decide, rule } from "../generated/worker/worker.js";
import { mount } from "../tools/conformance/mount.mjs";
import { commit, createMatch, legalMoves, replay, toWire } from "../tools/conformance/referee.js";
import type { Match, Side, Snapshot } from "../tools/conformance/referee.js";
import { releasePath, workerWasmPath } from "./setup/components";

type Level = "easy" | "medium" | "hard";
type Square = number;

/** A position as the page's worker takes it and gives it back: the wire's view, with
 * the moves of its history as pairs of squares. */
type WorkerSnapshot = Omit<Snapshot, "history"> & { history: [Square, Square][] };

/** What the page asks its engine worker, as `crates/jungle-entry/src/protocol.rs` defines it. */
type Search = {
  type: "search";
  id: number;
  state: WorkerSnapshot;
  legal: [Square, Square][];
  level: Level;
  seed: number;
  nodes: number | null;
  remainingMs: number | null;
  maxDepth: number | null;
};

/** The message that ends the worker's answer to a request. */
type Decision = {
  type: "result" | "error";
  id: number | null;
  index: number;
  depth: number;
  score: number;
  nodes: number;
  elapsedMs: number;
  proven: string | null;
  message?: string;
};

/** What the worker's build of the rules makes of a position. */
type Ruling = { legal: [Square, Square][]; view: WorkerSnapshot };

/** A value as JSON would write it: what the worker leaves out, the wire writes as null. */
function written(value: unknown): unknown {
  return JSON.parse(JSON.stringify(value, (_key, item) => item ?? null));
}

const scratch = resolve("generated/conformance/parity");
const releaseBytes = readFileSync(releasePath);
/** Every component this file opens, stopped at the end. */
const opened: { stop: () => void }[] = [];
/** A position some plies into a game, reached by legal moves chosen in a fixed pattern. */
const midgame = (plies: number, first: Side = "red"): Match => {
  let match = replay(first, []);
  for (let ply = 0; ply < plies && match.state.status === "playing"; ply += 1) {
    const moves = legalMoves(match.state);
    match = commit(match, moves[(ply * 5 + 3) % moves.length]);
  }
  return match;
};

/** The positions of character a choice is made in, with a name for each. */
const positions: { name: string; state: Snapshot }[] = [];
beforeAll(async () => {
  mkdirSync(scratch, { recursive: true });
  await init({ module_or_path: readFileSync(workerWasmPath) });
  positions.push({ name: "the opening", state: replay("red", []).state });
  positions.push({ name: "the opening with Blue first", state: replay("blue", []).state });
  positions.push({ name: "nine plies in", state: midgame(9).state });
  positions.push({ name: "forty plies in", state: midgame(40).state });
  positions.push({ name: "seventy plies in, Blue first", state: midgame(70, "blue").state });
  const sparse: Record<string, Record<Square, string>> = {
    "a tiger by the river": { 21: "red:tiger", 24: "blue:dog", 0: "blue:rat" },
    "a rat in the water facing an elephant": { 29: "red:rat", 36: "blue:elephant", 50: "red:dog" },
    "an endgame": { 58: "blue:elephant", 60: "blue:lion", 0: "red:rat", 2: "red:cat" },
  };
  for (const [name, board] of Object.entries(sparse)) {
    const pieces = Object.entries(board).map(([square, spec]) => {
      const [owner, kind] = spec.split(":");
      return [Number(square), { owner, kind }] as [Square, { owner: Side; kind: string }];
    });
    positions.push({ name, state: createMatch({ board: Object.fromEntries(pieces), toPlay: "red" }).state });
  }
  // A finished position has no move to choose.
  for (let index = positions.length - 1; index >= 0; index -= 1) {
    if (legalMoves(positions[index].state).length === 0) positions.splice(index, 1);
  }
});

afterAll(() => {
  for (const instance of opened) instance.stop();
});

/** A position as the page's worker takes it: the wire's view, with moves as pairs. */
function forWorker(state: Snapshot): WorkerSnapshot {
  return { ...toWire(state), history: state.history.map(({ src, dst }) => [src, dst]) };
}

/** Asks the page's engine for a move by nodes, which is how the Arena limits a search. */
function askWorker(state: Snapshot, level: Level, seed: number, budget: number) {
  const legal: [Square, Square][] = legalMoves(state).map(({ src, dst }) => [src, dst]);
  return decide({
    type: "search",
    id: 7,
    state: forWorker(state),
    legal,
    level,
    seed,
    nodes: budget,
    remainingMs: null,
    maxDepth: null,
  } satisfies Search) as Decision;
}

/** A move list as the worker writes it: pairs of squares, in the referee's order. */
const asPairs = (moves: { src: Square; dst: Square }[]): [Square, Square][] => moves.map(({ src, dst }) => [src, dst]);

/** A small seeded generator, so that the games below are the same on every run. */
function generator(seed: number) {
  let state = seed >>> 0;
  return () => {
    state = (state + 0x6d2b79f5) >>> 0;
    let value = Math.imul(state ^ (state >>> 15), 1 | state);
    value = (value + Math.imul(value ^ (value >>> 7), 61 | value)) ^ value;
    return ((value ^ (value >>> 14)) >>> 0) / 4294967296;
  };
}

describe("the page's engine and the Arena's component", () => {
  const variants: { level: Level; seed: number; budget: number }[] = [
    { level: "medium", seed: 1, budget: 1_000 },
    { level: "hard", seed: 7, budget: 5_000 },
    { level: "easy", seed: 3, budget: 20_000 },
    { level: "hard", seed: 20_261_120, budget: 20_000 },
    { level: "medium", seed: 99, budget: 100_000 },
  ];

  for (const { level, seed, budget } of variants) {
    it(`choose the same move at ${level}, seed ${seed}, ${budget} nodes`, async () => {
      const instance = await mount({ bytes: releaseBytes, side: "red", root: scratch, tag: `${level}-${seed}-${budget}` });
      opened.push(instance);
      instance.seat.player.init({ seat: "red", difficulty: level, seed });
      for (const { name, state } of positions) {
        const expected = Number(instance.seat.player.chooseMove(toWire(state), legalMoves(state), budget));
        const decision = askWorker(state, level, seed, budget);
        expect(decision.type, name).toBe("result");
        expect(decision.index, `${name}: the move`).toBe(expected);
        expect(decision.index, name).toBeGreaterThanOrEqual(0);
        expect(decision.index, name).toBeLessThan(legalMoves(state).length);
        expect(decision.depth, `${name}: the depth`).toBeGreaterThan(0);
        expect(decision.nodes, `${name}: the positions visited`).toBeGreaterThan(0);
        expect(decision.nodes, `${name}: within the budget`).toBeLessThanOrEqual(budget);
      }
    });
  }
});

describe("the standalone rules and the independent referee", () => {
  for (const first of ["red", "blue"] as const) {
    it(`agree at every position of four games with ${first} first`, () => {
      const random = generator(first === "red" ? 0x5eed_2026 : 0x1Eaf_e202);
      let compared = 0;
      for (let game = 0; game < 4; game += 1) {
        let match = replay(first, []);
        for (let ply = 0; ply < 220 && match.state.status === "playing"; ply += 1) {
          const { legal, view } = rule(forWorker(match.state)) as Ruling;
          const where = `${first} first, game ${game}, ply ${ply}`;
          expect(legal, `${where}: the legal moves`).toEqual(asPairs(legalMoves(match.state)));
          // The worker writes what is absent as `undefined`; the wire writes null.
          const seen = { ...view, history: view.history.map(([src, dst]) => ({ src, dst })) };
          expect(written(seen), `${where}: the position`).toEqual(toWire(match.state));
          compared += 1;
          // On alternate plies the engine picks the move, by a small node budget. The
          // referee refuses a move outside its list, so a wrong index cannot slip by.
          const moves = legalMoves(match.state);
          const index = ply % 2 === 1 ? askWorker(match.state, "medium", ply, 400).index : Math.floor(random() * moves.length);
          match = commit(match, moves[index]);
        }
        // However it ended, the rules say the same about it.
        const where = `${first} first, game ${game}`;
        const { legal, view } = rule(forWorker(match.state)) as Ruling;
        expect(legal, `${where}: the legal moves at the end`).toEqual(asPairs(legalMoves(match.state)));
        expect(view.status, `${where}: the outcome`).toBe(match.state.status);
        expect(view.reason, `${where}: the reason`).toBe(match.state.reason);
        expect(view.winner, `${where}: the winner`).toBe(match.state.winner);
        expect(view.noCapturePlies, `${where}: the quiet plies`).toBe(match.state.noCapturePlies);
      }
      expect(compared).toBeGreaterThan(150);
    });
  }
});
