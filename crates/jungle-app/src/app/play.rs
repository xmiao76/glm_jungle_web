//! Changing the game on the board: starting one, playing and taking back moves, and
//! the download of the Arena component.
use super::*;

impl App {
    /// Starts a game with the current setup.
    pub(super) fn start_game(&mut self, ctx: &Context<Self>, now: f64) {
        // Nothing asked of the engine before belongs to a game any more.
        self.drop_engine_work(ctx);
        self.engine.requests.reset();
        self.engine_fault = None;
        let human_at_the_bottom = self.setup.mode == Mode::HumanVsAi && self.setup.human == Side::Blue;
        self.session = Some(Shared::new(Session::new(self.setup)));
        self.screen = Screen::Game;
        self.sheet = None;
        self.selected = None;
        self.animation = None;
        self.waiting = None;
        self.search = None;
        self.announced = false;
        // The person's side sits at the bottom of the board.
        self.flipped = human_at_the_bottom;
        // The keyboard cursor starts on the elephant at the bottom, unseen until the
        // keyboard is used.
        self.cursor = Some(if self.flipped { 20 } else { 42 });
        self.keyboard_cursor = false;
        self.not_before = now + PACE_MS;
    }

    /// Forgets whatever the engine is working on. Its answer, when it comes, is dropped.
    fn drop_engine_work(&mut self, ctx: &Context<Self>) {
        let mut start = Self::worker_starter(&self.bridge.clone(), ctx);
        if self.engine.drop_request(&mut start, crate::now()) {
            self.engine_changed();
        }
    }

    /// Leaves the board for the menu.
    pub(super) fn leave_game(&mut self, ctx: &Context<Self>) {
        self.drop_engine_work(ctx);
        self.engine.requests.reset();
        self.screen = Screen::Menu;
        self.session = None;
        self.animation = None;
        self.waiting = None;
        self.selected = None;
        self.sheet = None;
        self.search = None;
    }

    /// True while the person may select a piece.
    pub(super) fn may_select(&self) -> bool {
        self.session.as_deref().is_some_and(|game| game.human_to_move()) && self.animation.is_none()
    }

    /// The person pointed at a square.
    pub(super) fn square(&mut self, square: u8, now: f64) -> bool {
        if !self.may_select() {
            return false;
        }
        let Some(game) = self.session.as_deref() else {
            return false;
        };
        let code = game.grid()[usize::from(square)];
        self.cursor = Some(square);
        // The brackets of the keyboard cursor are for the keyboard: a pointer needs no
        // mark under where it already is.
        self.keyboard_cursor = false;
        match self.selected {
            // Pointing at the selected piece again puts it down.
            Some(source) if source == square => self.selected = None,
            Some(source) => {
                // Pointing at a destination moves the piece there.
                if let Some(ply) = game.legal_from(source).into_iter().find(|ply| ply.dst == square) {
                    return self.play(ply, now);
                }
                self.selected = pick(square, code, game);
            }
            None => self.selected = pick(square, code, game),
        }
        if self.selected == Some(square) {
            self.sounds.play(Sound::Select);
        }
        true
    }

    /// The keyboard cursor moved one square. Returns true when the page changed: the
    /// cursor moved, or its brackets came on for the first time.
    pub(super) fn step(&mut self, step: Step) -> bool {
        if self.screen != Screen::Game {
            return false;
        }
        let brackets_were_off = !self.keyboard_cursor;
        self.keyboard_cursor = true;
        let from = self.cursor.unwrap_or(42);
        self.cursor = Some(crate::geometry::stepped(from, step, self.flipped));
        brackets_were_off || self.cursor != Some(from)
    }

    /// The keyboard confirmed the square under its cursor.
    pub(super) fn confirm(&mut self) -> bool {
        let Some(square) = self.cursor else {
            return false;
        };
        let brackets_were_off = !self.keyboard_cursor;
        let now = crate::now();
        let moved = self.square(square, now);
        self.keyboard_cursor = true;
        brackets_were_off || moved
    }

    /// Plays a move for the side to play and starts it on the board.
    pub(super) fn play(&mut self, ply: Ply, now: f64) -> bool {
        let Some(game) = self.session.as_deref() else {
            return false;
        };
        let position = game.grid();
        let (mover, taken) = (position[usize::from(ply.src)], position[usize::from(ply.dst)]);
        self.change(|game| {
            game.play(ply);
        });
        self.selected = None;
        self.cursor = Some(ply.dst);
        self.animation = Some(Animation {
            flight: Flight {
                from: ply.src,
                to: ply.dst,
                piece: mover,
                captured: (taken != 0).then_some(taken),
            },
            before: Rc::new(departure(position, ply)),
            started: now,
        });
        // The engine's judgement of the position before this move stays on view until
        // it searches again, unless the move ended the game.
        if self.session.as_deref().is_some_and(|game| !game.is_playing()) {
            self.search = None;
            self.search_side = None;
        }
        self.sounds.play(if taken != 0 { Sound::Capture } else { Sound::Move });
        true
    }

    /// Replaces the game on the board with a changed copy, so that the views see it as
    /// new. Returns whether there was a game to change.
    fn change(&mut self, change: impl FnOnce(&mut Session)) -> bool {
        let Some(shared) = &self.session else {
            return false;
        };
        let mut game: Session = (**shared).clone();
        change(&mut game);
        self.session = Some(Shared::new(game));
        true
    }

