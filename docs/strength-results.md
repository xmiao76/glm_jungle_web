# Strength report

Every change to the engine earns its place by measurement. This report says what each
change was measured against, and what came of it, for the current release first; the
reports of the releases before it follow unchanged.

All of it was measured on one workstation, with both sides on the same machine at the same
time, so that ratios are comparable. None of it is a promise about other hardware.

## Third release (v3.0.0)

### How a change is measured

`jungle-bench` plays paired duels: every opening is played twice, once with each engine as
Red, from six random opening plies. At 20,000 nodes a move, which is the Arena's budget,
a search is a pure function of its inputs and nothing depends on how busy the machine is.

```sh
cargo run --release -p jungle-bench -- duel --a SPEC --b default --games 600 --workers 2
```

A SPEC is `default`, a search setting such as `no-lmr-aggressive` or `tt=14`, or a weight
such as `w.rat_ele=40`. Every specification starts from the Arena's budget of 20,000
nodes; `nodes=` replaces it, and `time=100` limits by time alone, or by whichever of the
two comes first when `nodes=` is given as well. The score is A's, with a draw counted as
half, and the verdict is the 95% interval: a change is adopted only when the interval lies
wholly above an even score. A wide interval that straddles 50% is not a gain, however
promising its middle looks; it is a reason to play more games.

Three sets of weights saw the changes, each on the defaults of its day: the defaults the
engine started with, then `rat_ele=40`, then `rat_ele=40,adv_w_elephant=2`.

### Round 1: every search default and every weight, at two values

2026-11-24. 36 duels of 200 games each. [The complete log](strength/round-1-search-defaults-and-weights.txt).

No search default was beaten. Turning each one off, or trading it for its alternative,
made no difference that 200 games could see, except one: aggressive LMR, replaced by a
fixed reduction of one ply, lost.

| Variant (A) against the defaults | W–D–L | Score | 95% interval | Elo | Verdict |
|---|---:|---:|---|---:|---|
| `no-lmr-aggressive` (a fixed one-ply reduction) | 65–43–92 | 43.2% | ±6.9% | −47 | worse; aggressive LMR kept |
| `no-den-extension` | 78–32–90 | 47.0% | ±6.9% | −21 | no difference shown |
| `w.rat_ele=160` | 67–48–85 | 45.5% | ±6.9% | −31 | no difference shown |
| `w.rat_ele=40` | 91–41–68 | 55.8% | −8 to +88 | +40 | worth more games (round 2) |
| `w.adv_spread=10` | 87–42–71 | 54.0% | −20 to +76 | +28 | worth more games (round 2) |

The other variants all fell between 47% and 53%: `no-aspiration`, `no-futility`, `rfp`,
`null-move`, `countermove`, `qsee-prune`, `tt=14`, `tt=16`, and the weights `den_threat`,
`den_defense`, `mobility`, `pst_phase_max`, `center_file`, `rat_water`,
`ele_water_adjacent` and `home_defense_dog`.

Five settings gave the very same games as each other, all 84–32–84 with the same
endings: `w.race_w` at 10 and at 50, `w.max_den_dist` at 12 and at 20, and
`w.trap_danger_near=4`. That is what a setting does when it changes nothing the search
ever saw. `max_den_dist` cannot: both den terms are linear in the distance and stop at
that weight, the farthest square from a den is 11 steps away, and so with 12, 16 or 20 the
difference cancels between the two sides. `race_w` enters only once little material is
left on the board, and `trap_danger_near` only while a piece stands on an enemy trap beside
an enemy piece; in 200 games neither turned a move. They are left as they are.

### Round 2: confirmation, at 600 games

2026-11-24. [The complete log](strength/round-2-confirmation.txt).

The defaults against themselves scored exactly 50.0%, with an interval of ±4.0%, which is
what a fair pairing looks like.

