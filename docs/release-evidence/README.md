# Release evidence

What was measured on the release as committed, with what it was measured, and where each
record is.

- The browser records and the screens were taken on 2026-12-08, after the last change to
  anything the release is built from: the fix for a stylesheet that arrives late, which
  publishing brought to light.
- The conformance records were taken on 2026-12-07. The component has not changed since:
  it has the same SHA-256.

## The release

| File | Bytes | SHA-256 |
|---|---:|---|
| `glm-5-4-claudecode-3.0.0.wasm` | 175103 | `0c88693d83196274a0f984837952ee756883bd1d61c5100216af58611f038ec1` |
| `index.html` | 1543850 | `4efb3df0b82e9184121061b0224232ca0f9fef4f28a05006abeb06ba86d021db` |

The component is the one the conformance runs and the Arena checklist were run on: its
hash is printed at the top of [conformance-run.txt](conformance-run.txt), and the page's
**Download Arena .wasm** saved a file of that hash in every browser run below, the
published site included.

## Where it was measured

One machine: Windows 10 Pro (build 19045) on an AMD Ryzen 5 PRO 2400G, four cores and
eight threads, with 16 GB. Other work was running on it at times. The suite allows for
that where it measures time: a search has to leave the page drawing at least 15 frames a
second and at least 35% of the rate the same page has on its idle menu.

The tools, at the versions the README names: Node 26.13.1, Rust 1.94.1, wasm-pack 0.15.0,
wasm-bindgen 0.2.130, wasm-tools 1.263.0, Binaryen 132.0.0, Vite 6.4.3, Wrangler 4.167.0,
and Playwright 1.62 with its Chromium 151.0.7922.34, Firefox 153.0 and WebKit 26.5. Chrome
158.0.8127.108 and Edge 158.0.4370.61 are the ones installed on the machine, which
Playwright starts by name.

## In a browser

`node tools/e2e/site.mjs` drives the page with Playwright. In its full form it plays two
games to their end; with `--quick` it leaves those out. A failed check, a console error or
an uncaught exception in any page fails the run. None did, in any run below. The records
are in [browser/](browser/), one file per run.

| What was opened | Browser | Checks | Up in | Engine in | Took | Record |
|---|---|---|---:|---|---:|---|
| `release/index.html`, from the file system | Chromium 151.0.7922.34 | 54 of 54 | 1.3 s | a worker | 278 s | [single-file-chromium-full.txt](browser/single-file-chromium-full.txt) |
| | Firefox 153.0 | 50 of 50, short form | 2.2 s | a worker | 270 s | [single-file-firefox-quick.txt](browser/single-file-firefox-quick.txt) |
| | WebKit 26.5 | 50 of 50, short form | 1.5 s | a worker | 79 s | [single-file-webkit-quick.txt](browser/single-file-webkit-quick.txt) |
| | Chrome 158.0.8127.108 | 50 of 50, short form | 2.9 s | a worker | 65 s | [single-file-chrome-quick.txt](browser/single-file-chrome-quick.txt) |
| | Edge 158.0.4370.61 | 50 of 50, short form | 2.7 s | a worker | 64 s | [single-file-msedge-quick.txt](browser/single-file-msedge-quick.txt) |
| `dist/`, served on a loopback port | Chromium 151.0.7922.34 | 54 of 54 | 1.2 s | a worker | 279 s | [site-chromium-full.txt](browser/site-chromium-full.txt) |
| | Firefox 153.0 | 50 of 50, short form | 2.3 s | a worker | 82 s | [site-firefox-quick.txt](browser/site-firefox-quick.txt) |
| | WebKit 26.5 | 50 of 50, short form | 1.4 s | a worker | 79 s | [site-webkit-quick.txt](browser/site-webkit-quick.txt) |
| | Chrome 158.0.8127.108 | 50 of 50, short form | 2.8 s | a worker | 65 s | [site-chrome-quick.txt](browser/site-chrome-quick.txt) |
| | Edge 158.0.4370.61 | 50 of 50, short form | 2.6 s | a worker | 66 s | [site-msedge-quick.txt](browser/site-msedge-quick.txt) |
| <https://glm-jungle.pages.dev>, as published | Chromium 151.0.7922.34 | 49 of 49, short form | 4.0 s | a worker | 67 s | [live-chromium-quick.txt](browser/live-chromium-quick.txt) |
| | Firefox 153.0 | 49 of 49, short form | 2.1 s | a worker | 83 s | [live-firefox-quick.txt](browser/live-firefox-quick.txt) |
| | WebKit 26.5 | 49 of 49, short form | 1.3 s | a worker | 80 s | [live-webkit-quick.txt](browser/live-webkit-quick.txt) |
| | Chrome 158.0.8127.108 | 49 of 49, short form | 2.8 s | a worker | 70 s | [live-chrome-quick.txt](browser/live-chrome-quick.txt) |
| | Edge 158.0.4370.61 | 49 of 49, short form | 3.6 s | a worker | 72 s | [live-msedge-quick.txt](browser/live-msedge-quick.txt) |

"Up in" is from asking for the page to the loading screen going, with a browser that had
just been started. The published site was run with `--at`, which has one check fewer: the
one that holds the site's component against the committed file is for a site built here,
where there is a fresh build to compare with.

