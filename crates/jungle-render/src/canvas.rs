//! An RGBA8 pixel buffer with straight (not premultiplied) alpha.

/// Red, green, blue and alpha, each from 0 to 1. Colours are straight alpha.
pub type Rgba = [f32; 4];

#[derive(Clone, Debug, PartialEq)]
pub struct Canvas {
    pub width: u32,
    pub height: u32,
    /// Four bytes per pixel, top row first, with no row padding.
    pub pixels: Vec<u8>,
}
impl Canvas {
    /// A fully transparent canvas.
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            pixels: vec![0; (width * height * 4) as usize],
        }
    }
    /// A canvas filled with one opaque or transparent colour.
    pub fn filled(width: u32, height: u32, color: Rgba) -> Self {
        let mut canvas = Self::new(width, height);
        canvas.fill_all(color);
        canvas
    }
    pub fn fill_all(&mut self, color: Rgba) {
        let [r, g, b, a] = to_bytes(color);
        // A row of the colour, copied over each row of the canvas.
        let row: Vec<u8> = [r, g, b, a].into_iter().cycle().take(self.width as usize * 4).collect();
        for line in self.pixels.chunks_exact_mut(row.len()) {
            line.copy_from_slice(&row);
        }
    }
    /// Replaces a rectangle with `color`, alpha included. The rectangle has its
    /// top-left corner at (`x`, `y`); whatever lies outside the canvas is cut off.
    pub fn fill_rect(&mut self, x: i32, y: i32, width: u32, height: u32, color: Rgba) {
        let (left, top) = (x.max(0), y.max(0));
        let right = x.saturating_add(width as i32).min(self.width as i32);
        let bottom = y.saturating_add(height as i32).min(self.height as i32);
        if left >= right || top >= bottom {
            return;
        }
        let pattern = to_bytes(color);
        for row in top..bottom {
            let start = (row as usize * self.width as usize + left as usize) * 4;
            let end = (row as usize * self.width as usize + right as usize) * 4;
            for pixel in self.pixels[start..end].chunks_exact_mut(4) {
                pixel.copy_from_slice(&pattern);
            }
        }
    }
    /// The pixel at (`x`, `y`), or `None` outside the canvas.
    pub fn get(&self, x: i32, y: i32) -> Option<[u8; 4]> {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return None;
        }
        let index = (y as u32 * self.width + x as u32) as usize * 4;
        Some(
            self.pixels[index..index + 4]
                .try_into()
                .expect("four bytes"),
        )
    }
    /// Composites `color` over the pixel at (`x`, `y`). Pixels outside are ignored.
    #[inline]
    pub fn blend(&mut self, x: i32, y: i32, color: Rgba) {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return;
        }
        let index = (y as u32 * self.width + x as u32) as usize * 4;
        let pixel = &mut self.pixels[index..index + 4];
        let blended = over(color, pixel.try_into().expect("four bytes"));
        pixel.copy_from_slice(&blended);
    }
    /// Composites `sprite` with its top-left corner at (`x`, `y`).
    ///
    /// Most pixels of most sprites are either fully opaque or fully transparent, and
    /// neither needs the blend: over an opaque pixel the "over" operator returns the
    /// pixel itself, and over a transparent one it returns what is beneath. So those are
    /// copied or skipped, a row that is opaque all the way is copied whole, and only the
    /// soft edges of a sprite are blended. The result is the same byte for byte.
    pub fn blit(&mut self, sprite: &Canvas, x: i32, y: i32) {
        let width = sprite.width as i32;
        let height = sprite.height as i32;
        let left = x.max(0);
        let top = y.max(0);
        let right = x.saturating_add(width).min(self.width as i32);
        let bottom = y.saturating_add(height).min(self.height as i32);
        if left >= right || top >= bottom {
            return;
        }
        let span = (right - left) as usize * 4;
        for row in top..bottom {
            let source = ((row - y) as usize * sprite.width as usize + (left - x) as usize) * 4;
            let target = (row as usize * self.width as usize + left as usize) * 4;
            let from = &sprite.pixels[source..source + span];
            let into = &mut self.pixels[target..target + span];
            if from.chunks_exact(4).all(|pixel| pixel[3] == 255) {
                into.copy_from_slice(from);
                continue;
            }
            for (pixel, under) in from.chunks_exact(4).zip(into.chunks_exact_mut(4)) {
                match pixel[3] {
                    255 => under.copy_from_slice(pixel),
                    0 => {}
                    _ => {
                        let colour = from_bytes(pixel.try_into().expect("four bytes"));
                        let beneath = under.try_into().expect("four bytes");
                        under.copy_from_slice(&over(colour, beneath));
                    }
                }
            }
        }
    }
    /// The four channels of every pixel as floats from 0 to 1.
    pub fn colors(&self) -> impl Iterator<Item = Rgba> + '_ {
        self.pixels
            .chunks_exact(4)
            .map(|pixel| from_bytes(pixel.try_into().expect("four bytes")))
    }
}

