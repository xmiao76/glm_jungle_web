//! Conformance data from the Arena brief ("Jungle v2 rulebook and test data"), run against
//! the rules and the referee. Every row here is copied from `jungle_prompt.md`.
use jungle_core::position::*;
use jungle_core::referee::*;
use jungle_core::tables::random32;
use jungle_core::{Match, Tables};

/// `[name, board, candidate, expected]`. Unlisted squares are empty, Red is to move.
type PortableCase = (
    &'static str,
    &'static [(&'static str, &'static str)],
    (u8, u8),
    bool,
);

const PORTABLE: [PortableCase; 22] = [
    (
        "lion-short",
        &[("21", "red:lion"), ("0", "blue:rat")],
        (21, 24),
        true,
    ),
    (
        "lion-long",
        &[("15", "red:lion"), ("0", "blue:rat")],
        (15, 43),
        true,
    ),
    (
        "tiger-short",
        &[("21", "red:tiger"), ("0", "blue:rat")],
        (21, 24),
        true,
    ),
    (
        "tiger-long",
        &[("15", "red:tiger"), ("0", "blue:rat")],
        (15, 43),
        false,
    ),
    (
        "jump-own-rat",
        &[("15", "red:lion"), ("29", "red:rat"), ("0", "blue:cat")],
        (15, 43),
        false,
    ),
    (
        "jump-enemy-rat",
        &[("21", "red:tiger"), ("23", "blue:rat")],
        (21, 24),
        false,
    ),
    (
        "jump-capture",
        &[("21", "red:tiger"), ("24", "blue:dog")],
        (21, 24),
        true,
    ),
    (
        "jump-stronger",
        &[("21", "red:tiger"), ("24", "blue:elephant")],
        (21, 24),
        false,
    ),
    (
        "rat-swims",
        &[("21", "red:rat"), ("0", "blue:cat")],
        (21, 22),
        true,
    ),
    (
        "cat-cannot-swim",
        &[("21", "red:cat"), ("0", "blue:rat")],
        (21, 22),
        false,
    ),
    (
        "water-to-land",
        &[("22", "red:rat"), ("21", "blue:elephant")],
        (22, 21),
        false,
    ),
    (
        "land-to-water",
        &[("21", "red:rat"), ("22", "blue:rat")],
        (21, 22),
        false,
    ),
    (
        "water-capture",
        &[("22", "red:rat"), ("23", "blue:rat")],
        (22, 23),
        true,
    ),
    (
        "rat-elephant",
        &[("42", "red:rat"), ("43", "blue:elephant")],
        (42, 43),
        true,
    ),
    (
        "elephant-rat",
        &[("42", "red:elephant"), ("43", "blue:rat")],
        (42, 43),
        false,
    ),
    (
        "equal-rank",
        &[("42", "red:dog"), ("43", "blue:dog")],
        (42, 43),
        true,
    ),
    (
        "trapped-elephant",
        &[("51", "red:cat"), ("52", "blue:elephant")],
        (51, 52),
        true,
    ),
    (
        "trapped-rat",
        &[("51", "red:elephant"), ("52", "blue:rat")],
        (51, 52),
        true,
    ),
    (
        "trapped-attacker",
        &[("10", "red:tiger"), ("11", "blue:cat")],
        (10, 11),
        false,
    ),
    (
        "leave-trap-empty",
        &[("10", "red:tiger"), ("0", "blue:cat")],
        (10, 11),
        true,
    ),
    (
        "own-den",
        &[("58", "red:cat"), ("0", "blue:rat")],
        (58, 59),
        false,
    ),
    (
        "friendly-occupied",
        &[("42", "red:cat"), ("43", "red:elephant"), ("0", "blue:rat")],
        (42, 43),
        false,
    ),
];

/// The brief's adjudication table: position, plies, quiet count before, expected outcome.
struct Adjudication {
    name: &'static str,
    board: &'static [(&'static str, &'static str)],
    plies: &'static [(u8, u8)],
    quiet_before: u32,
    quiet_after: u32,
    phase: Phase,
    winner: Option<u8>,
    reason: Option<Reason>,
}

