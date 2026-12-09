// The release in release/: that it is built from the sources around it, and that it is
// what the README says it is.
//
// The Arena takes exactly the file that is committed here, so the file is built once and
// committed. Whether it is still current cannot be seen in the file: a build on another
// machine, or at another path, gives other bytes for the same sources, because Rust
// writes source paths into what it builds and mixes the repository's location into its
// symbol names. So the build writes the digest of the sources it read into the README,
// and this works the digest out again for the sources as they are.
import { createHash } from "node:crypto";
import { readdirSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";
import { identity } from "../tools/lib/identity.mjs";
import { HASHES_FILE, README_BLOCK_END, README_BLOCK_START, SINGLE_FILE, sourceDigest } from "../tools/lib/release.mjs";

const FOLDER = "release";
const who = identity();
const sha256Of = (bytes: Buffer) => createHash("sha256").update(bytes).digest("hex");

describe("the release", () => {
  const readme = readFileSync("README.md", "utf8");
  const start = readme.indexOf(README_BLOCK_START);
  const end = readme.indexOf(README_BLOCK_END);
  const block = start >= 0 && end > start ? readme.slice(start, end) : "";
  /** What the row whose first cell is `label` says in its last cell. */
  const valueOf = (label: string) => {
    const row = block.split("\n").find((line) => line.startsWith(`| ${label} |`)) ?? "";
    return row.split("|").at(-2)?.trim() ?? "";
  };

  it("is built from the sources in the repository", () => {
    const recorded = /digest `([0-9a-f]{64})`/.exec(valueOf("Built from"))?.[1];
    expect(recorded, "the README's block of release facts names no digest of the sources").toBeDefined();
    expect(
      sourceDigest(),
      "the sources are not the ones the release was built from: run npm run build, and commit what it wrote",
    ).toBe(recorded);
  });

  it("holds the entrant, the single file and the list of hashes, and nothing else", () => {
    expect(readdirSync(FOLDER).sort()).toEqual([SINGLE_FILE, HASHES_FILE, who["release-filename"]].sort());
  });

  it("is recorded in SHA256.txt the way sha256sum reads it", () => {
    const lines = readFileSync(resolve(FOLDER, HASHES_FILE), "utf8").trimEnd().split("\n");
    const recorded = lines.map((line) => {
      const match = /^([0-9a-f]{64})  (\S.+)$/.exec(line);
      expect(match, `SHA256.txt has a line sha256sum would not read: ${line}`).not.toBeNull();
      return { hash: match![1], name: match![2] };
    });
    expect(recorded.map((entry) => entry.name).sort()).toEqual([SINGLE_FILE, who["release-filename"]].sort());
    for (const { hash, name } of recorded) {
      expect(hash, name).toBe(sha256Of(readFileSync(resolve(FOLDER, name))));
    }
  });

  it("has the sizes and hashes that the README's table records", () => {
    const rows: [string, string][] = [
      [`\`${who["release-filename"]}\` (the Arena entrant)`, who["release-filename"]],
      [`\`${SINGLE_FILE}\` (the whole game in one file)`, SINGLE_FILE],
    ];
    for (const [label, name] of rows) {
      const bytes = readFileSync(resolve(FOLDER, name));
      const row = block.match(new RegExp(`^\\| ${label.replaceAll(/[.*+?^${}()|[\]\\]/g, "\\$&")} \\| (\\d+) \\| \`([0-9a-f]{64})\` \\|$`, "m"));
      expect(row, `the README's table has no row for ${label}`).not.toBeNull();
      expect(Number(row![1]), `${name}: bytes`).toBe(bytes.length);
      expect(row![2], `${name}: SHA-256`).toBe(sha256Of(bytes));
    }
  });

  it("is released under the identity the identity module states", () => {
    const facts: [string, string][] = [
      ["Title", who.title],
      ["Model", who.model],
      ["Code agent", who["code-agent"]],
      ["Model platform", who["model-platform"]],
      ["Game version", who["game-version"]],
      ["Engine version", who["engine-version"]],
      ["Runtime", who.runtime],
      ["Rules", `${who["rules-id"]}, digest \`${who["rules-digest"]}\``],
      ["Repository", who["github-url"]],
    ];
    for (const [label, value] of facts) expect(valueOf(label), label).toBe(value);
  });
});
