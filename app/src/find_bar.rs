use std::{cell::RefCell, collections::HashMap, ffi::CString, ffi::c_void, rc::Rc};

use browser::{
    elevation::Level,
    find_status, log,
    palette::{Float, Palette, STATE_HOVERED, STATE_PRESSED, Tone},
    shell::{self, keystroke_keys},
    text_input::{Colors, TextInput},
    tooltip::{self, Anchor, Tip},
};
use gpui::{
    AnyWindowHandle, App, Bounds, Context, Entity, Focusable, Global, KeyBinding, Pixels, Point,
    SharedString, Size, TitlebarOptions, Window, WindowBackgroundAppearance, WindowBounds,
    WindowHandle, WindowKind, WindowOptions, accesskit::Role, actions, canvas, div, point,
    prelude::*, px, rgb, rgba, size, svg,
};

use crate::{bc, platform};

actions!(find_bar, [FindNext, FindPrevious, SelectAll, Close]);

use browser::tokens::find_bar::HEIGHT;
use browser::tokens::find_bar::RADIUS;
use browser::tokens::find_bar::WIDTH;
const RIGHT: f32 = shell::CARD_INSET * 2.;
const TOP: f32 = shell::CARD_INSET * 2.;
use browser::tokens::find_bar::ARROW_OVERLAP;
use browser::tokens::find_bar::BUTTON;
use browser::tokens::find_bar::DIVIDER;
use browser::tokens::find_bar::DIVIDER_GAP;
use browser::tokens::find_bar::DIVIDER_HEIGHT;
use browser::tokens::find_bar::FIELD_GAP;
use browser::tokens::find_bar::GLYPH;
use browser::tokens::find_bar::GLYPH_COLOR;
use browser::tokens::find_bar::GLYPH_DISABLED;
use browser::tokens::find_bar::INSET;
use browser::tokens::find_bar::PLACEHOLDER;
use browser::tokens::find_bar::TEXT;
use browser::tokens::find_bar::TEXT_LINE;
use browser::tokens::text;

pub use browser::find_status::Find;

thread_local! {
    static FINDS: RefCell<HashMap<u64, Find>> = RefCell::new(HashMap::new());
}

type Place = Rc<dyn Fn(&App) -> Option<(Point<Pixels>, Size<Pixels>)>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Named {
    Previous,
    Next,
    Close,
}

impl Named {
    fn named(self) -> (&'static str, &'static str) {
        match self {
            Named::Previous => ("Previous", "shift-cmd-g"),
            Named::Next => ("Next", "cmd-g"),
            Named::Close => ("Close", "escape"),
        }
    }
}

pub struct FindBar {
    browser: bc::bc_id,
    ui_view: *mut c_void,
    place: Place,
    frames: Rc<RefCell<HashMap<Named, Bounds<Pixels>>>>,
    tipped: Option<Named>,
    input: Entity<TextInput>,
    tab: u64,
    searched: String,
}

#[derive(Default)]
struct FindBars(HashMap<bc::bc_id, WindowHandle<FindBar>>);

impl Global for FindBars {}

pub fn open(
    browser: bc::bc_id,
    ui_view: *mut c_void,
    corner: impl Fn(&App, f32, f32, f32) -> Option<(Point<Pixels>, Size<Pixels>)> + 'static,
    cx: &mut App,
) -> Option<AnyWindowHandle> {
    let place: Place = Rc::new(move |cx| corner(cx, RIGHT, TOP, WIDTH));
    if !cx.has_global::<FindBars>() {
        let key = |key, action| crate::shell::view_binding(key, action, "FindBar", cx);
        let mac_keys = [
            key("cmd-g", Box::new(FindNext)),
            key("shift-cmd-g", Box::new(FindPrevious)),
            key("cmd-f", Box::new(SelectAll)),
        ];
        cx.bind_keys(mac_keys);
        cx.bind_keys([
            KeyBinding::new("enter", FindNext, Some("FindBar")),
            KeyBinding::new("shift-enter", FindPrevious, Some("FindBar")),
            KeyBinding::new("escape", Close, Some("FindBar")),
        ]);
        cx.set_global(FindBars::default());
    }
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            point(px(0.), px(0.)),
            Level::Popover
                .panel_margin()
                .around(size(px(WIDTH), px(HEIGHT))),
        ))),
        titlebar: Some(TitlebarOptions {
            title: None,
            appears_transparent: true,
            traffic_light_position: None,
        }),
        kind: WindowKind::Floating,
        show: false,
        focus: false,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Transparent,
        ..Default::default()
    };
    let window = cx.open_window(options, |window, cx| {
        let input = cx.new(|cx| {
            TextInput::new("Find in page", cx).follows(|_| Colors::placeholder(rgba(PLACEHOLDER)))
        });
        window.focus(&input.focus_handle(cx), cx);
        cx.new(|cx| {
            cx.observe(&input, |bar: &mut FindBar, _, cx| bar.edited(cx))
                .detach();
            FindBar {
                browser,
                ui_view,
                place,
                frames: Rc::default(),
                tipped: None,
                input,
                tab: 0,
                searched: String::new(),
            }
        })
    });
    match window {
        Ok(window) => {
            if let Ok(view) = window.update(cx, |_, window, _| crate::ns_view(window)) {
                let (right, top) = (f64::from(RIGHT), f64::from(TOP));
                unsafe { platform::host_add_find_bar(ui_view, view, right, top) };
                crate::window_opening::make_room(view, Level::Popover);
                cx.global_mut::<FindBars>().0.insert(browser, window);
            }
            Some(window.into())
        }
        Err(error) => {
            log!("couldn't open the find bar: {error}");
            None
        }
    }
}

