//! The board's art on the page.
//!
//! The board itself is drawn by the same renderer that draws the Arena's frames, so
//! both show the same game. Selection marks, destination marks and moving pieces are
//! images placed over the board, which lets the page animate them smoothly.
use crate::pixels::canvas_of;
use jungle_core::{Match, Tables};
use jungle_render::{Animal, Canvas, FrameView, Piece, Renderer, Side};

/// The renderer's scale for the page: twice the Arena's resolution, so the board stays
/// sharp when it is shown large.
pub const SCALE: u32 = 2;
/// Width and height of the board canvas, in pixels.
pub const BOARD_PIXELS: (u32, u32) = (
    jungle_render::FRAME_WIDTH * SCALE,
    jungle_render::FRAME_HEIGHT * SCALE,
);

pub struct Art {
    /// Draws settled boards.
    pub renderer: Renderer,
    /// Piece images by side, then animal.
    pieces: Vec<String>,
    pub selection: String,
    pub quiet: String,
    pub capture: String,
    /// The opening position, as a picture for the menu and the Arena sheet.
    pub preview: String,
}
impl Art {
    /// Draws every sprite once and converts it to an image.
    pub fn build() -> Self {
        let renderer = Renderer::new(SCALE);
        let pieces = Side::ALL
            .iter()
            .flat_map(|side| {
                Animal::ALL.map(|animal| {
                    let piece = Piece { side: *side, animal };
                    image(renderer.sprites.piece(piece), "pieces")
                })
            })
            .collect();
        let selection = image(&renderer.sprites.selection, "selection mark");
        let quiet = image(&renderer.sprites.quiet, "destination mark");
        let capture = image(&renderer.sprites.capture, "capture mark");
        let preview = preview(&renderer);
        Self {
            selection,
            quiet,
            capture,
            preview,
            renderer,
            pieces,
        }
    }
    /// The image of a piece.
    pub fn piece(&self, side: Side, animal: Animal) -> &str {
        &self.pieces[side.index() * 8 + animal.index()]
    }
    /// The image of the piece the rules engine codes a square with; empty for none.
    pub fn coded(&self, code: u8) -> &str {
        Piece::of(code).map_or("", |piece| self.piece(piece.side, piece.animal))
    }
}

/// A pixel buffer as a PNG image the page can show. Should the browser not make one,
/// the page gets no image and the console gets the reason.
fn image(sprite: &Canvas, what: &str) -> String {
    let drawn = canvas_of(sprite).and_then(|canvas| canvas.to_data_url());
    drawn.unwrap_or_else(|error| {
        crate::report(&format!("The {what} could not be drawn."), &error);
        String::new()
    })
}

/// The opening position, as the Arena's frames show it: drawn by the same renderer,
/// at the page's sharper scale.
fn preview(renderer: &Renderer) -> String {
    let codes = Match::opening(jungle_core::RED, &Tables::default()).position.grid;
    let board: Vec<Option<Piece>> = codes.iter().map(|&code| Piece::of(code)).collect();
    image(
        &renderer.draw(&FrameView {
            board: &board,
            flipped: false,
            last_move: None,
            progress: 1000,
            to_play: Some(Side::Red),
            result: None,
        }),
        "board",
    )
}
