import { capture } from "./process.mjs";

let cached;

/**
 * The identity module's constants and the names derived from them, exactly as the Rust
 * build reads them. The Node tooling never spells the model, the code agent, the
 * platform or the version itself.
 *
 * @returns {{
 *   title: string,
 *   "game-version": string,
 *   model: string,
 *   "code-agent": string,
 *   "model-platform": string,
 *   "github-url": string,
 *   "engine-version": string,
 *   runtime: string,
 *   "rules-id": string,
 *   "rules-digest": string,
 *   "release-filename": string,
 *   "rules-profile-sha256": string,
 * }}
 */
export function identity() {
  cached ??= JSON.parse(capture("cargo", ["run", "-q", "-p", "jungle-identity"]));
  return cached;
}

/**
 * The release filename: `<model>-<code-agent>[-<model-platform>]-<version>.wasm`.
 *
 * @returns {string}
 */
export function releaseFilename() {
  return identity()["release-filename"];
}
