//! The main menu: setting up a game, the way into the rules and the Arena download,
//! and who made the game.
use super::{field, segmented};
use crate::state::Msg;
use crate::art::Art;
use crate::icons;
use crate::session::{Mode, Setup};
use crate::shared::Shared;
use jungle_entry::{Level, Metadata};
use jungle_render::{Animal, Side};
use yew::prelude::*;

#[derive(Properties, PartialEq)]
pub struct MenuProps {
    pub setup: Setup,
    pub muted: bool,
    pub art: Shared<Art>,
    pub metadata: Metadata,
    pub send: Callback<Msg>,
}

/// A click that sends a message.
pub fn press<M: 'static + Clone>(send: &Callback<Msg>, message: M, wrap: fn(M) -> Msg) -> Callback<MouseEvent> {
    let send = send.clone();
    Callback::from(move |_| send.emit(wrap(message.clone())))
}

#[function_component(MenuScreen)]
pub fn menu_screen(props: &MenuProps) -> Html {
    let send = props.send.clone();
    let setup = props.setup;
    let art = &props.art;
    let against_engine = setup.mode == Mode::HumanVsAi;

    html! {
        <main class="screen menu">
            <div class="menu__layout">
                <section class="menu__hero">
                    <p class="eyebrow">{ "Dou Shou Qi · Animal Chess" }</p>
                    <h1 class="logo">{ "Jungle" }</h1>
                    <p class="lede">
                        { "Eight animals, two dens and a river between them. Get one piece into the enemy den." }
                    </p>
                </section>

                <section class="card menu__setup" aria-label="Set up a game">
                    <div class="menu__rows">
                        { field("Mode", segmented(setup.mode,
                            &[(Mode::HumanVsAi, "Human vs AI"), (Mode::AiVsAi, "AI vs AI")], "Mode",
                            &send.reform(Msg::Mode))) }
                        { field("Difficulty", segmented(setup.difficulty,
                            &[(Level::Easy, "Easy"), (Level::Medium, "Medium"), (Level::Hard, "Hard")], "Difficulty",
                            &send.reform(Msg::Difficulty))) }
                        <p class="menu__note" data-level-note="true">{ crate::text::level_note(setup.difficulty) }</p>
                        if against_engine {
                            { field("You play", html! {
                                <span class="menu__side">
                                    { segmented(setup.human, &[(Side::Red, "Red"), (Side::Blue, "Blue")], "The side you play",
                                        &send.reform(Msg::HumanSide)) }
                                    <img class="menu__token" src={art.piece(setup.human, Animal::Elephant).to_owned()}
                                        alt="" />
                                </span>
                            }) }
                            { field("First move", html! {
                                { segmented(setup.engine_opens(), &[(false, "You"), (true, "Engine")], "Who moves first",
                                    &send.reform(move |engine_opens: bool| {
                                        Msg::FirstMover(if engine_opens { setup.human.other() } else { setup.human })
                                    })) }
                            }) }
                        } else {
                            { field("First move", segmented(setup.first, &[(Side::Red, "Red"), (Side::Blue, "Blue")],
                                "Who moves first", &send.reform(Msg::FirstMover))) }
                        }
                    </div>
                    <button type="button" class="button button--primary button--start"
                        onclick={press(&send, (), |_| Msg::Start)}>
                        { if against_engine { "Start game" } else { "Watch game" } }
                    </button>
                    <div class="menu__secondary">
                        <button type="button" class="button" onclick={press(&send, Some(crate::state::Sheet::Rules), Msg::Sheet)}>
                            { icons::icon(icons::BOOK) } { "How to play" }
                        </button>
                        <button type="button" class="button" onclick={press(&send, Some(crate::state::Sheet::Arena), Msg::Sheet)}>
                            { icons::icon(icons::DOWNLOAD) } { "Download Arena .wasm" }
                        </button>
                        <button type="button" class="icon-button" title="Sound (M)"
                            aria-pressed={props.muted.to_string()} aria-label={if props.muted { "Sound is off" } else { "Sound is on" }.to_owned()}
                            onclick={press(&send, (), |_| Msg::Mute)}>
                            { icons::icon(if props.muted { icons::SOUND_OFF } else { icons::SOUND_ON }) }
                        </button>
                    </div>
                </section>

                <aside class="menu__preview">
                    <div class="board-frame board-frame--still">
                        <img src={art.preview.clone()}
                            alt="The board at the start of a game: Blue along the top, Red along the bottom, the river between them." />
                    </div>
                    <p class="menu__hint">
                        { "The light marks the den of the side to move. Paw prints show where a selected piece may go." }
                    </p>
                </aside>

                <footer class="identity">
                    <p class="identity__line">
                        { format!("Model {} · Code agent {}", props.metadata.model, props.metadata.code_agent) }
                        if !props.metadata.model_platform.is_empty() {
                            { format!(" · Model platform {}", props.metadata.model_platform) }
                        }
                    </p>
                    <p class="identity__line">
                        { format!("Engine {} · Game version {}", props.metadata.engine_version, props.metadata.game_version) }
                    </p>
                    <p class="identity__line identity__runtime">{ props.metadata.runtime.clone() }</p>
                    <a class="identity__link" href={props.metadata.github_url.clone()} target="_blank" rel="noopener noreferrer">
                        { format!("Source on GitHub: {}", props.metadata.github_url) }
                        { icons::icon(icons::EXTERNAL) }
                    </a>
                </footer>
            </div>
        </main>
    }
}
