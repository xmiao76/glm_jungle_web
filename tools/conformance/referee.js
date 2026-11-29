/**
 * The conformance referee: the Jungle v2 rules written from the Arena brief,
 * independently of the game's own engine, so that it can judge the engine.
 *
 * A match is `{ state, count }`: the wire snapshot plus how often each position has
 * occurred so far. Matches are never mutated; committing a move returns a new match.
 */

/**
 * One of the two players.
 * @typedef {"red" | "blue"} Side
 */

/**
 * A piece on the board, as the wire carries it.
 * @typedef {{ owner: Side, kind: string }} Piece
 */

/**
 * A move, as the history and the legal lists carry it.
 * @typedef {{ src: number, dst: number }} Move
 */

/**
 * Life cycle of a match.
 * @typedef {"playing" | "won" | "drawn" | "forfeited"} Status
 */

/**
 * A position and everything the wire says about it.
 * @typedef {object} Snapshot
 * @property {number} Snapshot.rev
 * @property {(Piece | null)[]} Snapshot.board 63 squares, `null` where empty
 * @property {Side} Snapshot.firstSide
 * @property {Side} Snapshot.toPlay
 * @property {Move[]} Snapshot.history every committed move, oldest first
 * @property {number} Snapshot.noCapturePlies
 * @property {Status} Snapshot.status
 * @property {Side | null} Snapshot.winner
 * @property {string} Snapshot.reason
 */

/**
 * A match: its snapshot, and how often each position has occurred so far.
 * @typedef {object} Match
 * @property {Snapshot} Match.state
 * @property {Map<string, number>} Match.count
 */

/**
 * The reasons a forfeit may carry.
 * @typedef {"timeout" | "trap" | "invalid-move"} ForfeitReason
 */

/** Squares of the two rivers. */
export const WATER = new Set([22, 23, 25, 26, 29, 30, 32, 33, 36, 37, 39, 40]);
/** The den of each side: a piece that enters the other side's den wins. */
export const DEN = { red: 59, blue: 3 };
/** The traps each side owns. On an enemy trap a piece's rank becomes zero. */
export const TRAPS = { red: [52, 58, 60], blue: [2, 4, 10] };
/** The animals from rank 1 to rank 8. */
export const ANIMALS = [
  "rat",
  "cat",
  "dog",
  "wolf",
  "leopard",
  "tiger",
  "lion",
  "elephant",
];
/** Starting squares by ascending rank. */
export const OPENING = {
  red: [48, 50, 54, 44, 46, 56, 62, 42],
  blue: [14, 12, 8, 18, 16, 6, 0, 20],
};
/** Plies without a capture after which a game is drawn. */
export const NO_CAPTURE_LIMIT = 100;
/** Occurrences of one position after which a game is drawn. */
export const REPETITION_OCCURRENCES = 3;

const OTHER = { red: "blue", blue: "red" };
const DIRS = [
  [-1, 0],
  [1, 0],
  [0, -1],
  [0, 1],
];

/**
 * The rank of a piece, from 1 for the rat to 8 for the elephant.
 * @param {Piece} piece
 * @returns {number}
 */
const rank = (piece) => ANIMALS.indexOf(piece.kind) + 1;

/**
 * The side that owns the trap on a square, if there is one.
 * @param {number} square
 * @returns {Side | null}
 */
const trapOwner = (square) =>
  TRAPS.red.includes(square) ? "red" : TRAPS.blue.includes(square) ? "blue" : null;

const inBounds = (row, column) => row >= 0 && row < 9 && column >= 0 && column < 7;

/**
 * The rank a piece fights with on a square: zero on a trap its owner does not own.
 * @param {Piece} piece
 * @param {number} square
 * @returns {number}
 */
function effectiveRank(piece, square) {
  const owner = trapOwner(square);
  return owner && owner !== piece.owner ? 0 : rank(piece);
}

/**
 * Whether the piece on `src` may capture the piece on `dst`, both taken where they stand.
 * @param {(Piece | null)[]} board
 * @param {number} src
 * @param {number} dst
 * @returns {boolean}
 */
function canCapture(board, src, dst) {
  const attacker = board[src];
  const defender = board[dst];
  // A capture never crosses the boundary between water and land.
  if (WATER.has(src) !== WATER.has(dst)) return false;
  const attack = effectiveRank(attacker, src);
  const defend = effectiveRank(defender, dst);
  // A trapped attacker cannot capture a defender that still has a rank.
  if (attack === 0) return defend === 0;
  if (attacker.kind === "rat" && defender.kind === "elephant") return true;
  if (attacker.kind === "elephant" && defender.kind === "rat") return defend === 0;
  return attack >= defend;
}

