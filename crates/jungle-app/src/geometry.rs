//! Where the squares are on the board.
//!
//! A square is numbered as the rules number it: `row * 7 + col` from the top left of
//! the unflipped board. A flipped board shows square `i` in display cell `62 - i`, which
//! turns the board around without touching the game. Positions on the board are given as
//! fractions of its width and height, so they hold at any size.

use jungle_render::SQUARES;

pub const COLS: u32 = 7;
pub const ROWS: u32 = 9;

/// A cell's place on the board, as fractions of the board's width and height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}
/// A point on the board, as fractions of its width and height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

/// One step of the keyboard cursor, in the direction it appears on screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Up,
    Down,
    Left,
    Right,
}

/// The display cell a square occupies: itself, or `62 - square` when flipped.
pub fn display_cell(square: u8, flipped: bool) -> u8 {
    if flipped {
        (SQUARES - 1) - square
    } else {
        square
    }
}

/// Where a square's cell lies on the board.
pub fn cell(square: u8, flipped: bool) -> Rect {
    let cell = u32::from(display_cell(square, flipped));
    Rect {
        x: f64::from(cell % COLS) / f64::from(COLS),
        y: f64::from(cell / COLS) / f64::from(ROWS),
        width: 1.0 / f64::from(COLS),
        height: 1.0 / f64::from(ROWS),
    }
}

/// The square at a point of the board given as fractions of its width and height, or
/// `None` outside the board.
pub fn square_at(point: Point, flipped: bool) -> Option<u8> {
    if !(0.0..1.0).contains(&point.x) || !(0.0..1.0).contains(&point.y) {
        return None;
    }
    let cell = (point.y * f64::from(ROWS)) as u32 * COLS + (point.x * f64::from(COLS)) as u32;
    // A point exactly on the right or bottom edge lands one past the last cell.
    (cell < u32::from(SQUARES)).then(|| display_cell(cell as u8, flipped))
}

/// The square the cursor reaches by moving one step from `square`.
pub fn stepped(square: u8, step: Step, flipped: bool) -> u8 {
    let cell = u32::from(display_cell(square, flipped));
    let (row, column) = (cell / COLS, cell % COLS);
    let (row, column) = match step {
        Step::Up => (row.saturating_sub(1), column),
        Step::Down => ((row + 1).min(ROWS - 1), column),
        Step::Left => (row, column.saturating_sub(1)),
        Step::Right => (row, (column + 1).min(COLS - 1)),
    };
    display_cell((row * COLS + column) as u8, flipped)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }
    /// The point in the middle of a cell.
    fn centre(square: u8, flipped: bool) -> Point {
        let rect = cell(square, flipped);
        Point { x: rect.x + rect.width / 2.0, y: rect.y + rect.height / 2.0 }
    }

    #[test]
    fn every_cell_is_a_seventh_wide_and_a_ninth_tall() {
        for square in 0..63u8 {
            for flipped in [false, true] {
                let rect = cell(square, flipped);
                assert!(near(rect.width, 1.0 / 7.0), "{square} {flipped}");
                assert!(near(rect.height, 1.0 / 9.0));
                assert!((0.0..1.0).contains(&rect.x) && (0.0..1.0).contains(&rect.y));
                assert!(rect.x + rect.width <= 1.0 + 1e-9 && rect.y + rect.height <= 1.0 + 1e-9);
            }
        }
        // Unflipped, square 0 is the top-left cell and 62 the bottom-right.
        assert_eq!(cell(0, false), Rect { x: 0.0, y: 0.0, width: 1.0 / 7.0, height: 1.0 / 9.0 });
        assert!(near(cell(62, false).x, 6.0 / 7.0) && near(cell(62, false).y, 8.0 / 9.0));
    }

    #[test]
    fn pointer_mapping_round_trips_in_both_orientations() {
        for square in 0..63u8 {
            for flipped in [false, true] {
                // The centre of a square's own cell maps back to that square.
                assert_eq!(square_at(centre(square, flipped), flipped), Some(square));
                // The cell's top-left corner belongs to it too.
                let rect = cell(square, flipped);
                let corner = Point { x: rect.x + 1e-6, y: rect.y + 1e-6 };
                assert_eq!(square_at(corner, flipped), Some(square), "square {square}, flipped {flipped}");
            }
        }
    }

    #[test]
    fn flipping_moves_every_square_to_the_opposite_cell() {
        // Square 0 is the top left unflipped and the bottom right flipped; 62 the reverse.
        for (square, unflipped, flipped) in [(0u8, Point { x: 0.07, y: 0.05 }, Point { x: 0.93, y: 0.95 }), (62, Point { x: 0.93, y: 0.95 }, Point { x: 0.07, y: 0.05 })] {
            assert_eq!(square_at(unflipped, false), Some(square));
            assert_eq!(square_at(flipped, true), Some(square));
            assert_eq!(square_at(unflipped, true), Some(62 - square));
            assert_eq!(square_at(flipped, false), Some(62 - square));
        }
        // A point maps to the same *display* cell either way: the mapping changes together.
        for square in 0..63u8 {
            let shown = centre(square, true);
            assert_eq!(square_at(shown, false), Some(display_cell(square, true)));
        }
        // Flipping twice is the identity.
        assert_eq!(display_cell(display_cell(17, true), true), 17);
    }

    #[test]
    fn points_outside_the_board_belong_to_no_square() {
        for point in [
            Point { x: -0.01, y: 0.5 },
            Point { x: 1.0, y: 0.5 },
            Point { x: 0.5, y: -0.5 },
            Point { x: 0.5, y: 1.0 },
            Point { x: f64::NAN, y: 0.5 },
        ] {
            assert_eq!(square_at(point, false), None);
            assert_eq!(square_at(point, true), None);
        }
        // The very last pixel column and row are still on the board.
        assert_eq!(square_at(Point { x: 0.9999, y: 0.9999 }, false), Some(62));
        assert_eq!(square_at(Point { x: 0.9999, y: 0.9999 }, true), Some(0));
    }

    #[test]
    fn the_cursor_moves_on_screen_whichever_way_the_board_faces() {
        // Unflipped: down increases the square by a row.
        assert_eq!(stepped(0, Step::Down, false), 7);
        assert_eq!(stepped(7, Step::Up, false), 0);
        assert_eq!(stepped(0, Step::Right, false), 1);
        assert_eq!(stepped(1, Step::Left, false), 0);
        // Flipped: "down" on screen is towards square 0.
        assert_eq!(stepped(62, Step::Down, true), 55);
        assert_eq!(stepped(0, Step::Up, true), 7);
        assert_eq!(stepped(0, Step::Left, true), 1);
        // The cursor stops at the edges instead of wrapping.
        assert_eq!(stepped(0, Step::Up, false), 0);
        assert_eq!(stepped(0, Step::Left, false), 0);
        assert_eq!(stepped(6, Step::Right, false), 6);
        assert_eq!(stepped(62, Step::Down, false), 62);
        assert_eq!(stepped(56, Step::Left, false), 56);
    }

    #[test]
    fn a_move_is_drawn_from_its_source_cell_to_its_destination_cell() {
        // The elephant's opening move 42 -> 35 is one cell up unflipped, one cell down flipped.
        let (from, to) = (centre(42, false), centre(35, false));
        assert!(near(from.x, to.x) && to.y < from.y);
        let (from, to) = (centre(42, true), centre(35, true));
        assert!(near(from.x, to.x) && to.y > from.y);
    }
}
