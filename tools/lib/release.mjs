// What a release consists of, by name: the Arena entrant, the single-file page, their
// hashes, the digest of the sources they were built from, and the block the README shows
// for them.
//
// Every name and every identity value comes from the identity module
// (crates/jungle-identity): nothing here spells the model, the code agent, the platform
// or the version, so the files and the README cannot disagree with what the entrant
// reports through `info()`.
import { createHash } from "node:crypto";
import { readdirSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { identity } from "./identity.mjs";

/** The folder the release is written to, and the names in it. */
export const RELEASE_FOLDER = "release";
export const SINGLE_FILE = "index.html";
export const HASHES_FILE = "SHA256.txt";

/** Where the README's block of release facts begins and ends. */
export const README_BLOCK_START = "<!-- release:identity start -->";
export const README_BLOCK_END = "<!-- release:identity end -->";

/**
 * Where the files of a release are.
 *
 * @returns {{releaseFolder: string, component: string, page: string, hashes: string}}
 */
export function releasePaths() {
  return {
    releaseFolder: resolve(RELEASE_FOLDER),
    component: resolve(RELEASE_FOLDER, identity()["release-filename"]),
    page: resolve(RELEASE_FOLDER, SINGLE_FILE),
    hashes: resolve(RELEASE_FOLDER, HASHES_FILE),
  };
}

/**
 * The SHA-256 of bytes, in lower-case hex.
 *
 * @param {Uint8Array | Buffer} bytes
 * @returns {string}
 */
export function sha256(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}

/**
 * The text of `SHA256.txt`: one line per file, as `sha256sum` writes them.
 *
 * @param {{name: string, bytes: Uint8Array}[]} files
 * @returns {string}
 */
export function hashList(files) {
  return files.map((file) => `${sha256(file.bytes)}  ${file.name}\n`).join("");
}

/**
 * The block the README shows between its markers: the files of the release with their
 * sizes and hashes, the digest of the sources they were built from, and the identity
 * they are released under.
 *
 * @param {{component: {name: string, bytes: Uint8Array}, page: {name: string, bytes: Uint8Array}, sources: string}} built
 * @returns {string}
 */
export function readmeBlock({ component, page, sources }) {
  const who = identity();
  const code = (text) => "`" + String(text) + "`";
  const row = (cells) => `| ${cells.join(" | ")} |`;
  return [
    row(["Release file", "Bytes", "SHA-256"]),
    row(["---", "---:", "---"]),
    row([`${code(component.name)} (the Arena entrant)`, component.bytes.length, code(sha256(component.bytes))]),
    row([`${code(page.name)} (the whole game in one file)`, page.bytes.length, code(sha256(page.bytes))]),
    "",
    row(["Built from", `the sources of this repository, digest ${code(sources)}`]),
    "",
    row(["Identity", "Value"]),
    row(["---", "---"]),
    row(["Title", who.title]),
    row(["Model", who.model]),
    row(["Code agent", who["code-agent"]]),
    row(["Model platform", who["model-platform"]]),
    row(["Game version", who["game-version"]]),
    row(["Engine version", who["engine-version"]]),
    row(["Runtime", who.runtime]),
    row(["Rules", `${who["rules-id"]}, digest ${code(who["rules-digest"])}`]),
    row(["Repository", who["github-url"]]),
  ].join("\n");
}

/** The files the build reads that stand alone, as the repository refers to them. */
const SOURCE_FILES = [
  "Cargo.toml",
  "Cargo.lock",
  "rust-toolchain.toml",
  "package.json",
  "package-lock.json",
  "tsconfig.json",
  "vite.config.ts",
  "index.html",
  "tools/build.mjs",
  "tools/components.mjs",
  "tools/wasm-build.mjs",
];
/** The trees the build reads. There is no `public/` folder, whose files Vite would copy
 * into the site as they are: should one be added, it belongs here. */
const SOURCE_TREES = ["crates", "rules", "src", "wit", "tools/lib"];
/** Within a tree, the directories the build does not read: what cargo leaves out of a
 * build, and what it builds only to test or to show. */
const NOT_BUILT = ["benches", "examples", "node_modules", "target", "tests"];

/**
 * Every file below the folder `tree` of `root`, named as the repository refers to them,
 * in an order that is the same on every system.
 *
 * @param {string} root the folder the paths are read from
 * @param {string} tree the folder below it, relative to it
 */
function* filesBelow(root, tree) {
  const entries = readdirSync(`${root}/${tree}`, { withFileTypes: true });
  entries.sort((left, right) => (left.name < right.name ? -1 : 1));
  for (const entry of entries) {
    const path = `${tree}/${entry.name}`;
    if (entry.isDirectory()) {
      if (!NOT_BUILT.includes(entry.name)) yield* filesBelow(root, path);
    } else if (entry.isFile()) {
      yield path;
    }
  }
}

/**
 * Every file the build reads, in a fixed order, as the repository refers to them.
 *
 * @param {string} [root] where to read them from; the working folder by default
 * @returns {string[]}
 */
export function sourceFiles(root = ".") {
  const files = SOURCE_FILES.map((path) => path.replaceAll("\\", "/"));
  for (const tree of SOURCE_TREES) files.push(...filesBelow(root.replaceAll("\\", "/"), tree));
  return files.sort();
}

/**
 * A text file as bytes with every line end made LF, which is how a file is the same on a
 * system that checks out CRLF and one that checks out LF. Null for a file that is not
 * text, which is taken as it is.
 *
 * @param {Buffer} bytes
 * @returns {Buffer | null}
 */
function withLfLineEnds(bytes) {
  if (bytes.includes(0)) return null;
  let text;
  try {
    text = new TextDecoder("utf-8", { fatal: true }).decode(bytes);
  } catch {
    return null;
  }
  return Buffer.from(text.replaceAll("\r\n", "\n"));
}

/**
 * One digest for everything the build reads to make a release.
 *
 * The files of a release cannot be compared with a build made on another machine or at
 * another path: Rust writes source paths into what it builds, with the separators of the
 * system it ran on, and mixes the repository's location into its symbol names. Whether a
 * release is current is therefore asked of the sources, which are the same everywhere:
 * the build writes this digest into the README, and `tests/release.test.ts` works it out
 * again for the sources as they are.
 *
 * @param {string} [root] where the sources are; the working folder by default
 * @returns {string} the SHA-256 of the sources, in lower-case hex
 */
export function sourceDigest(root = ".") {
  const hash = createHash("sha256");
  const folder = root.replaceAll("\\", "/");
  for (const path of sourceFiles(folder)) {
    const bytes = readFileSync(`${folder}/${path}`);
    hash.update(`${path}\n`).update(withLfLineEnds(bytes) ?? bytes).update("\n");
  }
  return hash.digest("hex");
}

/**
 * The README with the block between its markers replaced. Throws when the README has
 * no markers to put the block between.
 *
 * @param {string} readme the README as it is
 * @param {string} block what goes between the markers
 * @returns {string} the README as it should be
 */
export function withReadmeBlock(readme, block) {
  const start = readme.indexOf(README_BLOCK_START);
  const end = readme.indexOf(README_BLOCK_END);
  if (start < 0 || end < 0 || end < start)
    throw Error(`the README needs the markers ${README_BLOCK_START} and ${README_BLOCK_END}, in that order`);
  return readme.slice(0, start + README_BLOCK_START.length) + "\n" + block + "\n" + readme.slice(end);
}
