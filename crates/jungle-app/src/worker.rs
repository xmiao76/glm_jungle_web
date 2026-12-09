//! The engine running in a Web Worker, which is where the standalone game wants it: a
//! search never blocks the page.
use crate::engine::Backend;
use jungle_core::Proof;
use jungle_entry::protocol::{FromWorker, ToWorker};
use wasm_bindgen::{JsCast, JsValue, prelude::*};
use yew::Callback;

/// What the engine told the shell.
#[derive(Clone, Debug, PartialEq)]
pub enum EngineEvent {
    /// The worker is up and can take requests.
    Ready { identity: String, version: String, runtime: String },
    /// A deeper iteration of the request completed; the search goes on.
    Progress { id: u64, depth: i32, score: f64, nodes: u64 },
    /// The search for the request is over.
    Reply {
        id: u64,
        index: u32,
        depth: i32,
        score: f64,
        nodes: u64,
        elapsed_ms: f64,
        proven: Option<Proof>,
        backend: Backend,
    },
    /// The worker cannot be used.
    Failed(String),
}

impl From<FromWorker> for EngineEvent {
    fn from(message: FromWorker) -> Self {
        match message {
            FromWorker::Ready { engine, version, runtime } => {
                EngineEvent::Ready { identity: engine, version, runtime }
            }
            FromWorker::Progress { id, depth, score, nodes } => {
                EngineEvent::Progress { id, depth, score, nodes }
            }
            FromWorker::Result { id, index, depth, score, nodes, elapsed_ms, proven } => {
                EngineEvent::Reply {
                    id,
                    index,
                    depth,
                    score,
                    nodes,
                    elapsed_ms,
                    proven,
                    backend: Backend::Worker,
                }
            }
            FromWorker::Error { message, .. } => EngineEvent::Failed(message),
        }
    }
}

/// A line to an engine that runs off the page's own thread. Dropping the line ends
/// that engine.
pub trait Link {
    /// Hands the engine a request, or says in a sentence why it could not.
    fn send(&self, request: &ToWorker) -> Result<(), String>;
}

/// Starts a worker and hands back the line to it, or says in a sentence why it could
/// not. Whatever the worker reports reaches the shell through the callback the starter
/// was given.
pub type Spawner<'a> = &'a mut dyn FnMut() -> Result<Box<dyn Link>, String>;

/// The shell's end of the engine worker.
pub struct EngineClient {
    worker: web_sys::Worker,
    _onmessage: Closure<dyn FnMut(web_sys::MessageEvent)>,
    _onerror: Closure<dyn FnMut(web_sys::Event)>,
}
impl EngineClient {
    /// Connects to a worker the page created. Whatever the worker reports reaches `events`.
    pub fn spawn(
        create: impl FnOnce() -> Result<web_sys::Worker, JsValue>,
        events: Callback<EngineEvent>,
    ) -> Result<Self, JsValue> {
        let worker = create()?;
        let failed = events.clone();
        let onmessage = Closure::wrap(Box::new(move |event: web_sys::MessageEvent| {
            match serde_wasm_bindgen::from_value::<FromWorker>(event.data()) {
                Ok(message) => events.emit(EngineEvent::from(message)),
                Err(error) => events.emit(EngineEvent::Failed(format!(
                    "The engine sent something the game cannot read: {error}"
                ))),
            }
        }));
        let onerror = Closure::wrap(Box::new(move |event: web_sys::Event| {
            // The browser reports a worker that cannot run in either of two ways, and
            // both have to be taken as they come. When its script threw, the event is an
            // `ErrorEvent`, which carries the message of what was thrown. When its script
            // could not be fetched at all, it is a plain `Event`, which carries nothing:
            // reading a message from that one, as if it were there, throws.
            event.prevent_default();
            let why = js_sys::Reflect::get(event.as_ref(), &JsValue::from_str("message"))
                .ok()
                .and_then(|message| message.as_string())
                .filter(|message| !message.is_empty())
                .unwrap_or_else(|| "its script could not be loaded".to_owned());
            failed.emit(EngineEvent::Failed(format!("The engine worker stopped: {why}")));
        }));
        worker.set_onmessage(Some(onmessage.as_ref().unchecked_ref()));
        worker.set_onerror(Some(onerror.as_ref().unchecked_ref()));
        Ok(Self { worker, _onmessage: onmessage, _onerror: onerror })
    }

}
impl Link for EngineClient {
    fn send(&self, request: &ToWorker) -> Result<(), String> {
        serde_wasm_bindgen::to_value(request)
            .map_err(|error| error.to_string())
            .and_then(|value| {
                self.worker
                    .post_message(&value)
                    .map_err(|error| crate::engine::describe(&error))
            })
    }
}
impl Drop for EngineClient {
    fn drop(&mut self) {
        self.worker.set_onmessage(None);
        self.worker.set_onerror(None);
        self.worker.terminate();
    }
}