| Variant (A) against the defaults | W–D–L | Score | 95% interval | Elo | Verdict |
|---|---:|---:|---|---:|---|
| `default` | 245–110–245 | 50.0% | −28 to +28 | 0 | the harness is fair |
| **`w.rat_ele=40`** | 281–140–179 | **58.5%** | **+31 to +88** | **+60** | **adopted** |
| `w.rat_ele=0` | 268–145–187 | 56.8% | +19 to +75 | +47 | better than 80, worse than 40 |
| `w.home_defense_cat=8` | 261–121–218 | 53.6% | −3 to +53 | +25 | no difference shown |
| `w.home_defense_dog=12` | 242–130–228 | 51.2% | −20 to +36 | +8 | no difference shown |
| `w.adv_spread=10` | 235–135–230 | 50.4% | −25 to +31 | +3 | round 1's 54.0% did not hold |
| `w.den_threat=16` | 218–131–251 | 47.2% | −47 to +9 | −19 | no difference shown |
| `w.rat_water=0` | 224–129–247 | 48.1% | −41 to +14 | −13 | no difference shown |
| `w.adv_spread=6` | 201–117–282 | 43.2% | −75 to −19 | −47 | worse |

`rat_ele` went from 80 to 40. It is what a rat's hold on an elephant is worth: for a rat
within three squares of an enemy elephant, the weight divided by the distance between
them.

### Round 3: a sweep over the weights, stopped

2026-11-25. Every weight at two values, each against the defaults (`rat_ele=40`), 600
games a duel. The sweep was to be 78 duels; it was stopped, by the machine running short of
memory, after 51, and was not restarted. [The complete log, as far as it went](strength/round-3-coordinate-sweep-stopped.txt).

| Weight and value (A) | W–D–L | Score | 95% interval | Elo | Verdict |
|---|---:|---:|---|---:|---|
| **`w.adv_w_elephant=2`** | 251–161–188 | **55.2%** | **+9 to +65** | **+37** | **adopted** |
| `w.adv_w_leopard=4` | 248–150–202 | 53.8% | −1 to +55 | +27 | no difference shown |
| `w.adv_w_tiger=4` | 246–145–209 | 53.1% | −6 to +49 | +21 | no difference shown |
| `w.value_tiger=900` | 188–145–267 | 43.4% | −74 to −18 | −46 | worse |
| `w.value_lion=350` | 179–87–334 | 37.1% | −121 to −63 | −92 | worse |

The other 46 duels showed no difference: every other material value, advance weight and
trap-control weight that was tried, `home_defense_cat` and `home_defense_dog`, `rat_water`
at 3 and at 9, and `rat_water_adjacent=1`.

`adv_w_elephant` went from 1 to 2. An advance weight is what one step of a piece's
advance from its home square is worth to it. Before, the elephant's was the cat's, the
least of any piece; now it is the rat's, the dog's and the wolf's, below the leopard's,
the tiger's and the lion's.

Not swept, for want of memory (27 duels): `rat_water_adjacent` at its other value, and
both values of `ele_water_adjacent`, `center_file`, `den_threat`, `den_defense`, `mobility`,
`rat_ele`, `race_w`, `race_max_mat`, `pst_phase_max`, `trap_danger_near`,
`trap_danger_safe`, `material_scale`, `adv_spread` and `max_den_dist`.

### The two changes together, against where the engine started

2026-12-06. 600 games (300 pairings), six random opening plies, seed 1, 20,000 nodes a
move. [The complete log](strength/final-weights-against-the-starting-weights.txt).

| A | B | W–D–L | Score | 95% interval | Elo | Verdict |
|---|---|---:|---:|---|---:|---|
| the release's weights: `rat_ele=40`, `adv_w_elephant=2` | the weights the engine started this release with: `rat_ele=80`, `adv_w_elephant=1` | 291–139–170 | 60.1% | +43 to +99 | +71 | A is better |

Of the 600 games, 461 ended in a den, 93 by the third repetition and 46 by 100 moves
without a capture.

### How fast the engine searches

`cargo run --release -p jungle-bench -- nps`, on the same machine, 2026-12-06: a mean of
about 2.65 million nodes a second over four positions from the opening to the sixtieth
move, each searched for a million nodes, which is depth 10 or 11. In the Arena the engine
has 20,000 nodes a move, about eight milliseconds of this; in the game it has a time
budget instead, of which Hard's is the better part of a second.

### The release against the second release (v2.0.0)

2026-12-07. 200 games (100 pairings), six random opening plies, seed 1, three games at a
time. [The complete log](strength/release-against-v2.0.0.txt).

