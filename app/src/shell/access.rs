use gpui::{
    SharedString, StatefulInteractiveElement,
    accesskit::{Action, Role},
};

pub(super) trait Accessible: StatefulInteractiveElement + Sized {
    fn button_named(self, name: impl Into<SharedString>) -> Self {
        self.role(Role::Button).aria_label(name)
    }

    fn pressed_by_mouse_down(self, press: bool, menu: bool) -> Self {
        self.a11y_synthetic_children(move |builder| {
            let node = builder.parent_node();
            if press {
                node.add_action(Action::Click);
            }
            if menu {
                node.add_action(Action::ShowContextMenu);
            }
        })
    }
}

impl<E: StatefulInteractiveElement> Accessible for E {}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use gpui::{Entity, TestAppContext, VisualTestContext, accesskit::TreeUpdate};

    use crate::shell::{Folders, Page, Shell, recorder::Recorder};

    struct Tree(TreeUpdate);

    impl Tree {}

    fn shell(
        cx: &mut TestAppContext,
        shown: u64,
    ) -> (Entity<Shell>, &mut VisualTestContext, Rc<Recorder>) {
        let host = Rc::new(Recorder::default());
        let browser = host.clone();
        let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
        let folders = Folders {
            folders: [(9, ("Work".into(), false))].into(),
            parents: [(10, 9)].into(),
            ..Default::default()
        };
        shell.update(cx, |shell, cx| {
            let space = (1, "Home".into(), None, 1, "".into(), "".into(), "".into());
            shell.set_spaces(vec![space], cx);
            shell.set_space(1, cx);
            shell.set_tabs(
                1,
                vec![1, 2, 3, 9, 10],
                vec![4, 5, 6],
                Vec::new(),
                folders,
                cx,
            );
            for (tab, title) in [
                (1, "Docs"),
                (2, "Mail"),
                (3, "Notes"),
                (10, "Wiki"),
                (4, "News"),
                (5, "Video"),
            ] {
                shell.set_title(tab, title.into(), cx);
            }
            shell.set_title(6, "Search".into(), cx);
            let playing = Page {
                audible: true,
                loading: true,
                ..Page::default()
            };
            shell.set_page(5, playing, cx);
            shell.set_selected(shown, cx);
        });
        cx.run_until_parked();
        (shell, cx, host)
    }

    #[gpui::test]
    fn no_tree_is_built_until_an_assistive_app_asks(cx: &mut TestAppContext) {
        let (shell, cx, _) = shell(cx, 2);
        assert!(!shell.read_with(cx, |shell, _| shell.a11y));
        assert!(cx.a11y_tree().is_none());
        cx.simulate_a11y_activation();
        assert!(shell.read_with(cx, |shell, _| shell.a11y));
        assert!(cx.a11y_tree().is_some());
    }
}
