//! The four kinds of square: grass, river, trap and den.
use super::{BLACK, Pen, WHITE, hash01};
use crate::Side;
use crate::canvas::{mix, with_alpha};
use crate::sdf::Shape;
use std::f32::consts::TAU;

/// Grass. `shade` is 0 or 1 and picks one of two alternating tones.
pub fn land(pen: &mut Pen<'_>, shade: usize) {
    let theme = pen.theme();
    let base = if shade == 0 {
        theme.land_a
    } else {
        theme.land_b
    };
    pen.clear_to(base);
    // A soft light from the top-left gives the lawn a gentle dome.
    let dome = pen.radial(
        (20.0, 16.0),
        58.0,
        vec![
            (0.0, with_alpha(WHITE, 0.09)),
            (1.0, with_alpha(WHITE, 0.0)),
        ],
    );
    let face = pen.round_rect(0.0, 0.0, 64.0, 64.0, 0.0);
    pen.fill(&face, &dome);
    pen.grain(0.05, 101 + shade as u32);
    // A few small tufts and speckles of light, placed differently on each shade.
    let seed = 11 + shade as u32 * 5;
    for tuft in 0..3u32 {
        let x = 11.0 + 42.0 * hash01(tuft, 1, seed);
        let y = 17.0 + 36.0 * hash01(tuft, 2, seed);
        for blade in 0..3u32 {
            let lean = (hash01(tuft, blade + 3, seed) - 0.5) * 5.0;
            let foot = x + blade as f32 * 1.8 - 1.8;
            let tip_y = y - 3.0 - 3.0 * hash01(tuft, blade + 6, seed);
            pen.fill_alpha(
                &pen.capsule((foot, y), (foot + lean, tip_y), 0.45),
                theme.land_dark,
                0.42,
            );
        }
    }
    for speck in 0..12u32 {
        let x = 2.0 + 60.0 * hash01(speck, 11, seed);
        let y = 2.0 + 60.0 * hash01(speck, 12, seed);
        pen.fill_alpha(&pen.disc(x, y, 0.6), theme.land_light, 0.32);
    }
    seams(pen, 0.06, 0.05, 0.07, 0.06);
}

/// River water. The sprite has no edges of its own: the riverbank is drawn where water
/// meets land, so neighbouring squares join into one stretch of water.
pub fn water(pen: &mut Pen<'_>, shade: usize) {
    let theme = pen.theme();
    // Both sprites share one tone: the river must read as a single sheet of water.
    pen.clear_to(theme.water_top);
    pen.grain(0.04, 200 + shade as u32);
    // A wavelength of 32 pixels repeats twice per square, so waves continue seamlessly
    // from one square to the next.
    for (row, (base_y, strength)) in [(0u32, (22.0, 0.40)), (1u32, (46.0, 0.30))] {
        // A crest, and a fainter one half a wavelength further down.
        let crest = wave(&*pen, row, base_y, 0.0, 1.8);
        pen.fill_alpha(&crest, theme.water_wave, strength);
        let echo = wave(&*pen, row, base_y, 7.0, 1.3);
        pen.fill_alpha(&echo, theme.water_wave, strength * 0.4);
    }
    for glint in 0..6u32 {
        let x = 4.0 + 56.0 * hash01(glint, 21, shade as u32 + 3);
        let y = 4.0 + 56.0 * hash01(glint, 22, shade as u32 + 3);
        pen.fill_alpha(&pen.ellipse(x, y, 1.6, 0.5), theme.water_wave, 0.20);
    }
}

/// One wave line as a single shape, so that it fills with an even tone.
fn wave(pen: &Pen<'_>, row: u32, base_y: f32, offset: f32, amplitude: f32) -> Shape {
    let points = (0..=32)
        .map(|step| {
            let x = step as f32 * 2.0;
            let y = base_y + offset + (x / 32.0 * TAU + row as f32 * 1.7).sin() * amplitude;
            (x, y)
        })
        .collect::<Vec<_>>();
    Shape::union(
        points
            .windows(2)
            .map(|pair| pen.capsule(pair[0], pair[1], 1.0))
            .collect(),
    )
}

/// A pit closed with a timber lattice: the trap of one side.
pub fn trap(pen: &mut Pen<'_>) {
    let theme = pen.theme();
    pen.clear_to(theme.trap_earth);
    pen.grain(0.06, 301);
    // The dark of the pit inside the frame.
    let inside = pen.round_rect(6.0, 6.0, 52.0, 52.0, 4.0);
    pen.fill_alpha(&inside, BLACK, 0.24);
    // The frame: a timber beam that casts its shadow into the pit, with a lit top edge.
    pen.shadow(
        &pen.round_rect(5.0, 5.0, 54.0, 54.0, 4.0),
        0.0,
        1.5,
        2.0,
        0.35,
    );
    let frame = pen.round_rect(4.0, 4.0, 56.0, 56.0, 5.0);
    pen.stroke_color(&frame, 3.0, theme.trap_timber);
    pen.stroke(
        &frame,
        1.1,
        &pen.linear(
            (0.0, 0.0),
            (0.0, 64.0),
            vec![
                (0.0, with_alpha(theme.trap_lattice, 0.55)),
                (0.35, with_alpha(theme.trap_lattice, 0.0)),
                (1.0, with_alpha(BLACK, 0.25)),
            ],
        ),
    );
    // The crossed beams, each with a shadow that lifts it off the pit.
    let crossed = [
        pen.capsule((12.0, 12.0), (52.0, 52.0), 2.4),
        pen.capsule((52.0, 12.0), (12.0, 52.0), 2.4),
    ];
    for beam in &crossed {
        pen.shadow(beam, 1.2, 1.8, 1.6, 0.45);
    }
    for beam in &crossed {
        pen.fill_color(beam, theme.trap_lattice);
        pen.stroke_color(beam, 0.8, theme.trap_timber);
    }
    // A highlight along the upper edge of each beam.
    for (a, b) in [((12.0, 11.2), (52.0, 51.2)), ((51.2, 12.0), (11.2, 52.0))] {
        pen.fill_alpha(&pen.capsule(a, b, 0.5), WHITE, 0.35);
    }
    // Studs in the corners of the frame.
    for (x, y) in [(8.0, 8.0), (56.0, 8.0), (8.0, 56.0), (56.0, 56.0)] {
        pen.fill_alpha(&pen.disc(x + 0.5, y + 0.8, 1.9), BLACK, 0.35);
        pen.fill_color(&pen.disc(x, y, 1.9), theme.trap_stud);
        pen.fill_alpha(&pen.disc(x - 0.5, y - 0.6, 0.7), WHITE, 0.6);
    }
}

