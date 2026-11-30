use super::*;

pub const SIGN_IN: &str = "Sign In";
pub const SIGN_INS_STAY: &str = "Sign-ins stay on this computer.";
const CHATGPT_SIGNED_IN: &str = "Your ChatGPT plan";

fn on_plan(cli: crate::agents::runner::Cli) -> String {
    format!("On your {} plan", assistant_name(cli))
}

pub fn assistant_name(cli: crate::agents::runner::Cli) -> &'static str {
    cli.account_name()
}

fn working(look: &Look, index: usize) -> impl IntoElement {
    use gpui::{Animation, AnimationExt as _, Radians, Transformation};
    svg()
        .path("icons/working.svg")
        .flex_none()
        .size(px(WORKING))
        .text_color(look.ink)
        .with_animation(
            ("assistant-working", index),
            Animation::new(crate::motion::LOOP_PERIOD).repeat(),
            |ring, turned| {
                ring.with_transformation(Transformation::rotate(Radians(
                    std::f32::consts::TAU * turned,
                )))
            },
        )
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Get,
    SignIn,
    Cancel,
    Mark,
    Menu,
}

pub fn assistant_row(
    look: &Look,
    cli: crate::agents::runner::Cli,
    shown: &crate::agents::sign_in::Shown,
    marked: bool,
    a11y: bool,
    menu_at: impl IntoElement,
    press_at: impl IntoElement,
    mark_at: impl IntoElement,
    act: Rc<dyn Fn(Act, &mut gpui::Window, &mut gpui::App)>,
) -> gpui::Div {
    use crate::agents::sign_in::Offer;
    let index = cli as usize;
    let name = assistant_name(cli);
    let press_at = std::cell::Cell::new(Some(press_at.into_any_element()));
    let press = |id: &'static str, title: SharedString, what: Act| {
        let act = act.clone();
        stop_button(look, (id, index), title, a11y)
            .relative()
            .children(press_at.take())
            .on_click(move |_, window, cx| act(what, window, cx))
            .into_any_element()
    };
    let sign_in = || SharedString::from(SIGN_IN);
    let controls = match shown.offer {
        Offer::Nothing => Vec::new(),
        Offer::Get => vec![press("assistant-get", sign_in(), Act::Get)],
        Offer::Update => vec![press(
            "assistant-update",
            Offer::Update.label(cli).unwrap_or_default().into(),
            Act::Get,
        )],
        Offer::SignIn => vec![press("assistant-sign-in", sign_in(), Act::SignIn)],
        Offer::TryAgain => vec![press("assistant-try-again", sign_in(), Act::SignIn)],
        Offer::Install | Offer::TryInstall => {
            let title = shown.offer.label(cli).unwrap_or_default().into();
            vec![press("assistant-install", title, Act::SignIn)]
        }
        Offer::Cancel => vec![
            working(look, index).into_any_element(),
            press(
                "assistant-cancel",
                Offer::Cancel.label(cli).unwrap_or_default().into(),
                Act::Cancel,
            ),
        ],
        Offer::SignedIn => {
            let at = div()
                .absolute()
                .inset_0()
                .child(menu_at)
                .children(press_at.take());
            let more = more(look, cli, a11y, at, act.clone());
            let mark = {
                let act = act.clone();
                div()
                    .id(("assistant-mark", index))
                    .when(a11y, |mark| {
                        named_check(mark, format!("Run threads with {name}"), marked)
                    })
                    .size(px(CONTROL_HEIGHT))
                    .relative()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(mark_at)
                    .child(self::mark(look, marked, look.on, look.knob_on))
                    .on_click(move |_, window, cx| act(Act::Mark, window, cx))
            };
            vec![more.into_any_element(), mark.into_any_element()]
        }
    };
    let line: SharedString = match shown.offer {
        Offer::Get | Offer::SignIn => on_plan(cli).into(),
        Offer::SignedIn if matches!(cli, crate::agents::runner::Cli::Codex) => {
            CHATGPT_SIGNED_IN.into()
        }
        _ => shown.line.clone().into(),
    };
    let text = match shown.command() {
        Some(command) => commanded(look, name, line, command).into_any_element(),
        None => named(name, Some(lined(look).child(line))).into_any_element(),
    };
    wrapping(look, cli.glyph(), text, controls)
}