    /// Takes back the person's last move together with the engine's reply. In AI vs AI
    /// it takes back two moves and pauses.
    pub(super) fn undo(&mut self, ctx: &Context<Self>, now: f64) -> bool {
        let can = self.session.as_deref().is_some_and(|game| game.can_undo());
        if !can {
            return false;
        }
        // Whatever the engine is still working on belongs to a position that is about to
        // be gone: no request is active, so its answer will be dropped when it comes.
        self.drop_engine_work(ctx);
        self.waiting = None;
        self.change(|game| {
            game.undo();
        });
        self.selected = None;
        self.animation = None;
        self.search = None;
        self.announced = false;
        self.not_before = now + PACE_MS;
        true
    }

    /// Pauses or resumes an AI-vs-AI game.
    pub(super) fn pause(&mut self, now: f64) -> bool {
        if self.setup.mode != Mode::AiVsAi {
            return false;
        }
        let changed = self.change(|game| game.paused = !game.paused);
        self.not_before = now + PACE_MS;
        changed
    }

    /// Escape closes a sheet, or leaves the board.
    pub(super) fn escape(&mut self, ctx: &Context<Self>) -> bool {
        match (self.sheet.take(), self.screen) {
            (Some(_), _) => true,
            (None, Screen::Game) => {
                self.leave_game(ctx);
                true
            }
            (None, Screen::Menu) => false,
        }
    }

    /// The move on the board has landed. Returns true, because the board shows the
    /// move from now on whether or not another one starts at once.
    pub(super) fn landed(&mut self, now: f64) -> bool {
        self.animation = None;
        // Another move may be waiting to start where this one ended.
        if let Some(answer) = self.waiting.take() {
            self.play_answer(answer, now);
        } else {
            self.announce();
        }
        true
    }

    /// Plays the sound of a result, once.
    fn announce(&mut self) {
        let Some(outcome) = self.session.as_deref().and_then(|game| game.outcome()) else {
            return;
        };
        if self.announced {
            return;
        }
        self.announced = true;
        let setup = self.setup;
        let sound = match (setup.mode, outcome.winner) {
            (Mode::HumanVsAi, Some(side)) if side == setup.human => Sound::Win,
            (Mode::HumanVsAi, Some(_)) => Sound::Lose,
            _ => Sound::Draw,
        };
        self.sounds.play(sound);
    }

    /// Asks the page for the bytes of the Arena component, for the download.
    pub(super) fn ask_arena(&mut self, ctx: &Context<Self>) {
        if matches!(self.arena, Arena::Loading | Arena::Ready { .. }) {
            return;
        }
        self.arena = Arena::Loading;
        let loaded = ctx.link().callback(Msg::ArenaBytes);
        let failed = ctx.link().callback(Msg::ArenaFailed);
        self.bridge.arena_bytes(
            move |bytes| loaded.emit(bytes),
            move |message| failed.emit(message),
        );
    }

    /// Saves the Arena component under its release name.
    pub(super) fn download_arena(&mut self) -> bool {
        let Arena::Ready { bytes, .. } = &self.arena else {
            return false;
        };
        self.bridge.save(bytes, &jungle_identity::release_filename());
        false
    }

    /// Asks the page to put the component's SHA-256 on the clipboard. The button says
    /// "Copied" only once the page says it is there.
    pub(super) fn copy_sha(&mut self, ctx: &Context<Self>) {
        let Arena::Ready { sha256, .. } = &self.arena else {
            return;
        };
        let report = ctx.link().callback(Msg::Copied);
        self.bridge.copy(sha256, move |copied| report.emit(copied));
    }
}

/// The piece the person selects by pointing at a square: their own piece there, or
/// none. Pointing at any other square puts the selected piece down.
fn pick(square: u8, code: u8, game: &Session) -> Option<u8> {
    game.is_human_piece(code).then_some(square)
}

/// The board as it is shown while `ply` is in flight: the position before the move,
/// with the mover gone from where it stood, as it is the piece in flight, and the piece
/// taken gone from where it waits, as it is the piece that fades away. Every other
/// square is as it was.
fn departure(mut position: [u8; 63], ply: Ply) -> [u8; 63] {
    position[usize::from(ply.src)] = 0;
    position[usize::from(ply.dst)] = 0;
    position
}

#[cfg(test)]
mod tests {
    use super::*;
    use jungle_core::Tables;

    #[test]
    fn while_a_move_is_in_flight_the_board_shows_neither_of_its_squares_occupied() {
        let tables = Tables::default();
        let game = jungle_core::Match::opening(jungle_core::RED, &tables);
        let position = game.position.grid;
        // The red elephant on 42, and the empty land in front of it.
        assert_eq!((position[42], position[35]), (16, 0));
        let shown = departure(position, Ply::new(42, 35));
        assert_eq!((shown[42], shown[35]), (0, 0));
        let elsewhere = |board: [u8; 63]| {
            board
                .iter()
                .enumerate()
                .filter(|&(square, _)| square != 42 && square != 35)
                .map(|(_, &code)| code)
                .collect::<Vec<_>>()
        };
        assert_eq!(elsewhere(shown), elsewhere(position), "every other square as it was");
        assert_eq!(game.position.grid, position, "the game itself is not touched");

        // A capture leaves the square taken empty too, for the piece that fades there.
        let mut crowded = position;
        crowded[35] = 2;
        assert_eq!(departure(crowded, Ply::new(42, 35)), shown);
    }
}