pub fn window_closed(browser: bc::bc_id, cx: &mut App) {
    if cx.has_global::<FindBars>() {
        cx.global_mut::<FindBars>().0.remove(&browser);
    }
}

pub fn typing(browser: bc::bc_id, cx: &mut App) -> bool {
    let Some(window) = window(browser, cx) else {
        return false;
    };
    window
        .update(cx, |bar, window, cx| {
            let open = FINDS.with_borrow(|finds| finds.get(&bar.tab).is_some_and(|find| find.open));
            open && browser::text_input::window_has_keyboard(window)
                && browser::text_input::typing_in(window, cx)
        })
        .unwrap_or(false)
}

fn window(browser: bc::bc_id, cx: &App) -> Option<WindowHandle<FindBar>> {
    cx.try_global::<FindBars>()
        .and_then(|bars| bars.0.get(&browser).copied())
}

pub fn show(browser: bc::bc_id, tab: u64, cx: &mut App) {
    let Some(window) = window(browser, cx).filter(|_| tab != 0) else {
        return;
    };
    let text = open_find(tab);
    FINDS.with_borrow_mut(|finds| {
        let find = finds.entry(tab).or_default();
        find.open = true;
        find.text = text.clone();
    });
    let ui_view = window.update(cx, |bar, window, cx| {
        bar.tab = tab;
        bar.searched = text.clone();
        bar.input
            .update(cx, |input, cx| input.reset(text.into(), window, cx));
        bar.ui_view
    });
    let Ok(ui_view) = ui_view else {
        return;
    };
    #[cfg(target_os = "windows")]
    {
        unsafe { platform::host_hold_keys() };
        unsafe { platform::host_show_find_bar(ui_view, false) };
        let shown = window.update(cx, |_, window, _| {
            window.on_next_frame(move |_, cx| {
                cx.spawn(async move |_| unsafe { platform::host_show_find_bar(ui_view, true) })
                    .detach();
            });
        });
        if shown.is_ok() {
            return;
        }
    }
    unsafe { platform::host_show_find_bar(ui_view, true) };
}

pub fn find_next(browser: bc::bc_id, tab: u64, forward: bool, cx: &mut App) {
    let open = FINDS.with_borrow(|finds| finds.get(&tab).is_some_and(|find| find.open));
    if !open {
        show(browser, tab, cx);
    }
    if let Some(bar) = window(browser, cx).and_then(|window| window.read(cx).ok()) {
        let text = bar.input.read(cx).text();
        if !text.is_empty() {
            find(tab, text, forward);
        }
    }
}

pub fn tab_shown(browser: bc::bc_id, tab: u64, cx: &mut App) {
    let Some(window) = window(browser, cx) else {
        return;
    };
    let find = FINDS.with_borrow(|finds| finds.get(&tab).filter(|find| find.open).cloned());
    let changed = window
        .update(cx, |bar, window, cx| {
            if bar.tab == tab {
                return None;
            }
            bar.tab = tab;
            bar.end_tip(cx);
            if let Some(find) = &find {
                bar.searched = find.text.clone();
                bar.input.update(cx, |input, cx| {
                    input.reset(find.text.clone().into(), window, cx)
                });
            }
            cx.notify();
            Some(bar.ui_view)
        })
        .ok()
        .flatten();
    if let Some(ui_view) = changed {
        match find {
            Some(_) => unsafe { platform::host_show_find_bar(ui_view, false) },
            None => unsafe { platform::host_hide_find_bar(ui_view) },
        }
    }
}

