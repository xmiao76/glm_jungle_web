// Builds the WebAssembly the page runs: the shell and the engine worker, with
// wasm-pack, and the palette its stylesheet loads, from the renderer's theme.
//
// The page also embeds the Arena component from generated/components/arena.wasm, which
// `buildComponents()` (tools/components.mjs) writes. Build that first after a change to
// the engine, the rules or the board art: the page would otherwise offer a component
// built before it.
//
// The binaries are optimised with the Binaryen the project pins (the `binaryen`
// dependency). wasm-pack runs whichever wasm-opt it finds first, and none when it finds
// none without saying so, which made the build depend on how it was started; so the
// project's tools come first on the PATH (see process.mjs), and the build stops unless
// wasm-pack says it ran that one.
import { existsSync, mkdirSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { projectTool, run } from "./process.mjs";

/**
 * Builds the palette and the page's WebAssembly into generated/.
 *
 * @param {{dev?: boolean, workerOnly?: boolean}} [options] `dev` builds without
 *   optimisations, for quick checks; `workerOnly` leaves the shell as it is.
 * @returns {Promise<void>}
 */
export async function buildPageWasm({ dev = false, workerOnly = false } = {}) {
  const version = JSON.parse(readFileSync("package.json", "utf8")).version;
  if (!readFileSync("Cargo.toml", "utf8").includes(`version = "${version}"`))
    throw Error("package.json and Rust workspace versions differ");

  /** Where the optimiser the project pins is. `undefined` when it is not installed. */
  const optimiser = projectTool("wasm-opt");
  if (!dev && !optimiser)
    throw Error(
      "No wasm-opt in node_modules/.bin: the page's WebAssembly would not be optimised with the Binaryen the project pins. Run npm install.",
    );

  mkdirSync("generated", { recursive: true });

  // The palette the page shares with the board art, written where styles.css loads it.
  await run("cargo", ["run", "-q", "-p", "jungle-render", "--bin", "palette"]);

  const arena = resolve("generated/components/arena.wasm");
  if (!existsSync(arena))
    throw Error(
      `No Arena component at ${arena} for the page to embed: run node tools/components.mjs first`,
    );

  /** The path as wasm-pack writes it, with every separator doubled. */
  const doubled = optimiser?.replaceAll("\\", "\\\\") ?? "";
  for (const name of workerOnly ? ["worker"] : ["worker", "app"]) {
    const said = await run("wasm-pack", [
      "build",
      `crates/jungle-${name}`,
      "--target",
      "web",
      "--out-dir",
      resolve(`generated/${name}`),
      "--out-name",
      name,
      dev ? "--dev" : "--release",
      "--locked",
    ]);
    // A debug build is not optimised on purpose.
    if (dev) continue;
    const plain = said.replaceAll(/\x1b\[[0-9;]*m/g, "");
    if (!plain.includes(`found wasm-opt at "${doubled}"`))
      throw Error(
        `wasm-pack did not run the optimiser the project pins (${optimiser}), so ${name} was built some other way. It said:\n${plain}`,
      );
  }
}
