// End-to-end checks of the built site in a real browser.
//
//   node tools/e2e/site.mjs                      Chromium, every check
//   node tools/e2e/site.mjs --browser firefox    another Playwright browser: firefox, webkit
//   node tools/e2e/site.mjs --browser chrome     or one installed here: chrome, msedge
//   node tools/e2e/site.mjs --quick              without the games played to their end
//   node tools/e2e/site.mjs --page file          release/index.html, opened from the file system
//   node tools/e2e/site.mjs --at https://…       a site that is served already, such as the
//                                                published one: the checks after deploying
//
// The site is served from dist/ on a loopback port, or opened as a file with --page
// file, and driven with Playwright. Each check prints a line; a failed check, a console
// error or an uncaught exception in any page fails the run.
//
// What was measured is printed with its check: how long the page took to load, how long
// every engine move took from its request to the page, and whether the engine ran in a
// worker or on the page's own thread.
//
// Which thread the engine runs on is the browser's to allow. In a site that is served a
// worker is always possible, and demanded. On a page opened from the file system it is
// recorded with the results instead: what is demanded there is that the game goes on
// either way.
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
/** A site that is served already, such as the published one: `--at https://…`. */
const address = flag("--at");
/** Browsers installed on this machine, which Playwright drives by channel: it starts
 * Chrome and Edge through its Chromium type, with the channel named. */
const channels = { chrome: "chrome", msedge: "msedge" };
const browserType = { chromium, firefox, webkit }[channels[browserName] ? "chromium" : browserName];
if (!browserType) throw new Error(`Unknown browser "${browserName}".`);
const launchOptions = channels[browserName] ? { channel: channels[browserName] } : {};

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
/** What the page must keep drawing while the engine thinks on the page's own thread.
 * That engine takes a slice of every frame by design, so the share above is no measure
 * there; the floor is. It is the lower one of the two, with room under what is measured:
 * WebKit, as Playwright builds it on Windows, paints the whole window in software, and
 * reads 14 to 16 frames a second on that path, on a loopback port as on the published
 * site. Twelve leaves an input some 85 ms at most to wait. */
const OWN_THREAD_FPS = 12;
/** How long a page's stylesheet is held back, to have it arrive after the page's script
 * has started. */
const STYLESHEET_LATE_MS = 2500;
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

/** How many pages have been opened, so that a problem can be laid at the right one. */
let pagesOpened = 0;

