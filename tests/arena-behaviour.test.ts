// Match behaviour the Arena relies on, checked against the release component and the
// fixture opponent: deterministic choices, isolated instances, a flip that changes only
// the view, complete games, and frames of a jump, a capture, a result and a replay seek.
import { mkdirSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import { matchFrames, saveFrames } from "../tools/conformance/evidence.mjs";
import type { Frame, Seat } from "../tools/conformance/match.js";
import { collectSettled, playMatch } from "../tools/conformance/match.js";
import { mount } from "../tools/conformance/mount.mjs";
import { commit, createMatch, legalMoves, replay, toWire } from "../tools/conformance/referee.js";
import type { Snapshot } from "../tools/conformance/referee.js";
import { fixturePath, releasePath } from "./setup/components";

type Side = "red" | "blue";
type Level = "easy" | "medium" | "hard";
type Settings = { level: Level; seed: number; budget: number };

const scratch = resolve("generated/conformance/behaviour");
const framesDir = resolve("generated/conformance/frames");
const releaseBytes = readFileSync(releasePath);
const fixtureBytes = readFileSync(fixturePath);
/** Progress values the Arena steps a revision through. */
const STEPS = [333, 667, 1000];
/** The complete games of the brief: this level, seed and node budget. */
const ARENA_GAME: Settings = { level: "medium", seed: 20_261_120, budget: 20_000 };
/** Reasons a referee gives when a match ends on the board. */
const BOARD_RESULTS = new Set(["den", "elimination", "immobilization", "repetition", "no-capture"]);

/** Every instance this file opens, stopped at the end. */
const opened: { stop: () => void }[] = [];

/** Opens one instance of a component as a seat of a match. */
async function seat(side: Side, bytes: Buffer, tag: string, onFrame?: (frame: Frame) => void) {
  const instance = await mount({ bytes, side, root: scratch, tag, onFrame });
  opened.push(instance);
  return instance;
}

/** The last frame a seat presented. */
function lastFrame(seat: Seat): Frame {
  const frame = seat.frames.at(-1);
  if (!frame) throw new Error("the seat presented no frame");
  return frame;
}

const settingsOf = (seat: Side, settings: Settings) => ({
  seat,
  difficulty: settings.level,
  seed: settings.seed,
});
const pairList = (state: Snapshot) => legalMoves(state).map(({ src, dst }) => ({ src, dst }));
const sameImage = (a: Frame, b: Frame) => Buffer.from(a.rgba).equals(Buffer.from(b.rgba));

afterAll(() => {
  for (const instance of opened) instance.stop();
});

/** Positions of character, with their legal lists. */
const positions: { name: string; state: Snapshot }[] = [];
beforeAll(() => {
  mkdirSync(scratch, { recursive: true });
  positions.push({ name: "the opening", state: replay("red", []).state });
  positions.push({ name: "the opening with Blue first", state: replay("blue", []).state });
  // A position some plies into a game, reached by legal moves chosen in a fixed pattern.
  const midgame = (plies: number) => {
    let match = replay("red", []);
    for (let ply = 0; ply < plies && match.state.status === "playing"; ply += 1) {
      const moves = legalMoves(match.state);
      match = commit(match, moves[(ply * 5 + 3) % moves.length]);
    }
    return match.state;
  };
  positions.push({ name: "nine plies in", state: midgame(9) });
  positions.push({ name: "forty plies in", state: midgame(40) });
  const sparse: Record<string, Record<string, string>> = {
    "a tiger by the river": { "21": "red:tiger", "24": "blue:dog", "0": "blue:rat" },
    "an endgame": { "58": "blue:elephant", "60": "blue:lion", "0": "red:rat", "2": "red:cat" },
  };
  for (const [name, board] of Object.entries(sparse)) {
    const pieces = Object.entries(board).map(([square, spec]) => {
      const [owner, kind] = spec.split(":");
      return [Number(square), { owner, kind }] as [number, { owner: Side; kind: string }];
    });
    positions.push({ name, state: createMatch({ board: Object.fromEntries(pieces), toPlay: "red" }).state });
  }
  // A finished position has no moves to choose; it is not a test of choosing.
  for (let index = positions.length - 1; index >= 0; index -= 1) {
    if (legalMoves(positions[index].state).length === 0) positions.splice(index, 1);
  }
});

describe("deterministic choices", () => {
  const variants: Settings[] = [
    { level: "medium", seed: 1, budget: 1_000 },
    { level: "hard", seed: 7, budget: 5_000 },
    { level: "easy", seed: 3, budget: 20_000 },
  ];

  it("returns the same index in a fresh instance, in a second instance and after renders", async () => {
    for (const settings of variants) {
      const first = await seat("red", releaseBytes, "determinism");
      const second = await seat("red", releaseBytes, "determinism");
      first.seat.player.init(settingsOf("red", settings));
      second.seat.player.init(settingsOf("red", settings));
      for (const { name, state } of positions) {
        const legal = pairList(state);
        const expected = first.seat.player.chooseMove(toWire(state), legal, settings.budget);
        expect(Number.isInteger(expected), name).toBe(true);
        expect(expected, name).toBeGreaterThanOrEqual(0);
        expect(expected, name).toBeLessThan(legal.length);
        for (const flipped of [false, true]) {
          for (const progress of [0, 333, 1000]) first.seat.player.render(toWire(state), flipped, progress);
        }
        expect(
          first.seat.player.chooseMove(toWire(state), legal, settings.budget),
          `${name} after renders`,
        ).toBe(expected);
        expect(
          second.seat.player.chooseMove(toWire(state), legal, settings.budget),
          `${name} in a second instance`,
        ).toBe(expected);
      }
    }
  });
});

describe("isolated instances", () => {
  it("keeps two instances of one file from sharing settings or search state", async () => {
    const a = await seat("red", releaseBytes, "pair-a");
    const b = await seat("blue", releaseBytes, "pair-b");
    const easy: Settings = { level: "easy", seed: 1, budget: 2_000 };
    const hard: Settings = { level: "hard", seed: 9, budget: 2_000 };
    a.seat.player.init(settingsOf("red", easy));
    b.seat.player.init(settingsOf("blue", hard));
    // A plays ten moves of a match of its own; B only watches.
    let match = replay("red", [
      [42, 35],
      [0, 7],
    ]);
    for (let ply = 0; ply < 10 && match.state.status === "playing"; ply += 1) {
      const moves = legalMoves(match.state);
      const index = a.seat.player.chooseMove(toWire(match.state), pairList(match.state), 2_000);
      match = commit(match, moves[index]);
    }
    expect(match.state.rev).toBe(12);
    // Fresh instances with the same settings as A and as B are the references.
    const referenceA = await seat("red", releaseBytes, "reference-a");
    const referenceB = await seat("blue", releaseBytes, "reference-b");
    referenceA.seat.player.init(settingsOf("red", easy));
    referenceB.seat.player.init(settingsOf("blue", hard));
    for (const { name, state } of positions) {
      const legal = pairList(state);
      expect(a.seat.player.chooseMove(toWire(state), legal, 2_000), `${name}: A`).toBe(
        referenceA.seat.player.chooseMove(toWire(state), legal, 2_000),
      );
      expect(b.seat.player.chooseMove(toWire(state), legal, 2_000), `${name}: B`).toBe(
        referenceB.seat.player.chooseMove(toWire(state), legal, 2_000),
      );
    }
  });
});

describe("flip changes only the view", () => {
  it("draws the same snapshot the same way twice, and differently when flipped", async () => {
    const { seat: entrant } = await seat("red", releaseBytes, "flip");
    entrant.player.init(settingsOf("red", { level: "medium", seed: 1, budget: 1_000 }));
    for (const { name, state } of positions) {
      entrant.player.render(toWire(state), false, 1000);
      const first = lastFrame(entrant);
      entrant.player.render(toWire(state), false, 1000);
      const again = lastFrame(entrant);
      entrant.player.render(toWire(state), true, 1000);
      const flipped = lastFrame(entrant);
      expect(sameImage(first, again), `${name}: the same view twice`).toBe(true);
      expect(sameImage(first, flipped), `${name}: the flipped view`).toBe(false);
    }
    expect(entrant.problems).toEqual([]);
  });
});

describe("complete games", () => {
  interface Played {
    name: string;
    /** The release's seat, and its opponent's. */
    mine: Seat;
    other: Seat;
    result: Awaited<ReturnType<typeof playMatch>>;
    /** The frames the release showed once each revision had settled, by revision. */
    settled: Map<number, Frame>;
  }

  const games: Played[] = [];

  /** Plays a match from the given seat and keeps the seats and the frames. */
  const playGame = async (name: string, redBytes: Buffer, blueBytes: Buffer, mine: Side) => {
    const collected = collectSettled(STEPS.length);
    const openSeat = (side: Side, bytes: Buffer) =>
      seat(side, bytes, `${name}-${side}`, side === mine ? collected.onFrame : undefined);
    const red = await openSeat("red", redBytes);
    const blue = await openSeat("blue", blueBytes);
    const result = await playMatch({ red: red.seat, blue: blue.seat, ...ARENA_GAME, steps: STEPS });
    games.push({
      name,
      mine: mine === "red" ? red.seat : blue.seat,
      other: mine === "red" ? blue.seat : red.seat,
      result,
      settled: collected.settled,
    });
  };

  beforeAll(async () => {
    await playGame("as-red", releaseBytes, fixtureBytes, "red");
    await playGame("as-blue", fixtureBytes, releaseBytes, "blue");
    await playGame("against-itself", releaseBytes, releaseBytes, "red");
  });

  it.each(["as-red", "as-blue", "against-itself"])(
    "ends on the board with every revision rendered by both boards: %s",
    (name) => {
      const { result } = games.find((game) => game.name === name)!;
      expect(result.forfeited, "no seat forfeits").toBeNull();
      expect(result.cutOff, "the match ends by itself").toBe(false);
      expect(BOARD_RESULTS.has(result.state.reason), result.state.reason).toBe(true);
      if (result.state.status === "won") {
        expect(["red", "blue"]).toContain(result.state.winner);
      } else {
        expect(result.state.status).toBe("drawn");
        expect(result.state.winner).toBeNull();
      }
      expect(result.problems, "every frame is well formed").toEqual([]);
      expect(result.slow, "every call answers within its deadline").toEqual([]);
      const revisions = result.state.history.length + 1;
      expect(revisions).toBeGreaterThan(10);
      expect(result.frames, "each seat renders every revision at every step").toEqual({
        red: revisions * STEPS.length,
        blue: revisions * STEPS.length,
      });
    },
  );

  it("renders the opening in both orientations, a jump, a capture and the result, and seeks straight to them", async () => {
    const game = games.find((candidate) => candidate.name === "as-red")!;
    const { result, mine, other, settled } = game;
    const draw = (snapshot: Snapshot, flipped: boolean, progress = 1000) => {
      mine.player.render(toWire(snapshot), flipped, progress);
      return lastFrame(mine);
    };
    const frames = await matchFrames({
      result,
      render: draw,
      settled,
    });
    const kept = Object.fromEntries(frames.map((frame) => [frame.file, frame]));
    expect(kept.capture, "the match has a capture to show").toBeDefined();
    // A seek goes straight to a revision, without the snapshots before it or any
    // choose-move call, and draws the frame the live match showed.
    for (const frame of frames) {
      expect(frame.matchesLive, `${frame.file} matches the live frame`).not.toBe(false);
    }
    expect(kept.opening.matchesLive).toBe(true);
    expect(kept["opening-flipped"].frame, "flipping changes the view").not.toEqual(kept.opening.frame);
    expect(sameImage(kept.opening.frame, kept["opening-flipped"].frame)).toBe(false);

    // The terminal snapshot shows the result; the position before it does not.
    expect(kept.terminal.matchesLive).toBe(true);
    const before = replay(result.state.firstSide, result.state.history.slice(0, -1).map(({ src, dst }) => [src, dst])).state;
    expect(sameImage(kept.terminal.frame, draw(before, false))).toBe(false);

    // Every progress value presents a complete, well-formed frame.
    for (const progress of [0, 200, 400, 600, 800, 1000]) draw(result.state, true, progress);
    expect(mine.problems).toEqual([]);

    // The fixture draws a board of its own; the two cannot be confused.
    other.player.render(toWire(replay(result.state.firstSide, []).state), false, 1000);
    const fixtureOpening = lastFrame(other);
    expect(sameImage(fixtureOpening, kept.opening.frame)).toBe(false);
    expect(other.problems).toEqual([]);

    const written = await saveFrames(framesDir, [...frames, { file: "fixture-opening", frame: fixtureOpening }], "arena-");
    expect(written).toHaveLength(frames.length + 1);
  });
});
