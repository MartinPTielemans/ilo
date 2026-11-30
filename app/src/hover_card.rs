use std::time::Instant;
use std::{collections::HashMap, rc::Rc, sync::Arc, time::Duration};

use gpui::{
    App, BackgroundExecutor, Bounds, Context, DispatchPhase, FontWeight, Global, Hsla, Image,
    ImageSource, MouseExitEvent, MouseMoveEvent, ObjectFit, Pixels, RenderImage, Role,
    SharedString, Size, Task, TitlebarOptions, Window, WindowBackgroundAppearance, WindowBounds,
    WindowHandle, WindowKind, WindowOptions, canvas, div, img, point, prelude::*, px, size, svg,
};

use crate::elevation::{Level, WINDOW_MARGIN};
use crate::hover_intent::{Intent, Next};
use crate::motion::ms;
use crate::palette::{
    Float, Palette, STATE_HOVERED, STATE_PRESSED, STATE_SELECTED, STATE_SELECTED_HOVERED,
};
use crate::recent::{List, Recent, Row as RecentRow};
use crate::shell::{PagePicture, scaled::scaled, spring};
use crate::tokens::folder_preview as rows;
use crate::tokens::hover_card::motion;
use crate::tokens::hover_card::{
    BUTTON, BUTTON_GAP, BUTTON_INSET, BUTTON_RADIUS, FAVICON, GLYPH, GLYPH_ALPHA, GROUND, HOST,
    HOST_SIZE, PADDING, PAUSED_GAP, PICTURE_DEFAULT, PICTURE_LEAST, PICTURE_MOST, PICTURE_RADIUS,
    RADIUS, RECENT_BAR, RECENT_BAR_GAP, RECENT_DETAIL_BAR, RECENT_DETAIL_BAR_HEIGHT, RECENT_DRAFT,
    RECENT_HEADING, RECENT_HEADING_UNDER, RECENT_ROW_RADIUS, RECENT_TITLE_BAR,
    RECENT_TITLE_BAR_HEIGHT, RIM, SPLIT_GAP, SPLIT_RING, TEXT_TOP, TEXT_X, TITLE, TITLE_LINE,
    TITLE_SIZE,
};
pub use crate::tokens::hover_card::{EDGE, GAP, WIDTH};

pub const DWELL: Duration = ms(motion::DWELL);
pub const LEAVE: Duration = ms(motion::LEAVE);
pub const INNER: f32 = WIDTH - 2. * PADDING;
pub fn picture_pixels(scale: f32) -> (i32, i32) {
    let scale = scale.max(1.);
    let side = |points: f32| (points * scale).ceil() as i32;
    (side(INNER), side(INNER * PICTURE_MOST))
}
pub const WINDOW_WIDTH: f32 = WIDTH + 2. * WINDOW_MARGIN;
pub const WINDOW_HEIGHT: f32 = PADDING + INNER * PICTURE_MOST + TEXT + 2. * WINDOW_MARGIN;
const TEXT: f32 = TEXT_TOP + TITLE_LINE + BUTTON + BUTTON_INSET;

const FROM: f32 = 0.92;
const IN_RESPONSE: f32 = 0.25;
const IN_DAMPING: f32 = 0.75;
const OUT_RESPONSE: f32 = 0.2;
const OUT_DAMPING: f32 = 0.6;
pub const FADE: Duration = ms(crate::motion::SMALL);

#[derive(Clone, Copy, Debug, PartialEq)]
struct Pose {
    scale: f32,
    opacity: f32,
}

impl Pose {
    fn arriving(seconds: f32) -> Self {
        Pose {
            scale: FROM + (1. - FROM) * spring(seconds, IN_RESPONSE, IN_DAMPING).unwrap_or(1.),
            opacity: fade(seconds),
        }
    }

    fn going(self, seconds: f32) -> Self {
        let sprung = spring(seconds, OUT_RESPONSE, OUT_DAMPING).unwrap_or(1.);
        Pose {
            scale: self.scale + (FROM - self.scale) * sprung,
            opacity: self.opacity * (1. - fade(seconds)),
        }
    }
}

fn fade(seconds: f32) -> f32 {
    crate::motion::small(seconds)
}

struct Going {
    at: Instant,
    from: Pose,
    _hide: Task<()>,
}

pub trait Host {
    fn show(&self, window: u64, left: f32, top: f32, width: f32, height: f32);
    fn hide(&self);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Pin,
    Unpin,
    Favorite,
    Unfavorite,
    Split,
    ShareInstead,
}

impl Action {
    pub fn name(self) -> &'static str {
        match self {
            Action::Pin => "Pin Tab",
            Action::Unpin => "Unpin Tab",
            Action::Favorite => "Add to Favorites",
            Action::Unfavorite => "Remove from Favorites",
            Action::Split => "Open in Split View",
            Action::ShareInstead => "Share This Tab Instead",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Action::Pin => "pin",
            Action::Unpin => "unpin",
            Action::Favorite => "favorite",
            Action::Unfavorite => "unfavorite",
            Action::Split => "split",
            Action::ShareInstead => "share-instead",
        }
    }

    fn glyph(self) -> &'static str {
        match self {
            Action::Pin | Action::Unpin => "icons/pin.svg",
            Action::Favorite | Action::Unfavorite => "icons/star.svg",
            Action::Split => "icons/columns-2.svg",
            Action::ShareInstead => "icons/screen-share.svg",
        }
    }

    fn on(self) -> bool {
        matches!(self, Action::Unpin | Action::Unfavorite)
    }
}

