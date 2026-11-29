// Builds the two WebAssembly components from their core modules.
//
//   node tools/components.mjs          the release build
//   node tools/components.mjs --dev    a debug build, for quick local checks
//
// The release component is written to generated/components/<release filename>, and
// the same bytes again to generated/components/arena.wasm: the page embeds them under
// that name, which does not change with the identity. The fixture opponent of the
// conformance host is written next to the host, because an independent reviewer needs
// it without a Rust toolchain.
import { copyFileSync, mkdirSync, statSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { identity } from "./lib/identity.mjs";
import { capture, run } from "./lib/process.mjs";

const TARGET = "wasm32-unknown-unknown";
const dev = process.argv.includes("--dev");

/**
 * Wraps a core module into a component and checks that it offers exactly the contract.
 *
 * @param {string} core the core module
 * @param {string} out where the component is written
 * @returns {Promise<number>} the component's size in bytes
 */
async function component(core, out) {
  await run("wasm-tools", ["component", "new", core, "-o", out]);
  const wit = capture("wasm-tools", ["component", "wit", out]);
  const imports = [...wit.matchAll(/^\s*import (.*);$/gm)].map((match) => match[1]);
  const exports = [...wit.matchAll(/^\s*export (.*);$/gm)].map((match) => match[1]);
  const expectedImport = "jungle:arena/display@1.0.0";
  const expectedExport = "jungle:arena/game@1.0.0";
  if (imports.join() !== expectedImport || exports.join() !== expectedExport) {
    throw new Error(
      `${out} must import only ${expectedImport} and export only ${expectedExport}; ` +
        `it imports ${JSON.stringify(imports)} and exports ${JSON.stringify(exports)}`,
    );
  }
  return statSync(out).size;
}

/**
 * Builds both components from the current sources.
 *
 * @returns {Promise<{release: string, releaseSize: number, embedded: string, fixture: string, fixtureSize: number, profile: string}>}
 */
export async function buildComponents() {
  await run("cargo", [
    "build",
    ...(dev ? [] : ["--release"]),
    "--locked",
    "--target",
    TARGET,
    "-p",
    "jungle-arena",
    "-p",
    "jungle-fixture",
  ]);
  const profile = dev ? "debug" : "release";
  const modules = `target/${TARGET}/${profile}`;
  const release = resolve("generated/components", identity()["release-filename"]);
  // What the page embeds and offers for download: the release component's own bytes.
  const embedded = resolve("generated/components/arena.wasm");
  const fixture = resolve("tools/conformance/fixture-opponent.wasm");
  mkdirSync(dirname(release), { recursive: true });
  mkdirSync(dirname(fixture), { recursive: true });
  const releaseSize = await component(`${modules}/jungle_arena.wasm`, release);
  const fixtureSize = await component(`${modules}/jungle_fixture.wasm`, fixture);
  copyFileSync(release, embedded);
  return { release, releaseSize, embedded, fixture, fixtureSize, profile };
}

if (process.argv[1]?.replaceAll("\\", "/").endsWith("/tools/components.mjs")) {
  const built = await buildComponents();
  const kib = (bytes) => `${(bytes / 1024).toFixed(1)} KiB`;
  console.log(`release component: ${built.release} (${kib(built.releaseSize)}, ${built.profile})`);
  console.log(`for the page:      ${built.embedded} (the same bytes)`);
  console.log(`fixture opponent:  ${built.fixture} (${kib(built.fixtureSize)})`);
}
