use std::rc::Rc;

use gpui::{AnyView, AppContext, Bounds, Entity, Pixels, TestAppContext, VisualTestContext, rgba};

use super::{Folders, OWN_PLANES, PAGE_OUTLINES, Shell, recorder::Recorder};
use crate::palette::Tone;
use crate::tokens::shell::{LIGHT_OWN_PAGE, OWN_PAGE};

fn shell(hidden: bool, cx: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext) {
    let host = Rc::new(Recorder::default());
    host.space_agents.borrow_mut().insert(3, "task-1".into());
    let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(host, cx));
    cx.update(|_, cx| cx.set_reduce_motion(true));
    shell.update(cx, |shell, cx| {
        let space = |id, name: &str, agent: &str| {
            let (name, agent) = (name.to_string().into(), agent.to_string().into());
            (id, name, None, 0, "".into(), agent, "".into())
        };
        shell.set_spaces(
            vec![
                space(1, "Space 1", ""),
                space(3, "Find a flight", "Claude Code"),
            ],
            cx,
        );
        shell.set_tabs(1, Vec::new(), vec![10], Vec::new(), Folders::default(), cx);
        shell.set_tabs(3, Vec::new(), vec![30], Vec::new(), Folders::default(), cx);
        shell.set_space(1, cx);
        shell.set_selected(10, cx);
        if hidden {
            shell.toggle_sidebar(cx);
            shell.sidebar_motion = None;
        }
    });
    draw(&shell, cx);
    (shell, cx)
}

fn draw(shell: &Entity<Shell>, cx: &mut VisualTestContext) {
    shell.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
}

fn laid(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> (Bounds<Pixels>, f32) {
    shell.read_with(cx, |shell, _| shell.page_laid().expect("a page laid out"))
}

fn drawn(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
) -> (Vec<(Bounds<Pixels>, f32, gpui::Rgba)>, bool) {
    OWN_PLANES.take();
    PAGE_OUTLINES.take();
    draw(shell, cx);
    (OWN_PLANES.take(), !PAGE_OUTLINES.take().is_empty())
}

fn own_page(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> gpui::Rgba {
    let tone = shell.read_with(cx, |shell, _| shell.palette.tone);
    rgba(match tone {
        Tone::Dark => OWN_PAGE,
        Tone::Light => LIGHT_OWN_PAGE,
    })
}

fn talk(cx: &mut VisualTestContext) -> AnyView {
    struct Talk;
    impl gpui::Render for Talk {
        fn render(
            &mut self,
            _: &mut gpui::Window,
            _: &mut gpui::Context<Self>,
        ) -> impl gpui::IntoElement {
            gpui::div()
        }
    }
    cx.update(|_, cx| cx.new(|_| Talk).into())
}

#[gpui::test]
fn the_empty_windows_card_is_where_a_web_tabs_page_is(cx: &mut TestAppContext) {
    for hidden in [false, true] {
        let (shell, cx) = shell(hidden, cx);
        let (web, radius) = laid(&shell, cx);
        let viewport = shell.read_with(cx, |shell, _| shell.viewport);
        if hidden {
            assert_eq!(
                (web, radius),
                (Bounds::new(Default::default(), viewport), 0.)
            );
        }
        assert_eq!(
            drawn(&shell, cx).0,
            [],
            "a web tab's page is on no own plane"
        );

        shell.update(cx, |shell, cx| shell.set_selected(0, cx));
        let (planes, outlined) = drawn(&shell, cx);
        let fill = own_page(&shell, cx);
        assert_eq!(planes, [(web, radius, fill)], "hidden: {hidden}");
        assert!(!outlined, "hidden: {hidden}: the own page has a line");
    }
}

#[gpui::test]
fn a_threads_conversation_is_where_a_web_tabs_page_is(cx: &mut TestAppContext) {
    for hidden in [false, true] {
        let (shell, cx) = shell(hidden, cx);
        let (web, radius) = laid(&shell, cx);
        let view = talk(cx);
        shell.update(cx, |shell, cx| shell.open_task(3, view, cx));
        let (planes, outlined) = drawn(&shell, cx);
        let fill = own_page(&shell, cx);
        assert_eq!(planes, [(web, radius, fill)], "hidden: {hidden}");
        assert!(!outlined, "hidden: {hidden}: the conversation has a line");
    }
}
