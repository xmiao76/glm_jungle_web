//! Rules, referee and search engine for Jungle (Dou Shou Qi), rules profile
//! `desktop-jungle-v2`. Pure computation: no I/O, no clock and no platform types, so the
//! same code runs natively, in the Arena component and in the standalone engine worker.
pub mod evaluation;
pub mod game;
pub mod position;
pub mod referee;
pub mod search;
pub mod tables;

pub use position::*;
pub use referee::{Illegal, Match, Phase, Ply, Reason};
pub use search::{
    Engine, Limits, Proof, SearchConfig, SearchError, SearchOptions, SearchResult, MAX_DEPTH, MATE,
};
pub use tables::{Tables, Weights};
/// Version of the crate, which is the game's release version.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
