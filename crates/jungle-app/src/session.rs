//! A game being played in the standalone shell: the official match, plus what the shell
//! needs around it, such as who plays which side, undo, and pausing an AI-vs-AI game.
//!
//! The match is the same `jungle_core::referee::Match` the Arena adapter relies on, so
//! the standalone game and the entrant cannot disagree about the rules.
use jungle_core::referee::{Match, Ply};
use jungle_core::{Reason, Tables};
use jungle_entry::{Level, Snapshot};
use jungle_render::{Animal, Piece, Side};

/// Who sits at the board.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// One side is a person, the other the engine.
    HumanVsAi,
    /// The engine plays both sides and the person watches.
    AiVsAi,
}
impl Mode {
    pub fn name(self) -> &'static str {
        match self {
            Mode::HumanVsAi => "human",
            Mode::AiVsAi => "ai",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Mode::HumanVsAi => "Human vs AI",
            Mode::AiVsAi => "AI vs AI",
        }
    }
}

/// Everything a game starts from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Setup {
    pub mode: Mode,
    pub difficulty: Level,
    /// The side the person plays in [`Mode::HumanVsAi`].
    pub human: Side,
    /// The side that makes the first move.
    pub first: Side,
}
impl Default for Setup {
    fn default() -> Self {
        Self {
            mode: Mode::HumanVsAi,
            difficulty: Level::Medium,
            human: Side::Red,
            first: Side::Red,
        }
    }
}
impl Setup {
    /// The side the engine plays in Human vs AI.
    pub fn engine(&self) -> Side {
        self.human.other()
    }
    /// True when the engine opens the game in Human vs AI.
    pub fn engine_opens(&self) -> bool {
        self.first != self.human
    }
}

/// How a match ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Outcome {
    /// `None` for a draw.
    pub winner: Option<Side>,
    pub reason: Reason,
}

/// One move of the game, for the move list. The referee's history records only
/// squares; this adds what the piece was and whether it captured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MoveNote {
    pub side: Side,
    pub animal: Animal,
    pub src: u8,
    pub dst: u8,
    pub capture: bool,
}
impl MoveNote {
    /// "Elephant 42→35", or with a cross for a capture: what the move list shows.
    pub fn movement(&self) -> String {
        format!(
            "{} {}{}{}",
            self.animal,
            self.src,
            if self.capture { "×" } else { "→" },
            self.dst
        )
    }
}