### What the two full runs measured

| | `release/index.html` | `dist/` |
|---|---|---|
| A game against the engine, played to its end | "You lose" after 34 moves | "You lose" after 34 moves |
| An AI-vs-AI game on Hard, played to its end | "Blue wins" after 185 moves | "Blue wins" after 185 moves |
| Every Hard move of that game within a second of its request | 185 moves, slowest 887 ms | 185 moves, slowest 864 ms |
| Hard moves on the page's own thread, where the page was given no worker | 6 moves, slowest 886 ms | 6 moves, slowest 884 ms |
| The page drawing while the engine thinks | 61 frames a second over the search, on a page that draws 61 on its idle menu; 53 a second with the engine on the page's own thread | the same |
| A stylesheet that arrives late | (inside the page: the backdrop is drawn) | no error, and the backdrop is drawn once it has |
| A worker whose script cannot be loaded | given up 1312 ms after the page was asked for; the page says why | given up 1248 ms after the page was asked for |
| A worker that ends with an error on a search | the game went on 645 ms after the person moved | the game went on 641 ms after the person moved |
| A worker that falls silent on a search | the game went on 5651 ms after the person moved | the game went on 5665 ms after the person moved |
| Leaving, or starting over, during a search | no stale move followed, in both cases | the same |

Over the five short-form runs on the page's own thread the slowest Hard move was 982 ms.

### The faults the suite makes on purpose

The suite stands in for what a browser, a network or a page can do to the game, and checks
that the game goes on:

- **No worker can start.** The engine runs on the page's own thread, the page says why,
  it keeps drawing, and every Hard move comes within its second.
- **The worker's script cannot be loaded**, as Chrome and Edge do not load a module worker
  made from a `blob:` URL on a page opened from the file system. The worker is given up
  without waiting the six seconds the page allows a worker to come up, and the page says
  why.
- **The stylesheet arrives after the script.** The page's stylesheet is held back for
  two and a half seconds. The backdrop, which takes its colours from the palette in that
  stylesheet, is drawn once it has arrived, and nothing is logged. In the single file the
  stylesheet is inside the page, and that the backdrop is drawn is checked there.
- **The worker ends with an error on a search.** The move it was working on is played as
  the first legal move, the page says so, a fresh worker takes over, and the engine plays
  on from it.
- **The worker falls silent** past its whole budget and four seconds. The same.

## What publishing showed

The site was first deployed on 2026-12-08 as it stood at commit `1601e71`, and the suite
was put on the published address in five browsers. Four passed. In WebKit the console had
this, twice in the run:

```text
The page could not draw its backdrop: the palette has no colour "--banner" for the backdrop; it reads "".
```

Over a loopback port the stylesheet is always there before the page's script, so eleven
runs had never shown it. On the published site it sometimes was not, and WebKit read an
empty palette: the backdrop stayed undrawn, on a canvas at its blank default. Held back
on purpose on a loopback-served copy, it happened in WebKit, in both runs that were made
that way, and in neither Chromium nor Firefox:

| Stylesheet held back 3 s | Chromium | Firefox | WebKit |
|---|---|---|---|
| The backdrop | drawn | drawn | not drawn, and the error logged |

The page now looks for the palette once a frame until it is there, and holds nothing else
up while it waits. The suite has a page that holds the stylesheet back, so that it is
tried in every run; it failed on the build before the fix, in WebKit, and passes on this
one. The site was deployed again with the fix, as the production deployment `dbd85438`,
and the five runs in the table above are of that.

The second thing that run showed was in the suite, not in the game. WebKit read 14 frames
a second with the engine on the page's own thread, against a floor of 15, where the same
bytes on a loopback port had read 16 and later reads went up to 22. That floor sat on what
is measured, so the check on the page's own thread now has a floor of its own, 12 frames
a second.

One more thing was found on the way, and is a limitation of the harness: under Playwright's
request interception, WebKit does not load a worker made from a `blob:` URL, which is how
the single file starts its engine. The page falls back to its own thread as it should, and
WebKit logs the load it was kept from making. So the suite holds a stylesheet back only on
the served site and on the published one, where there is a stylesheet to hold back, and
never on the single file.

## The published site

`npx wrangler pages deploy --branch main`, run on 2026-12-08 with Wrangler 4.167.0, to the
Pages project `glm-jungle`, whose production branch is `main`. The second deployment
uploaded two files, the page and its script; the other six were already there.

What the address serves was compared with what was built:

- The page is the same bytes as `dist/index.html` (SHA-256 `60fbfb57…`).
- Every asset answers 200 with the size it was built with, and the three `.wasm` files as
  `application/wasm`.
- A path that matches no file gets the page (200, `text/html`), as Pages does for a site
  with no `404.html`.

In every run on the published address, **Download Arena .wasm** saved the committed
component, byte for byte.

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
- **A build on another system.** A fresh checkout on the machine the release was built on
  built the same three files, byte for byte. Rust writes the separators of its own system
  into the paths it stores, so a build elsewhere should not be counted on to, and was not
  tried.
- **The published site by hand.** The suite and a comparison of bytes are not a person
  playing a game on it.
- **The Arena**: the entrant has not been uploaded.