#[derive(Clone)]
pub enum Icon {
    Favicon(Option<Arc<Image>>),
    Emoji(SharedString),
}

#[derive(Clone)]
pub struct Card {
    pub tab: u64,
    pub title: SharedString,
    pub host: SharedString,
    pub icon: Icon,
    pub pictured: bool,
    pub paused: bool,
    pub actions: Vec<Action>,
    pub panes: Vec<(u64, Icon)>,
    pub focused: u64,
    pub ring: Hsla,
    pub recent: Option<Recent>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Anchor {
    pub row: Bounds<Pixels>,
    pub window: Size<Pixels>,
    pub left: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opening {
    Here,
    Behind,
    Beside,
}

impl Opening {
    pub fn label(self) -> &'static str {
        match self {
            Opening::Here => "here",
            Opening::Behind => "behind",
            Opening::Beside => "beside",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Shown,
    Act(Action),
    Pointer(bool),
    Open(RecentRow, Opening),
    SignIn,
}

#[derive(Clone)]
pub struct Rest {
    pub window: u64,
    pub card: Card,
    pub anchor: Anchor,
    pub events: Rc<dyn Fn(u64, Event, &mut App)>,
}

#[derive(Clone)]
pub enum Hover {
    Rest(Rest),
    Left(u64),
    Changed(Card),
    Close,
}

impl Hover {
    pub fn label(&self) -> String {
        match self {
            Hover::Rest(rest) => {
                let card = &rest.card;
                let actions: Vec<&str> = card.actions.iter().map(|action| action.label()).collect();
                let picture = if card.pictured { "picture" } else { "none" };
                format!("card rest {} {} {picture}", card.tab, actions.join(" "))
            }
            Hover::Left(tab) => format!("card left {tab}"),
            Hover::Changed(card) => format!("card changed {} {}", card.tab, card.title),
            Hover::Close => "card close".into(),
        }
    }
}

pub fn picture_height(pictured: bool, size: Option<(f32, f32)>) -> f32 {
    if !pictured {
        return 0.;
    }
    let share = size
        .filter(|&(width, _)| width > 0.)
        .map_or(PICTURE_DEFAULT, |(w, h)| h / w);
    INNER * share.clamp(PICTURE_LEAST, PICTURE_MOST)
}

pub fn height(picture: f32) -> f32 {
    match picture > 0. {
        true => PADDING + picture + TEXT,
        false => TEXT,
    }
}

pub fn place(anchor: Anchor, height: f32) -> (f32, f32) {
    let (width, tall) = (
        f32::from(anchor.window.width),
        f32::from(anchor.window.height),
    );
    let left = match anchor.left {
        true => f32::from(anchor.row.left()) - GAP - WIDTH,
        false => f32::from(anchor.row.right()) + GAP,
    };
    let top = f32::from(anchor.row.top());
    (
        left.min(width - WIDTH - EDGE).max(EDGE),
        top.min(tall - height - EDGE).max(EDGE),
    )
}

#[derive(Clone)]
struct Drawn {
    card: Card,
    picture: Option<PagePicture>,
    panes: Vec<Option<PagePicture>>,
    height: f32,
}

pub struct HoverCard {
    host: Rc<dyn Host>,
    shown: Option<Rest>,
    resting: Option<Rest>,
    wait: Option<Task<()>>,
    intent: Intent,
    on_card: bool,
    drawn: Option<Drawn>,
    appeared: Option<Instant>,
    going: Option<Going>,
    settled: bool,
    pictures: HashMap<u64, PagePicture>,
    asked: HashMap<u64, u64>,
    painted: Vec<Arc<RenderImage>>,
    stale: Vec<Arc<RenderImage>>,
    logged: Option<(u64, &'static str)>,
    clock: BackgroundExecutor,
}

struct CardWindow(WindowHandle<HoverCard>);

impl Global for CardWindow {}

#[derive(Default)]
struct Early {
    pictures: HashMap<u64, PagePicture>,
    asked: HashMap<u64, u64>,
}

impl Global for Early {}

pub fn open(host: Rc<dyn Host>, cx: &mut App) -> Option<WindowHandle<HoverCard>> {
    open_at(host, point(px(0.), px(0.)), false, cx)
}

pub fn open_at(
    host: Rc<dyn Host>,
    origin: gpui::Point<Pixels>,
    show: bool,
    cx: &mut App,
) -> Option<WindowHandle<HoverCard>> {
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            origin,
            size(px(WINDOW_WIDTH), px(WINDOW_HEIGHT)),
        ))),
        titlebar: Some(TitlebarOptions {
            title: None,
            appears_transparent: true,
            traffic_light_position: None,
        }),
        kind: WindowKind::Floating,
        show,
        focus: false,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Transparent,
        ..Default::default()
    };
    let early = match cx.has_global::<Early>() {
        true => cx.remove_global::<Early>(),
        false => Early::default(),
    };
    let window = cx.open_window(options, |_, cx| {
        cx.new(|cx| HoverCard {
            host,
            shown: None,
            resting: None,
            wait: None,
            intent: Intent::new(DWELL),
            on_card: false,
            drawn: None,
            appeared: None,
            going: None,
            settled: false,
            pictures: early.pictures,
            asked: early.asked,
            painted: Vec::new(),
            stale: Vec::new(),
            logged: None,
            clock: cx.background_executor().clone(),
        })
    });
    match window {
        Ok(window) => {
            cx.set_global(CardWindow(window));
            cx.intercept_keystrokes(|_, _, cx| close(cx)).detach();
            Some(window)
        }
        Err(error) => {
            log!("couldn't open the hover card's window: {error}");
            None
        }
    }
}

