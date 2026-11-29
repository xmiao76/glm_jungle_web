//! Answering a request, without anything that needs a browser.
//!
//! One [`Worker`] answers one request at a time with the Arena entrant's own match
//! adapter, so the standalone game and the entrant search with the same code. A request
//! with a node budget is the Arena's search and gets the Arena's answer; a request with
//! a time left runs until the time is up, or until the level's depth is reached or the
//! result is proven.
//!
//! A panic in here ends the worker, which the page notices and recovers from (see
//! `jungle-app/src/run.rs`): the WebAssembly target cannot unwind, so nothing catches
//! one here.
use jungle_core::referee::{Match, Ply};
use jungle_core::Tables;
use jungle_entry::protocol::{FromWorker, ToWorker};
use jungle_entry::{Ask, Competitor, Decision, Snapshot};
use serde::Serialize;

/// What the standalone game's rules make of a position: the moves that are legal there,
/// and the position as the rules see it once the position's moves are played from the
/// opening. A test sets it beside an independent referee's view of the same position.
#[derive(Debug, PartialEq, Serialize)]
pub struct Ruling {
    /// For the side to play, sorted by source and then destination.
    pub legal: Vec<(u8, u8)>,
    pub view: Snapshot,
}

/// Adjudicates a position with the standalone game's rules. `Err` when its moves are
/// not all legal from the opening.
pub fn ruling(state: &Snapshot, tables: &Tables) -> Result<Ruling, String> {
    let history: Vec<Ply> = state
        .history
        .iter()
        .map(|&(src, dst)| Ply::new(src, dst))
        .collect();
    let game = Match::replay(state.first_side.code(), &history, tables).map_err(|problem| format!("{problem:?}"))?;
    let legal = game
        .legal(tables)
        .into_iter()
        .map(|ply| (ply.src, ply.dst))
        .collect();
    Ok(Ruling {
        legal,
        view: Snapshot::of(&game),
    })
}

/// The engine of one worker.
pub struct Worker {
    entrant: Competitor,
}

impl Default for Worker {
    fn default() -> Self {
        Self::new()
    }
}

impl Worker {
    pub fn new() -> Self {
        // A worker searches and never draws, so no board art is prepared.
        Self {
            entrant: Competitor::default(),
        }
    }

