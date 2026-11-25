// Makes sure the component tests have something to test: the release component and the
// fixture opponent exist, or are built from the current sources.
import { existsSync } from "node:fs";
import { resolve } from "node:path";
import { buildComponents } from "../../tools/components.mjs";
import { releaseFilename } from "../../tools/lib/identity.mjs";

/** The release component as the build writes it. */
export const releasePath = resolve("generated/components", releaseFilename());
/** The fixture opponent, committed with the conformance host. */
export const fixturePath = resolve("tools/conformance/fixture-opponent.wasm");

export default function setup() {
  if (!existsSync(releasePath) || !existsSync(fixturePath)) buildComponents();
}
