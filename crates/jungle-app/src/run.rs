//! Which engine answers the shell, and what is known about it.
//!
//! The shell wants its engine in a worker, where a search never blocks the page. It
//! starts one and waits for it to say it is up. If no worker can be started where the
//! page runs, the engine moves to the page's own thread and the page says why.
//!
//! A worker that is lost later, after it had come up, costs a move and not the page:
//! the position it was lost on is not asked of an engine again (the first legal move is
//! played there), and a fresh worker is started. Nothing can catch a panic on the target
//! the engine ships for, so this is what stands between an engine that dies on a
//! position and a page that dies with it.
//!
//! The requests the shell has made belong to the engine they were made to. A worker
//! reads its next message only once it has finished the search it is on, so a request
//! nobody waits for any more would cost the next move most of its time. Dropping such a
//! request therefore replaces the worker with a fresh one, and an engine that goes away
//! takes its request with it.
use crate::engine::{AWAY_MS, Backend, Requests, STALL_MS, START_WAIT_MS, think};
use crate::local::LocalEngine;
use crate::worker::{EngineEvent, Link, Spawner};
use jungle_entry::protocol::ToWorker;
use jungle_entry::Snapshot;

/// Which engine is in place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// A worker is starting and has not said it is up.
    Starting,
    Worker,
    /// The page's own thread.
    MainThread,
}

/// The engine itself. The engine on the main thread holds a transposition table and
/// the like, so it is kept apart from this small enum.
enum EngineBox {
    Starting,
    Worker(Box<dyn Link>),
    Local(Box<LocalEngine>),
}

/// A position the engine was lost on, and so is not asked about again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    /// The position, whatever revision the wire gives it.
    position: Snapshot,
    /// What the page says where it is met again.
    pub reason: String,
}
impl Refusal {
    /// Whether the refusal is about the position `state` shows.
    fn is_about(&self, state: &Snapshot) -> bool {
        self.position == without_revision(state)
    }
}

/// The position a snapshot shows, with its revision set aside: two snapshots of the
/// same position at different revisions compare equal.
fn without_revision(state: &Snapshot) -> Snapshot {
    let mut position = state.clone();
    position.rev = 0;
    position
}

/// The engine that answers the shell, whichever it is, and what is known about it.
pub struct EngineRun {
    engine: EngineBox,
    /// The requests the shell has made.
    pub requests: Requests,
    /// True once the engine can take a request.
    ready: bool,
    /// The position of the request in flight, kept in case the engine is lost on it.
    asked: Option<Snapshot>,
    /// The last position the engine was lost on, if any.
    refused: Option<Refusal>,
    /// Why the engine is not in a worker, for the page to say.
    error: Option<String>,
    /// When the shell stops waiting for the worker to come up.
    give_up_at: Option<f64>,
    /// When the last frame came, to tell a page set aside from an engine gone quiet.
    last_step: Option<f64>,
}

impl EngineRun {
    /// A shell whose engine worker is about to be started. It is waited for until
    /// [`START_WAIT_MS`] after `now`.
    pub fn new(now: f64) -> Self {
        Self {
            engine: EngineBox::Starting,
            requests: Requests::new(),
            ready: false,
            asked: None,
            refused: None,
            error: None,
            give_up_at: Some(now + START_WAIT_MS),
            last_step: None,
        }
    }

    pub fn phase(&self) -> Phase {
        match &self.engine {
            EngineBox::Starting => Phase::Starting,
            // A worker that has not said it is up is still starting.
            EngineBox::Worker(_) if !self.ready => Phase::Starting,
            EngineBox::Worker(_) => Phase::Worker,
            EngineBox::Local(_) => Phase::MainThread,
        }
    }

    /// Which kind of engine answers, once one does.
    pub fn backend(&self) -> Option<Backend> {
        match self.phase() {
            Phase::Starting => None,
            Phase::Worker => Some(Backend::Worker),
            Phase::MainThread => Some(Backend::MainThread),
        }
    }

    /// True once the engine can take a request.
    pub fn is_ready(&self) -> bool {
        self.ready
    }

    /// Why the engine is not in a worker, once the page should say.
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// True while an answer to a request is awaited.
    pub fn is_thinking(&self) -> bool {
        self.requests.active().is_some()
    }

    /// What the page should say in place of asking the engine about `state`, if the
    /// engine was lost on that position before.
    pub fn refusal(&self, state: &Snapshot) -> Option<&str> {
        self.refused
            .as_ref()
            .filter(|refusal| refusal.is_about(state))
            .map(|refusal| refusal.reason.as_str())
    }

