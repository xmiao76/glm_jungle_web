//! Standalone engine worker: the same `jungle-core` the Arena component uses, reached
//! from JavaScript through wasm-bindgen and driven by the browser's clock.
//!
//! The wire types here are transitional. They carry the v2 shell's JSON protocol until
//! the shell moves to the Arena-shaped snapshot protocol.
use jungle_core::{Engine as CoreEngine, *};
use serde::{Deserialize, Serialize};
use std::{cell::RefCell, rc::Rc};
use wasm_bindgen::prelude::*;

fn error(problem: impl ToString) -> JsValue {
    js_sys::Error::new(&problem.to_string()).into()
}
fn js<T: Serialize>(value: &T) -> Result<JsValue, JsValue> {
    value
        .serialize(&serde_wasm_bindgen::Serializer::json_compatible())
        .map_err(error)
}
/// Milliseconds since the page's time origin.
fn now() -> f64 {
    let performance = js_sys::Reflect::get(&js_sys::global(), &"performance".into()).unwrap();
    let function = js_sys::Reflect::get(&performance, &"now".into())
        .unwrap()
        .unchecked_into::<js_sys::Function>();
    function.call0(&performance).unwrap().as_f64().unwrap()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Request {
    id: String,
    pieces: Pieces,
    side_to_move: u8,
    #[serde(flatten)]
    options: SearchOptions,
}

#[wasm_bindgen]
pub fn version() -> String {
    VERSION.into()
}

/// Installs the message handler of the engine worker and announces readiness.
#[wasm_bindgen]
pub fn start_worker() -> Result<(), JsValue> {
    let scope = js_sys::global().unchecked_into::<web_sys::DedicatedWorkerGlobalScope>();
    let engine = Rc::new(RefCell::new(CoreEngine::default()));
    let target = scope.clone();
    let handler =
        Closure::<dyn FnMut(web_sys::MessageEvent)>::new(move |event: web_sys::MessageEvent| {
            let data = event.data();
            let id = js_sys::Reflect::get(&data, &"id".into())
                .ok()
                .and_then(|value| value.as_string())
                .unwrap_or_default();
            let send = |value: serde_json::Value| {
                let _ = target.post_message(&js(&value).unwrap());
            };
            let reply = match serde_wasm_bindgen::from_value::<Request>(data) {
                Err(problem) => Err(problem.to_string()),
                Ok(Request {
                    id,
                    pieces,
                    side_to_move,
                    options,
                }) => {
                    let mut engine = engine.borrow_mut();
                    let searched = Position::from_pieces(&pieces, side_to_move, &engine.tables)
                        .map_err(|problem| problem.to_string())
                        .and_then(|position| {
                            engine
                                .search(&position, &options, &mut now, &mut |step| {
                                    let mut value = serde_json::to_value(step).unwrap();
                                    value["id"] = id.clone().into();
                                    value["type"] = "iteration".into();
                                    send(value);
                                })
                                .map_err(|problem| problem.to_string())
                        });
                    searched.map(|result| {
                        let mut value = serde_json::to_value(&result).unwrap();
                        value["id"] = id.into();
                        value["type"] = "result".into();
                        value
                    })
                }
            };
            match reply {
                Ok(value) => send(value),
                Err(message) => {
                    send(serde_json::json!({"type": "error", "id": id, "message": message}))
                }
            }
        });
    scope.set_onmessage(Some(handler.as_ref().unchecked_ref()));
    handler.forget();
    scope.post_message(&js(&serde_json::json!({"type": "ready", "version": VERSION}))?)?;
    Ok(())
}