fn update(cx: &mut App, f: impl FnOnce(&mut HoverCard, &mut Context<HoverCard>)) {
    if let Some(window) = cx.try_global::<CardWindow>().map(|card| card.0) {
        window.update(cx, |card, _, cx| f(card, cx)).ok();
    }
}

pub fn hover(hover: Hover, cx: &mut App) {
    if matches!(hover, Hover::Rest(_)) {
        crate::lazy_window::ready::<HoverCard>(cx);
    }
    update(cx, |card, cx| match hover {
        Hover::Rest(rest) => card.rest(rest, cx),
        Hover::Left(tab) => card.left(tab, cx),
        Hover::Changed(changed) => card.changed(changed, cx),
        Hover::Close => card.close(cx),
    });
}

pub fn close(cx: &mut App) {
    hover(Hover::Close, cx);
}

const CARD_REQUEST: u64 = 1 << 63;

pub fn is_card_request(request: u64) -> bool {
    request & CARD_REQUEST != 0
}

pub fn asking(tab: u64, cx: &mut App) -> u64 {
    let request = crate::shell::next_request() | CARD_REQUEST;
    match cx.has_global::<CardWindow>() {
        true => update(cx, |card, _| {
            card.asked.insert(request, tab);
        }),
        false => {
            cx.default_global::<Early>().asked.insert(request, tab);
        }
    }
    request
}

pub fn answered(request: u64, picture: Option<PagePicture>, cx: &mut App) {
    if !cx.has_global::<CardWindow>() {
        let early = cx.default_global::<Early>();
        keep(&mut early.asked, &mut early.pictures, request, picture);
        return;
    }
    update(cx, |card, cx| {
        let tab = keep(&mut card.asked, &mut card.pictures, request, picture);
        if tab.is_some_and(|tab| card.shown.as_ref().is_some_and(|rest| rest.card.tab == tab)) {
            card.draw(cx);
        }
    });
}

fn keep(
    asked: &mut HashMap<u64, u64>,
    pictures: &mut HashMap<u64, PagePicture>,
    request: u64,
    picture: Option<PagePicture>,
) -> Option<u64> {
    let tab = asked.remove(&request)?;
    let Some(picture) = picture else {
        log!("browser: hover card not pictured {tab}");
        return None;
    };
    pictures.insert(tab, picture);
    log!("browser: hover card pictured {tab}");
    Some(tab)
}

pub fn forget(tab: u64, cx: &mut App) {
    if cx.has_global::<Early>() {
        cx.global_mut::<Early>().pictures.remove(&tab);
    }
    update(cx, |card, cx| {
        if card.pictures.remove(&tab).is_some() {
            card.let_go(cx);
        }
    });
}

pub fn forget_all(cx: &mut App) {
    if cx.has_global::<Early>() {
        let early = cx.global_mut::<Early>();
        let count = early.pictures.len();
        early.pictures.clear();
        log!("browser: hover card pictures dropped {count}");
    }
    update(cx, |card, cx| {
        let count = card.pictures.len();
        card.pictures.clear();
        card.let_go(cx);
        log!("browser: hover card pictures dropped {count}");
    });
}

impl HoverCard {
    fn rest(&mut self, rest: Rest, cx: &mut Context<Self>) {
        let tab = rest.card.tab;
        if (self.resting.as_ref()).is_some_and(|resting| resting.card.tab == tab) {
            self.resting = Some(rest);
            return;
        }
        match self.intent.enter(self.clock.now()) {
            Next::Open => {
                self.wait = None;
                self.resting = None;
                self.show(rest, cx)
            }
            Next::Wait(delay) => {
                self.resting = Some(rest);
                self.wake_after(delay, cx);
            }
        }
    }

    fn wake_after(&mut self, delay: Duration, cx: &mut Context<Self>) {
        self.wait = Some(cx.spawn(async move |card, cx| {
            cx.background_executor().timer(delay).await;
            card.update(cx, |card, cx| card.woke(cx)).ok();
        }));
    }

    fn woke(&mut self, cx: &mut Context<Self>) {
        self.wait = None;
        let now = self.clock.now();
        if self.intent.due(now) {
            if let Some(rest) = self.resting.take() {
                self.show(rest, cx)
            }
        } else if let Some(left) = self.intent.early(now) {
            self.wake_after(left, cx)
        }
    }

