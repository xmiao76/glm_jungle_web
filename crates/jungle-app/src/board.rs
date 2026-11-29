//! The board on the page: the canvas the renderer draws into, and the marks placed
//! over it for selection, destinations, the keyboard cursor and a moving piece.
use crate::art::{Art, BOARD_PIXELS};
use crate::geometry::{self, Point, Step};
use crate::pixels;
use crate::shared::Shared;
use jungle_render::{FrameView, Piece, Side};
use std::rc::Rc;
use web_sys::{HtmlCanvasElement, KeyboardEvent, PointerEvent};
use yew::prelude::*;

/// A move being animated: a piece travelling from one square to another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Flight {
    pub from: u8,
    pub to: u8,
    /// The moving piece, as the rules engine codes it.
    pub piece: u8,
    /// The piece it captures, if any.
    pub captured: Option<u8>,
}

/// Everything the board shows.
#[derive(Clone, Debug, PartialEq)]
pub struct BoardView {
    /// The 63 squares as the rules engine codes them: 0 for an empty square. While a
    /// move is animated this is the position before it.
    pub grid: Rc<[u8; 63]>,
    pub flipped: bool,
    pub last_move: Option<(u8, u8)>,
    /// The side to move, whose den is lit; `None` after the game.
    pub to_play: Option<Side>,
    pub selection: Option<u8>,
    /// Squares the selected piece can move to.
    pub quiet: Rc<[u8]>,
    /// Squares the selected piece can capture on.
    pub captures: Rc<[u8]>,
    pub cursor: Option<u8>,
    pub flight: Option<Flight>,
    /// Whether pointing at the board does anything.
    pub interactive: bool,
}

#[derive(Properties, PartialEq)]
pub struct BoardProps {
    pub view: BoardView,
    pub art: Shared<Art>,
    pub on_square: Callback<u8>,
    pub on_step: Callback<Step>,
    pub on_confirm: Callback<()>,
}

/// The position of a square's cell, as an inline style.
fn cell_style(square: u8, flipped: bool) -> String {
    let rect = geometry::cell(square, flipped);
    format!(
        "left:{:.4}%;top:{:.4}%;width:{:.4}%;height:{:.4}%;",
        rect.x * 100.0,
        rect.y * 100.0,
        rect.width * 100.0,
        rect.height * 100.0
    )
}

/// The path of a moving piece and how long it takes, as custom properties the
/// animation reads. The places are shares of the board's width and height, in the
/// units of the board as a size container (`cqw`, `cqh`), so that the page can move the
/// piece with a transformation. The time is the shell's own, so the page's animation
/// and the shell's idea of when the move lands cannot disagree.
fn flight_style(flight: &Flight, flipped: bool) -> String {
    let (from, to) = (geometry::cell(flight.from, flipped), geometry::cell(flight.to, flipped));
    format!(
        "--x0:{:.4}cqw;--y0:{:.4}cqh;--dx:{:.4}cqw;--dy:{:.4}cqh;--ms:{}ms;",
        from.x * 100.0,
        from.y * 100.0,
        (to.x - from.x) * 100.0,
        (to.y - from.y) * 100.0,
        crate::state::MOVE_ANIMATION_MS
    )
}

/// Draws the settled position on the canvas.
fn draw(canvas: &HtmlCanvasElement, art: &Art, view: &BoardView) {
    let board: Vec<Option<Piece>> = view.grid.iter().map(|&code| Piece::of(code)).collect();
    let frame = art.renderer.draw(&FrameView {
        board: &board,
        flipped: view.flipped,
        last_move: view.last_move,
        progress: 1000,
        to_play: view.to_play,
        result: None,
    });
    // Should the redraw fail, the board stays as it was and the console says why.
    if let Err(error) = pixels::paint(canvas, &frame) {
        crate::report("The board could not be redrawn.", &error);
    }
}

/// A point of the board, as fractions of its size.
fn point_of(canvas: &HtmlCanvasElement, event: &PointerEvent) -> Option<Point> {
    let rect = canvas.get_bounding_client_rect();
    (rect.width() > 0.0 && rect.height() > 0.0).then(|| Point {
        x: (f64::from(event.client_x()) - rect.left()) / rect.width(),
        y: (f64::from(event.client_y()) - rect.top()) / rect.height(),
    })
}

