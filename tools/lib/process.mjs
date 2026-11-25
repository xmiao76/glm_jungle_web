import { spawnSync } from "node:child_process";

/**
 * Runs a command with its output shown, and throws with the command and its status
 * when it fails.
 *
 * @param {string} command the program to run
 * @param {string[]} args its arguments
 * @param {{ cwd?: string }} [options]
 */
export function run(command, args, { cwd } = {}) {
  const result = spawnSync(command, args, { stdio: "inherit", windowsHide: true, cwd });
  if (result.error) throw new Error(`Could not start ${command}: ${result.error.message}`);
  if (result.status !== 0) {
    throw new Error(`${command} ${args.join(" ")} failed with status ${result.status}`);
  }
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
