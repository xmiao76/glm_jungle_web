//! Assembling a frame from the sprites.
//!
//! Shapes are placed in logical pixels of the 64-pixel grid, which the pen scales.
//! Sprites are copied in real pixels.
use crate::art::{BLACK, Pen, WHITE, hash01};
use crate::canvas::{Canvas, with_alpha};
use crate::{CELL, COLS, FrameView, Renderer, ResultBanner, SQUARES, Side, Terrain};

/// Width and height of the result band, in logical pixels.
const BAND: (f32, f32) = (400.0, 104.0);

/// How far the animation has gone from 0 to 1, easing out so the piece settles.
fn travel(progress: u16) -> f32 {
    let t = progress.min(1000) as f32 / 1000.0;
    1.0 - (1.0 - t).powi(3)
}

/// Top-left corner of a display cell on the logical 64-pixel grid.
fn cell_logical(cell: u8) -> (f32, f32) {
    (
        (cell % COLS) as f32 * CELL as f32,
        (cell / COLS) as f32 * CELL as f32,
    )
}

/// Offset, in logical pixels, of a piece that is still travelling the move which led to
/// this position. `None` once the position is settled.
fn travel_offset(view: &FrameView<'_>) -> Option<(f32, f32)> {
    if view.progress >= 1000 {
        return None;
    }
    let (src, dst) = view.last_move?;
    let (sx, sy) = cell_logical(Renderer::display_cell(src, view.flipped));
    let (dx, dy) = cell_logical(Renderer::display_cell(dst, view.flipped));
    let t = travel(view.progress);
    // The piece lifts off the board in the middle of the move.
    let lift = (std::f32::consts::PI * t).sin() * 7.0;
    Some(((sx - dx) * (1.0 - t), (sy - dy) * (1.0 - t) - lift))
}

/// Draws one frame. The result is fully opaque.
pub fn draw(renderer: &Renderer, view: &FrameView<'_>) -> Canvas {
    let scale = renderer.scale;
    let theme = &renderer.theme;
    let mut canvas = Canvas::filled(renderer.width(), renderer.height(), theme.land_a);
    let sprites = &renderer.sprites;

    for square in 0..SQUARES {
        let cell = Renderer::display_cell(square, view.flipped);
        // The checker follows the square, so the pattern turns with the board.
        let parity = (square / COLS + square % COLS) % 2 == 1;
        let (x, y) = renderer.cell_origin(cell);
        canvas.blit(sprites.tile(Renderer::terrain(square), parity), x, y);
    }

    // Overlays that lie under the pieces.
    {
        let mut pen = Pen::new(&mut canvas, scale, theme);
        draw_banks(&mut pen, view.flipped);
        draw_flora(&mut pen, view.flipped);
        // A light on the den of the side that is to move.
        if let Some(side) = view.to_play {
            let den = if side == Side::Red {
                crate::DEN_RED
            } else {
                crate::DEN_BLUE
            };
            let (x, y) = cell_logical(Renderer::display_cell(den, view.flipped));
            let rim = pen.round_rect(x + 2.0, y + 2.0, 60.0, 60.0, 7.0);
            pen.glow(&rim, 4.0, theme.selection, 0.5);
            pen.stroke_color(&rim, 1.4, with_alpha(theme.selection, 0.8));
        }
        if let Some((src, dst)) = view.last_move {
            for square in [src, dst] {
                let (x, y) = cell_logical(Renderer::display_cell(square, view.flipped));
                let frame = pen.round_rect(x + 1.5, y + 1.5, 61.0, 61.0, 8.0);
                pen.fill_alpha(&frame, theme.last_move, 0.24);
                pen.stroke_color(&frame, 1.5, with_alpha(theme.last_move, 0.9));
            }
        }
    }

    let travelling = if view.progress < 1000 {
        view.last_move.map(|(_, dst)| dst)
    } else {
        None
    };
    for (square, piece) in view.board.iter().enumerate() {
        let Some(piece) = piece else {
            continue;
        };
        let square = square as u8;
        let (x, y) = renderer.cell_origin(Renderer::display_cell(square, view.flipped));
        let (dx, dy) = if travelling == Some(square) {
            let (ox, oy) = travel_offset(view).unwrap_or_default();
            (
                (ox * scale as f32).round() as i32,
                (oy * scale as f32).round() as i32,
            )
        } else {
            (0, 0)
        };
        canvas.blit(sprites.piece(*piece), x + dx, y + dy);
    }

    if let Some(banner) = &view.result {
        let mut pen = Pen::new(&mut canvas, scale, theme);
        draw_banner(&mut pen, renderer, banner);
    }
    canvas
}

/// The riverbank: a sandy strip along every side of a water square that faces land.
fn draw_banks(pen: &mut Pen<'_>, flipped: bool) {
    let theme = pen.theme();
    let is_water =
        |cell: u8| Renderer::terrain(Renderer::display_cell(cell, flipped)) == Terrain::Water;
    for cell in 0..SQUARES {
        if !is_water(cell) {
            continue;
        }
        let (x, y) = cell_logical(cell);
        let column = cell % COLS;
        let neighbours = [
            (cell >= COLS).then(|| cell - COLS),
            (cell + COLS < SQUARES).then(|| cell + COLS),
            (column > 0).then(|| cell - 1),
            (column + 1 < COLS).then(|| cell + 1),
        ];
        // For each side: the strip of sand, then the waterline shade beside it.
        let edges = [
            ((0.5, 0.5, 63.0, 3.2), (0.0, 3.7, 64.0, 1.3)),
            ((0.5, 60.3, 63.0, 3.2), (0.0, 59.0, 64.0, 1.3)),
            ((0.5, 0.5, 3.2, 63.0), (3.7, 0.0, 1.3, 64.0)),
            ((60.3, 0.5, 3.2, 63.0), (59.0, 0.0, 1.3, 64.0)),
        ];
        for (neighbour, (sand, shade)) in neighbours.into_iter().zip(edges) {
            if neighbour.is_some_and(|beyond| !is_water(beyond)) {
                let (sx, sy, sw, sh) = sand;
                pen.fill_color(&pen.round_rect(x + sx, y + sy, sw, sh, 1.0), theme.bank);
                let (wx, wy, ww, wh) = shade;
                pen.fill_alpha(
                    &pen.round_rect(x + wx, y + wy, ww, wh, 0.6),
                    theme.bank_shade,
                    0.55,
                );
            }
        }
    }
}

