//! The match adapter shared by every host: the Arena component, the standalone engine
//! worker and the native tools.
//!
//! It speaks the Arena's wire types. A host hands over a snapshot and the legal list and
//! gets back an index into that list; it asks for a frame and gets back RGBA8 pixels.
//! Nothing here reads a clock, so a node budget alone bounds every search and the same
//! inputs always give the same answer.
use jungle_core::position::SQ;
use jungle_core::referee::Ply;
use jungle_core::search::DEFAULT_TT_BITS;
use jungle_core::{Engine, Limits, Match, Position, Proof, SearchConfig, SearchOptions, Tables};
use jungle_render::{FrameView, Piece, Renderer, ResultBanner, Side};
use std::fmt::Write as _;

/// Messages for the hosts that talk JSON. Needs the `serde` feature.
#[cfg(feature = "serde")]
pub mod protocol;

/// The renderer scale of the Arena frame: 448 by 576 pixels.
const FRAME_SCALE: u32 = 1;
/// The Arena's smallest meaningful budgets deserve a small table, which is also quick
/// to clear. Larger budgets get larger ones.
const TABLE_BITS_BY_BUDGET: [(u32, u32); 4] = [
    (4_096, 12),
    (32_768, 14),
    (262_144, 16),
    (u32::MAX, DEFAULT_TT_BITS),
];

/// How much weaker the lower levels search, by a documented rule: each gets a share of
/// the node budget and may search no deeper than a fixed depth.
pub const MEDIUM_SHARE: u32 = 4;
pub const MEDIUM_DEPTH: u8 = 6;
pub const EASY_SHARE: u32 = 16;
pub const EASY_DEPTH: u8 = 2;

/// A difficulty level, as the Arena names it.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "lowercase"))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Easy,
    Medium,
    Hard,
}

/// What a host tells the entrant when a match starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    /// The side this instance plays. It changes nothing about how well it plays.
    pub seat: Side,
    pub difficulty: Level,
    pub seed: u32,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            seat: Side::Red,
            difficulty: Level::Medium,
            seed: 0,
        }
    }
}

/// Life cycle of a match, as the wire reports it.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "lowercase"))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    Playing,
    Won,
    Drawn,
    Forfeited,
}

/// A position as the Arena hands it over.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub rev: u32,
    /// The 63 squares; `None` where a square is empty.
    pub board: Vec<Option<Piece>>,
    pub first_side: Side,
    pub to_play: Side,
    /// Every committed move, oldest first, as `(src, dst)`.
    pub history: Vec<(u8, u8)>,
    pub no_capture_plies: u32,
    pub status: Status,
    pub winner: Option<Side>,
    pub reason: String,
}
impl Snapshot {
    /// The wire view of a match the core referee adjudicates.
    pub fn of(game: &Match) -> Self {
        let board = game.position.grid.map(Piece::of).to_vec();
        Self {
            rev: game.rev,
            board,
            first_side: Side::of(game.first),
            to_play: Side::of(game.to_play()),
            history: game.history.iter().map(|ply| (ply.src, ply.dst)).collect(),
            no_capture_plies: game.no_capture_plies,
            status: match game.phase {
                jungle_core::Phase::Playing => Status::Playing,
                jungle_core::Phase::Won => Status::Won,
                jungle_core::Phase::Drawn => Status::Drawn,
                jungle_core::Phase::Forfeited => Status::Forfeited,
            },
            winner: game.winner.map(Side::of),
            reason: game
                .reason
                .map_or(String::new(), |reason| reason.as_str().to_owned()),
        }
    }
    /// The last move, if the match has one.
    pub fn last_move(&self) -> Option<(u8, u8)> {
        self.history.last().copied()
    }
}

/// What `info()` reports about the entrant.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Metadata {
    pub title: String,
    pub game_version: String,
    pub model: String,
    pub code_agent: String,
    pub model_platform: String,
    pub github_url: String,
    pub engine_version: String,
    pub runtime: String,
    pub rules_id: String,
    pub rules_digest: String,
}
/// The entrant's metadata, read from the identity module.
pub fn metadata() -> Metadata {
    Metadata {
        title: jungle_identity::title(),
        game_version: jungle_identity::GAME_VERSION.to_owned(),
        model: jungle_identity::MODEL.to_owned(),
        code_agent: jungle_identity::CODE_AGENT.to_owned(),
        model_platform: jungle_identity::MODEL_PLATFORM.to_owned(),
        github_url: jungle_identity::GITHUB_URL.to_owned(),
        engine_version: jungle_identity::ENGINE_VERSION.to_owned(),
        runtime: jungle_identity::RUNTIME.to_owned(),
        rules_id: jungle_identity::RULES_ID.to_owned(),
        rules_digest: jungle_identity::RULES_DIGEST.to_owned(),
    }
}

