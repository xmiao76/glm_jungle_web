//! The board art of the game: a software renderer that draws Jungle positions into RGBA
//! pixels without a browser.
//!
//! One renderer serves both deliverables. The Arena component submits its frames through
//! `display.present`, and the standalone game copies the same sprites onto its canvas, so
//! both boards show the same art. Every sprite is drawn once and cached; a frame is then
//! a sequence of copies plus a few overlays.
pub mod art;
pub mod canvas;
pub mod font;
mod frame;
pub mod png;
mod sdf;
pub mod theme;

pub use canvas::{Canvas, Rgba};
pub use theme::Theme;

use art::Sprites;
use std::cell::RefCell;
use jungle_core::position::TERRAIN;

/// Side length of one square at the base scale, in pixels. The Arena frame is 7 by 9
/// squares of this size.
pub const CELL: u32 = 64;
pub const COLS: u8 = 7;
pub const ROWS: u8 = 9;
pub const SQUARES: u8 = COLS * ROWS;
/// Width of the base-scale frame: 448 pixels.
pub const FRAME_WIDTH: u32 = COLS as u32 * CELL;
/// Height of the base-scale frame: 576 pixels.
pub const FRAME_HEIGHT: u32 = ROWS as u32 * CELL;
/// The largest scale the renderer is asked for.
pub const MAX_SCALE: u32 = 4;

/// One of the two players. Red is the default first mover.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "lowercase"))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Side {
    #[default]
    Red,
    Blue,
}
impl Side {
    pub const ALL: [Side; 2] = [Side::Red, Side::Blue];
    /// 0 for Red, 1 for Blue: the order arrays of sprites use.
    pub fn index(self) -> usize {
        match self {
            Side::Red => 0,
            Side::Blue => 1,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Side::Red => "RED",
            Side::Blue => "BLUE",
        }
    }
    /// The side the rules engine codes a position with.
    pub fn of(code: u8) -> Self {
        if code == jungle_core::BLUE {
            Side::Blue
        } else {
            Side::Red
        }
    }
    /// The rules engine's code for this side.
    pub fn code(self) -> u8 {
        match self {
            Side::Red => jungle_core::RED,
            Side::Blue => jungle_core::BLUE,
        }
    }
    /// The other side.
    pub fn other(self) -> Side {
        match self {
            Side::Red => Side::Blue,
            Side::Blue => Side::Red,
        }
    }
    /// The square of this side's den.
    pub fn den(self) -> u8 {
        match self {
            Side::Red => DEN_RED,
            Side::Blue => DEN_BLUE,
        }
    }
}
/// "Red" or "Blue", as a sentence spells it.
impl std::fmt::Display for Side {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Side::Red => "Red",
            Side::Blue => "Blue",
        })
    }
}

/// The eight animals, from lowest to highest rank.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "lowercase"))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Animal {
    Rat,
    Cat,
    Dog,
    Wolf,
    Leopard,
    Tiger,
    Lion,
    Elephant,
}
impl Animal {
    pub const ALL: [Animal; 8] = [
        Animal::Rat,
        Animal::Cat,
        Animal::Dog,
        Animal::Wolf,
        Animal::Leopard,
        Animal::Tiger,
        Animal::Lion,
        Animal::Elephant,
    ];
    /// 0 for the rat up to 7 for the elephant.
    pub fn index(self) -> usize {
        Animal::ALL
            .iter()
            .position(|animal| *animal == self)
            .expect("listed")
    }
    /// The animal's English name, as the piece label shows it.
    pub fn label(self) -> &'static str {
        match self {
            Animal::Rat => "RAT",
            Animal::Cat => "CAT",
            Animal::Dog => "DOG",
            Animal::Wolf => "WOLF",
            Animal::Leopard => "LEOPARD",
            Animal::Tiger => "TIGER",
            Animal::Lion => "LION",
            Animal::Elephant => "ELEPHANT",
        }
    }
}
/// The English name with a capital first letter, as a sentence spells it.
impl std::fmt::Display for Animal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let label = self.label();
        let mut name = String::with_capacity(label.len());
        name.push_str(&label[..1]);
        name.push_str(&label[1..].to_lowercase());
        f.write_str(&name)
    }
}

