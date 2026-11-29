//! The Arena entrant: the `jungle:arena/competitor@1.0.0` world over `jungle-entry`.
//!
//! The component imports `display` and nothing else, and exports `game`. Each wasm
//! instance is one seat of one match: all state lives in thread-locals, which are
//! private to the instance.
//!
//! A panic in here is a trap, and a trap costs the game: the WebAssembly target this is
//! built for cannot unwind, so nothing catches one, whatever a profile says. What stands
//! between a bug and a forfeit is the adapter being total over everything a host can
//! send. That is tested where a panic fails the test, on the native target, with the
//! checks that only debug builds make switched on.
//!
//! Layout wit-bindgen 0.61 generates for this world: imports live under
//! `crate::<namespace>::<package>::<interface>`, exports under `crate::exports::...`.
wit_bindgen::generate!({
    path: "../../wit",
    world: "competitor",
});

use crate::exports::jungle::arena::game::{
    Animal, Level, Metadata, Phase, Settings, Side, Snapshot,
};
use crate::jungle::arena::display;
use jungle_entry::Status;
use jungle_render::{FRAME_HEIGHT, FRAME_WIDTH, Side as BoardSide};
use std::cell::RefCell;

thread_local! {
    static ENTRANT: RefCell<jungle_entry::Competitor> = RefCell::new(jungle_entry::Competitor::default());
}

struct Arena;

impl crate::exports::jungle::arena::game::Guest for Arena {
    fn info() -> Metadata {
        let metadata = jungle_entry::metadata();
        Metadata {
            title: metadata.title,
            game_version: metadata.game_version,
            model: metadata.model,
            code_agent: metadata.code_agent,
            model_platform: metadata.model_platform,
            github_url: metadata.github_url,
            engine_version: metadata.engine_version,
            runtime: metadata.runtime,
            rules_id: metadata.rules_id,
            rules_digest: metadata.rules_digest,
        }
    }

    fn init(config: Settings) {
        ENTRANT.with(|entrant| {
            entrant.borrow_mut().init(jungle_entry::Settings {
                seat: board_side(config.seat),
                difficulty: match config.difficulty {
                    Level::Easy => jungle_entry::Level::Easy,
                    Level::Medium => jungle_entry::Level::Medium,
                    Level::Hard => jungle_entry::Level::Hard,
                },
                seed: config.seed,
            })
        });
    }

    fn choose_move(
        state: Snapshot,
        legal: Vec<crate::exports::jungle::arena::game::PlyMove>,
        node_budget: u32,
    ) -> u32 {
        let state = entry_snapshot(state);
        let legal: Vec<(u8, u8)> = legal.iter().map(|ply| (ply.src, ply.dst)).collect();
        // The adapter keeps its answers inside the list it is given; the bound makes
        // sure of it whoever calls, as an index outside the list forfeits the game.
        let last = legal.len().saturating_sub(1) as u32;
        let chosen = ENTRANT.with(|entrant| {
            entrant
                .borrow_mut()
                .choose_move(&state, &legal, node_budget)
        });
        chosen.min(last)
    }

    fn render(state: Snapshot, flipped: bool, progress: u16) {
        let frame = ENTRANT.with(|entrant| {
            let state = entry_snapshot(state);
            entrant.borrow_mut().render(&state, flipped, progress)
        });
        display::present(FRAME_WIDTH as u16, FRAME_HEIGHT as u16, &frame);
    }
}

export!(Arena);

fn board_side(side: Side) -> BoardSide {
    match side {
        Side::Red => BoardSide::Red,
        Side::Blue => BoardSide::Blue,
    }
}
fn entry_snapshot(state: Snapshot) -> jungle_entry::Snapshot {
    jungle_entry::Snapshot {
        rev: state.rev,
        board: state
            .board
            .into_iter()
            .map(|piece| {
                piece.map(|piece| jungle_render::Piece {
                    side: board_side(piece.owner),
                    animal: match piece.kind {
                        Animal::Rat => jungle_render::Animal::Rat,
                        Animal::Cat => jungle_render::Animal::Cat,
                        Animal::Dog => jungle_render::Animal::Dog,
                        Animal::Wolf => jungle_render::Animal::Wolf,
                        Animal::Leopard => jungle_render::Animal::Leopard,
                        Animal::Tiger => jungle_render::Animal::Tiger,
                        Animal::Lion => jungle_render::Animal::Lion,
                        Animal::Elephant => jungle_render::Animal::Elephant,
                    },
                })
            })
            .collect(),
        first_side: board_side(state.first_side),
        to_play: board_side(state.to_play),
        history: state
            .history
            .into_iter()
            .map(|ply| (ply.src, ply.dst))
            .collect(),
        no_capture_plies: state.no_capture_plies,
        status: match state.status {
            Phase::Playing => Status::Playing,
            Phase::Won => Status::Won,
            Phase::Drawn => Status::Drawn,
            Phase::Forfeited => Status::Forfeited,
        },
        winner: state.winner.map(board_side),
        reason: state.reason,
    }
}
