//! Small parts the screens share.
use wasm_bindgen::JsCast;
use web_sys::HtmlElement;
use yew::prelude::*;

/// A row of mutually exclusive choices, one of which is chosen.
pub fn segmented<T: 'static + Copy + PartialEq>(
    choice: T,
    options: &'static [(T, &'static str)],
    name: &'static str,
    on_pick: &Callback<T>,
) -> Html {
    html! {
        <div class="segmented" role="radiogroup" aria-label={name.to_owned()}>
            { for options.iter().map(|(value, label)| {
                let on_pick = on_pick.clone();
                html! {
                    <button type="button"
                        class={classes!("segmented__option", (*value == choice).then_some("is-chosen"))}
                        role="radio" aria-checked={(*value == choice).to_string()}
                        onclick={Callback::from(move |_| on_pick.emit(*value))}>
                        { label }
                    </button>
                }
            }) }
        </div>
    }
}

/// A labelled choice of the setup form.
pub fn field(label: &'static str, control: Html) -> Html {
    html! {
        <div class="field">
            <span class="field__label">{ label.to_owned() }</span>
            { control }
        </div>
    }
}

/// A button of the game, with an optional line icon in front of its label.
#[derive(Properties, PartialEq)]
pub struct ButtonProps {
    pub label: AttrValue,
    #[prop_or_default]
    pub primary: bool,
    #[prop_or_default]
    pub disabled: bool,
    /// The icon in front of the label, if any.
    #[prop_or_default]
    pub icon: Option<&'static str>,
    /// What the button does, for pointer and keyboard users.
    #[prop_or_default]
    pub hint: Option<AttrValue>,
    pub on_press: Callback<()>,
}

#[function_component(Button)]
pub fn button(props: &ButtonProps) -> Html {
    let on_press = props.on_press.clone();
    html! {
        <button type="button"
            class={classes!("button", props.primary.then_some("button--primary"))}
            title={props.hint.clone()} disabled={props.disabled}
            onclick={Callback::from(move |_| on_press.emit(()))}>
            if let Some(paths) = props.icon {
                { crate::icons::icon(paths) }
            }
            { props.label.clone() }
        </button>
    }
}

/// A sheet that opens over the game until it is closed.
#[derive(Properties, PartialEq)]
pub struct DialogProps {
    pub class: &'static str,
    pub title: AttrValue,
    pub on_close: Callback<()>,
    pub children: Children,
}

#[function_component(Dialog)]
pub fn dialog(props: &DialogProps) -> Html {
    let close = {
        let on_close = props.on_close.clone();
        Callback::from(move |_| on_close.emit(()))
    };
    // A click on the dimmed page around the sheet closes it; one inside does not.
    let backdrop = {
        let on_close = props.on_close.clone();
        Callback::from(move |event: MouseEvent| {
            if event.target() == event.current_target() {
                on_close.emit(());
            }
        })
    };
    // Focus moves into the sheet when it opens, and goes back to what opened it when
    // it closes, so that a keyboard never works on the page behind it.
    let sheet = use_node_ref();
    {
        let sheet = sheet.clone();
        use_effect_with((), move |_| {
            let opener = web_sys::window()
                .and_then(|window| window.document())
                .and_then(|document| document.active_element());
            if let Some(sheet) = sheet.cast::<HtmlElement>() {
                let _ = sheet.focus();
            }
            move || {
                let opener = opener.and_then(|element| element.dyn_into::<HtmlElement>().ok());
                if let Some(opener) = opener {
                    let _ = opener.focus();
                }
            }
        });
    }
    html! {
        <div class="dialog" role="presentation" onclick={backdrop}>
            <section ref={sheet} class={classes!("dialog__sheet", props.class)} role="dialog" aria-modal="true"
                tabindex="-1" aria-label={props.title.clone()}>
                <header class="dialog__head">
                    <h2>{ props.title.clone() }</h2>
                    <button type="button" class="icon-button" aria-label="Close" title="Close" onclick={close}>
                        { crate::icons::icon(crate::icons::CLOSE) }
                    </button>
                </header>
                <div class="dialog__body">{ props.children.clone() }</div>
            </section>
        </div>
    }
}
