//! Search behaviour the Arena contract and the standalone game rely on: a node budget is a
//! ceiling, a search depends only on its inputs, and v2 draws are part of the evaluation.
use jungle_core::position::*;
use jungle_core::referee::Ply;
use jungle_core::search::{
    Limits, MATE, Proof, SearchError, SearchOptions, WIN, score_from_tt, score_to_tt,
};
use jungle_core::{Engine, Match, Tables};

const BUDGETS: [u32; 8] = [0, 1, 2, 17, 100, 1_000, 5_000, 20_000];

fn animal_code(name: &str) -> u8 {
    NAMES
        .iter()
        .position(|known| known.eq_ignore_ascii_case(name))
        .unwrap_or_else(|| panic!("unknown animal {name}")) as u8
}

/// A match in a synthetic position built from `{"square": "side:animal"}` rows.
fn synthetic(board: &[(&str, &str)], to_play: u8, quiet: u32, t: &Tables) -> Match {
    let pieces: Pieces = board
        .iter()
        .map(|(square, spec)| {
            let square: usize = square.parse().expect("decimal square");
            let (side, animal) = spec.split_once(':').expect("side:animal");
            [
                animal_code(animal),
                if side == "red" { RED } else { BLUE },
                (square / 7) as u8,
                (square % 7) as u8,
            ]
        })
        .collect();
    Match::from_position(
        Position::from_pieces(&pieces, to_play, t).expect("valid test position"),
        RED,
        quiet,
        t,
    )
}

fn options(match_: &Match, budget: u32, seed: u32) -> SearchOptions {
    SearchOptions {
        limits: Limits {
            nodes: Some(budget),
            depth: None,
            time_ms: None,
        },
        seed,
        history: match_.keys().to_vec(),
        quiet_plies: match_.no_capture_plies,
        config: Default::default(),
    }
}

fn ply_of(mv: jungle_core::Move) -> Ply {
    let (src, dst) = mv.squares();
    Ply::new(src as u8, dst as u8)
}

fn run(engine: &mut Engine, match_: &Match, budget: u32, seed: u32) -> jungle_core::SearchResult {
    let mut options = options(match_, budget, seed);
    options.config = Default::default();
    engine
        .search(&match_.position, &options, &mut || 0.0, &mut |_| {})
        .expect("valid limits")
}

/// A few positions of different character: the opening, a tense middlegame and an endgame.
fn gallery(t: &Tables) -> Vec<Match> {
    let mut middlegame = Match::opening(RED, t);
    for ply in [
        Ply::new(42, 35),
        Ply::new(0, 7),
        Ply::new(62, 55),
        Ply::new(6, 13),
        Ply::new(48, 41),
        Ply::new(14, 21),
        Ply::new(35, 28),
        Ply::new(21, 22),
    ] {
        middlegame.commit(ply, t).expect("legal");
    }
    vec![
        Match::opening(RED, t),
        Match::opening(BLUE, t),
        middlegame,
        synthetic(
            &[
                ("58", "blue:elephant"),
                ("60", "blue:lion"),
                ("0", "red:rat"),
                ("2", "red:cat"),
            ],
            RED,
            0,
            t,
        ),
    ]
}

#[test]
fn the_node_budget_is_a_ceiling_and_the_move_is_always_legal() {
    let t = Tables::default();
    let mut engine = Engine::new(16);
    for match_ in gallery(&t) {
        let legal = match_.legal(&t);
        for budget in BUDGETS {
            let result = run(&mut engine, &match_, budget, 1);
            assert!(
                result.nodes <= u64::from(budget),
                "budget {budget}: visited {} nodes",
                result.nodes
            );
            let chosen = ply_of(result.best_move.expect("a move"));
            assert!(
                legal.contains(&chosen),
                "budget {budget}: {chosen:?} is not legal"
            );
            assert!(result.depth >= 0);
        }
    }
}

#[test]
fn a_budget_of_one_visits_only_the_root_and_falls_back_to_static_order() {
    let t = Tables::default();
    let mut engine = Engine::new(16);
    let match_ = Match::opening(RED, &t);
    for budget in [0u32, 1] {
        let result = run(&mut engine, &match_, budget, 3);
        assert_eq!(result.nodes, u64::from(budget), "budget {budget}");
        assert_eq!(result.depth, 0, "budget {budget}: no iteration completes");
        assert_eq!(result.proven, None);
        // Nothing beyond the root is visited, so the move is the static first choice.
        assert!(
            match_
                .legal(&t)
                .contains(&ply_of(result.best_move.unwrap()))
        );
    }
}

