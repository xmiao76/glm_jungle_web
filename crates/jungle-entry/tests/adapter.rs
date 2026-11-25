//! The match adapter against the Arena contract: every choice is an index inside the
//! host's legal list, nothing traps on malformed input, and rendering changes nothing.
use jungle_core::position::NAMES;
use jungle_core::referee::Ply;
use jungle_core::tables::random32;
use jungle_core::{BLUE, Match, RED, Tables};
use jungle_entry::{Competitor, Level, Settings, Snapshot, Status};
use jungle_render::{Animal, FRAME_HEIGHT, FRAME_WIDTH, Piece, Reason, Side};

const FRAME_BYTES: usize = FRAME_WIDTH as usize * FRAME_HEIGHT as usize * 4;
/// One RGBA8 frame of 448 by 576 pixels.
const ARENA_FRAME_BYTES: usize = 1_032_192;

fn settings(level: Level, seed: u32) -> Settings {
    Settings {
        seat: Side::Red,
        difficulty: level,
        seed,
    }
}

/// A match in a synthetic position built from `{"square": "side:animal"}` rows.
fn synthetic(board: &[(&str, &str)], quiet: u32, tables: &Tables) -> Match {
    let pieces: Vec<[u8; 4]> = board
        .iter()
        .map(|(square, spec)| {
            let square: usize = square.parse().expect("decimal square");
            let (side, animal) = spec.split_once(':').expect("side:animal");
            let rank = NAMES
                .iter()
                .position(|name| name.eq_ignore_ascii_case(animal))
                .unwrap_or_else(|| panic!("unknown animal {animal}")) as u8;
            [
                rank,
                if side == "red" { RED } else { BLUE },
                (square / 7) as u8,
                (square % 7) as u8,
            ]
        })
        .collect();
    Match::from_position(
        jungle_core::Position::from_pieces(&pieces, RED, tables).expect("valid position"),
        RED,
        quiet,
        tables,
    )
}

/// Positions of character: the opening and later points of seeded random games.
fn positions(count: usize) -> Vec<Match> {
    let tables = Tables::default();
    let mut out = vec![Match::opening(RED, &tables)];
    let mut state = 7u32;
    for game in 0..count {
        let mut match_ = Match::opening(if game % 2 == 0 { RED } else { BLUE }, &tables);
        let plies = 5 + random32(&mut state) as usize % 40;
        while match_.is_playing() && match_.history.len() < plies {
            let legal = match_.legal(&tables);
            let pick = random32(&mut state) as usize % legal.len();
            match_.commit(legal[pick], &tables).expect("legal");
        }
        out.push(match_);
    }
    out
}

fn legal_of(match_: &Match) -> Vec<(u8, u8)> {
    match_
        .legal(&Tables::default())
        .into_iter()
        .map(|ply| (ply.src, ply.dst))
        .collect()
}

fn assert_opaque_frame(frame: &[u8]) {
    assert_eq!(frame.len(), ARENA_FRAME_BYTES);
    assert!(
        frame.chunks_exact(4).all(|pixel| pixel[3] == 255),
        "every pixel is opaque"
    );
}

#[test]
fn frame_bytes_match_the_arena_contract() {
    assert_eq!(FRAME_BYTES, ARENA_FRAME_BYTES);
    assert_eq!((FRAME_WIDTH, FRAME_HEIGHT), (448, 576));
}

#[test]
fn the_opening_handshake_returns_an_index_of_the_24_move_list() {
    let tables = Tables::default();
    let mut entrant = Competitor::default();
    entrant.init(settings(Level::Medium, 1));
    let opening = Match::opening(RED, &tables);
    let state = Snapshot::of(&opening);
    let legal = legal_of(&opening);
    assert_eq!(legal.len(), 24);
    let index = entrant.choose_move(&state, &legal, 1_000);
    assert!(index < 24, "index {index}");
    let (src, dst) = legal[index as usize];
    assert!(opening.is_legal(Ply::new(src, dst), &tables));
}

#[test]
fn every_choice_is_an_index_inside_the_legal_list_at_every_budget_and_level() {
    let tables = Tables::default();
    let mut entrant = Competitor::default();
    for match_ in positions(6) {
        let state = Snapshot::of(&match_);
        let legal = match_.legal(&tables);
        assert!(!legal.is_empty());
        let pairs: Vec<(u8, u8)> = legal.iter().map(|ply| (ply.src, ply.dst)).collect();
        for level in [Level::Easy, Level::Medium, Level::Hard] {
            entrant.init(settings(level, 3));
            for budget in [0u32, 1, 2, 17, 1_000, 5_000, 20_000, 100_000] {
                let index = entrant.choose_move(&state, &pairs, budget);
                assert!(
                    (index as usize) < pairs.len(),
                    "{level:?} budget {budget}: index {index} of {}",
                    pairs.len()
                );
                assert!(match_.is_legal(legal[index as usize], &tables));
            }
        }
    }
}

