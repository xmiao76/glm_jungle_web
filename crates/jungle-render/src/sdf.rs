//! Shapes as signed distance fields, painted with analytic anti-aliasing.
//!
//! A shape knows its distance to any point (negative inside). A pixel's coverage is then
//! `0.5 - distance`, which gives smooth edges without supersampling, and the same number
//! drives outlines, soft shadows and glows.
use crate::canvas::{Canvas, Rgba, mix};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}
impl Point {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
    fn to(self, other: Point) -> Vector {
        Vector {
            x: other.x - self.x,
            y: other.y - self.y,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Vector {
    x: f32,
    y: f32,
}
impl Vector {
    fn dot(self, other: Vector) -> f32 {
        self.x * other.x + self.y * other.y
    }
    fn length(self) -> f32 {
        self.dot(self).sqrt()
    }
}

/// The rectangle a shape fits in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}
impl Bounds {
    fn around(center: Point, radius: f32) -> Self {
        Self {
            left: center.x - radius,
            top: center.y - radius,
            right: center.x + radius,
            bottom: center.y + radius,
        }
    }
    fn join(self, other: Bounds) -> Bounds {
        Bounds {
            left: self.left.min(other.left),
            top: self.top.min(other.top),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }
    /// The inclusive pixel range that a reach of `feather` pixels beyond the shape covers.
    fn pixels(self, feather: f32, canvas: &Canvas) -> (i32, i32, i32, i32) {
        let width = canvas.width as i32;
        let height = canvas.height as i32;
        (
            (self.left - feather).floor().max(0.0) as i32,
            (self.top - feather).floor().max(0.0) as i32,
            (self.right + feather).ceil().min(width as f32) as i32,
            (self.bottom + feather).ceil().min(height as f32) as i32,
        )
    }
}

/// A 2D shape, centred on pixel coordinates where (0.5, 0.5) is the centre of the first
/// pixel.
#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    Circle {
        c: Point,
        r: f32,
    },
    Ellipse {
        c: Point,
        rx: f32,
        ry: f32,
    },
    RoundRect {
        c: Point,
        w: f32,
        h: f32,
        r: f32,
    },
    /// The set of points within `r` of the segment `a`-`b`: a line with round caps.
    Capsule {
        a: Point,
        b: Point,
        r: f32,
    },
    /// A simple polygon, given in order.
    Polygon(Vec<Point>),
    /// Everything in any of the shapes.
    Union(Vec<Shape>),
}
impl Shape {
    pub fn circle(c: Point, r: f32) -> Self {
        Shape::Circle { c, r }
    }
    pub fn ellipse(c: Point, rx: f32, ry: f32) -> Self {
        Shape::Ellipse { c, rx, ry }
    }
    /// A rounded rectangle centred on `c`.
    pub fn round_rect(c: Point, w: f32, h: f32, r: f32) -> Self {
        Shape::RoundRect { c, w, h, r }
    }
    pub fn capsule(a: Point, b: Point, r: f32) -> Self {
        Shape::Capsule { a, b, r }
    }
    pub fn union(shapes: Vec<Shape>) -> Self {
        Shape::Union(shapes)
    }
    /// A polygon from coordinate pairs.
    #[cfg(test)]
    pub fn polygon(points: &[(f32, f32)]) -> Self {
        Shape::Polygon(points.iter().map(|&(x, y)| Point::new(x, y)).collect())
    }
    /// A circle around (`x`, `y`).
    #[cfg(test)]
    pub fn disc(x: f32, y: f32, r: f32) -> Self {
        Shape::circle(Point::new(x, y), r)
    }
    /// The distance from `p` to the outline; negative inside the shape.
    pub fn distance(&self, p: Point) -> f32 {
        match self {
            Shape::Circle { c, r } => c.to(p).length() - r,
            Shape::Ellipse { c, rx, ry } => ellipse_distance(c.to(p), *rx, *ry),
            Shape::RoundRect { c, w, h, r } => {
                let d = c.to(p);
                let qx = d.x.abs() - (w / 2.0 - r);
                let qy = d.y.abs() - (h / 2.0 - r);
                let outside = Vector {
                    x: qx.max(0.0),
                    y: qy.max(0.0),
                }
                .length();
                outside + qx.max(qy).min(0.0) - r
            }
            Shape::Capsule { a, b, r } => segment_distance(p, *a, *b) - r,
            Shape::Polygon(points) => polygon_distance(p, points),
            Shape::Union(shapes) => shapes
                .iter()
                .map(|shape| shape.distance(p))
                .fold(f32::INFINITY, f32::min),
        }
    }
    pub fn bounds(&self) -> Bounds {
        match self {
            Shape::Circle { c, r } => Bounds::around(*c, *r),
            Shape::Ellipse { c, rx, ry } => Bounds {
                left: c.x - rx,
                top: c.y - ry,
                right: c.x + rx,
                bottom: c.y + ry,
            },
            Shape::RoundRect { c, w, h, .. } => Bounds {
                left: c.x - w / 2.0,
                top: c.y - h / 2.0,
                right: c.x + w / 2.0,
                bottom: c.y + h / 2.0,
            },
            Shape::Capsule { a, b, r } => Bounds::around(*a, *r).join(Bounds::around(*b, *r)),
            Shape::Polygon(points) => points.iter().fold(
                Bounds {
                    left: f32::INFINITY,
                    top: f32::INFINITY,
                    right: f32::NEG_INFINITY,
                    bottom: f32::NEG_INFINITY,
                },
                |bounds, point| Bounds {
                    left: bounds.left.min(point.x),
                    top: bounds.top.min(point.y),
                    right: bounds.right.max(point.x),
                    bottom: bounds.bottom.max(point.y),
                },
            ),
            Shape::Union(shapes) => shapes
                .iter()
                .map(Shape::bounds)
                .reduce(Bounds::join)
                .unwrap_or(Bounds::around(Point::new(0.0, 0.0), 0.0)),
        }
    }
}

/// Distance from `d` (relative to the centre) to an ellipse with radii `rx` and `ry`.
fn ellipse_distance(d: Vector, rx: f32, ry: f32) -> f32 {
    if rx <= 0.0 || ry <= 0.0 {
        return d.length();
    }
    let k0 = Vector {
        x: d.x / rx,
        y: d.y / ry,
    }
    .length();
    let k1 = Vector {
        x: d.x / (rx * rx),
        y: d.y / (ry * ry),
    }
    .length();
    if k1 == 0.0 {
        return -rx.min(ry);
    }
    k0 * (k0 - 1.0) / k1
}
fn segment_distance(p: Point, a: Point, b: Point) -> f32 {
    let edge = a.to(b);
    let to_p = a.to(p);
    let length_squared = edge.dot(edge);
    let t = if length_squared > 0.0 {
        (to_p.dot(edge) / length_squared).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let closest = Vector {
        x: a.x + edge.x * t,
        y: a.y + edge.y * t,
    };
    Vector {
        x: p.x - closest.x,
        y: p.y - closest.y,
    }
    .length()
}
fn polygon_distance(p: Point, points: &[Point]) -> f32 {
    let mut squared = f32::INFINITY;
    let mut sign = 1.0;
    for (index, &b) in points.iter().enumerate() {
        let a = points[(index + points.len() - 1) % points.len()];
        let edge = a.to(b);
        let to_p = a.to(p);
        let t = (to_p.dot(edge) / edge.dot(edge).max(f32::MIN_POSITIVE)).clamp(0.0, 1.0);
        let offset = Vector {
            x: to_p.x - edge.x * t,
            y: to_p.y - edge.y * t,
        };
        squared = squared.min(offset.dot(offset));
        // Odd–even rule: count the edges that a ray towards +x crosses under the point.
        let crosses =
            ((a.y > p.y) != (b.y > p.y)) && (p.x < a.x + edge.x * (p.y - a.y) / (b.y - a.y));
        if crosses {
            sign = -sign;
        }
    }
    sign * squared.sqrt()
}

/// How a filled shape is coloured.
#[derive(Clone, Debug, PartialEq)]
pub enum Paint {
    Flat(Rgba),
    /// A gradient from `from` to `to`, `stops` being `(position from 0 to 1, colour)`.
    Linear {
        from: Point,
        to: Point,
        stops: Vec<(f32, Rgba)>,
    },
    /// A gradient from `center` out to `radius`.
    Radial {
        center: Point,
        radius: f32,
        stops: Vec<(f32, Rgba)>,
    },
}
impl Paint {
    /// A single colour.
    #[cfg(test)]
    pub fn flat(color: Rgba) -> Self {
        Paint::Flat(color)
    }
    pub fn linear(from: Point, to: Point, stops: Vec<(f32, Rgba)>) -> Self {
        Paint::Linear { from, to, stops }
    }
    pub fn radial(center: Point, radius: f32, stops: Vec<(f32, Rgba)>) -> Self {
        Paint::Radial {
            center,
            radius,
            stops,
        }
    }
    fn at(&self, p: Point) -> Rgba {
        let (position, stops) = match self {
            Paint::Flat(color) => return *color,
            Paint::Linear { from, to, stops } => {
                let axis = from.to(*to);
                let length = axis.dot(axis);
                let t = if length > 0.0 {
                    from.to(p).dot(axis) / length
                } else {
                    0.0
                };
                (t, stops)
            }
            Paint::Radial {
                center,
                radius,
                stops,
            } => (center.to(p).length() / radius.max(f32::MIN_POSITIVE), stops),
        };
        interpolate(stops, position)
    }
}
/// Colours the stops define at `position`, holding the end colours beyond them.
fn interpolate(stops: &[(f32, Rgba)], position: f32) -> Rgba {
    let Some(first) = stops.first() else {
        return [0.0; 4];
    };
    if position <= first.0 {
        return first.1;
    }
    for pair in stops.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if position <= b.0 {
            let span = b.0 - a.0;
            let t = if span > 0.0 {
                (position - a.0) / span
            } else {
                1.0
            };
            return mix(a.1, b.1, t);
        }
    }
    stops[stops.len() - 1].1
}

/// Paints every pixel within `feather` of `shape`. `coverage` says how much of a pixel
/// the effect occupies and `color` what it looks like, both evaluated at the pixel centre.
fn paint_shape(
    canvas: &mut Canvas,
    shape: &Shape,
    feather: f32,
    opacity: f32,
    coverage: impl Fn(Point) -> f32,
    color: impl Fn(Point) -> Rgba,
) {
    if opacity <= 0.0 {
        return;
    }
    let (x0, y0, x1, y1) = shape.bounds().pixels(feather, canvas);
    for y in y0..y1 {
        for x in x0..x1 {
            let p = Point::new(x as f32 + 0.5, y as f32 + 0.5);
            let covered = coverage(p).clamp(0.0, 1.0);
            if covered > 0.0 {
                let mut shaded = color(p);
                shaded[3] *= covered * opacity;
                canvas.blend(x, y, shaded);
            }
        }
    }
}

/// Fills `shape` with `paint`.
pub fn fill(canvas: &mut Canvas, shape: &Shape, paint: &Paint) {
    fill_opacity(canvas, shape, paint, 1.0);
}
/// Fills `shape` with `paint` at an opacity from 0 to 1.
pub fn fill_opacity(canvas: &mut Canvas, shape: &Shape, paint: &Paint, opacity: f32) {
    paint_shape(
        canvas,
        shape,
        1.5,
        opacity,
        |p| 0.5 - shape.distance(p),
        |p| paint.at(p),
    );
}
/// Draws an outline `width` pixels thick along the outline of `shape`.
pub fn stroke(canvas: &mut Canvas, shape: &Shape, width: f32, paint: &Paint) {
    let half = width / 2.0;
    paint_shape(
        canvas,
        shape,
        half + 1.5,
        1.0,
        |p| 0.5 - (shape.distance(p).abs() - half),
        |p| paint.at(p),
    );
}
/// Paints a soft halo that starts at the outline of `shape` and fades out over
/// `softness` pixels. The shape itself is left untouched.
pub fn glow(canvas: &mut Canvas, shape: &Shape, softness: f32, color: Rgba, strength: f32) {
    if softness <= 0.0 {
        return;
    }
    paint_shape(
        canvas,
        shape,
        softness + 1.5,
        strength,
        |p| {
            let d = shape.distance(p);
            (1.0 - d / softness).clamp(0.0, 1.0) * (d + 0.5).clamp(0.0, 1.0)
        },
        |_| color,
    );
}
/// Paints `shape` as a blurred silhouette moved by (`dx`, `dy`): a drop shadow.
pub fn shadow(
    canvas: &mut Canvas,
    shape: &Shape,
    dx: f32,
    dy: f32,
    blur: f32,
    color: Rgba,
    strength: f32,
) {
    let blur = blur.max(0.5);
    paint_shape(
        canvas,
        shape,
        blur + dx.abs() + dy.abs() + 1.5,
        strength,
        |p| 0.5 - shape.distance(Point::new(p.x - dx, p.y - dy)) / blur,
        |_| color,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::hex;

    #[test]
    fn distances_are_negative_inside_and_grow_outside() {
        let circle = Shape::disc(4.0, 4.0, 3.0);
        assert_eq!(circle.distance(Point::new(4.0, 4.0)), -3.0);
        assert_eq!(circle.distance(Point::new(7.0, 4.0)), 0.0);
        assert!((circle.distance(Point::new(9.0, 4.0)) - 2.0).abs() < 1e-5);
        let square = Shape::round_rect(Point::new(8.0, 8.0), 6.0, 4.0, 1.0);
        assert!(square.distance(Point::new(8.0, 8.0)) < 0.0);
        assert!((square.distance(Point::new(12.0, 8.0)) - 1.0).abs() < 1e-5);
        assert!(square.distance(Point::new(13.0, 12.0)) > 1.0);
    }

    #[test]
    fn capsules_polygons_and_combinations_cover_their_interior() {
        let capsule = Shape::capsule(Point::new(2.0, 5.0), Point::new(10.0, 5.0), 2.0);
        assert!(capsule.distance(Point::new(6.0, 5.0)) < 0.0);
        assert!(capsule.distance(Point::new(6.0, 4.0)) < 0.0);
        assert!(capsule.distance(Point::new(6.0, 8.0)) > 0.0);
        assert!(capsule.distance(Point::new(11.5, 5.0)) < 0.0, "round cap");
        let triangle = Shape::polygon(&[(0.0, 0.0), (12.0, 0.0), (6.0, 9.0)]);
        assert!(triangle.distance(Point::new(6.0, 3.0)) < 0.0);
        assert!(triangle.distance(Point::new(1.0, 8.0)) > 0.0);
        // A concave polygon: a square with a triangular notch cut into its bottom edge.
        // Below the notch's tip, the middle is outside and both sides are inside.
        let notch = Shape::polygon(&[
            (0.0, 0.0),
            (10.0, 0.0),
            (10.0, 10.0),
            (7.0, 10.0),
            (5.0, 4.0),
            (3.0, 10.0),
            (0.0, 10.0),
        ]);
        assert!(notch.distance(Point::new(1.0, 8.0)) < 0.0);
        assert!(notch.distance(Point::new(9.0, 8.0)) < 0.0);
        assert!(notch.distance(Point::new(5.0, 2.0)) < 0.0, "above the tip");
        assert!(
            notch.distance(Point::new(5.0, 8.0)) > 0.0,
            "inside the notch"
        );
        assert!(notch.distance(Point::new(5.0, 9.5)) > 0.0);
        assert!(notch.distance(Point::new(11.0, 5.0)) > 0.0);
        let combined = Shape::union(vec![Shape::disc(3.0, 3.0, 2.0), Shape::disc(9.0, 3.0, 2.0)]);
        assert!(combined.distance(Point::new(3.0, 3.0)) < 0.0);
        assert!(combined.distance(Point::new(9.0, 3.0)) < 0.0);
        assert!(combined.distance(Point::new(6.0, 3.0)) > 0.0);
    }

    #[test]
    fn an_ellipse_reads_as_negative_inside_and_positive_outside() {
        let ellipse = Shape::ellipse(Point::new(5.0, 5.0), 4.0, 2.0);
        assert!(ellipse.distance(Point::new(5.0, 5.0)) < -1.5);
        assert!(ellipse.distance(Point::new(8.5, 5.0)) < 0.0);
        assert!(
            ellipse.distance(Point::new(5.0, 6.5)) < 0.0,
            "just inside the rim"
        );
        assert!(
            ellipse.distance(Point::new(5.0, 7.5)) > 0.0,
            "beyond the rim"
        );
        assert!(ellipse.distance(Point::new(5.0, 8.0)) > 0.0);
        assert!(ellipse.distance(Point::new(9.5, 5.0)) > 0.0);
    }

    #[test]
    fn bounds_enclose_every_shape() {
        let shapes = [
            Shape::disc(3.0, 4.0, 2.0),
            Shape::ellipse(Point::new(5.0, 5.0), 4.0, 2.0),
            Shape::round_rect(Point::new(6.0, 6.0), 8.0, 4.0, 1.0),
            Shape::capsule(Point::new(1.0, 1.0), Point::new(9.0, 3.0), 1.0),
            Shape::polygon(&[(1.0, 1.0), (7.0, 2.0), (3.0, 8.0)]),
            Shape::union(vec![Shape::disc(1.0, 1.0, 1.0), Shape::disc(9.0, 9.0, 1.0)]),
        ];
        for shape in &shapes {
            let bounds = shape.bounds();
            for (x, y) in [(0.0f32, 0.0f32), (5.0, 5.0), (10.0, 10.0), (10.0, 0.0)] {
                let inside = shape.distance(Point::new(x, y)) < 0.0;
                let enclosed =
                    x >= bounds.left && x <= bounds.right && y >= bounds.top && y <= bounds.bottom;
                assert!(
                    !inside || enclosed,
                    "{shape:?} contains ({x}, {y}) outside {bounds:?}"
                );
            }
        }
    }

    #[test]
    fn filling_a_shape_covers_its_interior_and_leaves_the_outside_alone() {
        let mut canvas = Canvas::new(12, 12);
        fill(
            &mut canvas,
            &Shape::disc(6.0, 6.0, 4.0),
            &Paint::flat(hex("#ff0000")),
        );
        assert_eq!(canvas.get(6, 6), Some([255, 0, 0, 255]));
        assert_eq!(canvas.get(0, 0), Some([0, 0, 0, 0]));
        assert_eq!(canvas.get(11, 11), Some([0, 0, 0, 0]));
        // The outline passes between these two pixels: one is partly covered, the next
        // is not covered at all.
        assert_eq!(canvas.get(10, 6), Some([0, 0, 0, 0]));
        assert_eq!(canvas.get(11, 6), Some([0, 0, 0, 0]));
        // An anti-aliased edge pixel is partly covered.
        let edge = canvas.get(9, 6).unwrap();
        assert!(edge[3] > 0 && edge[3] < 255, "{edge:?}");
    }

    #[test]
    fn strokes_outline_without_filling_the_interior() {
        let mut canvas = Canvas::new(16, 16);
        let circle = Shape::disc(8.0, 8.0, 5.0);
        stroke(&mut canvas, &circle, 2.0, &Paint::flat(hex("#00ff00")));
        assert_eq!(
            canvas.get(8, 8),
            Some([0, 0, 0, 0]),
            "the interior stays empty"
        );
        assert_eq!(
            canvas.get(8, 3),
            Some([0, 255, 0, 255]),
            "the outline is on the circle"
        );
        assert_eq!(canvas.get(8, 1), Some([0, 0, 0, 0]));
    }

    #[test]
    fn gradients_hold_the_end_colours_beyond_their_stops() {
        let paint = Paint::linear(
            Point::new(0.0, 0.0),
            Point::new(10.0, 0.0),
            vec![(0.0, hex("#000000")), (1.0, hex("#ffffff"))],
        );
        assert_eq!(paint.at(Point::new(-3.0, 7.0)), hex("#000000"));
        assert_eq!(paint.at(Point::new(14.0, 0.0)), hex("#ffffff"));
        assert_eq!(paint.at(Point::new(5.0, 9.0)), [0.5, 0.5, 0.5, 1.0]);
        let flat = Paint::flat(hex("#123456"));
        assert_eq!(flat.at(Point::new(99.0, 99.0)), hex("#123456"));
        assert_eq!(interpolate(&[], 0.5), [0.0; 4]);
        let radial = Paint::radial(
            Point::new(0.0, 0.0),
            10.0,
            vec![(0.0, hex("#ffffff")), (1.0, hex("#000000"))],
        );
        assert_eq!(radial.at(Point::new(0.0, 0.0)), hex("#ffffff"));
        assert_eq!(radial.at(Point::new(5.0, 0.0)), [0.5, 0.5, 0.5, 1.0]);
    }

    #[test]
    fn a_shadow_is_strongest_under_the_shape_and_a_glow_stays_outside_it() {
        let shape = Shape::disc(8.0, 8.0, 4.0);
        let mut canvas = Canvas::new(16, 16);
        glow(&mut canvas, &shape, 3.0, hex("#ffffff"), 1.0);
        assert_eq!(
            canvas.get(8, 8),
            Some([0, 0, 0, 0]),
            "a glow leaves the shape alone"
        );
        assert_eq!(
            canvas.get(8, 10),
            Some([0, 0, 0, 0]),
            "and the rest of the interior"
        );
        let near = canvas.get(8, 13).unwrap();
        let far = canvas.get(8, 15).unwrap();
        assert!(near[3] > far[3] && near[3] > 100, "{near:?} {far:?}");
        let mut canvas = Canvas::new(16, 16);
        shadow(&mut canvas, &shape, 0.0, 1.0, 1.5, hex("#000000"), 1.0);
        assert_eq!(canvas.get(8, 8), Some([0, 0, 0, 255]));
        assert_eq!(canvas.get(8, 0), Some([0, 0, 0, 0]));
        assert!(
            canvas.get(8, 12).unwrap()[3] > 0,
            "the shadow spreads below the shape"
        );
    }
}
