//! Iterative-deepening alpha-beta search for Jungle with a transposition table.
//!
//! A search depends only on what it is given: the position, the options and, when a time
//! limit is set, the caller's clock. It reads no clock and no randomness of its own and
//! starts from an empty table, so the same inputs always produce the same move.
use crate::{
    evaluation::{enemy_adjacent, evaluate},
    position::*,
    referee::{NO_CAPTURE_LIMIT, REPETITION_OCCURRENCES},
    tables::Tables,
};
use serde::{Deserialize, Serialize};
use std::fmt;

pub const WIN: f64 = 100000.0;
/// A completed score at or beyond this bound proves a win, or a loss, for the side to move.
pub const MATE: f64 = WIN - 64.0;
/// Deepest iteration the search ever attempts.
pub const MAX_DEPTH: u8 = 48;
/// Default transposition table size as a power of two: 262,144 entries, about 6 MiB.
pub const DEFAULT_TT_BITS: u32 = 18;
/// Visited nodes between two looks at the clock while a time limit is set.
const CLOCK_EVERY: u64 = 256;
const EXACT: u8 = 0;
const LOWER: u8 = 1;
const UPPER: u8 = 2;
const MIX: u64 = 0x9E37_79B9_7F4A_7C15;

/// Search features that can be switched off one at a time, for strength experiments.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SearchConfig {
    pub aspiration: bool,
    pub rfp: bool,
    pub futility: bool,
    pub null_move: bool,
    pub lmr_aggressive: bool,
    pub countermove: bool,
    pub qsee_prune: bool,
    pub den_extension: bool,
}
impl Default for SearchConfig {
    fn default() -> Self {
        Self {
            aspiration: true,
            rfp: false,
            futility: true,
            null_move: false,
            lmr_aggressive: true,
            countermove: false,
            qsee_prune: false,
            den_extension: true,
        }
    }
}

/// What ends a search early. Every limit is optional; the first one reached stops the
/// search and the deepest completed iteration decides the move.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Limits {
    /// Most positions the search may visit, the root included. `Some(0)` returns at once.
    pub nodes: Option<u32>,
    /// Deepest iteration allowed. `Some(0)` returns at once.
    pub depth: Option<u8>,
    /// Milliseconds of the caller's clock the whole search may take.
    pub time_ms: Option<f64>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SearchOptions {
    pub limits: Limits,
    /// Seeds the tie-breaks between equally ordered root moves.
    pub seed: u32,
    /// Zobrist key of every position played so far, the current one included. The search
    /// scores a move that repeats a position for the third time as a draw.
    pub history: Vec<u64>,
    /// Plies without a capture already played in the game.
    pub quiet_plies: u32,
    pub config: SearchConfig,
}

/// A result the completed search proved, so more search cannot change the outcome.
///
/// The serde derives on this type and on [`SearchResult`] serve the standalone worker,
/// which exchanges results with the shell as JSON.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Proof {
    Win,
    Loss,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResult {
    /// The move to play. `None` only when the position has no legal move.
    #[serde(rename = "move")]
    pub best_move: Option<Move>,
    /// Score of the move for the side to move.
    pub score: f64,
    /// Deepest iteration that completed; 0 when only static ordering was possible.
    pub depth: i32,
    /// Positions visited, the root included.
    pub nodes: u64,
    /// Nodes per second; 0 when no clock was supplied.
    pub nps: f64,
    /// Milliseconds spent; 0 when no clock was supplied.
    pub elapsed_ms: f64,
    pub proven: Option<Proof>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchError {
    InvalidLimits,
}
impl fmt::Display for SearchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Search limits are invalid: a time limit must be finite and not negative")
    }
}

/// Why a search stopped before finishing an iteration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stop {
    Budget,
    Time,
}
type SearchValue = Result<f64, Stop>;

#[derive(Clone, Copy)]
struct Entry {
    key: u64,
    score: f64,
    mv: i32,
    depth: i8,
    flag: u8,
}
impl Entry {
    const EMPTY: Self = Self {
        key: 0,
        score: 0.0,
        mv: -1,
        depth: -1,
        flag: EXACT,
    };
}