const ADJUDICATION: [Adjudication; 9] = [
    Adjudication {
        name: "den is checked before the no-capture limit",
        board: &[("2", "red:cat"), ("0", "blue:rat")],
        plies: &[(2, 3)],
        quiet_before: 99,
        quiet_after: 100,
        phase: Phase::Won,
        winner: Some(RED),
        reason: Some(Reason::Den),
    },
    Adjudication {
        name: "capturing the last piece wins by elimination",
        board: &[("42", "red:rat"), ("43", "blue:elephant")],
        plies: &[(42, 43)],
        quiet_before: 99,
        quiet_after: 0,
        phase: Phase::Won,
        winner: Some(RED),
        reason: Some(Reason::Elimination),
    },
    Adjudication {
        name: "immobilization is checked before the no-capture limit",
        board: &[("2", "red:dog"), ("7", "red:cat"), ("0", "blue:rat")],
        plies: &[(2, 1)],
        quiet_before: 99,
        quiet_after: 100,
        phase: Phase::Won,
        winner: Some(RED),
        reason: Some(Reason::Immobilization),
    },
    Adjudication {
        name: "99 quiet plies is still playing",
        board: &[("42", "red:cat"), ("6", "blue:dog")],
        plies: &[(42, 43)],
        quiet_before: 98,
        quiet_after: 99,
        phase: Phase::Playing,
        winner: None,
        reason: None,
    },
    Adjudication {
        name: "100 quiet plies is a draw",
        board: &[("42", "red:cat"), ("6", "blue:dog")],
        plies: &[(42, 43)],
        quiet_before: 99,
        quiet_after: 100,
        phase: Phase::Drawn,
        winner: None,
        reason: Some(Reason::NoCapture),
    },
    Adjudication {
        name: "a capture resets the quiet count",
        board: &[("42", "red:wolf"), ("43", "blue:cat"), ("6", "blue:dog")],
        plies: &[(42, 43)],
        quiet_before: 99,
        quiet_after: 0,
        phase: Phase::Playing,
        winner: None,
        reason: None,
    },
    Adjudication {
        name: "no position has occurred three times after seven plies",
        board: &[("42", "red:cat"), ("6", "blue:dog")],
        plies: &[
            (42, 43),
            (6, 5),
            (43, 42),
            (5, 6),
            (42, 43),
            (6, 5),
            (43, 42),
        ],
        quiet_before: 0,
        quiet_after: 7,
        phase: Phase::Playing,
        winner: None,
        reason: None,
    },
    Adjudication {
        name: "the starting position occurs for the third time",
        board: &[("42", "red:cat"), ("6", "blue:dog")],
        plies: &[
            (42, 43),
            (6, 5),
            (43, 42),
            (5, 6),
            (42, 43),
            (6, 5),
            (43, 42),
            (5, 6),
        ],
        quiet_before: 0,
        quiet_after: 8,
        phase: Phase::Drawn,
        winner: None,
        reason: Some(Reason::Repetition),
    },
    Adjudication {
        name: "repetition is checked before the no-capture limit",
        board: &[("42", "red:cat"), ("6", "blue:dog")],
        plies: &[
            (42, 43),
            (6, 5),
            (43, 42),
            (5, 6),
            (42, 43),
            (6, 5),
            (43, 42),
            (5, 6),
        ],
        quiet_before: 92,
        quiet_after: 100,
        phase: Phase::Drawn,
        winner: None,
        reason: Some(Reason::Repetition),
    },
];

fn animal_code(name: &str) -> u8 {
    NAMES
        .iter()
        .position(|known| known.eq_ignore_ascii_case(name))
        .unwrap_or_else(|| panic!("unknown animal {name}")) as u8
}

fn side_code(side: &str) -> u8 {
    match side {
        "red" => RED,
        "blue" => BLUE,
        other => panic!("unknown side {other}"),
    }
}

