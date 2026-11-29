//! The standalone game's engine worker: the Arena entrant's own match adapter, started
//! in a Web Worker and driven by the browser's clock.
//!
//! The Arena limits a move by nodes because a component has no clock; the standalone
//! game limits it by time. Both kinds of request go through the same
//! [`jungle_entry::Competitor::decide`], so the worker's search is the entrant's, and a
//! request with a node budget gets the entrant's own answer.
//!
//! [`worker::Worker`] holds everything that does not need a browser and is tested on
//! the native target; this file only carries messages across.
mod worker;

use jungle_entry::protocol::{FromWorker, ToWorker};
use jungle_entry::Snapshot;
use wasm_bindgen::{JsCast, JsValue, prelude::*};
use web_sys::{DedicatedWorkerGlobalScope, MessageEvent};

/// Milliseconds since the worker's clock began. Only differences of them are used.
fn now() -> f64 {
    js_sys::global()
        .unchecked_into::<web_sys::WorkerGlobalScope>()
        .performance()
        .expect("a worker has a clock")
        .now()
}

/// Hands the page a message.
fn post(target: &DedicatedWorkerGlobalScope, message: &FromWorker) {
    let sent = serde_wasm_bindgen::to_value(message)
        .map_err(JsValue::from)
        .and_then(|value| target.post_message(&value));
    if let Err(error) = sent {
        web_sys::console::error_2(&"The engine worker could not reach the page:".into(), &error);
    }
}

/// What an unreadable message looked like, for the page.
fn describe(problem: &serde_wasm_bindgen::Error) -> String {
    problem.to_string()
}

/// Installs the handler of the engine worker and tells the page that it is up.
#[wasm_bindgen]
pub fn start_worker() -> Result<(), JsValue> {
    let scope = js_sys::global().unchecked_into::<DedicatedWorkerGlobalScope>();
    let mut engine = worker::Worker::new();
    let target = scope.clone();
    let handler =
        Closure::<dyn FnMut(MessageEvent)>::new(move |event: MessageEvent| {
            match serde_wasm_bindgen::from_value::<ToWorker>(event.data()) {
                Ok(request) => engine.answer(&request, &mut now, &mut |message| post(&target, &message)),
                Err(problem) => post(
                    &target,
                    &FromWorker::Error {
                        id: None,
                        message: format!("The engine worker could not read a request: {}", describe(&problem)),
                    },
                ),
            }
        });
    scope.set_onmessage(Some(handler.as_ref().unchecked_ref()));
    // The handler stays for the life of the worker.
    handler.forget();
    post(&scope, &FromWorker::ready());
    Ok(())
}

/// Answers one request on the spot, without a worker, and returns the message that ends
/// the answer: the engine's report of the move it chose, or the error. Tools and tests
/// use it to ask the worker's build of the engine for a move, in a browser or in Node.
#[wasm_bindgen]
pub fn decide(request: JsValue) -> Result<JsValue, JsValue> {
    let request: ToWorker = serde_wasm_bindgen::from_value(request)?;
    let mut last = None;
    worker::Worker::new().answer(&request, &mut now, &mut |message| last = Some(message));
    match last {
        Some(message) => Ok(serde_wasm_bindgen::to_value(&message)?),
        None => Err(js_sys::Error::new("The engine did not answer the request.").into()),
    }
}

/// Adjudicates a position with the standalone game's rules: the legal moves, and the
/// position as the rules see it once its moves are played. Tools and tests use it to
/// set these rules beside an independent referee's.
#[wasm_bindgen]
pub fn rule(snapshot: JsValue) -> Result<JsValue, JsValue> {
    let snapshot: Snapshot = serde_wasm_bindgen::from_value(snapshot)?;
    let ruling = worker::ruling(&snapshot, &jungle_core::Tables::default())
        .map_err(|message| JsValue::from_str(&message))?;
    Ok(serde_wasm_bindgen::to_value(&ruling)?)
}
