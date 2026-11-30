use super::*;

fn reply_on(
    lines: Vec<Line>,
    cx: &mut TestAppContext,
) -> (Entity<TextInput>, Rc<Recorder>, &mut VisualTestContext) {
    let (shell, host, cx) = shown(cx);
    let mut talk = conversation(1);
    talk.lines.extend(lines);
    shell.update(cx, |shell, cx| shell.set_conversation(Some(talk), cx));
    cx.run_until_parked();
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let reply = view.read_with(cx, |view, _| view.reply.clone());
    cx.update(|window, cx| window.focus(&reply.focus_handle(cx), cx));
    host.take();
    (reply, host, cx)
}

fn typed(reply: &Entity<TextInput>, cx: &mut VisualTestContext) -> String {
    reply.read_with(cx, |reply, _| reply.text().to_string())
}

#[gpui::test]
fn up_and_down_bring_back_the_threads_own_messages(cx: &mut TestAppContext) {
    let lines = vec![
        Line::you("Only direct"),
        Line::Said("Two direct flights.".into()),
        Line::you("The earlier one\nwith a bag"),
    ];
    let (reply, _, cx) = reply_on(lines, cx);
    let keys = |key: &str, cx: &mut VisualTestContext| {
        cx.simulate_keystrokes(key);
        cx.run_until_parked();
        typed(&reply, cx)
    };
    assert_eq!(keys("up", cx), "The earlier one\nwith a bag");
    assert_eq!(keys("up", cx), "The earlier one\nwith a bag");
    assert_eq!(keys("up", cx), "Only direct");
    assert_eq!(keys("up", cx), "a flight to Lisbon next Friday");
    assert_eq!(
        keys("up", cx),
        "a flight to Lisbon next Friday",
        "past the first"
    );
    assert_eq!(keys("down", cx), "Only direct");
    assert_eq!(keys("down", cx), "The earlier one\nwith a bag");
    assert_eq!(keys("down", cx), "", "past the newest");
    keys("up", cx);
    cx.simulate_input("!");
    assert_eq!(keys("up", cx), "The earlier one\nwith a bag!");
    assert_eq!(
        keys("up", cx),
        "The earlier one\nwith a bag!",
        "an edit was replaced"
    );
    let reply_again = reply.clone();
    cx.update(|window, cx| reply_again.update(cx, |input, cx| input.reset("".into(), window, cx)));
    assert_eq!(keys("up", cx), "The earlier one\nwith a bag");
    cx.update(|window, cx| {
        reply_again.update(cx, |input, cx| {
            input.reset("".into(), window, cx);
            input.replace_and_mark_text_in_range(None, "にほん", None, window, cx)
        })
    });
    assert_eq!(keys("up", cx), "にほん", "↑ while composing was taken");
    assert!(reply.read_with(cx, |input, _| input.composing()));
}

#[gpui::test]
fn the_plus_adds_a_folder_or_files_to_a_thread_that_takes_them(cx: &mut TestAppContext) {
    type Shown = Rc<RefCell<Option<Vec<MenuEntry>>>>;
    let (shell, host, cx) = shown(cx);
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let shown_menu: Shown = Rc::default();
    let into = shown_menu.clone();
    cx.update(|_, cx| {
        cx.set_global(crate::menu::EntriesMenu(Rc::new(
            move |items, _, _, _, _, _| *into.borrow_mut() = Some(items),
        )))
    });
    for adds_files in [false, true] {
        let talk = Conversation {
            adds_files,
            ..conversation(1)
        };
        shell.update(cx, |shell, cx| shell.set_conversation(Some(talk), cx));
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        let plus = view.read_with(cx, |view, _| view.plus.drawn());
        cx.simulate_click(plus.expect("the plus drawn").center(), Modifiers::none());
        cx.run_until_parked();
        let rows: Option<Vec<String>> = (shown_menu.borrow_mut().take())
            .map(|items| items.iter().map(|item| item.title.to_string()).collect());
        match adds_files {
            false => assert_eq!(rows, None, "a disabled plus opened a menu"),
            true => assert_eq!(
                rows,
                Some(
                    [
                        crate::plus::NO_OPEN_TABS,
                        "",
                        crate::plus::FILE,
                        crate::plus::FOLDER
                    ]
                    .map(|row| MenuEntry::label(row).to_string())
                    .to_vec()
                )
            ),
        }
    }
    let file = std::env::temp_dir().join(format!("ilo-reply-plus-{}", std::process::id()));
    std::fs::write(&file, "Seat 41A").unwrap();
    host.take();
    let paths = vec![file.clone(), std::path::PathBuf::from("/")];
    view.update(cx, |view, cx| view.added(paths, cx));
    assert_eq!(
        host.take(),
        ["task task-1 AddFiles(Picked { files: 1, folder: false })"]
    );
    view.update(cx, |view, cx| view.added(Vec::new(), cx));
    assert!(host.take().is_empty());
    _ = std::fs::remove_file(file);
}

