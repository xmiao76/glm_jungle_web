//! What the game shows, and the keys that work anywhere on the page.
use super::*;
use crate::board::BoardView;
use crate::engine::Backend;
use crate::views::{self, GameView};

/// The modifier keys held with a key press.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Held {
    pub control: bool,
    pub meta: bool,
    pub alternate: bool,
}

/// Keys that work anywhere on the page. They do nothing while the person is typing
/// into a field.
pub(super) fn shortcut(key: &KeyboardEvent) -> Option<Msg> {
    let typing = key
        .target()
        .and_then(|target| target.dyn_into::<Element>().ok())
        .is_some_and(|element| matches!(element.tag_name().to_ascii_lowercase().as_str(), "input" | "textarea" | "select"));
    if typing {
        return None;
    }
    shortcut_for(
        &key.key().to_ascii_lowercase(),
        Held {
            control: key.ctrl_key(),
            meta: key.meta_key(),
            alternate: key.alt_key(),
        },
    )
}

/// What a key press asks for, from the key's name in lower case and the modifier keys
/// held with it.
///
/// A plain letter is a shortcut of the game. The same letter with Control, Alt or Meta
/// held is not: that key press belongs to the browser or to the system, as Control+F
/// is find and Control+U is to view the page's source, and the game leaves it alone.
/// Undo is the one shortcut that is bound the usual way as well, Control+Z or
/// Command+Z.
pub fn shortcut_for(key: &str, held: Held) -> Option<Msg> {
    let plain = !held.control && !held.meta && !held.alternate;
    match key {
        "escape" if plain => Some(Msg::Escape),
        "u" if plain => Some(Msg::Undo),
        "z" if (held.control || held.meta) && !held.alternate => Some(Msg::Undo),
        "f" if plain => Some(Msg::Flip),
        "m" if plain => Some(Msg::Mute),
        _ => None,
    }
}

impl App {
    /// The game as the page shows it.
    pub(super) fn show(&self, ctx: &Context<Self>) -> Html {
        if self.loading {
            return html! { <div class="app app--loading" data-screen="loading"></div> };
        }
        let send = ctx.link().callback(|message: Msg| message);
        let content = match self.screen {
            Screen::Menu => html! {
                <views::MenuScreen setup={self.setup} muted={self.sounds.muted()}
                    art={self.art.clone()} metadata={self.metadata.clone()} send={send.clone()} />
            },
            Screen::Game => html! {
                <views::GameScreen view={self.game_view()} art={self.art.clone()} send={send.clone()} />
            },
        };
        let sheet = match self.sheet {
            Some(Sheet::Rules) => html! {
                <views::RulesSheet art={self.art.clone()} metadata={self.metadata.clone()} send={send.clone()} />
            },
            Some(Sheet::Arena) => html! {
                <views::ArenaSheet arena={self.arena.clone()} metadata={self.metadata.clone()}
                    art={self.art.clone()} copied={self.sha_copied} send={send.clone()} />
            },
            None => Html::default(),
        };
        // While a sheet is open the screen under it takes no input or focus.
        let behind = self.sheet.is_some();
        html! {
            <div class="app" data-screen={self.screen.name()} data-state={self.state_name()}
                 data-moves={self.moves().to_string()}
                 data-engine={self.engine.backend().map_or("starting", Backend::label)}
                 data-level={drive::level_label(self.setup.difficulty)}
                 data-mode={self.setup.mode.name()}
                 data-sheet={self.sheet.map_or("none", Sheet::name)}>
                <div class="stage" inert={behind}>
                    {content}
                </div>
                {sheet}
            </div>
        }
    }