    fn left(&mut self, tab: u64, cx: &mut Context<Self>) {
        if self
            .resting
            .as_ref()
            .is_some_and(|rest| rest.card.tab == tab)
        {
            self.resting = None;
            self.wait = None;
            self.intent.leave();
        }
        if self.shown.as_ref().is_some_and(|rest| rest.card.tab == tab) && !self.on_card {
            self.leave_after(cx);
        }
    }

    fn changed(&mut self, card: Card, cx: &mut Context<Self>) {
        let tab = card.tab;
        if let Some(resting) = self.resting.as_mut().filter(|rest| rest.card.tab == tab) {
            resting.card = card.clone();
        }
        if let Some(shown) = self.shown.as_mut().filter(|rest| rest.card.tab == tab) {
            shown.card = card;
            self.draw(cx);
        }
    }

    fn leave_after(&mut self, cx: &mut Context<Self>) {
        self.wait = Some(cx.spawn(async move |card, cx| {
            cx.background_executor().timer(LEAVE).await;
            card.update(cx, |card, cx| {
                card.wait = None;
                card.close(cx)
            })
            .ok();
        }));
    }

    fn on_card(&mut self, hovered: bool, cx: &mut Context<Self>) {
        let was = self.on_card;
        self.pointer_on(hovered && self.shown.is_some(), cx);
        match hovered {
            true if self.shown.is_some() => self.wait = None,
            false if was && self.shown.is_some() => self.leave_after(cx),
            _ => {}
        }
    }

    fn pointer_on(&mut self, on: bool, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.on_card, on) == on {
            return;
        }
        cx.notify();
        if let Some(rest) = &self.shown {
            (rest.events)(rest.card.tab, Event::Pointer(on), cx);
        }
    }

    fn show(&mut self, rest: Rest, cx: &mut Context<Self>) {
        if self.going.take().is_some() {
            self.appeared = None;
            self.settled = false;
        }
        let (tab, events) = (rest.card.tab, rest.events.clone());
        let new = self
            .shown
            .as_ref()
            .is_none_or(|shown| shown.card.tab != tab);
        self.shown = Some(rest);
        let picture = self.draw(cx);
        if new {
            let actions: Vec<&str> = (self.shown.iter().flat_map(|rest| &rest.card.actions))
                .map(|action| action.label())
                .collect();
            log!(
                "browser: hover card shown {tab} {} {picture}",
                actions.join(" ")
            );
            if self.shown.as_ref().is_some_and(|rest| rest.card.paused) {
                log!("browser: hover card {tab} says paused");
            }
            events(tab, Event::Shown, cx);
        }
    }

    fn draw(&mut self, cx: &mut Context<Self>) -> &'static str {
        let Some(rest) = &self.shown else {
            return "none";
        };
        let (window, card) = (rest.window, rest.card.clone());
        let split = !card.panes.is_empty();
        let picture = (card.pictured && !split)
            .then(|| self.pictures.get(&card.tab).cloned())
            .flatten();
        let panes: Vec<_> = (card.panes.iter())
            .map(|(tab, _)| {
                card.pictured
                    .then(|| self.pictures.get(tab).cloned())
                    .flatten()
            })
            .collect();
        let height = height(box_height(&card, picture.as_ref()));
        let (left, top) = place(rest.anchor, height);
        log!("browser: hover card at {left} {top} {WIDTH} {height}");
        let pictured = picture.is_some() || panes.iter().any(Option::is_some);
        let holds = match (&card.recent, pictured, card.pictured) {
            (Some(recent), _, _) => recent_label(recent),
            (None, true, _) => "picture",
            (None, false, true) => "favicon",
            (None, false, false) => "none",
        };
        self.drawn = Some(Drawn {
            card,
            picture,
            panes,
            height,
        });
        self.host.show(window, left, top, WIDTH, height);
        cx.notify();
        holds
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        self.wait = None;
        self.resting = None;
        self.intent.close(self.clock.now());
        self.pointer_on(false, cx);
        if self.shown.is_none() {
            return;
        }
        let from = self.pose();
        self.shown = None;
        let hide = cx.spawn(async move |card, cx| {
            cx.background_executor().timer(FADE).await;
            card.update(cx, |card, cx| card.hide(cx)).ok();
        });
        self.going = Some(Going {
            at: self.clock.now(),
            from,
            _hide: hide,
        });
        cx.notify();
    }

    fn hide(&mut self, cx: &mut Context<Self>) {
        self.going = None;
        self.appeared = None;
        self.settled = false;
        self.host.hide();
        log!("browser: hover card hidden");
        cx.notify();
    }

    fn since(&self, at: Instant) -> f32 {
        self.clock.now().saturating_duration_since(at).as_secs_f32()
    }

    fn pose(&self) -> Pose {
        match &self.going {
            Some(going) => going.from.going(self.since(going.at)),
            None => Pose::arriving(self.appeared.map_or(0., |at| self.since(at))),
        }
    }

    fn moving(&self) -> bool {
        match (&self.going, self.appeared) {
            (Some(_), _) => true,
            (None, _) if self.shown.is_none() => false,
            (None, None) => true,
            (None, Some(at)) => spring(self.since(at), IN_RESPONSE, IN_DAMPING).is_some(),
        }
    }

    fn press(&mut self, action: Action, cx: &mut Context<Self>) {
        let Some(rest) = self.shown.clone() else {
            return;
        };
        log!("browser: hover card {} {}", action.label(), rest.card.tab);
        self.close(cx);
        (rest.events)(rest.card.tab, Event::Act(action), cx);
    }

    fn open(&mut self, row: Option<RecentRow>, opening: Opening, cx: &mut Context<Self>) {
        let Some(rest) = self.shown.clone() else {
            return;
        };
        let tab = rest.card.tab;
        let event = match row {
            Some(row) => {
                log!(
                    "browser: hover card {tab} opens #{} {}",
                    row.number,
                    opening.label()
                );
                Event::Open(row, opening)
            }
            None => {
                log!("browser: hover card {tab} sign in");
                Event::SignIn
            }
        };
        self.close(cx);
        (rest.events)(tab, event, cx);
    }

    fn let_go(&mut self, cx: &mut Context<Self>) {
        let held = |image: &Arc<RenderImage>| {
            self.pictures
                .values()
                .any(|picture| Arc::ptr_eq(&picture.image(), image))
        };
        let (kept, gone): (Vec<_>, Vec<_>) = std::mem::take(&mut self.painted)
            .into_iter()
            .partition(|image| held(image));
        self.painted = kept;
        self.stale.extend(gone);
        if self.shown.is_some() {
            self.draw(cx);
        } else if let Some(drawn) = &mut self.drawn {
            drawn.picture = None;
            drawn.panes.iter_mut().for_each(|pane| *pane = None);
        }
        cx.notify();
    }
}