/**
 * The squares a lion or a tiger reaches by jumping over water from `src` on land.
 * @param {Piece} piece
 * @param {number} src
 * @returns {{ dst: number, lane: number[] }[]}
 */
function jumps(piece, src) {
  const lengths = piece.kind === "lion" ? [2, 3] : [2];
  const out = [];
  for (const [dr, dc] of DIRS) {
    let row = Math.floor(src / 7) + dr;
    let column = (src % 7) + dc;
    const lane = [];
    while (inBounds(row, column) && WATER.has(row * 7 + column)) {
      lane.push(row * 7 + column);
      row += dr;
      column += dc;
    }
    if (lane.length && lengths.includes(lane.length) && inBounds(row, column)) {
      out.push({ dst: row * 7 + column, lane });
    }
  }
  return out;
}

/**
 * Every legal move for `side` in the snapshot, sorted by source and then destination.
 *
 * @param {Snapshot} state
 * @param {Side} [side] defaults to the side to play
 * @returns {Move[]}
 */
export function legalMoves(state, side = state.toPlay) {
  const board = state.board;
  const moves = [];
  for (let src = 0; src < 63; src += 1) {
    const piece = board[src];
    if (!piece || piece.owner !== side) continue;
    for (const [dr, dc] of DIRS) {
      const row = Math.floor(src / 7) + dr;
      const column = (src % 7) + dc;
      if (!inBounds(row, column)) continue;
      const dst = row * 7 + column;
      // Nobody enters its own den, and only the rat swims.
      if (dst === DEN[side]) continue;
      if (WATER.has(dst) && piece.kind !== "rat") continue;
      const target = board[dst];
      if (target ? target.owner !== side && canCapture(board, src, dst) : true) {
        moves.push({ src, dst });
      }
    }
    if ((piece.kind === "lion" || piece.kind === "tiger") && !WATER.has(src)) {
      for (const { dst, lane } of jumps(piece, src)) {
        // Any rat on the water crossed blocks the jump.
        if (lane.some((square) => board[square]?.kind === "rat")) continue;
        const target = board[dst];
        if (target ? target.owner !== side && canCapture(board, src, dst) : true) {
          moves.push({ src, dst });
        }
      }
    }
  }
  return moves.sort((a, b) => a.src - b.src || a.dst - b.dst);
}

/**
 * Everything that makes a position repeat: all 63 squares and the side to move.
 *
 * @param {Snapshot} state
 * @returns {string}
 */
export function positionKey(state) {
  return `${state.toPlay}|${state.board.map((piece) => (piece ? `${piece.owner[0]}${piece.kind}` : "-")).join(",")}`;
}

/**
 * A match that starts from the opening with `firstSide` to move.
 *
 * @param {Side} [firstSide]
 * @returns {Match}
 */
export function opening(firstSide = "red") {
  const board = Array(63).fill(null);
  for (const [index, kind] of ANIMALS.entries()) {
    board[OPENING.red[index]] = { owner: "red", kind };
    board[OPENING.blue[index]] = { owner: "blue", kind };
  }
  return fromBoard(board, firstSide, firstSide, 0);
}

/**
 * A match that starts in a synthetic position. The position counts as its first
 * occurrence and nothing is adjudicated until a move is committed.
 *
 * @param {object} options
 * @param {(Piece | null)[] | Map<number, Piece> | Record<string, Piece>} options.board
 *   the 63-slot array, or just the pieces that stand on the board keyed by their square;
 *   every other square is empty
 * @param {Side} options.toPlay
 * @param {number} [options.quiet] plies already played without a capture
 * @returns {Match}
 */
export function createMatch({ board, toPlay, quiet = 0 }) {
  if (Array.isArray(board) && board.length !== 63) {
    throw new Error(`a board has 63 squares, not ${board.length}`);
  }
  const squares = Array.isArray(board) ? board.slice() : [];
  while (squares.length < 63) squares.push(null);
  if (!Array.isArray(board)) {
    const pieces = board instanceof Map ? board.entries() : Object.entries(board);
    for (const [square, piece] of pieces) squares[Number(square)] = piece;
  }
  return fromBoard(squares, toPlay, toPlay, quiet);
}

/**
 * @param {(Piece | null)[]} board
 * @param {Side} firstSide
 * @param {Side} toPlay
 * @param {number} quiet
 * @returns {Match}
 */
