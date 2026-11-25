/**
 * The browser conformance host: two component instances side by side, each drawing its
 * own board from the position that this host's referee owns.
 *
 *   node tools/conformance/run.mjs      prepare components; this writes the manifest
 *   node tools/serve.mjs --root .       serve the repository
 *   open /tools/conformance/host.html
 */
import { open, release } from "./loader.js";
import { createSeat } from "./match.js";
import { commit, forfeit, legalMoves, opening, toWire } from "./referee.js";

const PREPARED = new URL("../../generated/conformance/run/", import.meta.url);
const SIDES = ["red", "blue"];
/** How a revision is shown after a move: the progress values, and the pause before the next. */
const SPEEDS = {
  slow: { steps: [333, 667, 1000], pause: 650 },
  brisk: { steps: [333, 667, 1000], pause: 110 },
  instant: { steps: [1000], pause: 0 },
};
/** The Arena's deadlines, in milliseconds. */
const MOVE_DEADLINE = 5000;
const RENDER_DEADLINE = 2000;

const $ = (selector, scope = document) => scope.querySelector(selector);
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const capitalised = (side) => side[0].toUpperCase() + side.slice(1);

/** The boards, by seat. */
const boards = Object.fromEntries(
  SIDES.map((side) => {
    const article = $(`[data-board="${side}"]`);
    const canvas = $("canvas", article);
    return [
      side,
      {
        article,
        canvas,
        context: canvas.getContext("2d"),
        pick: $(`#pick-${side}`),
        flip: $(".flip", article),
        count: $(".count", article),
        facts: $(".facts", article),
      },
    ];
  }),
);
const controls = {
  notice: $("#notice"),
  stage: $("#stage"),
  headline: $("#headline"),
  detail: $("#detail"),
  budget: $("#budget"),
  level: $("#level"),
  seed: $("#seed"),
  speed: $("#speed"),
  newMatch: $("#new-match"),
  play: $("#play"),
  step: $("#step"),
  seek: $("#seek"),
  log: $("#log"),
};

/** The components `run.mjs` prepared. */
let entries = [];
/** The match on the boards, or `null` before the first one. */
let match = null;
/** Bumped whenever a match is closed, so that its play loop stops. */
let generation = 0;

/** Reads the manifest and fills the seat pickers. */
async function loadManifest() {
  try {
    const response = await fetch(new URL("manifest.json", PREPARED));
    if (!response.ok) throw new Error(`the manifest is missing (${response.status})`);
    entries = (await response.json()).entries;
  } catch (error) {
    notice(
      `Nothing is prepared for this page yet. Run node tools/conformance/run.mjs in the repository, then reload. (${error.message})`,
      "bad",
    );
    return;
  }
  for (const side of SIDES) {
    boards[side].pick.replaceChildren(
      ...entries.map((entry) => new Option(`${entry.name}: ${entry.metadata.title}`, entry.id)),
    );
    const preferred = entries.find((entry) => entry.name === (side === "red" ? "release" : "fixture"));
    boards[side].pick.value = (preferred ?? entries[0]).id;
  }
  notice(`${entries.length} component${entries.length === 1 ? "" : "s"} prepared. Each seat gets its own instance.`);
  controls.stage.hidden = false;
  await newMatch();
}

function notice(text, tone = "") {
  controls.notice.textContent = text;
  controls.notice.dataset.tone = tone;
}

/** Adds a line to the move log and keeps its end in view. */
function log(text, tone = "") {
  const line = document.createElement("li");
  line.textContent = text;
  if (tone) line.className = tone;
  controls.log.append(line);
  controls.log.scrollTop = controls.log.scrollHeight;
}

