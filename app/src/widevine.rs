use std::rc::Rc;

use gpui::{App, Context, SharedString};

use crate::bc;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Widevine {
    #[default]
    None,
    Absent,
    Downloading,
    Failed,
    Restart,
    Ready,
}

impl Widevine {
    pub fn from_core(state: i32) -> Self {
        match u32::try_from(state).unwrap_or(bc::BC_WIDEVINE_NONE) {
            bc::BC_WIDEVINE_ABSENT => Self::Absent,
            bc::BC_WIDEVINE_DOWNLOADING => Self::Downloading,
            bc::BC_WIDEVINE_FAILED => Self::Failed,
            bc::BC_WIDEVINE_RESTART => Self::Restart,
            bc::BC_WIDEVINE_READY => Self::Ready,
            _ => Self::None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Absent => "absent",
            Self::Downloading => "downloading",
            Self::Failed => "failed",
            Self::Restart => "restart",
            Self::Ready => "ready",
        }
    }

    pub fn downloadable(self) -> bool {
        matches!(self, Self::Absent | Self::Failed)
    }

    pub fn removable(self) -> bool {
        matches!(self, Self::Restart | Self::Ready)
    }
}

pub trait Module {
    fn state(&self) -> Widevine;
    fn download(&self);
    fn remove(&self);
    fn restart(&self, cx: &mut App);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Download,
    Remove,
    Restart,
}

pub const RESTART: &str = concat!("Restart ", env!("PRODUCT_NAME"));

pub struct WidevineRow {
    module: Rc<dyn Module>,
    state: Widevine,
}

impl WidevineRow {
    pub fn new(module: Rc<dyn Module>) -> Self {
        let state = module.state();
        Self { module, state }
    }

    pub fn check(&mut self, cx: &mut Context<Self>) {
        let state = self.module.state();
        if state != self.state {
            self.state = state;
            cx.notify();
        }
    }

    pub fn state(&self) -> Widevine {
        self.state
    }

    pub fn shown(&self) -> bool {
        self.state != Widevine::None
    }

    pub fn title(&self) -> SharedString {
        "Google's Widevine module".into()
    }

    pub fn detail(&self) -> SharedString {
        let detail = match self.state {
            Widevine::None | Widevine::Absent => concat!(
                "Netflix and Spotify play their video with it. Proprietary, so ",
                env!("PRODUCT_NAME"),
                " downloads it from Google only if you choose to."
            ),
            Widevine::Downloading => "Downloading from Google…",
            Widevine::Failed => "It didn't download. Check your connection and try again.",
            Widevine::Restart => concat!(
                "Downloaded from Google. Sites play with it once ",
                env!("PRODUCT_NAME"),
                " restarts."
            ),
            Widevine::Ready => "Downloaded from Google, which keeps it up to date.",
        };
        detail.into()
    }

