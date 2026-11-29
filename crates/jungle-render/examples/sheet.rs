//! Renders review sheets of the board art.
//!
//! ```sh
//! cargo run -p jungle-render --example sheet
//! ```
//!
//! Writes `sprites.png`, `frames.png`, `animation.png` and `zoom.png` to `generated/render`.
use jungle_render::png;
use jungle_render::{
    Animal, Canvas, FrameView, Piece, Reason, Renderer, ResultBanner, Side, Terrain,
};
use std::path::Path;

/// The canonical opening: Blue at the top, Red at the bottom.
fn opening() -> Vec<Option<Piece>> {
    // Starting squares by ascending rank, from the rules profile.
    const RED: [usize; 8] = [48, 50, 54, 44, 46, 56, 62, 42];
    const BLUE: [usize; 8] = [14, 12, 8, 18, 16, 6, 0, 20];
    let mut board = vec![None; 63];
    for (rank, animal) in Animal::ALL.into_iter().enumerate() {
        board[RED[rank]] = Some(Piece {
            side: Side::Red,
            animal,
        });
        board[BLUE[rank]] = Some(Piece {
            side: Side::Blue,
            animal,
        });
    }
    board
}

fn main() {
    let out = Path::new("generated/render");
    sprites(out);
    frames(out);
    animation(out);
    zoom(out);
    println!("sheets written to {}", out.display());
}

/// Every sprite at twice the base scale, on the page background.
fn sprites(out: &Path) {
    let scale = 2;
    let renderer = Renderer::new(scale);
    let cell = renderer.cell() as i32;
    let mut sheet = Canvas::filled(10 * cell as u32, 3 * cell as u32, hex("#141a22"));
    let tiles = [
        (Terrain::Land, false),
        (Terrain::Land, true),
        (Terrain::Water, false),
        (Terrain::Water, true),
        (Terrain::Trap { owner: Side::Red }, false),
        (Terrain::Den { owner: Side::Red }, false),
        (Terrain::Den { owner: Side::Blue }, false),
    ];
    for (index, (terrain, parity)) in tiles.iter().enumerate() {
        sheet.blit(
            renderer.sprites.tile(*terrain, *parity),
            index as i32 * cell,
            0,
        );
    }
    for (index, marker) in [
        &renderer.sprites.selection,
        &renderer.sprites.quiet,
        &renderer.sprites.capture,
    ]
    .into_iter()
    .enumerate()
    {
        // Markers sit on land, so lay a tile underneath each.
        sheet.blit(&renderer.sprites.land[0], (7 + index) as i32 * cell, 0);
        sheet.blit(marker, (7 + index) as i32 * cell, 0);
    }
    for (row, side) in [Side::Red, Side::Blue].into_iter().enumerate() {
        for (column, animal) in Animal::ALL.into_iter().enumerate() {
            sheet.blit(
                renderer.sprites.piece(Piece { side, animal }),
                column as i32 * cell,
                (row as i32 + 1) * cell,
            );
        }
        // The same pieces on the opposite colour of grass, to judge the shadows.
        for column in 8..10 {
            sheet.blit(
                &renderer.sprites.land[1],
                column * cell,
                (row as i32 + 1) * cell,
            );
        }
    }
    png::write(&out.join("sprites.png"), &sheet).expect("write sprites sheet");
}

/// Whole frames at the Arena's scale: opening, flipped opening, a position with markers,
/// and two results.
fn frames(out: &Path) {
    let renderer = Renderer::new(1);
    let (width, height) = (renderer.width(), renderer.height());
    let mut sheet = Canvas::filled(width * 5, height, hex("#141a22"));
    let board = opening();
    let views = [
        FrameView {
            board: &board,
            to_play: Some(Side::Red),
            ..Default::default()
        },
        FrameView {
            board: &board,
            flipped: true,
            to_play: Some(Side::Red),
            ..Default::default()
        },
        FrameView {
            board: &board,
            last_move: Some((42, 35)),
            to_play: Some(Side::Blue),
            result: None,
            ..Default::default()
        },
        FrameView {
            board: &board,
            to_play: None,
            result: Some(ResultBanner {
                winner: Some(Side::Red),
                reason: Reason::Den,
            }),
            ..Default::default()
        },
        FrameView {
            board: &board,
            to_play: None,
            result: Some(ResultBanner {
                winner: None,
                reason: Reason::NoCapture,
            }),
            ..Default::default()
        },
    ];
    for (index, view) in views.iter().enumerate() {
        let frame = renderer.draw(view);
        sheet.blit(&frame, index as i32 * width as i32, 0);
    }
    // Selection and destinations are the shell's overlays; show them on the third frame.
    let (x, y) = renderer.cell_origin(Renderer::display_cell(42, false));
    sheet.blit(&renderer.sprites.selection, 2 * width as i32 + x, y);
    for square in [35, 41, 49] {
        let (x, y) = renderer.cell_origin(Renderer::display_cell(square, false));
        sheet.blit(&renderer.sprites.quiet, 2 * width as i32 + x, y);
    }
    png::write(&out.join("frames.png"), &sheet).expect("write frames sheet");
}

/// One move in four steps of its animation, the board reduced to its lower half.
fn animation(out: &Path) {
    let renderer = Renderer::new(1);
    let mut board = vec![None; 63];
    board[35] = Some(Piece {
        side: Side::Red,
        animal: Animal::Elephant,
    });
    board[54] = Some(Piece {
        side: Side::Red,
        animal: Animal::Dog,
    });
    let (width, height) = (renderer.width(), renderer.height());
    let row_height = height / 2;
    let mut sheet = Canvas::filled(width, row_height * 4, hex("#141a22"));
    for (index, progress) in [0u16, 333, 666, 1000].into_iter().enumerate() {
        let view = FrameView {
            board: &board,
            last_move: Some((42, 35)),
            progress,
            to_play: Some(Side::Blue),
            ..Default::default()
        };
        let frame = renderer.draw(&view);
        // Keep the lower half of the board, where the piece travels.
        let mut row = Canvas::new(width, row_height);
        row.blit(&frame, 0, row_height as i32 - height as i32);
        sheet.blit(&row, 0, index as i32 * row_height as i32);
    }
    png::write(&out.join("animation.png"), &sheet).expect("write animation sheet");
}

/// The lower five rows at twice the Arena scale, with every marker in place, to judge
/// the fine detail of the art.
fn zoom(out: &Path) {
    let renderer = Renderer::new(2);
    let mut board = opening();
    // A blue wolf steps next to the red elephant, which can capture it.
    board[43] = board[44].take();
    let view = FrameView {
        board: &board,
        last_move: Some((44, 43)),
        to_play: Some(Side::Red),
        ..Default::default()
    };
    let frame = renderer.draw(&view);
    let cell = renderer.cell();
    // Rows 3 to 8: the river, Red's traps and den.
    let mut crop = Canvas::new(frame.width, cell * 6);
    crop.blit(&frame, 0, -(cell as i32 * 3));
    let overlays = |crop: &mut Canvas, sprite: &Canvas, square: u8| {
        let (x, y) = renderer.cell_origin(Renderer::display_cell(square, false));
        crop.blit(sprite, x, y - cell as i32 * 3);
    };
    overlays(&mut crop, &renderer.sprites.selection, 42);
    overlays(&mut crop, &renderer.sprites.capture, 43);
    for square in [35, 41, 49] {
        overlays(&mut crop, &renderer.sprites.quiet, square);
    }
    png::write(&out.join("zoom.png"), &crop).expect("write zoom sheet");
}

fn hex(text: &str) -> jungle_render::Rgba {
    jungle_render::canvas::hex(text)
}