impl Render for HoverCard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pictures: Vec<Arc<RenderImage>> = (self.drawn.iter())
            .flat_map(|drawn| drawn.picture.iter().chain(drawn.panes.iter().flatten()))
            .map(|p| p.image())
            .collect();
        let same = |a: &[Arc<RenderImage>], b: &[Arc<RenderImage>]| {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| Arc::ptr_eq(a, b))
        };
        if !same(&self.painted, &pictures) {
            let before = std::mem::replace(&mut self.painted, pictures);
            let kept =
                |image: &Arc<RenderImage>| self.painted.iter().any(|p| Arc::ptr_eq(p, image));
            self.stale
                .extend(before.into_iter().filter(|image| !kept(image)));
        }
        for image in self.stale.drain(..) {
            window.drop_image(image).ok();
        }
        let root = div()
            .size_full()
            .p(px(WINDOW_MARGIN))
            .font_family(crate::face::UI);
        let Some(drawn) = self.drawn.clone() else {
            return root;
        };
        if self.shown.is_some() && self.appeared.is_none() && window.is_visible() {
            self.appeared = Some(self.clock.now());
        }
        if self.moving() {
            window.request_animation_frame();
        } else if self.shown.is_some() && !self.settled {
            self.settled = true;
            log!("browser: hover card settled");
        }
        let pose = self.pose();
        let pictured = drawn.picture.is_some() || drawn.panes.iter().any(Option::is_some);
        let holds = match (&drawn.card.recent, pictured, drawn.card.pictured) {
            (Some(recent), _, _) => recent_label(recent),
            (None, true, _) => "picture",
            (None, false, true) => "favicon",
            (None, false, false) => "none",
        };
        if self.logged != Some((drawn.card.tab, holds)) {
            self.logged = Some((drawn.card.tab, holds));
            log!("browser: hover card drawn {} {holds}", drawn.card.tab);
        }
        let palette = crate::palette::current(cx);
        let a11y = window.is_a11y_active();
        let on_card = self.on_card;
        let card = &drawn.card;
        let picture_h = box_height(card, drawn.picture.as_ref());
        let text_top = if picture_h > 0. {
            PADDING + picture_h
        } else {
            0.
        };
        let picture = (picture_h > 0.).then(|| {
            let frame = div()
                .absolute()
                .left(px(PADDING))
                .top(px(PADDING))
                .w(px(INNER))
                .h(px(picture_h))
                .rounded(px(PICTURE_RADIUS))
                .overflow_hidden()
                .bg(palette.plate(GROUND));
            if let Some(recent) = &card.recent {
                return frame.child(recent_box(&palette, recent, a11y, on_card, cx));
            }
            if !card.panes.is_empty() {
                return frame.child(split_pictures(&palette, card, &drawn.panes, picture_h));
            }
            match &drawn.picture {
                Some(picture) => frame.child(
                    img(ImageSource::Render(picture.image()))
                        .size_full()
                        .object_fit(ObjectFit::Cover)
                        .rounded(px(PICTURE_RADIUS)),
                ),
                None => frame
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon(&palette, &card.icon)),
            }
        });
        let title = div()
            .absolute()
            .left(px(TEXT_X))
            .top(px(text_top + TEXT_TOP))
            .w(px(WIDTH - 2. * TEXT_X))
            .h(px(TITLE_LINE))
            .truncate()
            .text_size(px(TITLE_SIZE))
            .line_height(px(TITLE_LINE))
            .font_weight(FontWeight::MEDIUM)
            .text_color(palette.on_overlay(TITLE))
            .child(card.title.clone());
        let row_top = text_top + TEXT_TOP + TITLE_LINE;
        let count = card.actions.len() as f32;
        let buttons_width = count * BUTTON + (count - 1.).max(0.) * BUTTON_GAP;
        let host = div()
            .absolute()
            .left(px(TEXT_X))
            .top(px(row_top))
            .w(px((WIDTH
                - TEXT_X
                - BUTTON_INSET
                - buttons_width
                - BUTTON_GAP)
                .max(0.)))
            .h(px(BUTTON))
            .flex()
            .items_center()
            .text_size(px(HOST_SIZE))
            .text_color(palette.on_overlay(HOST))
            .when(!card.paused, |host| {
                host.child(div().truncate().child(card.host.clone()))
            })
            .when(card.paused, |host| {
                host.child(
                    svg()
                        .path("icons/pause.svg")
                        .flex_none()
                        .mr(px(PAUSED_GAP))
                        .size(px(HOST_SIZE))
                        .text_color(palette.on_overlay(HOST)),
                )
                .child(div().truncate().child(crate::shell::PAUSED))
            });
        let buttons = div()
            .absolute()
            .right(px(BUTTON_INSET))
            .top(px(row_top))
            .flex()
            .gap(px(BUTTON_GAP))
            .children(
                (card.actions.iter()).map(|&action| button(&palette, action, a11y, on_card, cx)),
            );
        let rim = div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .rounded(px(RADIUS))
            .border(px(RIM))
            .border_color(Level::Popover.rim_in(&palette));
        let plate = Bounds::new(corner_at(), size(px(WIDTH), px(drawn.height)));
        let card_entity = cx.entity().downgrade();
        let pointer = canvas(
            |_, _, _| {},
            move |_, _, window, _| {
                let moved = card_entity.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    if phase == DispatchPhase::Bubble {
                        let on = plate.contains(&event.position);
                        moved.update(cx, |card, cx| card.on_card(on, cx)).ok();
                    }
                });
                let left = card_entity.clone();
                window.on_mouse_event(move |_: &MouseExitEvent, phase, _, cx| {
                    if phase == DispatchPhase::Bubble {
                        left.update(cx, |card, cx| card.on_card(false, cx)).ok();
                    }
                });
            },
        )
        .absolute()
        .size_full();
        let corner = corner_at();
        root.child(pointer).child(scaled(
            div()
                .id("hover-card")
                .when(a11y, |plate| {
                    plate.role(Role::Group).aria_label(card.title.clone())
                })
                .relative()
                .w(px(WIDTH))
                .h(px(drawn.height))
                .rounded(px(RADIUS))
                .shadow(Level::Popover.shadow())
                .bg(Float::HoverCard.fill(palette.tone))
                .opacity(pose.opacity)
                .children(picture)
                .child(title)
                .child(host)
                .child(buttons)
                .child(rim),
            pose.scale,
            corner,
        ))
    }
}

