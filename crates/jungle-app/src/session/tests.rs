use super::*;
use jungle_core::BLUE;
use jungle_render::Side::{Blue, Red};

fn session(mode: Mode, human: Side, first: Side) -> Session {
    Session::new(Setup {
        mode,
        difficulty: Level::Easy,
        human,
        first,
    })
}

/// Plays the first legal move, and reports whether it was accepted.
fn play_first(session: &mut Session) -> Ply {
    let ply = session.legal()[0];
    assert!(session.play(ply));
    ply
}

#[test]
fn a_game_opens_from_the_starting_position_with_whoever_the_setup_names_to_move() {
    for first in [Red, Blue] {
        let game = session(Mode::HumanVsAi, Red, first);
        assert_eq!(game.to_play(), first, "only who moves first changes");
        assert_eq!(game.plies(), 0);
        assert!(game.is_playing());
        assert_eq!(game.outcome(), None);
        assert_eq!(game.grid().iter().filter(|&&code| code != 0).count(), 16);
        // Red's elephant starts on 42 and Blue's on 20.
        assert_eq!(Side::of(jungle_core::owner(game.grid()[42])), Red);
        assert_eq!(jungle_core::pt(game.grid()[42]), 8);
        assert_eq!(Side::of(jungle_core::owner(game.grid()[20])), Blue);
        assert_eq!(jungle_core::pt(game.grid()[20]), 8);
        assert_eq!(game.legal().len(), 24);
        assert_eq!(game.last_move(), None);
    }
}

#[test]
fn the_person_and_the_engine_take_turns_according_to_who_opens() {
    // The person is Red and opens.
    let mut game = session(Mode::HumanVsAi, Red, Red);
    assert!(game.human_to_move());
    assert!(!game.engine_to_move());
    let ply = play_first(&mut game);
    assert_eq!((ply.src, ply.dst), (42, 35), "index 0 of the opening list");
    assert_eq!(game.to_play(), Blue);
    assert!(game.engine_to_move());
    assert!(!game.human_to_move());
    play_first(&mut game);
    assert!(game.human_to_move());
    assert_eq!(game.plies(), 2);

    // The person is Red and the engine, as Blue, opens.
    let game = session(Mode::HumanVsAi, Red, Blue);
    assert_eq!(game.to_play(), Blue);
    assert!(game.engine_to_move());
    assert!(game.setup.engine_opens());
    assert!(!game.human_to_move());

    // The person may choose either colour, independently of who opens.
    let game = session(Mode::HumanVsAi, Blue, Red);
    assert_eq!(game.setup.engine(), Red);
    assert!(!game.human_to_move());
    assert!(game.engine_to_move());

    // AI vs AI: the engine is asked on every turn, until the game is paused.
    let mut game = session(Mode::AiVsAi, Red, Blue);
    assert_eq!(game.to_play(), Blue);
    assert!(game.engine_to_move());
    assert!(!game.human_to_move());
    game.paused = true;
    assert!(!game.engine_to_move());
}

#[test]
fn the_person_may_select_only_their_own_pieces_on_their_turn() {
    let mut game = session(Mode::HumanVsAi, Red, Red);
    let grid = game.grid();
    assert!(game.is_human_piece(grid[42]), "the red elephant");
    assert!(!game.is_human_piece(grid[20]), "the blue elephant");
    assert!(!game.is_human_piece(grid[35]), "an empty square");
    play_first(&mut game);
    // Now it is the engine's turn, and nothing can be selected.
    assert!(!game.is_human_piece(game.grid()[42]));
    // With the person as Blue and Blue to move, Blue's pieces are theirs and Red's are not.
    let game = session(Mode::HumanVsAi, Blue, Blue);
    assert!(game.human_to_move());
    assert!(game.is_human_piece(game.grid()[14]), "the blue rat");
    assert!(!game.is_human_piece(game.grid()[48]), "the red rat");
    // Before the person's first turn nothing is theirs to select, whoever opens.
    let game = session(Mode::HumanVsAi, Blue, Red);
    assert!(!game.is_human_piece(game.grid()[14]), "Red opens, so it is the engine's turn");
}

#[test]
fn a_note_writes_the_animal_and_the_squares_and_nothing_else() {
    let quiet = MoveNote {
        side: Red,
        animal: Animal::Elephant,
        src: 42,
        dst: 35,
        capture: false,
    };
    assert_eq!(quiet.movement(), "Elephant 42→35");
    let capture = MoveNote {
        animal: Animal::Rat,
        src: 14,
        dst: 21,
        capture: true,
        ..quiet
    };
    assert_eq!(capture.movement(), "Rat 14×21");
}