/// The search limits of a level at a node budget. Hard uses the whole budget; the lower
/// levels get a share of it and a depth cap.
pub fn limits(level: Level, node_budget: u32) -> Limits {
    let (share, depth) = match level {
        Level::Hard => (1, None),
        Level::Medium => (MEDIUM_SHARE, Some(MEDIUM_DEPTH)),
        Level::Easy => (EASY_SHARE, Some(EASY_DEPTH)),
    };
    Limits {
        nodes: Some(node_budget / share),
        depth,
        time_ms: None,
    }
}

/// One request for a move.
#[derive(Clone, Copy, Debug)]
pub struct Ask<'a> {
    pub state: &'a Snapshot,
    /// The host's sorted legal list for the side to play.
    pub legal: &'a [(u8, u8)],
    pub limits: Limits,
    pub seed: u32,
    /// Whether the transposition table may keep what earlier, shallower requests
    /// learned. A request that keeps it is not a pure function of its inputs, so only
    /// a host that advances one depth at a time should ask for that.
    pub keep_table: bool,
}

/// A move chosen for a request, and how it was found.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Decision {
    /// The chosen move's index in the legal list the host supplied.
    pub index: u32,
    /// Deepest iteration that completed; 0 when only static ordering was possible.
    pub depth: i32,
    /// Score of the move for the side to move.
    pub score: f64,
    /// Positions visited.
    pub nodes: u64,
    /// Milliseconds spent; 0 when no clock was given.
    pub elapsed_ms: f64,
    pub proven: Option<Proof>,
}
impl Decision {
    /// The answer given when the position was not searched at all.
    pub const UNSEARCHED: Decision = Decision {
        index: 0,
        depth: 0,
        score: 0.0,
        nodes: 0,
        elapsed_ms: 0.0,
        proven: None,
    };
}

