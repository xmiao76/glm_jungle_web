//! How long the renderer takes to draw a frame, at each scale it supports.
//!
//! ```sh
//! cargo run --release -p jungle-render --example frame_time
//! ```
//!
//! Prints, per scale, the median time of building a renderer (which draws and caches
//! every sprite) together with its first frame, and the median time of one settled frame
//! after that. The page draws its board at scale 2 on its own thread each time the
//! position changes, so that number is a hitch in the page unless it is small.
use jungle_render::{Animal, FrameView, Piece, Renderer, Side};
use std::hint::black_box;
use std::time::Instant;

/// The canonical opening: Blue at the top, Red at the bottom.
fn opening() -> Vec<Option<Piece>> {
    const RED: [usize; 8] = [48, 50, 54, 44, 46, 56, 62, 42];
    const BLUE: [usize; 8] = [14, 12, 8, 18, 16, 6, 0, 20];
    let mut board = vec![None; 63];
    for (rank, animal) in Animal::ALL.into_iter().enumerate() {
        board[RED[rank]] = Some(Piece { side: Side::Red, animal });
        board[BLUE[rank]] = Some(Piece { side: Side::Blue, animal });
    }
    board
}

/// The median of a sample, in microseconds.
fn median(sample: &mut [u128]) -> f64 {
    sample.sort_unstable();
    sample[sample.len() / 2] as f64 / 1000.0
}

fn main() {
    let board = opening();
    let view = FrameView {
        board: &board,
        flipped: false,
        last_move: Some((42, 35)),
        progress: 1000,
        to_play: Some(Side::Blue),
        result: None,
    };
    const DRAWS: usize = 31;
    println!("{:<6} {:>10} {:>22} {:>14}", "scale", "pixels", "renderer and first frame", "a frame");
    for scale in 1..=jungle_render::MAX_SCALE {
        let mut building = [0_u128; DRAWS];
        let mut pixels = 0;
        for slot in &mut building {
            let started = Instant::now();
            let frame = Renderer::new(scale).draw(&view);
            *slot = started.elapsed().as_micros();
            pixels = frame.width * frame.height;
        }
        let renderer = Renderer::new(scale);
        let mut drawing = [0_u128; DRAWS];
        for slot in &mut drawing {
            let started = Instant::now();
            black_box(renderer.draw(&view));
            *slot = started.elapsed().as_micros();
        }
        println!(
            "{:<6} {:>10} {:>19.1} ms {:>11.1} ms",
            scale,
            pixels,
            median(&mut building),
            median(&mut drawing)
        );
    }
}