/// Builds a position from `{"square": "side:animal"}` rows, like the brief's tables.
fn sparse(board: &[(&str, &str)], to_play: u8, t: &Tables) -> Position {
    let pieces: Pieces = board
        .iter()
        .map(|(square, spec)| {
            let square: usize = square.parse().expect("decimal square");
            let (side, animal) = spec.split_once(':').expect("side:animal");
            [
                animal_code(animal),
                side_code(side),
                (square / 7) as u8,
                (square % 7) as u8,
            ]
        })
        .collect();
    Position::from_pieces(&pieces, to_play, t).expect("sparse test position")
}

/// A synthetic match: Red to move in `board`, `quiet` plies since the last capture.
fn synthetic(board: &[(&str, &str)], quiet: u32, t: &Tables) -> Match {
    Match::from_position(sparse(board, RED, t), RED, quiet, t)
}

fn squares(mv: i32) -> Ply {
    Ply {
        src: from(mv) as u8,
        dst: to(mv) as u8,
    }
}

fn plies(moves: &[i32]) -> Vec<Ply> {
    moves.iter().map(|&mv| squares(mv)).collect()
}

#[test]
fn portable_conformance_cases() {
    let t = Tables::default();
    for (name, board, candidate, expected) in PORTABLE {
        let position = sparse(board, RED, &t);
        let legal = plies(&position.moves(RED, &t));
        let ply = Ply {
            src: candidate.0,
            dst: candidate.1,
        };
        assert_eq!(
            legal.contains(&ply),
            expected,
            "{name}: legal moves are {legal:?}"
        );
        // The referee and the generator must agree on every candidate.
        let mut match_ = Match::from_position(position, RED, 0, &t);
        assert_eq!(match_.is_legal(ply, &t), expected, "{name}");
        assert_eq!(match_.commit(ply, &t).is_ok(), expected, "{name}");
    }
}

#[test]
fn adjudication_rows() {
    let t = Tables::default();
    for row in &ADJUDICATION {
        let mut match_ = synthetic(row.board, row.quiet_before, &t);
        assert_eq!(match_.no_capture_plies, row.quiet_before, "{}", row.name);
        let plies_before = match_.history.len();
        for (index, &(src, dst)) in row.plies.iter().enumerate() {
            match_.commit(Ply { src, dst }, &t).unwrap_or_else(|e| {
                panic!("{}: ply {index} {src}->{dst} rejected: {e:?}", row.name)
            });
        }
        assert_eq!(match_.no_capture_plies, row.quiet_after, "{}", row.name);
        assert_eq!(match_.phase, row.phase, "{}", row.name);
        assert_eq!(match_.winner, row.winner, "{}", row.name);
        assert_eq!(match_.reason, row.reason, "{}", row.name);
        // A normal commit adds exactly one history item and advances the revision once.
        assert_eq!(
            match_.history.len(),
            plies_before + row.plies.len(),
            "{}",
            row.name
        );
        assert_eq!(match_.rev as usize, match_.history.len(), "{}", row.name);
        // Every committed move hands the turn to the opponent, terminal snapshots included.
        // Red always moves first in these rows, so an odd ply count leaves Blue to move.
        let expected_to_play = if row.plies.len() % 2 == 1 { BLUE } else { RED };
        assert_eq!(match_.to_play(), expected_to_play, "{}", row.name);
    }
}

#[test]
fn repetition_row_ends_at_revision_eight_with_red_to_play() {
    let t = Tables::default();
    let row = &ADJUDICATION[7];
    let match_ = synthetic(row.board, 0, &t);
    let mut replayed = match_.clone();
    for &(src, dst) in row.plies {
        replayed.commit(Ply { src, dst }, &t).expect("legal ply");
    }
    assert_eq!(replayed.rev, 8);
    assert_eq!(replayed.to_play(), RED);
    assert_eq!(replayed.reason, Some(Reason::Repetition));
}

