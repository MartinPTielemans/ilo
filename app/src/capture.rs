use std::{rc::Rc, sync::Arc, time::Duration};

use gpui::{
    AnyElement, App, Bounds, ContentMask, Context, Corners, CursorStyle, Div, FocusHandle,
    FontWeight, Global, KeyBinding, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    Pixels, Point, Radians, RenderImage, SharedString, Stateful, TitlebarOptions, Transformation,
    Window, WindowBackgroundAppearance, WindowBounds, WindowHandle, WindowKind, WindowOptions,
    actions, canvas, div, point, prelude::*, px, rgba, size, svg,
};
use image::{Frame, RgbaImage};

use crate::dismissal::{By, Close, Why};
use crate::elevation::Level;
use crate::menu::Look;
use crate::toast;

actions!(capture, [Leave, Undo, Done, Up, Down, Left, Right]);

mod boards;
pub use boards::{Board, BoardAnswer, board_answered, boards_listed};

pub mod markup;

use markup::{Mark, Tool};

pub mod portrait;

use crate::tokens::capture::DIM;
use crate::tokens::capture::GLYPH;
use crate::tokens::capture::MARGIN;
use crate::tokens::capture::MENU_LEFT;
use crate::tokens::capture::PILL_BOTTOM;
use crate::tokens::capture::PILL_HEIGHT;
use crate::tokens::capture::PILL_RADIUS;
use crate::tokens::capture::PILL_TEXT_SIZE;
use crate::tokens::capture::PILL_WIDTH;
use crate::tokens::capture::RING;
use crate::tokens::capture::RING_RADIUS;
use crate::tokens::capture::markup::{BUTTON, COLOURS as MARK_COLOURS, DOT, GAP as BAR_GAP};
use crate::tokens::menu::MIN_WIDTH as MENU_WIDTH;
use crate::tokens::menu::{CHEVRON, GAP, LINE, PADDING, RADIUS, ROW, ROW_RADIUS, ROW_X, TEXT};
pub const DRAG: f32 = 4.;
const TOAST_TIME: Duration = Duration::from_secs(5);
const PROGRESS_TIME: Duration = Duration::from_secs(60);
const COPIED: &str = "Screenshot Copied to Clipboard";
const SAVED: &str = "Saved to Library";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    SendTo,
    SaveToLibrary,
    Copy,
    Save,
    Messages,
    Edit,
    Retake,
    AddToBoard,
    Board(usize),
    NewBoard,
}

const ROWS: &[Option<Action>] = if cfg!(target_os = "macos") {
    &[
        Some(Action::SaveToLibrary),
        Some(Action::Copy),
        Some(Action::Save),
        Some(Action::Messages),
        Some(Action::Edit),
        None,
        Some(Action::Retake),
        Some(Action::AddToBoard),
        Some(Action::NewBoard),
    ]
} else {
    &[
        Some(Action::SaveToLibrary),
        Some(Action::Copy),
        Some(Action::Save),
        Some(Action::Edit),
        None,
        Some(Action::Retake),
        Some(Action::AddToBoard),
        Some(Action::NewBoard),
    ]
};

const SHARES: bool = !cfg!(target_os = "linux");

