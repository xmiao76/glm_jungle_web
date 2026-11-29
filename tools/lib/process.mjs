import { spawn, spawnSync } from "node:child_process";
import { existsSync } from "node:fs";
import { createInterface } from "node:readline";
import { delimiter, resolve } from "node:path";

// The project's own tools come first for everything the scripts run. `npm run` puts
// node_modules/.bin on the PATH; a script started with `node` does not have it, and a
// build must not depend on how it was started. wasm-pack, for one, runs whichever
// wasm-opt it finds first, and none at all when it finds none, without saying so.
const projectTools = resolve("node_modules/.bin");
process.env.PATH = `${projectTools}${delimiter}${process.env.PATH ?? ""}`;

/**
 * Runs a command with its output shown as it comes, and throws with the command and
 * its status when it fails.
 *
 * @param {string} command the program to run
 * @param {string[]} args its arguments
 * @param {{ cwd?: string }} [options]
 * @returns {Promise<string>} everything the command printed
 */
export function run(command, args, { cwd } = {}) {
  return new Promise((done, fail) => {
    const child = spawn(command, args, { stdio: ["inherit", "pipe", "pipe"], windowsHide: true, cwd });
    let printed = "";
    // Line by line, so that what is shown keeps coming while the command runs.
    const follow = (from, to) => {
      createInterface({ input: from, crlfDelay: Infinity }).on("line", (line) => {
        printed += `${line}\n`;
        to.write(`${line}\n`);
      });
    };
    follow(child.stdout, process.stdout);
    follow(child.stderr, process.stderr);
    child.on("error", (error) => fail(new Error(`Could not start ${command}: ${error.message}`)));
    child.on("close", (code) => {
      if (code === 0) done(printed);
      else fail(new Error(`${command} ${args.join(" ")} failed with status ${code}`));
    });
  });
}

/**
 * Runs a command and returns what it printed, or throws with what it printed on failure.
 *
 * @param {string} command the program to run
 * @param {string[]} args its arguments
 * @returns {string} standard output, without trailing whitespace
 */
export function capture(command, args) {
  const result = spawnSync(command, args, { encoding: "utf8", windowsHide: true });
  if (result.error) throw new Error(`Could not start ${command}: ${result.error.message}`);
  if (result.status !== 0) {
    throw new Error(`${command} ${args.join(" ")} failed:\n${result.stderr}`.trim());
  }
  return result.stdout.trim();
}

/**
 * The project's own copy of a tool that `npm install` put in node_modules/.bin, if it is
 * there.
 *
 * @param {string} name the tool, such as `wasm-opt`
 * @returns {string | undefined} its path
 */
export function projectTool(name) {
  const path = resolve(projectTools, process.platform === "win32" ? `${name}.cmd` : name);
  return existsSync(path) ? path : undefined;
}