    /// Answers one request, handing the shell's messages to `out`: one `Progress` for
    /// every iteration that completes, then the `Result`. `clock` returns milliseconds;
    /// the search reads it only when it is limited by time.
    pub fn answer(
        &mut self,
        request: &ToWorker,
        clock: &mut dyn FnMut() -> f64,
        out: &mut dyn FnMut(FromWorker),
    ) {
        let ToWorker::Search {
            id,
            state,
            legal,
            seed,
            ..
        } = request;
        let limits = request.limits();
        let started = clock();
        let mut deepest = 0;
        let mut found = self.entrant.decide(
            Ask {
                state,
                legal,
                limits,
                seed: *seed,
                keep_table: false,
            },
            clock,
            &mut |found: &Decision| {
                // Iterations complete one depth after another; each is news.
                if found.depth > deepest {
                    deepest = found.depth;
                    out(FromWorker::Progress {
                        id: *id,
                        depth: found.depth,
                        score: found.score,
                        nodes: found.nodes,
                    });
                }
            },
        );
        found.elapsed_ms = (clock() - started).max(0.0);
        out(FromWorker::result(*id, &found));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jungle_core::referee::Match;
    use jungle_core::Tables;
    use jungle_entry::{Level, Settings, Snapshot};
    use jungle_render::{Animal, Piece, Side};
    use std::time::Instant;

    const SEED: u32 = 11;

    /// A request about `state`, whose legal moves are `legal`, with the given limits.
    #[allow(clippy::too_many_arguments)]
    fn search(
        id: u64,
        state: &Snapshot,
        legal: Vec<(u8, u8)>,
        level: Level,
        nodes: Option<u32>,
        remaining_ms: Option<f64>,
        max_depth: Option<u8>,
    ) -> ToWorker {
        ToWorker::Search {
            id,
            state: state.clone(),
            legal,
            level,
            seed: SEED,
            nodes,
            remaining_ms,
            max_depth,
        }
    }

    /// The number of legal moves a request offers.
    fn move_count(request: &ToWorker) -> usize {
        request.position().1.len()
    }

    /// True when an index is one of the request's legal moves.
    fn is_legal(request: &ToWorker, index: u32) -> bool {
        (index as usize) < move_count(request)
    }

    /// The opening position and its legal moves, as the Arena's host hands them over.
    fn opening() -> (Snapshot, Vec<(u8, u8)>) {
        let tables = Tables::default();
        let game = Match::opening(jungle_core::RED, &tables);
        let legal = game.legal(&tables).into_iter().map(|ply| (ply.src, ply.dst)).collect();
        (Snapshot::of(&game), legal)
    }

    /// A request about the opening position with the given limits.
    fn opening_request(
        level: Level,
        nodes: Option<u32>,
        remaining_ms: Option<f64>,
        max_depth: Option<u8>,
    ) -> ToWorker {
        let (state, legal) = opening();
        search(7, &state, legal, level, nodes, remaining_ms, max_depth)
    }

    /// The messages of a fresh worker that answers `request` on a clock which advances
    /// `step` milliseconds on every read.
    fn answer_stepping(request: &ToWorker, step: f64) -> Vec<FromWorker> {
        let mut worker = Worker::new();
        let mut time = 0.0_f64;
        let mut clock = || {
            time += step;
            time
        };
        let mut messages = Vec::new();
        worker.answer(request, &mut clock, &mut |message| messages.push(message));
        messages
    }

    /// The messages of a fresh worker that answers `request` on the real clock.
    fn answer(request: &ToWorker) -> Vec<FromWorker> {
        let mut worker = Worker::new();
        let started = Instant::now();
        let mut clock = || started.elapsed().as_secs_f64() * 1000.0;
        let mut messages = Vec::new();
        worker.answer(request, &mut clock, &mut |message| messages.push(message));
        messages
    }

    /// The progress messages, then the message that ends the answer.
    fn split(messages: Vec<FromWorker>) -> (Vec<FromWorker>, FromWorker) {
        let last = messages.last().expect("every answer ends with a message").clone();
        (messages[..messages.len() - 1].to_vec(), last)
    }

    /// How the move a `Result` names was found: its index, depth, score and nodes.
    fn report(message: &FromWorker) -> (u32, i32, f64, u64) {
        let FromWorker::Result {
            index,
            depth,
            score,
            nodes,
            ..
        } = message
        else {
            panic!("not a result: {message:?}");
        };
        (*index, *depth, *score, *nodes)
    }

    /// How long a `Result` says its search took.
    fn elapsed(message: &FromWorker) -> f64 {
        let FromWorker::Result { elapsed_ms, .. } = message else {
            panic!("not a result: {message:?}");
        };
        *elapsed_ms
    }

    /// The Arena component's decision for a position, level, seed and node budget: what
    /// its `choose-move` answer is built on.
    fn arena_decision(state: &Snapshot, legal: &[(u8, u8)], level: Level, budget: u32) -> Decision {
        let mut entrant = Competitor::thinker(Settings {
            difficulty: level,
            seed: SEED,
            ..Settings::default()
        });
        let chosen = entrant.choose_move(state, legal, budget);
        let decision = entrant.decide(
            Ask {
                state,
                legal,
                limits: jungle_entry::limits(level, budget),
                seed: SEED,
                keep_table: false,
            },
            &mut || 0.0,
            &mut |_| {},
        );
        assert_eq!(decision.index, chosen, "the Arena's answer is the decision's move");
        decision
    }

    #[test]
    fn a_search_by_time_names_a_legal_move_and_the_request_it_answers() {
        let request = opening_request(Level::Hard, None, Some(30.0), None);
        let (before, last) = split(answer(&request));
        let FromWorker::Result { id, .. } = &last else {
            panic!("not a result: {last:?}");
        };
        assert_eq!(*id, 7);
        let (index, depth, _score, nodes) = report(&last);
        assert!(is_legal(&request, index));
        assert!(depth >= 4, "a 30 ms search reaches depth {depth}");
        assert!(nodes > 1_000, "{nodes} positions in 30 ms");
        assert!(elapsed(&last) >= 25.0 && elapsed(&last) < 200.0, "{} ms for a 30 ms budget", elapsed(&last));
        assert!(before
            .iter()
            .all(|message| matches!(message, FromWorker::Progress { id: 7, .. })));
    }

    #[test]
    fn progress_reports_deeper_iterations_until_the_result() {
        let request = opening_request(Level::Hard, None, Some(20.0), None);
        let (progress, last) = split(answer_stepping(&request, 1.0));
        assert!(matches!(last, FromWorker::Result { id: 7, .. }), "{last:?}");
        assert!(progress.len() >= 2, "only {:?} iterations were reported", progress);
        assert!(progress
            .iter()
            .all(|message| matches!(message, FromWorker::Progress { id: 7, .. })));
        let depths: Vec<i32> = progress
            .iter()
            .map(|message| match message {
                FromWorker::Progress { depth, .. } => *depth,
                other => panic!("unexpected message: {other:?}"),
            })
            .collect();
        assert_eq!(depths[0], 1, "the search starts at depth one: {depths:?}");
        assert!(depths.windows(2).all(|pair| pair[0] < pair[1]), "each iteration is deeper: {depths:?}");
        let counted: Vec<u64> = progress
            .iter()
            .map(|message| match message {
                FromWorker::Progress { nodes, .. } => *nodes,
                other => panic!("unexpected message: {other:?}"),
            })
            .collect();
        assert!(counted.windows(2).all(|pair| pair[0] < pair[1]), "{counted:?}");
    }

    #[test]
    fn a_search_by_time_stops_when_its_time_is_up() {
        // A clock that advances half a millisecond a read. The search looks at it on each
        // of its first 16 positions and then every 256, so a 50 ms budget is about 84
        // looks and some twenty thousand positions.
        let request = opening_request(Level::Hard, None, Some(50.0), None);
        let (_, last) = split(answer_stepping(&request, 0.5));
        let took = elapsed(&last);
        assert!((50.0..=60.0).contains(&took), "{took} ms for a 50 ms budget");
        let (index, depth, _, _) = report(&last);
        assert!(is_legal(&request, index));
        assert!(depth >= 4, "depth {depth} in some twenty thousand positions");
    }

    #[test]
    fn a_budget_smaller_than_the_first_looks_at_the_clock_still_names_a_legal_move() {
        // The search looks at the clock on each of its first 16 positions, so even a
        // budget of a few reads ends in time, with nothing searched to the end.
        for budget in [1.0_f64, 2.0, 5.0] {
            let request = opening_request(Level::Hard, None, Some(budget), None);
            let (_, last) = split(answer_stepping(&request, 1.0));
            let (index, _, _, nodes) = report(&last);
            assert!(is_legal(&request, index), "{budget} ms: index {index}");
            assert!(nodes < 256, "{budget} ms: {nodes} positions");
        }
    }

    #[test]
    fn a_depth_cap_ends_a_search_before_its_time() {
        let request = opening_request(Level::Easy, None, Some(900.0), Some(2));
        let (_, last) = split(answer(&request));
        let (_, depth, _, _) = report(&last);
        assert!(depth <= 2, "depth {depth} under a cap of two");
        assert!(elapsed(&last) < 500.0, "{} ms: the cap, not the clock, ended it", elapsed(&last));
    }

    #[test]
    fn a_spent_budget_still_names_a_legal_move() {
        let request = opening_request(Level::Hard, None, Some(0.0), None);
        let (_, last) = split(answer_stepping(&request, 1.0));
        let (index, _, _, _) = report(&last);
        assert!(is_legal(&request, index), "index {index}");
        // No time given is no time at all.
        let request = opening_request(Level::Hard, None, None, None);
        let (_, last) = split(answer_stepping(&request, 1.0));
        let (index, _, _, _) = report(&last);
        assert!(is_legal(&request, index), "index {index}");
    }

    #[test]
    fn a_request_by_nodes_gets_the_arena_component_s_answer() {
        for (level, budget) in [(Level::Hard, 3_000_u32), (Level::Medium, 12_000), (Level::Easy, 8_000)] {
            let request = opening_request(level, Some(budget), None, None);
            let (_, last) = split(answer(&request));
            let (index, depth, score, nodes) = report(&last);
            let (state, legal) = request.position();
            let expected = arena_decision(state, legal, level, budget);
            assert_eq!(index, expected.index, "{level:?} at {budget} nodes");
            assert_eq!(depth, expected.depth, "{level:?} at {budget} nodes");
            assert_eq!(score, expected.score, "{level:?} at {budget} nodes");
            assert_eq!(nodes, expected.nodes, "the same search visits the same positions");
        }
    }

    #[test]
    fn the_same_request_is_answered_the_same_way_twice() {
        let request = opening_request(Level::Medium, Some(20_000), None, None);
        let (_, first) = split(answer(&request));
        let (_, second) = split(answer(&request));
        assert_eq!(report(&first), report(&second));
        // The same holds for a search by time on an even clock.
        let (state, legal) = opening();
        let timed = search(9, &state, legal, Level::Hard, None, Some(40.0), None);
        let (_, first) = split(answer_stepping(&timed, 1.0));
        let (_, second) = split(answer_stepping(&timed, 1.0));
        assert_eq!(report(&first), report(&second));
        let FromWorker::Result { id, .. } = first else {
            unreachable!()
        };
        assert_eq!(id, 9);
    }

    #[test]
    fn an_empty_legal_list_is_answered_with_the_first_index() {
        // Nothing is searched for a list with no move in it.
        let (state, _) = opening();
        let request = search(7, &state, Vec::new(), Level::Hard, None, Some(10.0), None);
        let (before, last) = split(answer(&request));
        assert!(before.is_empty());
        assert_eq!(report(&last).0, 0);
    }

    #[test]
    fn a_position_that_cannot_be_read_is_answered_like_the_arena_answers_it() {
        // Nine pieces on one side is no position the rules allow. The Arena's host still
        // gets an index inside its list, the fallback's, and so does the shell.
        let (mut state, legal) = opening();
        // 35 is the empty land in front of the red elephant.
        state.board[35] = Some(Piece {
            side: Side::Red,
            animal: Animal::Rat,
        });
        let request = search(7, &state, legal, Level::Hard, None, Some(10.0), None);
        let (before, last) = split(answer(&request));
        let (index, depth, _, nodes) = report(&last);
        let (state, legal) = request.position();
        let expected = arena_decision(state, legal, Level::Hard, 20_000);
        assert_eq!(index, expected.index, "the same fallback move");
        assert!(is_legal(&request, index));
        assert_eq!((depth, nodes), (0, 0), "nothing was searched");
        assert!(before.is_empty());
    }

    #[test]
    fn a_board_no_rules_allow_is_answered_without_a_search_and_the_worker_goes_on() {
        // All 63 squares hold the same piece, and the legal list is the opening's: not a
        // position any host should send, and one a worker must answer all the same.
        // Nothing here can catch a panic on the target the worker ships for, so this is
        // a test that there is none.
        let (mut state, legal) = opening();
        state.board = vec![
            Some(Piece {
                side: Side::Red,
                animal: Animal::Rat,
            });
            63
        ];
        let request = search(7, &state, legal, Level::Hard, None, Some(10.0), None);
        let (before, last) = split(answer(&request));
        let (index, depth, _, nodes) = report(&last);
        assert!(is_legal(&request, index), "index {index}");
        assert_eq!((depth, nodes), (0, 0), "nothing was searched");
        assert!(before.is_empty());
        // The worker is still good for the next request.
        let (before, next) = split(answer(&opening_request(Level::Hard, None, Some(10.0), None)));
        assert!(matches!(next, FromWorker::Result { .. }));
        assert!(!before.is_empty(), "a real position is searched");
    }

    #[test]
    fn a_ruling_lists_the_legal_moves_and_the_position_as_the_rules_see_it() {
        let tables = Tables::default();
        let mut game = Match::opening(jungle_core::RED, &tables);
        let opening = Snapshot::of(&game);
        let ruled = ruling(&opening, &tables).expect("the opening has no move to replay");
        assert_eq!(ruled.legal.len(), 24);
        // The opening handshake of the brief, for Red first.
        assert_eq!((ruled.legal[0], ruled.legal[23]), ((42, 35), (62, 61)));
        assert_eq!(ruled.view, opening);

        // Six moves in, the view is the referee's own, moves and all.
        for ply in 0..6 {
            let legal = game.legal(&tables);
            let chosen = legal[(ply * 7 + 3) % legal.len()];
            game.commit(chosen, &tables).expect("legal");
        }
        let state = Snapshot::of(&game);
        let ruled = ruling(&state, &tables).expect("a played game replays");
        assert_eq!(ruled.view, state);
        assert_eq!(ruled.legal.len(), game.legal(&tables).len());
        assert_eq!(
            ruled.legal,
            game
                .legal(&tables)
                .into_iter()
                .map(|ply| (ply.src, ply.dst))
                .collect::<Vec<_>>()
        );

        // A move no piece can make is not a game.
        let mut forged = state.clone();
        forged.history.push((42, 36));
        assert!(ruling(&forged, &tables).is_err(), "the elephant does not swim");
    }

}