#[test]
fn the_same_inputs_give_the_same_choice_in_fresh_instances() {
    for match_ in positions(4) {
        let state = Snapshot::of(&match_);
        let legal = legal_of(&match_);
        for level in [Level::Easy, Level::Medium, Level::Hard] {
            for seed in [0u32, 7, u32::MAX] {
                let mut first = Competitor::default();
                first.init(settings(level, seed));
                let mut second = Competitor::default();
                second.init(settings(level, seed));
                assert_eq!(
                    first.choose_move(&state, &legal, 5_000),
                    second.choose_move(&state, &legal, 5_000),
                    "{level:?} seed {seed}"
                );
            }
        }
    }
}

#[test]
fn a_choice_does_not_depend_on_renders_or_on_earlier_calls() {
    let games = positions(5);
    let target = &games[2];
    let state = Snapshot::of(target);
    let legal = legal_of(target);
    let expected = {
        let mut entrant = Competitor::default();
        entrant.init(settings(Level::Hard, 11));
        entrant.choose_move(&state, &legal, 20_000)
    };
    let mut entrant = Competitor::default();
    entrant.init(settings(Level::Hard, 11));
    assert_eq!(entrant.choose_move(&state, &legal, 20_000), expected);
    for flipped in [false, true, false] {
        for progress in [0u16, 250, 1000] {
            entrant.render(&state, flipped, progress);
        }
    }
    assert_eq!(
        entrant.choose_move(&state, &legal, 20_000),
        expected,
        "after renders"
    );
    for other in &games[3..] {
        let other_state = Snapshot::of(other);
        entrant.choose_move(&other_state, &legal_of(other), 1_000);
    }
    assert_eq!(
        entrant.choose_move(&state, &legal, 20_000),
        expected,
        "after other calls"
    );
}

#[test]
fn the_lower_levels_follow_the_documented_rule() {
    use jungle_entry::{EASY_DEPTH, EASY_SHARE, MEDIUM_DEPTH, MEDIUM_SHARE};
    for budget in [1u32, 1_000, 20_000, 500_000] {
        let hard = jungle_entry::limits(Level::Hard, budget);
        let medium = jungle_entry::limits(Level::Medium, budget);
        let easy = jungle_entry::limits(Level::Easy, budget);
        assert_eq!(hard.nodes, Some(budget));
        assert_eq!(hard.depth, None);
        assert_eq!(medium.nodes, Some(budget / MEDIUM_SHARE));
        assert_eq!(medium.depth, Some(MEDIUM_DEPTH));
        assert_eq!(easy.nodes, Some(budget / EASY_SHARE));
        assert_eq!(easy.depth, Some(EASY_DEPTH));
        for limits in [hard, medium, easy] {
            assert_eq!(limits.time_ms, None, "the Arena has no clock");
        }
    }
}

#[test]
fn frames_have_the_contract_size_are_opaque_and_respond_to_flipping() {
    let tables = Tables::default();
    let mut entrant = Competitor::default();
    entrant.init(settings(Level::Medium, 1));
    let state = Snapshot::of(&Match::opening(RED, &tables));
    let frame = entrant.render(&state, false, 1000);
    assert_opaque_frame(&frame);
    assert_eq!(
        frame,
        entrant.render(&state, false, 1000),
        "the same view draws the same frame"
    );
    let flipped = entrant.render(&state, true, 1000);
    assert_opaque_frame(&flipped);
    assert_ne!(frame, flipped, "flipping changes the view");
    // Progress 1000 is settled; intermediate progress animates the last move.
    let mut moved = Match::opening(RED, &tables);
    moved
        .commit(moved.legal(&tables)[0], &tables)
        .expect("legal");
    let moved = Snapshot::of(&moved);
    let settled = entrant.render(&moved, false, 1000);
    assert_eq!(settled, entrant.render(&moved, false, 1000));
    assert_ne!(settled, entrant.render(&moved, false, 400));
}

