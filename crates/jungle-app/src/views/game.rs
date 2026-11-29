//! The board and everything around it while a game is on.
use super::{press, widgets::Button};
use crate::state::Msg;
use crate::art::Art;
use crate::board::{Board, BoardView};
use crate::icons;
use crate::session::{Mode, MoveNote, Session};
use crate::shared::Shared;
use crate::state::SearchInfo;
use jungle_entry::Level;
use jungle_render::{Animal, Side};
use web_sys::HtmlElement;
use yew::prelude::*;

/// The game as the screen shows it.
#[derive(Clone, PartialEq)]
pub struct GameView {
    pub session: Shared<Session>,
    pub board: BoardView,
    pub search: Option<SearchInfo>,
    /// Blue's share of the position in percent, by the engine's latest score.
    pub eval_blue: Option<f64>,
    /// What the page should say about the engine, if anything.
    pub engine_error: Option<String>,
    pub muted: bool,
}

#[derive(Properties, PartialEq)]
pub struct GameProps {
    pub view: GameView,
    pub art: Shared<Art>,
    pub send: Callback<Msg>,
}

fn level_name(level: Level) -> &'static str {
    match level {
        Level::Easy => "Easy",
        Level::Medium => "Medium",
        Level::Hard => "Hard",
    }
}

/// A score in the engine's units, signed.
fn score_text(score: f64) -> String {
    let points = score / 10.0;
    if points >= 0.5 {
        format!("+{points:.0}")
    } else if points <= -0.5 {
        format!("−{:.0}", -points)
    } else {
        "0".to_owned()
    }
}

/// A number of positions, shortened.
fn count_text(nodes: u64) -> String {
    if nodes >= 1_000_000 {
        format!("{:.2}M", nodes as f64 / 1_000_000.0)
    } else if nodes >= 1_000 {
        format!("{:.0}k", nodes as f64 / 1_000.0)
    } else {
        nodes.to_string()
    }
}

/// One of the two players at the board.
fn player(side: Side, game: &Session, art: &Art) -> Html {
    let setup = game.setup;
    let is_engine = setup.mode == Mode::AiVsAi || side == setup.engine();
    let name = match (setup.mode, is_engine) {
        (Mode::HumanVsAi, false) => "You".to_owned(),
        (_, true) if setup.mode == Mode::AiVsAi => format!("{side} engine"),
        _ => format!("Engine · {}", level_name(setup.difficulty)),
    };
    let thinking = is_engine && game.is_playing() && game.to_play() == side && !game.paused;
    let captured: Vec<Animal> = game
        .captured_by(side)
        .iter()
        .map(|&rank| Animal::ALL[usize::from(rank.saturating_sub(1))])
        .collect();
    html! {
        <div class="player" data-side={side.to_string().to_lowercase()} data-thinking={thinking.to_string()}>
            <img class="player__token" src={art.piece(side, Animal::Lion).to_owned()} alt="" />
            <div class="player__text">
                <span class="player__name">{ name }</span>
                if !captured.is_empty() {
                    <span class="player__taken" aria-label={format!("Captured: {}", captured.len())}>
                        { for captured.into_iter().map(|animal| html! {
                            <img class="player__captured" src={art.piece(side.other(), animal).to_owned()}
                                alt={format!("A captured {animal}")} title={animal.to_string()} />
                        }) }
                    </span>
                }
            </div>
            if thinking {
                <span class="thinking" role="status" aria-label="Thinking">
                    <i></i><i></i><i></i>
                </span>
            }
        </div>
    }
}

/// One side's cell of a row in the move list: the move under its side's heading, or
/// nothing when that side has not moved yet in the pair.
fn cell(moves: &[MoveNote], side: Side, tone: &'static str) -> Html {
    let note = moves.iter().find(|note| note.side == side);
    let class = classes!("moves__move", tone, note.is_some_and(|note| note.capture).then_some("is-capture"));
    html! {
        <span class={class}>
            if let Some(note) = note {
                // The column says which side moved to the eye; this says it to a screen reader.
                <span class="visually-hidden">{ format!("{} ", side) }</span>
                <span class="moves__text">{ note.movement() }</span>
            }
        </span>
    }
}

/// One row of the move list: a move number, then Red's move and Blue's move.
fn row(number: usize, moves: &[MoveNote]) -> Html {
    html! {
        <li class="moves__row">
            <span class="moves__number">{ format!("{number}.") }</span>
            { cell(moves, Side::Red, "moves__move--red") }
            { cell(moves, Side::Blue, "moves__move--blue") }
        </li>
    }
}

