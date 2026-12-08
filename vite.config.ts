import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";

export default defineConfig(({ mode }) => {
  // One file: nothing may be left beside it, so every asset is inlined, the script is
  // one piece, and the stylesheet one. `tools/lib/singlefile.mjs` then puts the script
  // and the stylesheet into the page itself, and checks that nothing else is left.
  //
  // What that does to the page's parts:
  //
  // - The WebAssembly of the page and of the engine worker is fetched by the glue
  //   wasm-bindgen generates, from the URL it finds beside its script. Inlined, that
  //   URL is a data URL inside the script, so each module is in the file once.
  // - The engine worker is started from inside the page, as a classic script. A site
  //   that is served starts it from a file of its own, as a module script. Which of the
  //   two entries the page imports is decided here, once; both have the same shape.
  const oneFile = mode === "singlefile";
  return {
    // Everything the page loads is relative to the page, so the site works from any path.
    base: "./",
    server: {
      // The development server watches only what the page is made of. Left to itself it
      // would watch everything under the repository, Rust's build output among it: tens
      // of thousands of files, which made the server slow to answer. The Rust sources
      // are watched by tools/dev.mjs, which builds them and tells the page to load again.
      watch: {
        ignored: ["**/crates/**", "**/dist/**", "**/docs/**", "**/generated/**", "**/release/**", "**/results/**", "**/target/**"],
      },
    },
    resolve: {
      alias: {
        "@engine-worker": fileURLToPath(
          new URL(oneFile ? "./src/engineWorkerInPage.ts" : "./src/engineWorkerFile.ts", import.meta.url),
        ),
      },
    },
    build: {
      target: "es2022",
      sourcemap: false,
      assetsInlineLimit: oneFile ? () => true : 4096,
      cssCodeSplit: !oneFile,
      rollupOptions: oneFile ? { output: { inlineDynamicImports: true } } : {},
      // The page carries its WebAssembly in the script, which makes the script large.
      chunkSizeWarningLimit: 5000,
    },
    worker: {
      // A module script in a file of its own; a classic script, which is what a file
      // made on the fly has to be, in one file. See `src/engineWorkerInPage.ts`.
      format: oneFile ? ("iife" as const) : ("es" as const),
    },
  };
});
