//! Animal faces for the pieces, drawn from circles, capsules and polygons around the
//! centre of the emblem. Each face is about 32 pixels wide at the base scale.
use super::Pen;
use crate::canvas::{Rgba, mix};

/// Colours an emblem uses: cream for the body and a dark line for details.
#[derive(Clone, Copy)]
pub struct Ink {
    pub body: Rgba,
    pub shade: Rgba,
    pub line: Rgba,
}
impl Ink {
    fn new(pen: &Pen<'_>) -> Self {
        let theme = pen.theme();
        Self {
            body: theme.emblem,
            shade: mix(theme.emblem, theme.emblem_line, 0.30),
            line: theme.emblem_line,
        }
    }
}

/// Draws the face of `animal` centred on (`cx`, `cy`).
pub fn face(pen: &mut Pen<'_>, animal: crate::Animal, cx: f32, cy: f32) {
    let ink = Ink::new(pen);
    let mut face = Face { pen, ink, cx, cy };
    match animal {
        crate::Animal::Rat => face.rat(),
        crate::Animal::Cat => face.cat(),
        crate::Animal::Dog => face.dog(),
        crate::Animal::Wolf => face.wolf(),
        crate::Animal::Leopard => face.leopard(),
        crate::Animal::Tiger => face.tiger(),
        crate::Animal::Lion => face.lion(),
        crate::Animal::Elephant => face.elephant(),
    }
}

/// A pen positioned on one face, with its coordinates relative to the face centre.
struct Face<'a, 'p> {
    pen: &'a mut Pen<'p>,
    ink: Ink,
    cx: f32,
    cy: f32,
}
impl Face<'_, '_> {
    fn disc(&self, x: f32, y: f32, r: f32) -> crate::sdf::Shape {
        self.pen.disc(self.cx + x, self.cy + y, r)
    }
    fn ellipse(&self, x: f32, y: f32, rx: f32, ry: f32) -> crate::sdf::Shape {
        self.pen.ellipse(self.cx + x, self.cy + y, rx, ry)
    }
    fn capsule(&self, a: (f32, f32), b: (f32, f32), r: f32) -> crate::sdf::Shape {
        self.pen.capsule(
            (self.cx + a.0, self.cy + a.1),
            (self.cx + b.0, self.cy + b.1),
            r,
        )
    }
    fn triangle(&self, points: &[(f32, f32)]) -> crate::sdf::Shape {
        let moved: Vec<_> = points
            .iter()
            .map(|&(x, y)| (self.cx + x, self.cy + y))
            .collect();
        self.pen.polygon(&moved)
    }
    fn body(&mut self, shape: &crate::sdf::Shape) {
        self.pen.fill_color(shape, self.ink.body);
    }
    fn shade(&mut self, shape: &crate::sdf::Shape) {
        self.pen.fill_color(shape, self.ink.shade);
    }
    fn line(&mut self, shape: &crate::sdf::Shape) {
        self.pen.fill_color(shape, self.ink.line);
    }
    /// A mirrored pair of shapes.
    fn pair(&self, make: &dyn Fn(f32) -> crate::sdf::Shape) -> [crate::sdf::Shape; 2] {
        [make(-1.0), make(1.0)]
    }
    /// Two eyes with a glint, `spread` apart, `y` below the centre.
    fn eyes(&mut self, spread: f32, y: f32, r: f32) {
        for sign in [-1.0, 1.0] {
            let x = sign * spread;
            self.line(&self.disc(x, y, r));
            self.pen
                .fill_alpha(&self.disc(x - 0.5, y - 0.6, r * 0.32), [1.0; 4], 0.9);
        }
    }
    /// A nose above a small mouth.
    fn nose_and_mouth(&mut self, y: f32) {
        self.line(&self.triangle(&[(-1.9, y - 1.8), (1.9, y - 1.8), (0.0, y + 0.4)]));
        self.line(&self.capsule((0.0, y + 0.4), (0.0, y + 2.0), 0.5));
        for sign in [-1.0, 1.0] {
            self.line(&self.capsule((0.0, y + 2.0), (sign * 2.2, y + 2.8), 0.5));
        }
    }
    fn whiskers(&mut self, y: f32) {
        for sign in [-1.0, 1.0] {
            for (dy, end_y) in [(0.0, -1.6), (1.8, 1.4)] {
                self.line(&self.capsule((sign * 4.0, y + dy), (sign * 11.5, y + end_y), 0.35));
            }
        }
    }
    /// Round ears behind the head.
    fn round_ears(&mut self, x: f32, y: f32, r: f32) {
        for shape in self.pair(&|sign| self.disc(sign * x, y, r)) {
            self.body(&shape);
        }
        for shape in self.pair(&|sign| self.disc(sign * x, y + 0.4, r * 0.55)) {
            self.shade(&shape);
        }
    }