/// Direct-mapped table of positions searched deeper than the ones replacing them.
pub struct Transposition {
    entries: Vec<Entry>,
    shift: u32,
}
impl Transposition {
    pub fn new(bits: u32) -> Self {
        let bits = bits.clamp(10, 24);
        Self {
            entries: vec![Entry::EMPTY; 1usize << bits],
            shift: 64 - bits,
        }
    }
    #[inline]
    fn slot(&self, key: u64) -> usize {
        (key.wrapping_mul(MIX) >> self.shift) as usize
    }
    fn lookup(&self, key: u64) -> Option<Entry> {
        let entry = self.entries[self.slot(key)];
        (entry.depth >= 0 && entry.key == key).then_some(entry)
    }
    fn store(&mut self, key: u64, depth: i32, flag: u8, score: f64, mv: i32) {
        let slot = self.slot(key);
        if self.entries[slot].depth as i32 > depth {
            return;
        }
        self.entries[slot] = Entry {
            key,
            depth: depth as i8,
            flag,
            score,
            mv,
        };
    }
    pub fn clear(&mut self) {
        self.entries.fill(Entry::EMPTY);
    }
}
pub fn score_to_tt(score: f64, ply: i32) -> f64 {
    if score >= MATE {
        score + ply as f64
    } else if score <= -MATE {
        score - ply as f64
    } else {
        score
    }
}
pub fn score_from_tt(score: f64, ply: i32) -> f64 {
    if score >= MATE {
        score - ply as f64
    } else if score <= -MATE {
        score + ply as f64
    } else {
        score
    }
}

pub struct Engine {
    pub tables: Tables,
    pub tt: Transposition,
}
impl Default for Engine {
    fn default() -> Self {
        Self::new(DEFAULT_TT_BITS)
    }
}
impl Engine {
    pub fn new(bits: u32) -> Self {
        Self {
            tables: Tables::default(),
            tt: Transposition::new(bits),
        }
    }
    /// Searches `position` for the side to move.
    ///
    /// `clock` returns milliseconds and is only read while a time limit is set.
    /// `on_iteration` receives the result of every iteration that completes.
    ///
    /// The search starts from an empty transposition table, so it depends on nothing
    /// that was searched before.
    pub fn search(
        &mut self,
        position: &Position,
        opts: &SearchOptions,
        clock: &mut dyn FnMut() -> f64,
        on_iteration: &mut dyn FnMut(&SearchResult),
    ) -> Result<SearchResult, SearchError> {
        self.run(position, opts, clock, on_iteration, true)
    }
    /// Searches like [`Engine::search`], but keeps what the table already holds.
    ///
    /// This lets a caller advance one depth at a time, in separate short calls: each
    /// call finds the shallower iterations already answered in the table and spends
    /// its time on the deeper ones.
    pub fn search_deeper(
        &mut self,
        position: &Position,
        opts: &SearchOptions,
        clock: &mut dyn FnMut() -> f64,
        on_iteration: &mut dyn FnMut(&SearchResult),
    ) -> Result<SearchResult, SearchError> {
        self.run(position, opts, clock, on_iteration, false)
    }
    fn run(
        &mut self,
        position: &Position,
        opts: &SearchOptions,
        clock: &mut dyn FnMut() -> f64,
        on_iteration: &mut dyn FnMut(&SearchResult),
        clear_table: bool,
    ) -> Result<SearchResult, SearchError> {
        let limits = opts.limits;
        if limits.time_ms.is_some_and(|ms| !ms.is_finite() || ms < 0.0) {
            return Err(SearchError::InvalidLimits);
        }
        if clear_table {
            self.tt.clear();
        }
        let side = position.side;
        let mut root_moves = [0; 80];
        let count = position.generate(&mut root_moves, side, &self.tables, false);
        if count == 0 {
            return Ok(SearchResult::default());
        }
        let root_moves = &mut root_moves[..count];
        let mut s = Searcher {
            pos: position.clone(),
            t: &self.tables,
            tt: &mut self.tt,
            clock: None,
            start: 0.0,
            time_ms: limits.time_ms,
            max_nodes: limits.nodes.map(u64::from),
            nodes: 0,
            cfg: opts.config,
            killers: [-1; 128],
            history: vec![0; 8192],
            counter: vec![-1; 16384],
            path: Vec::with_capacity(160),
            played: played_positions(&opts.history),
            draws: 0,
            rng: seed_stream(opts.seed, position.hash.key()),
        };
        if limits.time_ms.is_some() {
            s.clock = Some(clock);
            s.start = s.clock.as_mut().expect("clock just stored")();
        }
        s.path
            .push((position.hash.key(), opts.quiet_plies.min(NO_CAPTURE_LIMIT)));
        s.order(root_moves, 0, -1, -1, false);
        // The fallback is the best move by static ordering; it is returned when no
        // iteration completes, for example at a budget of one node.
        let mut result = SearchResult {
            best_move: Some(Move::decode(root_moves[0])),
            score: evaluate(&s.pos, side, s.t),
            ..Default::default()
        };
        if count == 1 {
            // One legal move: more search cannot change it.
            result.depth = 1;
            result.nodes = 1;
            return Ok(result);
        }
        let mut previous: Option<f64> = None;
        for depth in 1..=limits.depth.unwrap_or(MAX_DEPTH) as i32 {
            let found =
                if s.cfg.aspiration && depth >= 4 && previous.is_some_and(|v| v.abs() < MATE) {
                    let previous = previous.unwrap_or(0.0);
                    let mut delta = 2500.0;
                    let mut alpha = previous - delta;
                    let mut beta = previous + delta;
                    loop {
                        match s.root(depth, alpha, beta) {
                            Err(stop) => break Err(stop),
                            Ok((_, score)) if score <= alpha && alpha > f64::NEG_INFINITY => {
                                alpha = score - delta;
                                delta *= 2.0;
                            }
                            Ok((_, score)) if score >= beta && beta < f64::INFINITY => {
                                beta = score + delta;
                                delta *= 2.0;
                            }
                            Ok(found) => break Ok(found),
                        }
                    }
                } else {
                    s.root(depth, f64::NEG_INFINITY, f64::INFINITY)
                };
            // A stopped iteration is discarded: the move comes from the deepest completed one.
            let Ok((mv, score)) = found else { break };
            result.best_move = Some(Move::decode(mv));
            result.score = score;
            result.depth = depth;
            result = s.timed(result);
            on_iteration(&result);
            previous = Some(score);
            if score >= MATE {
                result.proven = Some(Proof::Win);
                break;
            }
            if score <= -MATE {
                result.proven = Some(Proof::Loss);
                break;
            }
        }
        Ok(s.timed(result))
    }
}
/// Counts the positions in `history`, returning `(key, occurrences)` sorted by key.
fn played_positions(history: &[u64]) -> Vec<(u64, u16)> {
    let mut keys = history.to_vec();
    keys.sort_unstable();
    let mut played: Vec<(u64, u16)> = Vec::with_capacity(keys.len());
    for key in keys {
        match played.last_mut() {
            Some((last, count)) if *last == key => *count += 1,
            _ => played.push((key, 1)),
        }
    }
    played
}
/// Mixing step of splitmix64: every call returns a well-spread 64-bit value.
fn mix(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}
fn seed_stream(seed: u32, position: u64) -> u64 {
    mix(seed as u64 ^ position.rotate_left(32)).wrapping_add(0x9E37_79B9_7F4A_7C15)
}

