use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::{CString, c_void};
use std::rc::Rc;

use browser::find_status::Find;
use browser::log;
use browser::navigator::Navigator;
use browser::shell::{Browser, Command, Shell};
use browser::woven2_settings::Ui2Prefs;
use gpui::{
    AnyWindowHandle, App, Bounds, Context, Entity, IntoElement, Render, TitlebarOptions,
    WeakEntity, Window, WindowBackgroundAppearance, WindowBounds, WindowHandle, WindowKind,
    WindowOptions, div, point, prelude::*, px, size,
};
use woven_ui::capsule::{
    self, CapsuleAction, CapsuleHost, CapsuleView, FindStep, POPOVER_WIDTH, Popover,
    RestPreference, Shape, SpaceStep, TopBarProbe, ZoomStep,
};
use woven_ui::layout::Rect;
use woven_ui::model::Matches;
use woven_ui::model::SurfaceStyle;
use woven_ui::peek::{Peek, PeekHost, PeekView};
use woven_ui::settings::AddressPill;
use woven_ui::tokens::{size as sizes, space};
use woven_ui::{PageState, Snapshot};

use crate::engine::Engine;
use crate::{bc, ns_view, platform};

pub(super) const SHADOW: f32 = 24.;

pub(super) fn zoom_step(step: ZoomStep) -> i32 {
    match step {
        ZoomStep::Out => -1,
        ZoomStep::In => 1,
        ZoomStep::Reset => 0,
    }
}

pub(super) fn matches_of(find: &Find) -> Option<Matches> {
    find.open.then(|| Matches {
        at: find.selected.max(0) as usize,
        of: find.matches.max(0) as usize,
    })
}

pub(super) fn popover_height(popover: Option<Popover>, extensions: usize) -> f32 {
    let rows = match popover {
        None => return 0.,
        Some(Popover::SiteControls) => 2,
        Some(Popover::Extensions) => extensions.max(1),
    } as f32;
    space::DETACHED + 2. * space::PILL_PAD + rows * sizes::CELL + (rows - 1.) * space::LIST_GAP
}

pub(super) fn probe(top_center_occupied: bool, header_height: f64) -> TopBarProbe {
    let header_height_px = match header_height.is_finite() {
        true => header_height.max(0.) as f32,
        false => 0.,
    };
    TopBarProbe {
        top_center_occupied,
        header_height_px,
    }
}

pub(super) fn rest_of(address_pill: AddressPill) -> RestPreference {
    match address_pill {
        AddressPill::Smart => RestPreference::Smart,
        AddressPill::Minimal => RestPreference::Minimal,
    }
}

thread_local! {
    static PROBES: RefCell<HashMap<u64, TopBarProbe>> = RefCell::new(HashMap::new());
}

pub(super) fn probe_of(tab: u64) -> TopBarProbe {
    PROBES.with_borrow(|probes| probes.get(&tab).copied().unwrap_or_default())
}

pub(super) fn keep_probe(tab: u64, probe: TopBarProbe) -> bool {
    PROBES.with_borrow_mut(|probes| probes.insert(tab, probe) != Some(probe))
}

pub(super) fn forget_probe(tab: u64) {
    PROBES.with_borrow_mut(|probes| probes.remove(&tab));
}

pub(super) fn frame(page_width: f32, shape: Shape, host: &str, popover: f32) -> Rect {
    let rect = capsule::frame(page_width, 0., shape, host);
    let width = match popover > 0. {
        true => rect.width.max(POPOVER_WIDTH),
        false => rect.width,
    };
    Rect {
        x: rect.x + (rect.width - width) / 2. - SHADOW,
        y: 0.,
        width: width + 2. * SHADOW,
        height: rect.y + rect.height + popover + SHADOW,
    }
}

struct PillHost {
    window: bc::bc_id,
    ui_view: *mut c_void,
    shell: WeakEntity<Shell>,
    engine: Rc<Engine>,
    query: Rc<RefCell<String>>,
}

impl PillHost {
    fn tab(&self, cx: &App) -> u64 {
        self.shell
            .upgrade()
            .map_or(0, |shell| shell.read(cx).selected())
    }

    fn run(&self, command: Command, cx: &mut App) {
        if let Some(shell) = self.shell.upgrade() {
            shell.update(cx, |shell, cx| shell.run(command, "ui2", cx));
        }
    }

    fn find(&self, tab: u64, forward: bool) {
        find_in(tab, &self.query.borrow(), forward);
    }
}

