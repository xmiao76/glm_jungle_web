//! The Arena entrant: the `jungle:arena/competitor@1.0.0` world over `jungle-entry`.
//!
//! The component imports `display` and nothing else, and exports `game`. Each wasm
//! instance is one seat of one match: all state lives in thread-locals, which are
//! private to the instance.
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
use std::panic::{AssertUnwindSafe, catch_unwind};

/// The colour shown before any frame was drawn, should the very first one fail.
const BLANK: [u8; 4] = [0x2a, 0x24, 0x1c, 0xff];

thread_local! {
    static ENTRANT: RefCell<jungle_entry::Competitor> = RefCell::new(jungle_entry::Competitor::default());
    static LAST_FRAME: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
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
        // A trap in here forfeits the game. Should anything go wrong, the first move of
        // the list is still a legal answer.
        let last = legal.len().saturating_sub(1) as u32;
        let chosen = ENTRANT.with(|entrant| {
            let mut entrant = entrant.borrow_mut();
            catch_unwind(AssertUnwindSafe(|| {
                entrant.choose_move(&state, &legal, node_budget)
            }))
            .unwrap_or(0)
        });
        chosen.min(last)
    }

    fn render(state: Snapshot, flipped: bool, progress: u16) {
        let drawn = ENTRANT.with(|entrant| {
            let mut entrant = entrant.borrow_mut();
            let state = entry_snapshot(state);
            catch_unwind(AssertUnwindSafe(|| {
                entrant.render(&state, flipped, progress)
            }))
        });
        let frame = match drawn {
            Ok(frame) => {
                LAST_FRAME.with(|last| *last.borrow_mut() = frame.clone());
                frame
            }
            // A bad frame only costs this board a resync; repeat the last good one.
            Err(_) => LAST_FRAME.with(|last| {
                let mut last = last.borrow_mut();
                if last.len() != FRAME_BYTES {
                    *last = BLANK.repeat(FRAME_BYTES / 4);
                }
                last.clone()
            }),
        };
        display::present(FRAME_WIDTH as u16, FRAME_HEIGHT as u16, &frame);
    }
}

export!(Arena);

/// Bytes in one 448 by 576 RGBA8 frame.
const FRAME_BYTES: usize = FRAME_WIDTH as usize * FRAME_HEIGHT as usize * 4;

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
