//! Writes the game's palette as CSS custom properties to `src/palette.css`, which the
//! page's stylesheet starts by loading.
//!
//! Run it after changing [`jungle_render::Theme`]: `cargo run -p jungle-render --bin palette`.
use std::path::PathBuf;

fn main() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../src/palette.css");
    let css = jungle_render::Theme::lantern_jungle().css();
    if let Err(error) = std::fs::write(&path, &css) {
        panic!("{}: {error}", path.display());
    }
    println!("wrote {} ({} bytes)", path.display(), css.len());
}