fn find_in(tab: u64, query: &str, forward: bool) {
    if let Ok(text) = CString::new(query)
        && tab != 0
    {
        unsafe { bc::bc_tab_find(tab, text.as_ptr(), forward) };
    }
}

impl CapsuleHost for PillHost {
    fn capsule(&self, action: CapsuleAction, cx: &mut App) {
        let tab = self.tab(cx);
        match action {
            CapsuleAction::OpenField => {
                let window = self.window;
                let url = (self.shell.upgrade()).map(|shell| shell.read(cx).page(tab).url.clone());
                cx.defer(move |cx| super::modal::field(window, url.map(|url| (tab, url)), cx));
            }
            CapsuleAction::Back => Navigator::go_back(self.engine.as_ref(), tab, cx),
            CapsuleAction::Forward => Navigator::go_forward(self.engine.as_ref(), tab, cx),
            CapsuleAction::Spaces => {
                let window = self.window;
                cx.defer(move |cx| super::modal::stage(window, cx));
            }
            CapsuleAction::StepSpace(SpaceStep::Previous) => self.run(Command::PreviousSpace, cx),
            CapsuleAction::StepSpace(SpaceStep::Next) => self.run(Command::NextSpace, cx),
            CapsuleAction::Find(typed) => {
                self.query.replace(typed);
                self.find(tab, true);
            }
            CapsuleAction::FindStep(FindStep::Next) => self.find(tab, true),
            CapsuleAction::FindStep(FindStep::Previous) => self.find(tab, false),
            CapsuleAction::FindStep(FindStep::Close) => {
                self.query.borrow_mut().clear();
                unsafe {
                    bc::bc_tab_find_close(tab);
                    #[cfg(target_os = "macos")]
                    platform::host_release_find_bar_keyboard(self.ui_view);
                    bc::bc_window_focus_page(self.window);
                    platform::host_show_find_bar(self.ui_view, false);
                }
            }
            CapsuleAction::Mute(muted) => self.engine.set_muted(tab, muted, cx),
            CapsuleAction::Zoom(step) if tab != 0 => {
                let percent = unsafe { bc::bc_tab_zoom(tab, zoom_step(step)) };
                log!("browser: ui2 zoom {tab} {percent}%");
                zoomed(
                    self.window,
                    tab,
                    percent.clamp(0, i32::from(u16::MAX)) as u16,
                    cx,
                );
            }
            CapsuleAction::Zoom(_) => {}
            CapsuleAction::ShowSecurity => {
                let url = self
                    .shell
                    .upgrade()
                    .map(|shell| shell.read(cx).page(tab).url.clone());
                let target = match url.as_deref() {
                    Some(url) if url.starts_with("http://") || url.starts_with("https://") => {
                        format!("chrome://settings/content/siteDetails?site={url}")
                    }
                    _ => "chrome://settings/content".to_string(),
                };
                self.engine.open_page(&target, cx);
            }
            CapsuleAction::BlockAgents(block) => {
                let url = self
                    .shell
                    .upgrade()
                    .map(|shell| shell.read(cx).page(tab).url.clone());
                if let (Some(url), Some(agents)) = (url, browser::agents::global(cx)) {
                    agents.update(cx, |agents, cx| match block {
                        true => {
                            agents.fence(&url, cx);
                        }
                        false => {
                            if let Some(entry) =
                                browser::agents::fence::entry_for(agents.fenced(), &url)
                                    .map(str::to_owned)
                            {
                                agents.unfence(&entry, cx);
                            }
                        }
                    });
                }
            }
            CapsuleAction::Extension(_) => self.run(Command::ManageExtensions, cx),
        }
    }
}

pub(crate) struct Pill {
    capsule: Entity<CapsuleView>,
    ui_view: *mut c_void,
    page_width: f32,
    page: PageState,
    zoom: HashMap<u64, u16>,
    matches: HashMap<u64, Matches>,
    tab: u64,
    surface: SurfaceStyle,
    rest: RestPreference,
    placed: Option<Rect>,
    peek: Option<Entity<PeekView>>,
    query: Rc<RefCell<String>>,
    hidden: bool,
}

pub(super) fn peek_frame(page_width: f32) -> Rect {
    Rect {
        x: 0.,
        y: 0.,
        width: page_width,
        height: space::PEEK_INSET + sizes::PILL + SHADOW,
    }
}

