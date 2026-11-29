//! The game as one component: its state, what it does when something happens, and how
//! it hands its state to the views.
//!
//! The logic sits in three parts: [`play`] changes the game on the board, [`drive`]
//! asks the engine for moves and takes its answers, and [`show`] builds the views.
//! Which engine answers, a worker or the page's own thread, is [`EngineRun`]'s to know.
mod drive;
mod play;
mod show;

use crate::art::Art;
use crate::audio::{Sound, Sounds};
use crate::board::Flight;
use crate::bridge::Bridge;
use crate::engine::{self, ProgressPace, PROGRESS_EVERY_MS};
use crate::geometry::Step;
use crate::run::{EngineRun, Phase};
use crate::session::{Mode, Session, Setup};
use crate::shared::Shared;
use crate::state::*;
use crate::worker::{EngineClient, Link};
use gloo::{
    events::EventListener,
    render::{request_animation_frame, AnimationFrame},
    timers::callback::Timeout,
};
use jungle_core::Ply;
use jungle_entry::Metadata;
use jungle_render::Side;
use std::rc::Rc;
use wasm_bindgen::JsCast;
use web_sys::{Element, KeyboardEvent};
use yew::prelude::*;

pub struct App {
    bridge: Bridge,
    screen: Screen,
    setup: Setup,
    /// The game on the board, shared with the views.
    session: Option<Shared<Session>>,
    flipped: bool,
    selected: Option<u8>,
    cursor: Option<u8>,
    /// True while the person is using the keyboard cursor, whose brackets show then.
    keyboard_cursor: bool,
    animation: Option<Animation>,
    /// An engine's answer, waiting for the move on the board to land.
    waiting: Option<Answer>,
    /// When the engine may next be asked for a move.
    not_before: f64,
    engine: EngineRun,
    /// A complaint about an answer of the engine, for the page to say.
    engine_fault: Option<String>,
    search: Option<SearchInfo>,
    /// Paces the redraws of the page for progress reports of the search in flight.
    progress_pace: ProgressPace,
    /// The side whose move the engine was searching for.
    search_side: Option<Side>,
    arena: Arena,
    sha_copied: bool,
    sheet: Option<Sheet>,
    sounds: Sounds,
    art: Shared<Art>,
    metadata: Metadata,
    /// True while the page's loading screen is up.
    loading: bool,
    /// Set once the game is ready; the loading screen goes after the first render.
    pending_ready: bool,
    /// Whether the sound of the result has been played.
    announced: bool,
    frame: Option<AnimationFrame>,
    copied_for: Option<Timeout>,
    /// Kept for as long as the game lives: it is what makes the shortcuts work.
    _keyboard: EventListener,
}

#[derive(Properties, PartialEq)]
pub struct Props {
    pub bridge: Bridge,
}

impl App {
    /// Puts the game inside `root`.
    pub fn start(root: web_sys::Element, bridge: Bridge) {
        yew::Renderer::<App>::with_root_and_props(root, Props { bridge }).render();
    }

    fn schedule(&mut self, ctx: &Context<Self>) {
        let link = ctx.link().clone();
        self.frame = Some(request_animation_frame(move |time| link.send_message(Msg::Tick(time))));
    }

    /// What starts the engine worker for the shell. It goes through the page, which
    /// knows where the worker is, and whatever the worker reports comes back as messages.
    fn worker_starter(bridge: &Bridge, ctx: &Context<Self>) -> Box<dyn FnMut() -> Result<Box<dyn Link>, String>> {
        let bridge = bridge.clone();
        let events = ctx.link().callback(Msg::Engine);
        Box::new(move || {
            let created = {
                let bridge = bridge.clone();
                move || bridge.create_worker()
            };
            EngineClient::spawn(created, events.clone())
                .map(|client| Box::new(client) as Box<dyn Link>)
                .map_err(|error| engine::describe(&error))
        })
    }

    /// Starts the engine worker, or takes the main thread when the page does not let one start.
    fn start_engine(&mut self, ctx: &Context<Self>) {
        let mut start = Self::worker_starter(&self.bridge.clone(), ctx);
        if self.engine.start(&mut start, crate::now()) {
            self.engine_changed();
        }
    }

    /// The engine in place is not the one that was there. Whatever it was asked is gone
    /// with it, and the page is told when the engine left a worker.
    fn engine_changed(&mut self) {
        self.search = None;
        self.search_side = None;
        self.finish_loading();
        if self.screen == Screen::Game && self.engine.phase() == Phase::MainThread {
            self.sounds.play(Sound::Error);
        }
    }

    fn finish_loading(&mut self) {
        if self.loading {
            self.loading = false;
            self.pending_ready = true;
        }
    }
}

impl Component for App {
    type Message = Msg;
    type Properties = Props;