/// A game in progress, or finished.
#[derive(Clone)]
pub struct Session {
    pub setup: Setup,
    pub game: Match,
    /// AI vs AI only: no move is requested while paused.
    pub paused: bool,
    /// One note per move played, in step with the game's history.
    notes: Vec<MoveNote>,
    tables: Tables,
}
impl Session {
    /// A game from the opening position with the setup's first mover to play.
    pub fn new(setup: Setup) -> Self {
        let tables = Tables::default();
        Self {
            setup,
            game: Match::opening(setup.first.code(), &tables),
            paused: false,
            notes: Vec::new(),
            tables,
        }
    }
    /// The side to play. Meaningful while the game is on.
    pub fn to_play(&self) -> Side {
        Side::of(self.game.to_play())
    }
    pub fn is_playing(&self) -> bool {
        self.game.is_playing()
    }
    /// How the game ended, or `None` while it is still on.
    pub fn outcome(&self) -> Option<Outcome> {
        (!self.is_playing()).then(|| Outcome {
            winner: self.game.winner.map(Side::of),
            reason: self.game.reason.unwrap_or(Reason::Den),
        })
    }
    /// The 63 squares as the rules engine codes them: 0 for an empty square.
    pub fn grid(&self) -> [u8; 63] {
        self.game.position.grid
    }
    pub fn last_move(&self) -> Option<(u8, u8)> {
        self.game.last().map(|ply| (ply.src, ply.dst))
    }
    /// The number of moves played so far.
    pub fn plies(&self) -> usize {
        self.game.history.len()
    }
    /// Every legal move for the side to play, sorted by source and then destination.
    pub fn legal(&self) -> Vec<Ply> {
        self.game.legal(&self.tables)
    }
    /// The moves the piece on `src` may make.
    pub fn legal_from(&self, src: u8) -> Vec<Ply> {
        self.legal().into_iter().filter(|ply| ply.src == src).collect()
    }
    /// True while it is the engine's turn to be asked for a move.
    pub fn engine_to_move(&self) -> bool {
        self.is_playing()
            && !self.paused
            && match self.setup.mode {
                Mode::AiVsAi => true,
                Mode::HumanVsAi => self.to_play() != self.setup.human,
            }
    }
    /// True while the person may move a piece.
    pub fn human_to_move(&self) -> bool {
        self.is_playing()
            && self.setup.mode == Mode::HumanVsAi
            && self.to_play() == self.setup.human
    }
    /// Whether the piece the rules engine codes a square with is the person's, so that
    /// the person may select it now.
    pub fn is_human_piece(&self, code: u8) -> bool {
        code != 0
            && self.human_to_move()
            && Side::of(jungle_core::owner(code)) == self.setup.human
    }
    /// Plays a move for the side to play. `false` when it is not legal or the game is over.
    pub fn play(&mut self, ply: Ply) -> bool {
        let Some(note) = self.note_of(ply) else {
            return false;
        };
        if self.game.commit(ply, &self.tables).is_err() {
            return false;
        }
        self.notes.push(note);
        true
    }
    /// What a move would be if it were played now: the piece that makes it, and
    /// whether it captures.
    fn note_of(&self, ply: Ply) -> Option<MoveNote> {
        let grid = &self.game.position.grid;
        let piece = Piece::of(*grid.get(usize::from(ply.src))?)?;
        Some(MoveNote {
            side: piece.side,
            animal: piece.animal,
            src: ply.src,
            dst: ply.dst,
            capture: grid.get(usize::from(ply.dst)).is_some_and(|&code| code != 0),
        })
    }
    /// One note per move played, in order.
    pub fn notes(&self) -> &[MoveNote] {
        &self.notes
    }
    /// The animals `side` has captured, in capture order.
    pub fn captured_by(&self, side: Side) -> &[u8] {
        self.game.captured(side.code())
    }
    /// The position the engine is asked about.
    pub fn snapshot(&self) -> Snapshot {
        Snapshot::of(&self.game)
    }

    /// The revision [`Session::undo`] would return to, if any.
    ///
    /// In Human vs AI it is the last position where it was the person's turn, so a move
    /// the person regrets and the engine's answer to it are both taken back. In AI vs AI
    /// it is two moves back, which leaves the same side to play.
    pub fn undo_revision(&self) -> Option<u32> {
        let played = self.plies();
        let back = match self.setup.mode {
            Mode::HumanVsAi => 1 + usize::from(self.to_play() == self.setup.human),
            Mode::AiVsAi => 2,
        };
        (played >= back).then(|| (played - back) as u32)
    }
    pub fn can_undo(&self) -> bool {
        self.undo_revision().is_some()
    }
    /// Returns to an earlier position by replaying the game's moves up to that point,
    /// which restores the board, the history, the counters and the side to play.
    pub fn undo(&mut self) -> bool {
        let Some(revision) = self.undo_revision() else {
            return false;
        };
        let history: Vec<Ply> = self.game.history[..revision as usize].to_vec();
        // The moves were legal when they were played, so the replay cannot fail. Should it
        // anyway, the game is left as it was rather than left in pieces.
        let Ok(replayed) = Match::replay(self.game.first, &history, &self.tables) else {
            return false;
        };
        self.game = replayed;
        self.notes.truncate(revision as usize);
        // After stepping back an AI-vs-AI game waits for the visitor.
        self.paused |= self.setup.mode == Mode::AiVsAi;
        true
    }
}

#[cfg(test)]
mod tests;
