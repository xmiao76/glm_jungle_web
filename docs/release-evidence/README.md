# Release evidence

What was measured on the release as committed, with what it was measured, and where each
record is. It was taken on 2026-12-07, after the last change to anything the release is
built from.

## The release

| File | Bytes | SHA-256 |
|---|---:|---|
| `glm-5-4-claudecode-3.0.0.wasm` | 175103 | `0c88693d83196274a0f984837952ee756883bd1d61c5100216af58611f038ec1` |
| `index.html` | 1543463 | `951fd0dbe0b116ad62067cf85c9a4998708eb40ae554d7dc2daeaaf864ec884a` |

The component is the one the conformance runs and the Arena checklist were run on: its
hash is printed at the top of [conformance-run.txt](conformance-run.txt), and the page's
**Download Arena .wasm** saved a file of that hash in every browser run below.

## Where it was measured

One machine: Windows 10 Pro (build 19045) on an AMD Ryzen 5 PRO 2400G, four cores and
eight threads, with 16 GB. Other work was running on it at times. The suite allows for
that where it measures time: a search has to leave the page drawing at least 15 frames a
second and at least 35% of the rate the same page has on its idle menu.

The tools, at the versions the README names: Node 26.13.1, Rust 1.94.1, wasm-pack 0.15.0,
wasm-bindgen 0.2.130, wasm-tools 1.263.0, Binaryen 132.0.0, Vite 6.4.3, and Playwright
1.62 with its Chromium 151.0.7922.34, Firefox 153.0 and WebKit 26.5. Chrome
158.0.8127.108 and Edge 158.0.4370.61 are the ones installed on the machine, which
Playwright starts by name.

## In a browser

`node tools/e2e/site.mjs` drives the page with Playwright. In its full form it plays two
games to their end; with `--quick` it leaves those out. A failed check, a console error or
an uncaught exception in any page fails the run. None did, in any run below. The records
are in [browser/](browser/), one file per run.

| What was opened | Browser | Checks | Up in | Engine in | Took | Record |
|---|---|---|---:|---|---:|---|
| `release/index.html`, from the file system | Chromium 151.0.7922.34 | 53 of 53 | 1.4 s | a worker | 190 s | [single-file-chromium-full.txt](browser/single-file-chromium-full.txt) |
| | Firefox 153.0 | 49 of 49, short form | 2.1 s | a worker | 248 s | [single-file-firefox-quick.txt](browser/single-file-firefox-quick.txt) |
| | WebKit 26.5 | 49 of 49, short form | 1.6 s | a worker | 78 s | [single-file-webkit-quick.txt](browser/single-file-webkit-quick.txt) |
| | Chrome 158.0.8127.108 | 49 of 49, short form | 2.9 s | a worker | 63 s | [single-file-chrome-quick.txt](browser/single-file-chrome-quick.txt) |
| | Edge 158.0.4370.61 | 49 of 49, short form | 2.7 s | a worker | 63 s | [single-file-msedge-quick.txt](browser/single-file-msedge-quick.txt) |
| `dist/`, served on a loopback port | Chromium 151.0.7922.34 | 53 of 53 | 1.4 s | a worker | 183 s | [site-chromium-full.txt](browser/site-chromium-full.txt) |
| | Firefox 153.0 | 49 of 49, short form | 2.1 s | a worker | 78 s | [site-firefox-quick.txt](browser/site-firefox-quick.txt) |
| | WebKit 26.5 | 49 of 49, short form | 1.4 s | a worker | 77 s | [site-webkit-quick.txt](browser/site-webkit-quick.txt) |
| | Chrome 158.0.8127.108 | 49 of 49, short form | 3.1 s | a worker | 63 s | [site-chrome-quick.txt](browser/site-chrome-quick.txt) |
| | Edge 158.0.4370.61 | 49 of 49, short form | 3.0 s | a worker | 63 s | [site-msedge-quick.txt](browser/site-msedge-quick.txt) |

"Up in" is from asking for the page to the loading screen going, with a browser that had
just been started.

### What the two full runs measured

