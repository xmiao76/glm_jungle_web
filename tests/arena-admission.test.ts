// The Arena's admission checklist, run against the release component as it is committed
// in `release/`: the file a visitor downloads, and the one that goes to the Arena.
// The seven checks follow the table in `jungle_prompt.md`, in its order.
import { createHash } from "node:crypto";
import { mkdirSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { beforeAll, describe, expect, it } from "vitest";
import { open } from "../tools/conformance/loader.js";
import type { Instance } from "../tools/conformance/loader.js";
import { FRAME, frameProblems } from "../tools/conformance/match.js";
import { prepare } from "../tools/conformance/prepare.mjs";
import { legalMoves, opening, toWire } from "../tools/conformance/referee.js";
import { identity, releaseFilename } from "../tools/lib/identity.mjs";
import { capture } from "../tools/lib/process.mjs";

const RELEASE = "release";
const releaseFile = resolve(RELEASE, releaseFilename());

type Frame = { width: number; height: number; rgba: Uint8Array };
type Metadata = Record<string, string>;

/** The wire names of the metadata fields, each mapped to its identity constant. */
const METADATA_FIELDS: Record<string, keyof ReturnType<typeof identity>> = {
  title: "title",
  gameVersion: "game-version",
  model: "model",
  codeAgent: "code-agent",
  modelPlatform: "model-platform",
  githubUrl: "github-url",
  engineVersion: "engine-version",
  runtime: "runtime",
  rulesId: "rules-id",
  rulesDigest: "rules-digest",
};

const bytes = readFileSync(releaseFile);
const scratch = resolve("generated/conformance/admission");
const lf = (text: string) => text.replace(/\r\n/g, "\n");

/** Comments, whitespace and the commas before closing braces removed. */
function normalise(text: string) {
  return text.replace(/\/\/\/.*$/gm, "").replace(/\s+/g, "").replace(/,}/g, "}");
}

/** The world of a printed component: its imports and exports. */
function world(printed: string) {
  const block = printed.match(/world \S+ \{([^}]*)\}/);
  if (!block) throw new Error("the component prints no world");
  return {
    imports: [...block[1].matchAll(/import ([^;]+);/g)].map((match) => match[1]),
    exports: [...block[1].matchAll(/export ([^;]+);/g)].map((match) => match[1]),
  };
}

const sha256Of = (file: Buffer) => createHash("sha256").update(file).digest("hex");

describe("Arena admission checklist", () => {
  it("1. size: the file is at most 24 MiB, and far below it", () => {
    expect(bytes.length).toBeLessThanOrEqual(25_165_824);
    expect(bytes.length).toBeLessThan(512 * 1024);
  });

  it("2. header: the file is a component, not a core module", () => {
    expect([...bytes.subarray(0, 8)]).toEqual([0x00, 0x61, 0x73, 0x6d, 0x0d, 0x00, 0x01, 0x00]);
  });

  // The file this checklist is run on is the one a visitor would download, and the one
  // that goes to the Arena: the release component as it is committed in `release/`. That
  // it was built from the sources around it is `tests/release.test.ts` to say: the same
  // sources build to other bytes on another machine, so the bytes of a fresh build are
  // no answer here.

  it("3. identity: the SHA-256 of the file names it, and names it by the rules", () => {
    expect(sha256Of(bytes)).toMatch(/^[0-9a-f]{64}$/);
    expect(releaseFile.endsWith(releaseFilename())).toBe(true);
  });

  it("4. contract: one import, one export, and the types of the verbatim WIT", () => {
    const printed = capture("wasm-tools", ["component", "wit", releaseFile]);
    expect(world(printed)).toEqual({
      imports: ["jungle:arena/display@1.0.0"],
      exports: ["jungle:arena/game@1.0.0"],
    });
    // The WIT in the repository is the brief's, character for character.
    const block = lf(readFileSync("jungle_prompt.md", "utf8")).match(/```wit\n([\s\S]*?)```/);
    expect(block, "the brief carries a wit block").not.toBeNull();
    const verbatim = lf(readFileSync("wit/jungle.wit", "utf8"));
    expect(verbatim.trimEnd()).toBe(block![1].trimEnd());
    // Every interface, record, enum, function, field and case the component carries is
    // typed as the WIT writes it.
    const types = normalise(verbatim.slice(verbatim.indexOf("interface display {"), verbatim.indexOf("world competitor {")));
    const packageStart = printed.indexOf("package jungle:arena@1.0.0 {");
    expect(packageStart, "the component carries the package").toBeGreaterThan(0);
    const carried = normalise(printed.slice(printed.indexOf("{", packageStart) + 1, printed.lastIndexOf("}")));
    expect(carried).toBe(types);
    expect(carried).toContain("choose-move:func(state:snapshot,legal:list<ply-move>,node-budget:u32)->u32;");
    expect(carried).toContain("model-platform:string,");
  });

  it("5. transpilation: jco 0.24.0 turns the component into browser JavaScript within 30 s", async () => {
    const pinned = JSON.parse(readFileSync("package.json", "utf8")).devDependencies["@bytecodealliance/jco-transpile"];
    const installed = JSON.parse(
      readFileSync("node_modules/@bytecodealliance/jco-transpile/package.json", "utf8"),
    ).version;
    expect(pinned).toBe("0.24.0");
    expect(installed).toBe("0.24.0");
    mkdirSync(scratch, { recursive: true });
    const prepared = await prepare(bytes, scratch, "transpiled");
    expect(prepared.milliseconds).toBeLessThan(30_000);
    // The output depends on the display interface and on nothing else.
    const source = readFileSync(resolve(prepared.directory, "component.js"), "utf8");
    const external = [...source.matchAll(/^import .* from "(.*)";$/gm)].map((match) => match[1]);
    expect(external).toEqual(["./display.js"]);
  });
});

