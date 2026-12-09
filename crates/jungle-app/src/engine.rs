//! How the shell asks the engine for a move, and how it keeps track of what it asked.
//!
//! Each request carries a number of its own. A reply settles the request only when the
//! numbers match, so a reply that arrives after an undo or a new game, for a position
//! that no longer exists, is ignored.
use jungle_entry::Level;
use jungle_render::Side;
use wasm_bindgen::JsValue;

/// How long a level lets the engine think for one move, and how deep it may search.
///
/// This is the documented rule by which the lower levels hold back in the standalone
/// game. Hard uses the whole second the brief gives it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Think {
    pub millis: f64,
    pub max_depth: Option<u8>,
}

/// The time Hard has for one move, as the brief fixes it.
pub const HARD_MILLIS: f64 = 1000.0;
/// The time the shell keeps back from every budget, so that the move reaches the page
/// within the budget and not merely the end of the search.
///
/// Measured on the machine this was built on, some 15 to 35 ms pass around a search: the
/// request and the reply each wait for the page's own work between frames, and the search
/// takes a millisecond or two to notice its deadline. All of that grows on a slower
/// machine, where the search's deadline does not shrink. So twice the measured overhead
/// is kept back, which leaves a move about 125 ms of room for a slower machine, and
/// costs Hard some 7% of its second.
pub const MARGIN_MS: f64 = 140.0;

/// How long the shell waits for the engine worker to come up before it uses the main
/// thread instead.
pub const START_WAIT_MS: f64 = 6_000.0;

/// An error as a sentence: the text of a string, or the message of an `Error` object.
pub fn describe(error: &JsValue) -> String {
    if let Some(text) = error.as_string() {
        return text;
    }
    js_sys::Reflect::get(error, &JsValue::from_str("message"))
        .ok()
        .and_then(|message| message.as_string())
        .filter(|message| !message.is_empty())
        .unwrap_or_else(|| "unknown error".to_owned())
}

/// What a level allows: Easy thinks for a quarter of a second and three plies deep,
/// Medium for six tenths of a second, Hard for its full second.
pub const fn think(level: Level) -> Think {
    match level {
        Level::Easy => Think {
            millis: 250.0,
            max_depth: Some(3),
        },
        Level::Medium => Think {
            millis: 600.0,
            max_depth: None,
        },
        Level::Hard => Think {
            millis: HARD_MILLIS,
            max_depth: None,
        },
    }
}

/// What the margin has to leave, checked where the numbers are: so that a margin which
/// takes too much of Hard's second, or leaves too little room for a slow machine, does
/// not build.
const _: () = {
    assert!(
        HARD_MILLIS - MARGIN_MS >= HARD_MILLIS * 0.8,
        "Hard keeps at least four fifths of its second for the search"
    );
    assert!(
        MARGIN_MS >= 4.0 * 35.0,
        "the allowance is four times what was measured around a search on the machine this was built on"
    );
    assert!(think(Level::Easy).millis - MARGIN_MS > 100.0);
    assert!(think(Level::Medium).millis - MARGIN_MS > 100.0);
    assert!(think(Level::Hard).millis - MARGIN_MS > 100.0);
};

/// Which kind of engine answered: a worker, or the main thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backend {
    Worker,
    MainThread,
}
impl Backend {
    /// The name tests and the page's data attributes use.
    pub fn label(self) -> &'static str {
        match self {
            Backend::Worker => "worker",
            Backend::MainThread => "main-thread",
        }
    }
}

/// How long the shell leaves between one redraw of the page for a progress report and
/// the next. A search reports each iteration it completes, up to twenty times a second,
/// and a status line that changes that often cannot be read; and every change in the
/// page costs the browser a repaint.
pub const PROGRESS_EVERY_MS: f64 = 120.0;

/// Lets the page be redrawn for progress reports at most once in a while. The first
/// report of a search is drawn at once.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProgressPace {
    every_ms: f64,
    /// When the last report was drawn; `None` until one is.
    shown_at: Option<f64>,
}
impl ProgressPace {
    pub fn new(every_ms: f64) -> Self {
        Self {
            every_ms,
            shown_at: None,
        }
    }