impl Action {
    fn label(self) -> &'static str {
        match self {
            Action::SendTo => "Send To…",
            Action::SaveToLibrary => "Save to Library",
            Action::Copy => "Copy",
            Action::Save => "Save…",
            Action::Messages => "Send via iMessage…",
            Action::Edit => "Edit",
            Action::Retake => "Retake",
            Action::AddToBoard => "Add to Board",
            Action::Board(_) => "",
            Action::NewBoard => "New Board",
        }
    }

    fn glyph(self) -> &'static str {
        match self {
            Action::SendTo | Action::Copy => "icons/copy.svg",
            Action::SaveToLibrary => "icons/library.svg",
            Action::Save => "icons/download.svg",
            Action::Messages => "icons/message-circle.svg",
            Action::Edit => "icons/pencil.svg",
            Action::Retake => "icons/rotate-ccw.svg",
            Action::AddToBoard => "icons/plus.svg",
            Action::Board(_) | Action::NewBoard => "icons/presentation.svg",
        }
    }

    fn name(self) -> &'static str {
        match self {
            Action::SendTo => "send-to",
            Action::SaveToLibrary => "save-to-library",
            Action::Copy => "copy",
            Action::Save => "save",
            Action::Messages => "messages",
            Action::Edit => "edit",
            Action::Retake => "retake",
            Action::AddToBoard => "add-to-board",
            Action::Board(_) => "board",
            Action::NewBoard => "new-board",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Share {
    Menu(Bounds<Pixels>),
    Toast(Point<Pixels>),
    Messages,
}

pub trait Host {
    fn show(&self, frame: Bounds<Pixels>);
    fn hide(&self);
    fn camera(&self, camera: bool);
    fn element_at(&self, tab: u64, at: Point<Pixels>);
    fn capture(&self, tab: u64, request: u64, full_page: bool, rect: Option<Bounds<Pixels>>);
    fn end(&self, tab: u64);
    fn copy(&self, png: &[u8]);
    fn save(&self, png: &[u8]);
    fn save_to_library(&self, png: &[u8]);
    fn share(&self, png: &[u8], share: Share);
    fn desktop_picture(&self) -> Option<Vec<u8>>;
    fn read_boards(&self, tab: u64);
    fn new_board(&self, tab: u64, id: &str, png: &[u8]);
    fn add_to_board(&self, tab: u64, board: &Board, png: &[u8]) -> bool;
    fn open_board(&self, id: &str);
}

struct Snapshot {
    colour: Arc<RenderImage>,
    grey: Arc<RenderImage>,
}

struct Session {
    tab: u64,
    frame: Bounds<Pixels>,
    radius: f32,
    snapshot_request: u64,
    snapshot: Option<Snapshot>,
    hover: Option<Bounds<Pixels>>,
    press: Option<Point<Pixels>>,
    drag: Option<Bounds<Pixels>>,
    chosen: Option<Bounds<Pixels>>,
    lit: Option<Action>,
    pending: Option<(u64, Action)>,
    library: bool,
    boards: Vec<Board>,
    boards_width: f32,
    submenu: bool,
    pointer: Option<Point<Pixels>>,
    moves: u64,
    look: Look,
    drawn: Option<(&'static str, bool)>,
    marks: Vec<Mark>,
    editing: Option<Editing>,
}

struct Editing {
    tool: Tool,
    colour: u32,
    before: Vec<Mark>,
    drawing: Option<Mark>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Part {
    Tool(Tool),
    Colour(u32),
    Undo,
    Done,
}

impl Part {
    fn all() -> impl Iterator<Item = Part> {
        (Tool::ALL.into_iter().map(Part::Tool))
            .chain(MARK_COLOURS.into_iter().map(Part::Colour))
            .chain([Part::Undo, Part::Done])
    }

    fn name(self) -> SharedString {
        match self {
            Part::Tool(tool) => tool.name().into(),
            Part::Colour(colour) => format!("{colour:06x}").into(),
            Part::Undo => "undo".into(),
            Part::Done => "done".into(),
        }
    }
}

fn bar_size() -> (f32, f32) {
    let parts = Part::all().count() as f32;
    let width = PADDING + parts * BUTTON + (parts - 1.) * BAR_GAP + PADDING;
    (width, PADDING + BUTTON + PADDING)
}

fn inside(at: Point<Pixels>, chosen: Bounds<Pixels>) -> (f32, f32) {
    (
        f32::from(at.x.clamp(chosen.left(), chosen.right())),
        f32::from(at.y.clamp(chosen.top(), chosen.bottom())),
    )
}

impl Session {
    fn page(&self) -> Bounds<Pixels> {
        Bounds::new(point(px(0.), px(0.)), self.frame.size)
    }

    fn lit(&self) -> Option<Bounds<Pixels>> {
        self.chosen.or(self.drag).or(self.hover)
    }

    fn menu_origin(&self, chosen: Bounds<Pixels>) -> Point<Pixels> {
        let page = self.page();
        let x = f32::from(chosen.left()) - RING + MENU_LEFT;
        let y = f32::from(chosen.top()) - RING;
        let right = f32::from(page.size.width) - MENU_WIDTH - MARGIN;
        let bottom = f32::from(page.size.height) - self.menu_height() - MARGIN;
        point(px(x.min(right).max(MARGIN)), px(y.min(bottom).max(MARGIN)))
    }

    fn bar_origin(&self, chosen: Bounds<Pixels>) -> Point<Pixels> {
        let page = self.page();
        let (width, height) = bar_size();
        let (page_width, page_height) = (f32::from(page.size.width), f32::from(page.size.height));
        let x = f32::from(chosen.left()) - RING;
        let under = f32::from(chosen.bottom()) + RING + MARGIN;
        let over = f32::from(chosen.top()) - RING - MARGIN - height;
        let y = if under + height <= page_height - MARGIN || over < MARGIN {
            under
        } else {
            over
        };
        let right = page_width - width - MARGIN;
        let bottom = page_height - height - MARGIN;
        point(px(x.min(right).max(MARGIN)), px(y.min(bottom).max(MARGIN)))
    }

    fn rows(&self) -> impl Iterator<Item = Option<Action>> + use<> {
        let (library, boards) = (self.library, !self.boards.is_empty());
        ROWS.iter().copied().filter(move |row| match row {
            Some(Action::SaveToLibrary | Action::NewBoard) => library,
            Some(Action::AddToBoard) => library && boards,
            _ => true,
        })
    }

    fn menu_height(&self) -> f32 {
        let rows = self
            .rows()
            .map(|row| if row.is_some() { ROW } else { LINE })
            .sum::<f32>();
        PADDING + ROW + LINE + rows + PADDING
    }
}

pub struct Capture {
    host: Rc<dyn Host>,
    focus: FocusHandle,
    session: Option<Session>,
    full_page: Option<(u64, u64)>,
    portrait: Option<Portrait>,
    requests: u64,
    boarding: std::collections::VecDeque<boards::Boarding>,
}

struct Portrait {
    tab: u64,
    request: u64,
    ground: Arc<portrait::Ground>,
    background: portrait::Background,
    width: f32,
    radius: f32,
}

struct CaptureWindow(WindowHandle<Capture>);

impl Global for CaptureWindow {}

pub fn open(host: Rc<dyn Host>, cx: &mut App) -> Option<WindowHandle<Capture>> {
    cx.bind_keys([
        KeyBinding::new("escape", Leave, Some("Capture")),
        KeyBinding::new("enter", Done, Some("Capture")),
        KeyBinding::new("up", Up, Some("Capture")),
        KeyBinding::new("down", Down, Some("Capture")),
        KeyBinding::new("left", Left, Some("Capture")),
        KeyBinding::new("right", Right, Some("Capture")),
        crate::shell::view_binding("cmd-z", Box::new(Undo), "Capture", cx),
    ]);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            point(px(0.), px(0.)),
            size(px(800.), px(600.)),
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
    let window = cx.open_window(options, |_, cx| {
        cx.new(|cx| Capture {
            host,
            focus: cx.focus_handle(),
            session: None,
            full_page: None,
            portrait: None,
            requests: 0,
            boarding: Default::default(),
        })
    });
    match window {
        Ok(window) => {
            cx.set_global(CaptureWindow(window));
            Some(window)
        }
        Err(error) => {
            log!("couldn't open Capture's window: {error}");
            None
        }
    }
}

fn update(cx: &mut App, change: impl FnOnce(&mut Capture, &mut Window, &mut Context<Capture>)) {
    if let Some(window) = cx.try_global::<CaptureWindow>().map(|capture| capture.0) {
        window.update(cx, change).ok();
    }
}

pub fn start(
    tab: u64,
    frame: Bounds<Pixels>,
    radius: f32,
    library: bool,
    look: Look,
    press: Option<Point<Pixels>>,
    cx: &mut App,
) {
    cx.defer(move |cx| start_now(tab, frame, radius, library, look, press, cx));
}

fn start_now(
    tab: u64,
    frame: Bounds<Pixels>,
    radius: f32,
    library: bool,
    look: Look,
    press: Option<Point<Pixels>>,
    cx: &mut App,
) {
    crate::lazy_window::ready::<Capture>(cx);
    update(cx, |capture, window, cx| {
        if capture.session.is_some() {
            if press.is_none() {
                capture.leave(Close::new(Why::Toggled, By::Keyboard), window, cx);
            }
            return;
        }
        let request = capture.request();
        capture.session = Some(Session {
            tab,
            frame,
            radius,
            snapshot_request: request,
            snapshot: None,
            hover: None,
            press,
            drag: None,
            chosen: None,
            lit: None,
            pending: None,
            library,
            boards: Vec::new(),
            boards_width: 0.,
            submenu: false,
            pointer: None,
            moves: 0,
            look,
            drawn: None,
            marks: Vec::new(),
            editing: None,
        });
        log!("browser: capture started");
        capture.host.capture(tab, request, false, None);
        if library {
            capture.host.read_boards(tab);
        }
    });
}

pub fn page_dragged(tab: u64, at: Point<Pixels>, cx: &mut App) {
    update(cx, |capture, _, cx| {
        if capture
            .session
            .as_ref()
            .is_some_and(|session| session.tab == tab)
        {
            capture.moved(at, cx);
        }
    });
}

pub fn page_released(tab: u64, cx: &mut App) {
    update(cx, |capture, _, cx| {
        if capture
            .session
            .as_ref()
            .is_some_and(|session| session.tab == tab)
        {
            capture.released(cx);
        }
    });
}

pub fn set_look(tab: u64, look: Look, cx: &mut App) {
    cx.defer(move |cx| {
        update(cx, |capture, _, cx| {
            let Some(session) = capture
                .session
                .as_mut()
                .filter(|session| session.tab == tab)
            else {
                return;
            };
            if session.look != look {
                session.look = look;
                cx.notify();
            }
        });
    });
}

pub fn full_page(tab: u64, cx: &mut App) {
    cx.defer(move |cx| {
        update(cx, |capture, _, _| {
            if capture.full_page.is_some() {
                return;
            }
            let request = capture.request();
            capture.full_page = Some((tab, request));
            capture.host.capture(tab, request, true, None);
        });
    });
    toast::show("Capture in Progress", None, PROGRESS_TIME, cx);
}

pub fn portrait(
    tab: u64,
    frame: Bounds<Pixels>,
    radius: f32,
    background: portrait::Background,
    cx: &mut App,
) {
    cx.defer(move |cx| {
        update(cx, |capture, _, _| {
            if capture.portrait.is_some() {
                return;
            }
            let desktop = match background {
                portrait::Background::Desktop => capture.host.desktop_picture(),
                _ => None,
            };
            let ground = portrait::Ground::of(background, desktop.as_deref());
            let request = capture.request();
            capture.portrait = Some(Portrait {
                tab,
                request,
                ground: Arc::new(ground),
                background,
                width: f32::from(frame.size.width),
                radius,
            });
            capture.host.capture(tab, request, false, None);
        });
    });
}

pub fn captured(tab: u64, request: u64, png: Option<Vec<u8>>, cx: &mut App) {
    update(cx, |capture, window, cx| {
        capture.captured(tab, request, png, window, cx)
    });
}

pub fn element_box(tab: u64, at: Point<Pixels>, box_: Option<Bounds<Pixels>>, cx: &mut App) {
    update(cx, |capture, _, cx| {
        let Some(session) = capture
            .session
            .as_mut()
            .filter(|session| session.tab == tab)
        else {
            return;
        };
        if session.chosen.is_some() || session.press.is_some() {
            return;
        }
        let page = session.page();
        let hover = box_
            .map(|box_| box_.intersect(&page))
            .filter(|box_| !box_.is_empty());
        if hover != session.hover {
            session.hover = hover;
            if let Some(box_) = hover {
                let (x, y) = (f32::from(at.x), f32::from(at.y));
                log!("browser: capture element at {x} {y}: {}", describe(box_));
            }
            cx.notify();
        }
    });
}

pub fn dismissed(cx: &mut App) {
    let close = Close::left(cx.active_window().is_none());
    update(cx, |capture, window, cx| capture.leave(close, window, cx));
}

pub fn tab_closed(tab: u64, cx: &mut App) {
    update(cx, |capture, window, cx| {
        if capture.full_page.is_some_and(|(full, _)| full == tab) {
            capture.full_page = None;
        }
        if capture
            .session
            .as_ref()
            .is_some_and(|session| session.tab == tab)
        {
            capture.leave(Close::new(Why::FocusLeft, By::Code), window, cx);
        }
    });
}

fn describe(rect: Bounds<Pixels>) -> String {
    let Bounds { origin, size } = rect;
    let (x, y) = (f32::from(origin.x), f32::from(origin.y));
    format!(
        "{x} {y} {} {}",
        f32::from(size.width),
        f32::from(size.height)
    )
}

fn snapshot(png: &[u8]) -> Option<Snapshot> {
    let decoded = image::load_from_memory_with_format(png, image::ImageFormat::Png).ok()?;
    let decoded = decoded.into_rgba8();
    let (width, height) = decoded.dimensions();
    let mut colour = decoded.into_raw();
    let mut grey = colour.clone();
    for (colour, grey) in colour.chunks_exact_mut(4).zip(grey.chunks_exact_mut(4)) {
        let [r, g, b] = [colour[0], colour[1], colour[2]].map(f32::from);
        let level = ((0.299 * r + 0.587 * g + 0.114 * b) * DIM).round() as u8;
        grey.copy_from_slice(&[level, level, level, 255]);
        colour.swap(0, 2);
    }
    let image = |data| {
        let image = RgbaImage::from_raw(width, height, data)?;
        Some(Arc::new(RenderImage::new(vec![Frame::new(image)])))
    };
    Some(Snapshot {
        colour: image(colour)?,
        grey: image(grey)?,
    })
}

const GAVE_UP: Close = Close::new(Why::FocusLeft, By::Code);

impl Capture {
    fn request(&mut self) -> u64 {
        self.requests += 1;
        self.requests
    }

    fn captured(
        &mut self,
        tab: u64,
        request: u64,
        png: Option<Vec<u8>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.full_page == Some((tab, request)) {
            self.full_page = None;
            if self
                .session
                .as_ref()
                .is_none_or(|session| session.tab != tab)
            {
                self.host.end(tab);
            }
            return self.done(Action::Copy, png, cx);
        }
        if let Some(asked) = self
            .portrait
            .take_if(|asked| (asked.tab, asked.request) == (tab, request))
        {
            if self
                .session
                .as_ref()
                .is_none_or(|session| session.tab != tab)
            {
                self.host.end(tab);
            }
            let Some(png) = png else {
                return self.done(Action::Copy, None, cx);
            };
            let composed = cx.background_spawn(async move {
                portrait::portrait_png(&png, &asked.ground, asked.width, asked.radius)
                    .map(|(png, size)| (png, size, asked.background))
            });
            cx.spawn_in(window, async move |capture, cx| {
                let composed = composed.await;
                capture
                    .update_in(cx, |capture, _, cx| {
                        if let Some((_, (width, height), background)) = &composed {
                            log!("browser: portrait {} {width}x{height}", background.name());
                        }
                        capture.done(Action::Copy, composed.map(|(png, ..)| png), cx)
                    })
                    .ok();
            })
            .detach();
            return;
        }
        let Some(session) = self.session.as_mut().filter(|session| session.tab == tab) else {
            return;
        };
        if session.snapshot_request == request {
            let Some(png) = png else {
                return self.left(GAVE_UP, Some("no picture of the page"), window, cx);
            };
            let decoded = cx.background_spawn(async move { snapshot(&png) });
            cx.spawn_in(window, async move |capture, cx| {
                let decoded = decoded.await;
                capture
                    .update_in(cx, |capture, window, cx| {
                        capture.show(request, decoded, window, cx)
                    })
                    .ok();
            })
            .detach();
        } else if let Some((_, action)) = session.pending.filter(|&(at, _)| at == request) {
            session.pending = None;
            let frame = session.frame;
            let field = session.chosen.map(|chosen| {
                let origin = session.menu_origin(chosen);
                Bounds::new(
                    frame.origin + origin + point(px(PADDING), px(PADDING)),
                    size(px(MENU_WIDTH - 2. * PADDING), px(ROW)),
                )
            });
            let (chosen, marks) = (session.chosen, std::mem::take(&mut session.marks));
            let board = match action {
                Action::Board(at) => session.boards.get(at).cloned(),
                _ => None,
            };
            let close = Close::new(Why::Chosen, By::Pointer);
            self.left(close, Some(action.name()), window, cx);
            match (png, chosen) {
                (Some(png), Some(chosen)) if !marks.is_empty() => {
                    log!("browser: capture marked {}", marks.len());
                    let marked = cx.background_spawn(async move {
                        let marked = markup::draw(&png, &marks, chosen);
                        marked.or(Some(png))
                    });
                    cx.spawn(async move |capture, cx| {
                        let png = marked.await;
                        capture
                            .update(cx, |capture, cx| {
                                capture.deliver(action, field, (tab, board), png, cx)
                            })
                            .ok();
                    })
                    .detach();
                }
                (png, _) => self.deliver(action, field, (tab, board), png, cx),
            }
        }
    }

    fn deliver(
        &mut self,
        action: Action,
        field: Option<Bounds<Pixels>>,
        (tab, board): (u64, Option<Board>),
        png: Option<Vec<u8>>,
        cx: &mut Context<Self>,
    ) {
        match (action, field, png) {
            (Action::SendTo, _, png) if !SHARES => self.done(Action::Copy, png, cx),
            (Action::SendTo, Some(field), Some(png)) => self.host.share(&png, Share::Menu(field)),
            (Action::NewBoard, _, Some(png)) => self.new_board(tab, png),
            (Action::Board(_), _, Some(png)) => match board {
                Some(board) => self.add_to_board(tab, board, png, cx),
                None => log!("browser: capture board gone"),
            },
            (Action::NewBoard | Action::Board(_), _, None) => log!("browser: capture failed"),
            (Action::SendTo, ..) => {}
            (action, _, png) => self.done(action, png, cx),
        }
    }

    fn show(
        &mut self,
        request: u64,
        snapshot: Option<Snapshot>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(session) = self
            .session
            .as_mut()
            .filter(|s| s.snapshot_request == request)
        else {
            return;
        };
        let Some(snapshot) = snapshot else {
            return self.left(GAVE_UP, Some("no picture of the page"), window, cx);
        };
        session.snapshot = Some(snapshot);
        let frame = session.frame;
        window.focus(&self.focus, cx);
        self.host.show(frame);
        log!("browser: capture mode at {}", describe(frame));
        cx.notify();
    }

    fn done(&mut self, action: Action, png: Option<Vec<u8>>, cx: &mut Context<Self>) {
        let Some(png) = png else {
            log!("browser: capture failed");
            return;
        };
        let png = Rc::new(png);
        match action {
            Action::Copy => {
                self.host.copy(&png);
                let save = {
                    let (host, png) = (self.host.clone(), png.clone());
                    toast::Button {
                        label: toast::Label::Text("Save".into()),
                        name: "save",
                        run: Rc::new(move |_, _| host.save(&png)),
                    }
                };
                let share = {
                    let (host, png) = (self.host.clone(), png.clone());
                    toast::Button {
                        label: toast::Label::Glyph("icons/share.svg"),
                        name: "share",
                        run: Rc::new(move |at, _| host.share(&png, Share::Toast(at))),
                    }
                };
                let buttons = if SHARES {
                    vec![save, share]
                } else {
                    vec![save]
                };
                cx.defer(|cx| toast::show_with_buttons(COPIED, buttons, TOAST_TIME, cx));
            }
            Action::SaveToLibrary => {
                self.host.save_to_library(&png);
                cx.defer(|cx| toast::show(SAVED, None, TOAST_TIME, cx));
            }
            Action::Save => self.host.save(&png),
            Action::Messages => self.host.share(&png, Share::Messages),
            Action::SendTo
            | Action::Edit
            | Action::Retake
            | Action::AddToBoard
            | Action::Board(_)
            | Action::NewBoard => {}
        }
    }

    fn leave(&mut self, close: Close, window: &mut Window, cx: &mut Context<Self>) {
        self.left(close, None, window, cx)
    }

    fn left(
        &mut self,
        close: Close,
        finer: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(session) = self.session.take() else {
            return;
        };
        self.host.hide();
        if self.full_page.is_none_or(|(tab, _)| tab != session.tab) {
            self.host.end(session.tab);
        }
        if let Some(snapshot) = session.snapshot {
            window.drop_image(snapshot.colour).ok();
            window.drop_image(snapshot.grey).ok();
        }
        let words = finer.unwrap_or(match close.why {
            Why::Toggled => "toggle",
            Why::Escape => "escape",
            Why::PressOutside | Why::WindowLeft => "dismissed",
            Why::FocusLeft => "tab closed",
            Why::Chosen | Why::CloseCommand | Why::PointerLeft => "left",
        });
        log!("browser: capture left ({words})");
        cx.notify();
    }

    fn moved(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        if (self.session.as_ref())
            .is_some_and(|session| session.chosen.is_some() && session.editing.is_none())
        {
            return self.point(at, cx);
        }
        if let Some(session) = self.session.as_mut()
            && let (Some(chosen), Some(editing)) = (session.chosen, session.editing.as_mut())
        {
            if let Some(mark) = editing.drawing.as_mut() {
                mark.to(inside(at, chosen));
                cx.notify();
            }
            return;
        }
        let Some(session) = self
            .session
            .as_mut()
            .filter(|session| session.chosen.is_none())
        else {
            return;
        };
        let Some(press) = session.press else {
            return self.host.element_at(session.tab, at);
        };
        let moved = (at - press).magnitude();
        if session.drag.is_none() && moved < f64::from(DRAG) {
            return;
        }
        let page = session.page();
        let at = point(
            at.x.clamp(px(0.), page.right()),
            at.y.clamp(px(0.), page.bottom()),
        );
        session.drag = Some(Bounds::from_corners(
            point(press.x.min(at.x), press.y.min(at.y)),
            point(press.x.max(at.x), press.y.max(at.y)),
        ));
        cx.notify();
    }

    fn pressed(&mut self, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(session) = self.session.as_mut() else {
            return;
        };
        if let (Some(chosen), Some(editing)) = (session.chosen, session.editing.as_mut()) {
            if chosen.contains(&at) {
                editing.drawing = Some(Mark::new(editing.tool, editing.colour, inside(at, chosen)));
                cx.notify();
            }
            return;
        }
        if session.chosen.is_some() {
            let close = Close::new(Why::PressOutside, By::Pointer);
            return self.left(close, Some("click"), window, cx);
        }
        session.press = Some(at);
    }

    fn released(&mut self, cx: &mut Context<Self>) {
        if let Some(editing) = self
            .session
            .as_mut()
            .and_then(|session| session.editing.as_mut())
        {
            if let Some(mark) = editing.drawing.take().filter(Mark::kept) {
                log!(
                    "browser: capture mark {} {:06x}",
                    mark.tool.name(),
                    mark.colour
                );
                if let Some(session) = self.session.as_mut() {
                    session.marks.push(mark);
                }
            }
            return cx.notify();
        }
        let Some(session) = self
            .session
            .as_mut()
            .filter(|session| session.chosen.is_none())
        else {
            return;
        };
        if session.press.take().is_none() {
            return;
        }
        let chosen = match session.drag.take() {
            Some(drag) => Some(drag).filter(|drag| !drag.is_empty()),
            None => session.hover,
        };
        let Some(chosen) = chosen else {
            return cx.notify();
        };
        session.chosen = Some(chosen);
        session.lit = None;
        self.host.camera(false);
        log!("browser: capture chose {}", describe(chosen));
        cx.notify();
    }

    fn run(&mut self, action: Action, cx: &mut Context<Self>) {
        let Some(session) = self.session.as_mut() else {
            return;
        };
        let Some(chosen) = session
            .chosen
            .filter(|_| session.pending.is_none() && session.editing.is_none())
        else {
            return;
        };
        if action == Action::AddToBoard {
            return self.light(
                |session| {
                    session.lit = Some(Action::AddToBoard);
                    session.submenu = true;
                },
                cx,
            );
        }
        log!("browser: capture run {}", action.name());
        if action == Action::Retake {
            session.chosen = None;
            session.lit = None;
            session.submenu = false;
            session.hover = None;
            session.marks.clear();
            self.host.camera(true);
            return cx.notify();
        }
        if action == Action::Edit {
            session.lit = None;
            session.editing = Some(Editing {
                tool: Tool::Pen,
                colour: MARK_COLOURS[0],
                before: session.marks.clone(),
                drawing: None,
            });
            return cx.notify();
        }
        let tab = session.tab;
        self.requests += 1;
        let request = self.requests;
        if let Some(session) = self.session.as_mut() {
            session.pending = Some((request, action));
        }
        self.host.capture(tab, request, false, Some(chosen));
    }

    fn cancel_edit(&mut self, cx: &mut Context<Self>) {
        if let Some(session) = self.session.as_mut()
            && let Some(editing) = session.editing.take()
        {
            session.marks = editing.before;
            log!("browser: capture markup cancelled");
            cx.notify();
        }
    }

    fn finish_edit(&mut self, cx: &mut Context<Self>) {
        if let Some(session) = self.session.as_mut()
            && session.editing.take().is_some()
        {
            log!(
                "browser: capture markup done, {} marks",
                session.marks.len()
            );
            cx.notify();
        }
    }

    fn undo(&mut self, cx: &mut Context<Self>) {
        if let Some(session) = self.session.as_mut()
            && session.editing.is_some()
            && session.marks.pop().is_some()
        {
            log!("browser: capture mark undone");
            cx.notify();
        }
    }

    fn pick(&mut self, part: Part, cx: &mut Context<Self>) {
        let Some(editing) = self
            .session
            .as_mut()
            .and_then(|session| session.editing.as_mut())
        else {
            return;
        };
        match part {
            Part::Tool(tool) => editing.tool = tool,
            Part::Colour(colour) => editing.colour = colour,
            Part::Undo => return self.undo(cx),
            Part::Done => return self.finish_edit(cx),
        }
        log!("browser: capture markup chose {}", part.name());
        cx.notify();
    }

    fn bar(
        &self,
        origin: Point<Pixels>,
        editing: &Editing,
        undo: bool,
        look: Look,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let palette = look.palette();
        let highlight = look.accent;
        let (width, height) = bar_size();
        let parts = Part::all().map(|part| {
            let chosen = part == Part::Tool(editing.tool) || part == Part::Colour(editing.colour);
            let name = part.name();
            let button = div()
                .id(SharedString::from(format!("markup-{name}")))
                .group(name.clone())
                .size(px(BUTTON))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(ROW_RADIUS))
                .when(chosen, |button| button.bg(highlight.fill))
                .when(!chosen, |button| {
                    button.hover(|style| style.bg(rgba(palette.line)))
                })
                .on_click(cx.listener(move |capture, _, _, cx| capture.pick(part, cx)));
            let glyph = |path: &'static str, off: bool| {
                let colour = match (chosen, off) {
                    (true, _) => highlight.label,
                    (false, true) => rgba(palette.line),
                    (false, false) => rgba(palette.secondary),
                };
                svg().path(path).size(px(GLYPH)).text_color(colour)
            };
            match part {
                Part::Tool(tool) => button.child(glyph(tool.glyph(), false)),
                Part::Colour(colour) => button.child(
                    div()
                        .size(px(DOT))
                        .rounded_full()
                        .bg(gpui::rgb(colour))
                        .border_1()
                        .border_color(rgba(palette.rim)),
                ),
                Part::Undo => button.child(glyph("icons/undo-2.svg", !undo)),
                Part::Done => button.child(glyph("icons/check.svg", false)),
            }
        });
        div()
            .id("capture-markup")
            .absolute()
            .left(origin.x)
            .top(origin.y)
            .w(px(width))
            .h(px(height))
            .p(px(PADDING))
            .flex()
            .gap(px(BAR_GAP))
            .rounded(px(RADIUS))
            .bg(rgba(palette.fill))
            .shadow(Level::Popover.shadow())
            .occlude()
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .rounded(px(RADIUS))
                    .border_1()
                    .border_color(rgba(palette.rim)),
            )
            .children(parts)
    }

    fn menu(
        &self,
        origin: Point<Pixels>,
        rows: Vec<Option<Action>>,
        lit: [Option<Action>; 2],
        submenu: Option<AnyElement>,
        look: Look,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let palette = look.palette();
        let highlight = look.plate();
        let lit = move |action: Action| lit.contains(&Some(action));
        let row = |action: Action| {
            div()
                .id(action.name())
                .h(px(ROW))
                .mx(px(PADDING))
                .px(px(ROW_X))
                .flex()
                .items_center()
                .gap(px(GAP))
                .rounded(px(ROW_RADIUS))
                .when(lit(action), |row| {
                    row.bg(highlight.fill).text_color(highlight.label)
                })
                .active(|style| style.bg(highlight.pressed))
        };
        let line = || {
            div()
                .h(px(LINE))
                .mx(px(PADDING))
                .flex()
                .items_center()
                .child(
                    div()
                        .mx(px(ROW_X))
                        .h(px(1.))
                        .flex_1()
                        .bg(rgba(palette.line)),
                )
                .into_any_element()
        };
        let rows: Vec<_> = (rows.into_iter())
            .map(|row_| match row_ {
                Some(action) => row(action)
                    .on_click(cx.listener(move |capture, _, _, cx| capture.run(action, cx)))
                    .child(
                        svg()
                            .path(action.glyph())
                            .size(px(GLYPH))
                            .flex_none()
                            .text_color(match lit(action) {
                                true => highlight.label,
                                false => rgba(palette.secondary),
                            }),
                    )
                    .child(action.label())
                    .when(action == Action::AddToBoard, |row| {
                        row.child(div().flex_1()).child(
                            svg()
                                .path("icons/chevron-down.svg")
                                .size(px(CHEVRON))
                                .flex_none()
                                .text_color(match lit(action) {
                                    true => highlight.label,
                                    false => rgba(palette.secondary),
                                })
                                .with_transformation(Transformation::rotate(Radians(
                                    -std::f32::consts::FRAC_PI_2,
                                ))),
                        )
                    })
                    .into_any_element(),
                None => line(),
            })
            .collect();
        let field = row(Action::SendTo)
            .when(!lit(Action::SendTo), |field| field.bg(rgba(palette.line)))
            .on_click(cx.listener(|capture, _, _, cx| capture.run(Action::SendTo, cx)))
            .child(Action::SendTo.label());
        div()
            .id("capture-menu")
            .absolute()
            .left(origin.x)
            .top(origin.y)
            .w(px(MENU_WIDTH))
            .py(px(PADDING))
            .flex()
            .flex_col()
            .rounded(px(RADIUS))
            .bg(rgba(palette.fill))
            .shadow(Level::Popover.shadow())
            .text_size(px(TEXT))
            .text_color(rgba(palette.label))
            .occlude()
            .on_mouse_move(cx.listener(|capture, event: &MouseMoveEvent, _, cx| {
                capture.point(event.position, cx)
            }))
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .rounded(px(RADIUS))
                    .border_1()
                    .border_color(rgba(palette.rim)),
            )
            .child(field)
            .child(line())
            .children(rows)
            .children(submenu)
    }
}