    /// Starts the engine worker and waits for it to say it is up. A worker that was
    /// there is ended first. Returns true when another engine is in place than the one
    /// before, which is so unless the main thread was already answering.
    pub fn start(&mut self, spawn: Spawner<'_>, now: f64) -> bool {
        self.engine = EngineBox::Starting;
        self.ready = false;
        self.give_up_at = Some(now + START_WAIT_MS);
        match spawn() {
            Ok(link) => {
                self.engine = EngineBox::Worker(link);
                true
            }
            Err(error) => self.use_main_thread(format!(
                "This page does not let the game start its engine worker ({error}). The engine runs on the main thread instead."
            )),
        }
    }

    /// Answers requests on the page's own thread from now on, and says why. Whatever
    /// was asked of the engine before is dropped. Returns true when the engine in place
    /// is not the kind that was there.
    pub fn use_main_thread(&mut self, reason: String) -> bool {
        let changed = self.phase() != Phase::MainThread;
        self.engine = EngineBox::Local(Box::default());
        self.ready = true;
        self.error = Some(reason);
        self.give_up_at = None;
        self.requests.cancel();
        self.asked = None;
        changed
    }

    /// The engine in a worker is gone: it stopped, or it stayed silent past its whole
    /// budget. The position it was working on is never asked of an engine again, and a
    /// fresh worker is started. Should none start, the engine runs on the page's own
    /// thread, where that position is not asked of it either. Returns true when another
    /// engine is in place than the one before.
    pub fn worker_lost(&mut self, message: &str, spawn: Spawner<'_>, now: f64) -> bool {
        if self.requests.cancel().is_some()
            && let Some(position) = self.asked.take()
        {
            self.refused = Some(Refusal {
                position,
                reason: format!(
                    "The engine was lost on this position ({message}). The first legal move is played here."
                ),
            });
        }
        self.start(spawn, now)
    }

    /// Once per frame. Time since the last frame that is long enough to be the page
    /// having been set aside is carried over. Stops waiting for a worker that does not
    /// come up. Gives up for lost a worker that has said nothing for longer than its
    /// whole budget and a grace period. Lets the engine on the main thread work for one
    /// slice, reporting what it reports through `events`. `now` is the page's clock and
    /// `clock` the one the search is limited by. Returns true when the engine in place
    /// is not the kind that was there.
    pub fn step(
        &mut self,
        now: f64,
        clock: &mut dyn FnMut() -> f64,
        events: &mut dyn FnMut(EngineEvent),
        spawn: Spawner<'_>,
    ) -> bool {
        if let Some(last) = self.last_step {
            let away = now - last;
            if away > AWAY_MS {
                self.requests.set_aside(away);
            }
        }
        self.last_step = Some(now);
        if self.phase() == Phase::Starting && self.give_up_at.is_some_and(|at| now >= at) {
            return self.use_main_thread(
                "The engine worker did not start in time. The engine runs on the main thread instead."
                    .to_owned(),
            );
        }
        let silent = self
            .requests
            .active()
            .filter(|_| self.phase() == Phase::Worker)
            .is_some_and(|active| now - active.heard_at > think(active.level).millis + STALL_MS);
        if silent {
            return self.worker_lost("The engine worker stopped answering", spawn, now);
        }
        if let EngineBox::Local(engine) = &mut self.engine {
            engine.step(now, clock, events);
        }
        false
    }

    /// The engine reported something about itself or about the request in flight.
    /// Returns true when another engine is in place than the one before.
    pub fn hear(&mut self, event: &EngineEvent, spawn: Spawner<'_>, now: f64) -> bool {
        match event {
            EngineEvent::Ready { .. } => {
                // Only a worker that is being waited for can say it is up.
                if matches!(self.engine, EngineBox::Worker(_)) {
                    self.ready = true;
                    self.give_up_at = None;
                }
                false
            }
            EngineEvent::Progress { id, .. } => {
                self.requests.heard(*id, now);
                false
            }
            EngineEvent::Reply { .. } => false,
            EngineEvent::Failed(message) => match self.phase() {
                // A worker that never came up is not started again.
                Phase::Starting => self.use_main_thread(format!(
                    "The engine worker did not start ({message}). The engine runs on the main thread instead."
                )),
                Phase::Worker => self.worker_lost(message, spawn, now),
                Phase::MainThread => {
                    self.error = Some(message.clone());
                    false
                }
            },
        }
    }