/// One entrant in one match. Every host keeps one per seat; nothing is shared between
/// instances.
pub struct Competitor {
    settings: Settings,
    engine: Engine,
    table_bits: u32,
    renderer: Option<Renderer>,
    /// Reused between frames so that rendering does not allocate.
    board: Vec<Option<Piece>>,
}
impl Default for Competitor {
    fn default() -> Self {
        Self {
            settings: Settings::default(),
            engine: Engine::new(DEFAULT_TT_BITS),
            table_bits: DEFAULT_TT_BITS,
            renderer: None,
            board: vec![None; SQ],
        }
    }
}
impl Competitor {
    /// Called once at the start of a match. The board art is drawn here, so the first
    /// frame is ready at once.
    pub fn init(&mut self, settings: Settings) {
        self.settings = settings;
        self.renderer = Some(Renderer::new(FRAME_SCALE));
    }
    /// An entrant that searches but will never draw: no board art is prepared.
    pub fn thinker(settings: Settings) -> Self {
        Self {
            settings,
            ..Self::default()
        }
    }
    pub fn settings(&self) -> Settings {
        self.settings
    }
    /// Picks a move: the index of the chosen move in `legal`, the host's sorted list.
    pub fn choose_move(&mut self, state: &Snapshot, legal: &[(u8, u8)], node_budget: u32) -> u32 {
        self.decide(
            Ask {
                state,
                legal,
                limits: limits(self.settings.difficulty, node_budget),
                seed: self.settings.seed,
                keep_table: false,
            },
            &mut || 0.0,
            &mut |_| {},
        )
        .index
    }
    /// Answers one request for a move and reports how the move was found.
    ///
    /// `clock` returns milliseconds and is only read while `ask.limits.time_ms` is
    /// set. `on_iteration` receives the decision of every iteration that completes.
    pub fn decide(
        &mut self,
        ask: Ask<'_>,
        clock: &mut dyn FnMut() -> f64,
        on_iteration: &mut dyn FnMut(&Decision),
    ) -> Decision {
        let Ask {
            state,
            legal,
            limits,
            seed,
            keep_table,
        } = ask;
        let fallback = Decision {
            index: if legal.is_empty() {
                0
            } else {
                fallback_index(state, legal)
            },
            ..Decision::UNSEARCHED
        };
        // Without a move to name, or on a board the rules cannot read, nothing is
        // searched: the fallback stands.
        let Some(position) = position_of(state, &self.engine.tables).filter(|_| !legal.is_empty()) else {
            return fallback;
        };
        let options = SearchOptions {
            limits,
            seed,
            history: history_keys(state, &position, &self.engine.tables),
            quiet_plies: state.no_capture_plies,
            config: SearchConfig::default(),
        };
        self.fit_table(limits.nodes.unwrap_or(u32::MAX));
        // The index of the search's move in the host's list.
        let index_of = |best: jungle_core::Move| {
            let (src, dst) = best.squares();
            legal
                .iter()
                .position(|&(s, d)| usize::from(s) == src && usize::from(d) == dst)
                .map_or(fallback.index, |index| index as u32)
        };
        let tell = |result: &jungle_core::SearchResult| Decision {
            index: result.best_move.map_or(fallback.index, index_of),
            depth: result.depth,
            score: result.score,
            nodes: result.nodes,
            elapsed_ms: result.elapsed_ms,
            proven: result.proven,
        };
        let searched = if keep_table {
            self.engine
                .search_deeper(&position, &options, clock, &mut |step| {
                    on_iteration(&tell(step))
                })
        } else {
            self.engine
                .search(&position, &options, clock, &mut |step| {
                    on_iteration(&tell(step))
                })
        };
        match searched {
            Ok(result) if result.best_move.is_some() => tell(&result),
            _ => fallback,
        }
    }
    /// Draws one frame of 448 by 576 opaque RGBA8 pixels, top row first.
    pub fn render(&mut self, state: &Snapshot, flipped: bool, progress: u16) -> Vec<u8> {
        self.board.fill(None);
        for (square, piece) in self.board.iter_mut().zip(state.board.iter()) {
            *square = *piece;
        }
        let view = FrameView {
            board: &self.board,
            flipped,
            last_move: state.last_move(),
            progress,
            to_play: (state.status == Status::Playing).then_some(state.to_play),
            result: result_banner(state),
        };
        let renderer = self
            .renderer
            .get_or_insert_with(|| Renderer::new(FRAME_SCALE));
        renderer.draw_rgba(&view)
    }
    /// Sizes the transposition table to the budget, which keeps small searches quick.
    fn fit_table(&mut self, nodes: u32) {
        let bits = TABLE_BITS_BY_BUDGET
            .iter()
            .copied()
            .find(|&(up_to, _)| nodes <= up_to)
            .map_or(DEFAULT_TT_BITS, |(_, bits)| bits);
        if bits != self.table_bits {
            self.engine.tt = jungle_core::search::Transposition::new(bits);
            self.table_bits = bits;
        }
    }
}

/// The core position of a snapshot, or `None` when its board is not a legal position.
fn position_of(state: &Snapshot, tables: &Tables) -> Option<Position> {
    let mut pieces: jungle_core::Pieces = Vec::with_capacity(16);
    for (square, piece) in state.board.iter().enumerate().take(SQ) {
        if let Some(piece) = piece {
            pieces.push([
                piece.animal.index() as u8 + 1,
                piece.side.code(),
                (square / 7) as u8,
                (square % 7) as u8,
            ]);
        }
    }
    Position::from_pieces(&pieces, state.to_play.code(), tables).ok()
}
/// Zobrist keys of every position played so far, for the repetition rule. The history
/// is replayed from the opening; if that fails, the current position is all the search
/// is told about.
fn history_keys(state: &Snapshot, position: &Position, tables: &Tables) -> Vec<u64> {
    let history: Vec<Ply> = state
        .history
        .iter()
        .map(|&(src, dst)| Ply::new(src, dst))
        .collect();
    Match::replay(state.first_side.code(), &history, tables)
        .map_or_else(|_| vec![position.hash.key()], |game| game.keys().to_vec())
}
/// A move to play when the search cannot be trusted with the position: a capture if
/// there is one, else a den entry, else the first move of the list.
fn fallback_index(state: &Snapshot, legal: &[(u8, u8)]) -> u32 {
    let enemy_den = match state.to_play {
        Side::Red => jungle_render::DEN_BLUE,
        Side::Blue => jungle_render::DEN_RED,
    };
    let captures = |dst: u8| {
        state
            .board
            .get(dst as usize)
            .is_some_and(|piece| piece.is_some_and(|piece| piece.side != state.to_play))
    };
    legal
        .iter()
        .position(|&(_, dst)| captures(dst))
        .or_else(|| legal.iter().position(|&(_, dst)| dst == enemy_den))
        .unwrap_or(0) as u32
}
/// The band for a finished match, or `None` while play continues.
fn result_banner(state: &Snapshot) -> Option<ResultBanner> {
    (state.status != Status::Playing).then(|| ResultBanner {
        winner: state.winner,
        reason: reason_of(&state.reason),
    })
}
fn reason_of(text: &str) -> jungle_render::Reason {
    match text {
        "den" => jungle_render::Reason::Den,
        "elimination" => jungle_render::Reason::Elimination,
        "immobilization" => jungle_render::Reason::Immobilization,
        "repetition" => jungle_render::Reason::Repetition,
        "no-capture" => jungle_render::Reason::NoCapture,
        "timeout" => jungle_render::Reason::Timeout,
        "trap" => jungle_render::Reason::Trap,
        "invalid-move" => jungle_render::Reason::InvalidMove,
        _ => jungle_render::Reason::Unknown,
    }
}

