//! The game's icons: simple line drawings, drawn as inline SVG.
use yew::prelude::*;

/// Every icon is drawn in a 24 by 24 box.
const OPEN: &str = r#"<svg class="icon" viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">"#;

/// An icon's name: the path data inside the box.
pub const CLOSE: &str = r#"<path d="M6 6l12 12M18 6L6 18"/>"#;
pub const SOUND_ON: &str = r#"<path d="M4 9.5v5h3.5L12 18.5v-13L7.5 9.5H4z"/><path d="M15.5 9a4.5 4.5 0 0 1 0 6"/><path d="M18 6.5a8 8 0 0 1 0 11"/>"#;
pub const SOUND_OFF: &str = r#"<path d="M4 9.5v5h3.5L12 18.5v-13L7.5 9.5H4z"/><path d="M16 9.5l5 5M21 9.5l-5 5"/>"#;
pub const UNDO: &str = r#"<path d="M8 5L4 9l4 4"/><path d="M4 9h10a6 6 0 0 1 0 12h-3"/>"#;
pub const FLIP: &str = r#"<path d="M4 8h13l-3.5-3.5M20 16H7l3.5 3.5"/>"#;
pub const PAUSE: &str = r#"<path d="M8 5v14M16 5v14"/>"#;
pub const PLAY: &str = r#"<path d="M7 5l12 7-12 7V5z"/>"#;
pub const BACK: &str = r#"<path d="M14.5 5.5L8 12l6.5 6.5"/>"#;
pub const BOOK: &str = r#"<path d="M12 6.5c-2-1.6-5-1.6-8-.5v12c3-1.1 6-1.1 8 .5 2-1.6 5-1.6 8-.5V6c-3-1.1-6-1.1-8 .5z"/><path d="M12 6.5v12"/>"#;
pub const DOWNLOAD: &str = r#"<path d="M12 4v11M7.5 10.5L12 15l4.5-4.5"/><path d="M5 19h14"/>"#;
pub const COPY: &str = r#"<rect x="8" y="8" width="12" height="12" rx="2"/><path d="M16 8V6a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v8a2 2 0 0 0 2 2h2"/>"#;
pub const CHECK: &str = r#"<path d="M5 12.5l4.5 4.5L19 7.5"/>"#;
pub const EXTERNAL: &str = r#"<path d="M14 5h5v5M19 5l-8 8"/><path d="M17 13.5V18a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1V8a1 1 0 0 1 1-1h4.5"/>"#;

/// An icon as markup.
pub fn icon(paths: &'static str) -> Html {
    Html::from_html_unchecked(AttrValue::from(format!("{OPEN}{paths}</svg>")))
}
