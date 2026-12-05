use std::rc::Rc;

use gpui::{Entity, TestAppContext, VisualTestContext};

use super::{Chooser, ChooserDevice, DeviceKind, Scan};
use crate::shell::{Folders, Question, Shell, recorder::Recorder};

fn shell(cx: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext, Rc<Recorder>) {
    let host = Rc::new(Recorder::default());
    let browser = host.clone();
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
    host.take();
    (shell, cx, host)
}

fn ports(devices: Vec<ChooserDevice>) -> Chooser {
    Chooser {
        site: "flasher.example.com".into(),
        kind: DeviceKind::Serial,
        devices,
        scan: Scan::Live,
    }
}

#[gpui::test]
fn the_card_is_its_tab_s_after_the_page_s_question(cx: &mut TestAppContext) {
    let (shell, cx, host) = shell(cx);
    let tv = crate::shell::Cast {
        header: "Cast tab".into(),
        devices: Vec::new(),
    };
    shell.update(cx, |shell, cx| {
        shell.set_chooser(11, Some(ports(Vec::new())), cx);
        assert!(
            shell.chooser().is_none(),
            "another tab's request took the card"
        );
        shell.set_selected(11, cx);
        assert!(shell.chooser().is_some());
        shell.set_cast(11, Some(tv), cx);
        let permissions = vec!["Use your camera".into()];
        shell.set_question(
            11,
            Some(Question {
                site: "example.com".into(),
                permissions,
            }),
            cx,
        );
        assert!(
            shell.chooser().is_none(),
            "the chooser covered the page's question"
        );
        shell.set_question(11, None, cx);
        assert!(shell.chooser().is_some() && shell.page_asks());
        shell.set_selected(10, cx);
        shell.set_selected(11, cx);
        assert!(
            shell.chooser().is_some(),
            "showing another tab ended the request"
        );
        shell.set_chooser(11, None, cx);
        assert!(!shell.page_asks());
    });
    assert!(!host.take().iter().any(|asked| asked.contains("chooser")));
}