#[test]
fn moves_reach_the_engine_as_the_position_it_is_asked_about() {
    let mut game = session(Mode::HumanVsAi, Red, Red);
    play_first(&mut game);
    let snapshot = game.snapshot();
    assert_eq!(snapshot.rev, 1);
    assert_eq!(snapshot.history, vec![(42, 35)]);
    assert_eq!(snapshot.to_play, Blue);
    assert_eq!(snapshot.no_capture_plies, 1);
    assert_eq!(snapshot.status, jungle_entry::Status::Playing);
    assert_eq!(snapshot.board[35], Some(jungle_render::Piece { side: Red, animal: jungle_render::Animal::Elephant }));
    assert_eq!(snapshot.board[42], None);
    assert_eq!(snapshot.first_side, Red);
}

#[test]
fn an_illegal_move_changes_nothing() {
    let mut game = session(Mode::HumanVsAi, Red, Red);
    let before = game.snapshot();
    // Red's elephant is on 42, beside empty land on 35 and 49.
    assert!(!game.play(Ply::new(42, 28)), "two squares away: pieces step one square");
    assert!(!game.play(Ply::new(42, 36)), "36 is water, and the elephant does not swim");
    assert!(!game.play(Ply::new(42, 56)), "56 holds Red's own tiger");
    assert!(!game.play(Ply::new(20, 21)), "a step Blue's elephant could make, but it is not Blue's turn");
    assert_eq!(game.snapshot(), before);
}

#[test]
fn undo_in_human_vs_ai_returns_to_the_person_s_last_turn() {
    // The person opens and the engine is still thinking: undo takes the move back.
    let mut game = session(Mode::HumanVsAi, Red, Red);
    assert!(!game.can_undo(), "nothing to take back before the first move");
    play_first(&mut game);
    assert_eq!(game.undo_revision(), Some(0));
    assert!(game.undo());
    assert_eq!(game.plies(), 0);
    assert_eq!(game.to_play(), Red);
    assert!(game.human_to_move());

    // Two moves are played; undo returns to the position before the person's move.
    play_first(&mut game);
    play_first(&mut game);
    assert_eq!(game.plies(), 2);
    assert!(game.human_to_move());
    assert_eq!(game.undo_revision(), Some(0));
    assert!(game.undo());
    assert_eq!(game.plies(), 0);
    assert_eq!(game.to_play(), Red);

    // Four moves: back to the position after the first pair.
    for _ in 0..4 {
        play_first(&mut game);
    }
    assert_eq!(game.plies(), 4);
    assert_eq!(game.undo_revision(), Some(2));
    assert!(game.undo());
    assert_eq!(game.plies(), 2);
    assert!(game.human_to_move());
    assert!(!game.paused, "Human vs AI is never paused by undo");
}

#[test]
fn undo_after_the_engine_opens_keeps_the_engine_s_first_move() {
    let mut game = session(Mode::HumanVsAi, Red, Blue);
    play_first(&mut game);
    assert_eq!(game.plies(), 1);
    assert!(game.human_to_move());
    assert!(!game.can_undo(), "the person has not moved yet");
    play_first(&mut game);
    play_first(&mut game);
    assert_eq!(game.plies(), 3);
    assert_eq!(game.undo_revision(), Some(1));
    assert!(game.undo());
    assert_eq!(game.plies(), 1);
    assert_eq!(game.to_play(), Red, "the person is to move again");
    assert!(!game.can_undo());
}

#[test]
fn undo_restores_the_history_the_counters_and_the_board_exactly() {
    // Two rats step out and back, five plies: nothing is captured, so the quiet counter
    // climbs. Blue is the person here, and the engine opens.
    let tables = Tables::default();
    let mut reference = Match::opening(BLUE, &tables);
    let shuffle = [
        Ply::new(14, 21),
        Ply::new(48, 41),
        Ply::new(21, 14),
        Ply::new(41, 48),
    ];
    let mut history = Vec::new();
    let mut played = Vec::new();
    for ply in shuffle.into_iter().cycle().take(5) {
        reference.commit(ply, &tables).expect("legal");
        history.push(ply);
        played.push(reference.clone());
    }
    let mut game = Session::new(Setup {
        mode: Mode::HumanVsAi,
        difficulty: Level::Easy,
        human: Blue,
        first: Blue,
    });
    for ply in &history {
        assert!(game.legal().contains(ply), "{ply:?}");
        assert!(game.play(*ply));
    }
    assert_eq!(game.snapshot().no_capture_plies, 5);
    assert_eq!(game.to_play(), Red, "the engine is to move");
    assert_eq!(game.undo_revision(), Some(4));
    assert!(game.undo());
    // It is the engine's turn, so undo takes back one move: the person's last.
    let restored = game.snapshot();
    assert_eq!(restored.history.len(), 4);
    assert_eq!(restored.board, Snapshot::of(&played[3]).board);
    let pairs = |game: &Match| game.history.iter().map(|ply| (ply.src, ply.dst)).collect::<Vec<_>>();
    assert_eq!(restored.history, pairs(&played[3]));
    assert_eq!(restored.no_capture_plies, 4);
    assert_eq!(restored.to_play, Blue);
    assert_eq!(game.legal(), played[3].legal(&tables));
}