The v2.0.0 engine understands only a limit of time, so both engines were given the same
time for a move: 100 ms, which is about 265,000 nodes for the release engine, thirteen
times what it has in the Arena. Its weights were measured at the Arena's budget, and not
at this one.

| A | B | W–D–L | Score | 95% interval | Elo | Verdict |
|---|---|---:|---:|---|---:|---|
| the release engine | the v2.0.0 engine | 95–78–27 | 67.0% | +72 to +174 | +123 | A is better |

Of the 200 games, 121 ended in a den, 49 by the third repetition, 29 by 100 moves
without a capture, and one by a move that the v2.0.0 engine named and these rules do not
allow. Over the 199 games that no seat forfeited, the release engine scored 66.8%, +122
Elo (95%: +71 to +173).

The two engines were written for different rule books, and the match was refereed by
this release's. The rules before the profile let a rat capture from the water onto land;
the profile does not. A move the old engine makes in that belief loses it the game, as it
would in the Arena, which is why a forfeited game is counted, and then summed up without.

**How this was almost wrong.** The first time this comparison was played through, the
release engine scored 39.0%. That was a defect of the tool and not of the engine: a time
limit added to a specification left the Arena's 20,000 nodes in place, which every
specification starts from, so the release engine searched for about eight milliseconds
against the old engine's hundred. What gave it away was the clock. The 200 games finished
in 210 seconds, where two engines thinking for 100 ms a move take about 500. The tool is
fixed, and [that run is kept](strength/release-against-v2.0.0-capped-run.txt) with what
it was.

### How games end

Self-play of the release engine at 20,000 nodes from six random opening plies, 40 games:
30 ended in a den, 6 by the third repetition and 4 by 100 moves without a capture.

## Earlier releases

The sections below are the reports of the releases before this one, kept as they were
written. Their tools (`reference/`, `src/bench`, the Python duel) are no longer in the
repository.

### 1. Node throughput (benchmark parity: same positions as desktop `bench/benchmark.py`)

Time budget 1.0 s per move, fresh TT per search. Node counts include quiescence.

| Position | Side | Python depth | Python nps | TS depth | TS nps | TS/Python nps |
|----------|------|--------------|------------|----------|--------|---------------|
| starting | Blue | 6 | 45,826 | 10 | 834,977 | **18.2x** |
| starting | Red | 6 | 44,080 | 11 | 890,579 | **20.2x** |
| midgame | Blue | 10 | 48,055 | 14 | 906,314 | **18.9x** |
| midgame | Red | 9 | 56,703 | 15 | 1,420,961 | **25.1x** |
| tactical | Blue | 17 | 89,534 | 28 | 2,381,283 | **26.6x** |
| tactical | Red | 18 | 89,661 | 28 | 2,545,060 | **28.4x** |

**Gate ">= 5x node throughput from the starting position": PASSED (18-20x).**
Search depth within equal budgets is 4-10 plies deeper across the board.

Environment: Python 3.12.9 (desktop repo `python -m bench.benchmark`) vs
Node 24.13.0 (`npm run bench -- 1.0`) on the same Windows machine (2026-08-18).

Per-budget depth from the starting position (equal budgets, both engines):

| Budget | Python depth (Blue/Red) | TS depth (Blue/Red) | TS nps |
|--------|-------------------------|---------------------|--------|
| 0.4 s  | 6 / 6                   | 9 / 9               | ~770k-900k |
| 1.2 s  | 6 / 6                   | 11 / 11            | ~860k-880k |
| 3.0 s  | 6 / 6                   | 11 / 12            | ~850k-860k |

(Python's predictive time management plateaus at depth 6 from the start
position even with a 3 s budget; the TS engine's higher nps converts the same
budgets into 3-6 extra plies.)

### 2. Config duels (in-process, TS-vs-TS)

Each candidate vs the shipped defaults, alternating colors, seeded random
openings (first 6 plies random), shared per-side TTs, 3-fold/400-move draw rule.
Score is from the candidate's perspective (win=1, draw=0.5).

