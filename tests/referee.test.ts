// The conformance referee against the tables in `jungle_prompt.md`. It is written from
// the brief, independently of the Rust engine, so that it can act as an oracle.
import { describe, expect, it } from "vitest";
import {
  ANIMALS,
  DEN,
  NO_CAPTURE_LIMIT,
  TRAPS,
  WATER,
  commit,
  createMatch,
  forfeit,
  legalMoves,
  opening,
  replay,
  toWire,
} from "../tools/conformance/referee.js";

type Spec = Record<string, string>;
type Case = [string, Spec, [number, number], boolean];
type Piece = { owner: "red" | "blue"; kind: string };

const PORTABLE: Case[] = [
  ["lion-short", { "21": "red:lion", "0": "blue:rat" }, [21, 24], true],
  ["lion-long", { "15": "red:lion", "0": "blue:rat" }, [15, 43], true],
  ["tiger-short", { "21": "red:tiger", "0": "blue:rat" }, [21, 24], true],
  ["tiger-long", { "15": "red:tiger", "0": "blue:rat" }, [15, 43], false],
  ["jump-own-rat", { "15": "red:lion", "29": "red:rat", "0": "blue:cat" }, [15, 43], false],
  ["jump-enemy-rat", { "21": "red:tiger", "23": "blue:rat" }, [21, 24], false],
  ["jump-capture", { "21": "red:tiger", "24": "blue:dog" }, [21, 24], true],
  ["jump-stronger", { "21": "red:tiger", "24": "blue:elephant" }, [21, 24], false],
  ["rat-swims", { "21": "red:rat", "0": "blue:cat" }, [21, 22], true],
  ["cat-cannot-swim", { "21": "red:cat", "0": "blue:rat" }, [21, 22], false],
  ["water-to-land", { "22": "red:rat", "21": "blue:elephant" }, [22, 21], false],
  ["land-to-water", { "21": "red:rat", "22": "blue:rat" }, [21, 22], false],
  ["water-capture", { "22": "red:rat", "23": "blue:rat" }, [22, 23], true],
  ["rat-elephant", { "42": "red:rat", "43": "blue:elephant" }, [42, 43], true],
  ["elephant-rat", { "42": "red:elephant", "43": "blue:rat" }, [42, 43], false],
  ["equal-rank", { "42": "red:dog", "43": "blue:dog" }, [42, 43], true],
  ["trapped-elephant", { "51": "red:cat", "52": "blue:elephant" }, [51, 52], true],
  ["trapped-rat", { "51": "red:elephant", "52": "blue:rat" }, [51, 52], true],
  ["trapped-attacker", { "10": "red:tiger", "11": "blue:cat" }, [10, 11], false],
  ["leave-trap-empty", { "10": "red:tiger", "0": "blue:cat" }, [10, 11], true],
  ["own-den", { "58": "red:cat", "0": "blue:rat" }, [58, 59], false],
  [
    "friendly-occupied",
    { "42": "red:cat", "43": "red:elephant", "0": "blue:rat" },
    [42, 43],
    false,
  ],
];

interface Row {
  name: string;
  board: Spec;
  plies: [number, number][];
  quietBefore: number;
  quietAfter: number;
  status: "playing" | "won" | "drawn";
  winner: "red" | "blue" | null;
  reason: string;
}

const SHUFFLE: [number, number][] = [
  [42, 43],
  [6, 5],
  [43, 42],
  [5, 6],
  [42, 43],
  [6, 5],
  [43, 42],
];

const ADJUDICATION: Row[] = [
  {
    name: "den",
    board: { "2": "red:cat", "0": "blue:rat" },
    plies: [[2, 3]],
    quietBefore: 99,
    quietAfter: 100,
    status: "won",
    winner: "red",
    reason: "den",
  },
  {
    name: "elimination",
    board: { "42": "red:rat", "43": "blue:elephant" },
    plies: [[42, 43]],
    quietBefore: 99,
    quietAfter: 0,
    status: "won",
    winner: "red",
    reason: "elimination",
  },
  {
    name: "immobilization",
    board: { "2": "red:dog", "7": "red:cat", "0": "blue:rat" },
    plies: [[2, 1]],
    quietBefore: 99,
    quietAfter: 100,
    status: "won",
    winner: "red",
    reason: "immobilization",
  },
  {
    name: "still playing at 99",
    board: { "42": "red:cat", "6": "blue:dog" },
    plies: [[42, 43]],
    quietBefore: 98,
    quietAfter: 99,
    status: "playing",
    winner: null,
    reason: "",
  },
  {
    name: "no-capture",
    board: { "42": "red:cat", "6": "blue:dog" },
    plies: [[42, 43]],
    quietBefore: 99,
    quietAfter: 100,
    status: "drawn",
    winner: null,
    reason: "no-capture",
  },
  {
    name: "capture resets the count",
    board: { "42": "red:wolf", "43": "blue:cat", "6": "blue:dog" },
    plies: [[42, 43]],
    quietBefore: 99,
    quietAfter: 0,
    status: "playing",
    winner: null,
    reason: "",
  },
  {
    name: "seven plies repeat nothing three times",
    board: { "42": "red:cat", "6": "blue:dog" },
    plies: SHUFFLE,
    quietBefore: 0,
    quietAfter: 7,
    status: "playing",
    winner: null,
    reason: "",
  },
  {
    name: "repetition",
    board: { "42": "red:cat", "6": "blue:dog" },
    plies: [...SHUFFLE, [5, 6]],
    quietBefore: 0,
    quietAfter: 8,
    status: "drawn",
    winner: null,
    reason: "repetition",
  },
  {
    name: "repetition before the no-capture limit",
    board: { "42": "red:cat", "6": "blue:dog" },
    plies: [...SHUFFLE, [5, 6]],
    quietBefore: 92,
    quietAfter: 100,
    status: "drawn",
    winner: null,
    reason: "repetition",
  },
];

