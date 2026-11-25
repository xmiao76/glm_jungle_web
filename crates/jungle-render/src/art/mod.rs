//! Sprites: everything that is drawn once and then copied into frames.
mod animals;
mod pieces;
mod tiles;

use crate::canvas::{Canvas, Rgba, with_alpha};
use crate::sdf::{Paint, Point, Shape, fill, fill_opacity, glow, shadow, stroke};
use crate::theme::Theme;
use crate::{Animal, CELL, Piece, Side, Terrain, font};

/// Pure white and black, used for light, shade and outlines.
pub(crate) const WHITE: Rgba = [1.0, 1.0, 1.0, 1.0];
pub(crate) const BLACK: Rgba = [0.0, 0.0, 0.0, 1.0];

/// A stable pseudo-random value from 0 to 1 for whole-number coordinates.
pub(crate) fn hash01(x: u32, y: u32, seed: u32) -> f32 {
    let mut h = x.wrapping_mul(374_761_393)
        ^ y.wrapping_mul(668_265_263)
        ^ seed.wrapping_mul(2_246_822_519);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h ^ (h >> 16)) & 0xFFFF) as f32 / 65_535.0
}

/// Draws in the logical pixels of a 64-pixel cell, multiplying every coordinate by the
/// renderer's scale so that one drawing routine serves every size.
pub(crate) struct Pen<'a> {
    canvas: &'a mut Canvas,
    theme: &'a Theme,
    scale: f32,
}
impl<'a> Pen<'a> {
    pub fn new(canvas: &'a mut Canvas, scale: u32, theme: &'a Theme) -> Self {
        Self {
            canvas,
            theme,
            scale: scale as f32,
        }
    }
    /// A one-cell sprite drawn by `draw`.
    pub fn sprite(theme: &'a Theme, scale: u32, draw: impl FnOnce(&mut Pen<'_>)) -> Canvas {
        let size = CELL * scale;
        let mut canvas = Canvas::new(size, size);
        draw(&mut Pen::new(&mut canvas, scale, theme));
        canvas
    }
    /// The palette the pen draws with.
    pub fn theme(&self) -> &'a Theme {
        self.theme
    }
    /// Fills the whole canvas with one colour.
    pub fn clear_to(&mut self, color: Rgba) {
        self.canvas.fill_all(color);
    }
    /// Varies the brightness of every pixel a little, which gives a surface some grain.
    pub fn grain(&mut self, strength: f32, seed: u32) {
        for y in 0..self.canvas.height {
            for x in 0..self.canvas.width {
                let n = hash01(x, y, seed) - 0.5;
                let color = if n >= 0.0 { WHITE } else { BLACK };
                self.canvas.blend(
                    x as i32,
                    y as i32,
                    with_alpha(color, n.abs() * 2.0 * strength),
                );
            }
        }
    }

    fn at(&self, x: f32, y: f32) -> Point {
        Point::new(x * self.scale, y * self.scale)
    }
    fn len(&self, value: f32) -> f32 {
        value * self.scale
    }

    pub fn disc(&self, x: f32, y: f32, r: f32) -> Shape {
        Shape::circle(self.at(x, y), self.len(r))
    }
    pub fn ellipse(&self, x: f32, y: f32, rx: f32, ry: f32) -> Shape {
        Shape::ellipse(self.at(x, y), self.len(rx), self.len(ry))
    }
    /// A rounded rectangle from its top-left corner.
    pub fn round_rect(&self, x: f32, y: f32, w: f32, h: f32, r: f32) -> Shape {
        Shape::round_rect(
            self.at(x + w / 2.0, y + h / 2.0),
            self.len(w),
            self.len(h),
            self.len(r),
        )
    }
    pub fn capsule(&self, a: (f32, f32), b: (f32, f32), r: f32) -> Shape {
        Shape::capsule(self.at(a.0, a.1), self.at(b.0, b.1), self.len(r))
    }
    pub fn polygon(&self, points: &[(f32, f32)]) -> Shape {
        Shape::Polygon(points.iter().map(|&(x, y)| self.at(x, y)).collect())
    }

    pub fn fill(&mut self, shape: &Shape, paint: &Paint) {
        fill(self.canvas, shape, paint);
    }
    pub fn fill_color(&mut self, shape: &Shape, color: Rgba) {
        fill(self.canvas, shape, &Paint::Flat(color));
    }
    pub fn fill_alpha(&mut self, shape: &Shape, color: Rgba, alpha: f32) {
        fill_opacity(self.canvas, shape, &Paint::Flat(color), alpha);
    }
    pub fn stroke(&mut self, shape: &Shape, width: f32, paint: &Paint) {
        stroke(self.canvas, shape, self.len(width), paint);
    }
    pub fn stroke_color(&mut self, shape: &Shape, width: f32, color: Rgba) {
        stroke(self.canvas, shape, self.len(width), &Paint::Flat(color));
    }
    pub fn glow(&mut self, shape: &Shape, softness: f32, color: Rgba, strength: f32) {
        glow(self.canvas, shape, self.len(softness), color, strength);
    }
    /// A drop shadow in the theme's shadow colour.
    pub fn shadow(&mut self, shape: &Shape, dx: f32, dy: f32, blur: f32, strength: f32) {
        shadow(
            self.canvas,
            shape,
            self.len(dx),
            self.len(dy),
            self.len(blur),
            self.theme.shadow,
            strength,
        );
    }
    pub fn linear(&self, from: (f32, f32), to: (f32, f32), stops: Vec<(f32, Rgba)>) -> Paint {
        Paint::linear(self.at(from.0, from.1), self.at(to.0, to.1), stops)
    }
    pub fn radial(&self, center: (f32, f32), radius: f32, stops: Vec<(f32, Rgba)>) -> Paint {
        Paint::radial(self.at(center.0, center.1), self.len(radius), stops)
    }
    /// Width of `text` in logical pixels. `font_scale` counts font pixels per logical pixel.
    pub fn text_width(&self, text: &str, font_scale: u32) -> f32 {
        font::width(text, font_scale.max(1) * self.scale as u32) as f32 / self.scale
    }
    /// Draws text with its top-left corner at (`x`, `y`), over a shadow one font pixel
    /// down and to the right.
    pub fn text(&mut self, text: &str, x: f32, y: f32, font_scale: u32, color: Rgba, shadow: Rgba) {
        font::draw_shadowed(
            self.canvas,
            text,
            (x * self.scale).round() as i32,
            (y * self.scale).round() as i32,
            font_scale.max(1) * self.scale as u32,
            color,
            shadow,
        );
    }
    /// Draws text centred horizontally on `center_x`.
    pub fn text_centered(
        &mut self,
        text: &str,
        center_x: f32,
        top: f32,
        font_scale: u32,
        color: Rgba,
        shadow: Rgba,
    ) {
        let x = center_x - self.text_width(text, font_scale) / 2.0;
        self.text(text, x, top, font_scale, color, shadow);
    }
}

