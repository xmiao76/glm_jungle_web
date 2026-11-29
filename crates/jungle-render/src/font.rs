//! A hand-drawn 5×7 pixel font for the labels inside the board.
//!
//! The font is original and covers capital letters, digits and a few marks. Lower-case
//! letters are drawn as capitals. Glyphs scale by whole numbers, so they stay crisp.
use crate::canvas::{Canvas, Rgba};

/// Width of a glyph in font pixels.
pub const GLYPH_WIDTH: u32 = 5;
/// Height of a glyph in font pixels.
pub const GLYPH_HEIGHT: u32 = 7;
/// Font pixels from the start of one glyph to the start of the next: one column of air.
pub const ADVANCE: u32 = 6;

/// The seven rows of a glyph, top first. Bit 4 is the leftmost column.
pub fn glyph(character: char) -> [u8; 7] {
    match character {
        'A' => [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'B' => [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E],
        'C' => [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E],
        'D' => [0x1E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x1E],
        'E' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F],
        'F' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x10],
        'G' => [0x0E, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0F],
        'H' => [0x11, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'I' => [0x0E, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0E],
        'J' => [0x07, 0x02, 0x02, 0x02, 0x02, 0x12, 0x0C],
        'K' => [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11],
        'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F],
        'M' => [0x11, 0x1B, 0x15, 0x15, 0x11, 0x11, 0x11],
        'N' => [0x11, 0x19, 0x15, 0x13, 0x11, 0x11, 0x11],
        'O' => [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'P' => [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10],
        'Q' => [0x0E, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0D],
        'R' => [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11],
        'S' => [0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E],
        'T' => [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        'U' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'V' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x0A, 0x04],
        'W' => [0x11, 0x11, 0x11, 0x15, 0x15, 0x1B, 0x11],
        'X' => [0x11, 0x11, 0x0A, 0x04, 0x0A, 0x11, 0x11],
        'Y' => [0x11, 0x11, 0x0A, 0x04, 0x04, 0x04, 0x04],
        'Z' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1F],
        '0' => [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E],
        '1' => [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E],
        '2' => [0x0E, 0x11, 0x01, 0x02, 0x04, 0x08, 0x1F],
        '3' => [0x1F, 0x02, 0x04, 0x02, 0x01, 0x11, 0x0E],
        '4' => [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02],
        '5' => [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E],
        '6' => [0x06, 0x08, 0x10, 0x1E, 0x11, 0x11, 0x0E],
        '7' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
        '8' => [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E],
        '9' => [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x02, 0x0C],
        '-' | '−' => [0, 0, 0, 0x1F, 0, 0, 0],
        '.' => [0, 0, 0, 0, 0, 0x0C, 0x0C],
        ',' => [0, 0, 0, 0, 0x0C, 0x04, 0x08],
        ':' => [0, 0x0C, 0x0C, 0, 0x0C, 0x0C, 0],
        '!' => [0x04, 0x04, 0x04, 0x04, 0x04, 0, 0x04],
        '?' => [0x0E, 0x11, 0x01, 0x02, 0x04, 0, 0x04],
        '/' => [0x01, 0x01, 0x02, 0x04, 0x08, 0x10, 0x10],
        '+' => [0, 0x04, 0x04, 0x1F, 0x04, 0x04, 0],
        '\'' => [0x04, 0x04, 0x08, 0, 0, 0, 0],
        ' ' => [0; 7],
        // Anything else shows as a question mark, so a missing glyph is never invisible.
        other if other.is_ascii_lowercase() => glyph(other.to_ascii_uppercase()),
        _ => glyph('?'),
    }
}

/// Width of `text` in pixels when drawn at `scale`.
pub fn width(text: &str, scale: u32) -> u32 {
    let glyphs = text.chars().count() as u32;
    if glyphs == 0 {
        0
    } else {
        (glyphs * ADVANCE - 1) * scale
    }
}
/// Height of a line of text in pixels at `scale`.
pub fn height(scale: u32) -> u32 {
    GLYPH_HEIGHT * scale
}

