//! Piece tokens and the three markers drawn over the board.
use super::{BLACK, Pen, WHITE, animals};
use crate::canvas::{mix, with_alpha};
use crate::sdf::Shape;
use crate::{Piece, Side};

/// A token: a rounded square in the side's colour with a brass rim, the animal's face
/// and, on a band below it, the animal's name.
pub fn token(pen: &mut Pen<'_>, piece: Piece) {
    let theme = pen.theme();
    let (light, dark, band) = match piece.side {
        Side::Red => (theme.red_light, theme.red_dark, theme.red_band),
        Side::Blue => (theme.blue_light, theme.blue_dark, theme.blue_band),
    };
    let token = pen.round_rect(4.0, 3.0, 56.0, 58.0, 15.0);
    pen.shadow(&token, 0.0, 3.0, 3.5, 0.42);
    // The rim is brass, polished at the top-left and dark at the bottom-right.
    pen.fill(
        &token,
        &pen.linear(
            (4.0, 3.0),
            (60.0, 61.0),
            vec![
                (0.0, mix(theme.brass, WHITE, 0.4)),
                (0.5, theme.brass),
                (1.0, theme.brass_dark),
            ],
        ),
    );
    let face = pen.round_rect(6.6, 5.6, 50.8, 52.8, 12.6);
    pen.fill(
        &face,
        &pen.linear(
            (6.6, 5.6),
            (57.4, 58.4),
            vec![(0.0, light), (0.62, dark), (1.0, mix(dark, BLACK, 0.35))],
        ),
    );
    // Gloss: light pooling towards the top-left.
    pen.fill(
        &face,
        &pen.radial(
            (20.0, 14.0),
            46.0,
            vec![
                (0.0, with_alpha(WHITE, 0.30)),
                (0.55, with_alpha(WHITE, 0.05)),
                (1.0, with_alpha(WHITE, 0.0)),
            ],
        ),
    );
    // A lit top edge and a shaded bottom edge make the face look domed.
    pen.stroke(
        &face,
        1.2,
        &pen.linear(
            (0.0, 5.0),
            (0.0, 60.0),
            vec![
                (0.0, with_alpha(WHITE, 0.6)),
                (0.45, with_alpha(WHITE, 0.0)),
                (0.55, with_alpha(BLACK, 0.0)),
                (1.0, with_alpha(BLACK, 0.35)),
            ],
        ),
    );
    animals::face(pen, piece.animal, 32.0, 23.5);
    // The name band.
    let plate = pen.round_rect(8.0, 42.5, 48.0, 13.0, 4.0);
    pen.shadow(&plate, 0.0, 1.2, 1.5, 0.4);
    pen.fill_alpha(&plate, band, 0.95);
    pen.stroke(
        &plate,
        0.8,
        &pen.linear(
            (0.0, 42.5),
            (0.0, 55.5),
            vec![(0.0, with_alpha(WHITE, 0.4)), (1.0, with_alpha(WHITE, 0.0))],
        ),
    );
    pen.text_centered(
        piece.animal.label(),
        32.0,
        45.5,
        1,
        theme.label,
        with_alpha(BLACK, 0.85),
    );
}

/// A brass ring with a glow: the selected piece.
pub fn selection(pen: &mut Pen<'_>) {
    let theme = pen.theme();
    let ring = pen.round_rect(2.2, 1.2, 59.6, 61.6, 17.5);
    pen.glow(&ring, 5.0, theme.selection, 0.6);
    pen.stroke_color(&ring, 2.4, theme.selection);
    pen.stroke_color(
        &pen.round_rect(4.6, 3.6, 54.8, 56.8, 15.0),
        0.9,
        with_alpha(WHITE, 0.6),
    );
}

/// A paw print: a square the selected piece can move to.
pub fn quiet(pen: &mut Pen<'_>) {
    let theme = pen.theme();
    let pad = pen.ellipse(32.0, 37.0, 8.2, 6.6);
    let toes = [
        pen.disc(22.8, 27.0, 3.5),
        pen.disc(28.8, 22.8, 3.7),
        pen.disc(35.2, 22.8, 3.7),
        pen.disc(41.2, 27.0, 3.5),
    ];
    for shape in std::iter::once(&pad).chain(toes.iter()) {
        pen.shadow(shape, 0.0, 1.4, 1.6, 0.5);
    }
    for shape in std::iter::once(&pad).chain(toes.iter()) {
        pen.fill_color(shape, theme.destination);
    }
    // A catch-light on the pad.
    pen.fill_alpha(&pen.ellipse(30.0, 35.0, 3.0, 1.6), WHITE, 0.5);
}

/// Claw marks inside a hot ring: a square the selected piece can capture on.
pub fn capture(pen: &mut Pen<'_>) {
    let theme = pen.theme();
    let ring = pen.round_rect(2.4, 1.4, 59.2, 61.2, 16.0);
    pen.glow(&ring, 4.5, theme.capture, 0.6);
    pen.stroke_color(&ring, 2.6, theme.capture);
    // Three gouges, each wide where the claw went in and narrowing to a point.
    let claws = [
        ((20.0, 19.0), (29.0, 46.0), 4.6),
        ((29.5, 17.0), (38.0, 43.0), 4.6),
        ((39.0, 18.5), (46.0, 38.5), 4.0),
    ];
    for (top, tip, width) in claws {
        pen.shadow(&gouge(pen, top, tip, width), 1.0, 2.0, 1.6, 0.5);
    }
    for (top, tip, width) in claws {
        let shape = gouge(pen, top, tip, width);
        pen.stroke_color(&shape, 1.1, with_alpha(BLACK, 0.5));
        pen.fill_color(&shape, theme.destination);
        // The cut itself runs down the middle of the gouge.
        let cut = (
            top.0 + (tip.0 - top.0) * 0.55,
            top.1 + (tip.1 - top.1) * 0.55,
        );
        pen.fill_color(&pen.capsule(top, cut, 0.7), theme.capture);
    }
}

/// A tapered slash: `width` wide at `top`, a point at `tip`.
fn gouge(pen: &Pen<'_>, top: (f32, f32), tip: (f32, f32), width: f32) -> Shape {
    let (dx, dy) = (tip.0 - top.0, tip.1 - top.1);
    let length = (dx * dx + dy * dy).sqrt();
    // The unit vector across the slash.
    let (nx, ny) = (-dy / length, dx / length);
    let half = width / 2.0;
    pen.polygon(&[
        (top.0 + nx * half, top.1 + ny * half),
        (top.0 - nx * half, top.1 - ny * half),
        (tip.0 - nx * 0.5, tip.1 - ny * 0.5),
        (tip.0 + nx * 0.5, tip.1 + ny * 0.5),
    ])
}