fn box_height(card: &Card, picture: Option<&PagePicture>) -> f32 {
    match card.recent {
        Some(Recent::Rows { stale: Some(_), .. }) => RECENT_BOX + RECENT_HEADING,
        Some(_) => RECENT_BOX,
        None => picture_height(card.pictured, picture.map(|p| p.size())),
    }
}

const RECENT_BOX: f32 = 2. * RECENT_HEADING + crate::recent::SHOWN as f32 * rows::ROW_FILL;
const _: () = assert!(RECENT_BOX + RECENT_HEADING <= INNER * PICTURE_MOST);

fn recent_label(recent: &Recent) -> &'static str {
    match recent {
        Recent::Loading => "recent-loading",
        Recent::Rows { stale: Some(_), .. } => "recent-stale",
        Recent::Rows { rows, .. } if rows.is_empty() => "recent-none",
        Recent::Rows { .. } => "recent-rows",
        Recent::SignedOut => "recent-signed-out",
        Recent::Unreachable => "recent-unreachable",
    }
}

const COLUMN: f32 = TEXT_X - PADDING;
const ROW_INK: f32 = 2. / 24. * rows::ICON;
const ALERT_INK: f32 = 1. / 24. * HOST_SIZE;

fn recent_box(
    palette: &Palette,
    recent: &Recent,
    a11y: bool,
    on_card: bool,
    cx: &mut Context<HoverCard>,
) -> gpui::AnyElement {
    match recent {
        Recent::Loading => div()
            .flex()
            .flex_col()
            .child(heading(palette, List::Review.heading()))
            .child(row_place(palette, 0))
            .child(row_place(palette, 1))
            .child(heading(palette, List::Created.heading()))
            .child(row_place(palette, 2))
            .into_any_element(),
        Recent::Rows { rows: shown, stale } => {
            let mut list = div().flex().flex_col();
            let mut last = None;
            for (index, (row, new)) in shown.iter().enumerate() {
                if last != Some(row.list) {
                    list = list.child(heading(palette, row.list.heading()));
                    last = Some(row.list);
                }
                list = list.child(recent_row(palette, index, row, *new, a11y, on_card, cx));
            }
            let lone = shown.is_empty().then(|| {
                centred(
                    palette,
                    "icons/git-pull-request.svg",
                    "No open pull requests",
                    None,
                )
            });
            let stale = stale.clone().map(|stale| {
                div()
                    .absolute()
                    .left(px(COLUMN - ALERT_INK))
                    .bottom_0()
                    .h(px(RECENT_HEADING))
                    .flex()
                    .items_center()
                    .text_size(px(HOST_SIZE))
                    .text_color(palette.on_overlay(HOST))
                    .child(
                        svg()
                            .path("icons/circle-alert.svg")
                            .flex_none()
                            .mr(px(PAUSED_GAP))
                            .size(px(HOST_SIZE))
                            .text_color(palette.on_overlay(HOST)),
                    )
                    .child(div().truncate().child(stale))
            });
            div()
                .relative()
                .size_full()
                .child(list)
                .children(lone)
                .children(stale)
                .into_any_element()
        }
        Recent::SignedOut => {
            let palette = *palette;
            div()
                .id("recent-sign-in")
                .when(a11y, |plate| {
                    plate.role(Role::Button).aria_label("Sign in to GitHub")
                })
                .size_full()
                .rounded(px(PICTURE_RADIUS))
                .when(on_card, |plate| {
                    plate.hover(move |style| style.bg(palette.state(0., STATE_HOVERED)))
                })
                .active(move |style| style.bg(palette.state(0., STATE_PRESSED)))
                .on_click(cx.listener(|card, _, _, cx| card.open(None, Opening::Here, cx)))
                .child(centred(
                    &palette,
                    "icons/log-in.svg",
                    "Sign in to GitHub",
                    Some("to see your pull requests here"),
                ))
                .into_any_element()
        }
        Recent::Unreachable => centred(
            palette,
            "icons/circle-alert.svg",
            "Couldn't reach GitHub",
            None,
        )
        .into_any_element(),
    }
}

