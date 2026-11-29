//! How to play, and who made the game.
use super::widgets::Dialog;
use crate::state::Msg;
use crate::art::Art;
use crate::shared::Shared;
use jungle_entry::Metadata;
use jungle_render::{Animal, Side};
use yew::prelude::*;

#[derive(Properties, PartialEq)]
pub struct RulesProps {
    pub art: Shared<Art>,
    pub metadata: Metadata,
    pub send: Callback<Msg>,
}

/// What makes each animal special, in a few words.
fn note(animal: Animal) -> &'static str {
    match animal {
        Animal::Elephant => "Beats every animal but the rat",
        Animal::Lion => "Jumps across two or three water squares",
        Animal::Tiger => "Jumps across two water squares",
        Animal::Rat => "Swims, and captures the elephant",
        _ => "",
    }
}

#[function_component(RulesSheet)]
pub fn rules_sheet(props: &RulesProps) -> Html {
    let close = props.send.reform(|_: ()| Msg::Sheet(None));
    // What the build is, as its Arena component reports it through `info()`.
    let metadata = &props.metadata;
    let facts = [
        ("Model", &metadata.model),
        ("Code agent", &metadata.code_agent),
        ("Model platform", &metadata.model_platform),
        ("Engine", &metadata.engine_version),
        ("Game version", &metadata.game_version),
        ("Runtime", &metadata.runtime),
    ];
    html! {
        <Dialog class="rules" title="How to play" on_close={close}>
            <div class="rules__columns">
                { for crate::text::RULES.iter().map(|(title, paragraphs)| html! {
                    <section class="rules__section">
                        <h3>{ title.to_owned() }</h3>
                        { for paragraphs.iter().map(|paragraph| html! { <p>{ paragraph.to_owned() }</p> }) }
                    </section>
                }) }
                <section class="rules__section">
                    <h3>{ "The animals, from strongest to weakest" }</h3>
                    <ol class="ranks">
                        { for Animal::ALL.iter().rev().map(|&animal| html! {
                            <li class="rank">
                                <img class="rank__token" src={props.art.piece(Side::Red, animal).to_owned()} alt="" />
                                <span class="rank__name">{ animal.to_string() }</span>
                                <span class="rank__note">{ note(animal) }</span>
                            </li>
                        }) }
                    </ol>
                </section>
            </div>
            <section class="rules__section credits">
                <h3>{ "About this build" }</h3>
                <dl class="facts">
                    { for facts.into_iter().filter(|(_, value)| !value.is_empty()).map(|(term, value)| html! {
                        <>
                            <dt>{ term }</dt>
                            <dd>{ value.clone() }</dd>
                        </>
                    }) }
                    <dt>{ "Rules" }</dt><dd>{ metadata.rules_id.clone() }</dd>
                    <dt>{ "Rules digest" }</dt><dd class="facts__hash">{ metadata.rules_digest.clone() }</dd>
                </dl>
                <p>
                    { "The headings are set in Cinzel by Natanael Gama, under the SIL Open Font License 1.1. " }
                    { "All other art, and every sound, is made by the game itself." }
                </p>
            </section>
        </Dialog>
    }
}