#[test]
fn a_finished_match_shows_its_result() {
    let tables = Tables::default();
    let mut entrant = Competitor::default();
    entrant.init(settings(Level::Medium, 1));
    let mut state = Snapshot::of(&Match::opening(RED, &tables));
    let playing = entrant.render(&state, false, 1000);
    state.status = Status::Won;
    state.winner = Some(Side::Red);
    state.reason = "den".to_owned();
    let won = entrant.render(&state, false, 1000);
    assert_ne!(won, playing);
    // The same board as a draw, and as a forfeit with a reason the entrant does not know.
    state.winner = None;
    state.status = Status::Drawn;
    state.reason = "no-capture".to_owned();
    assert_ne!(entrant.render(&state, false, 1000), won);
    state.status = Status::Forfeited;
    state.winner = Some(Side::Blue);
    state.reason = "something-new".to_owned();
    assert_opaque_frame(&entrant.render(&state, true, 1000));
    assert_eq!(Reason::label(Reason::Unknown), "MATCH OVER");
}

#[test]
fn a_malformed_snapshot_never_traps_and_stays_inside_the_legal_list() {
    let tables = Tables::default();
    let opening = Match::opening(RED, &tables);
    let legal = legal_of(&opening);
    let mut entrant = Competitor::default();
    entrant.init(settings(Level::Hard, 1));
    let sound = Snapshot::of(&opening);
    let rat = Some(Piece {
        side: Side::Red,
        animal: Animal::Rat,
    });
    let broken = vec![
        // No board at all, a short board, a board with an extra square.
        Snapshot {
            board: Vec::new(),
            ..sound.clone()
        },
        Snapshot {
            board: vec![None; 10],
            ..sound.clone()
        },
        Snapshot {
            board: vec![None; 64],
            ..sound.clone()
        },
        // Far more pieces than a side can own.
        Snapshot {
            board: vec![rat; 63],
            ..sound.clone()
        },
        // Histories that cannot be replayed from the opening.
        Snapshot {
            history: vec![(1, 2), (3, 4)],
            ..sound.clone()
        },
        Snapshot {
            history: vec![(200, 250); 40],
            ..sound.clone()
        },
        Snapshot {
            no_capture_plies: u32::MAX,
            ..sound.clone()
        },
        Snapshot {
            reason: String::new(),
            ..sound.clone()
        },
        Snapshot {
            rev: u32::MAX,
            ..sound.clone()
        },
    ];
    for state in &broken {
        assert_opaque_frame(&entrant.render(state, false, 1000));
        let index = entrant.choose_move(state, &legal, 1_000);
        assert!((index as usize) < legal.len(), "{index}");
    }
    // An empty legal list leaves nothing valid to return, but must not trap either.
    assert_eq!(entrant.choose_move(&sound, &[], 1_000), 0);
}

#[test]
fn with_an_unusable_board_the_fallback_takes_a_capture() {
    let tables = Tables::default();
    // A red elephant beside a blue cat on a red trap, with quiet moves available too.
    let match_ = synthetic(&[("51", "red:elephant"), ("52", "blue:cat")], 0, &tables);
    let legal = legal_of(&match_);
    assert!(legal.contains(&(51, 52)));
    let sound = Snapshot::of(&match_);
    let mut entrant = Competitor::default();
    entrant.init(settings(Level::Easy, 1));
    // The same board with nine more red rats: more pieces than a side can own, so the
    // engine refuses it and the fallback has to choose.
    let mut unusable = sound.clone();
    for square in [41, 34, 27, 20, 13, 6, 5, 1, 2] {
        unusable.board[square] = Some(Piece {
            side: Side::Red,
            animal: Animal::Rat,
        });
    }
    let index = entrant.choose_move(&unusable, &legal, 1_000);
    assert_eq!(
        legal[index as usize],
        (51, 52),
        "the fallback captures: {legal:?}"
    );
    // With the board usable the engine also takes a free piece.
    let index = entrant.choose_move(&sound, &legal, 5_000);
    assert_eq!(legal[index as usize], (51, 52));
}

#[test]
fn an_entrant_that_was_never_initialised_still_plays_and_draws() {
    let tables = Tables::default();
    let opening = Match::opening(RED, &tables);
    let state = Snapshot::of(&opening);
    let legal = legal_of(&opening);
    let mut entrant = Competitor::default();
    assert_opaque_frame(&entrant.render(&state, false, 1000));
    let index = entrant.choose_move(&state, &legal, 20_000);
    assert!((index as usize) < legal.len());
}