#[test]
fn opening_handshake() {
    let t = Tables::default();
    for (first, index_zero, index_last) in [
        (
            RED,
            Ply { src: 42, dst: 35 },
            Some(Ply { src: 62, dst: 61 }),
        ),
        (BLUE, Ply { src: 0, dst: 1 }, None),
    ] {
        let match_ = Match::opening(first, &t);
        assert_eq!(match_.rev, 0);
        assert!(match_.history.is_empty());
        assert_eq!(match_.no_capture_plies, 0);
        assert_eq!(match_.to_play(), first, "only who moves first changes");
        let legal = match_.legal(&t);
        assert_eq!(
            legal.len(),
            24,
            "each side has 24 legal moves from the opening"
        );
        assert_eq!(legal[0], index_zero, "contractual sort order, index 0");
        if let Some(last) = index_last {
            assert_eq!(legal[23], last, "index 23");
        }
    }
}

#[test]
fn default_red_opening_plays_index_zero() {
    let t = Tables::default();
    let mut match_ = Match::opening(DEFAULT_FIRST, &t);
    assert_eq!(DEFAULT_FIRST, RED);
    match_
        .commit(match_.legal(&t)[0], &t)
        .expect("index 0 is legal");
    assert_eq!(match_.rev, 1);
    assert_eq!(owner(match_.position.grid[42]), 0, "square 42 is empty");
    assert_eq!(
        (
            owner(match_.position.grid[35]),
            pt(match_.position.grid[35])
        ),
        (RED, ELEPHANT),
        "35 holds the red elephant"
    );
    assert_eq!(match_.no_capture_plies, 1);
    assert_eq!(match_.history, vec![Ply { src: 42, dst: 35 }]);
    assert_eq!(match_.to_play(), BLUE);
    assert_eq!(match_.phase, Phase::Playing);
}

#[test]
fn a_forfeit_keeps_the_board_and_advances_the_revision_once() {
    let t = Tables::default();
    let mut match_ = Match::opening(RED, &t);
    let ply = match_.legal(&t)[0];
    match_.commit(ply, &t).expect("legal");
    let before = match_.clone();
    for reason in [Reason::Timeout, Reason::Trap, Reason::InvalidMove] {
        let mut match_ = before.clone();
        match_.forfeit(BLUE, reason).expect("playing match");
        assert_eq!(match_.phase, Phase::Forfeited);
        assert_eq!(match_.winner, Some(RED));
        assert_eq!(match_.reason, Some(reason));
        assert_eq!(match_.rev, before.rev + 1);
        assert_eq!(match_.history, before.history);
        assert_eq!(match_.position, before.position);
        assert_eq!(match_.to_play(), before.to_play());
        assert_eq!(match_.no_capture_plies, before.no_capture_plies);
        // A match ends as soon as a terminal result is committed.
        assert_eq!(
            match_.commit(match_.legal(&t)[0], &t),
            Err(Illegal::Finished)
        );
        assert_eq!(match_.forfeit(RED, Reason::Timeout), Err(Illegal::Finished));
        assert_eq!(match_.rev, before.rev + 1);
    }
}

#[test]
fn reason_strings_are_the_wire_reasons() {
    for (reason, wire) in [
        (Reason::Den, "den"),
        (Reason::Elimination, "elimination"),
        (Reason::Immobilization, "immobilization"),
        (Reason::Repetition, "repetition"),
        (Reason::NoCapture, "no-capture"),
        (Reason::Timeout, "timeout"),
        (Reason::Trap, "trap"),
        (Reason::InvalidMove, "invalid-move"),
    ] {
        assert_eq!(reason.as_str(), wire);
    }
}