| # | Change vs baseline | Budget | Games | W-L-D | Score | Verdict |
|---|--------------------|--------|-------|-------|-------|---------|
| 1 | rfp ON | 0.15s | 40 | 16-16-8 | 50.0% | No gain at TS depths (matches desktop's finding). **Keep OFF.** |
| 2 | null-move ON | 0.15s | 40 | 15-15-10 | 50.0% | No gain. **Keep OFF.** |
| 3 | LMR fixed 1-ply (vs aggressive) | 0.15s | 40 | 9-22-9 | 33.8% | **Aggressive LMR confirmed** (deep search makes reductions safe). |
| 4 | futility OFF | 0.15s | 40 | 14-17-9 | 46.3% | Futility confirmed mildly positive. **Keep ON.** |
| 5 | den-extension OFF | 0.15s | 40 | 19-13-8 | 57.5% | Suggestive -> retested. |
| 5b | den-extension OFF (confirm) | 0.2s | 60 | 21-20-19 | 50.8% | Pooled ~50.8% over 100 games: NEUTRAL. **Keep ON** (no change without evidence). |

Net result: every shipped default re-validated at the TS depth profile
(depth 8-11 vs Python's 5-6); no default flipped. The strength gain over the
desktop engine comes from raw speed (18-27x nps -> 4-10 extra plies) with the
duel-tuned heuristic set intact.

#### 2b. Round 2 (v1.1, further levers)

| # | Candidate | Games | W-L-D | Score | Verdict |
|---|-----------|-------|-------|-------|---------|
| 6 | Countermove heuristic ON | 40 | 14-18-8 | 45.0% | **Rejected** — no gain over killers/history. |
| 7 | SEE-lite quiescence pruning ON | 40 | 12-17-11 | 43.8% | **Rejected** — loses tactical precision. |
| 8 | Both ON | 40 | 15-14-11 | 51.2% | **Rejected** — even. |
| - | TT 2^21 -> 2^22 | - | - | - | Not taken: 2^21 entries already covers 1-3M-node searches; doubling adds memory for no reachable depth. |
| - | Opening book / lazy-SMP | - | - | - | Skipped: marginal strength per complexity at current depth. |

All flags ship OFF (defaults unchanged); the engine remains behaviorally
identical to the configuration that scored 91.3% in the cross-language gate,
so no gate re-run was required.

### 3. Cross-language duel gate (TS Node vs desktop Python, equal budgets)

| Date | Budget | Games | TS wins | Python wins | Draws | TS score | Gate (>= 65%) |
|------|--------|-------|---------|--------------|-------|----------|---------------|
| 2026-08-19 | 3 s/move | 40 | **34** | 1 | 5 | **91.3%** | **PASSED** |

Setup: `npm run duel -- --games 40 --time 3 --parallel 4` — the TS engine in
Node vs the desktop Python engine via `tools/py_duel_engine.py`, colors
alternating, seeded 6-ply random openings, both engines with persistent
per-side transposition tables, draw rule enforced by the harness
(3-fold / 400 moves; 5 games ended in repetition draws, 35 by den entry or
capture-all, average 55 moves per game). Python's single win came as Blue
(seed 5008).

### 4. Tuning rounds

| # | What was tuned | Data | Result | Applied? |
|---|----------------|------|--------|----------|
| 1 | All positional weights (material frozen), logistic fit + RMSProp + coordinate pass | 7,508 samples from 100 self-play games @ 0.08s | Fit improved holdout only by pushing weights outside sanity bounds (e.g. negative advance weights -- self-play outcome leakage); inside bounds no holdout gain, so the duel gate was never reached | **No change** -- gate correctly refused. The desktop's weight set (itself duel-tuned over many rounds) remains the shipped evaluation. |
| 2 | Same, on leakage-resistant data (9,047 samples; mixed 0.05 s/0.15 s budgets; 10-ply random openings; 32% draws) | Fit DID improve holdout (0.16700 -> 0.16548) by zeroing the advance weights and spiking Elephant to 650 -- outcome leakage again. Duel gate: **16.7% win rate** | **REJECTED** -- outcome-prediction gains that play far worse. Conclusion: Texel tuning on self-play data does not beat this duel-tuned evaluation; the gate is load-bearing. |

Tuning tooling: `npm run selfplay`, `npm run tune` (see src/bench/tune.ts).
The pipeline enforces bounds (material ladder, material-dominance) and the
duel gate is the final arbiter, mirroring bench/tune.py.

### 5. WebAssembly release (v2.0.0, 2026-11-16)

The application UI, Canvas artwork, game controller, rules, evaluation, and
search now run in Rust/WebAssembly. Node engine tools load the same worker
module as the browser. The original TypeScript implementation in `reference/`
remains a development oracle; it is not included in the playable release.
The historical measurements above describe v1.x and are retained unchanged.

#### Regression and release validation

- `npm test`: 156 Vitest tests, 8 Rust game/search tests, and 2 Node
  launcher/package tests passed. WASM parity checks cover more than 1,000
  seeded positions, legal moves, evaluation, hashes, material/PST totals,
  make/undo, and fixed-depth search results.
- TypeScript checking, Rust formatting, and Clippy with warnings denied passed.
- The actual ZIP was extracted into a temporary directory containing spaces,
  outside the repository. `start.cmd --port 0 --no-open` ran from another
  working directory without repository files or npm dependencies.
- Chromium and Firefox passed all 12 difficulty/color/first-mover combinations,
  human moves and AI replies, undo, flip, sound toggle, resizing, search
  cancellation, and missing/corrupt WASM recovery. External network requests
  were blocked. Chromium also completed a 58-ply AI game and restarted it.
- The Firefox sound-toggle assertion now waits for Yew's asynchronous DOM
  update. This was a test timing fix; the tested release bytes were unchanged.
- Self-play, tuning, and local config-duel smoke checks completed. Tuning did
  not change the shipped weights.

The manually distributable archive is `releases/jungle-web-v2.0.0.zip`
(267,568 bytes). Its SHA-256, verified before and after the extracted-package
browser checks, is:

```text
73253ee449babb8dca0fda7f73f8f6343699e281854a6a18d0ad0e7d7eef3f34
```

All 10 asset hashes match `manifest.json`. Packaging did not rebuild or upload
anything. Website deployment commands and Wrangler configuration were removed.
The ZIP and checksum are local release artifacts, intentionally ignored by Git.

#### WebAssembly throughput

Measured sequentially after the duel and browser checks finished, with no other
task workload running: `npm run bench -- 1.0`, then the desktop repository's
`python -m bench.benchmark`. Both use the same six positions, a 1-second budget,
and a fresh transposition table per search. Environment: Windows, Node 24.13.0,
Python 3.12.9, Rust 1.94.1, wasm-pack 0.15.0.

| Position | Side | Python depth | Python nodes/s | WASM depth | WASM nodes/s | WASM/Python |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| starting | Blue | 6 | 37,561 | 11 | 1,283,856 | **34.2x** |
| starting | Red | 6 | 40,644 | 11 | 1,324,396 | **32.6x** |
| midgame | Blue | 9 | 41,663 | 15 | 1,536,370 | 36.9x |
| midgame | Red | 9 | 50,328 | 15 | 1,881,783 | 37.4x |
| tactical | Blue | 16 | 80,507 | 28 | 2,367,664 | 29.4x |
| tactical | Red | 18 | 80,706 | 28 | 2,566,900 | 31.8x |

**Starting-position throughput gate (at least 5x Python): PASSED.**
These are measurements from this workstation, not minimum hardware guarantees.

#### WebAssembly vs Python strength gate

Command: `npm run duel -- --games 40 --time 3 --parallel 4`.
Alternating colors, seeds 5000-5039, six random opening plies, persistent
per-side transposition tables, threefold repetition and the 400-turn cap.
The Node-loaded worker binary is byte-identical to the worker in the ZIP.

| Games | Budget | WASM wins | Python wins | Draws | WASM score | Gate (at least 65%) |
| ---: | --- | ---: | ---: | ---: | ---: | --- |
| 40 | 3 seconds/move | **33** | 1 | 6 | **90.0%** | **PASSED** |

All games completed without harness errors: 34 ended by den entry or
capture-all, and 6 by repetition. The average was 54 full moves. Python's
single win was seed 5012, playing Red. Score counts a win as 1 and a draw as 0.5.
Four games ran concurrently; build/browser verification overlapped part of
the duel, so this wall-clock result is subject to machine-load variation.
It validates the required gate, not a statistically significant strength
comparison with the historical TypeScript release.

The [complete 40-game log](wasm-v2-python-gate.txt) is retained with the source.
Its historical `TS`/`tsIsBlue` labels identify the WASM contestant, retained
for compatibility with the original tooling.
