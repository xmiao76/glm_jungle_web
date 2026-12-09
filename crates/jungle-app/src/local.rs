//! The engine on the page's own thread, for pages or browsers that do not allow a
//! worker. The game still plays in full and the page stays usable, because the search is
//! advanced in short slices, one per frame.
//!
//! Each slice is an ordinary time-limited search that keeps the transposition table of
//! the slice before. An iteration cut off at the end of a slice leaves what it already
//! searched in the table, so the next slice resumes there instead of starting over, and
//! a completed depth is never searched again.
use crate::engine::Backend;
use crate::worker::EngineEvent;
use jungle_core::Limits;
use jungle_entry::protocol::ToWorker;
use jungle_entry::{Ask, Competitor, Decision};

/// Search time per slice, in milliseconds. The next frame starts on time.
const SLICE_MS: f64 = 20.0;

/// The request being answered.
struct Job {
    request: ToWorker,
    /// When the move is due, on the page's clock.
    deadline: f64,
    /// How long the slices have taken in all, in milliseconds.
    spent_ms: f64,
    /// Positions visited so far, over every slice.
    nodes: u64,
    /// The deepest iteration completed so far.
    found: Option<Decision>,
    /// Whether a slice has run: the first one starts from an empty table.
    started: bool,
    /// Set once the whole search has run, as a search by nodes does in one slice.
    done: bool,
    /// Set when the position leaves but one move to play: no search can change it, so
    /// the answer is given as soon as the first slice has named it.
    forced: bool,
}
impl Job {
    /// True when nothing more is to be searched and only the answer is left to give.
    fn is_over(&self, now: f64) -> bool {
        if self.done || (!self.request.by_nodes() && now >= self.deadline) {
            return true;
        }
        // More search cannot change the move once a result is proven or the level's
        // depth is reached.
        self.found.as_ref().is_some_and(|found| {
            found.proven.is_some()
                || self
                    .request
                    .limits()
                    .depth
                    .is_some_and(|cap| found.depth >= i32::from(cap))
        })
    }
}

/// The engine on the main thread.
#[derive(Default)]
pub struct LocalEngine {
    entrant: Option<Competitor>,
    job: Option<Job>,
}
impl LocalEngine {
    /// Starts answering a request.
    pub fn start(&mut self, request: &ToWorker, now: f64) {
        self.job = Some(Job {
            request: request.clone(),
            deadline: now + request.limits().time_ms.unwrap_or(0.0),
            spent_ms: 0.0,
            nodes: 0,
            found: None,
            started: false,
            done: false,
            forced: request.position().1.len() <= 1,
        });
    }

    /// Drops the request in progress.
    pub fn cancel(&mut self) {
        self.job = None;
    }

    /// Works on the current request for one slice. Reports a deeper iteration, and the
    /// final reply when there is one, through `events`. `now` is the page's clock and
    /// `clock` the one the search is limited by.
    pub fn step(&mut self, now: f64, clock: &mut dyn FnMut() -> f64, events: &mut dyn FnMut(EngineEvent)) {
        let Some(mut job) = self.job.take() else {
            return;
        };
        if job.is_over(now) {
            self.answer(job, events);
            return;
        }
        // The Arena's search has no clock and is made in one slice. A search by time
        // gets a slice of the time left, on the table the slice before left.
        let by_nodes = job.request.by_nodes();
        // The slice that uses up what is left of the time is the last one whatever it
        // finds: the answer is given with it, and not a frame later, which on a slow
        // frame would be a late move.
        let last = !by_nodes && job.deadline - now <= SLICE_MS;
        let limits = if by_nodes {
            job.request.limits()
        } else {
            Limits {
                time_ms: Some(SLICE_MS.min((job.deadline - now).max(0.0))),
                ..job.request.limits()
            }
        };
        let (state, legal) = job.request.position();
        let entrant = self.entrant.get_or_insert_with(Competitor::default);
        let slice_started = clock();
        // Every iteration the slice completes that is deeper than any before is news.
        // The count an iteration reports covers this slice so far, so the slices before
        // are added to it.
        let (id, searched_before) = (job.request.id(), job.nodes);
        let mut reported = job.found.as_ref().map_or(0, |found| found.depth);
        let decision = entrant.decide(
            Ask {
                state,
                legal,
                limits,
                seed: job.request.seed(),
                keep_table: job.started && !by_nodes,
            },
            clock,
            &mut |found: &Decision| {
                if found.depth > reported {
                    reported = found.depth;
                    events(EngineEvent::Progress {
                        id,
                        depth: found.depth,
                        score: found.score,
                        nodes: searched_before + found.nodes,
                    });
                }
            },
        );
        job.started = true;
        job.done = by_nodes;
        job.nodes += decision.nodes;
        // The clock measures this slice: it is the search's, and starts with the slice.
        job.spent_ms += (clock() - slice_started).max(0.0);
        // The answer is the deepest iteration completed, whichever slice completed it.
        if decision.depth > job.found.as_ref().map_or(0, |found| found.depth) {
            job.found = Some(decision);
        }
        if job.forced || last {
            // Nothing more can come of searching: the answer is given with this slice.
            self.answer(job, events);
            return;
        }
        self.job = Some(job);
    }