/// Plants that keep the board from looking tiled: a lily pad on some water squares and
/// flowers on some land squares. Which square carries which plant is fixed.
fn draw_flora(pen: &mut Pen<'_>, flipped: bool) {
    for square in 0..SQUARES {
        let roll = hash01(u32::from(square), 3, 77);
        let (x, y) = cell_logical(Renderer::display_cell(square, flipped));
        match Renderer::terrain(square) {
            Terrain::Water if roll < 0.5 => {
                let (cx, cy) = corner(x, y, square);
                lily_pad(pen, cx, cy, roll < 0.22);
            }
            Terrain::Land if roll < 0.3 => {
                let (cx, cy) = corner(x, y, square);
                flower(pen, cx, cy);
                flower(pen, cx + 5.0, cy + 4.5);
            }
            _ => {}
        }
    }
}

/// A point in one of a square's corners, chosen by `seed`. Plants sit in corners because
/// a piece covers the middle of its square.
fn corner(x: f32, y: f32, seed: u8) -> (f32, f32) {
    let pick = (hash01(u32::from(seed), 5, 78) * 4.0) as u32;
    let (ox, oy) = match pick {
        0 => (12.5, 12.0),
        1 => (51.5, 12.0),
        2 => (12.5, 52.0),
        _ => (51.5, 52.0),
    };
    (x + ox, y + oy)
}

fn lily_pad(pen: &mut Pen<'_>, cx: f32, cy: f32, bloom: bool) {
    let theme = pen.theme();
    let pad = pen.ellipse(cx, cy, 5.6, 4.6);
    pen.shadow(&pad, 0.3, 0.9, 1.2, 0.35);
    pen.fill_color(&pad, theme.lily);
    pen.stroke_color(&pad, 0.6, theme.lily_dark);
    // The notch every lily pad has.
    let notch = pen.polygon(&[(cx, cy), (cx + 6.6, cy - 1.9), (cx + 6.6, cy + 1.5)]);
    pen.fill_color(&notch, theme.water_top);
    pen.fill_alpha(&pen.ellipse(cx - 1.6, cy - 1.5, 2.2, 1.1), WHITE, 0.22);
    if bloom {
        pen.fill_color(&pen.disc(cx - 1.6, cy - 1.0, 1.4), theme.petal);
        pen.fill_color(&pen.disc(cx - 1.6, cy - 1.0, 0.6), theme.pollen);
    }
}

fn flower(pen: &mut Pen<'_>, x: f32, y: f32) {
    let theme = pen.theme();
    pen.fill_alpha(
        &pen.capsule((x, y + 4.2), (x, y + 0.8), 0.4),
        theme.lily_dark,
        0.85,
    );
    for (dx, dy) in [(-1.0, -0.4), (1.0, -0.4), (0.0, -1.4), (0.0, 0.6)] {
        pen.fill_alpha(&pen.disc(x + dx + 0.4, y + dy + 0.6, 1.0), BLACK, 0.18);
        pen.fill_color(&pen.disc(x + dx, y + dy, 0.95), theme.petal);
    }
    pen.fill_color(&pen.disc(x, y, 0.7), theme.pollen);
}

/// The band across the board that announces how the match ended.
fn draw_banner(pen: &mut Pen<'_>, renderer: &Renderer, banner: &ResultBanner) {
    let theme = pen.theme();
    let width = renderer.width() as f32 / renderer.scale as f32;
    let height = renderer.height() as f32 / renderer.scale as f32;
    let left = (width - BAND.0) / 2.0;
    let top = (height - BAND.1) / 2.0;
    let band = pen.round_rect(left, top, BAND.0, BAND.1, 14.0);
    pen.shadow(&band, 0.0, 4.0, 8.0, 0.5);
    pen.fill_alpha(&band, theme.banner, 0.86);
    pen.stroke_color(&band, 1.2, with_alpha(theme.brass, 0.8));

    let (title, color, accent) = match banner.winner {
        Some(Side::Red) => ("RED WINS", theme.banner_win, theme.red_light),
        Some(Side::Blue) => ("BLUE WINS", theme.banner_win, theme.blue_light),
        None => ("DRAW", theme.banner_draw, theme.brass),
    };
    let shade = with_alpha(theme.banner, 0.9);
    // A large title, a rule in the winner's colour, and the reason beneath it.
    pen.text_centered(title, width / 2.0, top + 22.0, 3, color, shade);
    let rule = pen.round_rect(width / 2.0 - 70.0, top + 56.0, 140.0, 1.4, 0.7);
    pen.fill_color(&rule, accent);
    pen.text_centered(
        banner.reason.label(),
        width / 2.0,
        top + 70.0,
        1,
        theme.banner_text,
        shade,
    );
}