#[function_component(GameScreen)]
pub fn game_screen(props: &GameProps) -> Html {
    let view = &props.view;
    let game: &Session = &view.session;
    let setup = game.setup;
    let art = props.art.clone();
    let send = props.send.clone();
    let (top, bottom) = if view.board.flipped {
        (Side::Red, Side::Blue)
    } else {
        (Side::Blue, Side::Red)
    };
    let outcome = game.outcome();
    let (headline, detail) = match outcome.map(|outcome| crate::text::result(outcome, setup)) {
        Some(result) => result,
        None => (crate::text::turn(game), String::new()),
    };
    let show_result = outcome.is_some() && view.board.flight.is_none();
    let engine_line = match view.search {
        Some(info) if info.done => {
            format!("Depth {} · Score {} · {} positions", info.depth, score_text(info.score), count_text(info.nodes))
        }
        Some(_) => "Thinking…".to_owned(),
        None => String::new(),
    };
    let title = format!("{} · {}", setup.mode.label(), level_name(setup.difficulty));

    // Keep the latest move in view.
    let list = use_node_ref();
    {
        let list = list.clone();
        use_effect_with(view.session.clone(), move |_| {
            if let Some(list) = list.cast::<HtmlElement>() {
                list.set_scroll_top(list.scroll_height());
            }
        });
    }
    let rows: Vec<(usize, &[MoveNote])> = game
        .notes()
        .chunks(2)
        .enumerate()
        .map(|(index, pair)| (index + 1, pair))
        .collect();
    let undo_hint = if setup.mode == Mode::AiVsAi {
        "Undo (U): takes back two moves and pauses"
    } else {
        "Undo (U): takes back your last move and the engine's reply"
    };

    html! {
        <main class="screen game">
            <header class="game__bar">
                <button type="button" class="icon-button" title="Menu (Escape)" aria-label="Back to the menu"
                    onclick={press(&send, (), |_| Msg::ToMenu)}>
                    { icons::icon(icons::BACK) }
                </button>
                <h1 class="game__title">{ title }</h1>
                <div class="game__tools">
                    <button type="button" class="icon-button" title={undo_hint.to_owned()} aria-label="Undo" alt="Undo"
                        disabled={!game.can_undo()} onclick={press(&send, (), |_| Msg::Undo)}>
                        { icons::icon(icons::UNDO) }
                    </button>
                    <button type="button" class="icon-button" title="Flip board (F)" aria-label="Flip board"
                        onclick={press(&send, (), |_| Msg::Flip)}>
                        { icons::icon(icons::FLIP) }
                    </button>
                    <button type="button" class="icon-button" title="Sound (M)" aria-label="Sound"
                        aria-pressed={view.muted.to_string()} onclick={press(&send, (), |_| Msg::Mute)}>
                        { icons::icon(if view.muted { icons::SOUND_OFF } else { icons::SOUND_ON }) }
                    </button>
                </div>
            </header>

            <div class="game__layout">
                <section class="game__board">
                    { player(top, game, &art) }
                    <div class="board-frame">
                        <Board view={view.board.clone()} art={art.clone()}
                            on_square={send.reform(Msg::Square)} on_step={send.reform(Msg::Step)}
                            on_confirm={send.reform(|_: ()| Msg::Confirm)} />
                        if show_result {
                            <div class="result" role="dialog" aria-label="Result">
                                <div class="card result__card">
                                    <p class="eyebrow">{ "Game over" }</p>
                                    <h2 class="result__title">{ headline.clone() }</h2>
                                    <p class="result__detail">{ detail.clone() }</p>
                                    <div class="result__actions">
                                        <Button primary={true} label="Play again" on_press={send.reform(|_: ()| Msg::NewGame)} />
                                        <Button label="Change setup" on_press={send.reform(|_: ()| Msg::ToMenu)} />
                                    </div>
                                </div>
                            </div>
                        }
                    </div>
                    { player(bottom, game, &art) }
                </section>

                <aside class="game__panel">
                    <section class="card status" aria-label="Status">
                        <h2 class="status__headline">{ headline }</h2>
                        <p class="status__detail">
                            { if detail.is_empty() { format!("Move {} · the light marks the den of the side to move", game.plies() / 2 + 1) } else { detail.clone() } }
                        </p>
                        <div class="eval" role="img"
                            aria-label={format!("Blue holds {:.0} percent of the position", view.eval_blue.unwrap_or(50.0))}>
                            <div class="eval__blue" style={format!("width:{:.1}%", view.eval_blue.unwrap_or(50.0))}></div>
                        </div>
                        <p class="eval__legend" aria-hidden="true"><span>{ "Blue" }</span><span>{ "Red" }</span></p>
                        <p class="status__engine" data-searching={(view.search.is_some_and(|info| !info.done)).to_string()}>
                            { engine_line }
                        </p>
                        if let Some(error) = &view.engine_error {
                            <p class="status__error" role="status">{ error.clone() }</p>
                        }
                    </section>

                    <section class="card moves" aria-label="Moves">
                        <h2 class="card__title">{ "Moves" }</h2>
                        <ol class="moves__list" ref={list}>
                            if !rows.is_empty() {
                                <li class="moves__row moves__row--head" aria-hidden="true">
                                    <span></span>
                                    <span class="moves__side moves__side--red">{ "Red" }</span>
                                    <span class="moves__side moves__side--blue">{ "Blue" }</span>
                                </li>
                            }
                            { for rows.iter().map(|(number, pair)| row(*number, pair)) }
                        </ol>
                    </section>

                    <section class="card controls" aria-label="Controls">
                        if setup.mode == Mode::AiVsAi {
                            <Button label={if game.paused { "Resume" } else { "Pause" }.to_owned()}
                                icon={if game.paused { icons::PLAY } else { icons::PAUSE }}
                                hint="Pause or resume the game" disabled={!game.is_playing()}
                                on_press={send.reform(|_: ()| Msg::Pause)} />
                        }
                        <Button label="Undo" hint={undo_hint.to_owned()} disabled={!game.can_undo()}
                            on_press={send.reform(|_: ()| Msg::Undo)} />
                        <Button label="New game" hint="Start this game again from the beginning"
                            on_press={send.reform(|_: ()| Msg::NewGame)} />
                        <Button label="Menu" hint="Back to the menu (Escape)" on_press={send.reform(|_: ()| Msg::ToMenu)} />
                        <p class="controls__keys">
                            { "Keys: arrows move the cursor · Enter selects and moves · U undo · F flip · M sound · Escape menu" }
                        </p>
                    </section>
                </aside>
            </div>
        </main>
    }
}