    /// Answers the request with the deepest iteration completed.
    fn answer(&mut self, job: Job, events: &mut dyn FnMut(EngineEvent)) {
        let found = job.found.unwrap_or(Decision::UNSEARCHED);
        events(EngineEvent::Reply {
            id: job.request.id(),
            index: found.index,
            depth: found.depth,
            score: found.score,
            nodes: job.nodes,
            elapsed_ms: job.spent_ms,
            proven: found.proven,
            backend: Backend::MainThread,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jungle_core::referee::Match;
    use jungle_core::Tables;
    use jungle_entry::{Level, Settings, Snapshot};
    use jungle_render::{Animal, Piece, Side};
    use std::time::Instant;

    /// One frame of the page, in milliseconds.
    const FRAME_MS: f64 = 16.0;
    const SEED: u32 = 11;

    /// The opening position and its legal moves, as the shell hands them to the engine.
    fn opening() -> (Snapshot, Vec<(u8, u8)>) {
        let tables = Tables::default();
        let game = Match::opening(jungle_core::RED, &tables);
        let legal = game.legal(&tables).into_iter().map(|ply| (ply.src, ply.dst)).collect();
        (Snapshot::of(&game), legal)
    }

    /// A request for the opening position with the given limits.
    fn opening_request(
        id: u64,
        level: Level,
        nodes: Option<u32>,
        remaining_ms: Option<f64>,
        max_depth: Option<u8>,
    ) -> ToWorker {
        let (state, legal) = opening();
        ToWorker::Search {
            id,
            state,
            legal,
            level,
            seed: SEED,
            nodes,
            remaining_ms,
            max_depth,
        }
    }

    /// A clock on the real clock, starting now.
    fn real_clock() -> impl FnMut() -> f64 {
        let started = Instant::now();
        move || started.elapsed().as_secs_f64() * 1000.0
    }

    /// Runs the engine on a request, one slice per frame from time zero, until it
    /// answers. Returns everything it reported and the time of the frame it answered in.
    fn run_to_answer(engine: &mut LocalEngine, request: &ToWorker) -> (Vec<EngineEvent>, f64) {
        engine.start(request, 0.0);
        let mut reported = Vec::new();
        let mut time = 0.0_f64;
        loop {
            let mut clock = real_clock();
            engine.step(time, &mut clock, &mut |event| reported.push(event.clone()));
            if matches!(reported.last(), Some(EngineEvent::Reply { .. })) {
                return (reported, time);
            }
            time += FRAME_MS;
            assert!(time < 5_000.0, "the search never ends: {reported:?}");
        }
    }

    /// The reply among the events, with what it says about the move.
    fn reply(events: &[EngineEvent]) -> (u64, u32, i32, u64, f64) {
        let Some(EngineEvent::Reply {
            id,
            index,
            depth,
            nodes,
            elapsed_ms,
            backend,
            ..
        }) = events.iter().find(|event| matches!(event, EngineEvent::Reply { .. }))
        else {
            panic!("no reply in {events:?}");
        };
        assert_eq!(*backend, Backend::MainThread);
        (*id, *index, *depth, *nodes, *elapsed_ms)
    }

    /// The depths the engine reported as reached, in order.
    fn depths(events: &[EngineEvent]) -> Vec<i32> {
        events
            .iter()
            .filter_map(|event| match event {
                EngineEvent::Progress { depth, .. } => Some(*depth),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_search_by_time_is_advanced_slice_by_slice_until_its_time_is_up() {
        let mut engine = LocalEngine::default();
        let request = opening_request(5, Level::Hard, None, Some(50.0), None);
        let (reported, answered_at) = run_to_answer(&mut engine, &request);
        let (id, index, depth, nodes, elapsed_ms) = reply(&reported);
        assert_eq!(id, 5);
        assert!((index as usize) < request.position().1.len(), "a legal move: {index}");
        assert!(depth >= 4, "depth {depth}");
        // With the slice that uses up the rest of the time: it starts at the first
        // frame within a slice of the deadline and runs to the deadline, so the answer
        // is neither a frame early nor, on a slow frame, a frame late.
        assert!(
            (50.0 - super::SLICE_MS..=50.0).contains(&answered_at),
            "answered at {answered_at} ms"
        );
        assert!(
            (50.0..500.0).contains(&elapsed_ms),
            "{elapsed_ms} ms for a 50 ms budget"
        );
        let reached = depths(&reported);
        assert!(reached.len() >= 3, "only {reached:?} reported");
        assert!(
            reached.windows(2).all(|pair| pair[0] < pair[1]),
            "each report is deeper than the last: {reached:?}"
        );
        assert_eq!(reached.last().copied(), Some(depth), "the last report is the answer's depth");
        // The count covers every slice, and so is more than the last iteration alone.
        assert!(nodes > 10_000, "{nodes} positions");
    }

    #[test]
    fn a_depth_cap_ends_the_search_in_the_frame_after_it_is_reached() {
        let mut engine = LocalEngine::default();
        let request = opening_request(1, Level::Easy, None, Some(900.0), Some(2));
        let (reported, answered_at) = run_to_answer(&mut engine, &request);
        let (_, _, depth, _, elapsed_ms) = reply(&reported);
        assert!(depth <= 2, "depth {depth} under a cap of two");
        assert!(
            answered_at > 0.0 && answered_at <= 2.0 * FRAME_MS,
            "answered at {answered_at} ms, long before the 900 ms budget"
        );
        assert!(elapsed_ms < 400.0, "{elapsed_ms} ms");
    }

    #[test]
    fn a_request_by_nodes_is_answered_with_the_arena_s_move() {
        let mut engine = LocalEngine::default();
        let request = opening_request(2, Level::Medium, Some(12_000), None, None);
        let (state, legal) = request.position();
        let mut arena = Competitor::thinker(Settings {
            difficulty: Level::Medium,
            seed: SEED,
            ..Settings::default()
        });
        let expected = arena.choose_move(state, legal, 12_000);
        let (reported, _) = run_to_answer(&mut engine, &request);
        let (_, index, depth, nodes, _) = reply(&reported);
        assert_eq!(index, expected);
        assert!(depth <= i32::from(jungle_entry::MEDIUM_DEPTH));
        assert!(nodes <= u64::from(12_000 / jungle_entry::MEDIUM_SHARE), "{nodes} positions");
    }

    #[test]
    fn a_request_whose_time_is_already_up_is_answered_with_the_first_legal_move() {
        let mut engine = LocalEngine::default();
        for remaining in [Some(0.0), None] {
            let request = opening_request(3, Level::Hard, None, remaining, None);
            let (reported, answered_at) = run_to_answer(&mut engine, &request);
            let (id, index, depth, nodes, elapsed_ms) = reply(&reported);
            assert_eq!((id, index, depth, nodes), (3, 0, 0, 0), "{remaining:?}");
            assert_eq!((answered_at, elapsed_ms), (0.0, 0.0));
            assert!(depths(&reported).is_empty());
        }
    }

    /// A request about a position built piece by piece, with no history: `pieces` are
    /// square, side and animal, for the side `to_play`, whose legal moves are `legal`.
    fn arranged(pieces: &[(u8, Side, Animal)], to_play: Side, legal: Vec<(u8, u8)>) -> ToWorker {
        let mut board = vec![None; 63];
        for &(square, side, animal) in pieces {
            board[usize::from(square)] = Some(Piece { side, animal });
        }
        ToWorker::Search {
            id: 4,
            state: Snapshot {
                board,
                first_side: Side::Red,
                to_play,
                history: Vec::new(),
                ..Snapshot::default()
            },
            legal,
            level: Level::Hard,
            seed: SEED,
            nodes: None,
            remaining_ms: Some(860.0),
            max_depth: None,
        }
    }

    #[test]
    fn a_position_with_one_move_to_play_is_answered_at_once() {
        // A lone red rat in a corner, beside a blue cat it cannot take: its only move is
        // 0 to 7. No search can change that, so it is not waited for until the deadline.
        let request = arranged(
            &[(0, Side::Red, Animal::Rat), (1, Side::Blue, Animal::Cat)],
            Side::Red,
            vec![(0, 7)],
        );
        let mut engine = LocalEngine::default();
        engine.start(&request, 0.0);
        let started = Instant::now();
        let mut clock = || started.elapsed().as_secs_f64() * 1000.0;
        let mut reported = Vec::new();
        // The very first frame, long before the 860 ms that Hard has. Nothing is
        // reported before the reply: no iteration is run to choose between one move.
        engine.step(0.0, &mut clock, &mut |event| reported.push(event.clone()));
        assert_eq!(reported.len(), 1, "{reported:?}");
        let (id, index, depth, _, elapsed_ms) = reply(&reported);
        assert_eq!((id, index, depth), (4, 0, 1), "the one move there is");
        assert!(elapsed_ms < 100.0, "{elapsed_ms} ms: no wait for the deadline");
        // The job is over: no more is reported for it, however many frames pass.
        for now in [16.0, 500.0, 2_000.0] {
            engine.step(now, &mut clock, &mut |event| reported.push(event));
        }
        assert_eq!(reported.len(), 1, "{reported:?}");
    }

    #[test]
    fn a_position_with_more_than_one_move_to_choose_from_is_searched_until_its_time_is_up() {
        // The opening has 24 moves: there the whole time is used, and no less.
        let request = opening_request(4, Level::Hard, None, Some(60.0), None);
        let (reported, answered_at) = run_to_answer(&mut LocalEngine::default(), &request);
        let (id, _, depth, _, _) = reply(&reported);
        assert_eq!(id, 4);
        assert!(depth >= 4, "a search was made: depth {depth}");
        assert!(
            (60.0 - super::SLICE_MS..=60.0).contains(&answered_at),
            "answered at {answered_at} ms"
        );
    }

    #[test]
    fn a_dropped_request_is_never_answered_and_the_engine_is_free_for_the_next() {
        let mut engine = LocalEngine::default();
        let (state, legal) = opening();
        let search = |id, level, remaining_ms| ToWorker::Search {
            id,
            state: state.clone(),
            legal: legal.clone(),
            level,
            seed: SEED,
            nodes: None,
            remaining_ms: Some(remaining_ms),
            max_depth: Some(2),
        };
        let mut reported = Vec::new();
        engine.start(&search(1, Level::Easy, 900.0), 0.0);
        let mut clock = real_clock();
        engine.step(0.0, &mut clock, &mut |event| reported.push(event));
        // The first slice reaches the cap; the answer would come with the next frame.
        assert_eq!(depths(&reported).last().copied(), Some(2), "{reported:?}");
        let reported_so_far = reported.len();
        engine.cancel();
        // However many frames pass, nothing more is reported for it.
        for time in [16.0, 32.0, 100.0, 10_000.0] {
            let mut clock = real_clock();
            engine.step(time, &mut clock, &mut |event| reported.push(event.clone()));
        }
        assert_eq!(reported.len(), reported_so_far, "nothing more was reported");
        // The engine answers a new request normally, under its own number.
        engine.start(&search(2, Level::Easy, 900.0), 10_000.0);
        for time in [10_000.0, 10_016.0, 10_032.0] {
            let mut clock = real_clock();
            engine.step(time, &mut clock, &mut |event| reported.push(event));
        }
        let (id, ..) = reply(&reported);
        assert_eq!(id, 2);
    }
}