#[gpui::test]
fn the_files_chip_lists_the_threads_files_and_takes_one_out(cx: &mut TestAppContext) {
    let (shell, host, cx) = shown(cx);
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let drawn = |talk: Conversation, cx: &mut VisualTestContext| {
        shell.update(cx, |shell, cx| shell.set_conversation(Some(talk), cx));
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        view.read_with(cx, |view, _| view.files_drawn.get())
    };
    assert!(
        drawn(conversation(1), cx).is_none(),
        "a files chip with none"
    );
    let talk = Conversation {
        files: vec!["notes.txt".into(), "plan.md".into()],
        ..conversation(1)
    };
    let chip = drawn(talk, cx).expect("the files' chip under the reply field");
    host.take();
    cx.simulate_click(chip.center(), Modifiers::none());
    let menu = host
        .menus
        .borrow()
        .last()
        .cloned()
        .expect("the chip's menu");
    let names: Vec<(gpui::SharedString, bool)> =
        vec![("notes.txt".into(), true), ("plan.md".into(), true)];
    assert_eq!(menu, names);
    cx.update(|_, cx| host.choose("plan.md", cx));
    assert_eq!(host.take(), ["task task-1 RemoveFile(1)"]);
}

fn long_paste() -> String {
    (1..=12)
        .map(|line| format!("row {line}"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn read_out(cx: &mut VisualTestContext) -> (Vec<(String, String, Option<String>)>, Option<String>) {
    use gpui::accesskit::Role;
    cx.run_until_parked();
    let tree = cx.a11y_tree().expect("GPUI built a tree");
    let named = (tree.nodes.iter())
        .filter_map(|(_, node)| {
            let label = node.label()?.to_string();
            Some((
                format!("{:?}", node.role()),
                label,
                node.description().map(String::from),
            ))
        })
        .collect();
    let told = (tree.nodes.iter())
        .find(|(_, node)| node.role() == Role::Status)
        .and_then(|(_, node)| node.value().map(String::from));
    (named, told)
}

fn chipped(named: &[(String, String, Option<String>)]) -> bool {
    (named.iter()).any(|(role, label, _)| role == "Button" && label.starts_with("Pasted text"))
}

fn node_named(label: &str, cx: &mut VisualTestContext) -> gpui::accesskit::NodeId {
    let tree = cx.a11y_tree().expect("GPUI built a tree");
    (tree.nodes.iter())
        .find(|(_, node)| node.label() == Some(label))
        .map(|(id, _)| *id)
        .unwrap_or_else(|| panic!("no node named “{label}”"))
}

fn paste(text: &str, cx: &mut VisualTestContext) {
    cx.write_to_clipboard(gpui::ClipboardItem::new_string(text.to_string()));
    cx.dispatch_action(crate::text_input::Paste);
    cx.run_until_parked();
}

#[gpui::test]
fn a_long_paste_is_a_chip_the_reply_sends_after_its_words(cx: &mut TestAppContext) {
    let (reply, host, cx) = reply_on(Vec::new(), cx);
    cx.simulate_a11y_activation();
    cx.simulate_input("Sum these");
    paste(&long_paste(), cx);
    assert_eq!(
        typed(&reply, cx),
        "Sum these",
        "the field keeps its words alone"
    );
    let (named, told) = read_out(cx);
    let chip = (
        "Button".to_string(),
        "Pasted text, 12 lines".to_string(),
        Some("Press Return to expand".to_string()),
    );
    assert!(named.contains(&chip), "{named:?}");
    assert!(named.contains(&("Button".into(), "Remove pasted text".into(), None)));
    assert_eq!(told.as_deref(), Some("Pasted text added, 12 lines"));
    paste(" now", cx);
    assert_eq!(typed(&reply, cx), "Sum these now");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(
        host.take(),
        [format!(
            "task task-1 Reply({:?})",
            format!("Sum these now\n\n{}", long_paste())
        )]
    );
    let (named, _) = read_out(cx);
    assert!(!named.contains(&chip));
    cx.write_to_clipboard(gpui::ClipboardItem::new_string(long_paste()));
    cx.dispatch_action(crate::text_input::PasteAndMatchStyle);
    cx.run_until_parked();
    assert_eq!(typed(&reply, cx), long_paste());
    let (named, _) = read_out(cx);
    assert!(!chipped(&named));
}

#[gpui::test]
fn a_long_paste_opens_out_folds_back_and_goes(cx: &mut TestAppContext) {
    use gpui::accesskit::Action;
    let (reply, host, cx) = reply_on(Vec::new(), cx);
    cx.simulate_a11y_activation();
    paste(&long_paste(), cx);
    read_out(cx);
    let chip = node_named("Pasted text, 12 lines", cx);
    cx.simulate_a11y_action(chip, Action::Click);
    cx.run_until_parked();
    assert_eq!(typed(&reply, cx), long_paste(), "opened out into the field");
    let (named, _) = read_out(cx);
    assert!(!chipped(&named));
    cx.dispatch_action(crate::text_input::Undo);
    cx.run_until_parked();
    assert_eq!(typed(&reply, cx), "", "folded back");
    let (named, _) = read_out(cx);
    assert!(
        named
            .iter()
            .any(|(_, label, _)| label == "Pasted text, 12 lines")
    );
    let remove = node_named("Remove pasted text", cx);
    cx.simulate_a11y_action(remove, Action::Click);
    let (named, told) = read_out(cx);
    assert!(!chipped(&named));
    assert_eq!(told.as_deref(), Some("Removed Pasted text, 12 lines"));
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(host.take(), Vec::<String>::new(), "nothing to send");
}

#[gpui::test]
fn a_pasted_image_goes_with_the_reply(cx: &mut TestAppContext) {
    let (_, host, cx) = reply_on(Vec::new(), cx);
    cx.simulate_a11y_activation();
    let png = crate::pastes::tests::png();
    let image = gpui::Image::from_bytes(gpui::ImageFormat::Png, png.clone());
    cx.write_to_clipboard(gpui::ClipboardItem {
        entries: vec![gpui::ClipboardEntry::Image(image)],
    });
    cx.dispatch_action(crate::text_input::Paste);
    let (named, told) = read_out(cx);
    assert!(
        named.contains(&("Label".into(), "Image".into(), None)),
        "{named:?}"
    );
    assert!(named.contains(&("Button".into(), "Remove image".into(), None)));
    assert_eq!(told.as_deref(), Some("Image added"));
    cx.simulate_input("What is this");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(
        host.take(),
        [
            format!("task task-1 Pictures([Png of {} bytes])", png.len()),
            "task task-1 Reply(\"What is this\")".to_string(),
        ]
    );
}

fn picture(name: Option<&str>) -> crate::agents::picture::Picture {
    crate::agents::picture::Picture {
        kind: crate::agents::picture::Kind::Png,
        bytes: crate::pastes::tests::png().into(),
        name: name.map(String::from),
    }
}

fn held(view: &Entity<super::super::TalkView>, cx: &mut VisualTestContext) -> Vec<String> {
    view.read_with(cx, |view, _| {
        (view.pastes.chips().into_iter())
            .map(|chip| chip.title.to_string())
            .collect()
    })
}

#[gpui::test]
fn a_sent_message_shows_its_image_chips(cx: &mut TestAppContext) {
    let pictures = [picture(None), picture(None), picture(Some("plan.png"))];
    let chips = crate::pastes::image_chips(&pictures);
    let (_, _, cx) = reply_on(vec![Line::You("What are these".into(), chips)], cx);
    cx.simulate_a11y_activation();
    let (named, _) = read_out(cx);
    for spoken in ["Image 1", "Image 2", "Image, plan.png"] {
        assert!(
            named.contains(&("Label".into(), spoken.into(), None)),
            "{spoken}: {named:?}"
        );
    }
    assert!(
        !named
            .iter()
            .any(|(_, label, _)| label.starts_with("Remove"))
    );
}

#[gpui::test]
fn edit_on_a_queued_message_brings_its_chips_back(cx: &mut TestAppContext) {
    let (shell, host, cx) = shown(cx);
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    shell.update(cx, |shell, cx| {
        let talk = Conversation {
            queued: vec![crate::agents::task::Queued {
                text: "Also these".into(),
                pictures: vec![picture(None), picture(Some("plan.png"))],
                pages: Vec::new(),
            }],
            ..conversation(1)
        };
        shell.set_conversation(Some(talk), cx);
    });
    view.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    let edit = view
        .read_with(cx, |view, _| {
            view.queued_drawn.borrow().get(&("edit", 0)).copied()
        })
        .expect("the queued row's Edit");
    host.take();
    cx.simulate_click(edit.center(), Modifiers::none());
    cx.run_until_parked();
    assert_eq!(host.take(), ["task task-1 RemoveQueued(0)"]);
    let reply = view.read_with(cx, |view, _| view.reply.clone());
    assert_eq!(typed(&reply, cx), "Also these");
    assert_eq!(held(&view, cx), ["Image", "plan.png"]);
    cx.update(|window, cx| window.focus(&reply.focus_handle(cx), cx));
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let sent = host.take();
    assert!(
        sent[0].starts_with("task task-1 Pictures([Png of"),
        "{sent:?}"
    );
    assert_eq!(sent[1], "task task-1 Reply(\"Also these\")");
}

#[gpui::test]
fn a_threads_draft_keeps_its_pastes(cx: &mut TestAppContext) {
    let (shell, _, cx) = shown(cx);
    let other = Card {
        agent: "task-2".into(),
        title: "Hotel in Porto".into(),
        ..card()
    };
    shell.update(cx, |shell, cx| {
        shell.set_task_cards(vec![card(), other.clone()], cx)
    });
    let view = |cx: &mut VisualTestContext| {
        shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone())
    };
    let first = view(cx);
    let reply = first.read_with(cx, |view, _| view.reply.clone());
    cx.update(|window, cx| window.focus(&reply.focus_handle(cx), cx));
    cx.simulate_input("Sum these");
    paste(&long_paste(), cx);
    let png = crate::pastes::tests::png();
    let image = gpui::Image::from_bytes(gpui::ImageFormat::Png, png);
    cx.write_to_clipboard(gpui::ClipboardItem {
        entries: vec![gpui::ClipboardEntry::Image(image)],
    });
    cx.dispatch_action(crate::text_input::Paste);
    cx.run_until_parked();
    let chips = held(&first, cx);
    assert_eq!(chips, ["Pasted text \u{b7} 12 lines", "Image"]);
    shell.update(cx, |shell, cx| shell.show_task("task-2".into(), cx));
    cx.run_until_parked();
    assert!(
        held(&view(cx), cx).is_empty(),
        "the other's field is its own"
    );
    shell.update(cx, |shell, cx| shell.show_task("task-1".into(), cx));
    cx.run_until_parked();
    let back = view(cx);
    let reply = back.read_with(cx, |view, _| view.reply.clone());
    assert_eq!(typed(&reply, cx), "Sum these");
    assert_eq!(held(&back, cx), chips);
    back.update(cx, |view, _| view.pastes.remove(0));
    let reply_again = reply.clone();
    cx.update(|window, cx| reply_again.update(cx, |input, cx| input.reset("".into(), window, cx)));
    shell.update(cx, |shell, cx| shell.show_task("task-2".into(), cx));
    cx.run_until_parked();
    shell.update(cx, |shell, cx| shell.show_task("task-1".into(), cx));
    cx.run_until_parked();
    assert_eq!(held(&view(cx), cx), ["Image"]);
}

#[test]
fn a_removal_and_a_failed_copy_are_quiet_lines_by_name_or_count() {
    let said = |kind| super::super::ilo_head(&kind, "Claude").said;
    let file = || LeftOut::File("notes.txt".into());
    assert_eq!(
        said(IloKind::Removed { what: file() }),
        format!("{PRODUCT} \u{b7} You removed \u{201c}notes.txt\u{201d}")
    );
    assert_eq!(
        said(IloKind::Removed {
            what: LeftOut::Files(2)
        }),
        format!("{PRODUCT} \u{b7} You removed 2 files")
    );
    assert_eq!(
        said(IloKind::NotCopiedHere { what: file() }),
        format!("{PRODUCT} \u{b7} Couldn\u{2019}t copy \u{201c}notes.txt\u{201d} to this thread")
    );
    assert_eq!(
        said(IloKind::NotCopiedHere {
            what: LeftOut::Files(3)
        }),
        format!("{PRODUCT} \u{b7} Couldn\u{2019}t copy 3 files to this thread")
    );
}

#[gpui::test]
fn an_at_in_the_reply_opens_the_add_menu_on_its_search(cx: &mut TestAppContext) {
    type Shown = Rc<RefCell<Option<(Vec<MenuEntry>, crate::text_input::Chosen)>>>;
    let (shell, _, cx) = shown(cx);
    let shown_menu: Shown = Rc::default();
    let into = shown_menu.clone();
    cx.update(|_, cx| {
        cx.set_global(crate::menu::EntriesMenu(Rc::new(
            move |items, _, _, _, chosen, _| *into.borrow_mut() = Some((items, chosen)),
        )))
    });
    for adds_files in [false, true] {
        let talk = Conversation {
            adds_files,
            ..conversation(1)
        };
        shell.update(cx, |shell, cx| shell.set_conversation(Some(talk), cx));
        cx.run_until_parked();
        let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
        let reply = view.read_with(cx, |view, _| view.reply.clone());
        cx.update(|window, cx| window.focus(&reply.focus_handle(cx), cx));
        reply.update_in(cx, |input, window, cx| {
            input.set_text("Sum these ".into(), 10, window, cx)
        });
        cx.run_until_parked();
        cx.simulate_input("@");
        cx.run_until_parked();
        let Some((items, chosen)) = shown_menu.borrow_mut().take() else {
            assert!(!adds_files, "the @ opened nothing");
            assert_eq!(typed(&reply, cx), "Sum these @");
            continue;
        };
        assert!(adds_files, "an @ opened a menu with nothing to add");
        let titles: Vec<String> = items.iter().map(|item| item.title.to_string()).collect();
        let rows = [
            crate::plus::ADD_TO_THREAD,
            crate::plus::NO_OPEN_TABS,
            "",
            crate::plus::FILE,
            crate::plus::FOLDER,
        ];
        assert_eq!(titles, rows.map(|row| MenuEntry::label(row).to_string()));
        assert!(items[0].field);
        cx.update(|window, cx| chosen(crate::menu::Closed::Chose(3), window, cx));
        cx.run_until_parked();
        assert_eq!(typed(&reply, cx), "Sum these ");
        assert!(cx.did_prompt_for_paths(), "no panel opened");
        cx.simulate_path_prompt_response(|asked| {
            assert!(asked.files && !asked.directories && asked.multiple);
            None
        });
    }
}

type ShownMenu = Rc<RefCell<Option<(Vec<MenuEntry>, crate::text_input::Chosen)>>>;

fn menu_shown(cx: &mut VisualTestContext) -> ShownMenu {
    let shown: ShownMenu = Rc::default();
    let into = shown.clone();
    cx.update(|_, cx| {
        cx.set_global(crate::menu::EntriesMenu(Rc::new(
            move |items, _, _, _, chosen, _| *into.borrow_mut() = Some((items, chosen)),
        )))
    });
    shown
}

const PARKS: &str = "https://www.atlas.example/parks";

fn parks_open(shell: &Entity<Shell>, cx: &mut VisualTestContext) {
    shell.update(cx, |shell, cx| {
        let page = crate::shell::Page {
            url: PARKS.into(),
            ..Default::default()
        };
        shell.set_page(11, page, cx);
        shell.set_title(11, "Parks".into(), cx);
    });
    cx.run_until_parked();
}

fn reply_reading(
    shell: &Entity<Shell>,
    text: &str,
    cx: &mut VisualTestContext,
) -> (Entity<super::super::TalkView>, Entity<TextInput>) {
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let reply = view.read_with(cx, |view, _| view.reply.clone());
    cx.update(|window, cx| window.focus(&reply.focus_handle(cx), cx));
    let caret = text.len();
    reply.update_in(cx, |input, window, cx| {
        input.set_text(text.to_string().into(), caret, window, cx)
    });
    cx.run_until_parked();
    (view, reply)
}

#[gpui::test]
fn the_replys_menu_lists_the_spaces_tabs_and_a_pick_goes_with_that_message(
    cx: &mut TestAppContext,
) {
    let (shell, host, cx) = shown(cx);
    let shown_menu = menu_shown(cx);
    parks_open(&shell, cx);
    let (view, reply) = reply_reading(&shell, "Compare ", cx);
    cx.simulate_input("@");
    cx.run_until_parked();
    let (items, chosen) = shown_menu
        .borrow_mut()
        .take()
        .expect("the @ opened nothing");
    let rows: Vec<(String, Option<String>)> = (items.iter())
        .filter(|item| !item.unmatched)
        .map(|item| {
            (
                item.title.to_string(),
                item.detail.as_ref().map(|d| d.to_string()),
            )
        })
        .collect();
    assert_eq!(
        rows,
        [
            (
                MenuEntry::label(crate::plus::ADD_TO_THREAD).to_string(),
                None
            ),
            ("Parks".into(), Some("atlas.example".into())),
        ]
    );
    let parks = items
        .iter()
        .position(|item| item.page)
        .expect("the tab's row");
    cx.update(|window, cx| chosen(crate::menu::Closed::Chose(parks), window, cx));
    cx.run_until_parked();
    assert_eq!(typed(&reply, cx), "Compare ", "the @ stayed");
    let chips: Vec<String> = view.read_with(cx, |view, _| {
        (view.pastes.chips().into_iter())
            .map(|chip| chip.spoken.to_string())
            .collect()
    });
    assert_eq!(chips, ["Parks, atlas.example, tab"]);

    host.take();
    cx.simulate_input("these");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let picked = crate::agents::task::PickedPage {
        url: PARKS.into(),
        title: "Parks".into(),
        site: "atlas.example".into(),
    };
    assert_eq!(
        host.take(),
        [
            format!("task task-1 Pages([{picked:?}])"),
            "task task-1 Reply(\"Compare these\")".to_string(),
        ]
    );
    assert!(view.read_with(cx, |view, _| view.pastes.is_empty()));
    cx.simulate_input("And the trains");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(host.take(), ["task task-1 Reply(\"And the trains\")"]);
}

#[gpui::test]
fn a_full_width_at_committed_in_the_reply_opens_the_add_menu(cx: &mut TestAppContext) {
    let (shell, _, cx) = shown(cx);
    let shown_menu = menu_shown(cx);
    parks_open(&shell, cx);
    let (_, reply) = reply_reading(&shell, "pack", cx);
    let compose = |text: &str, cx: &mut VisualTestContext| {
        reply.update_in(cx, |input, window, cx| {
            input.replace_and_mark_text_in_range(None, text, None, window, cx)
        });
        cx.run_until_parked();
    };
    let commit = |text: &str, cx: &mut VisualTestContext| {
        reply.update_in(cx, |input, window, cx| {
            input.replace_text_in_range(None, text, window, cx)
        });
        cx.run_until_parked();
    };
    compose("\u{ff20}", cx);
    commit("\u{ff20}", cx);
    assert!(shown_menu.borrow_mut().take().is_none(), "inside a word");
    assert_eq!(typed(&reply, cx), "pack\u{ff20}");

    let (_, reply) = reply_reading(&shell, "pack ", cx);
    let compose = |text: &str, cx: &mut VisualTestContext| {
        reply.update_in(cx, |input, window, cx| {
            input.replace_and_mark_text_in_range(None, text, None, window, cx)
        });
        cx.run_until_parked();
    };
    compose("\u{ff20}", cx);
    assert!(reply.read_with(cx, |input, _| input.composing()));
    assert!(
        shown_menu.borrow_mut().take().is_none(),
        "opened while composing"
    );
    reply.update_in(cx, |input, window, cx| {
        input.replace_text_in_range(None, "\u{ff20}", window, cx)
    });
    cx.run_until_parked();
    let (items, chosen) = shown_menu
        .borrow_mut()
        .take()
        .expect("the ＠ opened nothing");
    let parks = items
        .iter()
        .position(|item| item.page)
        .expect("the tab's row");
    cx.update(|window, cx| chosen(crate::menu::Closed::Chose(parks), window, cx));
    cx.run_until_parked();
    assert_eq!(typed(&reply, cx), "pack ", "the ＠ stayed");
}
