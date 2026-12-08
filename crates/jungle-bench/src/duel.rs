//! Paired games between two engines: each pairing plays one opening twice, with the
//! colours swapped, so neither engine benefits from the position or from moving first.
use crate::player::Player;
use crate::stats::Outcome;
use jungle_core::tables::random32;
use jungle_core::{BLUE, Match, RED, Reason, Tables};
use std::sync::{
    Mutex,
    atomic::{AtomicUsize, Ordering},
};

/// Settings of one duel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DuelOptions {
    /// Number of pairings; each pairing is two games.
    pub pairs: usize,
    /// Random plies that open every game.
    pub opening_plies: usize,
    pub seed: u32,
    /// Games played at the same time.
    pub workers: usize,
    /// A safety net for games that somehow never end.
    pub max_plies: u32,
}
impl Default for DuelOptions {
    fn default() -> Self {
        Self {
            pairs: 50,
            opening_plies: 6,
            seed: 1,
            workers: 8,
            max_plies: 1200,
        }
    }
}

/// The opening of pairing `index`: the canonical start followed by seeded random plies.
/// The same index and options always give the same opening, so a duel can be reproduced.
/// An opening whose random plies happened to end the game is redrawn.
pub fn opening(index: usize, options: &DuelOptions, tables: &Tables) -> Match {
    (0u32..)
        .map(|attempt| {
            let mut state = options
                .seed
                .wrapping_mul(2_654_435_761)
                .wrapping_add(index as u32 * 1_000_003)
                .wrapping_add(attempt.wrapping_mul(79_919));
            let mut game = Match::opening(RED, tables);
            for _ in 0..options.opening_plies {
                let legal = game.legal(tables);
                // A playing match always has a legal move; a finished one has none.
                if legal.is_empty() {
                    break;
                }
                let pick = random32(&mut state) as usize % legal.len();
                game.commit(legal[pick], tables)
                    .expect("a move picked from the legal list commits");
            }
            game
        })
        .find(Match::is_playing)
        .unwrap_or_else(|| Match::opening(RED, tables))
}

/// Plays one game from `opening`. `a` plays the colour `a_side`, `b` the other one; the
/// outcome is A's.
pub fn play_game(
    a: &mut dyn Player,
    b: &mut dyn Player,
    a_side: u8,
    opening: &Match,
    tables: &Tables,
    max_plies: u32,
) -> (Outcome, Match) {
    let mut game = opening.clone();
    while game.is_playing() && game.rev < max_plies {
        let to_play = game.to_play();
        let mover: &mut dyn Player = if to_play == a_side { a } else { b };
        let ply = mover.choose(&game);
        match game.commit(ply, tables) {
            Ok(()) => {}
            // An engine of these rules has no move the referee rejects. For it, a
            // rejected move is a defect, and is not played around.
            Err(error) if !mover.plays_by_other_rules() => {
                panic!("{ply:?} by side {to_play} rejected: {error:?}")
            }
            // An engine written for other rules has named a move these rules do not
            // allow. As in the Arena, it loses the game.
            Err(_) => game
                .forfeit(to_play, Reason::InvalidMove)
                .expect("a playing match can be forfeited by the side to move"),
        }
    }
    // Beyond the safety net the game counts as a draw for both engines.
    let outcome = if game.is_playing() {
        Outcome::Draw
    } else {
        Outcome::of(game.winner, a_side)
    };
    (outcome, game)
}

/// Builds a fresh player. One is built per pairing, so no state is shared between games.
pub type Factory<'a> = dyn Fn() -> Box<dyn Player> + Sync + 'a;

/// Called after each pairing with its index, A's two outcomes, why each game ended and
/// the number of plies of the first game.
pub type PairListener<'a> = dyn Fn(usize, [Outcome; 2], [Option<Reason>; 2], u32) + Sync + 'a;