function fromBoard(board, firstSide, toPlay, quiet) {
  const state = {
    rev: 0,
    board,
    firstSide,
    toPlay,
    history: [],
    noCapturePlies: quiet,
    status: "playing",
    winner: null,
    reason: "",
  };
  return { state, count: new Map([[positionKey(state), 1]]) };
}

/**
 * Applies a legal move for the side to play and adjudicates the result.
 *
 * @param {Match} match
 * @param {Move} move
 * @returns {Match} a new match
 * @throws {Error} when the move is not legal or the match has ended
 */
export function commit(match, move) {
  const state = match.state;
  if (state.status !== "playing") throw new Error("the match has ended");
  if (!legalMoves(state).some(({ src, dst }) => src === move.src && dst === move.dst)) {
    throw new Error(`illegal move ${move.src} -> ${move.dst} at revision ${state.rev}`);
  }
  const board = state.board.slice();
  const captured = board[move.dst];
  const piece = board[move.src];
  board[move.src] = null;
  board[move.dst] = piece;
  const mover = state.toPlay;
  const toPlay = OTHER[mover];
  const history = [...state.history, { src: move.src, dst: move.dst }];
  const noCapturePlies = captured ? 0 : state.noCapturePlies + 1;
  const next = {
    ...state,
    rev: state.rev + 1,
    board,
    history,
    noCapturePlies,
    toPlay,
  };
  const count = new Map(match.count);
  const key = positionKey(next);
  const seen = (count.get(key) ?? 0) + 1;
  count.set(key, seen);

  // The five endings, in the canonical order.
  if (board[DEN[toPlay]]?.owner === mover) {
    return ended(next, count, "won", mover, "den");
  }
  if (!board.some((piece) => piece?.owner === toPlay)) {
    return ended(next, count, "won", mover, "elimination");
  }
  if (legalMoves(next).length === 0) {
    return ended(next, count, "won", mover, "immobilization");
  }
  if (seen >= REPETITION_OCCURRENCES) {
    return ended(next, count, "drawn", null, "repetition");
  }
  if (noCapturePlies >= NO_CAPTURE_LIMIT) {
    return ended(next, count, "drawn", null, "no-capture");
  }
  return { state: next, count };
}

/**
 * @param {Snapshot} state
 * @param {Map<string, number>} count
 * @param {Status} status
 * @param {Side | null} winner
 * @param {string} reason
 * @returns {Match}
 */
function ended(state, count, status, winner, reason) {
  return { state: { ...state, status, winner, reason }, count };
}

/**
 * Ends the match in the opponent's favour. Board, turn, counters and history stay as
 * they are and the revision advances once.
 *
 * @param {Match} match
 * @param {Side} loser the seat that lost
 * @param {ForfeitReason} reason
 * @returns {Match} a new match
 * @throws {Error} when the match has ended or the reason is not one a forfeit carries
 */
export function forfeit(match, loser, reason) {
  const state = match.state;
  if (state.status !== "playing") throw new Error("the match has ended");
  if (!["timeout", "trap", "invalid-move"].includes(reason)) {
    throw new Error(`not a forfeit reason: ${reason}`);
  }
  return {
    count: match.count,
    state: {
      ...state,
      rev: state.rev + 1,
      status: "forfeited",
      winner: OTHER[loser],
      reason,
    },
  };
}

/**
 * Rebuilds a match by replaying `history` from the opening.
 *
 * @param {Side} firstSide
 * @param {[number, number][]} history
 * @returns {Match}
 * @throws {Error} when the history cannot be replayed
 */
export function replay(firstSide, history) {
  let match = opening(firstSide);
  for (const [src, dst] of history) match = commit(match, { src, dst });
  return match;
}

/**
 * The snapshot as the component's `render` and `choose-move` take it.
 *
 * @param {Snapshot} state
 * @returns {Snapshot}
 */
export function toWire(state) {
  return {
    rev: state.rev,
    board: state.board.map((piece) => (piece ? { owner: piece.owner, kind: piece.kind } : null)),
    firstSide: state.firstSide,
    toPlay: state.toPlay,
    history: state.history.map(({ src, dst }) => ({ src, dst })),
    noCapturePlies: state.noCapturePlies,
    status: state.status,
    winner: state.winner,
    reason: state.reason,
  };
}

/**
 * True while the match can still be played.
 *
 * @param {Match} match
 * @returns {boolean}
 */
export const isPlaying = (match) => match.state.status === "playing";
