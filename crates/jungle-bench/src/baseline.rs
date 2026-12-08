//! The v2.0.0 engine, built from git history, as a duel opponent for the strength report.
//!
//! It only has a time limit, so a comparison against it runs at equal milliseconds per
//! move rather than at equal node budgets.
use crate::player::Player;
use baseline_core::{Engine as OldEngine, HashPair, SearchOptions as OldOptions};
use jungle_core::Match;
use jungle_core::referee::Ply;
use std::time::Instant;

pub struct BaselinePlayer {
    engine: OldEngine,
    time_ms: f64,
    started: Instant,
}
impl BaselinePlayer {
    /// `time_ms` is the budget per move, the only limit the old engine understands.
    pub fn new(time_ms: f64) -> Self {
        Self {
            engine: OldEngine::new(18),
            time_ms,
            started: Instant::now(),
        }
    }
}
impl Player for BaselinePlayer {
    /// The v2.0.0 engine was written for the rules before the `desktop-jungle-v2`
    /// profile. In those a capture could cross between water and land, which the profile
    /// does not allow, so it now and then names a move this referee rejects. It loses
    /// that game, as it would in the Arena; the report says how many.
    fn plays_by_other_rules(&self) -> bool {
        true
    }
    fn choose(&mut self, game: &Match) -> Ply {
        // The old engine was told about the last 32 positions only.
        let history_keys: Vec<HashPair> = game
            .keys()
            .iter()
            .rev()
            .take(32)
            .rev()
            .map(|&key| HashPair {
                hi: (key >> 32) as u32 as i32,
                lo: key as u32 as i32,
            })
            .collect();
        let options = OldOptions {
            time_limit_ms: self.time_ms,
            max_depth: None,
            history_keys,
            config: Default::default(),
        };
        let started = self.started;
        let mut clock = move || started.elapsed().as_secs_f64() * 1000.0;
        let pieces = game.position.pieces();
        let result = self
            .engine
            .search(
                &pieces,
                game.position.side,
                &options,
                &mut clock,
                &mut |_| {},
            )
            .expect("the old engine accepts a finite time limit");
        let (src, dst) = result
            .best_move
            .unwrap_or_else(|| panic!("no move for a playable position"))
            .squares();
        Ply::new(src as u8, dst as u8)
    }
}