/// Plays every pairing and returns the two outcomes of each: A as Red, then A as Blue.
pub fn run(
    make_a: &Factory,
    make_b: &Factory,
    options: &DuelOptions,
    tables: &Tables,
    on_pair: &PairListener,
) -> Vec<[Outcome; 2]> {
    let mut results = vec![[Outcome::Draw, Outcome::Draw]; options.pairs];
    let results = Mutex::new(&mut results);
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..options.workers.clamp(1, options.pairs.max(1)) {
            scope.spawn(|| {
                loop {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    if index >= options.pairs {
                        return;
                    }
                    let opening = opening(index, options, tables);
                    // A as Red, then A as Blue. Red always moves first.
                    let (as_red, red_game) = play_game(
                        make_a().as_mut(),
                        make_b().as_mut(),
                        RED,
                        &opening,
                        tables,
                        options.max_plies,
                    );
                    let (as_blue, blue_game) = play_game(
                        make_a().as_mut(),
                        make_b().as_mut(),
                        BLUE,
                        &opening,
                        tables,
                        options.max_plies,
                    );
                    results.lock().expect("results lock")[index] = [as_red, as_blue];
                    on_pair(
                        index,
                        [as_red, as_blue],
                        [red_game.reason, blue_game.reason],
                        red_game.rev,
                    );
                }
            });
        }
    });
    results.into_inner().expect("results lock").to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::EnginePlayer;
    use crate::spec;
    use jungle_core::referee::Ply;

    fn options(pairs: usize) -> DuelOptions {
        DuelOptions {
            pairs,
            opening_plies: 4,
            workers: 2,
            ..DuelOptions::default()
        }
    }

    #[test]
    fn an_opening_is_reproducible_playable_and_distinct() {
        let tables = Tables::default();
        let settings = options(3);
        for index in 0..3 {
            let first = opening(index, &settings, &tables);
            assert!(first.is_playing());
            assert_eq!(first.history.len(), settings.opening_plies as usize);
            assert_eq!(first.position, opening(index, &settings, &tables).position);
        }
        assert_ne!(
            opening(0, &settings, &tables).history,
            opening(1, &settings, &tables).history
        );
    }

    #[test]
    fn a_duel_reports_two_games_per_pairing() {
        let tables = Tables::default();
        let seen = Mutex::new(Vec::new());
        let results = run(
            &|| Box::new(EnginePlayer::new(spec::parse("nodes=300").unwrap())),
            &|| Box::new(EnginePlayer::new(spec::parse("nodes=300,seed=5").unwrap())),
            &options(2),
            &tables,
            &|index, outcomes, reasons, plies| {
                seen.lock().unwrap().push((index, outcomes, reasons, plies))
            },
        );
        assert_eq!(results.len(), 2);
        let seen = seen.into_inner().unwrap();
        assert_eq!(seen.len(), 2);
        // Workers finish in any order, so sort before comparing the pairing indices.
        let mut indices: Vec<usize> = seen.iter().map(|(index, _, _, _)| *index).collect();
        indices.sort_unstable();
        assert_eq!(indices, (0..2).collect::<Vec<_>>());
        for (index, outcomes, reasons, plies) in seen {
            assert_eq!(results[index], outcomes);
            assert!(plies >= 4, "the first game ran past the opening");
            // A finished game always has a reason that matches its outcome.
            for (outcome, reason) in outcomes.iter().zip(reasons) {
                match (outcome, reason) {
                    (Outcome::Win | Outcome::Loss, Some(reason)) => assert!(
                        !reason.is_forfeit()
                            && !matches!(reason, Reason::Repetition | Reason::NoCapture),
                        "{outcome:?} ended by {reason:?}"
                    ),
                    (Outcome::Draw, Some(reason)) => assert!(
                        matches!(reason, Reason::Repetition | Reason::NoCapture),
                        "a draw ended by {reason:?}"
                    ),
                    (_, None) => panic!("a game below the ply cap has a reason"),
                }
            }
        }
    }

    /// Names a move no rules allow: a piece from one corner of the board to the other.
    struct NamesAnIllegalMove;
    impl Player for NamesAnIllegalMove {
        fn choose(&mut self, _: &Match) -> Ply {
            Ply::new(0, 62)
        }
    }

    /// The same, but for an engine written for other rules than the referee's.
    struct WrittenForOtherRules(NamesAnIllegalMove);
    impl Player for WrittenForOtherRules {
        fn choose(&mut self, game: &Match) -> Ply {
            self.0.choose(game)
        }
        fn plays_by_other_rules(&self) -> bool {
            true
        }
    }

    #[test]
    fn an_engine_written_for_other_rules_loses_the_game_in_which_it_names_an_illegal_move() {
        let tables = Tables::default();
        let opening = opening(0, &options(1), &tables);
        let to_play = opening.to_play();
        let (outcome, game) = play_game(
            &mut WrittenForOtherRules(NamesAnIllegalMove),
            &mut EnginePlayer::new(spec::parse("nodes=300").unwrap()),
            to_play,
            &opening,
            &tables,
            1200,
        );
        assert_eq!(outcome, Outcome::Loss, "the engine that named the move loses");
        let opponent = if to_play == RED { BLUE } else { RED };
        assert_eq!(game.winner, Some(opponent));
        assert_eq!(game.reason, Some(Reason::InvalidMove));
        // Nothing was played after the refused move: the forfeit adds the one revision.
        assert_eq!(game.rev, opening.rev + 1);
    }

    #[test]
    #[should_panic(expected = "rejected")]
    fn an_engine_of_these_rules_that_names_an_illegal_move_stops_the_duel() {
        let tables = Tables::default();
        let opening = opening(0, &options(1), &tables);
        let _ = play_game(
            &mut NamesAnIllegalMove,
            &mut EnginePlayer::new(spec::parse("nodes=300").unwrap()),
            opening.to_play(),
            &opening,
            &tables,
            1200,
        );
    }

    #[test]
    fn an_identical_engine_scores_even_against_itself() {
        // Same spec and the same seeds: both games of a pairing replay the same moves
        // with the colours swapped, so A wins one and loses the other, or both are drawn.
        let tables = Tables::default();
        let results = run(
            &|| Box::new(EnginePlayer::new(spec::parse("nodes=200").unwrap())),
            &|| Box::new(EnginePlayer::new(spec::parse("nodes=200").unwrap())),
            &options(2),
            &tables,
            &|_, _, _, _| {},
        );
        for pair in results {
            assert_eq!(pair[0].points() + pair[1].points(), 1.0, "{pair:?}");
        }
    }
}
