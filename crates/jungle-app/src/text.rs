//! What the game says to the person playing it.
use crate::session::{Outcome, Setup};
use jungle_core::Reason;

/// Why a game ended, in words that follow "wins" or "is drawn".
pub fn because(reason: Reason) -> &'static str {
    match reason {
        Reason::Den => "by entering the enemy den",
        Reason::Elimination => "by capturing every enemy piece",
        Reason::Immobilization => "because the other side has no legal move",
        Reason::Repetition => "because the same position came up three times",
        Reason::NoCapture => "because 100 moves in a row had no capture",
        Reason::Timeout | Reason::Trap | Reason::InvalidMove => "because the engine stopped working",
    }
}

/// The title and the explanation of a finished game.
pub fn result(outcome: Outcome, setup: Setup) -> (String, String) {
    let why = because(outcome.reason);
    match (setup.mode, outcome.winner) {
        (crate::session::Mode::AiVsAi, Some(side)) => (format!("{side} wins"), why[0..1].to_uppercase() + &why[1..]),
        (crate::session::Mode::HumanVsAi, Some(side)) if side == setup.human => {
            ("You win".to_owned(), format!("You win {why}."))
        }
        (crate::session::Mode::HumanVsAi, Some(_)) => ("You lose".to_owned(), format!("The engine wins {why}.")),
        (_, None) => ("Draw".to_owned(), format!("The game is drawn {why}.")),
    }
}

/// Who is asking for a move, in a sentence.
pub fn turn(session: &crate::session::Session) -> String {
    if !session.is_playing() {
        return "Game over".to_owned();
    }
    let side = session.to_play();
    match session.setup.mode {
        crate::session::Mode::AiVsAi if session.paused => format!("{side} to move, paused"),
        crate::session::Mode::AiVsAi => format!("{side} is thinking"),
        crate::session::Mode::HumanVsAi if side == session.setup.human => "Your move".to_owned(),
        crate::session::Mode::HumanVsAi => "The engine is thinking".to_owned(),
    }
}

/// How to play, as sections of a title and their paragraphs.
pub const RULES: &[(&str, &[&str])] = &[
    (
        "The goal",
        &[
            "Win by moving any one of your pieces into the enemy den, or by capturing every enemy piece.",
            "If it is your turn and you have no legal move, you lose.",
        ],
    ),
    (
        "Ranks",
        &[
            "A piece captures an enemy piece of equal or lower rank.",
            "The rat is the exception: it can capture the elephant, and the elephant cannot capture the rat.",
        ],
    ),
    (
        "Water and jumps",
        &[
            "Only the rat may enter the water. A rat in the water cannot capture a piece on land, and a piece on land cannot capture a rat in the water.",
            "A lion can jump across two or three water squares and a tiger across two. Any rat, of either side, standing in the water blocks the jump.",
        ],
    ),
    (
        "Traps and dens",
        &[
            "A piece standing on an enemy trap has rank zero, so any enemy piece can capture it. Your own traps do not affect your pieces.",
            "You cannot enter your own den.",
        ],
    ),
    (
        "Draws",
        &[
            "The game is drawn when the same position, with the same side to move, comes up a third time.",
            "It is also drawn after 100 moves in a row without a capture.",
        ],
    ),
    (
        "Playing",
        &[
            "Click one of your pieces to select it. Paw prints mark the squares it can move to and claw marks the pieces it can capture. Click a mark to move.",
            "A light around a den shows whose turn it is.",
        ],
    ),
    (
        "Controls",
        &[
            "Undo takes back your last move together with the engine's reply. In AI vs AI it takes back two moves and pauses the game.",
            "Flip board turns the board around without changing the game. Sound switches the effects on or off and remembers your choice.",
            "Keyboard: the arrow keys move the cursor, Enter selects and moves, U undoes, F flips, M mutes and Escape returns to the menu.",
        ],
    ),
];

/// What the levels mean, shown with the difficulty choice. Easy is limited by depth,
/// which it reaches in a few milliseconds, so it answers at once; the others use the
/// time they are given unless more search cannot change the move.
pub fn level_note(level: jungle_entry::Level) -> &'static str {
    match level {
        jungle_entry::Level::Easy => "Looks three moves ahead, and answers at once.",
        jungle_entry::Level::Medium => "Thinks for up to six tenths of a second a move.",
        jungle_entry::Level::Hard => "Thinks for most of a second on every move.",
    }
}