/// Plays seeded random games; every invariant is checked on every position.
fn random_games(check: &mut dyn FnMut(&Match, &Tables)) {
    let t = Tables::default();
    let mut seed = 2026u32;
    for game in 0..40 {
        let mut match_ = Match::opening(if game % 2 == 0 { RED } else { BLUE }, &t);
        while match_.is_playing() && match_.rev < 400 {
            check(&match_, &t);
            let legal = match_.legal(&t);
            let pick = random32(&mut seed) as usize % legal.len();
            match_
                .commit(legal[pick], &t)
                .expect("picked from the legal list");
        }
    }
}

#[test]
fn legal_moves_are_sorted_by_source_then_destination() {
    random_games(&mut |match_, t| {
        let legal = match_.legal(t);
        let mut sorted = legal.clone();
        sorted.sort();
        assert_eq!(legal, sorted);
        assert!(!legal.is_empty(), "a playing match always has a legal move");
        for side in [RED, BLUE] {
            let mut list = plies(&match_.position.moves(side, t));
            list.sort();
            assert_eq!(plies(&match_.position.moves(side, t)), list);
        }
    });
}

#[test]
fn replaying_the_history_rebuilds_the_same_match() {
    random_games(&mut |match_, t| {
        let replayed = Match::replay(match_.first, &match_.history, t).expect("legal history");
        assert_eq!(replayed.position, match_.position);
        assert_eq!(replayed.rev, match_.rev);
        assert_eq!(replayed.no_capture_plies, match_.no_capture_plies);
        assert_eq!(replayed.phase, match_.phase);
        assert_eq!(replayed.legal(t), match_.legal(t));
        assert_eq!(replayed.captured(RED), match_.captured(RED));
        assert_eq!(replayed.captured(BLUE), match_.captured(BLUE));
        assert_eq!(replayed.keys(), match_.keys());
        // One key per position: the starting position plus one per committed move.
        assert_eq!(match_.keys().len(), match_.history.len() + 1);
        // Counting repetitions by Zobrist key, as the engine does, must agree with the
        // referee's exact position keys.
        let current = *match_
            .keys()
            .last()
            .expect("the starting position is a key");
        assert_eq!(
            match_.keys().iter().filter(|&&key| key == current).count() as u32,
            match_.occurrences_of(&match_.position)
        );
    });
}

#[test]
fn make_and_undo_restore_the_position() {
    random_games(&mut |match_, t| {
        for side in [RED, BLUE] {
            let original = match_.position.clone();
            let pieces = &original.squares[side as usize][..original.count[side as usize]];
            assert!(
                pieces.windows(2).all(|pair| pair[0] < pair[1]),
                "piece lists stay sorted: {pieces:?}"
            );
            for mv in original.moves(side, t) {
                let mut position = original.clone();
                position.make(mv, t);
                assert_ne!(position.hash, original.hash);
                position.undo(mv, t);
                assert_eq!(position, original);
                // Rebuilding from scratch must agree with the incremental update.
                let mut position = original.clone();
                position.make(mv, t);
                let rebuilt =
                    Position::from_pieces(&position.pieces(), position.side, t).expect("valid");
                assert_eq!(position, rebuilt);
            }
        }
    });
}

#[test]
fn an_illegal_move_changes_nothing() {
    let t = Tables::default();
    let mut match_ = Match::opening(RED, &t);
    let before = match_.clone();
    let ply = Ply { src: 59, dst: 52 };
    assert!(!before.legal(&t).contains(&ply));
    assert_eq!(match_.commit(ply, &t), Err(Illegal::NotLegal));
    assert_eq!(match_.position, before.position);
    assert_eq!(match_.rev, before.rev);
    assert_eq!(match_.history, before.history);
}

#[test]
fn a_finished_match_is_never_committed_twice() {
    let t = Tables::default();
    let mut match_ = synthetic(&[("2", "red:cat"), ("0", "blue:rat")], 0, &t);
    match_
        .commit(Ply { src: 2, dst: 3 }, &t)
        .expect("den entry");
    assert_eq!(match_.reason, Some(Reason::Den));
    assert_eq!(
        match_.commit(Ply { src: 0, dst: 1 }, &t),
        Err(Illegal::Finished)
    );
}
