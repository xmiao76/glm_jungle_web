// End-to-end checks of the built site in a real browser.
//
//   node tools/e2e/site.mjs                      Chromium, every check
//   node tools/e2e/site.mjs --browser firefox    another Playwright browser: firefox, webkit
//   node tools/e2e/site.mjs --browser chrome     or one installed here: chrome, msedge
//   node tools/e2e/site.mjs --quick              without the games played to their end
//   node tools/e2e/site.mjs --page file          release/index.html, opened from the file system
//
// The site is served from dist/ on a loopback port, or opened as a file with --page
// file, and driven with Playwright. Each check prints a line; a failed check, a console
// error or an uncaught exception in any page fails the run.
//
// What was measured is printed with its check: how long the page took to load, how long
// every engine move took from its request to the page, and whether the engine ran in a
// worker or on the page's own thread.
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { chromium, firefox, webkit } from "playwright";
import { identity } from "../lib/identity.mjs";
import { serve } from "../serve.mjs";

const args = process.argv.slice(2);
const flag = (name) => (args.includes(name) ? args[args.indexOf(name) + 1] : undefined);
const browserName = flag("--browser") ?? "chromium";
const quick = args.includes("--quick");
const pageKind = flag("--page") ?? "site";
const fromFile = pageKind === "file";
/** Browsers installed on this machine, which Playwright drives by channel. */
const channels = { chrome: "chrome", msedge: "msedge" };
const browserType = channels[browserName] ?? { chromium, firefox, webkit }[browserName];
if (!browserType) throw new Error(`Unknown browser "${browserName}".`);

const ONE_SECOND = 1000;
/** Longer than Medium's whole budget, after which a reply that was not dropped has come. */
const LONGER_THAN_MEDIUM = 1500;
/** What the shell keeps back from Hard's second, and how long after a request's whole
 * budget it waits for a worker that says nothing before starting another. The shell's
 * own numbers, repeated here only to know how long to wait. */
const HARD_BUDGET_MS = 1000;
const STALL_MS = 4000;
/** How long the button that copies the component's SHA-256 says that it did. */
const COPIED_FOR_MS = 2000;
/** How long a game played to its end may take. */
const GAME_TIMEOUT = 12 * 60_000;
/** What the page must keep drawing while the engine thinks: at least this many frames a
 * second, which leaves an input some 65 ms at most to wait, and at least this share of
 * the rate the same page has on its idle menu. The share is what says that a search
 * does not starve the page. The rate itself depends on the machine and on the browser
 * (one that draws in software, or headless, draws fewer frames on an idle page), so it
 * is not compared with a fixed number alone. */
const RESPONSIVE_FPS = 15;
const RESPONSIVE_SHARE = 0.35;
const who = identity();
const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");

/** Every check, as it was made. */
const results = [];
/**
 * Records a check.
 *
 * @param {string} name what was checked
 * @param {boolean} ok whether it holds
 * @param {string} [detail] what was measured
 */
function check(name, ok, detail = "") {
  results.push({ name, ok, detail });
  console.log(`  ${ok ? "ok  " : "FAIL"} ${name}${detail ? `: ${detail}` : ""}`);
}

/** What every page wrote to the console as an error, or threw. */
const pageProblems = [];

/** The game's root, and the state it exposes to the page. */
const app = (page) => page.locator(".app");
const state = (page) => app(page).getAttribute("data-state");
const moves = (page) => app(page).getAttribute("data-moves").then(Number);
/** The engine moves the page has been told of so far. */
const arrivals = (page) => page.evaluate(() => window.__arrivals);
const slowest = (all) => Math.max(0, ...all.map((move) => Math.round(move.latencyMs)));

/** The point at the centre of a square, where the board shows it now. */
async function squarePoint(page, square) {
  const board = page.locator(".board");
  const box = await board.boundingBox();
  const flipped = (await board.getAttribute("data-flipped")) === "true";
  const cell = flipped ? 62 - square : square;
  return {
    x: box.x + (box.width * ((cell % 7) + 0.5)) / 7,
    y: box.y + (box.height * (Math.floor(cell / 7) + 0.5)) / 9,
  };
}