#[test]
fn the_same_inputs_give_the_same_output_in_fresh_engines() {
    let t = Tables::default();
    for match_ in gallery(&t) {
        for seed in [0u32, 1, 7, u32::MAX] {
            for budget in [1_000u32, 20_000] {
                let mut first = Engine::new(16);
                let mut second = Engine::new(16);
                let a = run(&mut first, &match_, budget, seed);
                let b = run(&mut second, &match_, budget, seed);
                assert_eq!(a.best_move, b.best_move, "seed {seed} budget {budget}");
                assert_eq!(a.score, b.score);
                assert_eq!(a.depth, b.depth);
                assert_eq!(a.nodes, b.nodes);
            }
        }
    }
}

#[test]
fn a_search_does_not_depend_on_what_the_engine_searched_before() {
    let t = Tables::default();
    let positions = gallery(&t);
    let mut reused = Engine::new(16);
    let mut fresh = Engine::new(16);
    for (index, match_) in positions.iter().enumerate() {
        let expected = run(&mut fresh, match_, 5_000, 11);
        // Search every other position in between with different seeds and budgets.
        for (other, distraction) in positions.iter().enumerate() {
            if other != index {
                run(&mut reused, distraction, 1_000, 99);
            }
        }
        let actual = run(&mut reused, match_, 5_000, 11);
        assert_eq!(actual.best_move, expected.best_move);
        assert_eq!(actual.nodes, expected.nodes, "position {index}");
        assert_eq!(actual.score, expected.score, "position {index}");
    }
}

#[test]
fn more_nodes_never_reach_a_shallower_completed_depth() {
    let t = Tables::default();
    let mut engine = Engine::new(16);
    for match_ in gallery(&t) {
        let mut deepest = 0;
        for budget in [100u32, 1_000, 5_000, 20_000, 100_000] {
            let result = run(&mut engine, &match_, budget, 5);
            assert!(result.depth >= deepest, "budget {budget}");
            deepest = result.depth;
        }
        // A position whose result is proven stops early by design; the others should get
        // several plies from 100k nodes.
        let result = run(&mut engine, &match_, 100_000, 5);
        if result.proven.is_none() {
            assert!(deepest >= 3, "100k nodes should search a few plies");
        }
    }
}

#[test]
fn invalid_limits_are_rejected_before_anything_is_searched() {
    let t = Tables::default();
    let mut engine = Engine::new(16);
    let match_ = Match::opening(RED, &t);
    for time_ms in [f64::NAN, f64::INFINITY, -1.0] {
        let mut options = options(&match_, 1_000, 1);
        options.limits.time_ms = Some(time_ms);
        assert_eq!(
            engine.search(&match_.position, &options, &mut || 0.0, &mut |_| {}),
            Err(SearchError::InvalidLimits)
        );
    }
}

#[test]
fn a_position_without_legal_moves_returns_no_move() {
    let t = Tables::default();
    let mut engine = Engine::new(16);
    // The blue rat in the corner cannot capture a cat on land and has no other square.
    let stuck = synthetic(
        &[("0", "blue:rat"), ("1", "red:cat"), ("7", "red:cat")],
        BLUE,
        0,
        &t,
    );
    assert!(stuck.legal(&t).is_empty());
    let result = run(&mut engine, &stuck, 100_000, 1);
    assert_eq!(result.best_move, None);
    assert_eq!(result.nodes, 0);
}

#[test]
fn a_single_legal_move_is_returned_without_searching() {
    let t = Tables::default();
    let mut engine = Engine::new(16);
    // Blue's only piece is a rat in the corner: a red cat blocks square 7, so 0 -> 1 is
    // the only legal move in the position.
    let forced = synthetic(
        &[("0", "blue:rat"), ("7", "red:cat"), ("62", "red:cat")],
        BLUE,
        0,
        &t,
    );
    let legal = forced.legal(&t);
    assert_eq!(legal, vec![Ply::new(0, 1)]);
    let result = run(&mut engine, &forced, 100_000, 1);
    assert_eq!(ply_of(result.best_move.unwrap()), legal[0]);
    assert_eq!(result.depth, 1);
    assert_eq!(result.nodes, 1, "nothing else is worth searching");
}