/// The den of `owner`: a gated entrance between two banner poles of its colour, with a
/// brass plaque that names it.
pub fn den(pen: &mut Pen<'_>, owner: Side) {
    let theme = pen.theme();
    let color = match owner {
        Side::Red => theme.den_red,
        Side::Blue => theme.den_blue,
    };
    let face = pen.round_rect(0.0, 0.0, 64.0, 64.0, 0.0);
    pen.fill(
        &face,
        &pen.linear(
            (0.0, 0.0),
            (0.0, 64.0),
            vec![(0.0, color), (1.0, mix(color, BLACK, 0.34))],
        ),
    );
    // Brass trim around the square.
    pen.stroke_color(
        &pen.round_rect(3.0, 3.0, 58.0, 58.0, 5.0),
        1.6,
        theme.brass_dark,
    );
    pen.stroke_color(&pen.round_rect(4.2, 4.2, 55.6, 55.6, 4.0), 0.9, theme.brass);
    // The gateway: a stone arch around a dark entrance.
    let gateway = Shape::union(vec![
        pen.round_rect(16.0, 27.0, 32.0, 22.0, 2.0),
        pen.ellipse(32.0, 28.0, 16.0, 15.0),
    ]);
    pen.shadow(&gateway, 0.0, 2.0, 3.0, 0.45);
    pen.fill(
        &gateway,
        &pen.linear(
            (0.0, 13.0),
            (0.0, 49.0),
            vec![(0.0, mix(theme.brass, WHITE, 0.2)), (1.0, theme.brass_dark)],
        ),
    );
    let arch = Shape::union(vec![
        pen.round_rect(20.0, 29.0, 24.0, 19.0, 1.0),
        pen.ellipse(32.0, 29.0, 12.0, 12.0),
    ]);
    pen.fill_alpha(&arch, theme.den_dark, 0.97);
    // A warm light deep inside, and a step at the threshold.
    pen.fill_alpha(
        &pen.ellipse(32.0, 45.0, 6.5, 2.6),
        mix(color, WHITE, 0.45),
        0.55,
    );
    pen.fill_alpha(&pen.round_rect(22.0, 46.2, 20.0, 1.2, 0.6), WHITE, 0.28);
    // Banner poles with small pennants in the owner's colour.
    for x in [10.0, 54.0] {
        pen.fill_alpha(
            &pen.capsule((x + 0.9, 10.0), (x + 0.9, 40.0), 1.2),
            BLACK,
            0.3,
        );
        pen.fill_color(&pen.capsule((x, 9.0), (x, 40.0), 1.2), theme.brass);
        let outward = if x < 32.0 { 6.0 } else { -6.0 };
        pen.fill_color(
            &pen.polygon(&[(x, 11.5), (x + outward, 14.0), (x, 20.0)]),
            mix(color, WHITE, 0.18),
        );
        pen.fill_color(&pen.disc(x, 8.4, 1.7), theme.brass);
        pen.fill_alpha(&pen.disc(x - 0.5, 7.9, 0.6), WHITE, 0.7);
    }
    // The plaque.
    let plaque = pen.round_rect(19.0, 50.5, 26.0, 10.0, 2.5);
    pen.shadow(&plaque, 0.0, 1.0, 1.4, 0.45);
    pen.fill(
        &plaque,
        &pen.linear(
            (0.0, 50.5),
            (0.0, 60.5),
            vec![
                (0.0, mix(theme.brass, WHITE, 0.25)),
                (1.0, theme.brass_dark),
            ],
        ),
    );
    pen.text_centered(
        "DEN",
        32.0,
        52.0,
        1,
        theme.den_dark,
        with_alpha(WHITE, 0.35),
    );
}

/// Light on the top and left edges, shade on the bottom and right: a slight relief that
/// makes every square read as a square.
fn seams(pen: &mut Pen<'_>, top: f32, left: f32, bottom: f32, right: f32) {
    pen.fill_alpha(&pen.round_rect(0.0, 0.0, 64.0, 1.0, 0.0), WHITE, top);
    pen.fill_alpha(&pen.round_rect(0.0, 0.0, 1.0, 64.0, 0.0), WHITE, left);
    pen.fill_alpha(&pen.round_rect(0.0, 63.0, 64.0, 1.0, 0.0), BLACK, bottom);
    pen.fill_alpha(&pen.round_rect(63.0, 0.0, 1.0, 64.0, 0.0), BLACK, right);
}