impl Pill {
    fn place(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let capsule = self.capsule.read(cx);
        let popover = popover_height(capsule.capsule().popover(), self.page.extensions.len());
        let shape = match capsule.animating() {
            true => Shape::Pill {
                top: capsule::pill_top(probe_of(self.tab).header_height_px),
            },
            false => capsule.shape(),
        };
        let shown = match self.peek.is_some() {
            true => peek_frame(self.page_width),
            false => frame(self.page_width, shape, &self.page.host, popover),
        };
        if self.placed == Some(shown) || self.page_width <= 0. {
            return;
        }
        self.placed = Some(shown);
        window.resize(size(px(shown.width), px(shown.height)));
        let right = (self.page_width - shown.x - shown.width).max(0.);
        let view = ns_view(window);
        unsafe {
            platform::host_add_find_bar(self.ui_view, view, right.into(), 0.);
            platform::host_show_find_bar(self.ui_view, false);
        }
    }

    fn page(&self) -> PageState {
        PageState {
            zoom: self.zoom.get(&self.tab).copied().unwrap_or(100),
            matches: self.matches.get(&self.tab).copied(),
            ..self.page.clone()
        }
    }

    fn feed(&mut self, snapshot: &Snapshot, cx: &mut Context<Self>) {
        self.tab = snapshot.selected;
        self.page = snapshot.page.clone();
        self.page_width = snapshot.window_width;
        self.surface = snapshot.surface;
        self.rest =
            (cx.try_global::<Ui2Prefs>()).map_or(self.rest, |prefs| rest_of(prefs.address_pill));
        let title = (snapshot.selected_tab()).map_or_else(|| "".into(), |tab| tab.title.clone());
        let (space, page, surface) = (snapshot.space.clone(), self.page(), snapshot.surface);
        let (probe, rest) = (probe_of(self.tab), self.rest);
        self.capsule.update(cx, |capsule, cx| {
            capsule.set_page(space, page, surface, cx);
            capsule.set_title(title, cx);
            capsule.set_probe(probe, rest, cx);
        });
    }

    fn probed(&mut self, cx: &mut Context<Self>) {
        let (probe, rest) = (probe_of(self.tab), self.rest);
        self.capsule
            .update(cx, |capsule, cx| capsule.set_probe(probe, rest, cx));
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        let page = self.page();
        let space = self.capsule.read(cx).space().into();
        let surface = self.surface;
        self.capsule.update(cx, |capsule, cx| {
            capsule.set_page(space, page, surface, cx);
            capsule.zoomed(cx);
        });
    }
}

impl Render for Pill {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let blank = self.hidden
            || (self.peek.is_none()
                && self.page.host.is_empty()
                && !self.capsule.read(cx).animating()
                && !matches!(self.capsule.read(cx).shape(), Shape::Pill { .. }));
        if blank {
            woven_ui::glass::clear(window);
            #[cfg(target_os = "macos")]
            unsafe {
                platform::host_set_glass(ns_view(window), 0., 0., 0., 0., 0., 0., false);
            }
            return div().size_full().into_any_element();
        }
        match &self.peek {
            Some(peek) => peek.clone().into_any_element(),
            None => div()
                .size_full()
                .px(px(SHADOW))
                .child(self.capsule.clone())
                .into_any_element(),
        }
    }
}

thread_local! {
    static PILLS: RefCell<Vec<(bc::bc_id, WindowHandle<Pill>)>> = const { RefCell::new(Vec::new()) };
}

fn pill_of(window: bc::bc_id) -> Option<WindowHandle<Pill>> {
    PILLS.with_borrow(|all| {
        (all.iter())
            .find(|(id, _)| *id == window)
            .map(|(_, pill)| *pill)
    })
}

pub(crate) fn open_pill(
    window: bc::bc_id,
    ui_view: *mut c_void,
    shell: Entity<Shell>,
    engine: Rc<Engine>,
    cx: &mut App,
) -> Option<AnyWindowHandle> {
    let query = Rc::new(RefCell::default());
    let host: Rc<dyn CapsuleHost> = Rc::new(PillHost {
        window,
        ui_view,
        shell: shell.downgrade(),
        engine,
        query: query.clone(),
    });
    let width = capsule::WHISPER_MAX;
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            point(px(0.), px(0.)),
            size(px(width + 2. * SHADOW), px(sizes::PILL + SHADOW)),
        ))),
        titlebar: Some(TitlebarOptions {
            title: None,
            appears_transparent: true,
            traffic_light_position: None,
        }),
        kind: WindowKind::PopUp,
        show: false,
        focus: false,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Transparent,
        ..Default::default()
    };
    let opened = cx.open_window(options, |window, cx| {
        cx.new(|cx| {
            let space = shell.read(cx).script_space_name(shell.read(cx).space());
            let tab = shell.read(cx).selected();
            let rest = rest_of(browser::woven2_settings::ui2_prefs(cx).address_pill);
            let capsule = cx.new(|cx| {
                let mut view = CapsuleView::new(
                    host,
                    space.unwrap_or_default().as_ref().into(),
                    PageState::default(),
                    cx,
                );
                view.set_probe(probe_of(tab), rest, cx);
                view
            });
            cx.observe_in(&capsule, window, |pill: &mut Pill, _, window, cx| {
                pill.place(window, cx)
            })
            .detach();
            Pill {
                capsule,
                ui_view,
                page_width: 0.,
                page: PageState::default(),
                zoom: HashMap::new(),
                matches: HashMap::new(),
                tab,
                surface: SurfaceStyle::default(),
                rest,
                placed: None,
                peek: None,
                query,
                hidden: false,
            }
        })
    });
    let pill = match opened {
        Ok(pill) => pill,
        Err(error) => {
            log!("browser: ui2 top pill couldn't open: {error}");
            return None;
        }
    };
    PILLS.with_borrow_mut(|all| {
        all.retain(|(id, _)| *id != window);
        all.push((window, pill));
    });
    log!("browser: ui2 top pill opened");
    Some(pill.into())
}