/// A compact description of a snapshot for logs.
pub fn describe(state: &Snapshot) -> String {
    let pieces = state.board.iter().flatten().count();
    let mut text = format!(
        "rev {} {} to move, {pieces} pieces, {} plies, quiet {}, {:?}",
        state.rev,
        state.to_play.label(),
        state.history.len(),
        state.no_capture_plies,
        state.status
    );
    if let Some(winner) = state.winner {
        let _ = write!(text, ", winner {}", winner.label());
    }
    if !state.reason.is_empty() {
        let _ = write!(text, ", reason {}", state.reason);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use jungle_core::{BLUE, RED};

    #[test]
    fn the_table_grows_with_the_budget() {
        let mut entrant = Competitor::default();
        entrant.fit_table(1_000);
        assert_eq!(entrant.table_bits, 12);
        entrant.fit_table(20_000);
        assert_eq!(entrant.table_bits, 14);
        entrant.fit_table(100_000);
        assert_eq!(entrant.table_bits, 16);
        entrant.fit_table(500_000);
        assert_eq!(entrant.table_bits, DEFAULT_TT_BITS);
        // Fitting again at the same budget keeps the table.
        entrant.fit_table(600_000);
        assert_eq!(entrant.table_bits, DEFAULT_TT_BITS);
    }

    #[test]
    fn the_wire_pieces_of_a_snapshot_match_the_codes_the_rules_engine_stores() {
        let tables = Tables::default();
        let game = Match::opening(RED, &tables);
        for (square, piece) in Snapshot::of(&game).board.iter().enumerate() {
            let stored = game.position.grid[square];
            assert_eq!(piece.map(Piece::code), (stored != 0).then_some(stored));
        }
        assert_eq!(Snapshot::of(&game).first_side, Side::Red);
        assert_eq!(Side::Red.code(), RED);
    }

    #[test]
    fn every_wire_reason_has_a_label() {
        let reasons = [
            ("den", "DEN REACHED"),
            ("elimination", "EVERY PIECE CAPTURED"),
            ("immobilization", "NO LEGAL MOVE"),
            ("repetition", "THREEFOLD REPETITION"),
            ("no-capture", "100 PLIES WITHOUT CAPTURE"),
            ("timeout", "TIME RAN OUT"),
            ("trap", "ENGINE CRASHED"),
            ("invalid-move", "ILLEGAL MOVE"),
            ("", "MATCH OVER"),
            ("anything else", "MATCH OVER"),
        ];
        for (wire, label) in reasons {
            assert_eq!(reason_of(wire).label(), label, "{wire:?}");
        }
    }

    #[test]
    fn descriptions_name_the_position() {
        let tables = Tables::default();
        let text = describe(&Snapshot::of(&Match::opening(RED, &tables)));
        assert!(
            text.starts_with("rev 0 RED to move, 16 pieces, 0 plies, quiet 0, Playing"),
            "{text}"
        );
        assert!(!text.contains("winner"));
        let mut state = Snapshot::of(&Match::opening(BLUE, &tables));
        state.status = Status::Forfeited;
        state.winner = Some(Side::Blue);
        state.reason = "timeout".to_owned();
        let text = describe(&state);
        assert!(
            text.contains("BLUE to move")
                && text.contains("winner BLUE")
                && text.contains("reason timeout"),
            "{text}"
        );
    }
}
