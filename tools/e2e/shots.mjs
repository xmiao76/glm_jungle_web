// Screenshots of every screen of a built site, for reviewing the design the way a
// player sees it.
//
//   node tools/e2e/shots.mjs                 the screens at 1440 by 900
//   node tools/e2e/shots.mjs --out elsewhere  where to write them
//   node tools/e2e/shots.mjs --page file     release/index.html, opened from the file system
//   node tools/e2e/shots.mjs --jpeg          JPEG of quality 85, which is a tenth of the
//                                            size of a PNG of the same screen: for
//                                            screens that are kept with the repository
//
// The site is served from dist/ on a loopback port, or opened as a file with --page
// file, and driven with Playwright in Chromium. Console errors and uncaught exceptions
// are listed at the end, and make the run fail.
import { mkdirSync } from "node:fs";
import { resolve } from "node:path";
import { chromium } from "playwright";
import { serve } from "../serve.mjs";

const args = process.argv.slice(2);
const out = args.includes("--out") ? resolve(args[args.indexOf("--out") + 1]) : resolve("generated/shots");
const jpeg = args.includes("--jpeg");
mkdirSync(out, { recursive: true });

/** The centre of a square on the board, as fractions of the board. */
const centre = (square) => ({ x: ((square % 7) + 0.5) / 7, y: (Math.floor(square / 7) + 0.5) / 9 });

/** Starts a game against the engine and opens with the elephant, then waits for its reply. */
async function playAnOpening(page) {
  await page.locator(".button--start").click();
  await page.locator(".app[data-engine='worker'], .app[data-engine='main-thread']").waitFor({ timeout: 30_000 });
  await page.waitForTimeout(900);
  await clickSquare(page, 42);
  await page.locator(".marker--select").waitFor();
  await clickSquare(page, 35);
  await page.locator(".app[data-moves='2'][data-state='playing']").waitFor({ timeout: 30_000 });
  await page.waitForTimeout(500);
}

/** Takes a screenshot and says so. */
async function shot(page, name, fullPage = false) {
  const file = jpeg ? name.replace(/\.png$/, ".jpg") : name;
  await page.screenshot({
    path: resolve(out, file),
    fullPage,
    ...(jpeg ? { type: "jpeg", quality: 85 } : {}),
  });
  console.log(`  ${file}`);
}

/** Clicks a square of the board that is on the page. */
async function clickSquare(page, square) {
  const box = await page.locator(".board").boundingBox();
  const { x, y } = centre(square);
  await page.mouse.click(box.x + box.width * x, box.y + box.height * y);
}

const fromFile = args.includes("--page") && args[args.indexOf("--page") + 1] === "file";
const served = fromFile ? undefined : await serve({ root: "dist", port: 0, open: false });
const url = fromFile ? `file:///${resolve("release/index.html").replaceAll("\\", "/")}` : served.url;
const browser = await chromium.launch();
const problems = [];
let failed = false;

