use std::rc::Rc;

use gpui::{Entity, TestAppContext, VisualTestContext};

use crate::shell::{Command, Folders, Shell, Translation, bind_keys, recorder::Recorder};

fn window(cx: &mut TestAppContext) -> (Entity<Shell>, Rc<Recorder>, &mut VisualTestContext) {
    let host = Rc::new(Recorder::default());
    let browser = host.clone();
    cx.update(bind_keys);
    let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
    shell.update(cx, |shell, cx| {
        let space = (1, "Space".into(), None, 1, "".into(), "".into(), "".into());
        shell.set_spaces(vec![space], cx);
        shell.set_space(1, cx);
        shell.set_tabs(
            1,
            Vec::new(),
            vec![10, 11],
            Vec::new(),
            Folders::default(),
            cx,
        );
        shell.set_selected(10, cx);
    });
    cx.run_until_parked();
    host.take();
    (shell, host, cx)
}

fn offered(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> (bool, bool) {
    shell.read_with(cx, |shell, _| {
        (
            shell.offers(Command::TranslatePage),
            shell.offers(Command::UseOriginal),
        )
    })
}

#[gpui::test]
fn only_a_page_in_another_language_is_offered(cx: &mut TestAppContext) {
    let (shell, _, cx) = window(cx);
    assert_eq!(offered(&shell, cx), (false, false));
    for (language, offer) in [
        ("en-GB", false),
        ("und", false),
        ("es", true),
        ("EN", false),
        ("nl-BE", false),
    ] {
        shell.update(cx, |shell, cx| shell.set_page_language(10, language, cx));
        assert_eq!(offered(&shell, cx).0, offer, "{language}");
    }
    shell.update(cx, |shell, cx| shell.set_page_language(11, "es", cx));
    shell.update(cx, |shell, cx| shell.set_page_language(10, "en", cx));
    assert_eq!(offered(&shell, cx), (false, false));
}

#[gpui::test]
fn translate_page_and_use_original_go_both_ways(cx: &mut TestAppContext) {
    let (shell, host, cx) = window(cx);
    shell.update(cx, |shell, cx| {
        shell.set_page_language(10, "es", cx);
        shell.run(Command::TranslatePage, "ui", cx);
    });
    assert_eq!(host.take(), ["translate 10 es en"]);
    assert_eq!(offered(&shell, cx), (false, true));
    shell.update(cx, |shell, cx| shell.run(Command::UseOriginal, "ui", cx));
    assert_eq!(host.take(), ["use original 10"]);
    assert_eq!(offered(&shell, cx), (true, false));

    shell.update(cx, |shell, cx| {
        shell.run(Command::TranslatePage, "ui", cx);
        shell.set_translation(10, Translation::Translated, cx);
    });
    host.take();
    assert_eq!(offered(&shell, cx), (false, true));
    shell.update(cx, |shell, cx| shell.run(Command::UseOriginal, "ui", cx));
    assert_eq!(host.take(), ["use original 10"]);
}

#[gpui::test]
fn a_new_page_forgets_the_translation(cx: &mut TestAppContext) {
    let (shell, _, cx) = window(cx);
    shell.update(cx, |shell, cx| {
        shell.set_page_language(10, "es", cx);
        shell.run(Command::TranslatePage, "ui", cx);
        shell.set_page_language(10, "", cx);
        shell.set_translation(10, Translation::Translated, cx);
    });
    assert_eq!(offered(&shell, cx), (false, false));
    shell.update(cx, |shell, cx| shell.set_page_language(10, "es", cx));
    assert_eq!(offered(&shell, cx), (true, false));
}

#[gpui::test]
fn an_agents_space_offers_no_translation(cx: &mut TestAppContext) {
    let (shell, host, cx) = window(cx);
    host.space_agents.borrow_mut().insert(1, "claude".into());
    shell.update(cx, |shell, cx| {
        shell.set_page_language(10, "es", cx);
        shell.run(Command::TranslatePage, "ui", cx);
    });
    assert_eq!(offered(&shell, cx), (false, false));
    assert_eq!(host.take(), Vec::<String>::new());
}