pub(super) fn feed(window: bc::bc_id, snapshot: &Snapshot, cx: &mut App) {
    if let Some(pill) = pill_of(window) {
        _ = pill.update(cx, |pill, window, cx| {
            pill.feed(snapshot, cx);
            pill.place(window, cx);
        });
    }
}

pub(crate) fn find(window: bc::bc_id, tab: u64, cx: &mut App) {
    let Some(pill) = pill_of(window) else {
        return;
    };
    log!("browser: ui2 find {tab}");
    _ = pill.update(cx, |pill, window, cx| {
        pill.capsule
            .update(cx, |capsule, cx| capsule.start_find(window, cx));
        unsafe { platform::host_show_find_bar(pill.ui_view, true) };
    });
}

pub(crate) fn find_next(window: bc::bc_id, tab: u64, forward: bool, cx: &mut App) {
    let query = pill_of(window)
        .and_then(|pill| pill.read(cx).ok())
        .map(|pill| pill.query.borrow().clone())
        .unwrap_or_default();
    match query.is_empty() {
        true => {
            unsafe { bc::bc_tab_find_open(tab, std::ptr::null_mut(), 0) };
            find(window, tab, cx);
        }
        false => find_in(tab, &query, forward),
    }
}

pub(crate) fn found(tab: u64, find: &Find, cx: &mut App) {
    match find.open {
        true => log!(
            "browser: find {tab} open {} of {} {}",
            find.selected,
            find.matches,
            find.text
        ),
        false => log!("browser: find {tab} closed"),
    }
    let pills: Vec<_> = PILLS.with_borrow(|all| all.iter().map(|(_, pill)| *pill).collect());
    for pill in pills {
        _ = pill.update(cx, |pill, _, cx| {
            match matches_of(find) {
                Some(matches) => pill.matches.insert(tab, matches),
                None => pill.matches.remove(&tab),
            };
            if pill.tab == tab {
                pill.refresh(cx);
            }
        });
    }
}

pub(super) fn peek(window: bc::bc_id, shown: Option<Peek>, host: Rc<dyn PeekHost>, cx: &mut App) {
    let Some(pill) = pill_of(window) else {
        return;
    };
    _ = pill.update(cx, |pill, window, cx| {
        pill.peek = shown.map(|shown| {
            let surface = Default::default();
            let view = cx.new(|cx| PeekView::new(host, shown.clone(), cx));
            view.update(cx, |view, cx| view.set_peek(shown, surface, cx));
            view
        });
        pill.placed = None;
        pill.place(window, cx);
        cx.notify();
    });
}

pub(super) fn top_bar_changed(tab: u64, probe: TopBarProbe, cx: &mut App) {
    if !keep_probe(tab, probe) {
        return;
    }
    let pills: Vec<_> = PILLS.with_borrow(|all| all.iter().map(|(_, pill)| *pill).collect());
    for pill in pills {
        _ = pill.update(cx, |pill, window, cx| {
            if pill.tab == tab {
                pill.probed(cx);
                pill.place(window, cx);
            }
        });
    }
}

fn zoomed(window: bc::bc_id, tab: u64, percent: u16, cx: &mut App) {
    if let Some(pill) = pill_of(window) {
        _ = pill.update(cx, |pill, _, cx| {
            pill.zoom.insert(tab, percent);
            pill.refresh(cx);
        });
    }
}

