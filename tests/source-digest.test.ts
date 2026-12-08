// The digest of the sources: what moves it and what does not. The release test asks
// whether the release was built from the sources as they are, and can only be trusted if
// this digest is the same for the same sources on every system, and different as soon as
// a file the build reads is different.
//
// It is tried on a small tree of its own, made for the purpose.
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import { sourceDigest, sourceFiles } from "../tools/lib/release.mjs";

/** The files the digest reads that stand alone, as `tools/lib/release.mjs` lists them. */
const ALONE = [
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
/** The trees it reads, each given one file. */
const TREES = ["crates/jungle-one/src", "rules", "src", "tools/lib", "wit"];
/** Below a tree the digest reads, but left out of the build. */
const LEFT_OUT = [
  "crates/jungle-one/tests/it.rs",
  "crates/jungle-one/examples/show.rs",
  "crates/jungle-one/benches/speed.rs",
  "crates/jungle-one/target/leftover",
  "src/node_modules/skip.js",
];

describe("the digest of the sources", () => {
  let root: string;

  /** Writes a file of the tree, making the folders on the way. */
  const put = (path: string, content: string | Uint8Array) => {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), content);
  };
  /** The digest before and after `path` was changed, with the file put back as it was. */
  const around = (path: string, content: string | Uint8Array) => {
    const before = sourceDigest(root);
    put(path, content);
    const after = sourceDigest(root);
    put(path, "one\n");
    return { before, after };
  };

  beforeAll(() => {
    root = mkdtempSync(join(tmpdir(), "jungle-sources-"));
    for (const path of [...ALONE, ...TREES.map((tree) => `${tree}/file`)]) put(path, "one\n");
    for (const path of LEFT_OUT) put(path, "not read\n");
  });
  afterAll(() => rmSync(root, { recursive: true, force: true }));

  it("reads the files that stand alone and what is below the trees, in a fixed order", () => {
    expect(sourceFiles(root)).toEqual([...ALONE, ...TREES.map((tree) => `${tree}/file`)].sort());
  });

  it("does not move with the line ends of a text file", () => {
    put("crates/jungle-one/src/file", "one\ntwo\nthree\n");
    const withLf = sourceDigest(root);
    put("crates/jungle-one/src/file", "one\r\ntwo\r\nthree\r\n");
    const withCrlf = sourceDigest(root);
    put("crates/jungle-one/src/file", "one\n");
    expect(withCrlf).toBe(withLf);
  });

  it("moves with a change to a file the build reads", () => {
    for (const path of ["wit/file", "src/file", "rules/file", "tools/lib/file", "Cargo.lock"]) {
      const { before, after } = around(path, "another thing\n");
      expect(after, path).not.toBe(before);
    }
  });

  it("does not move with a change to a file the build leaves out", () => {
    for (const path of LEFT_OUT) {
      const { before, after } = around(path, "changed after all\n");
      expect(after, path).toBe(before);
    }
  });

  it("takes a file that is not text as it is", () => {
    // A file with a NUL byte in it is not text. A CRLF in it is not a line end, and is kept.
    const { before, after } = around("src/file", Buffer.from([0, 1, 2, 13, 10]));
    expect(after).not.toBe(before);
    const crlf = around("src/file", Buffer.from([0, 1, 2, 13, 10])).after;
    const lf = around("src/file", Buffer.from([0, 1, 2, 10])).after;
    expect(crlf).not.toBe(lf);
  });

  it("is the same from a folder named with either separator", () => {
    expect(sourceDigest(root.replaceAll("\\", "/"))).toBe(sourceDigest(root));
  });
});