try {
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
  page.on("console", (message) => {
    if (message.type() === "error" || message.type() === "warning") {
      problems.push(`console.${message.type()}: ${message.text()}`);
    }
  });
  page.on("pageerror", (error) => problems.push(`pageerror: ${error.message}`));

  // The loading screen: the game's WebAssembly is held back for a moment so the
  // screen can be seen. The route stays, passing everything else at once. In the single
  // file there is nothing to hold back, and the screen is taken as it comes.
  if (!fromFile) {
    let holding = true;
    await page.route("**/app_bg-*.wasm", async (route) => {
      if (holding) {
        holding = false;
        await new Promise((done) => setTimeout(done, 1500));
      }
      await route.continue();
    });
  }
  await page.goto(url);
  await page.waitForTimeout(500);
  await shot(page, "01-loading.png");

  // The loading screen fades out over the menu once it is up: wait for it to be gone.
  await page.locator("#loader").waitFor({ state: "hidden", timeout: 30_000 });
  await page.waitForTimeout(200);
  await shot(page, "02-menu.png");

  await page.locator(".menu__secondary .button", { hasText: "How to play" }).click();
  await page.locator(".dialog__sheet.rules").waitFor();
  await page.waitForTimeout(400);
  await shot(page, "03-rules.png");
  await page.keyboard.press("Escape");

  await page.locator(".menu__secondary .button", { hasText: "Download Arena" }).click();
  await page.locator(".facts__hash").first().waitFor({ timeout: 30_000 });
  await page.waitForTimeout(400);
  await shot(page, "04-arena.png");
  const shown = await page.locator(".facts").innerText();
  console.log(`Arena sheet shows:\n${shown.replaceAll("\n", " | ")}`);
  await page.keyboard.press("Escape");

  // A game against the engine: the person is Red and opens with the elephant.
  await page.locator(".button--start").click();
  await page.locator(".app[data-engine='worker'], .app[data-engine='main-thread']").waitFor({ timeout: 30_000 });
  console.log(`engine: ${await page.locator(".app").getAttribute("data-engine")}`);
  await page.waitForTimeout(900);
  await clickSquare(page, 42);
  await page.locator(".marker--select").waitFor();
  await page.waitForTimeout(300);
  await shot(page, "05-game-selected.png");

  await clickSquare(page, 35);
  await page.locator(".app[data-moves='2'][data-state='playing']").waitFor({ timeout: 30_000 });
  await page.waitForTimeout(500);
  await shot(page, "06-game.png");

  await page.locator("button[aria-label='Flip board']").click();
  await page.waitForTimeout(300);
  await shot(page, "07-game-flipped.png");
  await page.locator("button[aria-label='Flip board']").click();

  await page.keyboard.press("Escape");
  await page.locator(".menu").waitFor();

  // Two engines against each other, on the level that answers at once.
  await page.locator(".segmented[aria-label='Mode'] .segmented__option", { hasText: "AI vs AI" }).click();
  await page.locator(".segmented[aria-label='Difficulty'] .segmented__option", { hasText: "Easy" }).click();
  await page.locator(".button--start").click();
  // The count only grows, so waiting for "at least" cannot miss it as an exact match can.
  await page.waitForFunction(() => Number(document.querySelector(".app")?.dataset.moves) >= 6, null, {
    timeout: 60_000,
  });
  await page.waitForTimeout(300);
  await shot(page, "08-ai-vs-ai.png");

  // To the end of the game, which the level that answers at once reaches in under a minute.
  await page.locator(".result").waitFor({ timeout: 180_000 });
  console.log(
    `AI vs AI game ended "${await page.locator(".result__title").innerText()}" after ${await page.locator(".app").getAttribute("data-moves")} moves.`,
  );
  await page.waitForTimeout(600);
  await shot(page, "09-result.png");

  // Narrower and shorter windows.
  await page.close();
  const narrow = await browser.newPage({ viewport: { width: 820, height: 1100 } });
  narrow.on("pageerror", (error) => problems.push(`pageerror (narrow): ${error.message}`));
  await narrow.goto(url);
  await narrow.locator("#loader").waitFor({ state: "hidden", timeout: 30_000 });
  await narrow.waitForTimeout(200);
  await shot(narrow, "10-menu-narrow.png", true);
  await playAnOpening(narrow);
  await shot(narrow, "11-game-narrow.png", true);

  const short = await browser.newPage({ viewport: { width: 1280, height: 720 } });
  await short.goto(url);
  await short.locator("#loader").waitFor({ state: "hidden", timeout: 30_000 });
  await short.waitForTimeout(200);
  await shot(short, "12-menu-1280x720.png");
  await playAnOpening(short);
  await shot(short, "13-game-1280x720.png");
} catch (error) {
  failed = true;
  problems.push(`the run stopped: ${error.message.split("\n")[0]}`);
} finally {
  await browser.close();
  if (served) {
    served.server.closeAllConnections();
    served.server.close();
  }
}

console.log(fromFile ? "the screens of release/index.html, opened from the file system" : `the screens of dist/, served over HTTP`);
if (problems.length) {
  failed = true;
  console.log(`\n${problems.length} problem(s):`);
  for (const problem of problems) console.log(`  ${problem}`);
}
console.log(failed ? "screenshots: FAILED" : `screenshots: written to ${out}`);
process.exit(failed ? 1 : 0);