#[test]
fn a_forced_win_ends_the_search_before_the_budget_is_spent() {
    let t = Tables::default();
    let mut engine = Engine::new(16);
    // Red cat next to the blue den, with nothing able to stop it.
    let winning = synthetic(&[("2", "red:cat"), ("14", "blue:rat")], RED, 0, &t);
    let result = run(&mut engine, &winning, 100_000, 1);
    assert_eq!(ply_of(result.best_move.unwrap()), Ply::new(2, 3));
    assert_eq!(result.proven, Some(Proof::Win));
    assert!(result.score >= MATE);
    assert!(result.nodes < 500, "spent {} nodes", result.nodes);
}

#[test]
fn a_forced_loss_is_reported_and_still_returns_a_legal_move() {
    let t = Tables::default();
    let mut engine = Engine::new(16);
    // Blue rat alone against red cat at the den door: blue is to move and 1 is its only
    // move not... every blue move lets the red cat enter the den next.
    let lost = synthetic(&[("2", "red:cat"), ("14", "blue:rat")], BLUE, 0, &t);
    let result = run(&mut engine, &lost, 100_000, 1);
    assert!(lost.legal(&t).contains(&ply_of(result.best_move.unwrap())));
    assert_eq!(result.proven, Some(Proof::Loss));
    assert!(result.score <= -MATE);
}

#[test]
fn the_time_limit_stops_the_search_and_keeps_the_deepest_completed_iteration() {
    let t = Tables::default();
    let mut engine = Engine::new(16);
    let match_ = Match::opening(RED, &t);
    // Every look at the clock advances it by 40 ms, so a 1000 ms limit ends after the
    // search sees 1040 ms; one further look reports the elapsed time.
    let mut now = 0.0;
    let mut clock = || {
        now += 40.0;
        now
    };
    let mut options = options(&match_, u32::MAX, 1);
    options.limits.nodes = None;
    options.limits.time_ms = Some(1000.0);
    let mut iterations = Vec::new();
    let result = engine
        .search(&match_.position, &options, &mut clock, &mut |step| {
            iterations.push((step.depth, step.best_move))
        })
        .expect("valid limits");
    assert!(now <= 1040.0 + 40.0, "the clock was read {now} ms in");
    assert!(result.elapsed_ms >= 1000.0, "the whole budget is used");
    assert!(result.nodes > 0);
    assert!(
        match_
            .legal(&t)
            .contains(&ply_of(result.best_move.unwrap()))
    );
    // The returned move comes from the deepest iteration that completed, never a partial one.
    if let Some(&(depth, best)) = iterations.last() {
        assert_eq!(result.depth, depth);
        assert_eq!(result.best_move, best);
    }
}

#[test]
fn without_a_time_limit_the_clock_is_never_read() {
    let t = Tables::default();
    let mut engine = Engine::new(16);
    let match_ = Match::opening(RED, &t);
    let mut reads = 0;
    let result = engine
        .search(
            &match_.position,
            &options(&match_, 5_000, 1),
            &mut || {
                reads += 1;
                0.0
            },
            &mut |_| {},
        )
        .expect("valid limits");
    assert_eq!(reads, 0, "a node-bounded search has no use for a clock");
    assert!(result.nodes > 0);
}

#[test]
fn mate_scores_survive_a_round_trip_through_the_table() {
    for ply in [0, 5, 40] {
        for score in [25.25, 100_020.0, -100_020.0, WIN, -WIN] {
            let stored = score_to_tt(score, ply);
            assert_eq!(score_from_tt(stored, ply), score, "ply {ply} score {score}");
            // The stored form is relative to the node, so the same win reads larger
            // (closer to the root) wherever it is stored.
            if score >= MATE {
                assert!(stored >= score);
            }
        }
    }
}

/// `R.cat@42, B.dog@6` after the brief's seven plies: Blue to move and `5 -> 6` would make
/// the starting position occur for the third time.
fn before_third_repetition(extra: &[(&str, &str)], t: &Tables) -> Match {
    let mut board = vec![("42", "red:cat"), ("6", "blue:dog")];
    board.extend_from_slice(extra);
    let mut match_ = synthetic(&board, RED, 0, t);
    for ply in [
        Ply::new(42, 43),
        Ply::new(6, 5),
        Ply::new(43, 42),
        Ply::new(5, 6),
        Ply::new(42, 43),
        Ply::new(6, 5),
        Ply::new(43, 42),
    ] {
        match_.commit(ply, t).expect("legal ply");
    }
    assert_eq!(match_.to_play(), BLUE);
    match_
}