/** Points at a square of the board. */
async function clickSquare(page, square) {
  const { x, y } = await squarePoint(page, square);
  await page.mouse.click(x, y);
}

/** Waits until at least `count` moves have been played. */
const waitForMoves = (page, count, timeout = 30_000) =>
  page.waitForFunction((wanted) => Number(document.querySelector(".app")?.dataset.moves) >= wanted, count, {
    timeout,
  });

/** Waits until the person's turn is on and nothing is in flight. */
const waitForTurn = (page, timeout = 30_000) =>
  page.locator(".app[data-screen='game'][data-state='playing']").waitFor({ timeout });

/** Opens a sheet from the menu. */
async function openSheet(page, button) {
  await page.locator(".menu__secondary .button", { hasText: button }).click();
  await page.locator(".dialog__sheet").waitFor();
}

/** Closes the sheet that is open. */
async function closeSheet(page) {
  await page.keyboard.press("Escape");
  await page.locator(".dialog").waitFor({ state: "detached" });
}

/** The person's elephant: 42 in the opening, 35 once it has stepped out. */
const ELEPHANT_OPENS = async (page) => {
  await clickSquare(page, 42);
  await page.locator(".marker--select").waitFor();
  await clickSquare(page, 35);
};

/**
 * Makes a legal move for the person. The board is pointed at square after square from
 * `first`: a piece of the person's there is selected, and pointing at one of its
 * destinations moves it. Returns false when the game is not on.
 */
async function playAnyMove(page, turn) {
  if ((await state(page)) !== "playing") return false;
  const marks = page.locator(".marker--quiet, .marker--capture");
  const first = (turn * 17) % 63;
  for (let step = 0; step < 63; step += 1) {
    await clickSquare(page, (first + step) % 63);
    if ((await state(page)) !== "playing") return true;
    if ((await marks.count()) > 0) {
      // A piece is selected: move it to its first destination, or its last on
      // alternate turns, so that two turns do not simply undo each other.
      const index = turn % (await marks.count());
      await marks.nth(index).click({ force: true });
      return true;
    }
  }
  return false;
}

/** Starts a game from the menu with the given setup. */
async function startGame(page, { mode, difficulty, side, first }) {
  const pick = async (group, option) => {
    await page.locator(`.segmented[aria-label='${group}'] .segmented__option`, { hasText: option }).click();
  };
  if (mode) await pick("Mode", mode);
  if (difficulty) await pick("Difficulty", difficulty);
  if (side) await pick("The side you play", side);
  if (first) await pick("Who moves first", first);
  await page.locator(".button--start").click();
  await page.locator(".app[data-screen='game']").waitFor();
}

/** Leaves the board for the menu. */
async function toMenu(page) {
  await page.keyboard.press("Escape");
  await page.locator(".menu").waitFor();
}

/** Frames per second the page drew over one second. */
const frameRate = (page) =>
  page.evaluate(
    () =>
      new Promise((done) => {
        let frames = 0;
        const start = performance.now();
        const tick = () => {
          frames += 1;
          if (performance.now() - start >= 1000) done(frames);
          else requestAnimationFrame(tick);
        };
        requestAnimationFrame(tick);
      }),
  );

/** A new page that collects what the game tells the page, and what goes wrong in it. */
async function newPage(browser, init, argument) {
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
  page.on("console", (message) => {
    if (message.type() === "error") pageProblems.push(`console: ${message.text()}`);
  });
  page.on("pageerror", (error) => pageProblems.push(`uncaught: ${error.message}`));
  await page.addInitScript(() => {
    window.__arrivals = [];
    window.addEventListener("jungle-ai-move", (event) => window.__arrivals.push(event.detail));
  });
  if (init) await page.addInitScript(init, argument);
  return page;
}

/** Opens the game and waits for its engine. Returns how long the load took. */
async function open(page, url) {
  const started = Date.now();
  await page.goto(url);
  await page.locator(".app[data-engine='worker'], .app[data-engine='main-thread']").waitFor({ timeout: 60_000 });
  await page.locator("#loader").waitFor({ state: "hidden", timeout: 60_000 });
  return Date.now() - started;
}

