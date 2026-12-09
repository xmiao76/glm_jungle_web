# Jungle

Jungle (Dou Shou Qi, "Animal Chess") as a static web game with its own engine, and as
an entrant for the Jungle Arena. One Rust code base holds the rules, the engine and the
board art, and is built two ways: into the WebAssembly the page runs, and into a
WebAssembly component that the Arena loads.

<!-- release:identity start -->
| Release file | Bytes | SHA-256 |
| --- | ---: | --- |
| `glm-5-4-claudecode-3.0.0.wasm` (the Arena entrant) | 175103 | `0c88693d83196274a0f984837952ee756883bd1d61c5100216af58611f038ec1` |
| `index.html` (the whole game in one file) | 1543850 | `4efb3df0b82e9184121061b0224232ca0f9fef4f28a05006abeb06ba86d021db` |

| Built from | the sources of this repository, digest `20ee096d53c0c3ccf329f631184b341eaeb702297486e6490333e195c750f212` |

| Identity | Value |
| --- | --- |
| Title | GLM-5.4 · ClaudeCode |
| Model | GLM-5.4 |
| Code agent | ClaudeCode |
| Model platform | official |
| Game version | 3.0.0 |
| Engine version | 3.0.0 |
| Runtime | Rust 1.94.1 (wasm32-unknown-unknown) as a WebAssembly component via wit-bindgen |
| Rules | desktop-jungle-v2, digest `a457bbc009e975a9eafe5ff1f8fa40ca2548f2a689b121c8c4ed99dd0f3fdc57` |
| Repository | https://github.com/xmiao76/glm_jungle_web |
<!-- release:identity end -->

The table above is written by the build. It reads the identity from one module in the
code, `crates/jungle-identity`, which is also where the Arena component gets what it
reports through `info()`. The files, their sizes and their hashes are measured from the
files built.

So is the digest of the sources: one SHA-256 over everything the build read, with line
ends left out. It says that the release was built from the sources around it, and
`npm test` checks that by working the digest out again.

The same sources built the same bytes, file for file, from a fresh checkout of this
commit on the system the release was built on (Windows). Whether they would on another
system was not measured, and is not to be counted on: Rust writes the separators of its
own system into the paths it stores. So count on the hash of a file, and not on a build
elsewhere giving that file.

Nothing in `release/` is converted by git on its way in or out (`.gitattributes` sees to
that), so `(cd release && sha256sum -c SHA256.txt)` holds in every checkout, whatever the
system's setting for line ends.

## Play

**On the web:** <https://glm-jungle.pages.dev>

**Straight from a clone, with nothing else.** Open `release/index.html`: double-click it,
or give its path to a browser. It is one file with the whole game in it, and needs no
server, no network and no build.

In the game's menu, **Download Arena .wasm** saves the entrant under its release name.
The saved file is byte for byte the `release/<release filename>.wasm` of this release.

**On your own machine, over HTTP.** The site is the `dist/` folder the build makes, and
"Publish" below says how it is deployed. To try it, run `npm run preview` and open the
address it prints. Opening `dist/index.html` directly from the file system is not the way
to play it: that page loads separate files, and Chromium (so Chrome and Edge) and WebKit
refuse to fetch them from a file, which leaves it on its loading screen. Firefox happens
to allow it. For playing from a file there is `release/index.html`.

## Controls

| What | How |
|---|---|
| Move | Click one of your pieces, then one of the marked squares. Click the piece again to put it down. |
| Keyboard | Arrow keys move the cursor, Enter selects and moves. |
| Undo | `U`, or Ctrl+Z (Command+Z on a Mac). Takes back your last move and the engine's reply; in AI vs AI it takes back two moves and pauses. |
| Flip the board | `F`. Changes only the way the board is shown. |
| Sound | `M`. The choice is remembered. |
| Back | Escape: closes a sheet, or returns to the menu. |

You choose Human vs AI or AI vs AI, Easy, Medium or Hard, your colour and who moves
first. On Hard the engine has one second for a move. It answers sooner only where more
search cannot change the move.

## Rules

A game is won by moving a piece into the other side's den, or by capturing every piece
of the other side. A side with no legal move on its turn loses.

- Pieces capture an enemy piece of equal or lower rank. The rat is the exception: it
  captures the elephant, and the elephant cannot capture the rat.