/// Draws `text` with its top-left corner at (`x`, `y`).
pub fn draw(canvas: &mut Canvas, text: &str, x: i32, y: i32, scale: u32, color: Rgba) {
    let scale = scale.max(1);
    let mut pen = x;
    for character in text.chars() {
        for (row, bits) in glyph(character).iter().enumerate() {
            for column in 0..GLYPH_WIDTH {
                if bits & (1 << (GLYPH_WIDTH - 1 - column)) != 0 {
                    for dy in 0..scale {
                        for dx in 0..scale {
                            canvas.blend(
                                pen + (column * scale + dx) as i32,
                                y + (row as u32 * scale + dy) as i32,
                                color,
                            );
                        }
                    }
                }
            }
        }
        pen += (ADVANCE * scale) as i32;
    }
}
/// Draws `text` over a copy of itself offset by one font pixel down and right, which
/// keeps the glyphs readable on any background.
pub fn draw_shadowed(
    canvas: &mut Canvas,
    text: &str,
    x: i32,
    y: i32,
    scale: u32,
    color: Rgba,
    shadow: Rgba,
) {
    let offset = scale.max(1) as i32;
    draw(canvas, text, x + offset, y + offset, scale, shadow);
    draw(canvas, text, x, y, scale, color);
}
/// Draws `text` horizontally centred on `center_x`.
pub fn draw_centered(
    canvas: &mut Canvas,
    text: &str,
    center_x: i32,
    y: i32,
    scale: u32,
    color: Rgba,
    shadow: Rgba,
) {
    let x = center_x - width(text, scale.max(1)) as i32 / 2;
    draw_shadowed(canvas, text, x, y, scale, color, shadow);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::hex;

    #[test]
    fn every_label_the_game_uses_has_glyphs() {
        let labels = "RAT CAT DOG WOLF LEOPARD TIGER LION ELEPHANT DEN RED BLUE WINS DRAW \
                      ELIMINATION IMMOBILIZATION REPETITION NO-CAPTURE 0123456789";
        for character in labels
            .chars()
            .filter(|character| *character != '?' && *character != ' ')
        {
            assert_ne!(glyph(character), glyph('?'), "{character:?} has no glyph");
        }
    }

    #[test]
    fn lower_case_letters_draw_as_capitals_and_unknown_signs_as_questions() {
        assert_eq!(glyph('e'), glyph('E'));
        assert_eq!(glyph('é'), glyph('?'));
        assert_eq!(glyph('#'), glyph('?'));
    }

    #[test]
    fn widths_and_heights_follow_the_glyph_grid() {
        assert_eq!(width("", 1), 0);
        assert_eq!(width("E", 1), 5);
        assert_eq!(width("DEN", 1), 17);
        assert_eq!(width("ELEPHANT", 1), 47);
        assert_eq!(width("ELEPHANT", 2), 94);
        assert_eq!(height(1), 7);
        assert_eq!(height(3), 21);
    }

    #[test]
    fn drawing_places_ink_only_where_the_glyph_has_it() {
        let mut canvas = Canvas::new(8, 8);
        draw(&mut canvas, "I", 1, 0, 1, hex("#ffffff"));
        // 'I' is three pixels wide: its bars run from x=2 to x=4 and its stem is x=3.
        assert_eq!(canvas.get(2, 0), Some([255, 255, 255, 255]));
        assert_eq!(canvas.get(4, 0), Some([255, 255, 255, 255]));
        assert_eq!(canvas.get(5, 0), Some([0, 0, 0, 0]));
        assert_eq!(canvas.get(1, 0), Some([0, 0, 0, 0]));
        assert_eq!(canvas.get(3, 3), Some([255, 255, 255, 255]));
        assert_eq!(canvas.get(4, 3), Some([0, 0, 0, 0]));
        // Top bar, five stem pixels, bottom bar.
        let ink = canvas.colors().filter(|color| color[3] > 0.5).count();
        assert_eq!(ink, 3 + 5 + 3);
    }

    #[test]
    fn scaling_multiplies_every_font_pixel() {
        let mut canvas = Canvas::new(16, 16);
        draw(&mut canvas, "I", 0, 0, 2, hex("#ffffff"));
        assert_eq!(canvas.get(2, 0), Some([255, 255, 255, 255]));
        assert_eq!(canvas.get(3, 1), Some([255, 255, 255, 255]));
        // The bottom bar occupies font columns 1 to 3, which is pixels 2 to 7.
        assert_eq!(canvas.get(7, 13), Some([255, 255, 255, 255]));
        assert_eq!(canvas.get(8, 13), Some([0, 0, 0, 0]));
        assert_eq!(canvas.get(10, 0), Some([0, 0, 0, 0]));
    }

    #[test]
    fn a_shadowed_line_draws_the_shadow_below_and_right_of_the_text() {
        let mut canvas = Canvas::new(12, 12);
        draw_shadowed(&mut canvas, "I", 1, 1, 1, hex("#ffffff"), hex("#000000"));
        // Top-left of the glyph is white. The shadow's top bar is one pixel lower and
        // wider to the right, so the pixel right of the stem on that row is black.
        assert_eq!(canvas.get(2, 1), Some([255, 255, 255, 255]));
        assert_eq!(canvas.get(4, 2), Some([0, 0, 0, 255]));
        assert_eq!(canvas.get(2, 2), Some([0, 0, 0, 0]));
    }

    #[test]
    fn centred_text_is_symmetric_around_the_centre() {
        let mut canvas = Canvas::new(40, 8);
        draw_centered(&mut canvas, "DEN", 20, 0, 1, hex("#ffffff"), hex("#000000"));
        // The top row holds only the text itself; the shadow starts one row lower.
        let inked = |x: i32| canvas.get(x, 0).unwrap()[3] > 0;
        let left = (0..40).find(|x| inked(*x)).unwrap();
        let right = (0..40).rev().find(|x| inked(*x)).unwrap();
        // 'DEN' is 17 pixels wide and starts at 20 - 8 = 12. The top row of 'D'
        // begins in its first column and 'N' ends in its fifth.
        assert_eq!((left, right), (12, 28));
    }
}