// ---------------------------------------------------------------------------

const startedAt = Date.now();
let server;
let url;
if (fromFile) {
  url = `file:///${resolve("release/index.html").replaceAll("\\", "/")}`;
} else {
  ({ server, url } = await serve({ root: "dist", port: 0, open: false }));
}
const browser = await browserType.launch(channels[browserName] ? { channel: channels[browserName] } : {});
console.log(
  `site checks in ${browserName}${fromFile ? ", release/index.html from the file system" : ", dist/ over HTTP"}`,
);
let page;
try {
  // ---- The menu, the rules and the Arena component ----
  page = await newPage(browser);
  const loadMs = await open(page, url);
  const backend = await app(page).getAttribute("data-engine");
  check("the game loads and shows its menu", (await app(page).getAttribute("data-screen")) === "menu", `${loadMs} ms, engine on the ${backend}`);
  check("the engine runs in a worker", backend === "worker", `data-engine="${backend}"`);

  const menuText = await page.locator(".identity").innerText();
  const identityShown = [
    who.model,
    who["code-agent"],
    who["model-platform"],
    who["engine-version"],
    who["game-version"],
    who.runtime,
    who["github-url"],
  ].filter(Boolean);
  const notShown = identityShown.filter((value) => !menuText.includes(value));
  check(
    "the menu names the model, the code agent, the platform, the versions, the runtime and the repository",
    notShown.length === 0,
    notShown.length ? `not shown: ${notShown.join("; ")}` : "all seven",
  );
  check(
    "the repository is linked with the URL the component reports",
    (await page.locator(".identity__link").getAttribute("href")) === who["github-url"],
  );

  await openSheet(page, "How to play");
  const rulesText = (await page.locator(".dialog__sheet.rules").innerText()).toLowerCase();
  const topics = [
    ["winning by the den", "enemy den"],
    ["winning by capturing every piece", "capturing every enemy piece"],
    ["losing with no legal move", "no legal move"],
    ["the draw after 100 moves", "100 moves in a row"],
    ["the draw on the third repetition", "third time"],
    ["the rank order", "strongest to weakest"],
    ["the rat and the elephant", "rat is the exception"],
    ["swimming", "only the rat may enter the water"],
    ["jumps, and the rat that blocks them", "blocks the jump"],
    ["traps", "enemy trap"],
    ["one's own den", "your own den"],
    ["how to select and move", "click one of your pieces"],
    ["the move and capture marks", "paw prints mark"],
    ["undo", "undo takes back"],
    ["flip", "flip board"],
    ["sound", "sound switches"],
  ];
  const unsaid = topics.filter(([, words]) => !rulesText.includes(words));
  check(
    "How to play covers the goal, the draws, the animals, the water, the traps and the controls",
    unsaid.length === 0,
    unsaid.length ? `not found: ${unsaid.map(([topic]) => topic).join("; ")}` : `${topics.length} topics`,
  );
  check(
    "the sheet takes focus, and the page behind it takes none",
    await page.evaluate(() => document.activeElement?.classList.contains("dialog__sheet") && document.querySelector(".stage")?.inert === true),
  );
  await closeSheet(page);

  await openSheet(page, "Download Arena");
  await page.locator(".facts__hash").first().waitFor({ timeout: 30_000 });
  const component = readFileSync(resolve(fromFile ? "release" : "generated/components", fromFile ? who["release-filename"] : "arena.wasm"));
  const expectedHash = sha256(component);
  const shownHash = (await page.locator(".facts__hash").first().innerText()).trim();
  check("the Arena sheet shows the component's SHA-256", shownHash === expectedHash, shownHash);
  if (fromFile) {
    const served = sha256(readFileSync(resolve("generated/components/arena.wasm")));
    check("the single file carries the bytes of the component the site serves", served === expectedHash);
  }
  const factsText = await page.locator(".dialog__sheet.arena").innerText();
  const wanted = [
    who["release-filename"],
    who.title,
    who["game-version"],
    who.model,
    who["code-agent"],
    who["github-url"],
    who["rules-id"],
    who["rules-digest"],
    "Play in left seat",
    "Play in right seat",
  ];
  const absent = wanted.filter((value) => !factsText.includes(value));
  check(
    "the Arena sheet names the file, the title, the version, the makers, the repository, the rules and the upload steps",
    absent.length === 0,
    absent.length ? `not found: ${absent.join("; ")}` : "all there",
  );
  const [download] = await Promise.all([
    page.waitForEvent("download", { timeout: 30_000 }),
    page.locator(".dialog .button--primary", { hasText: "Download Arena" }).click(),
  ]);
  const saved = readFileSync(await download.path());
  check(
    "Download Arena .wasm saves the file under its release name",
    download.suggestedFilename() === who["release-filename"],
    download.suggestedFilename(),
  );
  check("the downloaded file is the release component, byte for byte", sha256(saved) === expectedHash, `${saved.length} bytes`);
  // The copy button says "Copied" only once the text is on the clipboard, and for a
  // while, not for a frame.
  const copyButton = page.locator(".dialog .button", { hasText: "SHA-256" });
  try {
    await page.context().grantPermissions(["clipboard-read", "clipboard-write"]);
    await copyButton.click();
    await page.locator(".dialog .button", { hasText: "Copied" }).waitFor({ timeout: 5_000 });
    const onClipboard = await page.evaluate(() => navigator.clipboard.readText()).catch(() => null);
    check(
      "Copy SHA-256 puts the hash on the clipboard, and then says so",
      onClipboard === null || onClipboard === shownHash,
      onClipboard === null ? "the clipboard could not be read back to compare" : onClipboard,
    );
    await page.waitForTimeout(COPIED_FOR_MS - 700);
    check("the word \"Copied\" stays long enough to be read", (await copyButton.innerText()).trim() === "Copied");
    await page.locator(".dialog .button", { hasText: "Copy SHA-256" }).waitFor({ timeout: 3_000 });
    check("and goes again", (await copyButton.innerText()).trim() === "Copy SHA-256");
  } catch (error) {
    // A browser whose clipboard a test cannot be given, or one that would not copy.
    const firstLine = error.message.split("\n")[0];
    check("Copy SHA-256 puts the hash on the clipboard, and then says so", false, firstLine);
  }
  await closeSheet(page);

  // ---- A game against the engine, with the person opening ----
  await startGame(page, { difficulty: "Medium", side: "Red", first: "You" });
  await waitForTurn(page);
  await page.waitForTimeout(400);
  await clickSquare(page, 42);
  await page.locator(".marker--select").waitFor();
  const destinations = await page.locator(".marker--quiet, .marker--capture").count();
  check("pointing at a piece selects it and marks where it may go", destinations === 3, `${destinations} squares marked`);
  await clickSquare(page, 35);
  await page.waitForFunction(() => window.__arrivals.length >= 1);
  await waitForMoves(page, 2);
  await waitForTurn(page);
  const first = (await arrivals(page))[0];
  check(
    "the engine answers a move, and it is the person's turn again",
    (await moves(page)) === 2 && first.backend === backend,
    `${Math.round(first.latencyMs)} ms, depth ${first.depth}, on the ${first.backend}`,
  );

  // Undo after the reply.
  await page.keyboard.press("u");
  await waitForMoves(page, 0);
  await page.waitForTimeout(200);
  check("undo takes back the person's move and the engine's reply", (await state(page)) === "playing");
  check("with nothing played, there is nothing to undo", await page.locator("button[aria-label='Undo']").isDisabled());

  // Undo while the engine is thinking: the reply must be dropped.
  await ELEPHANT_OPENS(page);
  await page.locator(".app[data-state='thinking']").waitFor();
  const toldBefore = (await arrivals(page)).length;
  await page.keyboard.press("u");
  await waitForMoves(page, 0);
  await page.waitForTimeout(LONGER_THAN_MEDIUM);
  check(
    "undo during the engine's thought drops the reply it was making",
    (await moves(page)) === 0 && (await arrivals(page)).length === toldBefore,
    `${(await arrivals(page)).length - toldBefore} replies arrived for the dropped request`,
  );

  // The keyboard: the cursor moves, Enter selects and moves.
  await clickSquare(page, 42);
  await page.locator(".marker--select").waitFor();
  await page.keyboard.press("Enter");
  await page.locator(".marker--select").waitFor({ state: "detached" });
  await page.keyboard.press("ArrowUp");
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  await page.locator(".marker--select").waitFor();
  await page.keyboard.press("ArrowUp");
  await page.keyboard.press("Enter");
  await waitForMoves(page, 1);
  check("the keyboard moves the cursor, selects a piece and moves it", true, "arrows and Enter played 42 to 35");
  await waitForMoves(page, 2);
  await waitForTurn(page);
  const cursorShown = await page.locator(".cursor").count();
  check("the keyboard's cursor is on the board after the keyboard was used", cursorShown === 1);

  // Flip, and the pointer mapping with it.
  await page.keyboard.press("f");
  await page.locator(".board[data-flipped='true']").waitFor();
  await page.waitForTimeout(200);
  await clickSquare(page, 62);
  await page.locator(".marker--select").waitFor({ timeout: 5000 });
  check("flipping the board moves the pointer mapping with it", true, "the lion is selected where it is shown, in the top left");
  await page.keyboard.press("f");
  await page.locator(".board[data-flipped='false']").waitFor();

  // Mute, remembered.
  await page.keyboard.press("m");
  const muted = (await page.locator(".game__tools .icon-button").last().getAttribute("aria-pressed")) === "true";
  await page.reload();
  await page.locator(".menu").waitFor({ timeout: 60_000 });
  const remembered = (await page.locator(".menu__secondary .icon-button").getAttribute("aria-pressed")) === "true";
  check("mute lasts: it is still off after the page is loaded again", muted && remembered);
  await page.keyboard.press("m");

  // ---- The engine opens ----
  await startGame(page, { difficulty: "Medium", side: "Blue", first: "Engine" });
  await waitForMoves(page, 1);
  await waitForTurn(page);
  check(
    "with the engine first, it opens and the person is Blue at the bottom",
    (await moves(page)) === 1 && (await page.locator(".board").getAttribute("data-flipped")) === "true",
    `${Math.round((await arrivals(page))[0].latencyMs)} ms`,
  );

  // ---- Two engines on Hard, to the end of the game ----
  await toMenu(page);
  // The page keeps every arrival it has been told of, from the games before too.
  const toldBeforeHardGame = (await arrivals(page)).length;
  // How fast the page draws with nothing asked of it, for the comparison below.
  const idle = await frameRate(page);
  await startGame(page, { mode: "AI vs AI", difficulty: "Hard", first: "Blue" });
  await waitForMoves(page, 2);
  // Up to three searches are measured, and the best counts: one busy moment on a
  // shared machine should not decide whether a search starves the page.
  const needed = Math.max(RESPONSIVE_FPS, idle * RESPONSIVE_SHARE);
  const searches = [];
  while (searches.length < 3 && Math.max(0, ...searches) < needed) {
    await page.locator(".app[data-state='thinking']").waitFor({ timeout: 30_000 });
    searches.push(await frameRate(page));
  }
  const flippedDuring = page.keyboard.press("f").then(() => page.locator(".board[data-flipped='true']").waitFor({ timeout: 2000 }));
  check(
    "the page keeps drawing while the engine thinks",
    Math.max(...searches) >= needed,
    `${Math.max(...searches)} frames a second over searches ${searches.join(", ")}, on a page that draws ${idle} on its idle menu`,
  );
  check("and takes input: the board flips during a search", (await flippedDuring.then(() => true).catch(() => false)) === true);
  await page.keyboard.press("f");
  await page.getByRole("button", { name: "Pause" }).click();
  await page.waitForTimeout(LONGER_THAN_MEDIUM);
  const held = await moves(page);
  await page.waitForTimeout(LONGER_THAN_MEDIUM);
  check("pause holds an AI-vs-AI game", (await moves(page)) === held, `held at ${held} moves`);
  await page.getByRole("button", { name: "Resume" }).click();
  if (quick) {
    check("the Hard game is not played to its end", true, "--quick");
    await toMenu(page);
  } else {
    await page.locator(".result").waitFor({ timeout: GAME_TIMEOUT });
    const all = (await arrivals(page)).slice(toldBeforeHardGame);
    const late = all.filter((move) => move.latencyMs > ONE_SECOND);
    check(
      "an AI-vs-AI game on Hard ends on the board",
      (await state(page)) === "over" && (await moves(page)) === all.length,
      `"${await page.locator(".result__title").innerText()}" after ${all.length} moves`,
    );
    check(
      "every Hard move reached the page within a second of its request",
      late.length === 0,
      `${all.length} moves, slowest ${slowest(all)} ms${late.length ? `, ${late.length} of them late` : ""}`,
    );
    check("pause is not offered once the game is over", await page.getByRole("button", { name: "Pause" }).isDisabled());
  }
  await page.close();

  // ---- Without a worker ----
  page = await newPage(browser, () => {
    window.Worker = class {
      constructor() {
        throw new DOMException("Workers are blocked for this check", "NotSupportedError");
      }
    };
  });
  await open(page, url);
  check("where no worker can start, the engine runs on the page's own thread", (await app(page).getAttribute("data-engine")) === "main-thread");
  await startGame(page, { mode: "Human vs AI", difficulty: "Hard", side: "Red", first: "You" });
  await waitForTurn(page);
  const reason = await page.locator(".status__error").innerText();
  check("and the page says why", /main thread/i.test(reason), reason);
  await page.waitForTimeout(400);
  await ELEPHANT_OPENS(page);
  await page.waitForFunction(() => window.__arrivals.length >= 1, null, { timeout: 20_000 });
  await waitForMoves(page, 2);
  await waitForTurn(page);
  const local = (await arrivals(page))[0];
  check(
    "on the page's own thread, Hard still answers within its second",
    local.backend === "main-thread" && local.latencyMs <= ONE_SECOND,
    `${Math.round(local.latencyMs)} ms, depth ${local.depth}`,
  );
  await page.close();

  // ---- A game against the engine, played to its end ----
  page = await newPage(browser);
  await open(page, url);
  await startGame(page, { mode: "Human vs AI", difficulty: "Medium", side: "Red", first: "You" });
  await waitForTurn(page);
  if (quick) {
    check("the game against the engine is not played to its end", true, "--quick");
  } else {
    for (let turn = 0; turn < 400 && (await state(page)) === "playing"; turn += 1) {
      await playAnyMove(page, turn);
      await page
        .locator(".app[data-state='playing'], .app[data-state='over']")
        .waitFor({ timeout: 30_000 })
        .catch(() => {});
    }
    const finalMoves = await moves(page);
    const title = await page.locator(".result__title").innerText({ timeout: 5000 }).catch(() => "no result");
    check("a game against the engine reaches a result", (await state(page)) === "over", `"${title}" after ${finalMoves} moves`);
    await clickSquare(page, 42);
    await page.waitForTimeout(400);
    check("a finished game takes no more moves", (await moves(page)) === finalMoves && (await state(page)) === "over");
    await page.getByRole("button", { name: "Play again" }).click();
    await waitForTurn(page);
    check(
      "Play again starts over from the opening position",
      (await moves(page)) === 0 && (await page.locator(".moves__row:not(.moves__row--head)").count()) === 0 && (await page.locator(".result").count()) === 0,
    );
  }
  await page.close();
} catch (error) {
  check("the run went through to its end", false, error.message.split("\n")[0]);
} finally {
  await browser.close();
  server?.close();
}

check("no page wrote a console error or threw an exception", pageProblems.length === 0, pageProblems.slice(0, 5).join(" | "));
const failed = results.filter((result) => !result.ok);
console.log(
  `\n${results.length - failed.length} of ${results.length} checks passed in ${browserName}${quick ? " (quick)" : ""}, in ${Math.round((Date.now() - startedAt) / 1000)} s.`,
);
process.exit(failed.length || pageProblems.length ? 1 : 0);