/** A new page that collects what the game tells the page, and what goes wrong in it. */
async function newPage(browser, init, argument) {
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
  const number = ++pagesOpened;
  /** Records what went wrong in this page, and says so at once, where in the run it did. */
  const problem = (what) => {
    pageProblems.push(`${what} (page ${number})`);
    console.log(`      problem on page ${number}: ${what}`);
  };
  page.on("console", (message) => {
    if (message.type() !== "error") return;
    // Where the browser lays the message, when it says: a bare "Failed to load resource"
    // says nothing else, and the place is what tells which resource it was.
    const { url } = message.location();
    problem(`console: ${message.text()}${url ? ` (at ${url.slice(0, 110)})` : ""}`);
  });
  page.on("pageerror", (error) => problem(`uncaught: ${error.message}`));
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
} else if (address) {
  url = address;
} else {
  ({ server, url } = await serve({ root: "dist", port: 0, open: false }));
}
const browser = await browserType.launch(launchOptions);
console.log(
  `site checks in ${browserName} ${browser.version()}${fromFile ? ", release/index.html from the file system" : address ? `, at ${address}` : ", dist/ over HTTP"}`,
);
let page;
/** Where the engine ran on an ordinary page in this browser: "worker" or "main-thread". */
let backend;
try {
  // ---- The menu, the rules and the Arena component ----
  page = await newPage(browser);
  const loadMs = await open(page, url);
  backend = await app(page).getAttribute("data-engine");
  check("the game loads and shows its menu", (await app(page).getAttribute("data-screen")) === "menu", `${loadMs} ms, engine on the ${backend}`);
  if (fromFile) {
    // Which thread the engine gets on a page opened from the file system is for the
    // browser to allow, so it is recorded here, not demanded. What is demanded is that
    // the game goes on either way, which every check below asks of it.
    check(
      `recorded: on a page opened from the file system, the engine runs ${backend === "worker" ? "in a worker" : "on the page's own thread"}`,
      true,
      `data-engine="${backend}"`,
    );
  } else {
    check("the engine runs in a worker", backend === "worker", `data-engine="${backend}"`);
  }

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
  // What the component's bytes should be: as the site's build wrote them, for a site
  // served here; as committed in release/, for the single file and for a site that is
  // served already, where nothing else is at hand to compare with.
  const committed = resolve("release", who["release-filename"]);
  const component = readFileSync(fromFile || address ? committed : resolve("generated/components/arena.wasm"));
  const expectedHash = sha256(component);
  const shownHash = (await page.locator(".facts__hash").first().innerText()).trim();
  check("the Arena sheet shows the component's SHA-256", shownHash === expectedHash, shownHash);
  if (fromFile) {
    const served = sha256(readFileSync(resolve("generated/components/arena.wasm")));
    check("the single file carries the bytes of the component the site serves", served === expectedHash);
  } else if (!address) {
    // The production build, served on a loopback port: what it offers for download is
    // the file that was committed for the Arena.
    check("the site offers for download the component committed in release/", sha256(readFileSync(committed)) === expectedHash, expectedHash);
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
  // while, not for a frame. It is found by what it does, which does not change when
  // its label does.
  const copyButton = page.locator('.dialog .button[title^="Put the component"]');
  // Where the browser will not let a page copy, the page offers the text to copy by hand.
  let offeredByHand = false;
  page.once("dialog", async (dialog) => {
    offeredByHand = true;
    await dialog.dismiss();
  });
  try {
    await page.context().grantPermissions(["clipboard-read", "clipboard-write"]);
  } catch {
    // A browser whose clipboard a test cannot be given. Whether the page may copy is
    // then left to the browser's own rule, which the check below goes along with.
  }
  await copyButton.click();
  await page.waitForTimeout(400);
  const label = (await copyButton.innerText()).trim();
  if (offeredByHand) {
    check(
      "where the browser will not copy, the page offers the hash to copy by hand, and the button does not say it copied",
      label !== "Copied",
      label,
    );
  } else {
    check("Copy SHA-256 says that it copied", label === "Copied", label);
    const onClipboard = await page.evaluate(() => navigator.clipboard.readText()).catch(() => null);
    check(
      "and the hash is on the clipboard",
      onClipboard === null || onClipboard === shownHash,
      onClipboard === null ? "this browser does not let the test read the clipboard back to compare" : onClipboard,
    );
    // How long the word stays, from the moment it is seen to the moment it is gone.
    const shownSince = Date.now();
    let stayed = 0;
    while (stayed < 6_000 && (await copyButton.innerText()).trim() === "Copied") {
      await page.waitForTimeout(100);
      stayed = Date.now() - shownSince;
    }
    check(
      "the word stays long enough to be read, and then goes",
      stayed >= COPIED_FOR_MS - 900 && stayed <= COPIED_FOR_MS + 1_500 && (await copyButton.innerText()).trim() !== "Copied",
      `${stayed} ms`,
    );
  }
  await closeSheet(page);

  // ---- A game against the engine, with the person opening ----
  await startGame(page, { difficulty: "Medium", side: "Red", first: "You" });
  await waitForTurn(page);
  if (backend !== "worker") {
    // Where the browser gave the page no worker, the page has to say so on its own.
    const unstarted = await page.locator(".status__error").innerText();
    check("where the browser gives no worker, the page says why the engine is not in one", /main thread/i.test(unstarted), unstarted);
  }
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

  // ---- Without a worker: the engine on the page's own thread ----
  page = await newPage(browser, () => {
    window.Worker = class {
      constructor() {
        throw new DOMException("Workers are blocked for this check", "NotSupportedError");
      }
    };
  });
  await open(page, url);
  check(
    "where no worker can start, the engine runs on the page's own thread",
    (await app(page).getAttribute("data-engine")) === "main-thread",
  );
  const idleHere = await frameRate(page);
  await startGame(page, { mode: "Human vs AI", difficulty: "Hard", side: "Red", first: "You" });
  await waitForTurn(page);
  const reason = await page.locator(".status__error").innerText();
  check("and the page says why", /main thread/i.test(reason), reason);
  await page.waitForTimeout(400);
  await ELEPHANT_OPENS(page);
  await page.locator(".app[data-state='thinking']").waitFor();
  // The search runs on this very thread, in slices: meanwhile the page has to keep
  // drawing, and to take what the person does.
  const localFrames = await frameRate(page);
  check(
    "while the engine thinks on the page's own thread, the page keeps drawing",
    localFrames >= OWN_THREAD_FPS,
    `${localFrames} frames a second over the search, on a page that draws ${idleHere} on its idle menu`,
  );
  await waitForMoves(page, 2, 20_000);
  await waitForTurn(page, 20_000);
  // Five moves more, each of which has to be answered on time.
  for (let turn = 0; turn < 5 && (await state(page)) === "playing"; turn += 1) {
    const before = await moves(page);
    await playAnyMove(page, turn);
    if (turn === 0) {
      await page.locator(".app[data-state='thinking']").waitFor({ timeout: 10_000 });
      const flipped = page
        .keyboard.press("f")
        .then(() => page.locator(".board[data-flipped='true']").waitFor({ timeout: 2_000 }))
        .then(
          () => true,
          () => false,
        );
      check("and takes input: the board flips while the engine thinks on it", (await flipped) === true);
      await page.keyboard.press("f");
      await page.locator(".board[data-flipped='false']").waitFor();
    }
    await waitForMoves(page, before + 2, 20_000);
    await waitForTurn(page, 20_000);
  }
  const localAll = await arrivals(page);
  const localLate = localAll.filter((move) => move.latencyMs > ONE_SECOND || move.backend !== "main-thread");
  check(
    "on the page's own thread, every Hard move comes within its second",
    localAll.length >= 4 && localLate.length === 0,
    `${localAll.length} moves, slowest ${slowest(localAll)} ms${localLate.length ? `, ${localLate.length} of them late or from elsewhere` : ""}`,
  );
  await page.close();

  // ---- A stylesheet that arrives after the script ----
  // The backdrop takes its colours from the palette in the page's stylesheet. On a
  // network slower than a loopback port, the script can start before that stylesheet has
  // come into effect. In WebKit the backdrop then stayed undrawn and the page logged an
  // error: that was found on the published site. Here the stylesheet is held back, so
  // that it happens every time. In the single file the stylesheet is inside the page,
  // and nothing can be held back; that the backdrop is drawn is still checked.
  page = await newPage(browser);
  // Only where there is a stylesheet to hold back. In the single file there is none, and
  // routing is not turned on there for its own sake either: under Playwright's request
  // interception, WebKit fails to load a worker made from a `blob:` URL, which is how the
  // single file starts its engine. The page then falls back to its own thread, as it
  // should, and WebKit logs the load it was kept from making.
  if (!fromFile) {
    await page.route("**/*.css", async (route) => {
      await new Promise((done) => setTimeout(done, STYLESHEET_LATE_MS));
      await route.continue();
    });
  }
  await open(page, url);
  // A canvas that was never drawn on reads as clear.
  const backdropDrawn = await page
    .waitForFunction(
      () => {
        const canvas = document.querySelector("#backdrop");
        const centre = canvas.getContext("2d").getImageData(Math.floor(canvas.width / 2), Math.floor(canvas.height / 2), 1, 1);
        return centre.data[3] === 255;
      },
      null,
      { timeout: 15_000 },
    )
    .then(
      () => true,
      () => false,
    );
  check(
    fromFile
      ? "the single file, with its stylesheet inside it, draws its backdrop"
      : "a stylesheet that arrives late costs no error, and the backdrop is drawn once it has",
    backdropDrawn,
    backdropDrawn ? "" : "the backdrop stayed clear",
  );
  await page.close();

  // ---- Leaving, or starting over, while the engine thinks ----
  page = await newPage(browser);
  await open(page, url);
  await startGame(page, { mode: "Human vs AI", difficulty: "Medium", side: "Red", first: "You" });
  /** What cuts the search short, and which turn's move is played before it. */
  const interruptions = [
    [
      "Escape to the menu",
      async () => {
        await page.keyboard.press("Escape");
        await startGame(page, { mode: "Human vs AI", difficulty: "Medium", side: "Red", first: "You" });
      },
      0,
    ],
    [
      "New game",
      async () => {
        await page.getByRole("button", { name: "New game" }).click();
      },
      7,
    ],
  ];
  for (const [what, interrupt, turn] of interruptions) {
    await waitForTurn(page);
    await page.waitForTimeout(200);
    // The person moves, and the engine starts thinking about its answer…
    await playAnyMove(page, turn);
    await page.locator(".app[data-state='thinking']").waitFor({ timeout: 10_000 });
    // …which is cut short.
    await interrupt();
    await waitForTurn(page);
    const told = (await arrivals(page)).length;
    await page.waitForTimeout(LONGER_THAN_MEDIUM);
    const stale = (await arrivals(page)).length - told;
    check(
      `${what} during a search leaves a fresh game, and no stale move follows`,
      (await moves(page)) === 0 && stale === 0,
      `${await moves(page)} moves, ${stale} moves arrived for the game left behind`,
    );
    await playAnyMove(page, turn + 3);
    await waitForMoves(page, 2, 20_000);
    await waitForTurn(page, 20_000);
    check(
      "and the engine answers the next move once",
      (await moves(page)) === 2 && (await arrivals(page)).length === told + 1,
      `${(await arrivals(page)).length - told} moves arrived`,
    );
  }
  await page.close();

  // ---- A worker whose script the browser cannot load ----
  // A browser can refuse to run a worker's script. Chrome and Edge do, from a page opened
  // from the file system, for a module worker made from the page's own source. What they
  // fire at the worker is then a plain `error` event: an Event, which says nothing, where
  // an ErrorEvent would carry the message of what was thrown. The page has to take that
  // as it comes: give the worker up at once rather than after its whole waiting time, say
  // why, and throw nothing.
  page = await newPage(browser, () => {
    const Real = window.Worker;
    window.Worker = class extends Real {
      constructor(...args) {
        super(...args);
        setTimeout(() => this.dispatchEvent(new Event("error")), 0);
      }
    };
  });
  const gaveUpAfter = await open(page, url);
  const gaveUpTo = await app(page).getAttribute("data-engine");
  check(
    "a worker whose script cannot be loaded is given up without waiting the waiting time",
    gaveUpTo === "main-thread" && gaveUpAfter <= loadMs + 2_000,
    `the engine is "${gaveUpTo}" ${gaveUpAfter} ms after the page was asked for; on a page where the worker starts, the engine is "${backend}" after ${loadMs} ms`,
  );
  await startGame(page, { mode: "Human vs AI", difficulty: "Easy", side: "Red", first: "You" });
  await waitForTurn(page);
  const unloadable = await page.locator(".status__error").innerText();
  check("and the page says why", /its script could not be loaded/.test(unloadable), unloadable);
  await page.close();

  // ---- A worker that is lost on a search ----
  // The first worker either ends with an error, or takes its first request and never
  // answers. Either way the page has to go on: the move it was working on is played
  // as the first legal move, and a fresh worker takes over from there.
  if (backend !== "worker")
    check(
      "a worker lost on a search costs a move, not the page",
      true,
      `not asked here: this browser gives ${fromFile ? "a page opened from the file system" : "this page"} no worker to lose`,
    );
  for (const fault of backend === "worker" ? ["ends with an error", "falls silent"] : []) {
    page = await newPage(
      browser,
      (how) => {
        window.__workers = 0;
        const Real = window.Worker;
        window.Worker = class extends Real {
          constructor(...args) {
            super(...args);
            window.__workers += 1;
          }
        };
        const post = Real.prototype.postMessage;
        let searches = 0;
        Real.prototype.postMessage = function (message, ...rest) {
          if (message && message.type === "search" && searches === 0) {
            searches += 1;
            if (how === "ends with an error") {
              this.terminate();
              this.onerror(new ErrorEvent("error", { message: "simulated crash" }));
            }
            return;
          }
          return post.call(this, message, ...rest);
        };
      },
      fault,
    );
    await open(page, url);
    await startGame(page, { mode: "Human vs AI", difficulty: "Hard", side: "Red", first: "You" });
    await waitForTurn(page);
    await page.waitForTimeout(300);
    const askedAt = Date.now();
    await ELEPHANT_OPENS(page);
    await waitForMoves(page, 2, HARD_BUDGET_MS + STALL_MS + 15_000);
    // The move is counted as soon as it is played; it is the person's turn again once
    // its animation is over.
    await waitForTurn(page, 10_000);
    const wentOnAfter = Date.now() - askedAt;
    check(
      `a worker that ${fault} on a search costs a move, not the page`,
      (await state(page)) === "playing" && (await moves(page)) === 2,
      `the game went on ${wentOnAfter} ms after the person moved`,
    );
    const said = await page.locator(".status__error").innerText();
    check(
      "the page says what happened, and that the first legal move was played",
      /lost on this position/.test(said) && /first legal move/i.test(said),
      said,
    );
    await page.locator(".app[data-engine='worker']").waitFor({ timeout: 15_000 });
    const started = await page.evaluate(() => window.__workers);
    check("a fresh worker took its place", started === 2, `${started} workers started in all`);
    const told = (await arrivals(page)).length;
    await playAnyMove(page, 0);
    await waitForMoves(page, 4, 20_000);
    await waitForTurn(page, 20_000);
    const since = (await arrivals(page)).slice(told);
    check(
      "and the engine plays on, from the fresh worker",
      since.length === 1 && since[0].backend === "worker" && since[0].latencyMs <= ONE_SECOND,
      since.map((move) => `${Math.round(move.latencyMs)} ms on the ${move.backend}`).join(", ") || "no move arrived",
    );
    await page.close();
  }

  // ---- A game against the engine, played to its end ----
  page = await newPage(browser);
  await open(page, url);
  await startGame(page, { mode: "Human vs AI", difficulty: "Medium", side: "Red", first: "You" });
  await waitForTurn(page);
  if (quick) {
    check("the game against the engine is not played to its end", true, "--quick");
  } else {
    // True once the engine's answer is on the board and it is the person's turn again
    // with that many moves played, or the move has ended the game; false when neither
    // has happened, which is a game that stopped. The count alone would do a moment
    // too early: a move is counted before its animation is over.
    const settled = (expected) =>
      page
        .locator(`.app[data-moves='${expected}'][data-state='playing'], .app[data-state='over']`)
        .waitFor({ timeout: 30_000 })
        .then(
          () => true,
          () => false,
        );
    let turns = 0;
    let wentOn = true;
    for (; turns < 400 && (await state(page)) === "playing"; turns += 1) {
      const before = await moves(page);
      await playAnyMove(page, turns);
      wentOn = await settled(before + 2);
      if (!wentOn) break;
    }
    const finalMoves = await moves(page);
    if (!wentOn) {
      check("the game against the engine goes on", false, `it stopped after ${finalMoves} moves, in state "${await state(page)}"`);
    }
    const title = await page.locator(".result__title").innerText({ timeout: 5_000 }).catch(() => "no result");
    check("a game against the engine reaches a result", (await state(page)) === "over", `"${title}" after ${finalMoves} moves, ${turns} of the person's moves`);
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
  `\n${results.length - failed.length} of ${results.length} checks passed in ${browserName}${quick ? " (quick)" : ""}${fromFile ? `, the engine on the ${backend}` : ""}, in ${Math.round((Date.now() - startedAt) / 1000)} s.`,
);
process.exit(failed.length || pageProblems.length ? 1 : 0);