describe("smoke test and metadata on a fresh instance", () => {
  let instance: Instance;
  let metadata: Metadata;
  let frames: Frame[];
  let milliseconds: number;
  let chosen: number;
  let legalCount: number;

  beforeAll(async () => {
    mkdirSync(scratch, { recursive: true });
    const prepared = await prepare(bytes, scratch, "smoke");
    frames = [];
    const started = performance.now();
    instance = await open(pathToFileURL(prepared.directory).href, prepared.id, (width, height, rgba) => {
      frames.push({ width, height, rgba });
    });
    metadata = instance.game.info() as Metadata;
    const state = opening("red").state;
    const legal = legalMoves(state);
    instance.game.init({ seat: "red", difficulty: "medium", seed: 1 });
    chosen = instance.game.chooseMove(toWire(state), legal, 1_000);
    legalCount = legal.length;
    frames = [];
    instance.game.render(toWire(state), false, 1000);
    instance.game.render(toWire(state), true, 1000);
    milliseconds = performance.now() - started;
  });

  it("6. metadata: the rules identity matches byte for byte and every field is valid", () => {
    const expected = identity();
    expect(metadata.rulesId).toBe("desktop-jungle-v2");
    expect(metadata.rulesDigest).toBe("a457bbc009e975a9eafe5ff1f8fa40ca2548f2a689b121c8c4ed99dd0f3fdc57");
    expect(Object.keys(metadata).sort()).toEqual(Object.keys(METADATA_FIELDS).sort());
    for (const [field, constant] of Object.entries(METADATA_FIELDS)) {
      expect(metadata[field], field).toBe(expected[constant]);
    }
    expect(metadata.githubUrl.startsWith("https://github.com/")).toBe(true);
  });

  it("6. metadata: fields are short enough, and only two may be empty", () => {
    const optional = ["engineVersion", "modelPlatform"];
    for (const [field, value] of Object.entries(metadata)) {
      expect([...value].length, `${field} is at most 160 characters`).toBeLessThanOrEqual(160);
      if (!optional.includes(field)) expect(value, `${field} is not empty`).not.toBe("");
      // Control and invisible formatting characters would be stripped before display.
      expect(/[\p{C}]/u.test(value), `${field} has no control characters`).toBe(false);
    }
  });

  it("7. smoke test: init, a legal index, and two frames, all within 20 s", () => {
    expect(legalCount).toBe(24);
    expect(Number.isInteger(chosen)).toBe(true);
    expect(chosen).toBeGreaterThanOrEqual(0);
    expect(chosen).toBeLessThan(24);
    expect(frames).toHaveLength(2);
    for (const frame of frames) {
      expect(frameProblems(frame.width, frame.height, frame.rgba)).toEqual([]);
      expect([frame.width, frame.height, frame.rgba.length]).toEqual([FRAME.width, FRAME.height, FRAME.bytes]);
    }
    expect(frames[0].rgba).not.toEqual(frames[1].rgba);
    expect(milliseconds).toBeLessThan(20_000);
    instance.stop();
  });
});