pub fn changed(tab: u64, find: Find, cx: &mut App) {
    if find.open {
        log!(
            "browser: find {tab} open {} of {} {}",
            find.selected,
            find.matches,
            find.text
        );
    } else {
        log!("browser: find {tab} closed");
    }
    let open = find.open;
    FINDS.with_borrow_mut(|finds| finds.insert(tab, find));
    let windows: Vec<_> = match cx.try_global::<FindBars>() {
        Some(bars) => bars.0.values().copied().collect(),
        None => Vec::new(),
    };
    for window in windows {
        let shown = window
            .update(cx, |bar, _, cx| {
                cx.notify();
                if bar.tab == tab && !open {
                    bar.end_tip(cx);
                }
                (bar.tab == tab).then_some(bar.ui_view)
            })
            .ok()
            .flatten();
        if let Some(ui_view) = shown
            && !open
        {
            unsafe { platform::host_hide_find_bar(ui_view) };
        }
    }
}

pub fn forget(tab: u64) {
    FINDS.with_borrow_mut(|finds| finds.remove(&tab));
}

fn open_find(tab: u64) -> String {
    let mut text = vec![0u8; 256];
    let length = unsafe { bc::bc_tab_find_open(tab, text.as_mut_ptr().cast(), text.len()) };
    if length >= text.len() {
        text.resize(length + 1, 0);
        unsafe { bc::bc_tab_find_open(tab, text.as_mut_ptr().cast(), text.len()) };
    }
    text.truncate(length);
    String::from_utf8_lossy(&text).into_owned()
}

fn find(tab: u64, text: &str, forward: bool) {
    if let Ok(text) = CString::new(text) {
        unsafe { bc::bc_tab_find(tab, text.as_ptr(), forward) };
    }
}

impl FindBar {
    fn edited(&mut self, cx: &mut Context<Self>) {
        let Some(text) = self.input.read(cx).committed_change(&self.searched) else {
            return;
        };
        self.searched = text.to_string();
        find(self.tab, &self.searched, true);
    }

    fn find_next(&mut self, forward: bool, cx: &mut Context<Self>) {
        let text = self.input.read(cx).text();
        if !text.is_empty() {
            find(self.tab, text, forward);
        }
    }

    fn select_all(&mut self, _: &SelectAll, window: &mut Window, cx: &mut Context<Self>) {
        let text: SharedString = self.input.read(cx).text().to_string().into();
        self.input
            .update(cx, |input, cx| input.reset(text, window, cx));
    }

    fn escape(&mut self, _: &Close, window: &mut Window, cx: &mut Context<Self>) {
        if browser::dismissal::Close::escape_from([&self.input.clone()], cx).is_some() {
            self.close(&Close, window, cx);
        }
    }

    fn find_key(&mut self, forward: bool, cx: &mut Context<Self>) {
        if browser::dismissal::submits([&self.input.clone()], cx) {
            self.find_next(forward, cx);
        }
    }

    fn close(&mut self, _: &Close, _: &mut Window, cx: &mut Context<Self>) {
        self.end_tip(cx);
        unsafe { bc::bc_tab_find_close(self.tab) };
        FINDS.with_borrow_mut(|finds| {
            if let Some(find) = finds.get_mut(&self.tab) {
                find.open = false;
            }
        });
        #[cfg(target_os = "linux")]
        crate::panels::close_find_bar(self.ui_view);
        #[cfg(not(target_os = "linux"))]
        unsafe {
            platform::host_hide_find_bar(self.ui_view)
        };
        crate::browser_windows::update_window_in(self.browser, cx, |shell, cx| {
            shell.find_closed(cx)
        });
    }

    fn found(&self) -> Option<(i32, i32)> {
        FINDS.with_borrow(|finds| finds.get(&self.tab).and_then(Find::found))
    }

    fn hover(&mut self, button: Named, hovered: bool, cx: &mut Context<Self>) {
        let frame = self
            .frames
            .borrow()
            .get(&button)
            .copied()
            .filter(|_| hovered);
        match (frame, (self.place)(cx)) {
            (Some(frame), Some((origin, window))) => {
                let (name, keystroke) = button.named();
                let keys = keystroke_keys(keystroke)
                    .into_iter()
                    .map(Into::into)
                    .collect();
                let margin = Level::Popover.panel_margin();
                let in_bar = frame.origin - point(px(margin.sides), px(margin.above));
                let anchor = Anchor::under(Bounds::new(origin + in_bar, frame.size), window);
                self.tipped = Some(button);
                tooltip::hover(
                    self.browser,
                    Tip {
                        text: name.into(),
                        keys,
                        detail: SharedString::default(),
                    },
                    anchor,
                    cx,
                );
            }
            _ if self.tipped == Some(button) => self.end_tip(cx),
            _ => {}
        }
    }

    fn end_tip(&mut self, cx: &mut App) {
        if self.tipped.take().is_some() {
            tooltip::dismiss(cx);
        }
    }