/// What kind of square a square is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Terrain {
    Land,
    Water,
    /// A trap owned by `owner`: it lowers the rank of the owner's opponents.
    Trap {
        owner: Side,
    },
    Den {
        owner: Side,
    },
}

/// A piece on the board.
// On the wire a piece is the Arena's `piece` record: `owner` and `kind`.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Piece {
    #[cfg_attr(feature = "serde", serde(rename = "owner"))]
    pub side: Side,
    #[cfg_attr(feature = "serde", serde(rename = "kind"))]
    pub animal: Animal,
}
impl Piece {
    /// The piece the rules engine codes a square with; `None` for an empty square.
    pub fn of(code: u8) -> Option<Piece> {
        // Lazy on purpose: the animal of an empty square would not exist.
        (code != 0).then(|| Piece {
            side: Side::of(jungle_core::owner(code)),
            animal: Animal::ALL[usize::from(jungle_core::pt(code) - 1)],
        })
    }
    /// The rules engine's code for this piece, as [`jungle_core::Position`] stores it.
    pub fn code(self) -> u8 {
        self.animal.index() as u8 + 1 + (self.side.code() - 1) * 8
    }
}

/// Why a match ended, using the wire reasons of the Arena contract.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    Den,
    Elimination,
    Immobilization,
    Repetition,
    NoCapture,
    Timeout,
    Trap,
    InvalidMove,
    /// A reason outside the contract.
    Unknown,
}
impl Reason {
    /// The name the result band shows.
    pub fn label(self) -> &'static str {
        match self {
            Reason::Den => "DEN REACHED",
            Reason::Elimination => "EVERY PIECE CAPTURED",
            Reason::Immobilization => "NO LEGAL MOVE",
            Reason::Repetition => "THREEFOLD REPETITION",
            Reason::NoCapture => "100 PLIES WITHOUT CAPTURE",
            Reason::Timeout => "TIME RAN OUT",
            Reason::Trap => "ENGINE CRASHED",
            Reason::InvalidMove => "ILLEGAL MOVE",
            Reason::Unknown => "MATCH OVER",
        }
    }
}

/// The band that announces the end of a match. `winner` is `None` for a draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResultBanner {
    pub winner: Option<Side>,
    pub reason: Reason,
}

/// Everything one frame shows. Coordinates are squares of the unflipped board, numbered
/// from the top left as the rules profile numbers them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrameView<'a> {
    /// The 63 squares; `None` where a square is empty.
    pub board: &'a [Option<Piece>],
    /// Show the board from Blue's side: square `i` appears in display cell `62 - i`.
    pub flipped: bool,
    /// The move that led to this position, highlighted in the frame.
    pub last_move: Option<(u8, u8)>,
    /// 0 to 1000. Below 1000 the last move is still travelling; 1000 is always settled.
    pub progress: u16,
    /// The side to move, whose den gets a light. `None` shows none, as after a result.
    pub to_play: Option<Side>,
    pub result: Option<ResultBanner>,
}

/// Red's den: the square a piece reaches to win.
pub const DEN_RED: u8 = 59;
/// Blue's den.
pub const DEN_BLUE: u8 = 3;

/// Draws frames and owns the sprites they are assembled from.
pub struct Renderer {
    /// Pixels per logical pixel; 1 is the Arena's 448 by 576 frame.
    pub scale: u32,
    pub theme: Theme,
    pub sprites: Sprites,
    /// The backdrop of the board for each way it can face, with the theme it was drawn
    /// with. Drawn the first time it is asked for.
    backdrop: RefCell<[Option<(Theme, Canvas)>; 2]>,
}

