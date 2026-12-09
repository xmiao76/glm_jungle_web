/**
 * Starts the game. The page loads the game's WebAssembly and hands it the few things a
 * page does better than WebAssembly: the loading screen, the engine's Web Worker, file
 * downloads and the clipboard. The other side of that hand-over is
 * `crates/jungle-app/src/bridge.rs`.
 */
import "./styles.css";
import init, { start_app } from "../generated/app/app.js";
import arenaWasmUrl from "../generated/components/arena.wasm?url";
import { keepBackdropPainted, paletteArrived } from "./backdrop";
import { componentBytes, messageOf } from "./bytes";
import { createEngineWorker } from "@engine-worker";

const loader = document.querySelector<HTMLElement>("#loader");
const backdrop = document.querySelector<HTMLCanvasElement>("#backdrop");
const stageLine = document.querySelector<HTMLElement>("#loader-stage");
const fill = document.querySelector<HTMLElement>("#loader-fill");

/** Tells the loading screen what the game is doing, and how far along it is. */
function loaderStage(stage: string, fraction?: number): void {
  if (stageLine) {
    stageLine.textContent = stage;
  }
  if (fill && typeof fraction === "number") {
    fill.style.width = `${Math.round(fraction * 100)}%`;
  }
}

/** Lets the loading screen go: the game's first screen is on the page. */
function loaderDone(): void {
  loaderStage("Ready", 1);
  loader?.classList.add("is-done");
}

/** Offers bytes to the visitor as a file with that name. */
function save(bytes: Uint8Array<ArrayBuffer>, name: string): void {
  const url = URL.createObjectURL(new Blob([bytes], { type: "application/wasm" }));
  const link = document.createElement("a");
  link.href = url;
  link.download = name;
  link.rel = "noopener";
  link.hidden = true;
  document.body.append(link);
  link.click();
  link.remove();
  // The download reads the file for a while after the click.
  setTimeout(() => URL.revokeObjectURL(url), 60_000);
}

/**
 * Puts text on the clipboard, and says whether it is there. Where the browser does not
 * let a page do that, which a page opened from the file system may find, the text is
 * offered in a prompt to copy from by hand, and the answer is that it was not copied.
 */
async function copy(text: string, report: (copied: boolean) => void): Promise<void> {
  try {
    await navigator.clipboard.writeText(text);
    report(true);
  } catch {
    window.prompt("Copy this SHA-256:", text);
    report(false);
  }
}

/**
 * Says on the loading screen that the game cannot start: its WebAssembly did not load,
 * or this browser cannot run it. The way out depends on where the page was opened.
 */
function loaderFailed(error: unknown): void {
  const fromFileSystem = document.location.protocol === "file:";
  const section = document.createElement("section");
  section.className = "loader__failure";
  section.setAttribute("role", "alert");
  const heading = document.createElement("h1");
  heading.textContent = "Jungle could not start";
  const advice = document.createElement("p");
  advice.textContent = fromFileSystem
    ? "Open release/index.html: it has the whole game in one file."
    : "The game's files are not all where the page expects them. Build the site again with npm run build.";
  const cause = document.createElement("pre");
  cause.textContent = messageOf(error);
  const retry = document.createElement("button");
  retry.type = "button";
  retry.className = "button button--primary";
  retry.textContent = "Try again";
  retry.addEventListener("click", () => location.reload());
  section.append(heading, advice, cause, retry);
  loader?.classList.remove("is-done");
  loader?.replaceChildren(section);
}

try {
  // The backdrop is no part of the game: should it fail, the page keeps its plain colour,
  // and the reason is on the console for whoever looks into it. It is not waited for.
  // Its palette comes from the page's stylesheet, which on a slow network can still be on
  // its way when this runs, and nothing of the game depends on it.
  if (backdrop) {
    void paletteArrived()
      .then(() => keepBackdropPainted(backdrop))
      .catch((error: unknown) => console.error(`The page could not draw its backdrop: ${messageOf(error)}.`));
  }
  if (typeof WebAssembly !== "object") {
    throw new Error("This browser cannot run WebAssembly.");
  }
  // The module is left to its glue to fetch, from where the build put it: beside this
  // script in a site that is served, and inside it, as a data URL, in a build that is one
  // file. Fetching it from there was tried in every browser the release was tried in.
  loaderStage("Loading the game", 0.12);
  await init();
  loaderStage("Drawing the board", 0.36);
  // The palette is the renderer's own, and the browser's chrome takes its darkest colour.
  // It can still be on its way, as it can for the backdrop; should it never come, the
  // chrome keeps the colour it chose itself.
  void paletteArrived().then(
    () => {
      const themeColor = document.createElement("meta");
      themeColor.name = "theme-color";
      themeColor.content = getComputedStyle(document.documentElement).getPropertyValue("--banner").trim();
      document.head.append(themeColor);
    },
    () => undefined,
  );
  start_app("root", {
    loaderStage,
    loaderDone,
    createWorker: createEngineWorker,
    arenaBytes(done: (bytes: Uint8Array) => void, failed: (message: string) => void): void {
      componentBytes(arenaWasmUrl).then(done, (error: unknown) => failed(messageOf(error)));
    },
    save,
    copy,
  });
} catch (error) {
  loaderFailed(error);
}