fn heading(palette: &Palette, text: &'static str) -> impl IntoElement + use<> {
    div()
        .h(px(RECENT_HEADING))
        .pl(px(COLUMN))
        .flex()
        .items_end()
        .pb(px(RECENT_HEADING_UNDER))
        .text_size(px(rows::AGE_SIZE))
        .line_height(px(rows::AGE_LINE))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(palette.on_overlay(rows::HINT))
        .child(text)
}

fn row_plate(id: gpui::ElementId) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .h(px(rows::ROW_FILL))
        .mx(px(PADDING))
        .rounded(px(RECENT_ROW_RADIUS))
        .flex()
        .items_center()
}

fn glyph_room(glyph: impl IntoElement) -> impl IntoElement {
    div()
        .w(px(COLUMN - PADDING - ROW_INK + rows::TITLE_X - rows::ICON_X))
        .flex_none()
        .pl(px(COLUMN - PADDING - ROW_INK))
        .child(glyph)
}

fn row_place(palette: &Palette, index: usize) -> impl IntoElement + use<> {
    let bar = |width: f32, height: f32| {
        div()
            .w(px(width))
            .h(px(height))
            .rounded(px(height / 2.))
            .bg(palette.plate(RECENT_BAR))
    };
    row_plate(("recent-place", index).into())
        .child(glyph_room(
            div()
                .size(px(rows::ICON))
                .rounded(px(rows::ICON / 2.))
                .bg(palette.plate(RECENT_BAR)),
        ))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(RECENT_BAR_GAP))
                .child(bar(RECENT_TITLE_BAR, RECENT_TITLE_BAR_HEIGHT))
                .child(bar(RECENT_DETAIL_BAR, RECENT_DETAIL_BAR_HEIGHT)),
        )
}

fn recent_row(
    palette: &Palette,
    index: usize,
    row: &RecentRow,
    new: bool,
    a11y: bool,
    on_card: bool,
    cx: &mut Context<HoverCard>,
) -> impl IntoElement + use<> {
    let palette = *palette;
    let alpha = if row.draft { RECENT_DRAFT } else { 1. };
    let glyph = match row.draft {
        true => "icons/git-pull-request-draft.svg",
        false => "icons/git-pull-request.svg",
    };
    let clicked = row.clone();
    let title = row.title.clone();
    row_plate(("recent-row", index).into())
        .when(a11y, |plate| {
            plate.role(Role::Link).aria_label(title.clone())
        })
        .when(on_card, |plate| {
            plate.hover(move |style| style.bg(palette.state(0., STATE_HOVERED)))
        })
        .active(move |style| style.bg(palette.state(0., STATE_PRESSED)))
        .on_click(cx.listener(move |card, event: &gpui::ClickEvent, _, cx| {
            let modifiers = event.modifiers();
            let opening = match (modifiers.secondary(cx), modifiers.alt) {
                (true, _) => Opening::Behind,
                (false, true) => Opening::Beside,
                (false, false) => Opening::Here,
            };
            card.open(Some(clicked.clone()), opening, cx)
        }))
        .child(glyph_room(
            svg()
                .path(glyph)
                .size(px(rows::ICON))
                .text_color(palette.on_overlay_glyph(GLYPH_ALPHA * alpha)),
        ))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .pr(px(COLUMN))
                .flex()
                .flex_col()
                .child(
                    div()
                        .truncate()
                        .text_size(px(rows::TITLE_SIZE))
                        .line_height(px(rows::TITLE_LINE))
                        .font_weight(match new {
                            true => FontWeight::SEMIBOLD,
                            false => FontWeight::NORMAL,
                        })
                        .text_color(palette.on_overlay(rows::TITLE * alpha))
                        .child(title),
                )
                .child(
                    div()
                        .truncate()
                        .text_size(px(rows::AGE_SIZE))
                        .line_height(px(rows::AGE_LINE))
                        .text_color(palette.on_overlay(rows::HINT * alpha))
                        .child(row.detail()),
                ),
        )
}