- Only the rat may enter the water. A rat in the water and a piece on land cannot
  capture each other.
- The lion jumps across three water squares and the tiger across two. A rat of either
  side in the water blocks the jump.
- A piece on an enemy trap can be captured by any enemy piece. You cannot enter your
  own den.
- The game is drawn when the same position occurs a third time, or after 100 moves in a
  row without a capture.

The page's **How to play** sheet has all of this, and so does the rules profile,
`rules/desktop-jungle-v2.json`, which is the authority: the build stops if the file's
SHA-256 is not the digest in the table above.

## What is where

```
crates/
  jungle-core/      the rules (the referee) and the engine (search and evaluation)
  jungle-render/    the board art: a software renderer that draws frames into pixels
  jungle-identity/  THE identity: the model, the code agent, the platform, the versions
  jungle-entry/     the match adapter: a position and a legal list go in, a move or a
                    frame comes out; the Arena component and the page both use it
  jungle-arena/     the Arena component (wit-bindgen)
  jungle-fixture/   a fixture opponent for the conformance host
  jungle-worker/    the page's engine, in a Web Worker
  jungle-app/       the page itself (Yew)
  jungle-bench/     strength tooling: throughput, paired duels, a duel against the
                    engine of the release before
wit/jungle.wit                the Arena contract
rules/desktop-jungle-v2.json  the rules profile
src/                         the page around the WebAssembly: loaders, backdrop, styles
tools/                       the build, the conformance host, the end-to-end suites
tests/                       the JS tests: the independent referee, admission, parity,
                             the release
release/                     what is released: one HTML file, the entrant, the hashes
docs/                        the strength report, how to run conformance, evidence
wrangler.jsonc               the site's project on Cloudflare Pages
.github/workflows/ci.yml     what GitHub checks for every change
```

## How it runs

| Part | Where it runs | What it does |
|---|---|---|
| Rules | The page's WebAssembly | Decides what is legal and when a game is over. |
| Engine | A Web Worker where the browser allows one on that page; otherwise the page's own thread, in short slices | Searches for a move. On Hard it searches against a wall-clock deadline of one second, less an allowance for the move to reach the screen. |
| Board art | The page's WebAssembly | Draws the board into pixels, with the renderer the Arena component uses. |
| Menus, input, sound | The page's WebAssembly | The screens, the keyboard and pointer, and sounds made in the browser. |
| JavaScript | The page | A small loader: the loading screen, starting the worker, the download. |
| Arena component | The Arena's own worker | The same rules and the same engine, limited by a node budget because a component has no clock, and the same board art at the Arena's frame size. |

The page's engine and the Arena component are two builds of the same code. A test
(`tests/parity.test.ts`) checks that with the same position, level, seed and node budget
they choose the same move, and that the page's rules agree with an independent referee.

## Build

You need Node.js 22 or newer, Rust **1.94.1** (pinned in `rust-toolchain.toml`) with the
`wasm32-unknown-unknown` target, **wasm-pack 0.15.0**, **wasm-bindgen 0.2.130** (the version
`Cargo.lock` names, which wasm-pack looks for on its own), and **wasm-tools 1.263.0**:

```sh
rustup toolchain install 1.94.1 --target wasm32-unknown-unknown
cargo install wasm-pack --version 0.15.0 --locked
cargo install wasm-bindgen-cli --version 0.2.130 --locked
cargo install wasm-tools --version 1.263.0 --locked
```

Then, from a clean clone:

```sh
npm ci
npm run build
```

`npm run build` is `node tools/build.mjs`. It makes everything that is released:

| Output | What it is |
|---|---|
| `dist/` | The site: several files, to be served over HTTP. |
| `release/<release filename>.wasm` | The Arena component. |
| `release/index.html` | The whole game in one file. |
| `release/SHA256.txt` | The hashes of the two files in `release/`. |
| `tools/conformance/fixture-opponent.wasm` | The fixture opponent of the conformance host, built from `crates/jungle-fixture`. |

It also rewrites the table at the top of this file. It uploads and deploys nothing.
Both files in `release/` are committed, so a clone can play and upload without building.

The WebAssembly is optimised with the Binaryen the project pins (`binaryen` in
`package.json`). The build stops unless that one was used, so the files do not depend on
how the build was started.

