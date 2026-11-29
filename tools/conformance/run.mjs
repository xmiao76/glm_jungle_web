#!/usr/bin/env node
// The conformance host on the command line.
//
//   node tools/conformance/run.mjs
//       Prepares the release component and the fixture opponent for the browser host
//       (host.html), then plays the brief's matches in Node: the release as Red, as Blue
//       and against itself. Writes the frames and a summary to generated/conformance/run.
//
//   node tools/conformance/run.mjs --match a.wasm b.wasm [--budget N] [--level L] [--seed S]
//       One match, the first file as Red.
//
//   node tools/conformance/run.mjs --prepare a.wasm [b.wasm ...]
//       Only prepares components for the browser host.
//
// Every match uses the independent referee in referee.js and gives each seat its own
// instance, exactly as the Arena does.
import { createHash } from "node:crypto";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { basename, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { matchFrames, saveFrames } from "./evidence.mjs";
import { open, release } from "./loader.js";
import { collectSettled, playMatch } from "./match.js";
import { mount } from "./mount.mjs";
import { prepare } from "./prepare.mjs";
import { toWire } from "./referee.js";
import { releaseFilename } from "../lib/identity.mjs";

const ROOT = "generated/conformance/run";
const RELEASE = resolve("generated/components", releaseFilename());
const FIXTURE = resolve("tools/conformance/fixture-opponent.wasm");
/** The progress values a revision is rendered at, as the Arena steps through them. */
const STEPS = [333, 667, 1000];
/** The Arena's default node budget and the seed of the brief's matches. */
const DEFAULTS = { budget: 20_000, level: "medium", seed: 20_261_120 };

const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");

/** Reads `--name value` and `--name a b c` options. */
function parseArgs(argv) {
  const options = { _: [] };
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg.startsWith("--")) {
      const name = arg.slice(2);
      const values = [];
      while (argv[index + 1] && !argv[index + 1].startsWith("--")) values.push(argv[++index]);
      options[name] = values.length === 1 ? values[0] : values;
    } else {
      options._.push(arg);
    }
  }
  return options;
}

/**
 * Prepares a component for the browser host and reads its metadata.
 *
 * @param {Uint8Array} bytes
 * @param {string} name
 * @returns {Promise<object>} the manifest entry of the component
 */
async function prepareForHost(bytes, name) {
  const prepared = await prepare(bytes, ROOT, name);
  const instance = await open(pathToFileURL(prepared.directory).href, prepared.id, () => {});
  const metadata = instance.game.info();
  instance.stop();
  release(prepared.id);
  return {
    id: prepared.id,
    name,
    directory: prepared.directory.replaceAll("\\", "/"),
    sha256: sha256(bytes),
    bytes: bytes.length,
    transpileMs: Math.round(prepared.milliseconds),
    metadata,
  };
}

/**
 * Plays one match and keeps its frames.
 *
 * @param {string} name
 * @param {Uint8Array} redBytes the component that plays Red
 * @param {Uint8Array} blueBytes the component that plays Blue
 * @param {"red" | "blue"} filmed the seat whose board is kept
 * @param {{ budget: number, level: string, seed: number }} options
 * @returns {Promise<object>} the summary of the match
 */
async function runMatch(name, redBytes, blueBytes, filmed, options) {
  const settled = collectSettled(STEPS.length);
  const mountSeat = (side, bytes) =>
    mount({
      bytes,
      side,
      root: ROOT,
      tag: `${name}-${side}`,
      onFrame: side === filmed ? settled.onFrame : undefined,
    });
  const red = await mountSeat("red", redBytes);
  const blue = await mountSeat("blue", blueBytes);
  const started = performance.now();
  const result = await playMatch({ red: red.seat, blue: blue.seat, ...options, steps: STEPS });
  const seconds = (performance.now() - started) / 1000;
  const mine = filmed === "red" ? red : blue;
  const frames = await matchFrames({
    result,
    render: (snapshot, flipped, progress = 1000) => {
      mine.seat.player.render(toWire(snapshot), flipped, progress);
      return mine.seat.frames.at(-1);
    },
    settled: settled.settled,
  });
  const saved = await saveFrames(resolve(ROOT, "frames"), frames, `${name}-`);
  red.stop();
  blue.stop();
  const { state } = result;
  return {
    name,
    result: {
      status: state.status,
      winner: state.winner,
      reason: state.reason,
      revisions: state.history.length,
      forfeited: result.forfeited,
    },
    seconds: Number(seconds.toFixed(1)),
    slowestMoveMs: Math.round(Math.max(0, ...result.revisions.map((revision) => revision.ms))),
    slowCalls: result.slow.length,
    frames: result.frames,
    malformedFrames: result.problems.length,
    savedFrames: saved,
    seeksMatchLiveFrame: frames.every((frame) => frame.matchesLive !== false),
  };
}