    fn create(ctx: &Context<Self>) -> Self {
        let bridge = ctx.props().bridge.clone();
        bridge.stage("Drawing the board", Some(0.4));
        let art = Shared::new(Art::build());
        bridge.stage("Starting the engine", Some(0.65));
        let link = ctx.link().clone();
        // The listener is passive, as gloo's are by default: it reads the key and
        // cancels nothing. None of the shortcuts has a default worth cancelling.
        let keyboard = EventListener::new(
            &web_sys::window().expect("the game runs in a window"),
            "keydown",
            move |event| {
                let Some(key) = event.dyn_ref::<KeyboardEvent>() else {
                    return;
                };
                if let Some(message) = show::shortcut(key) {
                    link.send_message(message);
                }
            },
        );
        let mut app = Self {
            bridge,
            screen: Screen::Menu,
            setup: Setup::default(),
            session: None,
            flipped: false,
            selected: None,
            cursor: None,
            keyboard_cursor: false,
            animation: None,
            waiting: None,
            not_before: 0.0,
            engine: EngineRun::new(crate::now()),
            engine_fault: None,
            search: None,
            progress_pace: ProgressPace::new(PROGRESS_EVERY_MS),
            search_side: None,
            arena: Arena::Unloaded,
            sha_copied: false,
            sheet: None,
            sounds: Sounds::load(),
            art,
            metadata: jungle_entry::metadata(),
            loading: true,
            pending_ready: false,
            announced: false,
            frame: None,
            copied_for: None,
            _keyboard: keyboard,
        };
        app.start_engine(ctx);
        app.schedule(ctx);
        app
    }

    fn update(&mut self, ctx: &Context<Self>, message: Msg) -> bool {
        match message {
            Msg::Tick(now) => self.tick(ctx, now),
            Msg::Engine(event) => {
                let now = crate::now();
                let mut start = Self::worker_starter(&self.bridge.clone(), ctx);
                self.engine_event(event, now, &mut start)
            }
            // Setting up a game.
            Msg::Mode(mode) => {
                self.setup.mode = mode;
                true
            }
            Msg::Difficulty(level) => {
                self.setup.difficulty = level;
                true
            }
            Msg::HumanSide(side) => {
                self.setup.human = side;
                true
            }
            Msg::FirstMover(side) => {
                self.setup.first = side;
                true
            }
            Msg::Start => {
                self.sounds.unlock();
                self.sounds.play(Sound::Click);
                self.start_game(ctx, crate::now());
                true
            }
            Msg::Mute => {
                self.sounds.unlock();
                self.sounds.toggle();
                true
            }
            Msg::Sheet(sheet) => {
                self.sheet = sheet;
                // The Arena sheet offers the component, so its bytes are wanted now.
                if self.sheet == Some(Sheet::Arena) {
                    self.ask_arena(ctx);
                }
                true
            }
            Msg::DownloadArena => {
                self.sounds.unlock();
                self.download_arena()
            }
            Msg::ArenaBytes(bytes) => {
                self.arena = Arena::ready(bytes);
                true
            }
            Msg::ArenaFailed(message) => {
                self.arena = Arena::Failed(message);
                true
            }
            Msg::CopySha => {
                self.copy_sha(ctx);
                false
            }
            Msg::Copied(copied) => {
                // Where the browser would not copy, the page offered the text to copy
                // by hand: nothing claims it was copied.
                if !copied {
                    return false;
                }
                self.sha_copied = true;
                let link = ctx.link().clone();
                self.copied_for = Some(Timeout::new(COPIED_FOR_MS, move || link.send_message(Msg::CopyExpired)));
                true
            }
            Msg::CopyExpired => {
                self.copied_for = None;
                self.sha_copied = false;
                true
            }
            // Playing.
            Msg::Square(square) => {
                self.sounds.unlock();
                let now = crate::now();
                self.square(square, now)
            }
            Msg::Step(step) => {
                self.sounds.unlock();
                self.step(step)
            }
            Msg::Confirm => {
                self.sounds.unlock();
                self.confirm()
            }
            Msg::Undo => {
                self.sounds.unlock();
                let now = crate::now();
                self.undo(ctx, now)
            }
            Msg::Flip => {
                self.sounds.unlock();
                self.sounds.play(Sound::Click);
                self.flipped = !self.flipped;
                true
            }
            Msg::Pause => {
                self.sounds.unlock();
                self.sounds.play(Sound::Click);
                let now = crate::now();
                self.pause(now)
            }
            Msg::NewGame => {
                self.sounds.unlock();
                self.sounds.play(Sound::Click);
                self.start_game(ctx, crate::now());
                true
            }
            Msg::ToMenu => {
                self.sounds.unlock();
                self.sounds.play(Sound::Click);
                self.leave_game(ctx);
                true
            }
            Msg::Escape => {
                self.sounds.unlock();
                self.escape(ctx)
            }
        }
    }

    fn view(&self, ctx: &Context<Self>) -> Html {
        self.show(ctx)
    }

    fn rendered(&mut self, _ctx: &Context<Self>, _first: bool) {
        // The game itself is on the page now, not the waiting mark, so the page's
        // loading screen can go. The first render often comes before the engine is up
        // and shows nothing but that mark, so this waits for a render of the game.
        if self.pending_ready && !self.loading {
            self.pending_ready = false;
            self.bridge.ready();
        }
    }

    fn destroy(&mut self, _ctx: &Context<Self>) {
        self.frame = None;
        self.copied_for = None;
    }
}