`.github/workflows/ci.yml` has GitHub run the checks that hold on any machine, for every
push and pull request: the Rust and JS suites, Clippy for the machine and for the
browser, a build from a clean clone, and the conformance matches. It has not run yet: it
was added on a branch that has not been pushed since.

To change the look of the page or the board, edit the sources and build again: nothing
in `release/index.html` is meant to be edited.

## Develop

```sh
npm run dev          # builds the WebAssembly without optimisations, then serves the
                     # page with Vite's development server and rebuilds on a change
```

## Tests

| Command | What it checks |
|---|---|
| `npm test` | The Rust suite (rules, referee, engine, renderer, identity, the page's own logic), then the JS suite: the independent referee, the Arena admission checklist on the committed release component, the component's behaviour in matches, the parity of the page's engine with the component, and that the release was built from the sources as they are. Builds the components first if they are missing. |
| `npm run test:e2e` | The built site, served on a loopback port, in Chromium: a game against the engine to its end, a full AI-vs-AI game on Hard with every move timed, undo during a search, the download of the committed component, and a worker that cannot load, dies or falls silent. |
| `npm run test:e2e -- --browser firefox --quick` | The same, shorter, in another engine: `firefox`, `webkit`, or the installed `chrome` and `msedge`. |
| `npm run test:e2e -- --at https://…` | The same suite against a site that is served already, such as the published one; with `--quick` as well, the shorter form of it. |
| `npm run test:release` | The same suite on `release/index.html` opened by `file://` in Chromium, including that the downloaded `.wasm` is the committed one. |
| `npm run test:release -- --browser webkit --quick` | The same in another engine. |
| `npm run test:host` | The conformance host page in Chromium: a whole match on screen, a result, and a replay. |
| `npm run conformance` | The conformance run without a browser: the release component plays the fixture opponent as Red, as Blue and against itself. |
| `cargo run --release -p jungle-bench -- help` | Strength tooling: throughput, paired duels, sweeps. |

Before the browser suites, build (`npm run build`): they test what was built.

## Look at the artifacts

```sh
(cd release && sha256sum -c SHA256.txt)   # the files are the ones recorded
wasm-tools component wit release/<release filename>.wasm   # what the component imports and exports
```

The component must import only `jungle:arena/display@1.0.0` and export only
`jungle:arena/game@1.0.0`; `tools/components.mjs` checks that every time it builds.
The admission checklist the Arena applies is run against the release file by
`tests/arena-admission.test.ts`.

## Publish

Nothing in this repository publishes anything on its own: not the build, not the tests,
not CI. The steps below are the ones to run by hand. The site was deployed by them on
2026-12-08; the entrant has not been uploaded.

### The site, on Cloudflare Pages

The site is the `dist/` folder. Every path in it is relative, so it works from any
address. `wrangler.jsonc` names the project it belongs to, `glm-jungle`, and the folder
that is uploaded.

1. `npm run build`, then `(cd release && sha256sum -c SHA256.txt)`.
2. `npx wrangler pages deploy --branch main`

   The folder and the project's name come from `wrangler.jsonc`. Wrangler labels a
   deployment with the git branch it is run from, and only the project's production
   branch, `main`, changes the live address: from another branch, name it, as above. With
   changes that are not committed, Wrangler asks before it deploys; `--commit-dirty`
   answers that in advance. If the project has another name:
   `--project-name <that name>`.

3. Wrangler prints the address. To put the suite of this repository on that address:

   ```sh
   node tools/e2e/site.mjs --quick --at <the address>
   ```

   It plays in Chromium, and checks among the rest that **Download Arena .wasm** saves
   the file that is committed in `release/`, byte for byte. `--browser firefox` (or
   `webkit`, `chrome`, `msedge`) puts it in another browser.

4. Then look at it by hand, on that address:
   - the game loads, and a person can finish a game;
   - the `.wasm` is served as `application/wasm`, as the network view of the browser's
     developer tools shows;
   - it plays in Chrome, Edge, Firefox and Safari.
5. Record the address and the date below.

### The entrant, in the Jungle Arena

1. In the game, choose **Download Arena .wasm**, or take `release/<release filename>.wasm`.
2. Check its SHA-256 against the table above: `(cd release && sha256sum -c SHA256.txt)`.
3. Open the Arena's upload page, `https://jungle-leaderboard.pages.dev/arena/upload/`,
   choose the file, and wait for every stage of its admission: size, header, identity,
   contract, transpilation, metadata and the smoke test. The seven stages the Arena
   applies are the seven that `tests/arena-admission.test.ts` runs on the committed file,
   and `npm test` runs that.
4. Play it in the left seat and in the right seat, against another entrant and against
   itself, and reopen a replay.
5. Record the date, the file and the outcomes below.

## Record of the Arena and the deployment

| What | Value |
|---|---|
| Live site | <https://glm-jungle.pages.dev> |
| Deployed on | 2026-12-08, as the project's production deployment `dbd85438`, with `npx wrangler pages deploy --branch main` |
| The published site, by the suite | 2026-12-08: Chromium, Firefox, WebKit, Chrome and Edge, 49 of 49 each; its page and every asset the bytes that were built; the three `.wasm` files served as `application/wasm` |
| The published site, by hand | Not looked at by hand. Safari was not tried |
| Arena entry | Not uploaded. |
| Uploaded on | — |
| File uploaded, and its SHA-256 | — |
| Admission | — |
| Left seat, right seat, against itself | — |
| A replay reopened | — |

## Conformance and strength

- [How to run the conformance host](docs/conformance.md): the release component plays
  the bundled fixture opponent in the browser, or without one.
- [The strength report](docs/strength-results.md): what each change to the engine was
  measured against, and the release against the version before it.

## Browser coverage

Measured with the suite in `tools/e2e/site.mjs` on 2026-12-08, on the release recorded in
the table at the top of this file. The records, each with what its checks measured, are in
[docs/release-evidence](docs/release-evidence/README.md).

| Browser | `release/index.html`, from the file system | `dist/`, served on a loopback port | <https://glm-jungle.pages.dev>, as published |
|---|---|---|---|
| Chromium 151.0.7922.34 (Playwright's) | 54 of 54 checks | 54 of 54 checks | 49 of 49, the short form |
| Firefox 153.0 (Playwright's) | 50 of 50, the short form | 50 of 50, the short form | 49 of 49, the short form |
| WebKit 26.5 (Playwright's) | 50 of 50, the short form | 50 of 50, the short form | 49 of 49, the short form |
| Chrome 158.0.8127.108 (installed) | 50 of 50, the short form | 50 of 50, the short form | 49 of 49, the short form |
| Edge 158.0.4370.61 (installed) | 50 of 50, the short form | 50 of 50, the short form | 49 of 49, the short form |

- In every one of them the engine ran in a Web Worker, and the page was up in 1.2 to 4.0
  seconds.
- On Hard, the 370 engine moves timed in the two full runs all reached the page within a
  second of their request; the slowest took 887 ms. Where the page was given no worker,
  the engine ran on the page's own thread and its moves came within the second too; the
  slowest of them, over all the runs, took 982 ms.
- No page wrote a console error or threw an exception in any run.

**What publishing showed.** Over a loopback port the page's stylesheet is always there
before the page's script. On the published site it was not, once, in WebKit: the backdrop,
which takes its colours from the palette in that stylesheet, stayed undrawn and the page
logged an error. The page now looks for the palette once a frame until it is there, and
the suite holds the stylesheet back on one of its pages, so that it happens every time
the suite runs. One floor of the suite moved with it. With the engine on the page's own
thread, the page has to keep drawing at least 12 frames a second, where it had to keep 15:
WebKit, as Playwright builds it on Windows, paints in software and reads 14 to 22 frames
on that path, and a floor of 15 sat on what is measured.

**Safari was not tried**: it does not run on Windows. WebKit, as Playwright builds it, is
the engine behind Safari, and is the nearest to it there is here. Nor was a phone or the
Arena, and nobody has looked at the published site by hand: see "Record of the Arena and
the deployment".

## Credits

The headings are set in **Cinzel**, by Natanael Gama, under the SIL Open Font License 1.1
(`src/assets/fonts/OFL-Cinzel.txt`). Every other piece of art, and every sound, is made by
the game's own code, with one exception: the tab's icon, a few shapes written by hand in
`index.html`, in the colours of the palette.