#[test]
fn the_snapshot_of_a_match_carries_the_wire_values() {
    let tables = Tables::default();
    let mut match_ = Match::opening(RED, &tables);
    // Red's elephant steps forward, Blue's lion steps down: two quiet plies.
    for ply in [Ply::new(42, 35), Ply::new(0, 7)] {
        match_.commit(ply, &tables).expect("legal");
    }
    let state = Snapshot::of(&match_);
    assert_eq!(state.rev, 2);
    assert_eq!(state.first_side, Side::Red);
    assert_eq!(state.to_play, Side::Red);
    assert_eq!(state.history, vec![(42, 35), (0, 7)]);
    assert_eq!(state.no_capture_plies, 2);
    assert_eq!(state.status, Status::Playing);
    assert_eq!(state.winner, None);
    assert_eq!(state.reason, "");
    assert_eq!(state.board.len(), 63);
    let elephant = Piece {
        side: Side::Red,
        animal: Animal::Elephant,
    };
    let lion = Piece {
        side: Side::Blue,
        animal: Animal::Lion,
    };
    assert_eq!(state.board[35], Some(elephant));
    assert_eq!(state.board[42], None);
    assert_eq!(state.board[7], Some(lion));
    assert_eq!(state.board[0], None);
    // A capture resets the quiet count.
    let mut match_ = synthetic(
        &[
            ("42", "red:rat"),
            ("43", "blue:elephant"),
            ("0", "blue:rat"),
        ],
        5,
        &tables,
    );
    match_.commit(Ply::new(42, 43), &tables).expect("legal");
    let state = Snapshot::of(&match_);
    assert_eq!(state.no_capture_plies, 0);
    assert_eq!(state.status, Status::Playing);
    assert_eq!(state.to_play, Side::Blue);
    // Entering the den ends the match and names the reason. The turn still passes on.
    let mut den = synthetic(&[("2", "red:cat"), ("0", "blue:rat")], 99, &tables);
    den.commit(Ply::new(2, 3), &tables).expect("legal");
    let state = Snapshot::of(&den);
    assert_eq!(state.status, Status::Won);
    assert_eq!(state.winner, Some(Side::Red));
    assert_eq!(state.reason, "den");
    assert_eq!(state.to_play, Side::Blue);
    den.forfeit(BLUE, jungle_core::Reason::Timeout)
        .expect_err("a finished match cannot be forfeited");
}

#[test]
fn the_metadata_matches_the_identity_module() {
    let metadata = jungle_entry::metadata();
    assert_eq!(metadata.title, jungle_identity::title());
    assert_eq!(metadata.rules_id, "desktop-jungle-v2");
    assert_eq!(metadata.rules_digest, jungle_identity::RULES_DIGEST);
    assert_eq!(metadata.game_version, jungle_identity::GAME_VERSION);
    assert_eq!(metadata.model_platform, "official");
    assert!(metadata.github_url.starts_with("https://github.com/"));
    for value in [
        &metadata.title,
        &metadata.game_version,
        &metadata.model,
        &metadata.code_agent,
        &metadata.model_platform,
        &metadata.github_url,
        &metadata.engine_version,
        &metadata.runtime,
        &metadata.rules_id,
        &metadata.rules_digest,
    ] {
        assert!(!value.is_empty() && value.chars().count() <= 160);
    }
}

#[test]
fn the_engine_sees_the_repetition_history_of_the_snapshot() {
    let tables = Tables::default();
    // Blue is a piece ahead and to move; `5 -> 6` would repeat the starting position
    // for the third time and give the win away.
    let mut match_ = synthetic(
        &[
            ("42", "red:cat"),
            ("6", "blue:dog"),
            ("14", "blue:elephant"),
        ],
        0,
        &tables,
    );
    for ply in [
        Ply::new(42, 43),
        Ply::new(6, 5),
        Ply::new(43, 42),
        Ply::new(5, 6),
        Ply::new(42, 43),
        Ply::new(6, 5),
        Ply::new(43, 42),
    ] {
        match_.commit(ply, &tables).expect("legal");
    }
    assert_eq!(match_.to_play(), BLUE);
    let state = Snapshot::of(&match_);
    let legal = legal_of(&match_);
    assert!(legal.contains(&(5, 6)));
    let mut entrant = Competitor::default();
    entrant.init(settings(Level::Hard, 1));
    let index = entrant.choose_move(&state, &legal, 100_000);
    assert_ne!(
        legal[index as usize],
        (5, 6),
        "repeating would draw a won game"
    );
    // The same position without its history: the engine cannot know, but still moves.
    let blank = Snapshot {
        history: Vec::new(),
        ..state.clone()
    };
    let index = entrant.choose_move(&blank, &legal, 20_000);
    assert!((index as usize) < legal.len());
}
