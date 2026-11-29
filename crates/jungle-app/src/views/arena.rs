//! The Arena component this build carries: what it is, and how to upload it.
use super::widgets::{Button, Dialog};
use crate::art::Art;
use crate::shared::Shared;
use crate::state::{Arena, Msg};
use jungle_entry::Metadata;
use yew::prelude::*;

/// Where the Jungle Arena takes uploads.
pub const UPLOAD_PAGE: &str = "https://jungle-leaderboard.pages.dev/arena/upload/";

#[derive(Properties, PartialEq)]
pub struct ArenaProps {
    pub arena: Arena,
    pub metadata: Metadata,
    /// The board as the Arena's frames show it.
    pub art: Shared<Art>,
    pub copied: bool,
    pub send: Callback<Msg>,
}

/// The number of bytes in a readable form.
fn size_text(bytes: usize) -> String {
    format!("{} bytes ({:.1} KiB)", bytes, bytes as f64 / 1024.0)
}

#[function_component(ArenaSheet)]
pub fn arena_sheet(props: &ArenaProps) -> Html {
    let close = props.send.reform(|_: ()| Msg::Sheet(None));
    let metadata = &props.metadata;
    let filename = jungle_identity::release_filename();
    // What the component reports through `info()`, for the page to show beside it.
    let common = [
        ("Title", metadata.title.clone()),
        ("Version", metadata.game_version.clone()),
        ("Model", metadata.model.clone()),
        ("Code agent", metadata.code_agent.clone()),
        ("Model platform", metadata.model_platform.clone()),
        ("GitHub", metadata.github_url.clone()),
        ("Engine", metadata.engine_version.clone()),
        ("Runtime", metadata.runtime.clone()),
    ];
    let body = match &props.arena {
        Arena::Ready { bytes, sha256 } => html! {
            <dl class="facts">
                <dt>{ "File" }</dt><dd class="facts__code">{ filename.clone() }</dd>
                <dt>{ "Size" }</dt><dd>{ size_text(bytes.len()) }</dd>
                <dt>{ "SHA-256" }</dt><dd class="facts__hash">{ sha256.clone() }</dd>
                <dt>{ "Rules" }</dt><dd>{ metadata.rules_id.clone() }</dd>
                <dt>{ "Rules digest" }</dt><dd class="facts__hash">{ metadata.rules_digest.clone() }</dd>
                { for common.into_iter().filter(|(_, value)| !value.is_empty()).map(|(term, value)| html! {
                    <>
                        <dt>{ term.to_owned() }</dt>
                        if term == "GitHub" {
                            <dd><a href={value.clone()} target="_blank" rel="noopener noreferrer">{ value }</a></dd>
                        } else {
                            <dd>{ value }</dd>
                        }
                    </>
                }) }
            </dl>
        },
        Arena::Loading => html! { <p class="sheet__state" role="status">{ "Reading the component this page carries…" }</p> },
        Arena::Failed(message) => html! { <p class="status__error" role="alert">{ format!("The component could not be read: {message}") }</p> },
        Arena::Unloaded => Html::default(),
    };
    let ready = props.arena.is_ready();
    html! {
        <Dialog class="arena" title="Arena component" on_close={close}>
            <p class="sheet__intro">
                { "The same engine and board art in one WebAssembly component, ready for the Jungle Arena." }
            </p>
            <div class={classes!("arena__about", ready.then_some("arena__about--frame"))}>
                if ready {
                    <img class="arena__frame" src={props.art.preview.clone()}
                        alt="The board as the Arena shows it: the opening position, with Red to move." />
                }
                { body }
            </div>
            if ready {
                <div class="actions">
                    <Button primary={true} label="Download Arena .wasm"
                        hint={format!("Saves {filename}")}
                        on_press={props.send.reform(|_: ()| Msg::DownloadArena)} />
                    <Button label={if props.copied { "Copied" } else { "Copy SHA-256" }.to_owned()}
                        icon={if props.copied { crate::icons::CHECK } else { crate::icons::COPY }}
                        hint="Put the component's SHA-256 on the clipboard"
                        on_press={props.send.reform(|_: ()| Msg::CopySha)} />
                </div>
                <h3 class="sheet__heading">{ "To play it in the Arena" }</h3>
                <ol class="steps">
                    <li>{ "Open the Arena's upload page: " }
                        <a href={UPLOAD_PAGE.to_owned()} target="_blank" rel="noopener noreferrer">{ UPLOAD_PAGE }</a></li>
                    <li>{ "Choose the downloaded file." }</li>
                    <li>{ "Wait until every admission stage has passed." }</li>
                    <li>{ "Pick " }<strong>{ "Play in left seat" }</strong>{ " or " }<strong>{ "Play in right seat" }</strong>{ "." }</li>
                </ol>
            }
        </Dialog>
    }
}