struct Searcher<'a> {
    pos: Position,
    t: &'a Tables,
    tt: &'a mut Transposition,
    clock: Option<&'a mut dyn FnMut() -> f64>,
    start: f64,
    time_ms: Option<f64>,
    max_nodes: Option<u64>,
    nodes: u64,
    cfg: SearchConfig,
    killers: [i32; 128],
    history: Vec<i32>,
    counter: Vec<i32>,
    /// Zobrist key and quiet-ply count of every position on the current line, the root first.
    path: Vec<(u64, u32)>,
    /// `(key, occurrences)` of every position played in the game, sorted by key.
    played: Vec<(u64, u16)>,
    /// How many draw scores the search has returned so far.
    draws: u64,
    rng: u64,
}
impl Searcher<'_> {
    /// Counts a visited position and stops when a limit is reached.
    #[inline]
    fn tick(&mut self) -> Result<(), Stop> {
        if self.max_nodes.is_some_and(|max| self.nodes >= max) {
            return Err(Stop::Budget);
        }
        self.nodes += 1;
        if let (Some(limit), Some(clock)) = (self.time_ms, self.clock.as_mut())
            && (self.nodes <= 16 || self.nodes.is_multiple_of(CLOCK_EVERY))
            && clock() - self.start >= limit
        {
            return Err(Stop::Time);
        }
        Ok(())
    }
    fn elapsed(&mut self) -> f64 {
        match self.clock.as_mut() {
            Some(clock) => clock() - self.start,
            None => 0.0,
        }
    }
    /// Fills in node count and timing.
    fn timed(&mut self, mut result: SearchResult) -> SearchResult {
        result.nodes = self.nodes;
        result.elapsed_ms = self.elapsed();
        result.nps = if result.elapsed_ms > 0.0 {
            result.nodes as f64 / (result.elapsed_ms / 1000.0)
        } else {
            0.0
        };
        result
    }
    fn quiet(&self) -> u32 {
        self.path.last().map_or(0, |&(_, quiet)| quiet)
    }
    /// Times a position with `key` has already occurred, in the game and on this line.
    #[inline]
    fn played_count(&self, key: u64) -> u32 {
        self.played
            .binary_search_by(|&(played, _)| played.cmp(&key))
            .map_or(0, |index| self.played[index].1 as u32)
    }
    /// True when the current position ends the game as a draw under the v2 rules.
    #[inline]
    fn is_draw(&mut self) -> bool {
        if self.quiet() >= NO_CAPTURE_LIMIT {
            self.draws += 1;
            return true;
        }
        let key = self.pos.hash.key();
        // Recurrences still needed on the line before the current position.
        let needed = (REPETITION_OCCURRENCES - 1).saturating_sub(self.played_count(key));
        if needed == 0 {
            self.draws += 1;
            return true;
        }
        let line = &self.path[..self.path.len() - 1];
        // The same position with the same side to move recurs only every four plies.
        if line.len() < 4 * needed as usize {
            return false;
        }
        let found = line.iter().filter(|&&(played, _)| played == key).count();
        let draw = found >= needed as usize;
        self.draws += u64::from(draw);
        draw
    }
    fn push(&mut self, mv: i32) {
        let quiet = if cap(mv) != 0 { 0 } else { self.quiet() + 1 };
        self.pos.make(mv, self.t);
        self.path.push((self.pos.hash.key(), quiet));
    }
    fn pop(&mut self, mv: i32) {
        self.path.pop();
        self.pos.undo(mv, self.t);
    }
    fn next_random(&mut self) -> u64 {
        self.rng = self.rng.wrapping_add(MIX);
        mix(self.rng)
    }
    fn killer(&self, mv: i32, ply: usize) -> bool {
        ply < 64 && (self.killers[ply * 2] == mv & 4095 || self.killers[ply * 2 + 1] == mv & 4095)
    }
    fn cutoff(&mut self, mv: i32, ply: usize, depth: i32, prev: i32) {
        if ply >= 64 {
            return;
        }
        let ft = mv & 4095;
        if self.killers[ply * 2] == -1 || self.killers[ply * 2] == ft {
            self.killers[ply * 2] = ft
        } else {
            self.killers[ply * 2 + 1] = ft
        }
        let key = hk(self.pos.side, pt(self.pos.grid[from(mv)]), to(mv));
        self.history[key] += depth * depth;
        if self.cfg.countermove && prev >= 0 {
            self.counter[ck(other(self.pos.side), prev)] = ft
        }
    }
    fn order(&mut self, moves: &mut [i32], ply: usize, tt: i32, prev: i32, noisy: bool) {
        let mut scores = [0; 80];
        let side = self.pos.side;
        let enemy = other(side) as usize;
        let counter = if self.cfg.countermove && prev >= 0 {
            self.counter[ck(other(side), prev)]
        } else {
            -1
        };
        // At the root a seeded jitter breaks ties between otherwise equal moves, so the
        // seed varies the choice without overriding anything the heuristics prefer.
        let jitter = u32::from(ply == 0 && !noisy) * 7;
        for (i, &m) in moves.iter().enumerate() {
            let f = from(m);
            let d = to(m);
            let c = cap(m) as usize;
            let code = self.pos.grid[f] as usize;
            let mut v = 0;
            if noisy {
                v = 10000 + self.t.value[c] * 10 - self.t.value[code];
            } else {
                if tt >= 0 && m & 4095 == tt & 4095 {
                    v += 1000000
                }
                if d == DEN[enemy] {
                    v += 500000
                }
                if c != 0 {
                    v += 100000 + self.t.value[c] * 10 - self.t.value[code]
                } else {
                    let ft = m & 4095;
                    if ply < 64 && ft == self.killers[ply * 2] {
                        v += 90000
                    } else if ply < 64 && ft == self.killers[ply * 2 + 1] {
                        v += 80000
                    } else if ft == counter {
                        v += 85000
                    }
                    v += self.history[hk(side, pt(code as u8), d)].min(79000);
                    v += (self.t.manhattan[enemy][f] - self.t.manhattan[enemy][d]) * 5;
                }
                if jitter != 0 {
                    v += (self.next_random() % u64::from(jitter)) as i32;
                }
            }
            scores[i] = v;
        }
        for i in 1..moves.len() {
            let m = moves[i];
            let score = scores[i];
            let mut j = i;
            while j > 0 && scores[j - 1] < score {
                moves[j] = moves[j - 1];
                scores[j] = scores[j - 1];
                j -= 1;
            }
            moves[j] = m;
            scores[j] = score;
        }
    }
    fn root(&mut self, depth: i32, mut alpha: f64, beta: f64) -> Result<(i32, f64), Stop> {
        self.tick()?;
        let mut moves = [0; 80];
        let n = self.pos.generate(&mut moves, self.pos.side, self.t, false);
        let tt = self.tt.lookup(self.pos.hash.key()).map_or(-1, |e| e.mv);
        self.order(&mut moves[..n], 0, tt, -1, false);
        let original = alpha;
        let mut best = f64::NEG_INFINITY;
        let mut best_move = moves[0];
        for (i, &mv) in moves[..n].iter().enumerate() {
            self.push(mv);
            let result = (|| {
                let mut score = if i == 0 {
                    -self.ab(depth - 1, -beta, -alpha, 1, false, -1)?
                } else {
                    -self.ab(depth - 1, -alpha - 1.0, -alpha, 1, false, -1)?
                };
                if i != 0 && alpha < score && score < beta {
                    score = -self.ab(depth - 1, -beta, -alpha, 1, false, -1)?
                }
                Ok(score)
            })();
            self.pop(mv);
            let score = result?;
            if score > best {
                best = score;
                best_move = mv
            }
            alpha = alpha.max(score);
        }
        let flag = if best <= original {
            UPPER
        } else if best >= beta {
            LOWER
        } else {
            EXACT
        };
        self.tt.store(
            self.pos.hash.key(),
            depth,
            flag,
            score_to_tt(best, 0),
            best_move & 4095,
        );
        Ok((best_move, best))
    }
    fn ab(
        &mut self,
        mut depth: i32,
        mut alpha: f64,
        mut beta: f64,
        ply: usize,
        parent_check: bool,
        prev: i32,
    ) -> SearchValue {
        self.tick()?;
        let winner = self.pos.winner();
        if winner != 0 {
            return Ok(if winner == self.pos.side {
                WIN + (64 - ply) as f64
            } else {
                -WIN - (64 - ply) as f64
            });
        }
        if self.is_draw() {
            return Ok(0.0);
        }
        if ply >= 56 {
            return Ok(evaluate(&self.pos, self.pos.side, self.t));
        }
        let side = self.pos.side;
        let check = enemy_adjacent(&self.pos, DEN[side as usize], side, self.t);
        if check && self.cfg.den_extension && !parent_check && ply < 40 {
            depth += 1
        }
        if depth <= 0 {
            return self.quiesce(alpha, beta, 0);
        }
        let key = self.pos.hash.key();
        let mut tt_move = -1;
        if let Some(e) = self.tt.lookup(key) {
            tt_move = e.mv;
            let score = score_from_tt(e.score, ply as i32);
            if e.depth as i32 >= depth {
                if e.flag == EXACT {
                    return Ok(score);
                }
                if e.flag == LOWER && score > alpha {
                    alpha = score
                } else if e.flag == UPPER && score < beta {
                    beta = score
                }
                if alpha >= beta {
                    return Ok(score);
                }
            }
        }
        let cut = beta - alpha <= 1.0;
        if self.cfg.rfp && cut && !check && depth <= 3 && beta.abs() < MATE {
            let stand = evaluate(&self.pos, side, self.t);
            if stand - 140.0 * depth as f64 >= beta {
                return Ok(stand);
            }
        }
        if self.cfg.null_move
            && cut
            && !check
            && depth >= 3
            && beta.abs() < MATE
            && self.pos.count[other(side) as usize] >= 3
        {
            self.pos.null_move(self.t);
            let result = self.ab(
                depth - 1 - if depth > 6 { 3 } else { 2 },
                -beta,
                -beta + 1.0,
                ply + 1,
                false,
                prev,
            );
            self.pos.null_move(self.t);
            let score = -result?;
            if score >= beta && score.abs() < MATE {
                return Ok(score);
            }
        }
        let mut moves = [0; 80];
        let n = self.pos.generate(&mut moves, side, self.t, false);
        if n == 0 {
            return Ok(-WIN - (64 - ply) as f64);
        }
        self.order(&mut moves[..n], ply, tt_move, prev, false);
        let original = alpha;
        let mut best = f64::NEG_INFINITY;
        let mut best_move = -1;
        let mut first = true;
        let enemy_den = DEN[other(side) as usize];
        let fut = if self.cfg.futility && !check && depth <= 2 && alpha.abs() < MATE {
            Some(evaluate(&self.pos, side, self.t) + 120.0 * depth as f64)
        } else {
            None
        };
        let draws_before = self.draws;
        for (i, &mv) in moves[..n].iter().enumerate() {
            let captured = cap(mv);
            let dest = to(mv);
            let killer = self.killer(mv, ply);
            if i > 0
                && captured == 0
                && dest != enemy_den
                && !killer
                && fut.is_some_and(|v| v <= alpha)
            {
                continue;
            }
            self.push(mv);
            let result = (|| {
                let reduction = if !check
                    && i >= 4
                    && depth >= 3
                    && captured == 0
                    && dest != enemy_den
                    && !killer
                {
                    if self.cfg.lmr_aggressive {
                        (1 + depth / 6 + i as i32 / 8).min(3)
                    } else {
                        1
                    }
                } else {
                    0
                };
                let mut score;
                if first {
                    score = -self.ab(depth - 1, -beta, -alpha, ply + 1, check, mv)?;
                    first = false;
                } else {
                    score = -self.ab(
                        depth - 1 - reduction,
                        -alpha - 1.0,
                        -alpha,
                        ply + 1,
                        check,
                        -1,
                    )?;
                    if reduction > 0 && score > alpha {
                        score = -self.ab(depth - 1, -alpha - 1.0, -alpha, ply + 1, check, mv)?
                    }
                    if alpha < score && score < beta {
                        score = -self.ab(depth - 1, -beta, -alpha, ply + 1, check, mv)?
                    }
                }
                Ok(score)
            })();
            self.pop(mv);
            let score = result?;
            if score > best {
                best = score;
                best_move = mv & 4095
            }
            alpha = alpha.max(score);
            if alpha >= beta {
                if captured == 0 && dest != enemy_den {
                    self.cutoff(mv, ply, depth, prev)
                }
                break;
            }
        }
        // A value that depended on a draw on this line is only valid on this line, so it
        // stays out of the table.
        if self.draws == draws_before {
            let flag = if best <= original {
                UPPER
            } else if best >= beta {
                LOWER
            } else {
                EXACT
            };
            self.tt
                .store(key, depth, flag, score_to_tt(best, ply as i32), best_move);
        }
        Ok(best)
    }
    fn quiesce(&mut self, mut alpha: f64, beta: f64, qply: usize) -> SearchValue {
        self.tick()?;
        let winner = self.pos.winner();
        if winner != 0 {
            return Ok(if winner == self.pos.side { WIN } else { -WIN });
        }
        let stand = evaluate(&self.pos, self.pos.side, self.t);
        if stand >= beta {
            return Ok(stand);
        }
        alpha = alpha.max(stand);
        if qply > 16 {
            return Ok(alpha);
        }
        let mut moves = [0; 80];
        let n = self.pos.generate(&mut moves, self.pos.side, self.t, true);
        self.order(&mut moves[..n], 0, -1, -1, true);
        let enemy_den = DEN[other(self.pos.side) as usize];
        for &mv in &moves[..n] {
            let attacker = self.pos.grid[from(mv)];
            let dest = to(mv);
            let captured = cap(mv);
            if self.cfg.qsee_prune
                && captured != 0
                && dest != enemy_den
                && self.t.value[captured as usize] + 150 < self.t.value[attacker as usize]
                && self.t.neighbors[dest].iter().any(|&n| {
                    let c = self.pos.grid[n];
                    c != 0 && owner(c) != owner(attacker) && capture(c, n, attacker, dest)
                })
            {
                continue;
            }
            self.pos.make(mv, self.t);
            let result = self.quiesce(-beta, -alpha, qply + 1);
            self.pos.undo(mv, self.t);
            let score = -result?;
            if score >= beta {
                return Ok(score);
            }
            alpha = alpha.max(score);
        }
        Ok(alpha)
    }
}
fn hk(side: u8, piece: u8, d: usize) -> usize {
    ((side as usize) << 11) | ((piece as usize) << 7) | d
}
fn ck(side: u8, mv: i32) -> usize {
    (((side - 1) as usize) << 13) | (from(mv) << 7) | to(mv)
}
