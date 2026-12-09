# Conformance

What it means for the entrant to conform to the Jungle Arena, and how each part of that
is checked here. All of it runs from the repository with the tools the README names.

## The contract

- `wit/jungle.wit` is the Arena's contract, kept as the brief writes it. A test compares
  it with the brief, character for character.
- The entrant is a WebAssembly **component** that imports only `jungle:arena/display@1.0.0`
  and exports only `jungle:arena/game@1.0.0`. `tools/components.mjs` prints the component's
  world and stops the build unless it is exactly that.
- The rules are the profile `rules/desktop-jungle-v2.json`, whose SHA-256 is fixed in the
  identity module. The build stops when the file does not hash to it, and the component
  reports the digest through `info()`.
- A move is chosen from `(position, legal list, seed, level, node budget)` alone: a
  component has no clock, and the same request has to get the same answer in every
  instance and after every frame.

## The independent referee

`tools/conformance/referee.js` is a second implementation of the rules, written from the
brief's tables. It shares no code with the engine: not the position, not the move
generator, not the referee in `jungle-core`. It is what decides, in every check below,
what is legal and when a game is over. `tests/referee.test.ts` tries it on the brief's
portable cases and its table of adjudications, on the opening for either first mover, and
on replays and forfeits.

## The fixture opponent

`crates/jungle-fixture` is a second component for the same world. It always answers with
legal index 0 and draws a plain grey board, so that its frames cannot be mistaken for the
entrant's. It is built into `tools/conformance/fixture-opponent.wasm`, next to the host,
so that the host can be run without a Rust toolchain.

## What is checked, and by what

| Check | Where | What it says |
|---|---|---|
| Admission | `tests/arena-admission.test.ts`, run by `npm test` | The Arena's seven checks on the committed release component: size, component header, SHA-256 and file name, the printed world against the WIT, transpilation with jco 0.24.0 within 30 s, the metadata, and a smoke test (init, a legal index, two frames) within 20 s. |
| Behaviour in matches | `tests/arena-behaviour.test.ts`, run by `npm test` | The same index from a fresh instance, from a second instance and after renders; two instances of one file that share nothing; the same snapshot drawn the same way twice, and differently when flipped; and whole games rendered at every revision, with the opening in both orientations, a jump, a capture and the result, each sought straight to. |
| One engine, two builds | `tests/parity.test.ts`, run by `npm test` | With the same position, level, seed and node budget, the page's engine and the component choose the same move; and the page's rules agree with the independent referee at every position of whole games. |
| The rules | `cargo test`, run by `npm test` | The brief's portable cases and its table of adjudications, the opening for both first movers, and invariants over seeded random playouts. |
| Matches under the referee | `npm run conformance` | The release component plays the fixture opponent as Red, as Blue and against itself. |
| The host in a browser | `npm run test:host` | Both seats present their frames, a match ends on a result, and a replay can be sought and flipped. |

## Running it

### Without a browser

```sh
npm run build          # writes the component the run plays
npm run conformance
```

This prepares the release component and the fixture opponent for the browser host, then
plays three matches in Node at medium level, seed 20261120 and the Arena's budget of
20,000 nodes a move, each under the independent referee. Each seat has its own instance,
as it has in the Arena. One line is printed for each match: whether it passed, how many
plies it lasted, how it ended, its slowest move, and how long it took.

A match passes when no seat forfeited, no frame was malformed, no call ran over its
time, and every frame that was sought afterwards is the frame the live match showed. A
failed match makes the command exit with an error, which is what CI looks at. The run of
2026-12-07 printed:

```text
PASS  as-red           37 plies  red wins by den     slowest move   10 ms  4.9s
PASS  as-blue          32 plies  blue wins by den    slowest move    7 ms  4.3s
PASS  against-itself  141 plies  red wins by den     slowest move    7 ms  18.4s
```

The frames worth keeping — the opening in both orientations, the first jump, the first
capture and the result of each match — are written as PNG files to
`generated/conformance/run/frames/`, with a summary in `generated/conformance/run/summary.json`.

One match between any two components, the first as Red:

```sh
node tools/conformance/run.mjs --match a.wasm b.wasm --budget 20000 --level medium --seed 20261120
```

### In a browser

```sh
node tools/conformance/run.mjs          # prepares the components, and writes their manifest
node tools/serve.mjs --root .
```

Then open the address it prints, at `/tools/conformance/host.html`. The page shows the
two boards side by side, each drawn by its own instance through `display`, from the
position the host's referee owns. The component for each seat is picked from the manifest
the command wrote. The node budget, the level, the seed and the speed are set on the
page; **Play** and **Step** move the match along; each board has its own flip; and a
slider seeks through the replay.

To check the page rather than look at it:

```sh
npm run test:host                             # Chromium
node tools/e2e/conformance-host.mjs --all     # Chromium, Firefox and WebKit
```

It plays a match to its result, seeks back and flips both boards, and writes its
screenshots to `docs/release-evidence/conformance/`.

## Last run

2026-12-07, on the release component as committed (175,103 bytes, SHA-256 `0c88693d…`),
on the machine the release was built on.

- `npm run conformance`: the three matches above, all passed.
  [The record.](release-evidence/conformance-run.txt)
- `npm run test:host` in Chromium 151.0.7922.34: fourteen checks, all passed: the opening
  on both boards, no malformed frame, a match that ends "Red wins by den" with no seat
  forfeiting, no render past its deadline, no browser error, and a replay sought back to
  revision 5 of 37 with both boards flipped. [The record.](release-evidence/conformance-host.txt)
  Firefox and WebKit were not run against the host that day.

Everything is under [docs/release-evidence](release-evidence/README.md).