impl Render for Capture {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .key_context(crate::shell::KEY_CONTEXT)
            .size_full()
            .child(self.mode(cx))
    }
}

impl Capture {
    fn mode(&mut self, cx: &mut Context<Self>) -> Stateful<Div> {
        let root = div()
            .id("capture")
            .key_context("Capture")
            .track_focus(&self.focus)
            .on_action(cx.listener(|capture, _: &Leave, window, cx| {
                let editing = (capture.session.as_ref()).is_some_and(|s| s.editing.is_some());
                match editing {
                    true => capture.cancel_edit(cx),
                    false if capture.close_submenu(cx) => {}
                    false => capture.leave(Close::new(Why::Escape, By::Keyboard), window, cx),
                }
            }))
            .on_action(cx.listener(|capture, _: &Done, _, cx| {
                let editing = (capture.session.as_ref()).is_some_and(|s| s.editing.is_some());
                match editing {
                    true => capture.finish_edit(cx),
                    false => capture.choose(cx),
                }
            }))
            .on_action(cx.listener(|capture, _: &Up, _, cx| capture.step(false, cx)))
            .on_action(cx.listener(|capture, _: &Down, _, cx| capture.step(true, cx)))
            .on_action(cx.listener(|capture, _: &Right, _, cx| {
                capture.open_submenu(cx);
            }))
            .on_action(cx.listener(|capture, _: &Left, _, cx| {
                capture.close_submenu(cx);
            }))
            .on_action(cx.listener(|capture, _: &Undo, _, cx| capture.undo(cx)))
            .size_full()
            .font_family(crate::face::UI);
        if let Some(session) = self
            .session
            .as_mut()
            .filter(|session| session.snapshot.is_some())
        {
            let what = match (session.chosen, &session.editing) {
                (Some(_), Some(_)) => "markup",
                (Some(_), None) => "menu",
                (None, _) => "pill",
            };
            let drawn = (what, session.look.light);
            if session.drawn != Some(drawn) {
                session.drawn = Some(drawn);
                let tone = if drawn.1 { "light" } else { "dark" };
                let at = (session.chosen.filter(|_| what == "markup")).map(|chosen| {
                    let (width, height) = bar_size();
                    let origin = session.bar_origin(chosen);
                    let bar = Bounds::new(origin, size(px(width), px(height)));
                    format!(" at {}", describe(bar))
                });
                log!(
                    "browser: capture {} drawn {tone}{}",
                    drawn.0,
                    at.unwrap_or_default()
                );
            }
        }
        let Some(session) = &self.session else {
            return root;
        };
        let Some(snapshot) = &session.snapshot else {
            return root;
        };
        let (colour, grey) = (snapshot.colour.clone(), snapshot.grey.clone());
        let lit = session.lit();
        let radius = px(session.radius);
        let (look, palette) = (session.look, session.look.palette());
        let drawing = session.editing.as_ref().and_then(|e| e.drawing.as_ref());
        let marks: Vec<Mark> = session.marks.iter().chain(drawing).cloned().collect();
        let picture = canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                let corners = Corners::all(radius);
                window
                    .paint_image(bounds, bounds, corners, grey.clone(), 0, false)
                    .ok();
                if let Some(lit) = lit {
                    let lit = Bounds::new(bounds.origin + lit.origin, lit.size);
                    let square = Corners::default();
                    window
                        .paint_image(lit, bounds, square, colour.clone(), 0, false)
                        .ok();
                    window.with_content_mask(Some(ContentMask { bounds: lit }), |window| {
                        markup::paint(&marks, bounds.origin, window)
                    });
                }
            },
        )
        .absolute()
        .size_full();
        let ring = lit.map(|lit| {
            div()
                .absolute()
                .left(lit.left() - px(RING))
                .top(lit.top() - px(RING))
                .w(lit.size.width + px(2. * RING))
                .h(lit.size.height + px(2. * RING))
                .border(px(RING))
                .border_color(look.accent.fill)
                .rounded(px(RING_RADIUS))
        });
        let pill = session.chosen.is_none().then(|| {
            let page = session.page();
            div()
                .absolute()
                .left((page.size.width - px(PILL_WIDTH)) / 2.)
                .top(page.size.height - px(PILL_BOTTOM + PILL_HEIGHT))
                .w(px(PILL_WIDTH))
                .h(px(PILL_HEIGHT))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(PILL_RADIUS))
                .bg(rgba(palette.fill))
                .border_1()
                .border_color(rgba(palette.rim))
                .shadow(Level::Popover.shadow())
                .text_size(px(PILL_TEXT_SIZE))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgba(palette.label))
                .child(SharedString::from(
                    "Click or drag to capture a portion of this page",
                ))
        });
        let menu = session
            .chosen
            .filter(|_| session.editing.is_none())
            .map(|chosen| {
                let origin = session.menu_origin(chosen);
                let submenu = self.submenu(session, chosen, look, cx);
                let rows = session.rows().collect();
                self.menu(origin, rows, session.lit_rows(), submenu, look, cx)
            });
        let bar = session
            .chosen
            .zip(session.editing.as_ref())
            .map(|(chosen, editing)| {
                let origin = session.bar_origin(chosen);
                let undo = !session.marks.is_empty();
                self.bar(origin, editing, undo, look, cx)
            });
        let editing = session.editing.is_some();
        root.when(editing, |root| root.cursor(CursorStyle::Crosshair))
            .on_mouse_move(cx.listener(|capture, event: &MouseMoveEvent, _, cx| {
                capture.moved(event.position, cx)
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|capture, event: &MouseDownEvent, window, cx| {
                    capture.pressed(event.position, window, cx)
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|capture, _: &MouseUpEvent, _, cx| capture.released(cx)),
            )
            .child(picture)
            .children(ring)
            .children(pill)
            .children(menu)
            .children(bar)
    }
}

#[cfg(test)]
mod tests;