    fn named(
        &self,
        button: gpui::Stateful<gpui::Div>,
        named: Named,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let frames = self.frames.clone();
        button
            .relative()
            .on_hover(cx.listener(move |bar, hovered: &bool, _, cx| bar.hover(named, *hovered, cx)))
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(|bar, _, _, cx| bar.end_tip(cx)),
            )
            .child(
                canvas(
                    move |bounds, _, _| {
                        frames.borrow_mut().insert(named, bounds);
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
    }

    fn button(
        id: &'static str,
        icon: &'static str,
        name: &'static str,
        enabled: bool,
        a11y: bool,
    ) -> gpui::Stateful<gpui::Div> {
        div()
            .id(id)
            .when(a11y, |button| {
                button
                    .role(Role::Button)
                    .aria_label(name)
                    .a11y_synthetic_children(move |builder| {
                        if !enabled {
                            builder.parent_node().set_disabled();
                        }
                    })
            })
            .flex_none()
            .size(px(BUTTON))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(RADIUS))
            .when(enabled, |button| {
                button
                    .hover(|style| style.bg(Palette::on_dark(STATE_HOVERED)))
                    .active(|style| style.bg(Palette::on_dark(STATE_PRESSED)))
            })
            .child(
                svg()
                    .path(icon)
                    .size(px(GLYPH))
                    .text_color(rgba(if enabled { GLYPH_COLOR } else { GLYPH_DISABLED })),
            )
    }
}

impl Render for FindBar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        browser::text_input::drawing(window);
        let a11y = window.is_a11y_active();
        let found = self.found();
        let status = find_status::count(found);
        log!(
            "browser: find bar drew \"{}\" {status}",
            self.input.read(cx).text()
        );
        let enabled = found.is_some_and(|(_, matches)| matches != 0);
        let not_found = found.is_some() && !enabled;
        let previous = Named::Previous.named().0;
        let previous = Self::button("previous", "icons/chevron-up.svg", previous, enabled, a11y);
        let previous = self
            .named(previous, Named::Previous, cx)
            .when(enabled, |button| {
                button.on_click(cx.listener(|bar, _, _, cx| bar.find_next(false, cx)))
            });
        let next = Named::Next.named().0;
        let next = Self::button("next", "icons/chevron-down.svg", next, enabled, a11y);
        let next = self
            .named(next, Named::Next, cx)
            .ml(px(-ARROW_OVERLAP))
            .when(enabled, |button| {
                button.on_click(cx.listener(|bar, _, _, cx| bar.find_next(true, cx)))
            });
        let status = find_status::status(found, a11y);
        let divider = div()
            .flex_none()
            .w(px(DIVIDER_GAP))
            .h(px(DIVIDER_HEIGHT))
            .flex()
            .justify_center()
            .child(div().w(px(1.)).h_full().bg(rgba(DIVIDER)));
        let close = Self::button("close", "icons/x.svg", Named::Close.named().0, true, a11y);
        let close = self
            .named(close, Named::Close, cx)
            .on_click(cx.listener(|bar, _, window, cx| bar.close(&Close, window, cx)));
        let search = div()
            .flex_none()
            .size(px(BUTTON))
            .flex()
            .items_center()
            .justify_center()
            .child(
                svg()
                    .path("icons/search.svg")
                    .size(px(GLYPH))
                    .text_color(rgba(GLYPH_COLOR)),
            );
        div()
            .key_context(shell::KEY_CONTEXT)
            .size_full()
            .font_family(browser::face::UI)
            .child(
                Level::Popover.in_window(
                    div()
                        .key_context("FindBar")
                        .capture_key_down(cx.listener(|bar, _, _, cx| bar.end_tip(cx)))
                        .on_action(cx.listener(|bar, _: &FindNext, _, cx| bar.find_key(true, cx)))
                        .on_action(
                            cx.listener(|bar, _: &FindPrevious, _, cx| bar.find_key(false, cx)),
                        )
                        .on_action(cx.listener(Self::select_all))
                        .on_action(cx.listener(Self::escape))
                        .size_full()
                        .relative()
                        .flex()
                        .items_center()
                        .px(px(INSET))
                        .rounded(px(RADIUS))
                        .bg(Float::FindBar.fill(Tone::Dark))
                        .text_color(rgb(TEXT))
                        .text_size(px(text::BODY))
                        .line_height(px(TEXT_LINE))
                        .child(search)
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .ml(px(FIELD_GAP))
                                .overflow_hidden()
                                .child(self.input.clone()),
                        )
                        .child(status)
                        .when(!not_found, |bar| bar.child(previous).child(next))
                        .child(divider)
                        .child(close)
                        .child(
                            div()
                                .absolute()
                                .size_full()
                                .rounded(px(RADIUS))
                                .border(px(0.5))
                                .border_color(Level::Popover.rim()),
                        ),
                ),
            )
    }
}
