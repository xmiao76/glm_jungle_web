//! The standalone Jungle game: a Yew shell around the rules, the engine and the board
//! art that the Arena component shares.
//!
//! The shell owns nothing the rules engine does not already decide. It shows the board,
//! takes a person's input, asks the engine for moves and animates them. A small
//! JavaScript layer (`src/bootstrap.ts`) loads this module and provides the few things
//! a page does better than WebAssembly: the loading screen, the engine's Web Worker and
//! file downloads. This module reaches them through the `bridge` it is given.
#![recursion_limit = "512"]
mod app;
mod art;
mod audio;
mod board;
mod bridge;
mod engine;
mod geometry;
mod icons;
mod local;
mod pixels;
mod run;
mod session;
mod shared;
mod state;
mod text;
mod views;
mod worker;

use wasm_bindgen::prelude::*;

/// Milliseconds since the page was created, from the browser's clock.
pub fn now() -> f64 {
    web_sys::window().map_or(0.0, |window| {
        window.performance().map_or(0.0, |performance| performance.now())
    })
}

/// Says on the console that the page could not do something, and the browser's reason,
/// where whoever looks into the page finds it.
pub fn report(what: &str, error: &JsValue) {
    web_sys::console::error_2(&JsValue::from_str(what), error);
}

/// Starts the game inside the element `root_id`.
///
/// `bridge` carries the page's functions, all optional: `loaderStage(label, fraction)`,
/// `loaderDone()`, `createWorker()`, `arenaBytes(done, failed)`, `save(bytes, name)`
/// and `copy(text, done)`. Without them the game still plays; it only cannot show a
/// loading screen, use a worker or offer downloads.
#[wasm_bindgen]
pub fn start_app(root_id: &str, bridge: js_sys::Object) -> Result<(), JsValue> {
    let root = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id(root_id))
        .ok_or_else(|| JsValue::from_str("The page has no element for the game"))?;
    app::App::start(root, bridge::Bridge::new(bridge));
    Ok(())
}