pub(super) fn set_hidden(window: bc::bc_id, hidden: bool, cx: &mut App) {
    if let Some(pill) = pill_of(window) {
        _ = pill.update(cx, |pill, window, cx| {
            if pill.hidden != hidden {
                pill.hidden = hidden;
                if hidden {
                    woven_ui::glass::clear(window);
                    #[cfg(target_os = "macos")]
                    unsafe {
                        platform::host_set_glass(ns_view(window), 0., 0., 0., 0., 0., 0., false);
                    }
                }
                cx.notify();
            }
        });
    }
}

pub(super) fn closed(window: bc::bc_id) {
    PILLS.with_borrow_mut(|all| all.retain(|(id, _)| *id != window));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pill_window_hugs_its_shape_so_the_page_keeps_its_clicks() {
        let whisper = frame(1200., Shape::Whisper { top: 10. }, "github.com", 0.);
        assert_eq!(
            whisper.width,
            capsule::whisper_width("github.com") + 2. * SHADOW
        );
        assert_eq!(whisper.x + whisper.width / 2., 600.);
        assert_eq!(whisper.height, 10. + capsule::WHISPER + SHADOW);
        let notch = frame(1200., Shape::Notch, "github.com", 0.);
        assert_eq!(notch.width, capsule::NOTCH_WIDTH + 2. * SHADOW);
        let open = frame(1200., Shape::Pill { top: 8. }, "github.com", 0.);
        assert_eq!(open.width, capsule::MAX_WIDTH + 2. * SHADOW);
        let controls = popover_height(Some(Popover::SiteControls), 0);
        let popped = frame(500., Shape::Pill { top: 8. }, "a.example", controls);
        assert!(popped.width >= POPOVER_WIDTH + 2. * SHADOW);
        assert_eq!(popped.height, 8. + sizes::PILL + controls + SHADOW);
        assert_eq!(popover_height(None, 3), 0.);
        let peeking = peek_frame(1200.);
        assert_eq!((peeking.x, peeking.width), (0., 1200.));
        assert_eq!(peeking.height, space::PEEK_INSET + sizes::PILL + SHADOW);
    }

    #[test]
    fn the_resting_pill_centres_on_the_page_header_it_was_told_about() {
        let header = probe(false, 52.);
        let shape = capsule::rest(header, RestPreference::Smart);
        let whisper = frame(1200., shape, "github.com", 0.);
        assert_eq!(whisper.y, 0.);
        let Shape::Whisper { top } = shape else {
            panic!("a free header rests as a whisper, not {shape:?}");
        };
        assert_eq!(top + capsule::WHISPER / 2., 26.);
        assert_eq!(whisper.height, top + capsule::WHISPER + SHADOW);
        let bare = capsule::rest(probe(false, 0.), RestPreference::Smart);
        assert_eq!(
            bare,
            Shape::Whisper {
                top: capsule::REST_TOP
            }
        );
        let busy = capsule::rest(probe(true, 52.), RestPreference::Smart);
        assert_eq!(
            frame(1200., busy, "github.com", 0.).width,
            capsule::NOTCH_WIDTH + 2. * SHADOW
        );
        let minimal = capsule::rest(header, rest_of(AddressPill::Minimal));
        assert_eq!(minimal, Shape::Notch);
        assert_eq!(probe(false, f64::NAN).header_height_px, 0.);
        assert_eq!(probe(false, -4.).header_height_px, 0.);
    }

    #[test]
    fn each_tab_keeps_its_own_top_bar_until_it_closes() {
        let (tab, other) = (90_001, 90_002);
        assert!(keep_probe(tab, probe(true, 48.)));
        assert!(!keep_probe(tab, probe(true, 48.)));
        assert!(keep_probe(other, probe(false, 40.)));
        assert!(probe_of(tab).top_center_occupied);
        assert_eq!(probe_of(other).header_height_px, 40.);
        forget_probe(tab);
        assert_eq!(probe_of(tab), TopBarProbe::default());
        assert_eq!(probe_of(other).header_height_px, 40.);
        forget_probe(other);
    }

    #[test]
    fn find_counts_and_zoom_steps_read_like_the_engine() {
        let open = Find {
            open: true,
            text: "fare".into(),
            matches: 4,
            selected: 2,
        };
        assert_eq!(matches_of(&open), Some(Matches { at: 2, of: 4 }));
        let closed = Find {
            open: false,
            ..open
        };
        assert_eq!(matches_of(&closed), None);
        let steps = [ZoomStep::Out, ZoomStep::In, ZoomStep::Reset].map(zoom_step);
        assert_eq!(steps, [-1, 1, 0]);
    }
}
