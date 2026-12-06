//! Asking the engine for moves, and taking its answers.
use super::*;
use crate::engine::{self, Arrival};
use crate::state::SearchInfo;
use crate::worker::{EngineEvent, Spawner};
use jungle_entry::protocol::ToWorker;
use jungle_entry::Level;
use wasm_bindgen::JsValue;
use web_sys::{CustomEvent, CustomEventInit};

impl App {
    /// Once per frame: land the move on the board, ask for the next, and let the engine
    /// work, so that a request made in this frame gets its first slice in it.
    pub(super) fn tick(&mut self, ctx: &Context<Self>, now: f64) -> bool {
        self.schedule(ctx);
        let mut start = Self::worker_starter(&self.bridge.clone(), ctx);
        let mut changed = false;
        // A move that lands changes the board, whatever else the frame does.
        if self
            .animation
            .as_ref()
            .is_some_and(|animation| now - animation.started >= MOVE_ANIMATION_MS)
        {
            changed |= self.landed(now);
        }
        changed |= self.drive(now, &mut start);
        // The engine on the main thread works in one slice per frame. A worker that
        // does not come up, or that stops answering, is given up on here.
        let mut events = Vec::new();
        if self
            .engine
            .step(now, &mut crate::now, &mut |event| events.push(event), &mut start)
        {
            self.engine_changed();
            changed = true;
        }
        for event in events {
            // Stamped as it is handled, after the slice that may just have run, and not
            // with the frame's time: the move reached the page now.
            changed |= self.engine_event(event, crate::now(), &mut start);
        }
        changed
    }

    /// Asks the engine for a move when it is its turn and the board is ready.
    fn drive(&mut self, now: f64, start: Spawner<'_>) -> bool {
        let Some(game) = self.session.as_deref() else {
            return false;
        };
        let waiting = now < self.not_before
            || self.engine.is_thinking()
            || self.animation.is_some()
            || self.waiting.is_some();
        if self.screen != Screen::Game || !self.engine.is_ready() || waiting || !game.engine_to_move() {
            return false;
        }
        let state = game.snapshot();
        let refused = self.engine.refusal(&state).map(str::to_owned);
        if let Some(reason) = refused {
            // The engine was lost on this position before, and is not asked about it
            // again: the first legal move is played, and the page says so.
            self.engine_fault = Some(reason);
            return self.play_answer(Answer { index: 0, proven: None }, now);
        }
        let active = self
            .engine
            .requests
            .issue(now, game.to_play(), self.setup.difficulty);
        // Until the search reports, the bar keeps the judgement of the position it
        // already has: the last score, turned round if that was the other side's view.
        let carried = match (self.search, self.search_side) {
            (Some(previous), Some(side)) if side == game.to_play() => previous.score,
            (Some(previous), _) => -previous.score,
            (None, _) => 0.0,
        };
        self.search_side = Some(game.to_play());
        // A new search: its first report is drawn at once, and the pace starts from it.
        self.progress_pace.restart();
        let request = ToWorker::Search {
            id: active.id,
            state,
            legal: game.legal().iter().map(|ply| (ply.src, ply.dst)).collect(),
            level: self.setup.difficulty,
            // The seed changes with every move, so games do not repeat each other.
            seed: FIRST_SEED.wrapping_add(game.plies() as u32),
            // The standalone game limits a move by time, not by nodes.
            nodes: None,
            remaining_ms: Some(engine::remaining_ms(&active, now)),
            max_depth: engine::think(self.setup.difficulty).max_depth,
        };
        self.search = Some(SearchInfo {
            score: carried,
            ..SearchInfo::THINKING
        });
        if let Err(error) = self.engine.ask(&request, now) {
            // The worker could not be reached: it is given up for lost. A fresh one is
            // started, or the engine moves to the main thread.
            let message = format!("The engine worker could not be reached ({error})");
            self.engine.worker_lost(&message, start, now);
            self.engine_changed();
        }
        true
    }

