//! The page's functions, which WebAssembly calls through a `bridge` object.
//!
//! Everything here is optional: when the page does not provide a function, the shell
//! carries on without that ability instead of failing.
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::{JsCast, JsValue, closure::Closure};

#[derive(Clone, PartialEq)]
pub struct Bridge(js_sys::Object);

/// Reports a failure to the page, the first time only.
fn fail(failed: &Rc<RefCell<Option<impl FnOnce(String)>>>, reason: &str) {
    if let Some(failed) = failed.borrow_mut().take() {
        failed(reason.to_owned());
    }
}

/// What the page provides. See `src/bootstrap.ts` for the other side.
impl Bridge {
    pub fn new(object: js_sys::Object) -> Self {
        Self(object)
    }

    fn function(&self, name: &str) -> Option<js_sys::Function> {
        js_sys::Reflect::get(&self.0, &JsValue::from_str(name))
            .ok()?
            .dyn_into::<js_sys::Function>()
            .ok()
    }

    fn call(&self, name: &str, arguments: &[&JsValue]) -> Result<JsValue, JsValue> {
        let Some(function) = self.function(name) else {
            return Ok(JsValue::UNDEFINED);
        };
        let arguments = js_sys::Array::from_iter(arguments.iter().copied());
        function.apply(&self.0, &arguments)
    }

    /// Tells the loading screen how far along the game is: a stage by name, and the
    /// share of the whole load it has reached, from 0 to 1 when that is known.
    pub fn stage(&self, label: &str, fraction: Option<f64>) {
        let label = JsValue::from_str(label);
        let fraction = fraction.map_or(JsValue::UNDEFINED, JsValue::from_f64);
        let _ = self.call("loaderStage", &[&label, &fraction]);
    }

    /// Tells the loading screen that the game is ready to be played.
    pub fn ready(&self) {
        let _ = self.call("loaderDone", &[]);
    }

    /// Creates the engine's Web Worker. Fails when the page or the browser does not
    /// allow one.
    pub fn create_worker(&self) -> Result<web_sys::Worker, JsValue> {
        self.function("createWorker")
            .ok_or_else(|| JsValue::from_str("The page cannot create a worker"))?
            .call0(&self.0)?
            .dyn_into::<web_sys::Worker>()
            .map_err(|_| JsValue::from_str("The page did not create a worker"))
    }

    /// Asks for the bytes of the Arena component this build embeds. The page calls
    /// back once: with the component as a byte array, or with what went wrong.
    pub fn arena_bytes(
        &self,
        done: impl FnOnce(Vec<u8>) + 'static,
        failed: impl FnOnce(String) + 'static,
    ) {
        // Either callback may be the one the page uses, so the failure is shared.
        let failed = Rc::new(RefCell::new(Some(failed)));
        let for_bytes = Rc::clone(&failed);
        let handed = Closure::once_into_js(move |bytes: JsValue| match bytes.dyn_into::<js_sys::Uint8Array>() {
            Ok(bytes) => done(bytes.to_vec()),
            Err(_) => fail(&for_bytes, "The page did not hand the component over as a byte array."),
        });
        let report = Closure::once_into_js(move |message: JsValue| {
            fail(&failed, &message.as_string().unwrap_or_else(|| "unknown error".to_owned()));
        });
        let _ = self.call("arenaBytes", &[&handed, &report]);
    }

    /// Offers bytes to the visitor as a file with that name. They go as a byte array,
    /// which is what the page's file is made of: as anything else, a page would write
    /// them out as text.
    pub fn save(&self, bytes: &[u8], filename: &str) {
        let bytes = js_sys::Uint8Array::from(bytes);
        let filename = JsValue::from_str(filename);
        let _ = self.call("save", &[&bytes, &filename]);
    }

    /// Asks the page to put text on the clipboard, and to say whether it got there.
    pub fn copy(&self, text: &str, report: impl FnOnce(bool) + 'static) {
        let text = JsValue::from_str(text);
        // The page says whether the text is on the clipboard: a browser may refuse.
        let report = Closure::once_into_js(move |copied: JsValue| report(copied.as_bool().unwrap_or(false)));
        let _ = self.call("copy", &[&text, &report]);
    }
}
