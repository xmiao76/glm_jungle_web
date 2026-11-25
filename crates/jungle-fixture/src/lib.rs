//! The fixture opponent of the conformance host.
//!
//! It implements the same world as the entrant, always answers with legal index 0 and
//! draws a plain grey board that cannot be mistaken for the entrant's art. It exists so
//! that the release binary can be checked against a second, independent component.
wit_bindgen::generate!({
    path: "../../wit",
    world: "competitor",
});

use crate::exports::jungle::arena::game::{
    Animal, Metadata, Phase, PlyMove, Settings, Side as WireSide, Snapshot,
};
use crate::jungle::arena::display;
use jungle_render::Rgba;
use jungle_render::Terrain;
use jungle_render::canvas::Canvas;
use jungle_render::font;

/// One cell of the board, in pixels.
const CELL: i32 = 64;
const WIDTH: u32 = 448;
const HEIGHT: u32 = 576;

// The fixture's palette: flat greys, so nothing resembles the game's own board.
const INK: Rgba = [0.10, 0.10, 0.10, 1.0];
const LAND_LIGHT: Rgba = [0.91, 0.91, 0.88, 1.0];
const LAND_DARK: Rgba = [0.74, 0.74, 0.71, 1.0];
const WATER: Rgba = [0.42, 0.55, 0.70, 1.0];
const TRAP: Rgba = [0.80, 0.69, 0.47, 1.0];
const RED: Rgba = [0.85, 0.10, 0.10, 1.0];
const BLUE: Rgba = [0.10, 0.22, 0.85, 1.0];
const WHITE: Rgba = [1.0, 1.0, 1.0, 1.0];

struct Fixture;

impl crate::exports::jungle::arena::game::Guest for Fixture {
    fn info() -> Metadata {
        Metadata {
            title: "Fixture Opponent".to_owned(),
            game_version: "0.0.0".to_owned(),
            model: "fixture".to_owned(),
            code_agent: "fixture".to_owned(),
            model_platform: String::new(),
            github_url: jungle_identity::GITHUB_URL.to_owned(),
            engine_version: String::new(),
            runtime: "fixture".to_owned(),
            rules_id: jungle_identity::RULES_ID.to_owned(),
            rules_digest: jungle_identity::RULES_DIGEST.to_owned(),
        }
    }

    fn init(_config: Settings) {}

    fn choose_move(_state: Snapshot, _legal: Vec<PlyMove>, _node_budget: u32) -> u32 {
        0
    }

    fn render(state: Snapshot, flipped: bool, _progress: u16) {
        display::present(WIDTH as u16, HEIGHT as u16, &draw(&state, flipped));
    }
}

export!(Fixture);

/// Draws the fixture's board for one snapshot.
fn draw(state: &Snapshot, flipped: bool) -> Vec<u8> {
    let mut canvas = Canvas::filled(WIDTH, HEIGHT, INK);
    for square in 0..63u8 {
        let cell = i32::from(if flipped { 62 - square } else { square });
        let (x, y) = (cell % 7 * CELL, cell / 7 * CELL);
        let parity = (square / 7 + square % 7) % 2 == 1;
        let terrain = jungle_render::Renderer::terrain(square);
        let color = match terrain {
            Terrain::Land if parity => LAND_DARK,
            Terrain::Land => LAND_LIGHT,
            Terrain::Water => WATER,
            Terrain::Trap { .. } => TRAP,
            Terrain::Den { owner } => match owner {
                jungle_render::Side::Red => RED,
                jungle_render::Side::Blue => BLUE,
            },
        };
        canvas.fill_rect(x + 2, y + 2, 60, 60, color);
        if matches!(terrain, Terrain::Trap { .. }) {
            // A black ring marks a trap.
            for (dx, dy, w, h) in [
                (6, 6, 52, 4),
                (6, 54, 52, 4),
                (6, 10, 4, 44),
                (54, 10, 4, 44),
            ] {
                canvas.fill_rect(x + dx, y + dy, w, h, INK);
            }
        }
        if matches!(terrain, Terrain::Den { .. }) {
            font::draw(&mut canvas, "DEN", x + 24, y + 28, 1, WHITE);
        }
    }
    // The squares of the last move get a thick white frame.
    for square in state
        .history
        .last()
        .map(|ply| [ply.src, ply.dst])
        .unwrap_or_default()
    {
        let cell = i32::from(if flipped { 62 - square } else { square });
        let (x, y) = (cell % 7 * CELL, cell / 7 * CELL);
        for (dx, dy, w, h) in [(0, 0, 64, 4), (0, 60, 64, 4), (0, 4, 4, 56), (60, 4, 4, 56)] {
            canvas.fill_rect(x + dx, y + dy, w, h, WHITE);
        }
    }
    for (square, piece) in state.board.iter().enumerate().take(63) {
        let Some(piece) = piece else { continue };
        let cell = i32::from(if flipped {
            62 - square as u8
        } else {
            square as u8
        });
        let (x, y) = (cell % 7 * CELL, cell / 7 * CELL);
        let color = match piece.owner {
            WireSide::Red => RED,
            WireSide::Blue => BLUE,
        };
        canvas.fill_rect(x + 9, y + 9, 46, 46, INK);
        canvas.fill_rect(x + 12, y + 12, 40, 40, color);
        let code = code(piece.kind);
        font::draw(
            &mut canvas,
            code,
            x + 32 - font::width(code, 1) as i32 / 2,
            y + 28,
            1,
            WHITE,
        );
    }
    if state.status != Phase::Playing {
        canvas.fill_rect(24, 240, 400, 96, WHITE);
        canvas.fill_rect(28, 244, 392, 88, INK);
        let title = match state.winner {
            Some(WireSide::Red) => "RED WINS",
            Some(WireSide::Blue) => "BLUE WINS",
            None => "DRAW",
        };
        font::draw(
            &mut canvas,
            title,
            224 - font::width(title, 3) as i32 / 2,
            254,
            3,
            WHITE,
        );
        font::draw(
            &mut canvas,
            "FIXTURE",
            224 - font::width("FIXTURE", 1) as i32 / 2,
            304,
            1,
            WHITE,
        );
    }
    canvas.pixels
}

/// Three letters that name an animal on the fixture's pieces.
fn code(animal: Animal) -> &'static str {
    match animal {
        Animal::Rat => "RAT",
        Animal::Cat => "CAT",
        Animal::Dog => "DOG",
        Animal::Wolf => "WLF",
        Animal::Leopard => "LPR",
        Animal::Tiger => "TGR",
        Animal::Lion => "LIO",
        Animal::Elephant => "ELP",
    }
}