#[function_component(Board)]
pub fn board(props: &BoardProps) -> Html {
    let canvas = use_node_ref();
    let view = props.view.clone();
    let art = props.art.clone();
    let art: &Art = &art;

    // The canvas is redrawn when the position it shows changes, and only then.
    {
        let canvas = canvas.clone();
        let art = props.art.clone();
        let view = view.clone();
        use_effect_with(
            (view.grid.clone(), view.flipped, view.last_move, view.to_play),
            move |_| {
                if let Some(canvas) = canvas.cast::<HtmlCanvasElement>() {
                    draw(&canvas, &art, &view);
                }
            },
        );
    }

    let on_pointer = {
        let canvas = canvas.clone();
        let on_square = props.on_square.clone();
        let flipped = view.flipped;
        // The listener is passive, as pointer listeners are on the page: it reads the
        // pointer and cancels nothing. Selecting and dragging are kept off the board by
        // the stylesheet instead.
        Callback::from(move |event: PointerEvent| {
            let square = canvas
                .cast::<HtmlCanvasElement>()
                .and_then(|canvas| point_of(&canvas, &event))
                .and_then(|point| geometry::square_at(point, flipped));
            // Only the main button selects; a right-click does nothing.
            if event.button() == 0
                && let Some(square) = square
            {
                on_square.emit(square);
            }
        })
    };
    let on_key = {
        let on_step = props.on_step.clone();
        let on_confirm = props.on_confirm.clone();
        Callback::from(move |event: KeyboardEvent| {
            let step = match event.key().as_str() {
                "ArrowUp" => Some(Step::Up),
                "ArrowDown" => Some(Step::Down),
                "ArrowLeft" => Some(Step::Left),
                "ArrowRight" => Some(Step::Right),
                "Enter" | " " => {
                    event.prevent_default();
                    on_confirm.emit(());
                    None
                }
                _ => None,
            };
            if let Some(step) = step {
                event.prevent_default();
                on_step.emit(step);
            }
        })
    };
    let flipped = view.flipped;
    let marker = |class: &str, square: u8, source: &str| {
        html! {
            <img class={classes!("marker", class.to_owned())} src={source.to_owned()} style={cell_style(square, flipped)}
                 alt="" draggable="false" />
        }
    };

    html! {
        <div class="board" tabindex="0" role="application"
             aria-label="The game board. Use the arrow keys to move the cursor and Enter to select a piece or move it."
             data-flipped={flipped.to_string()} data-interactive={view.interactive.to_string()}
             onpointerdown={on_pointer} onkeydown={on_key}>
            <canvas ref={canvas} width={BOARD_PIXELS.0.to_string()} height={BOARD_PIXELS.1.to_string()} />
            if let Some(square) = view.selection { { marker("marker--select", square, &art.selection) } }
            for square in view.quiet.iter() { { marker("marker--quiet", *square, &art.quiet) } }
            for square in view.captures.iter() { { marker("marker--capture", *square, &art.capture) } }
            if let Some(square) = view.cursor {
                <div class="cursor" style={cell_style(square, flipped)}></div>
            }
            if let Some(flight) = view.flight {
                if let Some(captured) = flight.captured {
                    <img class="fallen" src={art.coded(captured).to_owned()} style={cell_style(flight.to, flipped)} alt="" draggable="false" />
                }
                <img class="flying" src={art.coded(flight.piece).to_owned()} style={flight_style(&flight, flipped)} alt="" draggable="false" />
            }
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_move_is_described_to_the_page_in_units_of_the_board() {
        // The elephant's opening move, 42 to 35: one cell up, in a seventh of the board's
        // width and a ninth of its height, whichever way the board faces.
        let flight = Flight {
            from: 42,
            to: 35,
            piece: 16,
            captured: None,
        };
        assert_eq!(
            flight_style(&flight, false),
            "--x0:0.0000cqw;--y0:66.6667cqh;--dx:0.0000cqw;--dy:-11.1111cqh;--ms:240ms;"
        );
        assert_eq!(
            flight_style(&flight, true),
            "--x0:85.7143cqw;--y0:22.2222cqh;--dx:0.0000cqw;--dy:11.1111cqh;--ms:240ms;"
        );
    }

    #[test]
    fn a_cell_is_described_as_a_share_of_the_board() {
        assert_eq!(
            cell_style(0, false),
            "left:0.0000%;top:0.0000%;width:14.2857%;height:11.1111%;"
        );
        // Flipped, square 0 is shown in the last cell.
        assert_eq!(
            cell_style(0, true),
            "left:85.7143%;top:88.8889%;width:14.2857%;height:11.1111%;"
        );
    }
}