pub fn installed_row(
    look: &Look,
    cli: crate::agents::runner::Cli,
    a11y: bool,
    uninstall: Rc<dyn Fn(&mut gpui::Window, &mut gpui::App)>,
) -> gpui::Div {
    use crate::agents::sign_in::HOW_TO_UNINSTALL;
    let button = stop_button(
        look,
        ("assistant-uninstall", cli as usize),
        HOW_TO_UNINSTALL,
        a11y,
    )
    .on_click(move |_, window, cx| uninstall(window, cx));
    frame()
        .child(
            lined(look)
                .mt_0()
                .flex_1()
                .min_w_0()
                .child(cli.installed_line()),
        )
        .child(end([button.into_any_element()]))
}

fn more(
    look: &Look,
    cli: crate::agents::runner::Cli,
    a11y: bool,
    menu_at: impl IntoElement,
    act: Rc<dyn Fn(Act, &mut gpui::Window, &mut gpui::App)>,
) -> gpui::Stateful<gpui::Div> {
    let name = assistant_name(cli);
    icon_button(look, ("assistant-more", cli as usize), "icons/ellipsis.svg")
        .relative()
        .child(menu_at)
        .on_mouse_down(gpui::MouseButton::Left, move |_, window, cx| {
            act(Act::Menu, window, cx)
        })
        .when(a11y, |more| named_button(more, format!("{name} options")))
}

pub fn first_run_row(
    look: &Look,
    cli: crate::agents::runner::Cli,
    shown: &crate::agents::sign_in::Shown,
    a11y: bool,
    done: impl IntoElement,
    act: Rc<dyn Fn(Act, &mut gpui::Window, &mut gpui::App)>,
) -> gpui::Div {
    use crate::agents::sign_in::Offer;
    let index = cli as usize;
    let press = |id: &'static str, title: SharedString, what: Act| {
        let act = act.clone();
        stop_button(look, (id, index), title, a11y)
            .on_click(move |_, window, cx| act(what, window, cx))
            .into_any_element()
    };
    let sign_in = || SharedString::from(SIGN_IN);
    let controls = match shown.offer {
        Offer::Nothing => vec![working(look, index).into_any_element()],
        Offer::Get => vec![press("assistant-get", sign_in(), Act::Get)],
        Offer::Update => vec![press(
            "assistant-update",
            Offer::Update.label(cli).unwrap_or_default().into(),
            Act::Get,
        )],
        Offer::SignIn | Offer::TryAgain => vec![press("assistant-sign-in", sign_in(), Act::SignIn)],
        Offer::Install | Offer::TryInstall => {
            let title = shown.offer.label(cli).unwrap_or_default().into();
            vec![press("assistant-install", title, Act::SignIn)]
        }
        Offer::Cancel => vec![
            working(look, index).into_any_element(),
            press(
                "assistant-cancel",
                Offer::Cancel.label(cli).unwrap_or_default().into(),
                Act::Cancel,
            ),
        ],
        Offer::SignedIn => vec![done.into_any_element()],
    };
    let words = SharedString::from(shown.line.clone());
    let said = div()
        .id(("assistant-line", index))
        .truncate()
        .child(words.clone());
    let said = match a11y {
        true => said.role(Role::Label).aria_label(words),
        false => said,
    };
    let line = lined(look).child(said);
    wrapping(
        look,
        cli.glyph(),
        named(cli.account_name(), Some(line)),
        controls,
    )
}

pub fn assistant_name_alone(
    look: &Look,
    cli: crate::agents::runner::Cli,
    looking: bool,
    a11y: bool,
    on_look: Rc<dyn Fn(&mut gpui::Window, &mut gpui::App)>,
) -> gpui::Div {
    let index = cli as usize;
    let name = assistant_name(cli);
    let controls = match looking {
        true => vec![working(look, index).into_any_element()],
        false => Vec::new(),
    };
    let row = wrapping(look, cli.glyph(), named(name, None), controls)
        .id(("assistant-name-alone", index))
        .cursor_pointer()
        .when(a11y, |row| named_button(row, name))
        .on_click(move |_, window, cx| on_look(window, cx));
    div().child(row)
}