    /// The engine reported something.
    pub(super) fn engine_event(&mut self, event: EngineEvent, now: f64, start: Spawner<'_>) -> bool {
        // News of the engine itself comes first: another engine may be in place now,
        // with the request in flight gone together with the old one.
        if self.engine.hear(&event, start, now) {
            self.engine_changed();
        }
        match event {
            EngineEvent::Ready { .. } => {
                self.finish_loading();
                true
            }
            EngineEvent::Progress {
                id,
                depth,
                score,
                nodes,
            } => {
                if !self.engine.requests.is_active(id) {
                    return false;
                }
                // The latest report is always kept; the page is redrawn for it only as
                // often as the pace allows, so that a status line does not flicker
                // faster than it can be read, nor the page be repainted for each.
                self.search = Some(SearchInfo {
                    depth,
                    score,
                    nodes,
                    done: false,
                });
                self.progress_pace.admit(now)
            }
            EngineEvent::Reply {
                id,
                index,
                depth,
                score,
                nodes,
                proven,
                backend,
                ..
            } => {
                // An answer to a request that was cancelled, or that belongs to an
                // earlier game, does not settle anything and is dropped.
                let Some(active) = self.engine.requests.settle(id) else {
                    return false;
                };
                self.search = Some(SearchInfo {
                    depth,
                    score,
                    nodes,
                    done: true,
                });
                announce_arrival(Arrival {
                    level: active.level,
                    requested_at: active.requested_at,
                    arrived_at: now,
                    backend,
                    depth,
                });
                self.play_answer(Answer { index, proven }, now)
            }
            EngineEvent::Failed(_) => true,
        }
    }

    /// Plays the engine's answer: a move out of the list the engine was given.
    pub(super) fn play_answer(&mut self, answer: Answer, now: f64) -> bool {
        // One move at a time on the board; the answer waits for the move in flight.
        if self.animation.is_some() {
            self.waiting = Some(answer);
            return false;
        }
        let Some(game) = self.session.as_deref() else {
            return false;
        };
        let legal = game.legal();
        if let Some(ply) = legal.get(answer.index as usize) {
            return self.play(*ply, now);
        }
        // The engine names a move outside the list it was given, which no build of it
        // should: the game goes on with the first legal move, and the page says what
        // happened.
        self.engine_fault = Some(
            "The engine chose a move outside the list it was given. The first legal move is played instead."
                .to_owned(),
        );
        self.sounds.play(Sound::Error);
        match legal.first() {
            Some(ply) => self.play(*ply, now),
            None => false,
        }
    }
}

/// Tells the page that an engine move has arrived. The game's tests listen for it, and
/// read from it how long the move took.
fn announce_arrival(arrival: Arrival) {
    let Some(window) = web_sys::window() else {
        return;
    };
    // The detail is made here, field by field: a plain object, as a test reads it.
    let report = js_sys::Object::new();
    let fields = [
        ("level", JsValue::from_str(level_label(arrival.level))),
        ("requestedAt", JsValue::from_f64(arrival.requested_at)),
        ("arrivedAt", JsValue::from_f64(arrival.arrived_at)),
        ("latencyMs", JsValue::from_f64(arrival.latency_ms())),
        ("backend", JsValue::from_str(arrival.backend.label())),
        ("depth", JsValue::from_f64(f64::from(arrival.depth))),
    ];
    for (name, value) in fields {
        if let Err(error) = js_sys::Reflect::set(&report, &JsValue::from_str(name), &value) {
            crate::report("The page could not describe an engine move.", &error);
            return;
        }
    }
    let init = CustomEventInit::new();
    init.set_detail(&report);
    let told = CustomEvent::new_with_event_init_dict(MOVE_ARRIVED, &init)
        .and_then(|event| window.dispatch_event(&event).map(|_| event));
    if let Err(error) = told {
        crate::report("The page could not be told that an engine move arrived.", &error);
    }
}

/// The level as the Arena names it.
pub(super) fn level_label(level: Level) -> &'static str {
    match level {
        Level::Easy => "easy",
        Level::Medium => "medium",
        Level::Hard => "hard",
    }
}
