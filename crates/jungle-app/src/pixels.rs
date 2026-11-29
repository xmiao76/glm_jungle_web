//! Pixel buffers as images on the page.
use jungle_render::Canvas;
use wasm_bindgen::{Clamped, JsCast, JsValue};
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement, ImageData};

/// Puts a whole RGBA buffer on a canvas of its size.
pub fn paint(canvas: &HtmlCanvasElement, image: &Canvas) -> Result<(), JsValue> {
    let context = canvas.get_context("2d")?.ok_or("no 2d context")?.dyn_into::<CanvasRenderingContext2d>()?;
    context.put_image_data(&image_data(image)?, 0.0, 0.0)?;
    Ok(())
}

/// A new canvas showing a buffer, for turning a sprite into an image.
pub fn canvas_of(image: &Canvas) -> Result<HtmlCanvasElement, JsValue> {
    let canvas = web_sys::window()
        .and_then(|window| window.document())
        .ok_or("no document")?
        .create_element("canvas")?
        .dyn_into::<HtmlCanvasElement>()?;
    canvas.set_width(image.width);
    canvas.set_height(image.height);
    paint(&canvas, image)?;
    Ok(canvas)
}

/// An RGBA buffer as the browser's image data.
fn image_data(image: &Canvas) -> Result<ImageData, JsValue> {
    ImageData::new_with_u8_clamped_array_and_sh(
        Clamped(image.pixels.as_slice()),
        image.width,
        image.height,
    )
}