#[test]
fn undo_in_ai_vs_ai_takes_back_two_moves_and_pauses() {
    let mut game = session(Mode::AiVsAi, Red, Red);
    assert!(!game.can_undo());
    play_first(&mut game);
    assert!(!game.can_undo(), "one move is not a full move back");
    play_first(&mut game);
    play_first(&mut game);
    assert_eq!(game.plies(), 3);
    assert_eq!(game.undo_revision(), Some(1));
    assert!(game.undo());
    assert_eq!(game.plies(), 1);
    assert_eq!(game.to_play(), Blue, "the same side is to play as before undo");
    assert!(game.paused, "the game waits after undo");
    assert!(!game.engine_to_move());
    game.paused = false;
    assert!(game.engine_to_move());
}

#[test]
fn a_finished_game_takes_no_more_moves_but_can_be_stepped_back() {
    let mut game = session(Mode::HumanVsAi, Red, Red);
    // Play legal moves until the game ends, the person's side included.
    let mut turn = 0;
    while game.is_playing() && turn < 600 {
        let legal = game.legal();
        let ply = legal[(turn * 7 + 3) % legal.len()];
        assert!(game.play(ply));
        turn += 1;
    }
    assert!(!game.is_playing(), "the game ends within 600 plies");
    assert!(game.outcome().is_some());
    assert!(!game.engine_to_move());
    assert!(!game.human_to_move());
    assert!(!game.play(Ply::new(0, 1)), "no move is accepted any more");
    // However it ended, the person can step back into the game. When the person's own
    // move ended it, that move alone goes; when the engine's did, its move and the
    // person's move before it go.
    let played = game.plies();
    let person_moved_last = game.to_play() != Red;
    let back = if person_moved_last { 1 } else { 2 };
    assert!(played >= back);
    assert_eq!(game.undo_revision(), Some((played - back) as u32));
    assert!(game.undo());
    assert_eq!(game.plies(), played - back);
    assert_eq!(game.to_play(), Red);
    assert!(game.is_playing());
}

#[test]
fn move_notes_name_the_piece_and_mark_captures() {
    let mut game = session(Mode::AiVsAi, Red, Blue);
    assert!(game.notes().is_empty());
    // Play legal moves until the board has seen two captures.
    let mut turn = 0;
    let mut captures = Vec::new();
    while game.is_playing() && turn < 400 && captures.len() < 2 {
        let legal = game.legal();
        let ply = legal[(turn * 5 + 1) % legal.len()];
        let captures_a_piece = game.grid()[usize::from(ply.dst)] != 0;
        assert!(game.play(ply));
        let note = *game.notes().last().expect("a note per move");
        assert_eq!(note.capture, captures_a_piece);
        assert_eq!((note.src, note.dst), (ply.src, ply.dst));
        if note.capture {
            captures.push(note);
        }
        turn += 1;
    }
    assert_eq!(captures.len(), 2, "two captures happened");
    // The side that opened made the first move, and the sides alternate.
    assert_eq!((game.notes()[0].side, game.notes()[1].side), (Blue, Red));
    assert!(game
        .notes()
        .windows(2)
        .all(|pair| pair[0].side != pair[1].side));
    // A capture is written with a cross and any other move with an arrow.
    assert!(captures.iter().all(|note| note.movement().contains('×')));
    assert!(game
        .notes()
        .iter()
        .filter(|note| !note.capture)
        .all(|note| note.movement().contains('→') && !note.movement().contains('×')));
    // Every capture the referee counted has its note.
    let captured: usize = [Red, Blue].iter().map(|side| game.captured_by(*side).len()).sum();
    assert_eq!(game.notes().iter().filter(|note| note.capture).count(), captured);
    assert_eq!(game.notes().len(), game.plies());
}

#[test]
fn undo_truncates_the_notes_with_the_history() {
    let mut game = session(Mode::HumanVsAi, Red, Blue);
    for _ in 0..6 {
        play_first(&mut game);
    }
    assert_eq!(game.notes().len(), 6);
    // The engine is to move, so undo takes back the person's last move and nothing else.
    assert_eq!(game.to_play(), Blue);
    let kept: Vec<MoveNote> = game.notes()[..5].to_vec();
    assert_eq!(game.undo_revision(), Some(5));
    assert!(game.undo());
    assert_eq!(game.notes(), kept);
    assert_eq!(game.notes().len(), game.plies());
    assert_eq!(game.plies(), 5);
    assert!(game.human_to_move());
    // A second undo reaches back over the engine's move to the person's move before it.
    let kept: Vec<MoveNote> = game.notes()[..3].to_vec();
    assert_eq!(game.undo_revision(), Some(3));
    assert!(game.undo());
    assert_eq!(game.notes(), kept);
    assert_eq!(game.notes().len(), game.plies());
}