/// Converts a colour with components from 0 to 1 to four bytes.
#[inline]
pub fn to_bytes(color: Rgba) -> [u8; 4] {
    let mut out = [0u8; 4];
    for (byte, channel) in out.iter_mut().zip(color) {
        *byte = (channel.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    }
    out
}
/// Converts four bytes to a colour with components from 0 to 1.
#[inline]
pub fn from_bytes(bytes: [u8; 4]) -> Rgba {
    bytes.map(|byte| byte as f32 / 255.0)
}
/// Parses `#rrggbb` or `#rrggbbaa`.
pub fn hex(text: &str) -> Rgba {
    let digits = text.trim_start_matches('#');
    let channel = |from: usize| {
        u8::from_str_radix(&digits[from..from + 2], 16)
            .unwrap_or_else(|_| panic!("not a hex colour: {text}"))
    };
    match digits.len() {
        6 => [
            channel(0) as f32 / 255.0,
            channel(2) as f32 / 255.0,
            channel(4) as f32 / 255.0,
            1.0,
        ],
        8 => [
            channel(0) as f32 / 255.0,
            channel(2) as f32 / 255.0,
            channel(4) as f32 / 255.0,
            channel(6) as f32 / 255.0,
        ],
        _ => panic!("not a hex colour: {text}"),
    }
}
/// A colour at an opacity from 0 to 1, replacing whatever alpha it had.
pub fn with_alpha(mut color: Rgba, alpha: f32) -> Rgba {
    color[3] = alpha;
    color
}
/// Blends two colours in proportion `t` from 0 (`a`) to 1 (`b`).
pub fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let t = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
        a[3] + (b[3] - a[3]) * t,
    ]
}
/// The "over" operator for two straight-alpha colours: `src` over `dst`.
#[inline]
pub fn over(src: Rgba, dst: [u8; 4]) -> [u8; 4] {
    let dst = from_bytes(dst);
    let out_alpha = src[3] + dst[3] * (1.0 - src[3]);
    let mut out = [0f32; 4];
    for channel in 0..3 {
        let numer = src[channel] * src[3] + dst[channel] * dst[3] * (1.0 - src[3]);
        out[channel] = if out_alpha > 0.0 {
            numer / out_alpha
        } else {
            0.0
        };
    }
    out[3] = out_alpha;
    to_bytes(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_canvas_is_transparent_and_a_filled_one_is_not() {
        let canvas = Canvas::new(3, 2);
        assert_eq!(canvas.pixels.len(), 24);
        assert_eq!(canvas.get(2, 1), Some([0, 0, 0, 0]));
        assert_eq!(canvas.get(3, 1), None);
        assert_eq!(canvas.get(-1, 0), None);
        let canvas = Canvas::filled(3, 2, hex("#ff8000"));
        assert_eq!(canvas.get(0, 0), Some([255, 128, 0, 255]));
    }

    #[test]
    fn blending_an_opaque_colour_replaces_the_pixel() {
        let mut canvas = Canvas::new(1, 1);
        canvas.blend(0, 0, [1.0, 0.0, 0.0, 1.0]);
        assert_eq!(canvas.get(0, 0), Some([255, 0, 0, 255]));
        canvas.blend(0, 0, [0.0, 0.0, 1.0, 0.5]);
        assert_eq!(canvas.get(0, 0), Some([128, 0, 128, 255]));
        // Outside the canvas nothing happens.
        canvas.blend(5, 5, [1.0; 4]);
        assert_eq!(canvas.get(0, 0), Some([128, 0, 128, 255]));
    }

    #[test]
    fn compositing_transparent_layers_over_each_other_builds_opaque_colour() {
        let mut canvas = Canvas::new(1, 1);
        canvas.blend(0, 0, [1.0, 0.0, 0.0, 0.5]);
        assert_eq!(canvas.get(0, 0), Some([255, 0, 0, 128]));
        canvas.blend(0, 0, [0.0, 0.0, 1.0, 0.5]);
        // Half blue over half red. The upper layer weighs twice as much as the lower
        // one, so the result is a three-quarter opaque blue-violet.
        assert_eq!(canvas.get(0, 0), Some([85, 0, 170, 192]));
    }

    #[test]
    fn blitting_respects_transparent_pixels_and_clips_at_the_edges() {
        let mut sprite = Canvas::new(2, 2);
        sprite.blend(0, 0, [1.0, 1.0, 1.0, 1.0]);
        let mut canvas = Canvas::filled(2, 2, hex("#000000"));
        canvas.blit(&sprite, 1, 1);
        assert_eq!(canvas.get(1, 1), Some([255, 255, 255, 255]));
        assert_eq!(canvas.get(0, 0), Some([0, 0, 0, 255]));
        // The same sprite placed so that it hangs over the top-left corner.
        let mut canvas = Canvas::filled(2, 2, hex("#000000"));
        canvas.blit(&sprite, -1, -1);
        assert_eq!(canvas.get(0, 0), Some([0, 0, 0, 255]));
    }

    #[test]
    fn filling_a_rectangle_replaces_pixels_and_clips_to_the_canvas() {
        let mut canvas = Canvas::new(4, 3);
        canvas.blend(1, 1, [0.0, 0.0, 1.0, 0.5]);
        canvas.fill_rect(1, 1, 2, 2, hex("#ff8000"));
        assert_eq!(
            canvas.get(1, 1),
            Some([255, 128, 0, 255]),
            "alpha is replaced, not blended"
        );
        assert_eq!(canvas.get(2, 2), Some([255, 128, 0, 255]));
        assert_eq!(canvas.get(0, 1), Some([0, 0, 0, 0]));
        assert_eq!(canvas.get(3, 1), Some([0, 0, 0, 0]));
        assert_eq!(canvas.get(1, 0), Some([0, 0, 0, 0]));
        // A rectangle hanging over the left and bottom edges paints only column 0 of
        // row 2: it spans x from -2 to 0 and reaches below the canvas.
        canvas.fill_rect(-2, 2, 3, 5, hex("#00ff00"));
        assert_eq!(canvas.get(0, 2), Some([0, 255, 0, 255]));
        assert_eq!(canvas.get(1, 2), Some([255, 128, 0, 255]));
        assert_eq!(canvas.get(2, 2), Some([255, 128, 0, 255]));
        // Entirely outside, or absurdly large: nothing happens.
        canvas.fill_rect(10, 10, 4, 4, hex("#ffffff"));
        canvas.fill_rect(i32::MAX - 1, 0, 50, 50, hex("#ffffff"));
        canvas.fill_rect(0, 0, 0, 5, hex("#ffffff"));
        assert_eq!(canvas.get(0, 2), Some([0, 255, 0, 255]));
        assert_eq!(canvas.get(1, 1), Some([255, 128, 0, 255]));
    }

    #[test]
    fn blitting_far_outside_is_harmless() {
        let sprite = Canvas::filled(2, 2, hex("#ffffff"));
        let mut canvas = Canvas::new(2, 2);
        canvas.blit(&sprite, 100, 0);
        canvas.blit(&sprite, -100, 0);
        canvas.blit(&sprite, i32::MAX - 1, 0);
        assert_eq!(canvas.get(0, 0), Some([0, 0, 0, 0]));
    }

    #[test]
    fn the_quick_copy_blends_exactly_as_blending_every_pixel_does() {
        // A sprite that holds every alpha there is, placed over a canvas of many
        // colours and hanging over its top-left corner.
        const WIDTH: u32 = 64;
        const HEIGHT: u32 = 8;
        let mut sprite = Canvas::new(WIDTH, HEIGHT);
        for (index, pixel) in sprite.pixels.chunks_exact_mut(4).enumerate() {
            pixel.copy_from_slice(&[index as u8, (index * 3) as u8, (index * 7) as u8, index as u8]);
        }
        const UNDER_WIDTH: u32 = 40;
        const UNDER_HEIGHT: u32 = 12;
        let mut under = Canvas::new(UNDER_WIDTH, UNDER_HEIGHT);
        for (index, pixel) in under.pixels.chunks_exact_mut(4).enumerate() {
            pixel.copy_from_slice(&[(index * 5) as u8, (index * 11) as u8, (index * 13) as u8, 255]);
        }
        let (x, y) = (-7_i32, -3_i32);
        let mut quick = under.clone();
        quick.blit(&sprite, x, y);
        // The same, the long way: each pixel on its own, blended whatever its alpha.
        let mut slow = under;
        for row in 0..HEIGHT as i32 {
            for column in 0..WIDTH as i32 {
                let (target_x, target_y) = (column + x, row + y);
                if target_x < 0 || target_y < 0 || target_x >= UNDER_WIDTH as i32 || target_y >= UNDER_HEIGHT as i32 {
                    continue;
                }
                let source = (row as usize * WIDTH as usize + column as usize) * 4;
                let target = (target_y as usize * UNDER_WIDTH as usize + target_x as usize) * 4;
                let colour = from_bytes(sprite.pixels[source..source + 4].try_into().expect("four bytes"));
                let beneath = slow.pixels[target..target + 4].try_into().expect("four bytes");
                slow.pixels[target..target + 4].copy_from_slice(&over(colour, beneath));
            }
        }
        assert_eq!(quick.pixels, slow.pixels);
    }

    #[test]
    fn filling_whole_leaves_every_pixel_the_colour() {
        let canvas = Canvas::filled(7, 5, hex("#10203040"));
        assert_eq!(canvas.pixels.len(), 7 * 5 * 4);
        assert!(canvas.pixels.chunks_exact(4).all(|pixel| pixel == [0x10, 0x20, 0x30, 0x40]));
        let mut canvas = Canvas::filled(3, 1, hex("#ffffff"));
        canvas.fill_all(hex("#00000000"));
        assert!(canvas.pixels.chunks_exact(4).all(|pixel| pixel == [0, 0, 0, 0]));
    }

    #[test]
    fn hex_colours_parse_with_and_without_alpha() {
        assert_eq!(hex("#010203"), [1.0 / 255.0, 2.0 / 255.0, 3.0 / 255.0, 1.0]);
        assert_eq!(hex("#00000080"), [0.0, 0.0, 0.0, 128.0 / 255.0]);
        assert_eq!(to_bytes(hex("#ffffffff")), [255, 255, 255, 255]);
    }

    #[test]
    fn mixing_and_alpha_helpers_behave() {
        assert_eq!(
            mix([0.0, 0.0, 0.0, 1.0], [1.0, 1.0, 1.0, 1.0], 0.25),
            [0.25, 0.25, 0.25, 1.0]
        );
        assert_eq!(mix([0.0; 4], [1.0; 4], 2.0), [1.0; 4], "clamped");
        assert_eq!(
            with_alpha([0.5, 0.5, 0.5, 1.0], 0.25),
            [0.5, 0.5, 0.5, 0.25]
        );
    }
}