    /// A new search has started: its first report is drawn at once.
    pub fn restart(&mut self) {
        self.shown_at = None;
    }

    /// Whether a report that arrives at `now` should be drawn. Says yes, and notes the
    /// time, only for the first report and for one that comes `every_ms` after the last
    /// drawn.
    pub fn admit(&mut self, now: f64) -> bool {
        let due = self.shown_at.is_none_or(|shown_at| now - shown_at >= self.every_ms);
        if due {
            self.shown_at = Some(now);
        }
        due
    }
}

/// How long after the whole budget of its request a worker may say nothing before it
/// is given up for lost, and started again. A search answers within its budget and a
/// few milliseconds; this leaves a slow machine, and a busy one, a wide margin.
pub const STALL_MS: f64 = 4_000.0;
/// A gap between two frames longer than this is the page having been set aside, by a
/// tab put in the background or a machine gone to sleep. It is no engine's delay.
pub const AWAY_MS: f64 = 1_000.0;

/// What those two times have to leave each other, checked where the numbers are: a gap
/// between frames that long is not a page being looked at, even on a busy machine, and
/// it is noticed well before a worker is given up for lost.
const _: () = {
    assert!(AWAY_MS >= 250.0, "no frame of a page that is being looked at is this late");
    assert!(AWAY_MS <= STALL_MS / 2.0, "and it is noticed well before a worker is given up for lost");
};

/// An engine's answer reaching the shell. The page is told of each, so that a test can
/// check how long every move took.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arrival {
    pub level: Level,
    /// When the shell asked for the move, on the page's clock.
    pub requested_at: f64,
    /// When the answer reached the shell, on the same clock.
    pub arrived_at: f64,
    pub backend: Backend,
    /// How deep the search had gone that chose the move.
    pub depth: i32,
}
impl Arrival {
    /// How long the move took from its request to its arrival, in milliseconds.
    pub fn latency_ms(&self) -> f64 {
        self.arrived_at - self.requested_at
    }
}

/// A request in flight.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Active {
    /// Identifies the request; the answer must carry the same number.
    pub id: u64,
    /// The game the request belongs to.
    pub generation: u64,
    /// When the shell asked, on the page's clock.
    pub requested_at: f64,
    /// When the engine last said something about the request: when it was asked, or its
    /// latest report since then.
    pub heard_at: f64,
    pub side: Side,
    pub level: Level,
}

/// The requests the shell has made.
#[derive(Debug, Default)]
pub struct Requests {
    generation: u64,
    next_id: u64,
    active: Option<Active>,
}
impl Requests {
    pub fn new() -> Self {
        Self::default()
    }
    /// Asks for a move for `side`.
    pub fn issue(&mut self, now: f64, side: Side, level: Level) -> Active {
        self.next_id += 1;
        let active = Active {
            id: self.next_id,
            generation: self.generation,
            requested_at: now,
            heard_at: now,
            side,
            level,
        };
        self.active = Some(active);
        active
    }
    /// Notes that the engine said something about the request `id` at `now`. Returns
    /// whether `id` names the request being answered.
    pub fn heard(&mut self, id: u64, now: f64) -> bool {
        let Some(active) = self.active.as_mut().filter(|active| active.id == id) else {
            return false;
        };
        active.heard_at = now;
        true
    }
    /// Carries the request in flight over the `ms` the page was set aside for, which is
    /// not time the engine took: both of its times move forward by as much, so that the
    /// silence and the delay measured from now are what they were at the last frame.
    pub fn set_aside(&mut self, ms: f64) {
        if let Some(active) = self.active.as_mut() {
            active.requested_at += ms;
            active.heard_at += ms;
        }
    }
    /// The request being answered, if any.
    pub fn active(&self) -> Option<Active> {
        self.active
    }
    /// True when `id` names the request being answered.
    pub fn is_active(&self, id: u64) -> bool {
        self.active.is_some_and(|active| active.id == id)
    }
    /// Takes the request `id` answers, if it is the one being answered.
    pub fn settle(&mut self, id: u64) -> Option<Active> {
        self.is_active(id).then(|| self.active.take().expect("active"))
    }
    /// Forgets the request being answered. Its reply, when it comes, is stale.
    pub fn cancel(&mut self) -> Option<Active> {
        self.active.take()
    }
    /// Starts a new game: every request made so far is stale.
    pub fn reset(&mut self) {
        self.generation += 1;
        self.active = None;
    }
}