/** A match in a synthetic position given as `{"square": "side:animal"}` rows. */
function synthetic(board: Spec, quiet = 0) {
  return createMatch({
    board: Object.fromEntries(
      Object.entries(board).map(([square, spec]) => {
        const [owner, kind] = spec.split(":");
        return [Number(square), { owner, kind } as Piece];
      }),
    ),
    toPlay: "red",
    quiet,
  });
}

function pairs(moves: { src: number; dst: number }[]) {
  return moves.map(({ src, dst }) => [src, dst]);
}

describe("the referee's rules", () => {
  it("knows the canonical board", () => {
    expect([...WATER].sort((a, b) => a - b)).toEqual([
      22, 23, 25, 26, 29, 30, 32, 33, 36, 37, 39, 40,
    ]);
    expect(DEN).toEqual({ red: 59, blue: 3 });
    expect(TRAPS).toEqual({ red: [52, 58, 60], blue: [2, 4, 10] });
    expect(ANIMALS).toEqual([
      "rat",
      "cat",
      "dog",
      "wolf",
      "leopard",
      "tiger",
      "lion",
      "elephant",
    ]);
    expect(NO_CAPTURE_LIMIT).toBe(100);
  });

  it.each(PORTABLE)("passes the portable case %s", (_name, board, [src, dst], expected) => {
    const match = synthetic(board);
    const allowed = pairs(legalMoves(match.state)).some(([s, d]) => s === src && d === dst);
    expect(allowed).toBe(expected);
    // The referee commits exactly what its own list allows.
    const attempt = () => commit(match, { src, dst });
    if (expected) {
      expect(attempt).not.toThrow();
    } else {
      expect(attempt).toThrow();
    }
  });
});

describe("the referee's adjudication", () => {
  it.each(ADJUDICATION)("handles: $name", (row) => {
    let match = synthetic(row.board, row.quietBefore);
    expect(match.state.noCapturePlies).toBe(row.quietBefore);
    const revisionsBefore = match.state.rev;
    for (const [src, dst] of row.plies) {
      const before = match;
      match = commit(match, { src, dst });
      // A normal commit adds one history item and advances the revision once.
      expect(match.state.history.length).toBe(before.state.history.length + 1);
      expect(match.state.rev).toBe(before.state.rev + 1);
      expect(match.state.toPlay).toBe(before.state.toPlay === "red" ? "blue" : "red");
    }
    expect(match.state.rev).toBe(revisionsBefore + row.plies.length);
    expect(match.state.noCapturePlies).toBe(row.quietAfter);
    expect(match.state.status).toBe(row.status);
    expect(match.state.winner).toBe(row.winner);
    expect(match.state.reason).toBe(row.reason);
  });

  it("ends the repetition row at revision 8 with Red to play", () => {
    let match = synthetic({ "42": "red:cat", "6": "blue:dog" });
    for (const [src, dst] of [...SHUFFLE, [5, 6]]) match = commit(match, { src, dst });
    expect(match.state.rev).toBe(8);
    expect(match.state.toPlay).toBe("red");
    expect(match.state.reason).toBe("repetition");
  });

  it("refuses moves after the match ended and leaves the state untouched", () => {
    const match = synthetic({ "2": "red:cat", "0": "blue:rat" });
    const finished = commit(match, { src: 2, dst: 3 });
    const frozen = JSON.stringify(finished);
    expect(() => commit(finished, { src: 0, dst: 1 })).toThrow();
    expect(JSON.stringify(finished)).toBe(frozen);
    // A finished match cannot be forfeited either.
    expect(() => forfeit(finished, "red", "timeout")).toThrow();
    // Only a forfeit reason may be given to a forfeit.
    const anyReason = forfeit as unknown as (match: unknown, loser: string, reason: string) => unknown;
    expect(() => anyReason(opening("red"), "red", "den")).toThrow();
  });
});