/** Opens one instance per seat and shows the opening. */
async function newMatch() {
  await closeMatch();
  const id = generation;
  const seats = {};
  for (const side of SIDES) {
    const entry = entries.find((candidate) => candidate.id === boards[side].pick.value);
    const player = {};
    const seat = createSeat(side, player, undefined);
    const present = seat.present;
    seat.present = (width, height, rgba) => {
      present(width, height, rgba);
      paint(side, seat);
    };
    try {
      const instance = await open(new URL(entry.id, PREPARED).href, entry.id, seat.present);
      Object.assign(player, instance.game);
      seats[side] = { seat, player, entry, instance };
    } catch (error) {
      notice(`${capitalised(side)}: ${entry.name} could not be loaded. ${error.message}`, "bad");
      await closeMatch();
      return;
    }
    showFacts(side, entry);
  }
  const settings = { level: controls.level.value, seed: Number(controls.seed.value), budget: Number(controls.budget.value) };
  const started = performance.now();
  seats.red.player.init({ seat: "red", difficulty: settings.level, seed: settings.seed });
  seats.blue.player.init({ seat: "blue", difficulty: settings.level, seed: settings.seed });
  const initMs = performance.now() - started;
  const game = opening("red");
  match = {
    id,
    seats,
    settings,
    game,
    /** Every snapshot of the match so far, by revision. */
    snapshots: [game.state],
    /** The revision on the boards. */
    shown: 0,
    moveMs: { red: [], blue: [] },
    playing: false,
  };
  controls.log.replaceChildren();
  log(`new match: ${settings.budget} nodes per move, ${settings.level}, seed ${settings.seed}; both seats initialised in ${initMs.toFixed(0)} ms`);
  showRevision(0, [1000]);
  updateStatus();
}

/** Closes the match on the boards and stops its instances. */
async function closeMatch() {
  generation += 1;
  const closing = match;
  match = null;
  if (!closing) return;
  for (const side of SIDES) {
    closing.seats[side]?.instance.stop();
    release(closing.seats[side]?.entry.id);
  }
  controls.play.disabled = true;
  controls.step.disabled = true;
  controls.seek.disabled = true;
}

/** Draws one presented frame on the seat's board. */
function paint(side, seat) {
  const board = boards[side];
  const frame = seat.frames.at(-1);
  try {
    const image = new ImageData(new Uint8ClampedArray(frame.rgba.buffer, frame.rgba.byteOffset, frame.rgba.byteLength), frame.width, frame.height);
    board.context.putImageData(image, 0, 0);
  } catch (error) {
    seat.problems.push(`revision ${frame.revision}: the frame cannot be shown (${error.message})`);
  }
  const problems = seat.problems.length;
  board.count.textContent = `revision ${frame.revision} · ${seat.frames.length} frames${problems ? ` · ${problems} malformed` : ""}`;
  board.count.classList.toggle("bad", problems > 0);
}

/** The facts of a seat's component: its metadata, its hash and how fast it answers. */
function showFacts(side, entry) {
  const { metadata } = entry;
  const rows = [
    ["Title", metadata.title],
    ["Model", metadata.model],
    ["Code agent", metadata.codeAgent],
    ...(metadata.modelPlatform ? [["Model platform", metadata.modelPlatform]] : []),
    ["Versions", `game ${metadata.gameVersion}, engine ${metadata.engineVersion}`],
    ["Runtime", metadata.runtime],
    ["Rules", `${metadata.rulesId}`],
    ["SHA-256", entry.sha256],
  ];
  const facts = boards[side].facts;
  facts.replaceChildren(
    ...rows.flatMap(([term, value]) => {
      const dt = document.createElement("dt");
      dt.textContent = term;
      const dd = document.createElement("dd");
      dd.textContent = value;
      dd.title = value;
      return [dt, dd];
    }),
  );
}

/** Renders a revision on both boards, stepping it through `progress` values. */
function showRevision(revision, steps) {
  const current = match;
  const snapshot = current.snapshots[revision];
  current.shown = revision;
  for (const progress of steps) {
    for (const side of SIDES) {
      const seat = current.seats[side].seat;
      seat.at(revision);
      const started = performance.now();
      current.seats[side].player.render(toWire(snapshot), boards[side].flip.checked, progress);
      const ms = performance.now() - started;
      if (ms > RENDER_DEADLINE) {
        log(`revision ${revision}: ${side}'s board needed ${ms.toFixed(0)} ms to render`, "bad");
      }
    }
  }
}

