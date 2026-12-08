//! The two seats of a duel.
use crate::spec::Spec;
use jungle_core::referee::Ply;
use jungle_core::{Engine, Match, SearchOptions, Tables, Weights};
use std::time::Instant;

/// One side of a game. A player is reused for a whole duel; `choose` is called once per
/// move with the official position.
pub trait Player {
    fn choose(&mut self, game: &Match) -> Ply;

    /// Whether this player was written for other rules than the referee's, and so can
    /// name a move that these rules do not allow. Such a move loses it the game, as it
    /// would in the Arena. An engine of these rules has no such move: for it, a rejected
    /// move is a defect, and stops the duel.
    fn plays_by_other_rules(&self) -> bool {
        false
    }
}

/// The current engine, built from a [`Spec`].
pub struct EnginePlayer {
    engine: Engine,
    spec: Spec,
    started: Instant,
}
impl EnginePlayer {
    pub fn new(spec: Spec) -> Self {
        let mut engine = Engine::new(spec.tt_bits);
        if !spec.weights.is_empty() {
            let mut weights = Weights::default();
            for (name, value) in &spec.weights {
                assert!(
                    weights.set(name, *value),
                    "{name} is a weight; checked when parsed"
                );
            }
            engine.tables = Tables::new(weights);
        }
        Self {
            engine,
            spec,
            started: Instant::now(),
        }
    }
}
impl Player for EnginePlayer {
    fn choose(&mut self, game: &Match) -> Ply {
        let options = SearchOptions {
            limits: self.spec.limits,
            // The seed varies the tie-breaks from one position to the next.
            seed: self.spec.seed ^ game.keys().first().copied().unwrap_or(0) as u32,
            history: game.keys().to_vec(),
            quiet_plies: game.no_capture_plies,
            config: self.spec.config,
        };
        let started = self.started;
        let mut clock = move || started.elapsed().as_secs_f64() * 1000.0;
        let result = self
            .engine
            .search(&game.position, &options, &mut clock, &mut |_| {})
            .expect("bench limits are valid");
        let (src, dst) = result
            .best_move
            .unwrap_or_else(|| panic!("no move for a playable position"))
            .squares();
        Ply::new(src as u8, dst as u8)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spec;
    use jungle_core::{BLUE, RED, Tables};

    #[test]
    fn the_player_returns_a_legal_move_for_the_side_to_play() {
        let tables = Tables::default();
        let game = Match::opening(RED, &tables);
        let mut player = EnginePlayer::new(spec::parse("nodes=2000").unwrap());
        let ply = player.choose(&game);
        assert!(game.legal(&tables).contains(&ply));
    }

    #[test]
    fn the_same_spec_plays_the_same_move_twice() {
        let tables = Tables::default();
        let game = Match::opening(RED, &tables);
        let first = EnginePlayer::new(spec::parse("nodes=3000").unwrap()).choose(&game);
        let second = EnginePlayer::new(spec::parse("nodes=3000").unwrap()).choose(&game);
        assert_eq!(first, second);
    }

    #[test]
    fn a_time_limited_player_also_plays() {
        let tables = Tables::default();
        let game = Match::opening(BLUE, &tables);
        let mut player = EnginePlayer::new(spec::parse("time=20").unwrap());
        assert!(game.legal(&tables).contains(&player.choose(&game)));
    }
}