impl Renderer {
    /// The renderer at `scale`, with the game's palette. Scales outside 1 to 4 are
    /// brought to the nearest end.
    pub fn new(scale: u32) -> Self {
        Self::with_theme(scale, Theme::lantern_jungle())
    }
    pub fn with_theme(scale: u32, theme: Theme) -> Self {
        let scale = scale.clamp(1, MAX_SCALE);
        Self {
            scale,
            sprites: Sprites::render(&theme, scale),
            theme,
            backdrop: RefCell::new([None, None]),
        }
    }
    pub fn width(&self) -> u32 {
        FRAME_WIDTH * self.scale
    }
    pub fn height(&self) -> u32 {
        FRAME_HEIGHT * self.scale
    }
    /// Side length of one square in pixels.
    pub fn cell(&self) -> u32 {
        CELL * self.scale
    }
    /// The board with nothing on it, facing the way `flipped` asks: its tiles, the
    /// river's banks and the plants. No move changes it, so it is drawn once and kept.
    pub fn backdrop(&self, flipped: bool) -> Canvas {
        let mut kept = self.backdrop.borrow_mut();
        match &mut kept[usize::from(flipped)] {
            // Should the theme have been changed since, the backdrop is drawn again.
            Some((theme, canvas)) if *theme == self.theme => canvas.clone(),
            slot => {
                let canvas = frame::backdrop(self, flipped);
                *slot = Some((self.theme, canvas.clone()));
                canvas
            }
        }
    }
    /// Draws one frame as an opaque canvas.
    pub fn draw(&self, view: &FrameView<'_>) -> Canvas {
        frame::draw(self, view)
    }
    /// Draws one frame and returns its RGBA8 bytes, top row first, four per pixel.
    pub fn draw_rgba(&self, view: &FrameView<'_>) -> Vec<u8> {
        self.draw(view).pixels
    }
    /// The display cell a square occupies: itself, or `62 - square` when flipped. A
    /// square that is not on the board comes out past the last cell either way, where
    /// the canvas has nothing to draw on.
    pub fn display_cell(square: u8, flipped: bool) -> u8 {
        match square {
            square if square >= SQUARES => SQUARES,
            square if flipped => (SQUARES - 1) - square,
            square => square,
        }
    }
    /// Top-left pixel of a display cell.
    pub fn cell_origin(&self, cell: u8) -> (i32, i32) {
        let cell_size = self.cell() as i32;
        (
            (cell % COLS) as i32 * cell_size,
            (cell / COLS) as i32 * cell_size,
        )
    }
    /// The square at a pixel position, or `None` outside the board.
    pub fn square_at(&self, x: i32, y: i32, flipped: bool) -> Option<u8> {
        if !(0..self.width() as i32).contains(&x) || !(0..self.height() as i32).contains(&y) {
            return None;
        }
        let cell_size = self.cell() as i32;
        let cell = (y / cell_size) as u8 * COLS + (x / cell_size) as u8;
        Some(Self::display_cell(cell, flipped))
    }
    /// What kind of square `square` is, in the canonical layout of the rules profile.
    pub fn terrain(square: u8) -> Terrain {
        match TERRAIN.get(square as usize).copied().unwrap_or(0) {
            1 => Terrain::Water,
            2 => Terrain::Trap { owner: Side::Blue },
            3 => Terrain::Trap { owner: Side::Red },
            4 => Terrain::Den { owner: Side::Blue },
            5 => Terrain::Den { owner: Side::Red },
            _ => Terrain::Land,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jungle_core::{BLUE, RED};

    #[test]
    fn sides_and_pieces_convert_both_ways_with_the_rules_engine() {
        assert_eq!(Side::of(BLUE), Side::Blue);
        assert_eq!(Side::of(RED), Side::Red);
        assert_eq!(Side::Blue.code(), BLUE);
        assert_eq!(Side::Red.code(), RED);
        assert_eq!(Side::Red.other(), Side::Blue);
        assert_eq!(Side::Blue.other(), Side::Red);
        assert_eq!((Side::Red.den(), Side::Blue.den()), (59, 3));
        assert_eq!(Piece::of(0), None);
        for code in 1..=16u8 {
            let piece = Piece::of(code).expect("a piece");
            assert_eq!(piece.code(), code, "round trip");
            // The same piece the rules engine reads off the square.
            assert_eq!(piece.side, Side::of(jungle_core::owner(code)));
            assert_eq!(piece.animal.index() + 1, jungle_core::pt(code) as usize);
        }
        assert_eq!(Piece::of(1), Some(Piece { side: Side::Blue, animal: Animal::Rat }));
        assert_eq!(Piece::of(8), Some(Piece { side: Side::Blue, animal: Animal::Elephant }));
        assert_eq!(Piece::of(9), Some(Piece { side: Side::Red, animal: Animal::Rat }));
        assert_eq!(Piece::of(16), Some(Piece { side: Side::Red, animal: Animal::Elephant }));
    }
}
