//! What the game remembers between one moment and the next.
use crate::board::Flight;
use crate::geometry::Step;
use crate::session::Mode;
use crate::worker::EngineEvent;
use jungle_core::Proof;
use jungle_entry::Level;
use jungle_identity::sha256;
use jungle_render::Side;
use std::rc::Rc;

/// How long a move takes to travel across the board, in milliseconds.
pub const MOVE_ANIMATION_MS: f64 = 240.0;
/// Wait before the engine's next move is asked for, so that a person can follow.
pub const PACE_MS: f64 = 320.0;
/// The page event fired when an engine move arrives. Its detail is a plain object:
/// `level` (`easy`, `medium` or `hard`), `requestedAt` and `arrivedAt` on the page's
/// clock in milliseconds, `latencyMs` between them, `backend` (`worker` or
/// `main-thread`) and `depth`. A test reads it to check that every move is on time.
pub const MOVE_ARRIVED: &str = "jungle-ai-move";
/// How long the button that copies the component's SHA-256 says that it did.
pub const COPIED_FOR_MS: u32 = 2_000;
/// Where a game's seeds start: they vary the engine's choices from one game to the next.
pub const FIRST_SEED: u32 = 0x5EED_2026;

/// Which screen is showing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Menu,
    Game,
}
impl Screen {
    pub fn name(self) -> &'static str {
        match self {
            Screen::Menu => "menu",
            Screen::Game => "game",
        }
    }
}

/// A sheet open over the game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sheet {
    Rules,
    Arena,
}
impl Sheet {
    pub fn name(self) -> &'static str {
        match self {
            Sheet::Rules => "rules",
            Sheet::Arena => "arena",
        }
    }
}

/// The Arena component this build embeds, offered for download.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Arena {
    /// Not asked for yet.
    Unloaded,
    Loading,
    /// The bytes, and their SHA-256.
    Ready { bytes: Rc<Vec<u8>>, sha256: String },
    Failed(String),
}
impl Arena {
    /// The bytes once the page has handed them over.
    pub fn ready(bytes: Vec<u8>) -> Self {
        Arena::Ready { sha256: sha256::hex_digest(&bytes), bytes: Rc::new(bytes) }
    }
    pub fn is_ready(&self) -> bool {
        matches!(self, Arena::Ready { .. })
    }
}

/// What the engine reported about its latest or current search.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SearchInfo {
    pub depth: i32,
    pub score: f64,
    pub nodes: u64,
    /// Whether the search is over.
    pub done: bool,
}
impl SearchInfo {
    pub const THINKING: Self = Self { depth: 0, score: 0.0, nodes: 0, done: false };
}

/// The move on the board right now.
pub struct Animation {
    pub flight: Flight,
    /// The board while the move is in flight: the position before it, empty where the
    /// mover stood and where the piece taken waits, as those two are images over it.
    pub before: Rc<[u8; 63]>,
    pub started: f64,
}

/// An engine's answer that has not been played yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Answer {
    /// The move's index in the legal list the engine was given.
    pub index: u32,
    pub proven: Option<Proof>,
}

/// Everything that can happen to the game.
#[derive(Clone, Debug, PartialEq)]
pub enum Msg {
    /// The next frame, with the page's clock.
    Tick(f64),
    // Setting up.
    Mode(Mode),
    Difficulty(Level),
    HumanSide(Side),
    FirstMover(Side),
    Start,
    Mute,
    Sheet(Option<Sheet>),
    /// Save the Arena component as a file.
    DownloadArena,
    /// The page handed over the component's bytes.
    ArenaBytes(Vec<u8>),
    ArenaFailed(String),
    /// Put the component's SHA-256 on the clipboard.
    CopySha,
    /// Whether the page put it there.
    Copied(bool),
    /// The "Copied" label has been shown long enough.
    CopyExpired,
    // Playing.
    Square(u8),
    Step(Step),
    Confirm,
    Undo,
    Flip,
    Pause,
    NewGame,
    ToMenu,
    Escape,
    // The engine.
    Engine(EngineEvent),
}