/// Every sprite a frame is assembled from, at one scale.
#[derive(Clone, Debug, PartialEq)]
pub struct Sprites {
    pub scale: u32,
    /// Land in its two shades, by the parity of the square.
    pub land: [Canvas; 2],
    pub water: [Canvas; 2],
    pub trap: Canvas,
    /// Dens in the order Red, Blue.
    pub den: [Canvas; 2],
    /// Pieces by side, then animal.
    pub pieces: [[Canvas; 8]; 2],
    /// The ring around the selected piece.
    pub selection: Canvas,
    /// The paw print on a square a selected piece can move to.
    pub quiet: Canvas,
    /// The claw marks on a square a selected piece can capture on.
    pub capture: Canvas,
}
impl Sprites {
    /// Draws every sprite once.
    pub fn render(theme: &Theme, scale: u32) -> Self {
        let tokens = |side: Side| {
            Animal::ALL.map(|animal| {
                Pen::sprite(theme, scale, |pen| {
                    pieces::token(pen, Piece { side, animal })
                })
            })
        };
        Self {
            scale,
            land: [
                Pen::sprite(theme, scale, |pen| tiles::land(pen, 0)),
                Pen::sprite(theme, scale, |pen| tiles::land(pen, 1)),
            ],
            water: [
                Pen::sprite(theme, scale, |pen| tiles::water(pen, 0)),
                Pen::sprite(theme, scale, |pen| tiles::water(pen, 1)),
            ],
            trap: Pen::sprite(theme, scale, tiles::trap),
            den: [
                Pen::sprite(theme, scale, |pen| tiles::den(pen, Side::Red)),
                Pen::sprite(theme, scale, |pen| tiles::den(pen, Side::Blue)),
            ],
            pieces: [tokens(Side::Red), tokens(Side::Blue)],
            selection: Pen::sprite(theme, scale, pieces::selection),
            quiet: Pen::sprite(theme, scale, pieces::quiet),
            capture: Pen::sprite(theme, scale, pieces::capture),
        }
    }
    /// The tile for a square; `parity` is true on the darker shade.
    pub fn tile(&self, terrain: Terrain, parity: bool) -> &Canvas {
        let shade = usize::from(parity);
        match terrain {
            Terrain::Land => &self.land[shade],
            Terrain::Water => &self.water[shade],
            Terrain::Trap { .. } => &self.trap,
            Terrain::Den { owner } => &self.den[owner.index()],
        }
    }
    pub fn piece(&self, piece: Piece) -> &Canvas {
        &self.pieces[piece.side.index()][piece.animal.index()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_noise_is_stable_and_spread_out() {
        assert_eq!(hash01(3, 9, 1), hash01(3, 9, 1));
        assert_ne!(hash01(3, 9, 1), hash01(3, 9, 2));
        let mut sum = 0.0;
        for x in 0..64 {
            for y in 0..64 {
                let value = hash01(x, y, 5);
                assert!((0.0..=1.0).contains(&value));
                sum += value;
            }
        }
        assert!(
            (0.45..0.55).contains(&(sum / 4096.0)),
            "mean {}",
            sum / 4096.0
        );
    }

    #[test]
    fn shapes_are_scaled_by_the_pen() {
        let theme = Theme::lantern_jungle();
        let mut canvas = Canvas::new(128, 128);
        let pen = Pen::new(&mut canvas, 2, &theme);
        assert_eq!(
            pen.disc(10.0, 20.0, 3.0),
            Shape::circle(Point::new(20.0, 40.0), 6.0)
        );
        assert_eq!(
            pen.capsule((1.0, 1.0), (3.0, 5.0), 0.5),
            Shape::capsule(Point::new(2.0, 2.0), Point::new(6.0, 10.0), 1.0)
        );
        assert_eq!(
            pen.round_rect(0.0, 0.0, 64.0, 64.0, 4.0),
            Shape::round_rect(Point::new(64.0, 64.0), 128.0, 128.0, 8.0)
        );
        assert_eq!(pen.text_width("ELEPHANT", 1), 47.0);
    }

    #[test]
    fn a_sprite_is_one_cell_at_the_pen_scale() {
        let theme = Theme::lantern_jungle();
        let sprite = Pen::sprite(&theme, 3, |pen| {
            pen.fill_color(&pen.disc(32.0, 32.0, 30.0), WHITE)
        });
        assert_eq!((sprite.width, sprite.height), (192, 192));
        assert_eq!(sprite.get(96, 96), Some([255, 255, 255, 255]));
        assert_eq!(sprite.get(0, 0), Some([0, 0, 0, 0]));
    }

    #[test]
    fn sprites_have_their_cells_size_and_can_be_looked_up() {
        let theme = Theme::lantern_jungle();
        let sprites = Sprites::render(&theme, 1);
        let mut all = Vec::new();
        for canvas in &sprites.land {
            all.push(canvas)
        }
        all.extend(&sprites.water);
        all.push(&sprites.trap);
        all.extend(&sprites.den);
        for side in &sprites.pieces {
            all.extend(side);
        }
        all.push(&sprites.selection);
        all.push(&sprites.quiet);
        all.push(&sprites.capture);
        assert_eq!(all.len(), 2 + 2 + 1 + 2 + 16 + 3);
        for canvas in all {
            assert_eq!((canvas.width, canvas.height), (64, 64));
        }
        let rat = Piece {
            side: Side::Blue,
            animal: Animal::Rat,
        };
        let lion = Piece {
            side: Side::Red,
            animal: Animal::Lion,
        };
        assert_eq!(
            sprites.piece(rat),
            &sprites.pieces[Side::Blue.index()][Animal::Rat.index()]
        );
        assert_eq!(
            sprites.piece(lion),
            &sprites.pieces[Side::Red.index()][Animal::Lion.index()]
        );
        assert_ne!(
            sprites.piece(rat),
            sprites.piece(Piece {
                animal: Animal::Cat,
                ..rat
            })
        );
        assert_eq!(
            sprites.tile(Terrain::Den { owner: Side::Red }, false),
            &sprites.den[0]
        );
        assert_eq!(
            sprites.tile(Terrain::Trap { owner: Side::Blue }, true),
            &sprites.trap
        );
        assert_eq!(sprites.tile(Terrain::Water, true), &sprites.water[1]);
    }

    #[test]
    fn every_piece_sprite_has_a_visible_emblem_and_label() {
        let theme = Theme::lantern_jungle();
        let sprites = Sprites::render(&theme, 1);
        // Cream pixels: the colour of the emblems and of the label text.
        let cream = |canvas: &Canvas, rows: std::ops::Range<usize>| -> usize {
            rows.flat_map(|y| (0..64usize).map(move |x| (x, y)))
                .filter(|&(x, y)| {
                    let color = canvas.get(x as i32, y as i32).expect("inside the sprite");
                    color[3] > 230 && color[0] > 225 && color[1] > 215 && color[2] > 195
                })
                .count()
        };
        for side in &sprites.pieces {
            for piece in side {
                let opaque = piece.colors().filter(|color| color[3] > 0.9).count();
                assert!(opaque > 2000, "{opaque} opaque pixels");
                assert!(cream(piece, 8..40) > 120, "an emblem in the upper part");
                assert!(cream(piece, 43..54) > 20, "a readable label in the band");
            }
        }
        // All eight animals differ on each side.
        for side in &sprites.pieces {
            for (i, a) in side.iter().enumerate() {
                for b in &side[i + 1..] {
                    assert_ne!(a, b);
                }
            }
        }
    }
}
