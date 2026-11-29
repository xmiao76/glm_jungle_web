// The frames that show a match on a board, kept as PNG files for the release evidence.
// Node only.
import { mkdir } from "node:fs/promises";
import { resolve } from "node:path";
import { writePng } from "./png.mjs";
import { replay } from "./referee.js";

/**
 * A frame kept as evidence.
 * @typedef {object} EvidenceFrame
 * @property {string} EvidenceFrame.file the file name, without extension
 * @property {string} EvidenceFrame.what what the frame shows
 * @property {import("./match.js").Frame} EvidenceFrame.frame
 * @property {boolean | null} EvidenceFrame.matchesLive whether it equals the frame the
 *   live match showed; `null` for a frame the live match never showed
 */

/**
 * The frames worth keeping from a played match, each drawn with `render` as a seek
 * would draw it: straight to a revision, with nothing before it.
 *
 * @param {object} match
 * @param {import("./match.js").MatchResult} match.result the played match
 * @param {(snapshot: import("./referee.js").Snapshot, flipped: boolean, progress?: number) => import("./match.js").Frame} match.render
 *   draws one frame and returns the frame the component presented
 * @param {Map<number, import("./match.js").Frame>} match.settled the frames the live match showed, by revision
 * @returns {Promise<EvidenceFrame[]>}
 *   `matchesLive` is `null` for a frame the live match never showed
 */
export async function matchFrames({ result, render, settled }) {
  const { firstSide } = result.state;
  const history = result.state.history.map(({ src, dst }) => [src, dst]);
  const at = (revision) => replay(firstSide, history.slice(0, revision)).state;
  const sameImage = (a, b) => Buffer.from(a.rgba).equals(Buffer.from(b.rgba));
  /** @type {EvidenceFrame[]} */
  const frames = [];
  const seek = (file, what, revision, flipped) => {
    const frame = render(at(revision), flipped);
    const live = flipped ? undefined : settled.get(revision);
    frames.push({ file, what, frame, matchesLive: live ? sameImage(frame, live) : null });
  };
  seek("opening", "the opening", 0, false);
  seek("opening-flipped", "the opening seen from the other side", 0, true);
  for (const what of ["jump", "capture"]) {
    const first = result.revisions.find((revision) => revision[what]);
    if (first) seek(what, `the first ${what}`, first.rev, false);
  }
  // The last snapshot carries the result, whether the match ended on the board or by forfeit.
  const { rev } = result.state;
  const frame = render(result.state, false);
  const live = settled.get(rev);
  frames.push({
    file: "terminal",
    what: `the result: ${result.state.reason}`,
    frame,
    matchesLive: live ? sameImage(frame, live) : null,
  });
  return frames;
}

/**
 * Writes frames as PNG files.
 *
 * @param {string} directory
 * @param {{ file: string, frame: import("./match.js").Frame }[]} frames
 * @param {string} [prefix] goes in front of every file name
 * @returns {Promise<string[]>} the paths written
 */
export async function saveFrames(directory, frames, prefix = "") {
  await mkdir(directory, { recursive: true });
  const written = await Promise.all(
    frames.map(async ({ file, frame }) => {
      const path = resolve(directory, `${prefix}${file}.png`);
      await writePng(path, frame.width, frame.height, frame.rgba);
      return path;
    }),
  );
  return written;
}