#[test]
fn a_side_that_is_behind_takes_the_repetition_draw() {
    let t = Tables::default();
    let mut engine = Engine::new(16);
    // Red has an elephant as well: every line without the draw loses for Blue.
    let match_ = before_third_repetition(&[("0", "red:elephant")], &t);
    let result = run(&mut engine, &match_, 20_000, 1);
    assert_eq!(
        ply_of(result.best_move.unwrap()),
        Ply::new(5, 6),
        "the only move that draws"
    );
    assert_eq!(result.score, 0.0);
    let mut after = match_.clone();
    after.commit(Ply::new(5, 6), &t).expect("legal");
    assert_eq!(after.reason, Some(jungle_core::Reason::Repetition));
}

#[test]
fn a_side_that_is_ahead_avoids_the_repetition_draw() {
    let t = Tables::default();
    let mut engine = Engine::new(16);
    // Blue has an elephant as well: repeating would throw away a winning position.
    let match_ = before_third_repetition(&[("14", "blue:elephant")], &t);
    let result = run(&mut engine, &match_, 20_000, 1);
    assert_ne!(
        ply_of(result.best_move.unwrap()),
        Ply::new(5, 6),
        "repeating would draw a won game"
    );
    assert!(result.score > 100.0, "score {}", result.score);
}

#[test]
fn the_no_capture_limit_makes_every_quiet_line_a_draw() {
    let t = Tables::default();
    let mut engine = Engine::new(16);
    // Blue is far ahead, but 99 plies have passed without a capture and Blue has no
    // capture to make: whatever Blue plays, the game is drawn. Neither side is near the
    // other's den, so nothing else decides the position.
    let board = [
        ("24", "blue:elephant"),
        ("17", "blue:lion"),
        ("62", "red:cat"),
        ("56", "red:rat"),
    ];
    let late = synthetic(&board, BLUE, 99, &t);
    assert!(
        late.legal(&t)
            .iter()
            .all(|ply| late.position.grid[ply.dst as usize] == 0),
        "Blue has no capture to reset the counter"
    );
    let result = run(&mut engine, &late, 20_000, 1);
    assert_eq!(result.score, 0.0, "every line is a draw");
    // The same position with 50 quiet plies is simply winning.
    let early = synthetic(&board, BLUE, 50, &t);
    let result = run(&mut engine, &early, 20_000, 1);
    assert!(result.score > 100.0, "score {}", result.score);
}

#[test]
fn a_capture_escapes_the_no_capture_limit() {
    let t = Tables::default();
    let mut engine = Engine::new(16);
    // Blue's tiger can take the red wolf, but the red lion beside it takes the tiger
    // back. That exchange gives up 300 points, so Blue only plays it when every quiet
    // move would end the game as a draw; Blue stays ahead either way.
    let board = [
        ("24", "blue:elephant"),
        ("17", "blue:lion"),
        ("53", "blue:tiger"),
        ("54", "red:wolf"),
        ("55", "red:lion"),
        ("49", "red:cat"),
    ];
    let capture = Ply::new(53, 54);
    let late = synthetic(&board, BLUE, 99, &t);
    let captures: Vec<Ply> = late
        .legal(&t)
        .into_iter()
        .filter(|ply| late.position.grid[ply.dst as usize] != 0)
        .collect();
    assert_eq!(captures, vec![capture], "the only capture in the position");
    let result = run(&mut engine, &late, 20_000, 1);
    assert_eq!(
        ply_of(result.best_move.unwrap()),
        capture,
        "at 99 quiet plies"
    );
    assert!(
        result.score > 0.0,
        "still ahead after the exchange: {}",
        result.score
    );
    // With the counter at 50 the quiet moves keep the whole lead, so the bad exchange is
    // declined.
    let early = synthetic(&board, BLUE, 50, &t);
    let result = run(&mut engine, &early, 20_000, 1);
    assert_ne!(
        ply_of(result.best_move.unwrap()),
        capture,
        "at 50 quiet plies"
    );
}
