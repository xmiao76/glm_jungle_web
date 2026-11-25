//! Official game state and adjudication for rules profile `desktop-jungle-v2`.
//!
//! The referee is the only code that decides when a game ends. It drives the standalone
//! game, the repetition counts the engine needs, and the repository's conformance tests.
use crate::position::*;
use crate::tables::Tables;
use std::collections::HashMap;

/// Consecutive plies without a capture after which a game is drawn.
pub const NO_CAPTURE_LIMIT: u32 = 100;
/// Occurrences of one position after which a game is drawn.
pub const REPETITION_OCCURRENCES: u32 = 3;

/// Life cycle of a match. `Won` and `Forfeited` carry a winner; the other two do not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Playing,
    Won,
    Drawn,
    Forfeited,
}

/// Why a match ended. An empty reason while playing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    Den,
    Elimination,
    Immobilization,
    Repetition,
    NoCapture,
    Timeout,
    Trap,
    InvalidMove,
}
impl Reason {
    /// The string the Arena wire carries for this reason.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Den => "den",
            Self::Elimination => "elimination",
            Self::Immobilization => "immobilization",
            Self::Repetition => "repetition",
            Self::NoCapture => "no-capture",
            Self::Timeout => "timeout",
            Self::Trap => "trap",
            Self::InvalidMove => "invalid-move",
        }
    }
    /// The reasons a forfeit may carry.
    pub fn is_forfeit(self) -> bool {
        matches!(self, Self::Timeout | Self::Trap | Self::InvalidMove)
    }
}

/// One side's move, as the history and the wire carry it: source and destination squares.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Ply {
    pub src: u8,
    pub dst: u8,
}
impl Ply {
    pub const fn new(src: u8, dst: u8) -> Self {
        Self { src, dst }
    }
    /// Converts an encoded core move. Only `(src, dst)` survive; captures are implied.
    pub fn from_encoded(mv: i32) -> Self {
        Self::new(from(mv) as u8, to(mv) as u8)
    }
}

/// Why a commit was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Illegal {
    /// The match already ended.
    Finished,
    /// The move is not in the legal list for the side to move.
    NotLegal,
    /// `forfeit` was given a reason that only a board result may carry.
    NotForfeit,
}

/// Why a replayed history was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReplayError {
    /// Index of the first ply that could not be committed.
    pub ply: usize,
    /// Why it was refused.
    pub cause: Illegal,
}

/// Everything that makes a position repeat: all 63 squares and the side to move.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PositionKey([u8; SQ + 1]);
impl PositionKey {
    pub fn of(position: &Position) -> Self {
        let mut key = [0u8; SQ + 1];
        key[..SQ].copy_from_slice(&position.grid);
        key[SQ] = position.side;
        Self(key)
    }
}