/// The time left to a request, in milliseconds: its budget less the margin and the
/// time already spent on messaging.
pub fn remaining_ms(active: &Active, now: f64) -> f64 {
    (think(active.level).millis - MARGIN_MS - (now - active.requested_at)).max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use jungle_render::Side::{Blue, Red};

    #[test]
    fn thinking_time_grows_with_the_level_and_hard_takes_one_second() {
        let easy = think(Level::Easy);
        let medium = think(Level::Medium);
        let hard = think(Level::Hard);
        assert_eq!(hard.millis, 1000.0);
        assert_eq!(hard.max_depth, None, "Hard may search as deep as it can");
        assert!(easy.millis < medium.millis && medium.millis < hard.millis);
        assert_eq!(easy.max_depth, Some(3));
        assert_eq!(medium.max_depth, None);
        // Every level leaves room for a reply to travel back.
        for level in [Level::Easy, Level::Medium, Level::Hard] {
            assert!(think(level).millis > MARGIN_MS);
        }
    }

    #[test]
    fn the_engine_gets_what_is_left_of_the_budget_after_the_margin() {
        let mut requests = Requests::new();
        let active = requests.issue(1000.0, Blue, Level::Hard);
        assert_eq!(remaining_ms(&active, 1000.0), 860.0);
        assert_eq!(remaining_ms(&active, 1030.0), 830.0);
        // Time already spent is never given back twice.
        assert_eq!(remaining_ms(&active, 5000.0), 0.0);
        let easy = requests.issue(0.0, Red, Level::Easy);
        assert_eq!(remaining_ms(&easy, 0.0), 110.0);
    }

    #[test]
    fn an_arrival_tells_how_long_its_move_took() {
        let arrival = Arrival {
            level: Level::Hard,
            requested_at: 1_000.0,
            arrived_at: 1_912.5,
            backend: Backend::Worker,
            depth: 11,
        };
        assert_eq!(arrival.latency_ms(), 912.5);
        assert_eq!(arrival.backend.label(), "worker");
        // The same move answered on the page's own thread is told apart.
        let local = Arrival {
            backend: Backend::MainThread,
            ..arrival
        };
        assert_eq!(local.latency_ms(), arrival.latency_ms());
        assert_eq!(local.backend.label(), "main-thread");
    }

    #[test]
    fn every_request_gets_its_own_number() {
        let mut requests = Requests::new();
        assert_eq!(requests.active(), None);
        let first = requests.issue(0.0, Red, Level::Hard);
        let second = requests.issue(10.0, Blue, Level::Hard);
        assert!(second.id > first.id);
        // Asking again replaces the request in flight: there is only ever one.
        assert_eq!(requests.active(), Some(second));
        assert!(!requests.is_active(first.id));
    }

    #[test]
    fn a_reply_settles_only_the_request_it_answers() {
        let mut requests = Requests::new();
        let active = requests.issue(0.0, Red, Level::Hard);
        // A number that was never issued, or belongs to no live request.
        assert_eq!(requests.settle(active.id + 50), None);
        assert_eq!(requests.active(), Some(active), "the request is still in flight");
        let settled = requests.settle(active.id).expect("settles");
        assert_eq!(settled, active);
        assert_eq!(requests.active(), None);
        // The same reply arriving twice settles nothing the second time.
        assert_eq!(requests.settle(active.id), None);
    }

    #[test]
    fn undo_during_thought_makes_the_reply_stale() {
        let mut requests = Requests::new();
        let active = requests.issue(0.0, Blue, Level::Hard);
        let cancelled = requests.cancel().expect("a request was in flight");
        assert_eq!(cancelled, active);
        assert_eq!(requests.active(), None);
        // The engine finishes anyway and answers; the shell must drop it.
        assert!(!requests.is_active(active.id));
        assert_eq!(requests.settle(active.id), None);
        // A new request for the position after the undo gets a new number.
        let next = requests.issue(500.0, Red, Level::Hard);
        assert!(next.id > active.id);
        assert!(requests.is_active(next.id));
    }

    #[test]
    fn progress_is_drawn_at_once_and_then_no_oftener_than_the_pace_allows() {
        let mut pace = ProgressPace::new(120.0);
        // The first report of a search is news at once.
        assert!(pace.admit(1_000.0));
        // The ones close behind it are kept back, so the page is not redrawn for each.
        assert!(!pace.admit(1_001.0));
        assert!(!pace.admit(1_119.9));
        // One that comes a pace later is drawn, and the count starts again from it.
        assert!(pace.admit(1_120.0));
        assert!(!pace.admit(1_200.0));
        assert!(!pace.admit(1_239.9));
        assert!(pace.admit(1_240.0));
        assert!(!pace.admit(1_300.0));
    }

    #[test]
    fn a_new_search_draws_its_first_report_at_once() {
        let mut pace = ProgressPace::new(120.0);
        assert!(pace.admit(0.0));
        assert!(!pace.admit(1.0));
        pace.restart();
        assert!(pace.admit(2.0), "the first report of the next search is not held back");
        assert!(!pace.admit(3.0));
    }

    #[test]
    fn the_pace_leaves_the_page_time_to_be_read() {
        // A whole second of reports, one every ten milliseconds.
        let mut pace = ProgressPace::new(PROGRESS_EVERY_MS);
        let drawn = (0..100).filter(|tick| pace.admit(f64::from(*tick) * 10.0)).count();
        assert_eq!(drawn, 9, "eight or nine redraws a second, not a hundred");
    }

    #[test]
    fn a_request_remembers_when_the_engine_last_spoke_of_it() {
        let mut requests = Requests::new();
        let active = requests.issue(100.0, Blue, Level::Hard);
        assert_eq!(active.heard_at, 100.0, "nothing has been heard since it was asked");
        // A report of another request is not news of this one.
        assert!(!requests.heard(active.id + 1, 150.0));
        assert_eq!(requests.active().map(|active| active.heard_at), Some(100.0));
        assert!(requests.heard(active.id, 150.0));
        assert!(requests.heard(active.id, 160.0));
        let active = requests.active().expect("still in flight");
        assert_eq!((active.heard_at, active.requested_at), (160.0, 100.0));
        let now = 200.0;
        // The page is set aside for a minute between two frames: the silence seen from
        // the next frame, a minute on, is what it was at the last, 40 ms.
        requests.set_aside(60.0);
        let active = requests.active().expect("still in flight");
        assert_eq!((active.heard_at, active.requested_at), (220.0, 160.0));
        let next_frame = now + 60.0;
        assert_eq!(next_frame - active.heard_at, 40.0);
        assert_eq!(next_frame - active.requested_at, 100.0, "nor is the move's delay");
    }

    #[test]
    fn a_worker_is_given_up_for_lost_only_long_after_its_whole_budget() {
        // The time a worker may stay silent, per level.
        let silence = |level| think(level).millis + STALL_MS;
        assert_eq!(silence(Level::Hard), HARD_MILLIS + STALL_MS);
        assert!(silence(Level::Easy) < silence(Level::Medium) && silence(Level::Medium) < silence(Level::Hard));
    }

    #[test]
    fn a_new_game_makes_every_earlier_reply_stale() {
        let mut requests = Requests::new();
        let before = requests.issue(0.0, Blue, Level::Hard);
        requests.reset();
        assert_eq!(requests.active(), None);
        assert_eq!(requests.settle(before.id), None);
        let after = requests.issue(0.0, Red, Level::Hard);
        assert!(after.generation > before.generation);
        assert!(after.id > before.id);
        assert_eq!(requests.settle(after.id), Some(after));
    }
}