fn centred(
    palette: &Palette,
    glyph: &'static str,
    line: &'static str,
    under: Option<&'static str>,
) -> gpui::Div {
    div()
        .absolute()
        .inset_0()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(PAUSED_GAP))
        .child(
            svg()
                .path(glyph)
                .size(px(FAVICON))
                .text_color(palette.on_overlay_glyph(GLYPH_ALPHA)),
        )
        .child(
            div()
                .text_size(px(rows::TITLE_SIZE))
                .line_height(px(rows::TITLE_LINE))
                .font_weight(FontWeight::MEDIUM)
                .text_color(palette.on_overlay(rows::TITLE))
                .child(line),
        )
        .children(under.map(|under| {
            div()
                .text_size(px(rows::AGE_SIZE))
                .line_height(px(rows::AGE_LINE))
                .text_color(palette.on_overlay(rows::HINT))
                .child(under)
        }))
}

fn corner_at() -> gpui::Point<Pixels> {
    point(px(WINDOW_MARGIN), px(WINDOW_MARGIN))
}

fn split_pictures(
    palette: &Palette,
    card: &Card,
    pictures: &[Option<PagePicture>],
    height: f32,
) -> impl IntoElement + use<> {
    let count = card.panes.len().max(1) as f32;
    let width = (INNER - SPLIT_GAP * (count - 1.)) / count;
    div()
        .absolute()
        .inset_0()
        .flex()
        .gap(px(SPLIT_GAP))
        .children(
            card.panes
                .iter()
                .zip(pictures)
                .map(|((tab, each), picture)| {
                    let page = div()
                        .relative()
                        .w(px(width))
                        .h(px(height))
                        .flex_none()
                        .rounded(px(PICTURE_RADIUS))
                        .overflow_hidden()
                        .bg(palette.plate(GROUND));
                    let page = match picture {
                        Some(picture) => page.child(
                            img(ImageSource::Render(picture.image()))
                                .size_full()
                                .object_fit(ObjectFit::Cover),
                        ),
                        None => page
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(icon(palette, each)),
                    };
                    page.when(*tab == card.focused, |page| {
                        page.child(
                            div()
                                .absolute()
                                .inset_0()
                                .rounded(px(PICTURE_RADIUS))
                                .border(px(SPLIT_RING))
                                .border_color(card.ring),
                        )
                    })
                }),
        )
}

fn icon(palette: &Palette, icon: &Icon) -> gpui::AnyElement {
    match icon {
        Icon::Favicon(Some(favicon)) => img(favicon.clone()).size(px(FAVICON)).into_any_element(),
        Icon::Favicon(None) => svg()
            .path("icons/globe.svg")
            .size(px(FAVICON))
            .text_color(palette.on_overlay_glyph(GLYPH_ALPHA))
            .into_any_element(),
        Icon::Emoji(emoji) => div()
            .text_size(px(FAVICON))
            .line_height(px(FAVICON))
            .child(emoji.clone())
            .into_any_element(),
    }
}

fn button(
    palette: &Palette,
    action: Action,
    a11y: bool,
    on_card: bool,
    cx: &mut Context<HoverCard>,
) -> impl IntoElement + use<> {
    let (rest, hovered) = match action.on() {
        true => (STATE_SELECTED, STATE_SELECTED_HOVERED),
        false => (0., STATE_HOVERED),
    };
    let palette = *palette;
    div()
        .id(action.label())
        .when(a11y, |button| {
            button.role(Role::Button).aria_label(action.name())
        })
        .size(px(BUTTON))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(BUTTON_RADIUS))
        .bg(palette.state(0., rest))
        .when(on_card, |button| {
            button.hover(move |style| style.bg(palette.state(0., hovered)))
        })
        .active(move |style| style.bg(palette.state(0., STATE_PRESSED)))
        .on_click(cx.listener(move |card, _, _, cx| card.press(action, cx)))
        .child(
            svg()
                .path(action.glyph())
                .size(px(GLYPH))
                .text_color(palette.on_overlay_glyph(GLYPH_ALPHA)),
        )
}

#[cfg(test)]
mod tests;
