#!/usr/bin/env node
// End-to-end check of the browser conformance host.
//
//   node tools/e2e/conformance-host.mjs [--browser chromium|firefox|webkit] ...
//
// Opens host.html in a real browser through a local server, checks that both seats
// present the opening, plays a match to a result, scrubs the replay back and flips both
// boards. Screenshots go to docs/release-evidence/conformance/.
//
// Run `node tools/conformance/run.mjs` first: it prepares the components the page loads.
import { mkdirSync } from "node:fs";
import { resolve } from "node:path";
import { firefox, webkit, chromium } from "playwright";
import { serve } from "../serve.mjs";

const EVIDENCE = resolve("docs/release-evidence/conformance");
const args = process.argv.slice(2);
const browsers = args.includes("--all") ? ["chromium", "firefox", "webkit"] : [args.includes("--firefox") ? "firefox" : args.includes("--webkit") ? "webkit" : "chromium"];
const launches = { chromium, firefox, webkit };

/** Reads the state of the page in one round trip. */
function readPage() {
  return {
    headline: document.querySelector("#headline").textContent,
    detail: document.querySelector("#detail").textContent,
    notice: document.querySelector("#notice").textContent,
    counts: [...document.querySelectorAll(".count")].map((node) => node.textContent),
    facts: [...document.querySelectorAll(".facts")].map((node) => node.textContent.replace(/\s+/g, " ").trim()),
    canvases: [...document.querySelectorAll("canvas")].map((canvas) => `${canvas.width}x${canvas.height}`),
    seekMax: document.querySelector("#seek").max,
    playDisabled: document.querySelector("#play").disabled,
    log: [...document.querySelectorAll("#log li")].map((node) => node.textContent),
  };
}

async function check(browserName) {
  const server = await serve({ root: ".", port: 0, open: false });
  const browser = await launches[browserName].launch();
  const problems = [];
  const say = (ok, what) => {
    console.log(`${ok ? "PASS" : "FAIL"} ${browserName}: ${what}`);
    if (!ok) problems.push(what);
  };
  try {
    const page = await browser.newPage({ viewport: { width: 1500, height: 1040 } });
    const consoleErrors = [];
    page.on("console", (message) => {
      if (message.type() === "error") consoleErrors.push(message.text());
    });
    page.on("pageerror", (error) => consoleErrors.push(error.message));
    await page.goto(new URL("/tools/conformance/host.html", server.url).href, { waitUntil: "load" });
    await page.waitForSelector("#stage:not([hidden])", { timeout: 30_000 });
    // The stage appears first; the opening is on the boards once both instances are open.
    await page.waitForFunction(() => document.querySelector("#headline").textContent === "Red to move", null, { timeout: 60_000 });

    const opening = await page.evaluate(readPage);
    say(opening.headline === "Red to move", `the opening is on both boards (${opening.headline})`);
    say(opening.canvases.every((size) => size === "448x576"), `both canvases are 448 by 576 (${opening.canvases})`);
    say(opening.counts.every((text) => text.includes("revision 0")), `both seats presented the opening (${opening.counts.join(" | ")})`);
    say(opening.counts.every((text) => !text.includes("malformed")), "no malformed frame");
    say(opening.facts.some((text) => text.includes("ClaudeCode")), "the page shows the entrant's metadata");
    const boards = await page.$$eval("canvas", (canvases) => canvases.map((canvas) => {
      const pixels = canvas.getContext("2d").getImageData(0, 0, canvas.width, canvas.height).data;
      let hash = 0x811c9dc5;
      let opaque = true;
      for (let index = 0; index < pixels.length; index += 4) {
        hash = Math.imul(hash ^ (pixels[index] + (pixels[index + 1] << 8) + (pixels[index + 2] << 16)), 0x01000193) >>> 0;
        opaque &&= pixels[index + 3] === 255;
      }
      return { hash, opaque };
    }));
    say(boards.every((board) => board.opaque), "every pixel of both boards is opaque");
    say(boards[0].hash !== boards[1].hash, "the entrant and the fixture draw different boards");
    mkdirSync(EVIDENCE, { recursive: true });
    const shot = (name) => page.screenshot({ path: resolve(EVIDENCE, `${browserName}-${name}.png`) });
    await shot("conformance-host-opening");

    await page.selectOption("#speed", "instant");
    await page.click("#play");
    await page.waitForFunction(() => document.querySelector("#play").disabled, null, { timeout: 240_000 });
    const ended = await page.evaluate(readPage);
    say(/wins|drawn|forfeited/i.test(ended.headline), `the match ends on a result (${ended.headline})`);
    say(!/forfeited/i.test(ended.headline), "no seat forfeits");
    say(ended.counts.every((text) => !text.includes("malformed")), "no malformed frame during the match");
    say(!ended.log.some((line) => line.includes("to render")), "no render ran into the deadline");
    say(consoleErrors.length === 0, `no browser errors (${consoleErrors.slice(0, 3).join(" | ") || "none"})`);
    await shot("conformance-host-result");

    // Scrub straight back to an early revision and flip both boards.
    await page.evaluate(() => {
      const seek = document.querySelector("#seek");
      seek.value = String(Math.min(5, Number(seek.max)));
      seek.dispatchEvent(new Event("input"));
    });
    for (const flip of await page.$$(".flip")) await flip.check();
    const replayed = await page.evaluate(readPage);
    say(/Replaying revision/.test(replayed.headline), `seeking back replays a revision (${replayed.headline})`);
    say(replayed.counts.every((text) => !text.includes("malformed")), "no malformed frame while replaying");
    await shot("conformance-host-replay-flipped");
  } finally {
    await browser.close();
    await new Promise((resolve) => {
      server.server.closeAllConnections();
      server.server.close(resolve);
    });
  }
  return problems;
}

let failed = 0;
for (const browserName of browsers) {
  try {
    failed += (await check(browserName)).length;
  } catch (error) {
    failed += 1;
    console.log(`FAIL ${browserName}: ${error.message}`);
  }
}
process.exitCode = failed ? 1 : 0;