/// A match from the opening (or a synthetic position) to a committed result.
///
/// The revision starts at 0 and advances once per committed move; a forfeit advances it
/// once more without adding a move and keeps the board, turn, counters and history.
#[derive(Clone, Debug)]
pub struct Match {
    pub position: Position,
    /// The side that moved first. Fixed for the whole match.
    pub first: u8,
    pub rev: u32,
    /// Every committed move, oldest first.
    pub history: Vec<Ply>,
    /// Consecutive plies without a capture.
    pub no_capture_plies: u32,
    pub phase: Phase,
    pub winner: Option<u8>,
    pub reason: Option<Reason>,
    /// Animals each side has captured, in capture order.
    captured: [Vec<u8>; 3],
    /// How often each position has occurred so far, the starting position included.
    occurrences: HashMap<PositionKey, u32>,
    /// Zobrist key of every position so far, oldest first. The engine uses them to
    /// recognise repetitions while it searches.
    keys: Vec<u64>,
}
impl Match {
    /// A fresh match from the opening with `first` to move. Red moves first by default.
    pub fn opening(first: u8, t: &Tables) -> Self {
        Self::from_position(Position::opening(first, t), first, 0, t)
    }
    /// A match that starts in a synthetic position with the side to move from `position`.
    /// The given position counts as its first occurrence and nothing is adjudicated yet:
    /// terminal results are only committed after a move.
    pub fn from_position(
        position: Position,
        first: u8,
        no_capture_plies: u32,
        _t: &Tables,
    ) -> Self {
        let mut occurrences = HashMap::new();
        occurrences.insert(PositionKey::of(&position), 1);
        let first_key = position.hash.key();
        Self {
            position,
            first: if first == BLUE { BLUE } else { RED },
            rev: 0,
            history: Vec::new(),
            no_capture_plies,
            phase: Phase::Playing,
            winner: None,
            reason: None,
            captured: [const { Vec::new() }; 3],
            occurrences,
            keys: vec![first_key],
        }
    }
    /// Rebuilds a match by replaying `history` from the opening, as a wire snapshot allows.
    pub fn replay(first: u8, history: &[Ply], t: &Tables) -> Result<Self, ReplayError> {
        let mut match_ = Self::opening(first, t);
        for (ply, &next) in history.iter().enumerate() {
            match_
                .commit(next, t)
                .map_err(|cause| ReplayError { ply, cause })?;
        }
        Ok(match_)
    }
    /// The side to move. Meaningful while playing; after a forfeit it is the side that
    /// would have moved.
    pub fn to_play(&self) -> u8 {
        self.position.side
    }
    pub fn is_playing(&self) -> bool {
        self.phase == Phase::Playing
    }
    /// Every legal move for the side to move, sorted by source square then destination.
    pub fn legal(&self, t: &Tables) -> Vec<Ply> {
        self.position
            .moves(self.position.side, t)
            .into_iter()
            .map(Ply::from_encoded)
            .collect()
    }
    pub fn is_legal(&self, ply: Ply, t: &Tables) -> bool {
        self.legal(t).contains(&ply)
    }
    /// The last committed move, if any.
    pub fn last(&self) -> Option<Ply> {
        self.history.last().copied()
    }
    /// The animals `side` has captured, in capture order.
    pub fn captured(&self, side: u8) -> &[u8] {
        &self.captured[side as usize]
    }
    /// Zobrist key of every position so far, the starting position first.
    pub fn keys(&self) -> &[u64] {
        &self.keys
    }
    /// How often `position`, with its side to move, has occurred in this match.
    pub fn occurrences_of(&self, position: &Position) -> u32 {
        self.occurrences
            .get(&PositionKey::of(position))
            .copied()
            .unwrap_or(0)
    }
    /// Applies one legal move for the side to move and adjudicates the result.
    pub fn commit(&mut self, ply: Ply, t: &Tables) -> Result<(), Illegal> {
        if !self.is_playing() {
            return Err(Illegal::Finished);
        }
        let mv = self
            .position
            .moves(self.position.side, t)
            .into_iter()
            .find(|&mv| Ply::from_encoded(mv) == ply)
            .ok_or(Illegal::NotLegal)?;
        let mover = self.position.side;
        let victim = cap(mv);
        if victim != 0 {
            self.captured[mover as usize].push(pt(victim));
        }
        self.position.make(mv, t);
        self.keys.push(self.position.hash.key());
        self.history.push(ply);
        self.rev += 1;
        self.no_capture_plies = if victim != 0 {
            0
        } else {
            self.no_capture_plies + 1
        };
        let key = PositionKey::of(&self.position);
        let occurrences = {
            let seen = self.occurrences.entry(key).or_default();
            *seen += 1;
            *seen
        };
        self.adjudicate(mover, occurrences, t);
        Ok(())
    }
    /// Ends the match in the opponent's favour. Board, turn, counters and history stay as
    /// they are and the revision advances once.
    pub fn forfeit(&mut self, loser: u8, reason: Reason) -> Result<(), Illegal> {
        if !self.is_playing() {
            return Err(Illegal::Finished);
        }
        if !reason.is_forfeit() {
            return Err(Illegal::NotForfeit);
        }
        self.phase = Phase::Forfeited;
        self.winner = Some(other(loser));
        self.reason = Some(reason);
        self.rev += 1;
        Ok(())
    }
    /// Checks the five ending conditions in the canonical order.
    fn adjudicate(&mut self, mover: u8, occurrences: u32, t: &Tables) {
        let opponent = other(mover);
        // 1. The enemy den is reached. 2. The opponent has no pieces left.
        if self.position.winner() == mover {
            self.phase = Phase::Won;
            self.winner = Some(mover);
            let enemy_den = DEN[opponent as usize];
            self.reason = Some(if owner(self.position.grid[enemy_den]) == mover {
                Reason::Den
            } else {
                Reason::Elimination
            });
            return;
        }
        // 3. The opponent has no legal move.
        if self.position.moves(opponent, t).is_empty() {
            self.phase = Phase::Won;
            self.winner = Some(mover);
            self.reason = Some(Reason::Immobilization);
            return;
        }
        // 4. The same position (all squares and side to move) occurs for the third time.
        if occurrences >= REPETITION_OCCURRENCES {
            self.phase = Phase::Drawn;
            self.reason = Some(Reason::Repetition);
            return;
        }
        // 5. 100 consecutive plies without a capture.
        if self.no_capture_plies >= NO_CAPTURE_LIMIT {
            self.phase = Phase::Drawn;
            self.reason = Some(Reason::NoCapture);
        }
    }
}
