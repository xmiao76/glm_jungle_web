//! The screens and sheets the game shows.
mod arena;
mod game;
mod menu;
mod rules;
mod widgets;

pub use arena::ArenaSheet;
pub use game::{GameScreen, GameView};
pub use menu::{MenuScreen, press};
pub use rules::RulesSheet;
pub(crate) use widgets::{field, segmented};