fn wrapping(
    look: &Look,
    glyph: &'static str,
    text: impl IntoElement,
    controls: Vec<gpui::AnyElement>,
) -> gpui::Div {
    let any = !controls.is_empty();
    let lead = div()
        .flex_auto()
        .min_w_0()
        .flex()
        .items_center()
        .child(glyph_plate(look, glyph, true))
        .child(text)
        .when(any, |lead| lead.mr(px(END_GAP)));
    frame()
        .flex_wrap()
        .gap_y(px(CONTROL_GAP))
        .child(lead)
        .when(any, |row| row.child(end(controls).ml_auto()))
}

fn named(name: impl Into<SharedString>, line: Option<gpui::Div>) -> gpui::Div {
    let name: SharedString = name.into();
    let selector = name.clone();
    div()
        .flex_auto()
        .min_w_0()
        .child(name_of(name).debug_selector(move || format!("row-name {selector}")))
        .children(line.map(|line| line.w_0().min_w_full()))
}

fn lined(look: &Look) -> gpui::Div {
    detail_type().mt(px(DETAIL_TOP)).text_color(look.detail)
}

#[derive(IntoElement)]
struct Commanded {
    look: Look,
    name: SharedString,
    line: SharedString,
    command: std::ops::Range<usize>,
}

fn commanded(
    look: &Look,
    name: impl Into<SharedString>,
    line: SharedString,
    command: std::ops::Range<usize>,
) -> Commanded {
    Commanded {
        look: *look,
        name: name.into(),
        line,
        command,
    }
}

impl RenderOnce for Commanded {
    fn render(self, _: &mut gpui::Window, cx: &mut gpui::App) -> impl IntoElement {
        let mono = crate::face::mono(&cx.text_system().all_font_names());
        let run = |len: usize, family: &'static str| gpui::TextRun {
            len,
            font: gpui::font(family),
            color: self.look.detail.into(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let runs = [
            run(self.command.start, crate::face::UI),
            run(self.command.len(), mono),
            run(self.line.len() - self.command.end, crate::face::UI),
        ]
        .into_iter()
        .filter(|run| run.len > 0);
        named(
            self.name,
            Some(
                lined(&self.look).child(gpui::StyledText::new(self.line).with_runs(runs.collect())),
            ),
        )
    }
}

pub fn another_agent_row(
    look: &Look,
    a11y: bool,
    how: impl Fn(&mut gpui::Window, &mut gpui::App) + 'static,
) -> gpui::Div {
    another_app(look, a11y, how, Some("Any app that uses MCP".into()))
}

pub fn another_agent_name_row(
    look: &Look,
    a11y: bool,
    how: impl Fn(&mut gpui::Window, &mut gpui::App) + 'static,
) -> gpui::Div {
    another_app(look, a11y, how, None)
}

fn another_app(
    look: &Look,
    a11y: bool,
    how: impl Fn(&mut gpui::Window, &mut gpui::App) + 'static,
    line: Option<SharedString>,
) -> gpui::Div {
    let how = stop_button(look, "assistant-another-how", "How to Connect", a11y)
        .on_click(move |_, window, cx| how(window, cx));
    let line = line.map(|line| lined(look).child(line));
    wrapping(
        look,
        "icons/cable.svg",
        named("Another app", line),
        vec![how.into_any_element()],
    )
}

#[cfg(test)]
mod tests {
    use gpui::{Context, Render, TestAppContext, Window};

    use super::*;
    use crate::agents::runner::Cli;

    struct Looking;

    impl Render for Looking {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            assistant_name_alone(
                &Look::settings(true),
                Cli::Claude,
                true,
                false,
                Rc::new(|_, _| {}),
            )
        }
    }

    #[gpui::test]
    fn under_reduce_motion_the_sign_in_ring_does_not_turn(cx: &mut TestAppContext) {
        let frames_asked = |cx: &mut TestAppContext, still| {
            cx.update(|cx| cx.set_reduce_motion(still));
            let window = cx.add_window(|_, _| Looking);
            cx.run_until_parked();
            window
                .update(cx, |_, window, cx| window.simulate_next_frame(cx))
                .unwrap()
        };
        assert!(
            frames_asked(cx, false) > 0,
            "the ring stands still with motion"
        );
        assert_eq!(
            frames_asked(cx, true),
            0,
            "the ring turns under Reduce Motion"
        );
    }
}