    fn rat(&mut self) {
        self.round_ears(9.0, -9.5, 6.0);
        self.body(&self.ellipse(0.0, -1.0, 9.5, 9.0));
        self.body(&self.ellipse(0.0, 7.5, 4.8, 5.2));
        self.whiskers(8.5);
        self.eyes(3.9, -3.0, 1.5);
        self.line(&self.disc(0.0, 12.2, 1.7));
    }
    fn cat(&mut self) {
        for shape in self.pair(&|sign| {
            self.triangle(&[(sign * 10.5, -2.0), (sign * 8.0, -14.5), (sign * 2.0, -8.5)])
        }) {
            self.body(&shape);
        }
        for shape in self.pair(&|sign| {
            self.triangle(&[(sign * 8.6, -4.2), (sign * 7.6, -11.2), (sign * 4.2, -7.6)])
        }) {
            self.shade(&shape);
        }
        self.body(&self.disc(0.0, 0.0, 10.5));
        self.whiskers(4.0);
        self.nose_and_mouth(3.2);
        for sign in [-1.0, 1.0] {
            self.line(&self.ellipse(sign * 4.2, -2.6, 2.0, 2.7));
            self.pen.fill_alpha(
                &self.capsule((sign * 4.2, -4.4), (sign * 4.2, -0.8), 0.45),
                self.ink.body,
                0.95,
            );
        }
    }
    fn dog(&mut self) {
        for shape in self.pair(&|sign| self.capsule((sign * 8.5, -7.0), (sign * 11.0, 4.0), 3.8)) {
            self.shade(&shape);
        }
        self.body(&self.ellipse(0.0, -1.5, 9.5, 9.0));
        self.body(&self.ellipse(0.0, 5.5, 6.2, 5.0));
        self.eyes(4.0, -4.0, 1.6);
        self.line(&self.ellipse(0.0, 3.2, 2.7, 2.0));
        self.line(&self.capsule((0.0, 5.0), (0.0, 7.5), 0.55));
        for sign in [-1.0, 1.0] {
            self.line(&self.capsule((0.0, 7.5), (sign * 2.6, 8.4), 0.55));
        }
    }
    fn wolf(&mut self) {
        for shape in self.pair(&|sign| {
            self.triangle(&[(sign * 10.0, -5.0), (sign * 8.0, -16.0), (sign * 2.5, -9.5)])
        }) {
            self.body(&shape);
        }
        for shape in self.pair(&|sign| {
            self.triangle(&[(sign * 8.4, -6.4), (sign * 7.6, -12.6), (sign * 4.6, -8.8)])
        }) {
            self.shade(&shape);
        }
        self.body(&self.triangle(&[
            (-10.5, -6.0),
            (0.0, -10.5),
            (10.5, -6.0),
            (7.0, 3.0),
            (2.5, 9.5),
            (0.0, 13.0),
            (-2.5, 9.5),
            (-7.0, 3.0),
        ]));
        for sign in [-1.0, 1.0] {
            self.line(&self.capsule((sign * 6.4, -3.4), (sign * 3.0, -2.2), 0.95));
        }
        self.line(&self.capsule((0.0, 8.0), (0.0, 10.6), 0.5));
        self.line(&self.disc(0.0, 11.2, 1.9));
    }
    fn leopard(&mut self) {
        self.round_ears(8.5, -9.0, 4.2);
        self.body(&self.disc(0.0, 0.5, 10.5));
        for (x, y) in [
            (-6.5, -6.0),
            (-2.5, -8.5),
            (2.5, -8.5),
            (6.5, -6.0),
            (-8.0, 0.5),
            (8.0, 0.5),
            (-5.5, 5.0),
            (5.5, 5.0),
            (0.0, -4.5),
        ] {
            self.shade(&self.disc(x, y, 1.15));
        }
        self.eyes(4.2, -1.0, 1.6);
        self.nose_and_mouth(4.0);
    }
    fn tiger(&mut self) {
        self.round_ears(8.5, -9.0, 4.2);
        self.body(&self.disc(0.0, 0.5, 10.5));
        let stripes = [
            ((-10.0, -3.5), (-5.5, -2.6)),
            ((-9.5, 2.0), (-5.8, 2.4)),
            ((10.0, -3.5), (5.5, -2.6)),
            ((9.5, 2.0), (5.8, 2.4)),
            ((-2.4, -9.6), (-1.4, -5.6)),
            ((2.4, -9.6), (1.4, -5.6)),
        ];
        for (a, b) in stripes {
            self.line(&self.capsule(a, b, 0.8));
        }
        self.eyes(4.2, -1.0, 1.6);
        self.nose_and_mouth(4.0);
    }
    fn lion(&mut self) {
        // A scalloped mane around the face.
        let mut mane = vec![self.disc(0.0, 0.0, 13.2)];
        for tuft in 0..10 {
            let angle = tuft as f32 / 10.0 * std::f32::consts::TAU;
            mane.push(self.disc(angle.cos() * 12.2, angle.sin() * 12.2, 4.6));
        }
        let mane = crate::sdf::Shape::union(mane);
        self.shade(&mane);
        for shape in self.pair(&|sign| self.disc(sign * 7.5, -9.0, 3.4)) {
            self.body(&shape);
        }
        self.body(&self.disc(0.0, 1.0, 9.6));
        self.eyes(3.8, -2.2, 1.6);
        self.nose_and_mouth(3.6);
    }
    fn elephant(&mut self) {
        for shape in self.pair(&|sign| self.ellipse(sign * 11.0, -1.5, 6.6, 8.8)) {
            self.shade(&shape);
        }
        self.body(&self.disc(0.0, -2.5, 10.2));
        // The trunk curls down and to the right, narrowing as it goes.
        for (a, b, r) in [
            ((0.0, 5.0), (1.5, 10.0), 3.0),
            ((1.5, 10.0), (5.5, 13.5), 2.5),
            ((5.5, 13.5), (8.5, 12.5), 2.0),
        ] {
            self.body(&self.capsule(a, b, r));
        }
        self.eyes(4.2, -5.0, 1.6);
        // Tusks, outlined so they stand out against the face.
        for sign in [-1.0, 1.0] {
            let tusk = self.capsule((sign * 4.2, 5.5), (sign * 5.0, 10.5), 1.15);
            self.line(&tusk);
            self.pen.fill_alpha(
                &self.capsule((sign * 4.2, 5.5), (sign * 4.9, 9.8), 0.6),
                [1.0; 4],
                0.95,
            );
        }
    }
}