describe("the referee's bookkeeping", () => {
  it("opens with 24 legal moves for each first mover in the contractual order", () => {
    const red = opening("red").state;
    expect(red.toPlay).toBe("red");
    expect(red.status).toBe("playing");
    expect(red.history).toEqual([]);
    expect(red.noCapturePlies).toBe(0);
    expect(red.board).toHaveLength(63);
    expect(red.board.filter(Boolean)).toHaveLength(16);
    const redMoves = legalMoves(red);
    expect(redMoves).toHaveLength(24);
    expect(redMoves[0]).toEqual({ src: 42, dst: 35 });
    expect(redMoves[23]).toEqual({ src: 62, dst: 61 });
    const blue = opening("blue").state;
    // Selecting Blue first changes only who moves first.
    expect(blue.board).toEqual(red.board);
    expect(blue.firstSide).toBe("blue");
    expect(blue.toPlay).toBe("blue");
    const blueMoves = legalMoves(blue);
    expect(blueMoves).toHaveLength(24);
    expect(blueMoves[0]).toEqual({ src: 0, dst: 1 });
    // Lists are sorted numerically by source, then destination.
    for (const moves of [redMoves, blueMoves]) {
      const keys = pairs(moves);
      expect(keys).toEqual([...keys].sort((a, b) => a[0] - b[0] || a[1] - b[1]));
    }
    expect(legalMoves(red, "blue")).toHaveLength(24);
  });

  it("plays the default Red opening: index 0 once", () => {
    let match = opening("red");
    match = commit(match, legalMoves(match.state)[0]);
    expect(match.state.rev).toBe(1);
    expect(match.state.board[42]).toBeNull();
    expect(match.state.board[35]).toEqual({ owner: "red", kind: "elephant" });
    expect(match.state.noCapturePlies).toBe(1);
    expect(match.state.history).toEqual([{ src: 42, dst: 35 }]);
    expect(match.state.toPlay).toBe("blue");
    expect(match.state.status).toBe("playing");
  });

  it("replays a history to the same match", () => {
    let match = opening("red");
    const history: [number, number][] = [];
    for (let ply = 0; ply < 12; ply += 1) {
      const moves = legalMoves(match.state);
      const move = moves[(ply * 7 + 3) % moves.length];
      history.push([move.src, move.dst]);
      match = commit(match, move);
    }
    const again = replay("red", history);
    expect(again.state).toEqual(match.state);
    expect(again.count).toEqual(match.count);
    expect(() => replay("red", [[1, 2]])).toThrow();
  });

  it("awards a forfeit to the opposing seat and keeps everything else", () => {
    const start = opening("red");
    const match = commit(start, { src: 42, dst: 35 });
    for (const reason of ["timeout", "trap", "invalid-move"] as const) {
      const lost = forfeit(match, "blue", reason);
      expect(lost.state.status).toBe("forfeited");
      expect(lost.state.winner).toBe("red");
      expect(lost.state.reason).toBe(reason);
      expect(lost.state.rev).toBe(match.state.rev + 1);
      expect(lost.state.board).toEqual(match.state.board);
      expect(lost.state.history).toEqual(match.state.history);
      // The turn stays with the side that was to move.
      expect(lost.state.toPlay).toBe("blue");
      expect(lost.state.noCapturePlies).toBe(1);
    }
  });

  it("never mutates a match it was given", () => {
    const match = opening("red");
    const before = JSON.stringify(match);
    const moves = legalMoves(match.state);
    commit(match, moves[0]);
    forfeit(match, "red", "timeout");
    expect(JSON.stringify(match)).toBe(before);
    expect(legalMoves(match.state)).toEqual(moves);
  });

  it("converts a snapshot to the wire shape the component expects", () => {
    const match = opening("blue");
    const wire = toWire(match.state);
    expect(wire).toEqual({
      rev: 0,
      board: expect.any(Array),
      firstSide: "blue",
      toPlay: "blue",
      history: [],
      noCapturePlies: 0,
      status: "playing",
      winner: null,
      reason: "",
    });
    expect(wire.board).toHaveLength(63);
    expect(wire.board[3]).toBeNull();
    expect(wire.board[0]).toEqual({ owner: "blue", kind: "lion" });
    expect(wire.board[48]).toEqual({ owner: "red", kind: "rat" });
    expect(wire.board[22]).toBeNull();
  });
});
