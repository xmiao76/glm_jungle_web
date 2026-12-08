// The one release command.
//
//   node tools/build.mjs            or: npm run build
//
// It makes everything that is released, from the current sources:
//
//   dist/                            the site: many files, to be served over HTTP
//   release/<release filename>.wasm  the Arena entrant
//   release/index.html               the whole game in one file, which plays from the
//                                    file system and offers that entrant for download
//   release/SHA256.txt               the hashes of the two files in release/
//
// and rewrites the README's block of release facts from the identity module and from
// the files just built, so that nothing about the release is typed by hand.
//
// The order is the order of dependence: the rules profile is checked against its digest
// first; the Arena components are built before the page, which embeds one of them; the
// single file is built last, and checked for what it must carry.
//
// It uploads and deploys nothing.
import { copyFileSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { buildComponents } from "./components.mjs";
import { identity } from "./lib/identity.mjs";
import { run } from "./lib/process.mjs";
import {
  SINGLE_FILE,
  hashList,
  readmeBlock,
  releasePaths,
  sha256,
  sourceDigest,
  withReadmeBlock,
} from "./lib/release.mjs";
import { singleFileHtml } from "./lib/singlefile.mjs";
import { buildPageWasm } from "./lib/wasm.mjs";

/** Where the single-file build is made before it is put together. Git ignores it. */
const STAGING = resolve("generated/single");
const SITE = resolve("dist");

/** A step of the build, said as it starts. @param {string} what @returns {void} */
function step(what) {
  console.log(`\n— ${what}`);
}

/** Runs one of the project's own tools with Node: no shell, so no `.cmd` shim is needed. */
const node = (tool, args) => run(process.execPath, [resolve("node_modules", tool), ...args]);

const started = Date.now();
const who = identity();
const paths = releasePaths();

step("the rules profile against its digest");
const profile = readFileSync("rules/desktop-jungle-v2.json");
if (sha256(profile) !== who["rules-digest"])
  throw Error(
    `rules/desktop-jungle-v2.json hashes to ${sha256(profile)}, not to the rules digest ${who["rules-digest"]}`,
  );

step("the Arena components");
const components = await buildComponents();

step("the page's WebAssembly");
await buildPageWasm();

step("the TypeScript");
await node("typescript/bin/tsc", ["--noEmit"]);

step("the site, in dist/");
await node("vite/bin/vite.js", ["build", "--emptyOutDir"]);

step("the single file");
// Built into a folder of its own, so that the site is left as it was built.
await node("vite/bin/vite.js", ["build", "--mode", "singlefile", "--outDir", STAGING, "--emptyOutDir"]);
const html = singleFileHtml(STAGING);
// The page carries the entrant's own bytes, for its download: they are in the page as
// the same file has them.
const component = readFileSync(components.release);
if (!html.includes(component.toString("base64")))
  throw Error("the single file does not carry the Arena component's bytes, so it could not offer it for download");
rmSync(STAGING, { recursive: true, force: true });

step(`the release, in ${paths.releaseFolder}/`);
mkdirSync(paths.releaseFolder, { recursive: true });
copyFileSync(components.release, paths.component);
// The page says on its first line what it is, so that nobody mistakes it for a page to edit.
const notice =
  "<!-- One file with the whole game in it, made by tools/build.mjs. There is nothing to edit here: change the sources and build again. -->\n";
writeFileSync(paths.page, html.replace(/^(!doctype html>\s*)/i, (_, doctype) => `${doctype}${notice}`));
const files = [
  { name: who["release-filename"], bytes: readFileSync(paths.component) },
  { name: SINGLE_FILE, bytes: readFileSync(paths.page) },
];
writeFileSync(paths.hashes, hashList(files));

step("the README's block of release facts");
const readme = "README.md";
if (!existsSync(readme)) throw Error(`there is no ${readme} to write the release facts into`);
writeFileSync(
  readme,
  withReadmeBlock(
    readFileSync(readme, "utf8"),
    readmeBlock({ component: files[0], page: files[1], sources: sourceDigest() }),
  ),
);

const kib = (bytes) => `${(bytes / 1024).toFixed(1)} KiB`;
console.log("");
for (const file of files) console.log(`${sha256(file.bytes)}  ${file.name}  (${kib(file.bytes.length)})`);
console.log(`\nthe site is in ${SITE}; the release is in ${paths.releaseFolder}/; nothing was uploaded or deployed`);
console.log(`built in ${Math.round((Date.now() - started) / 1000)} s`);