    /// Forgets the request in flight, if any: its answer is ignored when it comes. A
    /// worker that is busy with it is replaced by a fresh one. Returns true when another
    /// engine is in place than the one before.
    pub fn drop_request(&mut self, spawn: Spawner<'_>, now: f64) -> bool {
        if self.requests.cancel().is_none() {
            return false;
        }
        self.asked = None;
        match self.phase() {
            Phase::Starting => false,
            Phase::Worker => self.start(spawn, now),
            Phase::MainThread => {
                if let EngineBox::Local(engine) = &mut self.engine {
                    engine.cancel();
                }
                false
            }
        }
    }

    /// Hands a ready engine the request for the move in flight. A worker gets it by
    /// message; on the main thread the search starts at once, with what is left of its
    /// time at `now`. The position is kept, in case the engine is lost on it.
    pub fn ask(&mut self, request: &ToWorker, now: f64) -> Result<(), String> {
        let sent = match &mut self.engine {
            EngineBox::Worker(link) => link.send(request),
            EngineBox::Local(engine) => {
                engine.start(request, now);
                Ok(())
            }
            // Only a ready engine is asked. Should it happen all the same, the error
            // has the worker given up for lost, and the game goes on.
            EngineBox::Starting => Err("it is not up".to_owned()),
        };
        if sent.is_ok() {
            self.asked = Some(without_revision(request.position().0));
        }
        sent
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jungle_core::referee::Ply;
    use jungle_core::{Match, Tables};
    use jungle_entry::protocol::FromWorker;
    use jungle_entry::{Level, Snapshot};
    use jungle_render::Side;
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;
    use std::time::Instant;

    /// A worker a test made up: it notes what it is asked, takes messages while the
    /// page lets it, and counts itself out when it is ended.
    struct Fake {
        asked: Rc<RefCell<Vec<u64>>>,
        alive: Rc<Cell<usize>>,
        deaf: Rc<Cell<bool>>,
    }
    impl Link for Fake {
        fn send(&self, request: &ToWorker) -> Result<(), String> {
            if self.deaf.get() {
                return Err("the worker is gone".to_owned());
            }
            self.asked.borrow_mut().push(request.id());
            Ok(())
        }
    }
    impl Drop for Fake {
        fn drop(&mut self) {
            self.alive.set(self.alive.get() - 1);
        }
    }

    /// The page a test runs in: it starts workers, or refuses to.
    struct Page {
        starts: Cell<usize>,
        alive: Rc<Cell<usize>>,
        /// Whether the page lets a worker be started at all.
        lets: Cell<bool>,
        /// Whether the workers of this page take the messages they are given.
        deaf: Rc<Cell<bool>>,
        /// What each worker the page started was asked, oldest first.
        asked: RefCell<Vec<Rc<RefCell<Vec<u64>>>>>,
    }
    impl Page {
        fn new() -> Rc<Self> {
            Rc::new(Self {
                starts: Cell::new(0),
                alive: Rc::new(Cell::new(0)),
                lets: Cell::new(true),
                deaf: Rc::new(Cell::new(false)),
                asked: RefCell::new(Vec::new()),
            })
        }

        /// What the shell calls to start a worker.
        fn spawner(page: Rc<Self>) -> impl FnMut() -> Result<Box<dyn Link>, String> {
            move || {
                page.starts.set(page.starts.get() + 1);
                if !page.lets.get() {
                    return Err("workers are not allowed here".to_owned());
                }
                let asked = Rc::new(RefCell::new(Vec::new()));
                page.asked.borrow_mut().push(asked.clone());
                page.alive.set(page.alive.get() + 1);
                Ok(Box::new(Fake {
                    asked,
                    alive: page.alive.clone(),
                    deaf: page.deaf.clone(),
                }) as Box<dyn Link>)
            }
        }

        /// What the worker number `n` of the page was asked.
        fn asked(&self, n: usize) -> Vec<u64> {
            self.asked.borrow()[n].borrow().clone()
        }
    }

    /// The opening position, `plies` of a fixed legal sequence in.
    fn position(plies: usize) -> Snapshot {
        let tables = Tables::default();
        let mut game = Match::opening(jungle_core::RED, &tables);
        for ply in 0..plies {
            let legal = game.legal(&tables);
            game.commit(legal[(ply * 5 + 3) % legal.len()], &tables)
                .expect("a legal move");
        }
        Snapshot::of(&game)
    }

    fn opening() -> Snapshot {
        position(0)
    }

    /// A request about `state` at `level`, with `remaining_ms` of its time left.
    fn request(id: u64, state: &Snapshot, level: Level, remaining_ms: f64) -> ToWorker {
        let history: Vec<Ply> = state
            .history
            .iter()
            .map(|&(src, dst)| Ply::new(src, dst))
            .collect();
        let game = Match::replay(jungle_core::RED, &history, &Tables::default())
            .expect("the position's own moves");
        let legal = game
            .legal(&Tables::default())
            .into_iter()
            .map(|ply| (ply.src, ply.dst))
            .collect();
        ToWorker::Search {
            id,
            state: state.clone(),
            legal,
            level,
            seed: 0,
            nodes: None,
            remaining_ms: Some(remaining_ms),
            max_depth: None,
        }
    }

    /// What the shell does when it asks for a move: numbers the request, and hands it
    /// to the engine with what is left of Hard's second. Returns the request's number.
    fn ask(run: &mut EngineRun, now: f64, state: &Snapshot) -> Result<u64, String> {
        let active = run.requests.issue(now, Side::Blue, Level::Hard);
        run.ask(
            &request(
                active.id,
                state,
                Level::Hard,
                crate::engine::remaining_ms(&active, now),
            ),
            now,
        )?;
        Ok(active.id)
    }

    /// The engine's reply once it has answered.
    fn reply_of(reported: &[EngineEvent]) -> (u64, Backend) {
        let Some(EngineEvent::Reply {
            id, backend, ..
        }) = reported
            .iter()
            .find(|event| matches!(event, EngineEvent::Reply { .. }))
        else {
            panic!("no reply in {reported:?}");
        };
        (*id, *backend)
    }

    /// Lets the engine on the main thread run, one frame after another, until it
    /// answers. Returns everything it reported.
    fn answered(run: &mut EngineRun, page: &Rc<Page>) -> Vec<EngineEvent> {
        let mut reported = Vec::new();
        let mut now = 0.0;
        loop {
            let started = Instant::now();
            let mut clock = || started.elapsed().as_secs_f64() * 1000.0;
            run.step(
                now,
                &mut clock,
                &mut |event| reported.push(event.clone()),
                &mut Page::spawner(page.clone()),
            );
            if matches!(reported.last(), Some(EngineEvent::Reply { .. })) {
                return reported;
            }
            now += 16.0;
            assert!(now < 5_000.0, "never answered: {reported:?}");
        }
    }

    /// One frame of the page at `now`: no clock, no engine on the main thread to run.
    /// Returns whether the engine in place changed.
    fn frame(run: &mut EngineRun, page: &Rc<Page>, now: f64) -> bool {
        run.step(
            now,
            &mut || 0.0,
            &mut |_| {},
            &mut Page::spawner(page.clone()),
        )
    }

    /// Frames of a page being looked at, half a second apart, up to and including the
    /// last one no later than `until`. Returns the time of the first frame at which the
    /// engine in place changed, if one did.
    fn frames_until(run: &mut EngineRun, page: &Rc<Page>, now: &mut f64, until: f64) -> Option<f64> {
        while *now + 500.0 <= until {
            *now += 500.0;
            if frame(run, page, *now) {
                return Some(*now);
            }
        }
        None
    }

    /// The engine reports something at `now`. Returns whether the engine in place
    /// changed.
    fn hear(run: &mut EngineRun, page: &Rc<Page>, event: &EngineEvent, now: f64) -> bool {
        run.hear(event, &mut Page::spawner(page.clone()), now)
    }

    /// A shell whose worker started and said it is up.
    fn with_worker(page: &Rc<Page>) -> EngineRun {
        let mut run = EngineRun::new(0.0);
        let mut spawn = Page::spawner(page.clone());
        assert!(run.start(&mut spawn, 0.0), "another engine is in place");
        assert_eq!(run.phase(), Phase::Starting, "a worker is starting until it says it is up");
        assert_eq!(run.backend(), None);
        assert!(!run.is_ready());
        assert!(
            !hear(&mut run, page, &EngineEvent::from(FromWorker::ready()), 0.0),
            "a worker that comes up is no new engine"
        );
        assert!(run.is_ready());
        assert_eq!(run.phase(), Phase::Worker);
        run
    }

    #[test]
    fn a_worker_that_comes_up_takes_requests() {
        let page = Page::new();
        let mut run = with_worker(&page);
        assert_eq!(
            (run.phase(), run.backend(), run.error()),
            (Phase::Worker, Some(Backend::Worker), None)
        );
        assert!(!run.is_thinking());
        assert_eq!(run.refusal(&opening()), None, "nothing has gone wrong yet");
        let id = ask(&mut run, 0.0, &opening()).expect("the worker takes the request");
        assert_eq!(page.asked(0), [id]);
        assert!(run.is_thinking(), "an answer is awaited");
        assert_eq!(run.requests.active().map(|active| active.id), Some(id));
    }

    #[test]
    fn a_worker_that_cannot_be_started_leaves_the_engine_on_the_main_thread() {
        let page = Page::new();
        page.lets.set(false);
        let mut run = EngineRun::new(0.0);
        let mut spawn = Page::spawner(page.clone());
        assert!(run.start(&mut spawn, 0.0), "the engine changed");
        assert_eq!(
            (run.phase(), run.backend()),
            (Phase::MainThread, Some(Backend::MainThread))
        );
        assert!(run.is_ready(), "the main thread needs no starting");
        let why = run.error().expect("the page is told why").to_owned();
        assert!(why.contains("workers are not allowed here"), "{why}");
        assert!(why.contains("main thread"), "{why}");
        assert_eq!(page.alive.get(), 0);
        // It answers like any engine.
        let id = ask(&mut run, 0.0, &opening()).expect("the main thread takes the request");
        let reported = answered(&mut run, &page);
        assert_eq!(reply_of(&reported), (id, Backend::MainThread));
        // The reply is the shell's to settle, as any reply is.
        assert!(run.is_thinking());
        assert!(!hear(&mut run, &page, reported.last().expect("the reply"), 900.0));
        assert_eq!(run.requests.settle(id).map(|active| active.id), Some(id));
        assert!(!run.is_thinking());
    }

    #[test]
    fn a_worker_that_does_not_come_up_in_time_is_given_up() {
        let page = Page::new();
        let mut run = EngineRun::new(1_000.0);
        let mut spawn = Page::spawner(page.clone());
        run.start(&mut spawn, 1_000.0);
        assert!(!frame(&mut run, &page, 1_000.0 + START_WAIT_MS - 1.0));
        assert_eq!(run.phase(), Phase::Starting, "still waiting");
        assert!(frame(&mut run, &page, 1_000.0 + START_WAIT_MS));
        assert_eq!(run.phase(), Phase::MainThread);
        assert!(run.is_ready());
        let why = run.error().expect("told why").to_owned();
        assert!(why.contains("did not start in time"), "{why}");
        assert_eq!(page.alive.get(), 0, "the worker that never came up was ended");
        // Waiting is over for good.
        assert!(!frame(&mut run, &page, 99_000.0));
        assert_eq!(run.phase(), Phase::MainThread);
    }

    #[test]
    fn a_worker_that_comes_up_is_waited_for_no_longer() {
        let page = Page::new();
        let mut run = with_worker(&page);
        assert!(!frame(&mut run, &page, 60_000.0));
        assert_eq!(run.phase(), Phase::Worker);
        assert!(run.is_ready());
        assert_eq!(page.alive.get(), 1);
    }

    #[test]
    fn a_ready_that_comes_late_changes_nothing_once_the_main_thread_took_over() {
        let page = Page::new();
        let mut run = EngineRun::new(0.0);
        let mut spawn = Page::spawner(page.clone());
        run.start(&mut spawn, 0.0);
        assert!(frame(&mut run, &page, START_WAIT_MS));
        assert_eq!(run.phase(), Phase::MainThread);
        assert!(!hear(&mut run, &page, &EngineEvent::from(FromWorker::ready()), 10.0));
        assert_eq!(
            (run.phase(), run.backend(), run.is_ready()),
            (Phase::MainThread, Some(Backend::MainThread), true)
        );
    }

    #[test]
    fn a_worker_that_fails_before_it_came_up_is_not_started_again() {
        let page = Page::new();
        let mut run = EngineRun::new(0.0);
        let mut spawn = Page::spawner(page.clone());
        run.start(&mut spawn, 0.0);
        assert!(hear(
            &mut run,
            &page,
            &EngineEvent::Failed("The engine worker stopped: no script".to_owned()),
            5.0
        ));
        assert_eq!(
            run.phase(),
            Phase::MainThread,
            "where no worker came up, one that fails is given up"
        );
        assert_eq!(page.starts.get(), 1);
        assert!(run.error().expect("told why").contains("did not start"));
        assert_eq!(run.refusal(&opening()), None);
    }

    #[test]
    fn a_worker_that_is_lost_after_it_came_up_is_replaced_and_its_position_is_not_asked_again() {
        let page = Page::new();
        let mut run = with_worker(&page);
        let lost_on = position(9);
        let first = ask(&mut run, 0.0, &lost_on).expect("asked");
        assert!(
            hear(
                &mut run,
                &page,
                &EngineEvent::Failed("The engine worker stopped: unreachable".to_owned()),
                400.0
            ),
            "another worker is in place"
        );
        assert_eq!(page.starts.get(), 2, "a fresh worker is started");
        assert_eq!(
            page.alive.get(),
            1,
            "the lost one was ended and one fresh one is in its place"
        );
        assert_eq!(run.phase(), Phase::Starting, "until the fresh one says it is up");
        assert!(!run.is_ready());
        assert!(!run.is_thinking(), "the request went with the worker");
        assert_eq!(page.asked(0), [first]);
        let why = run.refusal(&lost_on).expect("the position is refused").to_owned();
        assert!(
            why.contains("unreachable") && why.contains("first legal move"),
            "{why}"
        );
        assert_eq!(run.refusal(&position(10)), None, "another position is not");
        assert_eq!(run.error(), None, "the engine is still meant to be in a worker");
        // The fresh worker comes up and is asked for the next position as usual.
        hear(&mut run, &page, &EngineEvent::from(FromWorker::ready()), 600.0);
        assert_eq!((run.phase(), run.is_ready()), (Phase::Worker, true));
        let second = ask(&mut run, 700.0, &position(10)).expect("asked");
        assert!(second > first);
        assert_eq!(page.asked(1), [second], "the fresh worker");
    }

    #[test]
    fn a_position_the_engine_was_lost_on_is_refused_whatever_revision_it_comes_at() {
        let page = Page::new();
        let mut run = with_worker(&page);
        let mut state = position(9);
        state.rev = 12;
        ask(&mut run, 0.0, &state).expect("asked");
        hear(&mut run, &page, &EngineEvent::Failed("stopped".to_owned()), 1.0);
        let mut later = state.clone();
        later.rev = 900;
        assert!(
            run.refusal(&later).is_some(),
            "the same position at another revision"
        );
        // The same pieces are not the same position: another past is another request.
        let mut elsewhere = state.clone();
        elsewhere.history.clear();
        assert_eq!(run.refusal(&elsewhere), None);
        // A later loss on another position is the one remembered.
        hear(&mut run, &page, &EngineEvent::from(FromWorker::ready()), 2.0);
        let other = position(10);
        ask(&mut run, 3.0, &other).expect("asked");
        hear(&mut run, &page, &EngineEvent::Failed("stopped again".to_owned()), 4.0);
        assert_eq!(run.refusal(&later), None);
        assert!(run
            .refusal(&other)
            .is_some_and(|why| why.contains("stopped again")));
    }

    #[test]
    fn when_no_replacement_worker_can_be_started_the_main_thread_takes_over() {
        let page = Page::new();
        let mut run = with_worker(&page);
        let lost_on = position(9);
        ask(&mut run, 0.0, &lost_on).expect("asked");
        page.lets.set(false);
        assert!(hear(&mut run, &page, &EngineEvent::Failed("stopped".to_owned()), 1.0));
        assert_eq!((run.phase(), run.is_ready()), (Phase::MainThread, true));
        let why = run.error().expect("told why").to_owned();
        assert!(why.contains("main thread"), "{why}");
        // The position is still refused, so no engine ever plays it.
        assert!(run.refusal(&lost_on).is_some());
        // Another position the main thread answers.
        let id = ask(&mut run, 2.0, &position(10)).expect("asked");
        assert_eq!(
            reply_of(&answered(&mut run, &page)),
            (id, Backend::MainThread)
        );
    }

    #[test]
    fn a_loss_with_no_request_in_flight_replaces_the_worker_and_refuses_nothing() {
        let page = Page::new();
        let mut run = with_worker(&page);
        assert!(hear(
            &mut run,
            &page,
            &EngineEvent::Failed("stopped while idle".to_owned()),
            1.0
        ));
        assert_eq!(page.starts.get(), 2);
        assert_eq!((run.phase(), run.refusal(&opening())), (Phase::Starting, None));
    }

    #[test]
    fn a_worker_that_stays_silent_is_given_up_for_lost_after_its_whole_budget() {
        let page = Page::new();
        let mut run = with_worker(&page);
        ask(&mut run, 0.0, &opening()).expect("asked");
        let limit = think(Level::Hard).millis + STALL_MS;
        let mut now = 0.0;
        // Up to the limit the worker is waited for…
        assert_eq!(frames_until(&mut run, &page, &mut now, limit), None);
        assert!(run.is_thinking());
        assert_eq!(page.starts.get(), 1);
        // …and at the first frame past it, it is given up for lost and started again.
        assert_eq!(frames_until(&mut run, &page, &mut now, limit + 1_000.0), Some(now));
        assert!(now > limit);
        assert_eq!(page.starts.get(), 2);
        assert!(!run.is_thinking());
        let why = run.refusal(&opening()).expect("the position is refused").to_owned();
        assert!(why.contains("stopped answering"), "{why}");
    }

    #[test]
    fn the_wait_for_a_silent_worker_is_its_level_s_whole_budget_and_a_grace_period() {
        for (level, budget) in [(Level::Easy, 250.0), (Level::Medium, 600.0), (Level::Hard, 1000.0)] {
            let page = Page::new();
            let mut run = with_worker(&page);
            let active = run.requests.issue(0.0, Side::Blue, level);
            run.ask(&request(active.id, &opening(), level, 500.0), 0.0)
                .expect("asked");
            let limit = budget + STALL_MS;
            let mut now = 0.0;
            // The last frame within the limit…
            assert_eq!(frames_until(&mut run, &page, &mut now, limit), None, "{level:?}");
            assert_eq!(page.starts.get(), 1, "{level:?}");
            // …and the first frame past it.
            let past = (limit / 500.0).floor() * 500.0 + 500.0;
            assert_eq!(frames_until(&mut run, &page, &mut now, past), Some(past), "{level:?}");
        }
    }

    #[test]
    fn a_report_of_progress_is_a_sign_of_life() {
        let page = Page::new();
        let mut run = with_worker(&page);
        let id = ask(&mut run, 0.0, &opening()).expect("asked");
        let limit = think(Level::Hard).millis + STALL_MS;
        let mut now = 0.0;
        frames_until(&mut run, &page, &mut now, limit - 500.0);
        let reported = now;
        // A report of this request is heard…
        assert!(!hear(
            &mut run,
            &page,
            &EngineEvent::Progress {
                id,
                depth: 3,
                score: 1.0,
                nodes: 500
            },
            reported
        ));
        assert_eq!(
            run.requests.active().map(|active| active.heard_at),
            Some(reported)
        );
        // …and the worker is waited a whole limit from it.
        assert_eq!(frames_until(&mut run, &page, &mut now, reported + limit), None);
        assert_eq!(page.starts.get(), 1);
        assert_eq!(
            frames_until(&mut run, &page, &mut now, reported + limit + 1_000.0),
            Some(now)
        );
    }

    #[test]
    fn time_a_page_was_set_aside_for_is_not_held_against_the_worker() {
        let page = Page::new();
        let mut run = with_worker(&page);
        ask(&mut run, 0.0, &opening()).expect("asked");
        assert!(!frame(&mut run, &page, 0.0));
        // The tab goes to the background for ten minutes: the frame after it comes
        // back is ten minutes late.
        assert!(
            !frame(&mut run, &page, 600_000.0),
            "the worker is not given up for lost on the page's return"
        );
        assert_eq!(page.starts.get(), 1);
        assert!(run.is_thinking());
        let active = run.requests.active().expect("still in flight");
        assert_eq!(
            600_000.0 - active.heard_at,
            0.0,
            "the silence starts again from the page's return"
        );
        // From there the worker is held to the limit as usual.
        let mut now = 600_000.0;
        let limit = think(Level::Hard).millis + STALL_MS;
        let within = now + limit;
        assert_eq!(frames_until(&mut run, &page, &mut now, within), None);
        let past = now + limit + 1_000.0;
        assert_eq!(frames_until(&mut run, &page, &mut now, past), Some(now));
    }

    #[test]
    fn a_worker_that_takes_no_messages_is_given_up_for_lost() {
        let page = Page::new();
        let mut run = with_worker(&page);
        page.deaf.set(true);
        let error = ask(&mut run, 0.0, &opening()).expect_err("the worker takes no messages");
        assert_eq!(error, "the worker is gone");
        assert_eq!(run.refusal(&opening()), None, "it was not asked anything it took");
        // What the shell does with that: the worker is given up for lost.
        assert!(run.worker_lost(
            &format!("The engine worker could not be reached ({error})"),
            &mut Page::spawner(page.clone()),
            1.0
        ));
        assert_eq!(page.starts.get(), 2);
        assert_eq!((run.phase(), run.is_thinking()), (Phase::Starting, false));
    }

    #[test]
    fn a_failure_on_the_main_thread_is_reported_and_changes_no_engine() {
        let page = Page::new();
        page.lets.set(false);
        let mut run = EngineRun::new(0.0);
        let mut spawn = Page::spawner(page.clone());
        run.start(&mut spawn, 0.0);
        assert!(!hear(
            &mut run,
            &page,
            &EngineEvent::Failed("nothing else to say".to_owned()),
            1.0
        ));
        assert_eq!(
            (run.phase(), run.error()),
            (Phase::MainThread, Some("nothing else to say"))
        );
    }

    #[test]
    fn dropping_a_request_on_a_busy_worker_replaces_the_worker() {
        let page = Page::new();
        let mut run = with_worker(&page);
        let first = ask(&mut run, 0.0, &opening()).expect("asked");
        assert!(
            run.drop_request(&mut Page::spawner(page.clone()), 16.0),
            "another worker is in place"
        );
        assert_eq!(page.starts.get(), 2);
        assert_eq!(
            page.alive.get(),
            1,
            "the busy worker was ended and one fresh one is in its place"
        );
        assert_eq!(run.phase(), Phase::Starting);
        assert!(!run.is_ready(), "the fresh worker has not said it is up");
        assert!(!run.is_thinking());
        // A position is refused only where the engine was lost, not where the request
        // was dropped.
        assert_eq!(run.refusal(&opening()), None);
        // The fresh worker says it is up and takes the next request, under a new number.
        hear(&mut run, &page, &EngineEvent::from(FromWorker::ready()), 100.0);
        let second = ask(&mut run, 200.0, &position(10)).expect("asked");
        assert!(second > first);
        assert_eq!(page.asked(0), [first], "the worker that was ended");
        assert_eq!(page.asked(1), [second], "the fresh worker");
        // A replacement that cannot be made leaves the engine on the main thread,
        // which answers the next request.
        page.lets.set(false);
        ask(&mut run, 300.0, &position(20)).expect("asked");
        assert!(run.drop_request(&mut Page::spawner(page.clone()), 310.0));
        assert_eq!((run.phase(), run.is_ready(), run.is_thinking()), (Phase::MainThread, true, false));
        let fourth = ask(&mut run, 400.0, &position(30)).expect("asked");
        assert_eq!(reply_of(&answered(&mut run, &page)), (fourth, Backend::MainThread));
    }

    #[test]
    fn dropping_a_request_when_none_is_in_flight_changes_no_engine() {
        let page = Page::new();
        let mut run = with_worker(&page);
        assert!(!run.drop_request(&mut Page::spawner(page.clone()), 0.0));
        assert_eq!((page.starts.get(), run.phase(), run.is_ready()), (1, Phase::Worker, true));
        // Nor while a worker is still starting, when no request can be in flight.
        let mut run = EngineRun::new(0.0);
        run.start(&mut Page::spawner(page.clone()), 0.0);
        assert!(!run.drop_request(&mut Page::spawner(page.clone()), 0.0));
        assert_eq!(page.starts.get(), 2);
    }

    #[test]
    fn dropping_a_request_on_the_main_thread_only_drops_it() {
        let page = Page::new();
        page.lets.set(false);
        let mut run = EngineRun::new(0.0);
        run.start(&mut Page::spawner(page.clone()), 0.0);
        ask(&mut run, 0.0, &opening()).expect("asked");
        assert!(run.is_thinking());
        assert!(!run.drop_request(&mut Page::spawner(page.clone()), 5.0), "the engine is the same");
        assert!(run.is_ready());
        assert!(!run.is_thinking());
        // However many frames pass, nothing is reported for the dropped request.
        let started = Instant::now();
        let mut clock = || started.elapsed().as_secs_f64() * 1000.0;
        let mut reported = Vec::new();
        for now in [16.0, 32.0, 1_100.0] {
            run.step(now, &mut clock, &mut |event| reported.push(event), &mut Page::spawner(page.clone()));
        }
        assert!(reported.is_empty(), "{reported:?}");
    }

    #[test]
    fn progress_and_replies_are_news_of_a_request_and_not_of_the_engine() {
        let page = Page::new();
        let mut run = with_worker(&page);
        let id = ask(&mut run, 0.0, &opening()).expect("asked");
        assert!(!hear(
            &mut run,
            &page,
            &EngineEvent::Progress {
                id,
                depth: 3,
                score: 12.0,
                nodes: 900
            },
            10.0
        ));
        assert_eq!(
            (run.phase(), run.is_ready(), run.is_thinking()),
            (Phase::Worker, true, true)
        );
        assert_eq!(run.requests.active().map(|active| active.heard_at), Some(10.0));
        let reply = EngineEvent::Reply {
            id,
            index: 0,
            depth: 9,
            score: 20.0,
            nodes: 90_000,
            elapsed_ms: 900.0,
            proven: None,
            backend: Backend::Worker,
        };
        assert!(!hear(&mut run, &page, &reply, 900.0));
        assert_eq!(run.phase(), Phase::Worker);
        // The request is the shell's to settle, and in flight until it does.
        assert!(run.is_thinking());
        assert_eq!(run.requests.settle(id).map(|active| active.id), Some(id));
        assert!(!run.drop_request(&mut Page::spawner(page.clone()), 0.0));
    }
}