| | `release/index.html` | `dist/` |
|---|---|---|
| A game against the engine, played to its end | "You lose" after 34 moves | "You lose" after 34 moves |
| An AI-vs-AI game on Hard, played to its end | a draw after 100 moves | a draw after 95 moves |
| Every Hard move of that game within a second of its request | 100 moves, slowest 876 ms | 95 moves, slowest 865 ms |
| Hard moves on the page's own thread, where the page was given no worker | 6 moves, slowest 882 ms | 6 moves, slowest 884 ms |
| The page drawing while the engine thinks | 61 frames a second over the search, on a page that draws 61 on its idle menu; 53 a second with the engine on the page's own thread | the same |
| A worker whose script cannot be loaded | given up 1315 ms after the page was asked for; the page says why | given up 1231 ms after the page was asked for |
| A worker that ends with an error on a search | the game went on 641 ms after the person moved | the game went on 641 ms after the person moved |
| A worker that falls silent on a search | the game went on 5654 ms after the person moved | the game went on 5664 ms after the person moved |
| Leaving, or starting over, during a search | no stale move followed, in both cases | the same |

Over the six short-form runs on the page's own thread the slowest Hard move was 978 ms
(Firefox, on the single file).

### The faults the suite makes on purpose

The suite stands in for what a browser or a page can do to the game, and checks that the
game goes on:

- **No worker can start.** The engine runs on the page's own thread, the page says why,
  it keeps drawing, and every Hard move comes within its second.
- **The worker's script cannot be loaded**, as Chrome and Edge do not load a module worker
  made from a `blob:` URL on a page opened from the file system. The worker is given up
  without waiting the six seconds the page allows a worker to come up, and the page says
  why.
- **The worker ends with an error on a search.** The move it was working on is played as
  the first legal move, the page says so, a fresh worker takes over, and the engine plays
  on from it.
- **The worker falls silent** past its whole budget and four seconds. The same.

## Screens

- [screens/](screens/): the thirteen screens of the served site, at 1440 by 900, and at
  820 by 1100 and 1280 by 720: the loading screen, the menu, the rules, the Arena sheet, a
  game with a piece selected, a game, the board flipped, AI vs AI, the result.
- [single-file/](single-file/): the menu, the Arena sheet and a game of
  `release/index.html`, opened from the file system.

They are JPEG of quality 85, taken with `node tools/e2e/shots.mjs --jpeg`. That run
lists every console error and uncaught exception, and it had none to list.

## The Arena's frames

[arena-frames/](arena-frames/) holds what the release component presented in the
conformance run, drawn by `render` and kept as PNG: the opening as each side sees it, the
first jump, the first capture, and the result of the match against the fixture, and the
result of the match against itself. Each is 448 by 576, as the Arena asks.

## Conformance

- [conformance-run.txt](conformance-run.txt): `node tools/conformance/run.mjs`. Three
  matches under the independent referee, each with its own instance a seat: as Red, as
  Blue and against itself, at medium level, seed 20261120 and 20,000 nodes a move. All
  three passed: none forfeited, no frame was malformed, no call ran over its five seconds,
  and every frame sought afterwards was the frame the live match showed. The slowest move
  took 10 ms.
- [conformance/](conformance/): three screenshots of the conformance host in Chromium,
  from `node tools/e2e/conformance-host.mjs`, whose fourteen checks all passed: the
  opening on both boards, the result of a match, and a replay sought back and flipped.
- [conformance-host.txt](conformance-host.txt): what that run checked, line by line.

## Strength

[The strength report](../strength-results.md) says what was measured and how, and keeps
its logs under [../strength/](../strength/).

## Not measured

- **Safari**, on a Mac or on an iPhone: it does not run on Windows. WebKit, as Playwright
  builds it, is the engine behind Safari, and is the nearest to it there is here.
- **A phone**, or any screen narrower than 820 pixels or touched by a finger.
- **The suite's `--at` form**, against a site that is served already. It was written for
  this release and read over, but not run: the local stand-in for a served site was
  stopped when the machine ran short of memory, before it could be used, and was not
  started again.
- **A build on another system.** A fresh checkout of this commit on the machine the
  release was built on built the same three files, byte for byte. Rust writes the
  separators of its own system into the paths it stores, so a build elsewhere should not
  be counted on to, and was not tried.
- **The published site and the Arena**: nothing was deployed or uploaded. The README has
  the steps and the empty fields to fill in afterwards.