/** One line per match, for the console. */
function line(summary) {
  const { result } = summary;
  const outcome =
    result.status === "won"
      ? `${result.winner} wins by ${result.reason}`
      : result.status === "drawn"
        ? `drawn by ${result.reason}`
        : `${result.winner} wins: opponent forfeited (${result.reason})`;
  const marks = [
    summary.result.forfeited === null,
    summary.malformedFrames === 0,
    summary.slowCalls === 0,
    summary.seeksMatchLiveFrame,
  ];
  const verdict = marks.every(Boolean) ? "PASS" : "FAIL";
  return `${verdict}  ${summary.name.padEnd(15)} ${String(result.revisions).padStart(3)} plies  ${outcome.padEnd(34)} slowest move ${String(summary.slowestMoveMs).padStart(4)} ms  ${summary.seconds}s`;
}

async function main() {
  const args = parseArgs(process.argv.slice(2));
  mkdirSync(ROOT, { recursive: true });

  if (args.prepare) {
    const files = [].concat(args.prepare);
    const entries = [];
    for (const file of files) {
      const entry = await prepareForHost(new Uint8Array(readFileSync(file)), basename(file, ".wasm"));
      entries.push(entry);
      console.log(`prepared ${file} as ${entry.id} (${entry.metadata.title})`);
    }
    writeManifest(entries);
    console.log(`browser host: node tools/serve.mjs --root . , then open /tools/conformance/host.html`);
    return;
  }

  if (args.match) {
    const [red, blue] = [].concat(args.match);
    if (!red || !blue) throw new Error("--match needs two components: the one playing Red, then Blue");
    const summary = await runMatch(
      "match",
      new Uint8Array(readFileSync(red)),
      new Uint8Array(readFileSync(blue)),
      "red",
      { ...DEFAULTS, ...pick(args, ["budget", "level", "seed"]) },
    );
    console.log(line(summary));
    if (args.json) console.log(JSON.stringify(summary, null, 2));
    return;
  }

  const options = { ...DEFAULTS, ...pick(args, ["budget", "level", "seed"]) };
  const release = new Uint8Array(readFileSync(RELEASE));
  const fixture = new Uint8Array(readFileSync(FIXTURE));
  const manifest = [
    await prepareForHost(release, "release"),
    await prepareForHost(fixture, "fixture"),
  ];
  writeManifest(manifest);
  console.log(`release: ${manifest[0].metadata.title}  ${manifest[0].bytes} bytes  sha256 ${manifest[0].sha256}`);
  console.log(`fixture: ${manifest[1].metadata.title}`);
  console.log(`match settings: ${options.level}, seed ${options.seed}, ${options.budget} nodes, 5 s per move\n`);

  const summaries = [];
  summaries.push(await runMatch("as-red", release, fixture, "red", options));
  summaries.push(await runMatch("as-blue", fixture, release, "blue", options));
  summaries.push(await runMatch("against-itself", release, release, "red", options));
  for (const summary of summaries) console.log(line(summary));

  writeFileSync(
    resolve(ROOT, "summary.json"),
    `${JSON.stringify({ settings: options, release: manifest[0], matches: summaries }, null, 2)}\n`,
  );
  const failed = summaries.some((summary) => !line(summary).startsWith("PASS"));
  console.log(`\nframes and summary: ${ROOT}/`);
  process.exitCode = failed ? 1 : 0;
}

/** The options named in `names` that the command line set. */
function pick(args, names) {
  const picked = {};
  for (const name of names) {
    if (args[name] !== undefined) picked[name] = name === "level" ? args[name] : Number(args[name]);
  }
  return picked;
}

function writeManifest(entries) {
  writeFileSync(
    resolve(ROOT, "manifest.json"),
    `${JSON.stringify({ generatedAt: new Date().toISOString(), entries }, null, 2)}\n`,
  );
}

main().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