    /// What the game is doing, for the page and its tests.
    fn state_name(&self) -> &'static str {
        if self.screen != Screen::Game {
            return "idle";
        }
        match self.session.as_deref() {
            Some(game) if !game.is_playing() => "over",
            Some(_) if self.animation.is_some() => "animating",
            Some(_) if self.engine.is_thinking() => "thinking",
            Some(_) => "playing",
            None => "idle",
        }
    }

    fn moves(&self) -> usize {
        self.session.as_deref().map_or(0, |game| game.plies())
    }

    fn game_view(&self) -> GameView {
        GameView {
            session: self.session.clone().unwrap_or_else(|| Shared::new(Session::new(self.setup))),
            board: self.board_view(),
            search: self.search,
            eval_blue: self.eval_blue(),
            // Why the engine is on the main thread, or what was wrong with its last answer.
            engine_error: self
                .engine
                .error()
                .map(str::to_owned)
                .or_else(|| self.engine_fault.clone()),
            muted: self.sounds.muted(),
        }
    }

    /// Blue's share of the position in percent, by the engine's latest score.
    fn eval_blue(&self) -> Option<f64> {
        let (info, side) = self.search.zip(self.search_side)?;
        let for_blue = if side == Side::Blue { 1.0 } else { -1.0 };
        Some(50.0 + 50.0 * (info.score / 2500.0).tanh() * for_blue)
    }

    /// What the board shows now.
    fn board_view(&self) -> BoardView {
        let Some(game) = self.session.as_deref() else {
            return BoardView {
                grid: Rc::new([0; 63]),
                flipped: self.flipped,
                last_move: None,
                to_play: None,
                selection: None,
                quiet: Rc::from(Vec::new()),
                captures: Rc::from(Vec::new()),
                cursor: None,
                flight: None,
                interactive: false,
            };
        };
        // While a move is in flight the board still shows the position before it.
        let (grid, last_move) = match &self.animation {
            Some(animation) => (animation.before.clone(), None),
            None => (Rc::new(game.grid()), game.last_move()),
        };
        let selection = self.selected.filter(|_| self.may_select());
        // The selected piece's destinations: empty squares, and squares it captures on.
        let (quiet, captures) = selection.map_or_else(
            || (Vec::new(), Vec::new()),
            |source| {
                let grid = game.grid();
                let destinations = game.legal_from(source).into_iter().map(|ply| ply.dst);
                destinations.partition(|dst| grid[usize::from(*dst)] == 0)
            },
        );
        BoardView {
            grid,
            flipped: self.flipped,
            last_move,
            to_play: game.is_playing().then_some(game.to_play()),
            selection,
            quiet: Rc::from(quiet),
            captures: Rc::from(captures),
            cursor: self
                .cursor
                .filter(|_| self.keyboard_cursor && self.may_select()),
            flight: self.animation.as_ref().map(|animation| animation.flight),
            interactive: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLAIN: Held = Held {
        control: false,
        meta: false,
        alternate: false,
    };

    #[test]
    fn the_plain_letters_are_the_game_s_shortcuts() {
        assert_eq!(shortcut_for("escape", PLAIN), Some(Msg::Escape));
        assert_eq!(shortcut_for("u", PLAIN), Some(Msg::Undo));
        assert_eq!(shortcut_for("f", PLAIN), Some(Msg::Flip));
        assert_eq!(shortcut_for("m", PLAIN), Some(Msg::Mute));
        // Names come in lower case; Shift is no modifier the browser binds, so a
        // capital is the same key to the caller, which lowercases it.
        for letter in ["a", "z", "n", "enter", " "] {
            assert_eq!(shortcut_for(letter, PLAIN), None, "{letter}");
        }
    }

    #[test]
    fn undo_is_also_bound_the_usual_way() {
        assert_eq!(
            shortcut_for("z", Held {
                control: true,
                ..PLAIN
            }),
            Some(Msg::Undo)
        );
        assert_eq!(
            shortcut_for("z", Held {
                meta: true,
                ..PLAIN
            }),
            Some(Msg::Undo),
            "on a Mac"
        );
        assert_eq!(
            shortcut_for("z", Held {
                alternate: true,
                ..PLAIN
            }),
            None,
            "Alt+Z is not undo"
        );
        assert_eq!(
            shortcut_for("z", Held {
                control: true,
                alternate: true,
                ..PLAIN
            }),
            None
        );
    }

    #[test]
    fn a_letter_with_control_alt_or_meta_held_is_left_to_the_browser() {
        for held in [
            Held {
                control: true,
                ..PLAIN
            },
            Held {
                meta: true,
                ..PLAIN
            },
            Held {
                alternate: true,
                ..PLAIN
            },
            Held {
                control: true,
                meta: true,
                ..PLAIN
            },
        ] {
            for letter in ["u", "f", "m", "escape"] {
                assert_eq!(shortcut_for(letter, held), None, "{letter} with {held:?}");
            }
        }
        // So Control+F finds on the page, and does not flip the board.
        assert_eq!(shortcut_for("f", Held {
            control: true,
            ..PLAIN
        }), None);
    }
}