/** Lets the side to play choose one move and commits it. */
function step() {
  const current = match;
  const state = current.game.state;
  const side = state.toPlay;
  const legal = legalMoves(state);
  const list = legal.map(({ src, dst }) => ({ src, dst }));
  const started = performance.now();
  let index;
  try {
    index = current.seats[side].player.chooseMove(toWire(state), list, current.settings.budget);
  } catch (error) {
    forfeitSeat(side, "trap", `its choose-move trapped (${error.message})`);
    return;
  }
  const ms = performance.now() - started;
  current.moveMs[side].push(ms);
  if (!Number.isInteger(index) || index < 0 || index >= legal.length) {
    forfeitSeat(side, "invalid-move", `index ${index} is outside its list of ${legal.length} moves`);
    return;
  }
  if (ms > MOVE_DEADLINE) {
    forfeitSeat(side, "timeout", `${ms.toFixed(0)} ms for one move`);
    return;
  }
  const move = legal[index];
  current.game = commit(current.game, move);
  current.snapshots.push(current.game.state);
  log(`${String(current.game.state.rev).padStart(3)}  ${capitalised(side)} ${move.src} → ${move.dst}   ${ms.toFixed(0)} ms`);
}

function forfeitSeat(side, reason, why) {
  const current = match;
  current.game = forfeit(current.game, side, reason);
  current.snapshots.push(current.game.state);
  log(`${String(current.game.state.rev).padStart(3)}  ${capitalised(side)} forfeits: ${why}`, "bad");
}

/** Plays moves until the match ends or the visitor pauses. */
async function play() {
  const current = match;
  if (!current || current.playing || current.game.state.status !== "playing") return;
  current.playing = true;
  updateStatus();
  const speed = SPEEDS[controls.speed.value];
  // Return from a replay to the live position.
  if (current.shown !== current.snapshots.length - 1) showRevision(current.snapshots.length - 1, speed.steps);
  while (current.playing && current.id === generation && current.game.state.status === "playing") {
    step();
    showRevision(current.snapshots.length - 1, speed.steps);
    updateStatus();
    if (current.game.state.status === "playing") await sleep(speed.pause);
  }
  current.playing = false;
  if (current.id === generation) updateStatus();
}

/** Jumps straight to a revision, as the Arena does when a visitor scrubs a replay. */
function seekTo(revision) {
  const current = match;
  if (!current) return;
  current.playing = false;
  showRevision(revision, [1000]);
  updateStatus();
  if (revision !== current.snapshots.length - 1) {
    controls.headline.textContent = `Replaying revision ${revision} of ${current.snapshots.length - 1}`;
  }
}

/** Describes the position on the boards and enables the controls that make sense. */
function updateStatus() {
  const current = match;
  if (!current) return;
  const state = current.game.state;
  if (state.status === "playing") {
    controls.headline.textContent = `${capitalised(state.toPlay)} to move`;
  } else if (state.status === "won") {
    controls.headline.textContent = `${capitalised(state.winner)} wins by ${state.reason}`;
  } else if (state.status === "drawn") {
    controls.headline.textContent = `Drawn: ${state.reason}`;
  } else {
    controls.headline.textContent = `${capitalised(state.winner)} wins: the other seat forfeited (${state.reason})`;
  }
  const slowest = SIDES.map((side) => Math.round(Math.max(0, ...current.moveMs[side])));
  controls.detail.textContent =
    `revision ${state.rev} · ${state.history.length} plies · ${current.settings.budget} nodes per move · ` +
    `slowest move red ${slowest[0]} ms, blue ${slowest[1]} ms`;
  controls.seek.max = String(current.snapshots.length - 1);
  controls.seek.value = String(current.shown);
  const playing = state.status === "playing";
  controls.seek.disabled = false;
  controls.play.disabled = !playing;
  controls.step.disabled = !playing || current.playing;
  controls.play.textContent = current.playing ? "Pause" : "Play";
}

// Wiring.
controls.newMatch.addEventListener("click", () => newMatch());
controls.play.addEventListener("click", () => {
  if (match?.playing) match.playing = false;
  else play();
});
controls.step.addEventListener("click", () => {
  const current = match;
  if (!current || current.game.state.status !== "playing") return;
  // A step from a replay returns to the live position first.
  if (current.shown !== current.snapshots.length - 1) {
    showRevision(current.snapshots.length - 1, [1000]);
  } else {
    step();
    showRevision(current.snapshots.length - 1, [1000]);
  }
  updateStatus();
});
controls.seek.addEventListener("input", () => seekTo(Number(controls.seek.value)));
for (const side of SIDES) {
  boards[side].flip.addEventListener("change", () => match && showRevision(match.shown, [1000]));
  boards[side].pick.addEventListener("change", () => notice("Press New match to seat the chosen components."));
}

loadManifest();
