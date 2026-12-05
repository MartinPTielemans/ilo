use std::collections::HashMap;
use std::rc::Rc;

use gpui::{AppContext, TestAppContext};

use super::file_name;
use crate::shell::{Command, Folders, Page, Shell, Split, recorder::Recorder};

fn work(cx: &mut TestAppContext) -> (Rc<Recorder>, gpui::Entity<Shell>) {
    let host = Rc::new(Recorder::default());
    host.pinned_urls.borrow_mut().extend([
        (10, "https://docs.example/a (draft)".to_string()),
        (12, "https://plan.example/".to_string()),
        (13, "https://notes.example/".to_string()),
    ]);
    let shell = cx.new(|cx| Shell::new(host.clone(), cx));
    shell.update(cx, |shell, cx| {
        shell.set_spaces(
            vec![
                (1, "Work".into(), None, 0, "".into(), "".into(), "".into()),
                (2, "Home".into(), None, 0, "".into(), "".into(), "".into()),
            ],
            cx,
        );
        let folders = Folders {
            folders: HashMap::from([(50, ("Q3 [plans]".into(), false))]),
            parents: HashMap::from([(12, 50), (13, 50)]),
            ..Default::default()
        };
        let split = Split {
            tabs: vec![21, 22],
            ..Default::default()
        };
        shell.set_tabs(
            1,
            vec![10, 50, 12, 13],
            vec![20, 21, 22],
            vec![split],
            folders,
            cx,
        );
        shell.set_space(1, cx);
        for (tab, url) in [
            (20, "https://news.example/"),
            (21, "https://a.example/"),
            (22, "https://b.example/"),
        ] {
            shell.set_page(
                tab,
                Page {
                    url: url.into(),
                    ..Page::default()
                },
                cx,
            );
        }
        for (tab, title) in [
            (10, "Draft"),
            (12, "Plan"),
            (13, "Notes"),
            (20, "*News*"),
            (21, "A"),
            (22, "B"),
        ] {
            shell.set_title(tab, title.into(), cx);
        }
    });
    (host, shell)
}

#[gpui::test]
fn the_command_exports_the_space_shown(cx: &mut TestAppContext) {
    let (host, shell) = work(cx);
    shell.update(cx, |shell, cx| {
        shell.set_space(2, cx);
        shell.run(Command::ExportSpace, "command bar", cx);
    });
    assert_eq!(
        host.saved_markdown.take(),
        [("Home.md".into(), "# Home\n".into(), 0)]
    );
}

#[gpui::test]
fn a_private_window_doesnt_export(cx: &mut TestAppContext) {
    let host = Rc::new(Recorder::default());
    let browser = host.clone();
    let shell = cx.new(|cx| Shell::private_window(browser, 7, "Private".into(), 0, cx));
    shell.update(cx, |shell, cx| {
        shell.run(Command::ExportSpace, "command bar", cx)
    });
    assert!(host.saved_markdown.take().is_empty());
}

#[test]
fn a_spaces_file_is_named_for_it() {
    assert_eq!(file_name("Work"), "Work.md");
    assert_eq!(file_name("Q3: a/b"), "Q3- a-b.md");
    assert_eq!(file_name(" .hidden "), "hidden.md");
    assert_eq!(file_name(""), "Space.md");
}

#[gpui::test]
fn settings_exports_every_space(cx: &mut TestAppContext) {
    let host = Rc::new(Recorder::default());
    host.pinned_urls.borrow_mut().extend([
        (30, "https://mail.example/".to_string()),
        (10, "https://docs.example/a (draft)".to_string()),
        (12, "https://plan.example/".to_string()),
        (13, "https://notes.example/".to_string()),
        (20, "https://agent.example/".to_string()),
    ]);
    let shell = cx.new(|cx| Shell::new(host.clone(), cx));
    shell.update(cx, |shell, cx| {
        shell.set_spaces(
            vec![
                (1, "Work".into(), None, 0, "".into(), "".into(), "".into()),
                (
                    2,
                    "Research".into(),
                    None,
                    0,
                    "".into(),
                    "Claude Code".into(),
                    "".into(),
                ),
                (3, "Home".into(), None, 2, "".into(), "".into(), "".into()),
            ],
            cx,
        );
        shell.set_favorites(vec![(30, 1)], cx);
        let folders = Folders {
            folders: HashMap::from([(50, ("Q3 [plans]".into(), false))]),
            parents: HashMap::from([(12, 50), (13, 50)]),
            ..Default::default()
        };
        shell.set_tabs(1, vec![10, 50, 12, 13], vec![11], Vec::new(), folders, cx);
        shell.set_tabs(2, vec![20], Vec::new(), Vec::new(), Folders::default(), cx);
        shell.set_space(1, cx);
        for (tab, title) in [(30, "Mail"), (10, "Draft"), (12, "Plan"), (13, "Notes")] {
            shell.set_title(tab, title.into(), cx);
        }
        shell.export_spaces(cx);
    });
    let markdown = "# Spaces\n\n## Work\n\n### Favorites\n\n- [Mail](https://mail.example/)\n\n\
                    ### Pinned\n\n- [Draft](https://docs.example/a%20%28draft%29)\n- Q3 \\[plans\\]\n  \
                    - [Plan](https://plan.example/)\n  - [Notes](https://notes.example/)\n\n## Home\n";
    assert_eq!(
        host.saved_markdown.take(),
        [("Spaces.md".into(), markdown.into(), 4)]
    );
}