    pub fn actions(&self) -> &'static [(Action, &'static str)] {
        match self.state {
            Widevine::Absent => &[(Action::Download, "Download")],
            Widevine::Failed => &[(Action::Download, "Try Again")],
            Widevine::Restart => &[(Action::Remove, "Remove"), (Action::Restart, RESTART)],
            Widevine::Ready => &[(Action::Remove, "Remove")],
            Widevine::None | Widevine::Downloading => &[],
        }
    }

    pub fn act(&self, action: Action, cx: &mut App) {
        match action {
            Action::Download if self.state.downloadable() => self.module.download(),
            Action::Remove if self.state.removable() => self.module.remove(),
            Action::Restart if self.state == Widevine::Restart => self.module.restart(cx),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    use gpui::{App, AppContext, Entity, TestAppContext};

    use super::{Action, Module, RESTART, Widevine, WidevineRow};

    #[derive(Default)]
    struct Core {
        state: Cell<Widevine>,
        asked: RefCell<Vec<&'static str>>,
    }

    impl Module for Core {
        fn state(&self) -> Widevine {
            self.state.get()
        }

        fn download(&self) {
            self.asked.borrow_mut().push("download");
        }

        fn remove(&self) {
            self.asked.borrow_mut().push("remove");
        }

        fn restart(&self, _: &mut App) {
            self.asked.borrow_mut().push("restart");
        }
    }

    fn row(core: &Rc<Core>, cx: &mut TestAppContext) -> Entity<WidevineRow> {
        let module = core.clone();
        cx.new(|_| WidevineRow::new(module))
    }

    fn labels(row: &Entity<WidevineRow>, cx: &mut TestAppContext) -> Vec<&'static str> {
        row.read_with(cx, |row, _| {
            row.actions().iter().map(|(_, label)| *label).collect()
        })
    }

    fn click(row: &Entity<WidevineRow>, action: Action, cx: &mut TestAppContext) {
        row.update(cx, |row, cx| row.act(action, cx));
    }

    fn moves(core: &Core, row: &Entity<WidevineRow>, state: Widevine, cx: &mut TestAppContext) {
        core.state.set(state);
        row.update(cx, |row, cx| row.check(cx));
    }

    #[gpui::test]
    fn there_is_no_row_where_the_core_offers_none(cx: &mut TestAppContext) {
        let core = Rc::new(Core::default());
        let row = row(&core, cx);
        row.read_with(cx, |row, _| assert!(!row.shown()));
        assert!(labels(&row, cx).is_empty());
        click(&row, Action::Download, cx);
        click(&row, Action::Restart, cx);
        assert!(core.asked.borrow().is_empty());
    }

    #[gpui::test]
    fn the_row_downloads_the_module_and_follows_the_core(cx: &mut TestAppContext) {
        let core = Rc::new(Core {
            state: Cell::new(Widevine::Absent),
            ..Core::default()
        });
        let row = row(&core, cx);
        row.read_with(cx, |row, _| {
            assert!(row.shown());
            assert!(row.title().starts_with("Google's"));
        });
        assert_eq!(labels(&row, cx), ["Download"]);
        click(&row, Action::Download, cx);
        click(&row, Action::Remove, cx);
        click(&row, Action::Restart, cx);
        assert_eq!(*core.asked.borrow(), ["download"]);
        moves(&core, &row, Widevine::Downloading, cx);
        assert!(labels(&row, cx).is_empty());
        click(&row, Action::Download, cx);
        assert_eq!(core.asked.borrow().len(), 1, "a second download began");
        moves(&core, &row, Widevine::Failed, cx);
        assert_eq!(labels(&row, cx), ["Try Again"]);
    }

    #[gpui::test]
    fn the_row_restarts_for_the_module_it_downloaded(cx: &mut TestAppContext) {
        let core = Rc::new(Core {
            state: Cell::new(Widevine::Restart),
            ..Core::default()
        });
        let row = row(&core, cx);
        row.read_with(cx, |row, _| assert!(row.detail().contains("restarts")));
        assert_eq!(labels(&row, cx), ["Remove", RESTART]);
        assert_eq!(RESTART, concat!("Restart ", env!("PRODUCT_NAME")));
        click(&row, Action::Restart, cx);
        assert_eq!(*core.asked.borrow(), ["restart"]);
        moves(&core, &row, Widevine::Ready, cx);
        assert_eq!(labels(&row, cx), ["Remove"]);
        click(&row, Action::Restart, cx);
        assert_eq!(
            core.asked.borrow().len(),
            1,
            "a loaded module restarted the browser"
        );
    }

    #[gpui::test]
    fn the_row_removes_the_module(cx: &mut TestAppContext) {
        let core = Rc::new(Core {
            state: Cell::new(Widevine::Ready),
            ..Core::default()
        });
        let row = row(&core, cx);
        let redrawn = Rc::new(Cell::new(0));
        let _watch = cx.update(|cx| {
            let redrawn = redrawn.clone();
            cx.observe(&row, move |_, _| redrawn.set(redrawn.get() + 1))
        });
        assert_eq!(labels(&row, cx), ["Remove"]);
        click(&row, Action::Download, cx);
        click(&row, Action::Remove, cx);
        assert_eq!(*core.asked.borrow(), ["remove"]);
        moves(&core, &row, Widevine::Absent, cx);
        cx.run_until_parked();
        assert_eq!(redrawn.get(), 1);
        assert_eq!(labels(&row, cx), ["Download"]);
    }
}
