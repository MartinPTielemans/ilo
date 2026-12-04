use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::f32::consts::FRAC_PI_2;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{
    Bounds, Context, Corners, ElementId, Entity, Focusable, FontStyle, FontWeight, HighlightStyle,
    Hsla, Image, IntoElement, MouseButton, ObjectFit, Pixels, Radians, Render, RenderImage,
    ScrollHandle, SharedString, Size, StyledText, Transformation, UnderlineStyle, WeakEntity,
    Window, actions, canvas, div, img, point, prelude::*, px, rgba, size, svg,
};

use gpui::{Role, accesskit::Live as Telling};

use self::markdown::{Block, Inline};
use self::motion::{Answered, Follow, Key, Landing, Motion, Run, eased, linear};
use super::knot::{self, Knot};
use super::noted::noted;
use super::{
    CLOSE_HOVERED, NAV_RADIUS, SECONDARY, SPACE_MORE, Shell, TITLE, Trouble, URL_BUTTON_GLYPH,
    access::Accessible as _,
    agent_bar::stop_keys,
    browser::{Browser, Page},
    live_tiles::LiveTiles,
    menus::{MenuAction, MenuEntry},
    page_ends::StripStop,
    picture::{PagePicture, next_request},
    ring, row_spring,
    task_cards::PageWord,
};
use crate::agents::Status;
use crate::agents::files::{self, Picked, words as files_words};
use crate::agents::kept::cards::Plate;
use crate::agents::notes;
use crate::agents::page::clip;
use crate::agents::task::ilo::{self, IloButton, IloKind, IloLine};
use crate::agents::task::{
    ArchivedTask, Card, Conversation, Dot, Line, Live, Opens, TaskAction, Trace, TraceItem,
    TraceStep, told_line,
};
use crate::agents::tier::Tier;
use crate::command_bar::choices;
use crate::model_menu::ModelPick;
use crate::motion::LOOP_PERIOD;
use crate::palette::{Ground, STATE_HOVERED, STATE_PRESSED, Tone};
use crate::selectable::Selection;
use crate::text_input::{Kept, TextInput};
use crate::tokens::command_bar::CHIP as BAR_CHIP;
use crate::tokens::command_bar::CHOICES_MENU_DROP;
use crate::tokens::mark::INK as MARK_INK;
use crate::tokens::shell::FAVICON_DRAWN;
use crate::tokens::shell::conversation::ilo::{
    ARM, BELOW as ILO_BELOW, GLYPH as ILO_GLYPH, HELD_BUTTON, HELD_BUTTON_FILL, HELD_BUTTON_HOVER,
    HELD_BUTTON_RADIUS, HELD_BUTTON_TEXT, HELD_BUTTON_TEXT_LINE, HELD_BUTTON_X, HELD_BUTTONS_GAP,
    HELD_GAP, HELD_NOTE, HELD_NOTE_LINE, HELD_ON_PRIMARY, HELD_PRIMARY, HELD_REASON,
    HELD_REASON_LINE, HELD_TOP, INK as ILO_INK, LIGHT_HELD_BUTTON_FILL, LIGHT_HELD_ON_PRIMARY,
    LIGHT_HELD_PRIMARY, NOTE_INK, NOTE_TOP, QUOTED_CHARS, TEXT_LINE as ILO_TEXT_LINE, TEXT_TOP,
};
use crate::tokens::shell::conversation::motion::{CHEVRON, LAND, PICK_FADE, RISE, STEPS_FADE};
use crate::tokens::shell::conversation::panel;
use crate::tokens::shell::conversation::{
    ANSWER_FOOT, ANSWER_FOOT_GAP, ANSWER_FOOT_TOP, ANSWER_TIME, ANSWER_TIME_LINE, BLOCK_GAP,
    BUBBLE_BOTTOM, BUBBLE_SHARE, BUBBLE_TOP, BUBBLE_X, CELL_PAD, CHIP_KEY, CHIPS_BELOW, CHIPS_TOP,
    CODE_FILL, CODE_PAD, COLUMN, COMPOSER_ARROW, COMPOSER_FIELD, COMPOSER_FIELD_X, COMPOSER_LINE,
    COMPOSER_RADIUS, COMPOSER_RIM, COMPOSER_ROUND, COMPOSER_ROW, COMPOSER_ROW_GAP,
    COMPOSER_ROW_UNDER, COMPOSER_ROW_X, COMPOSER_SQUARE, COMPOSER_SQUARE_RADIUS, COMPOSER_TEXT,
    COPY_GLYPH, FOLD_GAP, FOLD_HEAD, HEADER_BOTTOM, HELPER_ABOVE, HELPER_NAME_LINE,
    HELPER_QUIET_LINE, HELPER_QUIET_TEXT, HELPER_QUIET_TOP, HELPER_STEPS_LIVE, HELPER_TIME, INSET,
    ITEM_GAP, KNOT_DONE, LIGHT_BUBBLE_FILL, LIGHT_TEXT_3, LINES_BELOW, LINK_LINE, LINK_UNDERLINE,
    LIST_MARKER, META_GAP, META_LINE, OPEN_BELOW, OPEN_TOP, PAGE_CHIP_BELOW, PAGE_CHIP_FAVICON,
    PAGE_CHIP_FILL, PAGE_CHIP_GAP, PAGE_CHIP_HANG, PAGE_CHIP_HEIGHT, PAGE_CHIP_X, PARAGRAPH_GAP,
    PICTURE_CRASHED_WASH, PICTURE_EMPTY_GLYPH, PICTURE_HEIGHT, PICTURE_WIDTH, RADIUS, REPLY_BOTTOM,
    REPLY_FILL, REPLY_GAP, REPLY_HEIGHT, SAID_GAP, SAID_INK, SAID_RULE, SHIMMER, SHIMMER_BAND,
    SITE_GAP, STEP_RING, STEP_RING_STROKE, STEPS_LIVE, STRETCH_GAP, TABLE_RULE, TEXT, TEXT_3,
    TEXT_LINE, TITLE_LINE, TITLE_SIZE, TOP, TRACE_BELOW, TRACE_CHEVRON, TRACE_GAP, TRACE_GLYPH,
    TRACE_GLYPH_ALPHA, TRACE_HANG, TRACE_HOVER, TRACE_INK, TRACE_LINE, TRACE_PICTURE_HEIGHT,
    TRACE_PICTURE_RADIUS, TRACE_PICTURE_WIDTH, TRACE_TEXT, TRACE_TEXT_LINE, TURN_GAP, WORDS,
};
use crate::tokens::shell::task::motion::{CHIPS, CHIPS_RISE, HEIGHT};
use crate::tokens::shell::task::{
    LIGHT_TILE_FILL, LIGHT_TILE_LINE, LIGHT_TILE_LINE_ON, RAIL_BREAKPOINT, RAIL_EDGE, RAIL_FAVICON,
    RAIL_GAP, RAIL_HEAD, RAIL_HEAD_GAP, RAIL_HEAD_X, RAIL_TITLE, RAIL_TITLE_LINE, RAIL_WIDTH,
    RAIL_WORD, RAIL_WORD_LINE, RING_TRACK, STATUS, TILE_FILL, TILE_LINE, TILE_LINE_ON,
    TILE_PICTURE, TILE_RADIUS, TILE_RING, TILE_RING_STROKE,
};
use crate::tokens::shell::task_card::{FROM_LINE, GLYPH_GAP};
use crate::tokens::shell::{HAIRLINE, ICON_INK};
use crate::tokens::text;
use crate::tokens::toast::{CHIP_FILL, CHIP_GAP, CHIP_HEIGHT, CHIP_RADIUS, CHIP_X, KEY_GAP};

actions!(conversation, [SendReply, SendReplyOtherWay, StopTask]);

mod ilo_keys;
mod markdown;
mod motion;
pub(crate) mod pages;
mod picks;
pub(crate) mod words;

#[cfg(not(test))]
fn clock() -> Instant {
    Instant::now()
}

#[cfg(test)]
thread_local! {
    static CLOCK: Cell<Option<Instant>> = const { Cell::new(None) };
}

#[cfg(test)]
fn clock() -> Instant {
    CLOCK.with(Cell::get).unwrap_or_else(Instant::now)
}

#[cfg(test)]
fn set_clock(at: Instant) {
    CLOCK.with(|clock| clock.set(Some(at)));
}

fn said_ink(palette: &super::Palette) -> Hsla {
    palette.text(WORDS)
}

pub(super) fn stage_fill(palette: &super::Palette) -> gpui::Rgba {
    palette.own_page
}

pub(super) fn page_chip(
    palette: super::Palette,
    id: impl Into<ElementId>,
    words: impl Into<SharedString>,
    key: Option<String>,
) -> gpui::Stateful<gpui::Div> {
    page_chip_keyed(palette, id, words, key, palette.text(CHIP_KEY))
}

pub(super) fn page_chip_keyed(
    palette: super::Palette,
    id: impl Into<ElementId>,
    words: impl Into<SharedString>,
    key: Option<String>,
    key_color: Hsla,
) -> gpui::Stateful<gpui::Div> {
    chip_ground(palette, id)
        .child(words.into())
        .children(key.map(|key| div().text_color(key_color).child(key)))
}

fn chip_ground(palette: super::Palette, id: impl Into<ElementId>) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .flex_none()
        .h(px(CHIP_HEIGHT))
        .px(px(CHIP_X))
        .flex()
        .items_center()
        .gap(px(KEY_GAP))
        .rounded(px(CHIP_RADIUS))
        .bg(palette.ground_plate(Ground::Chip, CHIP_FILL))
        .hover(move |style| style.bg(palette.ground_state(Ground::Chip, CHIP_FILL, STATE_HOVERED)))
        .active(move |style| style.bg(palette.ground_state(Ground::Chip, CHIP_FILL, STATE_PRESSED)))
        .whitespace_nowrap()
        .text_size(px(text::BODY))
        .font_weight(FontWeight::MEDIUM)
        .text_color(palette.text(TITLE))
}

pub fn send_agents(
    status: Vec<Status>,
    cards: Vec<Card>,
    archived: Vec<ArchivedTask>,
    kept: Vec<Card>,
    conversation: impl Fn(&str, &gpui::App) -> Option<Conversation>,
    shells: &[WeakEntity<Shell>],
    cx: &mut gpui::App,
) {
    let shells: Vec<Entity<Shell>> = shells.iter().filter_map(WeakEntity::upgrade).collect();
    let talks: Vec<_> = (shells.iter())
        .map(|shell| {
            let agent = shell.read(cx).talk_agent()?;
            let made = conversation(&agent, cx);
            Some((agent, made))
        })
        .collect();
    for (shell, talk) in shells.into_iter().zip(talks) {
        shell.update(cx, |shell, cx| {
            shell.set_agent_status(status.clone(), cx);
            shell.set_archived_tasks(archived.clone(), cx);
            shell.set_kept_cards(kept.clone(), cx);
            shell.set_task_cards(cards.clone(), cx);
            shell.assistants_learned(cx);
            if let Some((agent, made)) = talk
                && shell.talk_agent() == Some(agent)
            {
                shell.set_conversation(made, cx);
            }
        });
    }
}

pub fn send_past_stand_ins(
    titles: &[(String, gpui::SharedString)],
    shells: &[WeakEntity<Shell>],
    cx: &mut gpui::App,
) {
    for shell in shells.iter().filter_map(WeakEntity::upgrade) {
        shell.update(cx, |shell, cx| {
            shell.set_past_stand_ins(titles.to_vec(), cx)
        });
    }
}
const SENT_GUARD: Duration = Duration::from_millis(500);

const KEY_CONTEXT: &str = "Conversation";
const TILE_GROUP: &str = "conversation-page";
pub(super) use crate::agents::keep::KEEP_AS_MY_TAB;
const MORE: &str = "More";

pub fn bind_keys(cx: &mut gpui::App) {
    ilo_keys::bind(cx);
    crate::selectable::bind_keys(cx);
    let keys = [
        super::keys::view_binding("enter", Box::new(SendReply), KEY_CONTEXT, cx),
        super::keys::view_binding("cmd-enter", Box::new(SendReplyOtherWay), KEY_CONTEXT, cx),
    ];
    cx.bind_keys(keys);
}

pub(super) struct Talk {
    pub(super) agent: SharedString,
    space: u64,
    view: Entity<TalkView>,
}

impl Talk {
    pub(super) fn end_tiles(&self, cx: &mut gpui::App) {
        let tiles = self.view.read(cx).tiles.clone();
        tiles.end_all(cx);
    }

    pub(super) fn hands(&self, tab: u64, cx: &gpui::App) -> bool {
        let shown = self.view.read(cx).shown.as_ref();
        shown.is_some_and(|shown| shown.handed.contains(&tab))
    }

    pub(super) fn tiles(&self, cx: &gpui::App) -> Rc<LiveTiles> {
        self.view.read(cx).tiles.clone()
    }
}

#[derive(Default)]
pub(crate) struct Draft {
    typed: SharedString,
    pastes: crate::pastes::Pastes,
}

pub struct TalkView {
    shell: WeakEntity<Shell>,
    agent: SharedString,
    shown: Option<Conversation>,
    reply: Entity<TextInput>,
    replies: bool,
    pictures: Vec<(u64, u64, Option<PagePicture>)>,
    keeps_asked: Vec<u64>,
    unpictured: Vec<u64>,
    drawn: Rc<RefCell<Vec<(u64, Bounds<Pixels>)>>>,
    crashed_drawn: Rc<RefCell<Vec<(u64, Bounds<Pixels>)>>>,
    tiles: Rc<LiveTiles>,
    drawn_logged: Rc<RefCell<HashMap<u64, Bounds<Pixels>>>>,
    said_logged: RefCell<HashMap<u64, (&'static str, &'static str)>>,
    visited: HashSet<u64>,
    stop_logged: Rc<Cell<Option<Bounds<Pixels>>>>,
    round_drawn: Rc<Cell<Option<Bounds<Pixels>>>>,
    sent_by_press: Cell<Option<Instant>>,
    recalled: Option<usize>,
    stale: bool,
    shimmering: bool,
    scroll: ScrollHandle,
    rail_scroll: ScrollHandle,
    viewport: (Size<Pixels>, bool),
    opened: HashMap<Fold, bool>,
    was_open: HashMap<Fold, bool>,
    folding: HashMap<Fold, Instant>,
    heights: Rc<RefCell<HashMap<Fold, f32>>>,
    made: Instant,
    tick: Option<gpui::Task<()>>,
    title_drawn: Rc<Cell<Option<Bounds<Pixels>>>>,
    motion: Motion,
    reply_drawn: Rc<Cell<Option<Bounds<Pixels>>>>,
    sign: knot::Timed,
    sign_drawn: Rc<Cell<Option<(Knot, Option<f32>, Bounds<Pixels>)>>>,
    composer_drawn: Rc<Cell<Option<Bounds<Pixels>>>>,
    from_drawn: Rc<Cell<Option<Bounds<Pixels>>>>,
    answers_drawn: Rc<RefCell<HashMap<usize, Bounds<Pixels>>>>,
    chip_drawn: Rc<Cell<Option<Bounds<Pixels>>>>,
    ilo_drawn: Rc<RefCell<HashMap<(usize, IloButton), (Bounds<Pixels>, Instant)>>>,
    ilo_hovered: Rc<Cell<bool>>,
    ilo_keys: Option<ilo_keys::IloKeys>,
    ilo_stops: [gpui::FocusHandle; ilo_keys::MOST],
    ilo_left: Option<ilo_keys::Left>,
    ilo_words_drawn: WordsDrawn,
    ilo_links: Rc<RefCell<HashMap<usize, Bounds<Pixels>>>>,
    level_drawn: Rc<Cell<Option<Bounds<Pixels>>>>,
    model_drawn: Rc<Cell<Option<Bounds<Pixels>>>>,
    effort_drawn: Rc<Cell<Option<Bounds<Pixels>>>>,
    queued_drawn: Rc<RefCell<HashMap<(&'static str, usize), Bounds<Pixels>>>>,
    menu_open: Option<&'static str>,
    folder_drawn: Rc<Cell<Option<Bounds<Pixels>>>>,
    files_drawn: Rc<Cell<Option<Bounds<Pixels>>>>,
    pastes: crate::pastes::Pastes,
    plus: crate::plus::Plus,
    picks: crate::tab_picks::Picks,
    picks_watch: Option<gpui::Subscription>,
    reply_seen: (String, Option<gpui::Subscription>),
    row_logged: Cell<Option<(u64, &'static str)>>,
    speaker_drawn: Rc<Cell<Option<Bounds<Pixels>>>>,
    landed: Rc<Cell<Option<Bounds<Pixels>>>>,
    drawn_at: Rc<Cell<Option<Bounds<Pixels>>>>,
    drawn_standing: Cell<bool>,
    drawn_pages: Cell<Option<bool>>,
    rail_slide: Cell<Option<(bool, Instant)>>,
    rail_held: Cell<bool>,
    a11y: bool,
    spoken: Option<(usize, SharedString)>,
    answer_due: bool,
    selection: Selection,
    parsed: RefCell<HashMap<(&'static str, usize), SaidParse>>,
    parses: Cell<usize>,
    plates_drawn: Rc<RefCell<HashMap<ElementId, (Bounds<Pixels>, Bounds<Pixels>)>>>,
    #[cfg(test)]
    pub(super) rows_drawn: RowsDrawn,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(super) enum Fold {
    Trace(usize),
    Step(usize),
    Group(usize),
    Earlier(usize),
    HelperEarlier(usize),
    Helper(usize),
}

impl Shell {
    pub(in crate::shell) fn open_link(&mut self, url: &str, cx: &mut Context<Self>) {
        log!("browser: task link out");
        self.leave_task_area(cx);
        self.browser.open_page(url, cx);
    }

    pub fn talk_agent(&self) -> Option<SharedString> {
        let talk = self.talk.as_ref()?;
        (self.task_open() == Some(talk.space)).then(|| talk.agent.clone())
    }

    pub(super) fn talk_thumb(
        &self,
        tab: u64,
        cx: &gpui::App,
    ) -> Option<(Bounds<Pixels>, Option<PagePicture>)> {
        self.talk.as_ref()?.view.read(cx).thumb(tab)
    }

    #[cfg(test)]
    pub(super) fn reply_drawn(&self, cx: &gpui::App) -> Option<Bounds<Pixels>> {
        self.talk.as_ref()?.view.read(cx).reply_drawn.get()
    }

    pub(super) fn talk_in(&self, space: u64) -> Option<SharedString> {
        self.talk
            .as_ref()
            .filter(|talk| talk.space == space)
            .map(|talk| talk.agent.clone())
    }

    pub(super) fn talk_takes_space(&mut self) -> Option<u64> {
        let talk = self.talk.as_mut().filter(|talk| talk.space == 0)?;
        let card = (self.task_cards.iter()).find(|card| card.agent == talk.agent)?;
        let space = card.space;
        let known = space != 0 && self.task_spaces.iter().any(|each| each.id == space);
        known.then(|| {
            talk.space = space;
            space
        })
    }

    pub fn ask_again(&mut self, asked: SharedString, cx: &mut Context<Self>) {
        self.run(super::Command::NewTab, "start again", cx);
        self.browser.ask_again(asked, cx);
    }

    pub fn show_needed_task(&mut self, agent: SharedString, cx: &mut Context<Self>) {
        if self.talk_agent().as_ref() != Some(&agent) {
            self.show_task(agent, cx);
        }
    }

    pub fn set_kept_cards(&mut self, mut cards: Vec<Card>, cx: &mut Context<Self>) {
        if self.one_space() {
            cards.clear();
        }
        if cards != self.kept_cards {
            self.kept_cards = cards;
            cx.notify();
        }
    }

    pub fn show_task(&mut self, agent: SharedString, cx: &mut Context<Self>) {
        self.forget_closing(cx);
        self.show_started = None;
        let Some(card) = self.task_cards.iter().find(|card| card.agent == agent) else {
            return;
        };
        if self.talk_agent().as_ref() == Some(&agent) {
            return self.close_task(cx);
        }
        let left = self.talk_agent();
        let (space, replies) = (card.space, card.replies);
        let view = match self.talk.take() {
            Some(talk) if talk.agent == agent => {
                talk.view.update(cx, |view, _| {
                    view.scroll.scroll_to_bottom();
                    view.motion.reset();
                    view.drawn_pages.set(None);
                });
                talk.view
            }
            old => {
                if let Some(old) = old {
                    let typed: SharedString =
                        old.view.read(cx).reply.read(cx).text().to_string().into();
                    let pastes = old
                        .view
                        .update(cx, |view, _| std::mem::take(&mut view.pastes));
                    match typed.trim().is_empty() && pastes.is_empty() {
                        true => self.drafts.remove(&old.agent),
                        false => (self.drafts).insert(old.agent.clone(), Draft { typed, pastes }),
                    };
                    self.talk_let_go(&old.view, cx);
                }
                let colors = Self::form_colors(cx);
                let Draft {
                    typed: draft,
                    pastes,
                } = self.drafts.remove(&agent).unwrap_or_default();
                let reply = cx.new(|cx| {
                    (TextInput::new(words::REPLY, cx).follows(colors))
                        .placeholder_after_caret()
                        .multi_line(crate::tokens::command_bar::COMPOSER_ROWS as usize)
                        .with_draft(draft)
                        .keeps_pastes()
                });
                let shell = cx.weak_entity();
                let ilo_stops = std::array::from_fn(|_| cx.focus_handle());
                let selection = Selection::new(cx);
                let keys = cx.weak_entity();
                selection.on_press(move |_, cx| {
                    if let Some(shell) = keys.upgrade() {
                        shell.update(cx, |shell, cx| shell.take_keyboard(cx));
                    }
                });
                cx.new(|cx| {
                    cx.subscribe(&reply, TalkView::kept).detach();
                    TalkView {
                        shell,
                        agent: agent.clone(),
                        shown: None,
                        reply,
                        replies,
                        pictures: Vec::new(),
                        keeps_asked: Vec::new(),
                        unpictured: Vec::new(),
                        drawn: Rc::default(),
                        crashed_drawn: Rc::default(),
                        tiles: LiveTiles::new(self.browser.clone()),
                        drawn_logged: Rc::default(),
                        said_logged: RefCell::default(),
                        visited: HashSet::new(),
                        stop_logged: Rc::default(),
                        round_drawn: Rc::default(),
                        sent_by_press: Cell::new(None),
                        recalled: None,
                        stale: false,
                        shimmering: false,
                        scroll: ScrollHandle::new(),
                        rail_scroll: ScrollHandle::new(),
                        viewport: Default::default(),
                        opened: HashMap::new(),
                        was_open: HashMap::new(),
                        folding: HashMap::new(),
                        heights: Rc::default(),
                        made: Instant::now(),
                        tick: None,
                        title_drawn: Default::default(),
                        motion: Motion::default(),
                        reply_drawn: Rc::default(),
                        sign: Default::default(),
                        sign_drawn: Rc::default(),
                        composer_drawn: Rc::default(),
                        from_drawn: Rc::default(),
                        answers_drawn: Rc::default(),
                        chip_drawn: Rc::default(),
                        ilo_drawn: Rc::default(),
                        ilo_hovered: Rc::default(),
                        ilo_keys: None,
                        ilo_stops,
                        ilo_left: None,
                        ilo_words_drawn: Rc::default(),
                        ilo_links: Rc::default(),
                        level_drawn: Rc::default(),
                        model_drawn: Rc::default(),
                        effort_drawn: Rc::default(),
                        queued_drawn: Rc::default(),
                        menu_open: None,
                        folder_drawn: Rc::default(),
                        files_drawn: Rc::default(),
                        pastes,
                        plus: crate::plus::Plus::default(),
                        picks: Default::default(),
                        picks_watch: None,
                        reply_seen: (String::new(), None),
                        row_logged: Cell::default(),
                        speaker_drawn: Rc::default(),
                        landed: Rc::default(),
                        drawn_at: Rc::default(),
                        drawn_standing: Cell::default(),
                        drawn_pages: Cell::default(),
                        rail_slide: Cell::default(),
                        rail_held: Cell::default(),
                        a11y: false,
                        spoken: None,
                        answer_due: false,
                        selection,
                        parsed: RefCell::default(),
                        parses: Cell::default(),
                        plates_drawn: Rc::default(),
                        #[cfg(test)]
                        rows_drawn: Rc::default(),
                    }
                })
            }
        };
        log!("browser: task {agent} shown");
        self.talk = Some(Talk {
            agent: agent.clone(),
            space,
            view: view.clone(),
        });
        self.open_task(space, view.into(), cx);
        self.browser.show_task(agent, cx);
        self.focus_talk = true;
        if let Some(left) = left {
            self.talk_left(left, cx);
        }
        cx.notify();
    }

    pub(super) fn talk_redraw(&self, cx: &mut Context<Self>) {
        if let Some(talk) = &self.talk {
            talk.view.update(cx, |_, cx| cx.notify());
        }
    }

    pub fn set_conversation(&mut self, conversation: Option<Conversation>, cx: &mut Context<Self>) {
        let Some(talk) = &self.talk else { return };
        if self.task_shown().map(|(space, _)| space) != Some(talk.space) {
            return;
        }
        let watched = self.watched_task_page().is_some();
        let (view, browser) = (talk.view.clone(), self.browser.clone());
        let tabs = conversation.as_ref().map(|shown| &shown.tabs[..]);
        let keeps = self.keeps_pictures(tabs.unwrap_or_default(), cx);
        match view.update(cx, |view, cx| {
            view.set(conversation, watched, &*browser, &keeps, cx)
        }) {
            Some(stale) => self.stale_pictures.extend(stale),
            None => self.close_task(cx),
        }
    }

    pub(super) fn talk_answered(&mut self, cx: &mut Context<Self>) {
        if let Some(talk) = &self.talk {
            talk.view.update(cx, |view, _| view.tell_answer());
        }
    }

    pub(super) fn retake_talk_pictures(&mut self, cx: &mut Context<Self>) {
        let Some(talk) = &self.talk else { return };
        let (view, browser) = (talk.view.clone(), self.browser.clone());
        let tabs = (view.read(cx).shown.as_ref()).map(|shown| shown.tabs.clone());
        let keeps = self.keeps_pictures(&tabs.unwrap_or_default(), cx);
        let stale = view.update(cx, |view, cx| match view.shown.clone() {
            Some(shown) if view.stale => view.set(Some(shown), false, &*browser, &keeps, cx),
            _ => None,
        });
        self.stale_pictures.extend(stale.unwrap_or_default());
    }

    pub(super) fn talk_closed(&mut self, cx: &mut Context<Self>) {
        let Some(talk) = &self.talk else { return };
        let view = talk.view.clone();
        self.talk_let_go(&view, cx);
    }

    fn talk_let_go(&mut self, view: &Entity<TalkView>, cx: &mut Context<Self>) {
        let stale = view.update(cx, |view, _| view.let_go());
        self.stale_pictures.extend(stale);
    }

    pub(super) fn keep_plates(&mut self, was: &[Card]) {
        let held = |plate: &&Plate| {
            (self.task_cards.iter()).any(|card| card.kept_picture.as_ref() == Some(*plate))
        };
        let gone: Vec<_> = (was.iter().filter_map(|card| card.kept_picture.as_ref()))
            .filter(|plate| !held(plate))
            .map(|plate| plate.image.clone())
            .collect();
        self.stale_pictures.extend(gone);
    }

    pub(super) fn talk_pictured(
        &mut self,
        request: u64,
        picture: &Option<PagePicture>,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(talk) = &self.talk else { return false };
        let (agent, view) = (talk.agent.clone(), talk.view.clone());
        let asked = view.read(cx).asked(request);
        let Some(old) = view.update(cx, |view, cx| view.pictured(request, picture, cx)) else {
            return false;
        };
        self.stale_pictures.extend(old);
        if let (Some((tab, keeps)), false) = (asked, self.private) {
            match (keeps && self.keeps_picture(tab, cx), picture) {
                (false, _) => self.browser.card_pictured(agent, tab, None, cx),
                (true, Some(picture)) => {
                    let image = Some(picture.image());
                    self.browser.card_pictured(agent, tab, image, cx)
                }
                (true, None) => {}
            }
        }
        true
    }

    fn keeps_picture(&self, tab: u64, cx: &gpui::App) -> bool {
        let page = self.page(tab);
        let in_use = page.camera || page.microphone || page.sharing || page.shared;
        !self.private && !in_use && self.browser.keeps_picture(tab, &page.url, cx)
    }

    fn keeps_pictures(&self, tabs: &[(u64, SharedString)], cx: &gpui::App) -> Vec<u64> {
        (tabs.iter().map(|(tab, _)| *tab))
            .filter(|tab| self.keeps_picture(*tab, cx))
            .collect()
    }

    pub(super) fn stop_talk(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(agent) = self.talk_agent() else {
            return false;
        };
        let card = self.task_cards.iter().find(|card| card.agent == agent);
        if !card.is_some_and(|card| matches!(card.dot, Dot::Working | Dot::Waiting)) {
            return false;
        }
        log!("browser: command stop-task via conversation");
        self.browser.task(agent, TaskAction::Stop, cx);
        true
    }

    pub(super) fn leave_talk(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(agent) = self.talk_agent() else {
            return false;
        };
        log!("browser: command leave-task {agent} via conversation");
        self.close_task(cx);
        true
    }

    pub(super) fn focus_talk(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.step_ilo_keys_drawn(window, cx);
        let Some(talk) = &self.talk else { return };
        let view = talk.view.read(cx);
        let (reply, replies) = (view.reply.focus_handle(cx), view.takes_reply());
        let field_went = !replies && reply.is_focused(window);
        if field_went || self.watched_task_page().is_some() && !self.task_standing() {
            if reply.is_focused(window) {
                window.focus(&self.focus_handle, cx);
            }
        } else if std::mem::take(&mut self.focus_talk) {
            match replies {
                true => window.focus(&reply, cx),
                false => window.focus(&self.focus_handle, cx),
            }
        }
    }
}

impl TalkView {
    fn set(
        &mut self,
        conversation: Option<Conversation>,
        watched: bool,
        browser: &dyn Browser,
        keeps: &[u64],
        cx: &mut Context<Self>,
    ) -> Option<Vec<Arc<RenderImage>>> {
        let conversation = conversation.filter(|shown| shown.agent == self.agent)?;
        let moved = self.stale
            || self.shown.as_ref().is_none_or(|shown| {
                (
                    &shown.tabs,
                    shown.on,
                    shown.lines.len(),
                    steps(&shown.lines),
                ) != (
                    &conversation.tabs,
                    conversation.on,
                    conversation.lines.len(),
                    steps(&conversation.lines),
                )
            });
        let mut stale = Vec::new();
        if moved && watched {
            self.stale = true;
        } else if moved {
            self.stale = false;
            let mut pictures = Vec::new();
            self.keeps_asked.clear();
            for (tab, _) in &conversation.tabs {
                let old = self.pictures.iter_mut().find(|(each, ..)| each == tab);
                let request = next_request();
                if keeps.contains(tab) {
                    self.keeps_asked.push(request);
                }
                pictures.push((
                    *tab,
                    request,
                    old.and_then(|(_, _, picture)| picture.take()),
                ));
                browser.task_picture(*tab, request, cx);
            }
            let gone = std::mem::replace(&mut self.pictures, pictures);
            stale.extend(
                gone.into_iter()
                    .filter_map(|(_, _, picture)| Some(picture?.image())),
            );
        }
        if self.shown.as_ref() != Some(&conversation) {
            let now = Instant::now();
            self.motion.still = crate::motion::still(cx);
            if let Some(old) = self.shown.as_ref().filter(|_| self.motion.live) {
                self.motion.changed(old, &conversation, &self.opened, now);
            }
            let grew = self.shown.as_ref().is_none_or(|shown| {
                (
                    shown.lines.len(),
                    steps(&shown.lines),
                    &shown.answers,
                    &shown.open,
                    said(&shown.lines),
                ) != (
                    conversation.lines.len(),
                    steps(&conversation.lines),
                    &conversation.answers,
                    &conversation.open,
                    said(&conversation.lines),
                )
            });
            let pinned = self.at_end() || self.motion.follow.is_some();
            match follows(
                grew,
                self.shown.is_none(),
                pinned,
                self.motion.live && !crate::motion::still(cx),
            ) {
                Follows::Not => {}
                Follows::AtOnce => self.scroll.scroll_to_bottom(),
                Follows::Eased => {
                    let at = f32::from(self.scroll.offset().y);
                    self.motion.follow = Some(Follow {
                        from: at,
                        since: now,
                        set: at,
                    });
                }
            }
            if self.a11y
                && !watched
                && !crate::needs_you::notified(&conversation.agent, cx)
                && let Some(old) = &self.shown
            {
                let had = |key: usize| {
                    (old.lines.iter())
                        .any(|line| matches!(line, Line::Ilo(line) if line.key == key))
                };
                let told = |line: &IloLine| !matches!(line.kind, IloKind::YouStopped { .. });
                let came = conversation.lines.iter().rev().find_map(|line| match line {
                    Line::Ilo(line) if !had(line.key) && told(line) => Some(line),
                    _ => None,
                });
                if let Some(line) = came {
                    self.tell(ilo_spoken(line, &conversation.name).into());
                }
            }
            self.shown = Some(conversation);
            cx.notify();
        }
        if std::mem::take(&mut self.answer_due) {
            let answer = self.shown.as_ref().and_then(|shown| {
                let said = (shown.lines.iter().rev()).find_map(|line| match line {
                    Line::Said(text) => Some(text),
                    _ => None,
                })?;
                Some(words::says(&shown.name, &told_line(said)?))
            });
            if let Some(first) = answer {
                self.tell(first.into());
                cx.notify();
            }
        }
        Some(stale)
    }

    fn tell(&mut self, said: SharedString) {
        let telling = self.spoken.as_ref().map_or(0, |(telling, _)| telling + 1);
        self.spoken = Some((telling, said));
    }

    fn tell_answer(&mut self) {
        self.answer_due = self.a11y;
    }

    fn announcer(&self) -> Option<impl IntoElement + use<>> {
        let (telling, said) = self.spoken.clone().filter(|_| self.a11y)?;
        Some(
            div()
                .id(("conversation-told", telling))
                .absolute()
                .size_0()
                .role(Role::Status)
                .aria_label(said.clone())
                .aria_value(said)
                .a11y_synthetic_children(|builder| builder.parent_node().set_live(Telling::Polite)),
        )
    }

    fn at_end(&self) -> bool {
        let (offset, max) = (self.scroll.offset(), self.scroll.max_offset());
        -offset.y >= max.y - px(2.)
    }

    fn pictured(
        &mut self,
        request: u64,
        picture: &Option<PagePicture>,
        cx: &mut Context<Self>,
    ) -> Option<Vec<Arc<RenderImage>>> {
        let at_end = self.tiles.asked_at_end(request);
        let entry = self
            .pictures
            .iter_mut()
            .find(|(tab, each, _)| *each == request || (at_end == Some(*tab) && *each < request));
        let Some(entry) = entry else {
            return at_end.map(|_| picture.iter().map(PagePicture::image).collect());
        };
        entry.1 = request;
        let tab = entry.0;
        self.unpictured.retain(|each| *each != tab);
        let Some(picture) = picture else {
            if entry.2.is_none() {
                self.unpictured.push(tab);
                cx.notify();
            }
            return Some(Vec::new());
        };
        let old = entry.2.replace(picture.clone());
        cx.notify();
        Some(old.map(|old| old.image()).into_iter().collect())
    }

    fn asked(&self, request: u64) -> Option<(u64, bool)> {
        let (tab, ..) = self.pictures.iter().find(|(_, each, _)| *each == request)?;
        Some((*tab, self.keeps_asked.contains(&request)))
    }

    fn let_go(&mut self) -> Vec<Arc<RenderImage>> {
        self.tiles.let_go();
        self.ilo_keys_undrawn("area");
        self.stale = true;
        self.motion.reset();
        let pictures = std::mem::take(&mut self.pictures);
        pictures
            .into_iter()
            .filter_map(|(_, _, picture)| Some(picture?.image()))
            .collect()
    }

    fn sent(&self) -> Vec<SharedString> {
        let Some(shown) = &self.shown else {
            return Vec::new();
        };
        let replies = shown.lines.iter().filter_map(|line| match line {
            Line::You(text, _) => Some(text.clone()),
            _ => None,
        });
        (std::iter::once(shown.asked.clone()).filter(|asked| !asked.is_empty()))
            .chain(replies)
            .collect()
    }

    fn recall(&mut self, older: bool, window: &mut Window, cx: &mut Context<Self>) {
        let input = self.reply.read(cx);
        if input.composing() {
            return;
        }
        let sent = self.sent();
        let text = input.text();
        let at = match self.recalled {
            Some(at) if sent.get(at).is_some_and(|said| said == text) => Some(at),
            _ if text.is_empty() => None,
            _ => return,
        };
        let next = match (older, at) {
            (true, None) => sent.len().checked_sub(1),
            (true, Some(at)) => Some(at.saturating_sub(1)),
            (false, None) => return,
            (false, Some(at)) => Some(at + 1).filter(|next| *next < sent.len()),
        };
        if next == at {
            return;
        }
        self.recalled = next;
        let text = next
            .and_then(|at| sent.get(at).cloned())
            .unwrap_or_default();
        let caret = text.len();
        self.reply
            .update(cx, |input, cx| input.set_text(text, caret, window, cx));
    }

    fn send_reply(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.send_reply_as(false, window, cx)
    }

    fn send_reply_as(&mut self, other_way: bool, window: &mut Window, cx: &mut Context<Self>) {
        let input = self.reply.read(cx);
        if input.composing() {
            return;
        }
        let text = self.pastes.message(input.text().trim());
        let pictures = self.pastes.pictures();
        let pages = self.pastes.picked_pages();
        if text.is_empty() && pictures.is_empty() && pages.is_empty() && !self.picked() {
            return;
        }
        let tabs = self.take_picks(cx);
        self.pastes.clear();
        if let Some(field) =
            (self.reply_drawn.get()).filter(|_| !crate::motion::still(cx) && !text.is_empty())
        {
            let style = window.text_style();
            let widest = (text.lines())
                .max_by_key(|line| line.len())
                .unwrap_or_default();
            let words = (window.text_system())
                .shape_line(
                    widest.to_string().into(),
                    px(text::BODY),
                    &[style.to_run(widest.len())],
                    None,
                )
                .width;
            let width = (words + px(2. * COMPOSER_FIELD_X)).min(field.size.width);
            let from = Bounds {
                origin: field.origin,
                size: size(width, field.size.height),
            };
            let now = Instant::now();
            self.landed.set(None);
            self.motion.landing = Some(Landing {
                text: text.clone().into(),
                from,
                chip: false,
                sent: now,
                line: None,
            });
        }
        self.reply.update(cx, |input, cx| {
            input.reset(SharedString::default(), window, cx)
        });
        match follows(
            true,
            false,
            true,
            self.motion.live && !crate::motion::still(cx),
        ) {
            Follows::Eased => {
                let at = f32::from(self.scroll.offset().y);
                self.motion.follow = Some(Follow {
                    from: at,
                    since: Instant::now(),
                    set: at,
                });
            }
            _ => self.scroll.scroll_to_bottom(),
        }
        let text = text.into();
        if !pictures.is_empty() {
            self.act(TaskAction::Pictures(pictures), cx);
        }
        if !pages.is_empty() {
            self.act(TaskAction::Pages(pages), cx);
        }
        let reply = crate::agents::task::handed::Reply { text, tabs };
        self.act(
            match other_way {
                true => TaskAction::ReplyOtherWay(reply),
                false => TaskAction::Reply(reply),
            },
            cx,
        );
    }

    fn pick(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(answers) = self.shown.as_ref().map(|shown| shown.answers.clone()) else {
            return;
        };
        let Some(answer) = answers.get(index).cloned() else {
            return;
        };
        let from = self.answers_drawn.borrow().get(&index).copied();
        if let Some(from) = from.filter(|_| !crate::motion::still(cx)) {
            let now = Instant::now();
            self.landed.set(None);
            self.motion.landing = Some(Landing {
                text: answer.clone(),
                from,
                chip: true,
                sent: now,
                line: None,
            });
            self.motion.answered = Some(Answered {
                answers,
                picked: Some(index),
                at: 0,
                since: now,
            });
        }
        self.act(TaskAction::Reply(answer.into()), cx);
    }

    fn in_field(&self) -> Option<IloLine> {
        match self.shown.as_ref()?.lines.last()? {
            Line::Ilo(line) if ilo::in_field(&line.kind) => Some(line.clone()),
            _ => None,
        }
    }

    pub(super) fn takes_reply(&self) -> bool {
        self.replies && self.in_field().is_none()
    }

    fn start_again(&self, cx: &mut Context<Self>) {
        let Some(asked) = self.shown.as_ref().map(|shown| shown.asked.clone()) else {
            return;
        };
        let shell = self.shell.clone();
        cx.defer(move |cx| {
            shell
                .update(cx, |shell, cx| shell.ask_again(asked, cx))
                .ok();
        });
    }

    fn beside(&self, cx: &gpui::App) -> Option<u64> {
        let shell = self.shell.upgrade()?;
        shell.read(cx).watched_task_page().map(|(_, tab)| tab)
    }

    fn model_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(trigger), Some(menu)) = (
            self.model_drawn.get(),
            cx.try_global::<crate::menu::EntriesMenu>(),
        ) else {
            return;
        };
        let menu = menu.0.clone();
        let agent = self.agent.to_string();
        let Some(agents) = crate::agents::global(cx) else {
            return;
        };
        let Some((ids, items)) = agents.read(cx).thread_model_menu(&agent) else {
            return;
        };
        agents.update(cx, |agents, cx| agents.model_menu_opened(cx));
        let view = cx.entity().downgrade();
        let chosen: crate::text_input::Chosen = Box::new(move |closed, _, cx| {
            let action = (closed.chosen()).and_then(|item| match ids.get(item) {
                Some(ModelPick::Model(on, id)) => {
                    Some(TaskAction::PickModel(on.clone(), id.clone()))
                }
                _ => None,
            });
            let closed = |view: &mut Self, cx: &mut Context<Self>| {
                view.menu_open = None;
                cx.notify();
                if let Some(action) = action {
                    view.act(action, cx);
                }
            };
            view.update(cx, closed).ok();
        });
        self.menu_open = Some(MODEL);
        cx.notify();
        let at = point(trigger.left(), trigger.bottom() + px(CHOICES_MENU_DROP));
        menu(items, at, false, window, chosen, cx);
    }

    fn level_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(shown) = &self.shown else { return };
        let (Some(trigger), Some(menu)) = (
            self.level_drawn.get(),
            cx.try_global::<crate::menu::EntriesMenu>(),
        ) else {
            return;
        };
        let menu = menu.0.clone();
        let mut items = choices::level_entries(shown.tier);
        items.push(MenuEntry::line());
        items.push(MenuEntry::named(super::empty::composer::SETTINGS, true));
        let settings = items.len() - 1;
        let view = cx.entity().downgrade();
        let chosen: crate::text_input::Chosen = Box::new(move |closed, _, cx| {
            let picked = closed.chosen();
            if picked == Some(settings) {
                let shell = view.upgrade().map(|view| view.read(cx).shell.clone());
                if let Some(shell) = shell {
                    shell
                        .update(cx, |shell, cx| shell.browser.agent_access(cx))
                        .ok();
                }
            }
            let action = match picked {
                Some(item) => Tier::ALL.get(item).map(|tier| TaskAction::PickTier(*tier)),
                None => None,
            };
            let closed = |view: &mut Self, cx: &mut Context<Self>| {
                view.menu_open = None;
                cx.notify();
                if let Some(action) = action {
                    view.act(action, cx);
                }
            };
            view.update(cx, closed).ok();
        });
        self.menu_open = Some(LEVEL);
        cx.notify();
        let at = point(trigger.left(), trigger.bottom() + px(CHOICES_MENU_DROP));
        menu(items, at, false, window, chosen, cx);
    }

    fn effort_said(&self) -> Option<SharedString> {
        let (levels, default, picked) = self.shown.as_ref()?.effort.as_ref()?;
        Some(crate::command_bar::effort_words(levels, *default, *picked).into())
    }

    fn effort_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((levels, default, picked)) =
            (self.shown.as_ref()).and_then(|shown| shown.effort.clone())
        else {
            return;
        };
        let (Some(trigger), Some(menu)) = (
            self.effort_drawn.get(),
            cx.try_global::<crate::menu::EntriesMenu>(),
        ) else {
            return;
        };
        let menu = menu.0.clone();
        let (picks, items) = crate::command_bar::effort_choices(&levels, default, picked);
        let view = cx.entity().downgrade();
        let chosen: crate::text_input::Chosen = Box::new(move |closed, _, cx| {
            let action = (closed.chosen())
                .and_then(|item| picks.get(item).copied())
                .map(|level| TaskAction::PickEffort(level.map(str::to_string)));
            let closed = |view: &mut Self, cx: &mut Context<Self>| {
                view.menu_open = None;
                cx.notify();
                if let Some(action) = action {
                    view.act(action, cx);
                }
            };
            view.update(cx, closed).ok();
        });
        self.menu_open = Some(EFFORT);
        cx.notify();
        let at = point(trigger.left(), trigger.bottom() + px(CHOICES_MENU_DROP));
        menu(items, at, false, window, chosen, cx);
    }

    fn act(&self, action: TaskAction, cx: &mut Context<Self>) {
        let agent = self.agent.clone();
        self.shell
            .update(cx, |shell, cx| shell.browser.task(agent, action, cx))
            .ok();
    }

    fn thumb(&self, tab: u64) -> Option<(Bounds<Pixels>, Option<PagePicture>)> {
        let drawn = self.drawn.borrow();
        let (_, from) = drawn.iter().find(|(each, _)| *each == tab)?;
        let picture = (self.pictures.iter().find(|(each, ..)| *each == tab))
            .and_then(|(_, _, picture)| picture.clone());
        Some((*from, picture))
    }

    pub(super) fn show_page(&mut self, tab: u64, cx: &mut Context<Self>) {
        log!("browser: task link {tab}");
        let standing = (self.shell.upgrade()).is_some_and(|shell| shell.read(cx).task_standing());
        match standing {
            true => self.stand(tab, cx),
            false => self.watch(tab, cx),
        }
    }

    fn watch(&mut self, tab: u64, cx: &mut Context<Self>) {
        let from = self
            .drawn
            .borrow()
            .iter()
            .find(|(each, _)| *each == tab)
            .map(|(_, at)| *at);
        let Some(from) = from else { return };
        let picture = (self.pictures.iter().find(|(each, ..)| *each == tab))
            .and_then(|(_, _, picture)| picture.clone());
        log!("browser: task {} page {tab}", self.agent);
        let tiles = Some(self.tiles.clone());
        self.shell
            .update(cx, |shell, cx| {
                shell.watch_task_page_from(tab, from, picture, false, tiles, cx)
            })
            .ok();
    }

    fn stand(&mut self, tab: u64, cx: &mut Context<Self>) {
        let picture = (self.pictures.iter().find(|(each, ..)| *each == tab))
            .and_then(|(_, _, picture)| picture.clone());
        log!("browser: task {} page {tab}", self.agent);
        let tiles = Some(self.tiles.clone());
        self.shell
            .update(cx, |shell, cx| {
                shell.stand_on_task_page(tab, picture, tiles, cx)
            })
            .ok();
    }

    pub(super) fn is_open(&self, fold: Fold, running: bool) -> bool {
        self.opened.get(&fold).copied().unwrap_or(running)
    }

    pub(super) fn toggle(&mut self, fold: Fold, running: bool, cx: &mut Context<Self>) {
        let open = self.is_open(fold, running);
        self.opened.insert(fold, !open);
        cx.notify();
    }

    fn settle_folds(&mut self, now: Instant, still: bool) {
        let Some(shown) = &self.shown else { return };
        let mut folds = Vec::new();
        for line in &shown.lines {
            let steps: Vec<&TraceStep> = match line {
                Line::Trace(trace) => {
                    folds.push((
                        Fold::Trace(trace.key),
                        self.is_open(Fold::Trace(trace.key), trace.running),
                    ));
                    (trace.items.iter())
                        .filter_map(|item| match item {
                            TraceItem::Step(step) | TraceItem::Helper { step, .. } => Some(step),
                            TraceItem::Said(_) | TraceItem::Thinking => None,
                        })
                        .collect()
                }
                Line::Step(step) => vec![step],
                _ => continue,
            };
            for step in steps {
                let steps = match &step.opens {
                    Opens::Steps(steps) => {
                        folds.push((
                            Fold::Group(step.key),
                            self.is_open(Fold::Group(step.key), false),
                        ));
                        steps.as_slice()
                    }
                    _ => std::slice::from_ref(step),
                };
                for step in steps.iter().filter(|step| step.opens != Opens::Nothing) {
                    folds.push((
                        Fold::Step(step.key),
                        self.is_open(Fold::Step(step.key), false),
                    ));
                }
            }
        }
        for (fold, open) in folds {
            let was = self.was_open.insert(fold, open);
            if was.is_some_and(|was| was != open) && !still {
                self.folding.insert(fold, now);
            }
        }
        self.folding
            .retain(|_, since| row_spring((now - *since).as_secs_f32()).is_some());
    }

    fn unfolding(
        &self,
        fold: Fold,
        open: bool,
        content: gpui::Div,
        look: &Look,
    ) -> Option<gpui::AnyElement> {
        let now = look.now;
        let ended = match fold {
            Fold::Trace(key) if !open && !look.still => self.motion.folded(key),
            _ => None,
        };
        let done =
            (self.folding.get(&fold)).and_then(|since| row_spring((now - *since).as_secs_f32()));
        if !open && done.is_none() && ended.is_none() {
            return None;
        }
        let heights = self.heights.clone();
        let measure = canvas(
            move |bounds, _, _| {
                _ = heights
                    .borrow_mut()
                    .insert(fold, f32::from(bounds.size.height))
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full();
        let content = content.relative().flex_none().child(measure);
        if let Some(since) = ended {
            let full = self.heights.borrow().get(&fold).copied().unwrap_or(0.);
            let left = full * (1. - eased(since, now, HEIGHT));
            let fade = 1. - linear(since, now, STEPS_FADE);
            let folding = div()
                .flex_none()
                .h(px(left.max(0.)))
                .overflow_hidden()
                .opacity(fade);
            return Some(folding.child(content).into_any_element());
        }
        let Some(done) = done else {
            return Some(content.into_any_element());
        };
        let full = self.heights.borrow().get(&fold).copied().unwrap_or(0.);
        let height = if open {
            full * done
        } else {
            full * (1. - done)
        };
        Some(
            div()
                .flex_none()
                .h(px(height.max(0.)))
                .overflow_hidden()
                .child(content)
                .into_any_element(),
        )
    }

    fn header(&self, look: &Look, strength: Option<f32>, cx: &mut Context<Self>) -> gpui::Div {
        let shown = self.shown.as_ref();
        let palette = look.palette;
        let title = shown.map(|shown| shown.title.clone()).unwrap_or_default();
        let about = shown.map(|shown| shown.about.clone()).unwrap_or_default();
        let status = motion::status(&about).to_string();
        let runs = about[..about.len() - status.len()].to_string();
        let about = div()
            .flex()
            .child(div().min_w_0().truncate().child(runs))
            .child(rolled(status.into(), self.motion.status(), META_LINE, look));
        let stop = (!self.replies).then(|| self.stop(look, cx)).flatten();
        let words = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .relative()
                    .truncate()
                    .text_size(px(TITLE_SIZE))
                    .line_height(px(TITLE_LINE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(palette.text(TITLE))
                    .children(noted(|| "title header".into()))
                    .child(title)
                    .children(self.title_place()),
            )
            .child(
                div()
                    .mt(px(META_GAP))
                    .min_w_0()
                    .whitespace_nowrap()
                    .text_size(px(text::BODY))
                    .line_height(px(META_LINE))
                    .text_color(palette.gray(TRACE_INK))
                    .child(about),
            );
        let words = div()
            .flex_1()
            .min_w_0()
            .flex()
            .items_start()
            .gap(px(GLYPH_GAP))
            .children(self.title_knot(look, TITLE_LINE, strength))
            .child(words);
        div()
            .flex_none()
            .mb(px(HEADER_BOTTOM))
            .flex()
            .items_center()
            .gap(px(BUBBLE_X))
            .child(words)
            .children(stop)
    }

    fn title_place(&self) -> Option<gpui::Canvas<()>> {
        let drawn = self.title_drawn.clone();
        crate::draws_logged().then(|| {
            canvas(move |bounds, _, _| drawn.set(Some(bounds)), |_, _, _, _| {})
                .absolute()
                .size_full()
        })
    }

    fn panel_head(&self, look: &Look, strength: Option<f32>, cx: &mut Context<Self>) -> gpui::Div {
        let palette = look.palette;
        let shown = self.shown.as_ref();
        let title = shown.map(|shown| shown.title.clone()).unwrap_or_default();
        let tabs = shown.map_or_else(Vec::new, |shown| shown.tabs.clone());
        let on = self.beside(cx);
        let plate = match palette.tone {
            Tone::Dark => panel::PAGE_PLATE,
            Tone::Light => panel::LIGHT_PAGE_PLATE,
        };
        let speaker = self.speaker(on, look, cx);
        let shell = self.shell.upgrade();
        let pages = tabs.into_iter().map(|(tab, site)| {
            let row = (shell.as_ref()).and_then(|shell| shell.read(cx).tabs.get(&tab).cloned());
            let name = (row.as_ref().map(|row| row.title.clone()))
                .filter(|title| !title.is_empty())
                .unwrap_or(site);
            let icon = match row.and_then(|row| row.favicon) {
                Some(image) => img(image).size(px(panel::PAGE_ICON)).into_any_element(),
                None => svg()
                    .path(PAGE_GLYPH)
                    .size(px(panel::PAGE_ICON))
                    .text_color(palette.text(SECONDARY))
                    .into_any_element(),
            };
            let shown = on == Some(tab);
            div()
                .id(("conversation-panel-page", tab))
                .when(look.a11y, |page| page.role(Role::Button).aria_label(name))
                .flex_none()
                .size(px(panel::PAGE))
                .rounded(px(panel::PAGE_RADIUS))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .when(shown, |page| page.bg(rgba(plate)))
                .when(!shown && !self.visited.contains(&tab), |page| {
                    page.opacity(panel::UNVISITED)
                })
                .child(icon)
                .on_click(cx.listener(move |view, _, _, cx| view.stand(tab, cx)))
        });
        let name = shown.map(|shown| shown.name.clone()).unwrap_or_default();
        let drawn = self.from_drawn.clone();
        let from = (!self.replies).then(|| {
            div()
                .relative()
                .mt(px(panel::FROM_GAP))
                .h(px(FROM_LINE))
                .flex()
                .items_center()
                .gap(px(panel::FROM_NAME_GAP))
                .children(crate::draws_logged().then(|| {
                    canvas(move |bounds, _, _| drawn.set(Some(bounds)), |_, _, _, _| {})
                        .absolute()
                        .size_full()
                }))
                .child(super::task_cards::from_mark(&palette))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_size(px(text::SMALL))
                        .line_height(px(FROM_LINE))
                        .text_color(answer_text_3(&palette))
                        .child(name),
                )
        });
        div()
            .flex_none()
            .w_full()
            .h(px(panel::HEAD))
            .pl(px(panel::HEAD_LEFT))
            .pr(px(panel::HEAD_RIGHT))
            .flex()
            .items_center()
            .gap(px(panel::HEAD_GAP))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_start()
                    .gap(px(GLYPH_GAP))
                    .children(
                        (self.replies)
                            .then(|| self.title_knot(look, panel::TITLE_LINE, strength))
                            .flatten(),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .relative()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(text::BODY))
                                    .line_height(px(panel::TITLE_LINE))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(palette.text(TITLE))
                                    .children(noted(|| "title header".into()))
                                    .child(title)
                                    .children(self.title_place()),
                            )
                            .children(from),
                    ),
            )
            .children(speaker)
            .child(
                div()
                    .flex_none()
                    .flex()
                    .gap(px(panel::PAGES_GAP))
                    .children(pages),
            )
    }

    fn speaker(
        &self,
        on: Option<u64>,
        look: &Look,
        cx: &mut Context<Self>,
    ) -> Option<gpui::Stateful<gpui::Div>> {
        let tab = on?;
        let page = self.shell.upgrade()?.read(cx).page(tab);
        (page.audible || page.muted).then_some(())?;
        let palette = look.palette;
        let drawn = self.speaker_drawn.clone();
        Some(
            div()
                .id("conversation-speaker")
                .relative()
                .children(crate::draws_logged().then(|| {
                    canvas(move |bounds, _, _| drawn.set(Some(bounds)), |_, _, _, _| {})
                        .absolute()
                        .size_full()
                }))
                .when(look.a11y, |speaker| {
                    let said = if page.muted { "Unmute" } else { "Mute" };
                    speaker.role(Role::Button).aria_label(said)
                })
                .flex_none()
                .size(px(panel::PAGE))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .child(
                    svg()
                        .path(super::rows::speaker_glyph(page.muted))
                        .size(px(panel::SPEAKER))
                        .text_color(palette.glyph(ICON_INK)),
                )
                .on_click(cx.listener(move |view, _, _, cx| {
                    view.shell
                        .update(cx, |shell, cx| shell.toggle_mute(tab, cx))
                        .ok();
                })),
        )
    }

    pub(super) fn page_row_for(&self, on: u64, open: Option<String>) -> PageRow {
        let Some(shown) = self.shown.as_ref() else {
            return PageRow::default();
        };
        let back = shown.handed.contains(&on);
        if self.replies && self.in_field().is_some() {
            return PageRow {
                case: open.map(|open| RowCase::Ended(open.into())),
                stop: false,
                back,
            };
        }
        let case = match &shown.live {
            Live::Working if shown.stoppable && shown.on == Some(on) => {
                under_way(&shown.lines).map(|step| RowCase::Working(step.title.clone()))
            }
            _ => None,
        };
        PageRow {
            case: case.or_else(|| open.map(|open| RowCase::Ended(open.into()))),
            stop: !self.replies && shown.stoppable,
            back,
        }
    }

    fn page_row(&self, look: &Look, cx: &mut Context<Self>) -> Option<gpui::Div> {
        let on = self.beside(cx)?;
        let shell = self.shell.upgrade()?;
        let row = self.page_row_for(on, shell.read(cx).task_strip_open(on));
        let case = match &row.case {
            Some(RowCase::Working(_)) => "working",
            Some(RowCase::Ended(_)) => "ended",
            None if row.back && !row.stop => "back",
            None => "stop",
        };
        let logged = (row != PageRow::default()).then_some((on, case));
        if self.row_logged.replace(logged) != logged
            && let Some((on, case)) = logged
        {
            log!("browser: page row {on} {case}");
        }
        logged?;
        let palette = look.palette;
        let ring = matches!(row.case, Some(RowCase::Working(_))).then(|| {
            ring::ring(
                STEP_RING,
                STEP_RING_STROKE,
                self.turned(look, cx),
                palette.text(RING_TRACK),
                palette.text(TITLE),
            )
        });
        let said = (row.case.as_ref()).and_then(|case| case.said().cloned());
        let words = said.clone().map(|said| {
            div()
                .id("conversation-page-words")
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(panel::LIVE))
                .line_height(px(panel::LIVE_LINE))
                .text_color(palette.gray(TRACE_INK))
                .child(said)
        });
        let button = match &row.case {
            Some(RowCase::Ended(open)) => {
                let told = open_told(on, shell.read(cx).task_list.strip_open.clone());
                let click = cx.listener(move |view, _, _, cx| {
                    view.shell
                        .update(cx, |shell, cx| {
                            let (Some(agent), from) =
                                (shell.task_strip_agent(), shell.task_list.strip_open.get())
                            else {
                                return;
                            };
                            log!("browser: command open-task-pages via page row");
                            shell.open_task_pages(agent, Some(on), from, cx);
                        })
                        .ok();
                });
                let button = held_button(palette, "conversation-open", open.clone(), false)
                    .relative()
                    .child(
                        canvas(move |bounds, _, _| told(bounds), |_, _, _, _| {})
                            .absolute()
                            .top_0()
                            .left_0()
                            .size_full(),
                    )
                    .on_click(click);
                Some((StripStop::Open, open.clone(), button))
            }
            _ => None,
        };
        let stop = row.stop.then(|| {
            let form = Composer::of(true).row;
            let go: Box<dyn Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App)> =
                Box::new(cx.listener(|view, _, _, cx| {
                    view.shell.update(cx, |shell, cx| shell.stop_talk(cx)).ok();
                }));
            let told: Box<dyn Fn(Bounds<Pixels>)> = Box::new(stop_told(self.stop_logged.clone()));
            choices::round_button(
                form,
                self.inks(look),
                false,
                (
                    "conversation-row-stop",
                    words::STOP.into(),
                    choices::Round::Stop,
                    go,
                ),
                Some(told),
            )
        });
        let back = row
            .back
            .then(|| self.way_back_of(("conversation-way-back", on), on, look, cx));
        let shell = shell.read(cx);
        let words = words.map(|words| {
            shell.strip_stop(
                words,
                StripStop::Page,
                said.unwrap_or_default(),
                panel::PAGE_RADIUS,
            )
        });
        let button = button
            .map(|(stop, label, button)| shell.strip_stop(button, stop, label, HELD_BUTTON_RADIUS));
        let back = back.map(|back| {
            shell.strip_stop(
                back,
                StripStop::Return,
                words::RETURN_TAB.into(),
                panel::WAY_BACK_RADIUS,
            )
        });
        let stop = stop.map(|stop| {
            shell.strip_stop(
                stop,
                StripStop::Stop,
                words::STOP.into(),
                panel::COMPOSER_ROUND / 2.,
            )
        });
        let spring = words.is_none().then(|| div().flex_1());
        Some(
            div()
                .flex_none()
                .w_full()
                .h(px(panel::ROW))
                .mb(px(panel::FOOT_GAP))
                .pl(px(panel::ROW_LEFT))
                .flex()
                .items_center()
                .gap(px(panel::ROW_GAP))
                .children(ring)
                .children(words)
                .children(spring)
                .children(button)
                .children(back)
                .children(stop),
        )
    }

    fn way_back_of(
        &self,
        id: impl Into<ElementId>,
        tab: u64,
        look: &Look,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let view = cx.entity().downgrade();
        let shell = self.shell.clone();
        way_back(
            look.palette,
            look.a11y,
            id,
            move |cx| {
                log!("browser: command return-tab via way back");
                (view.update(cx, |view, cx| view.act(TaskAction::ReturnTab(tab), cx))).ok();
            },
            move |at, cx| {
                (shell.update(cx, |shell, cx| {
                    let tip = at.map(|at| {
                        let tip = crate::tooltip::Tip::named(words::RETURN_TAB.into());
                        (tip, crate::tooltip::Anchor::under(at, shell.viewport))
                    });
                    shell.hover_tip(tip, cx);
                }))
                .ok();
            },
        )
    }

    fn inks(&self, look: &Look) -> choices::Inks {
        let palette = look.palette;
        choices::Inks {
            light: palette.tone == Tone::Light,
            text: palette.text(TITLE),
            dim: palette.gray(SECONDARY),
            plate: palette.plate(BAR_CHIP),
            primary: primary(palette).0,
            on_primary: primary(palette).1,
        }
    }

    fn stop(&self, look: &Look, cx: &mut Context<Self>) -> Option<gpui::Stateful<gpui::Div>> {
        let palette = look.palette;
        let stoppable = (self.shown.as_ref()).is_some_and(|shown| shown.stoppable);
        let opacity = self.motion.stop(stoppable, look.now);
        (opacity > 0.).then(|| {
            let chip = page_chip(palette, "conversation-stop", words::STOP, Some(stop_keys()))
                .opacity(opacity);
            match stoppable {
                true => {
                    let told = stop_told(self.stop_logged.clone());
                    let at = canvas(move |bounds, _, _| told(bounds), |_, _, _, _| {})
                        .absolute()
                        .size_full();
                    chip.relative()
                        .child(at)
                        .on_click(cx.listener(|view, _, _, cx| {
                            view.shell.update(cx, |shell, cx| shell.stop_talk(cx)).ok();
                        }))
                }
                false => chip,
            }
        })
    }

    fn rail(&self, across: bool, look: &Look, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        self.drawn.borrow_mut().clear();
        self.crashed_drawn.borrow_mut().clear();
        let palette = look.palette;
        let tabs = (self.shown.as_ref()).map_or_else(Vec::new, |shown| shown.tabs.clone());
        let high = RAIL_WIDTH * PICTURE_HEIGHT / PICTURE_WIDTH;
        let shell = self.shell.upgrade();
        let tiles = tabs.iter().enumerate().map(|(index, (tab, site))| {
            let tab = *tab;
            let opacity = match self.motion.came(Key::Picture(tab)) {
                Some(since) if !look.still => eased(since, look.now, RISE),
                _ => 1.,
            };
            let image = (self.pictures.iter().find(|(each, ..)| *each == tab))
                .and_then(|(_, _, picture)| picture.as_ref().map(PagePicture::image));
            let (title, favicon, page, mark) = match (&shell, &self.shown) {
                (Some(shell), Some(shown)) => {
                    let shell = shell.read(cx);
                    let row = shell.tabs.get(&tab);
                    let title = (row.map(|row| row.title.clone()))
                        .filter(|title| !title.is_empty())
                        .unwrap_or_else(|| site.clone());
                    let favicon = row.and_then(|row| row.favicon.clone());
                    let card = shell
                        .task_cards
                        .iter()
                        .find(|card| card.agent == shown.agent);
                    let mark = card.map(|card| shell.page_mark(card, tab));
                    (title, favicon, shell.page(tab).clone(), mark)
                }
                _ => (site.clone(), None, Page::default(), None),
            };
            let said = mark.map(|mark| mark.word);
            let acting = mark.is_some_and(|mark| mark.outline);
            let pictured = image.is_some();
            let crashed = page.trouble == Trouble::Crashed;
            let (drawn, logged) = (self.drawn.clone(), self.drawn_logged.clone());
            let paint = canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    drawn.borrow_mut().push((tab, bounds));
                    if logged.borrow_mut().insert(tab, bounds) != Some(bounds) {
                        log!(
                            "browser: task picture {tab} at {:.0} {:.0} {:.0} {:.0}",
                            f32::from(bounds.origin.x),
                            f32::from(bounds.origin.y),
                            f32::from(bounds.size.width),
                            f32::from(bounds.size.height)
                        );
                    }
                    if let Some(image) = image {
                        let shape = Bounds::new(bounds.origin, size(bounds.size.width, px(high)));
                        let corners = Corners {
                            bottom_left: px(TILE_RADIUS),
                            bottom_right: px(TILE_RADIUS),
                            ..Corners::default()
                        };
                        window
                            .paint_image(bounds, shape, corners, image, 0, false)
                            .ok();
                    }
                },
            )
            .absolute()
            .size_full();
            let icon = |size: f32| {
                let favicon = favicon.clone();
                div().flex_none().size(px(size)).child(match favicon {
                    Some(image) => img(image).size_full().into_any_element(),
                    None => svg()
                        .path("icons/globe.svg")
                        .size_full()
                        .text_color(palette.text(SECONDARY))
                        .into_any_element(),
                })
            };
            let blank = (!pictured && !crashed).then(|| {
                div()
                    .absolute()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon(PICTURE_EMPTY_GLYPH))
            });
            let picture = div()
                .relative()
                .w_full()
                .h(px(TILE_PICTURE))
                .overflow_hidden()
                .children(blank)
                .child(paint)
                .when(crashed, |picture| {
                    let glyph_drawn = self.crashed_drawn.clone();
                    let wash = Hsla {
                        a: PICTURE_CRASHED_WASH,
                        ..Hsla::from(palette.page)
                    };
                    picture.child(
                        div()
                            .absolute()
                            .size_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .when(pictured, |over| over.bg(wash))
                            .child(
                                div()
                                    .relative()
                                    .flex_none()
                                    .size(px(FAVICON_DRAWN))
                                    .children(crate::draws_logged().then(|| {
                                        canvas(
                                            |_, _, _| {},
                                            move |bounds, _, _, _| {
                                                glyph_drawn.borrow_mut().push((tab, bounds))
                                            },
                                        )
                                        .absolute()
                                        .size_full()
                                    }))
                                    .child(
                                        svg()
                                            .path(super::trouble::CARD_GLYPH)
                                            .size_full()
                                            .text_color(palette.text(SECONDARY)),
                                    ),
                            ),
                    )
                });
            let sound = page.audible.then(|| {
                let shell = self.shell.clone();
                div()
                    .id(("conversation-page-sound", tab))
                    .flex_none()
                    .child(
                        svg()
                            .path(super::rows::speaker_glyph(page.muted))
                            .size(px(RAIL_FAVICON))
                            .text_color(palette.text(SECONDARY)),
                    )
                    .on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        shell
                            .update(cx, |shell, cx| shell.toggle_mute(tab, cx))
                            .ok();
                    })
                    .when(look.behind, |sound| sound.relative().child(unpressed()))
            });
            let word = said.map_or("", PageWord::label);
            let says = if crashed { "" } else { word };
            let was = (self.said_logged.borrow_mut()).insert(tab, (says, word));
            if was != Some((says, word)) {
                log!("browser: task picture {tab} says {says}");
                let turned = was.is_none_or(|(_, before)| before != word);
                if said == Some(PageWord::NeedsYou) && turned {
                    self.rail_scroll.scroll_to_item(index);
                    let shell = self.shell.clone();
                    cx.defer(move |cx| {
                        shell
                            .update(cx, |shell, cx| shell.open_needing_page(tab, cx))
                            .ok();
                    });
                }
            }
            let ring = acting.then(|| {
                let turned = match (&shell, said) {
                    (Some(shell), Some(PageWord::Working)) => {
                        let shell = shell.clone();
                        let turned = (shell.read(cx).breath).turned(LOOP_PERIOD, look.now);
                        cx.defer(move |cx| shell.update(cx, |shell, cx| shell.breath.arm(cx)));
                        turned
                    }
                    _ => 0.,
                };
                ring::ring(
                    TILE_RING,
                    TILE_RING_STROKE,
                    turned,
                    palette.text(RING_TRACK),
                    palette.text(TITLE),
                )
            });
            let word = (said.filter(|said| !crashed && !said.label().is_empty())).map(|said| {
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(SITE_GAP))
                    .text_size(px(RAIL_WORD))
                    .line_height(px(RAIL_WORD_LINE))
                    .text_color(match said {
                        _ if acting => palette.text(TITLE),
                        PageWord::NeedsYou => palette.text(TITLE),
                        _ => palette.gray(STATUS),
                    })
                    .children(ring)
                    .child(said.label())
            });
            let handed = (self.shown.as_ref()).is_some_and(|shown| shown.handed.contains(&tab));
            let back = handed
                .then(|| self.way_back_of(("conversation-tile-way-back", tab), tab, look, cx));
            let spoken = look.a11y.then(|| {
                let mut said = vec![title.to_string()];
                said.extend(crashed.then(|| super::trouble::STOPPED.to_string()));
                said.extend(handed.then(|| words::YOUR_TAB.to_string()));
                said.join(", ")
            });
            let spoken = spoken.filter(|_| crashed || handed);
            let head = div()
                .flex_none()
                .h(px(RAIL_HEAD))
                .w_full()
                .pl(px(RAIL_HEAD_X))
                .pr(px(if handed {
                    panel::WAY_BACK_HEAD_RIGHT
                } else {
                    RAIL_HEAD_X
                }))
                .flex()
                .items_center()
                .gap(px(RAIL_HEAD_GAP))
                .child(icon(RAIL_FAVICON))
                .children(sound)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(RAIL_TITLE))
                        .line_height(px(RAIL_TITLE_LINE))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(palette.text(TITLE))
                        .child(title),
                )
                .children(word)
                .children(back)
                .child(self.tile_more(tab, look, cx));
            let (fill, line) = match palette.tone {
                Tone::Dark => (TILE_FILL, if acting { TILE_LINE_ON } else { TILE_LINE }),
                Tone::Light => (
                    LIGHT_TILE_FILL,
                    if acting {
                        LIGHT_TILE_LINE_ON
                    } else {
                        LIGHT_TILE_LINE
                    },
                ),
            };
            div()
                .id(("conversation-page", tab))
                .relative()
                .flex_none()
                .w(px(RAIL_WIDTH))
                .rounded(px(TILE_RADIUS))
                .bg(rgba(fill))
                .overflow_hidden()
                .flex()
                .flex_col()
                .opacity(opacity)
                .cursor_pointer()
                .when_some(spoken, |tile, spoken| {
                    tile.role(Role::Button).aria_label(spoken)
                })
                .child(head)
                .child(picture)
                .child(
                    div()
                        .absolute()
                        .size_full()
                        .rounded(px(TILE_RADIUS))
                        .border(px(HAIRLINE))
                        .border_color(rgba(line)),
                )
                .group(TILE_GROUP)
                .on_click(cx.listener(move |view, _, _, cx| view.watch(tab, cx)))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |view, event: &gpui::MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        view.tile_menu(tab, event.position, cx)
                    }),
                )
        });
        let rail = div()
            .id("conversation-pages")
            .flex()
            .gap(px(RAIL_GAP))
            .track_scroll(&self.rail_scroll)
            .children(tiles);
        match across {
            true => rail.w_full().overflow_x_scroll(),
            false => rail.size_full().flex_col().overflow_y_scroll(),
        }
    }

    fn tile_more(
        &self,
        tab: u64,
        look: &Look,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let palette = look.palette;
        div()
            .id(("conversation-page-more", tab))
            .flex_none()
            .size(px(SPACE_MORE))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(NAV_RADIUS))
            .opacity(0.)
            .group_hover(TILE_GROUP, |style| style.opacity(1.))
            .hover(|style| style.bg(palette.plate(CLOSE_HOVERED)))
            .when(look.a11y, |more| more.button_named(MORE).opens_menu())
            .child(
                svg()
                    .path("icons/ellipsis.svg")
                    .size(px(URL_BUTTON_GLYPH))
                    .text_color(palette.text(SECONDARY)),
            )
            .on_click(cx.listener(move |view, _, window, cx| {
                cx.stop_propagation();
                view.tile_menu(tab, window.mouse_position(), cx)
            }))
    }

    fn tile_menu(&mut self, tab: u64, at: gpui::Point<Pixels>, cx: &mut Context<Self>) {
        let agent = self.agent.clone();
        let keep: MenuAction =
            Box::new(move |shell, cx| shell.browser.task(agent, TaskAction::KeepAsMyTab(tab), cx));
        let items = vec![(MenuEntry::new(KEEP_AS_MY_TAB, true), keep)];
        (self.shell)
            .update(cx, |shell, cx| shell.show_menu(items, at, None, cx))
            .ok();
    }

    #[allow(clippy::too_many_arguments)]
    fn said(
        &self,
        name: &'static str,
        number: usize,
        text: &SharedString,
        runs: &[Run],
        writing: bool,
        look: &Look,
        cx: &gpui::App,
    ) -> gpui::Div {
        let mut column = div().flex().flex_col();
        let mut items = false;
        let group = group(&(name, number));
        let mut piece = 0;
        let mut next = || {
            piece += 1;
            piece - 1
        };
        for (index, said) in self.parsed(name, number, text, writing).iter().enumerate() {
            let fading = motion::fading(runs, index, said.chars, look.now);
            let (item, block) = match &said.block {
                Block::Paragraph(text) => (false, self.inline(group, next(), text, &fading, look)),
                Block::Heading { level, text } => {
                    let (size, line) = match level {
                        1 => (text::HEADING, TITLE_LINE),
                        2 => (text::TITLE, TEXT_LINE),
                        _ => (TEXT, TEXT_LINE),
                    };
                    let heading = div()
                        .text_size(px(size))
                        .line_height(px(line))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(self.inline(group, next(), text, &fading, look));
                    (false, heading.into_any_element())
                }
                Block::Item {
                    depth,
                    marker,
                    text,
                } => {
                    let marker_opacity = fading
                        .first()
                        .filter(|(range, _)| range.start == 0)
                        .map_or(1., |(_, alpha)| *alpha);
                    let item = div()
                        .flex()
                        .pl(px(*depth as f32 * LIST_MARKER))
                        .child(
                            div()
                                .flex_none()
                                .w(px(LIST_MARKER))
                                .opacity(marker_opacity)
                                .child(marker.clone()),
                        )
                        .child(div().flex_1().min_w_0().child(self.inline(
                            group,
                            next(),
                            text,
                            &fading,
                            look,
                        )));
                    (true, item.into_any_element())
                }
                Block::Code(text) => {
                    let code = div()
                        .rounded(px(crate::tokens::radius::CONTROL))
                        .bg(look.palette.plate(CODE_FILL))
                        .py(px(CODE_PAD[0]))
                        .px(px(CODE_PAD[1]))
                        .font_family(mono(cx))
                        .child(self.inline(group, next(), text, &fading, look));
                    (false, code.into_any_element())
                }
                Block::Table { head, rows } => {
                    let rule = look.palette.text(TABLE_RULE);
                    let columns = head.len().max(1);
                    let mut at = 0;
                    let cells = (head.iter().map(|cell| (true, cell)))
                        .chain(rows.iter().flatten().map(|cell| (false, cell)))
                        .enumerate()
                        .map(|(count, (head, cell))| {
                            let length = cell.text.chars().count();
                            let fading = part(&fading, at, length);
                            at += length;
                            let joins = match (count + 1) % columns {
                                0 => "\n",
                                _ => "\t",
                            };
                            let words =
                                self.inline_joined(group, next(), cell, &fading, joins, look);
                            div()
                                .min_w_0()
                                .py(px(CELL_PAD[0]))
                                .px(px(CELL_PAD[1]))
                                .border_b(px(HAIRLINE))
                                .border_color(rule)
                                .when(head, |cell| cell.font_weight(FontWeight::SEMIBOLD))
                                .child(words)
                        });
                    let table = div().grid().grid_cols(columns as u16).children(cells);
                    (false, table.into_any_element())
                }
            };
            let gap = match (index, item && items) {
                (0, _) => 0.,
                (_, true) => ITEM_GAP,
                _ => PARAGRAPH_GAP,
            };
            column = column.child(div().mt(px(gap)).child(block));
            items = item;
        }
        column
    }

    fn parsed(
        &self,
        name: &'static str,
        number: usize,
        text: &SharedString,
        writing: bool,
    ) -> Rc<Vec<Rc<SaidBlock>>> {
        let mut parsed = self.parsed.borrow_mut();
        let parse = parsed.entry((name, number)).or_default();
        if parse.source != *text || parse.writing != writing {
            self.parses.set(self.parses.get() + 1);
            parse.update(text, writing);
        }
        parse.blocks.clone()
    }

    fn plain_said(
        &self,
        name: &'static str,
        number: usize,
        text: &SharedString,
        writing: bool,
    ) -> SharedString {
        self.parsed(name, number, text, writing);
        let mut parsed = self.parsed.borrow_mut();
        let parse = parsed.entry((name, number)).or_default();
        parse.plain()
    }

    fn inline(
        &self,
        group: u64,
        piece: usize,
        inline: &Inline,
        fading: &[(std::ops::Range<usize>, f32)],
        look: &Look,
    ) -> gpui::AnyElement {
        self.inline_joined(group, piece, inline, fading, "\n", look)
    }

    fn inline_joined(
        &self,
        group: u64,
        piece: usize,
        inline: &Inline,
        fading: &[(std::ops::Range<usize>, f32)],
        joins: &'static str,
        look: &Look,
    ) -> gpui::AnyElement {
        let palette = look.palette;
        let bytes = |char: usize| {
            inline
                .text
                .char_indices()
                .nth(char)
                .map_or(inline.text.len(), |(at, _)| at)
        };
        let fades: Vec<_> = (fading.iter())
            .map(|(range, alpha)| {
                let style = HighlightStyle {
                    fade_out: Some(1. - alpha),
                    ..HighlightStyle::default()
                };
                (bytes(range.start)..bytes(range.end), style)
            })
            .collect();
        let links: Vec<(std::ops::Range<usize>, Linked)> = (inline.links.iter())
            .filter_map(|(range, url)| Some((range.clone(), linked_to(&look.thread_pages, url)?)))
            .collect();
        let linked = |range: &std::ops::Range<usize>| {
            (links.iter()).any(|(each, _)| each.start <= range.start && range.end <= each.end)
        };
        let highlights = (inline.styled.iter()).map(|(range, style)| {
            let underline = UnderlineStyle {
                thickness: px(LINK_LINE),
                color: Some(palette.text(LINK_UNDERLINE)),
                wavy: false,
            };
            let highlight = HighlightStyle {
                font_weight: style.bold.then_some(FontWeight::SEMIBOLD),
                font_style: style.italic.then_some(FontStyle::Italic),
                background_color: style.code.then(|| palette.plate(CODE_FILL)),
                underline: (style.link && linked(range)).then_some(underline),
                ..HighlightStyle::default()
            };
            (range.clone(), highlight)
        });
        let highlights: Vec<_> =
            gpui::combine_highlights(highlights.collect::<Vec<_>>(), fades).collect();
        let text = (self.selection)
            .text(group, piece, inline.text.clone())
            .highlights(highlights)
            .joins(joins);
        if links.is_empty() {
            return text.into_any_element();
        }
        let (ranges, targets): (Vec<_>, Vec<Linked>) = links.into_iter().unzip();
        let tips: Vec<(std::ops::Range<usize>, (SharedString, SharedString))> = (ranges.iter())
            .zip(&targets)
            .filter_map(|(range, target)| match target {
                Linked::Web(url) => Some((range.clone(), link_tip(url)?)),
                Linked::Page(_) => None,
            })
            .collect();
        let tipped = self.shell.clone();
        let shell = self.shell.clone();
        let text = match tips.is_empty() {
            true => text,
            false => text.on_hover(move |at, event, _, cx| {
                let tip = at.and_then(|at| tips.iter().find(|(range, _)| range.contains(&at)));
                let Some(shell) = tipped.upgrade() else {
                    return;
                };
                shell.update(cx, |shell, cx| {
                    let tip = tip.map(|(_, (host, rest))| {
                        let at = Bounds::new(event.position, size(px(1.), px(1.)));
                        let tip = crate::tooltip::Tip::detailed(host.clone(), rest.clone());
                        (tip, crate::tooltip::Anchor::under(at, shell.viewport))
                    });
                    shell.hover_tip(tip, cx);
                });
            }),
        };
        text.links(ranges, move |index, _, cx| {
            let Some(target) = targets.get(index) else {
                return;
            };
            let Some(shell) = shell.upgrade() else { return };
            match target {
                Linked::Page(tab) => {
                    let view = (shell.read(cx).talk.as_ref()).map(|talk| talk.view.clone());
                    if let Some(view) = view {
                        view.update(cx, |view, cx| view.show_page(*tab, cx));
                    }
                }
                Linked::Web(url) => {
                    shell.update(cx, |shell, cx| shell.open_link(url, cx));
                }
            }
        })
        .into_any_element()
    }

    fn you(
        &self,
        id: ElementId,
        (text, images): (SharedString, &[crate::pastes::Chip]),
        page: Option<(SharedString, Option<Arc<Image>>)>,
        said: usize,
        landing: bool,
        turn: bool,
        look: &Look,
    ) -> gpui::AnyElement {
        let palette = look.palette;
        let bubble = Bubble::of(look.standing);
        let tabs = (self.sent_chips(said, look))
            .map(|chips| chips.when(!text.is_empty(), |chips| chips.mb(px(PAGE_CHIP_BELOW))));
        let images = (!images.is_empty()).then(|| {
            let chip = |(at, chip): (usize, &crate::pastes::Chip)| {
                let glyph = match chip.page {
                    true => PAGE_GLYPH,
                    false => "icons/image.svg",
                };
                div()
                    .id(SharedString::from(format!("{id}-image-{at}")))
                    .h(px(PAGE_CHIP_HEIGHT))
                    .min_w_0()
                    .px(px(PAGE_CHIP_X))
                    .flex()
                    .items_center()
                    .gap(px(PAGE_CHIP_GAP))
                    .rounded(px(CHIP_RADIUS))
                    .bg(palette.plate(PAGE_CHIP_FILL))
                    .text_size(px(text::SMALL))
                    .font_weight(FontWeight::MEDIUM)
                    .when(look.a11y, |chip_box| {
                        chip_box.role(Role::Label).aria_label(chip.spoken.clone())
                    })
                    .child(
                        svg()
                            .flex_none()
                            .path(glyph)
                            .size(px(PAGE_CHIP_FAVICON))
                            .text_color(palette.text(SECONDARY)),
                    )
                    .child(div().min_w_0().truncate().child(chip.title.clone()))
            };
            div()
                .flex()
                .flex_wrap()
                .gap(px(PAGE_CHIP_GAP))
                .mb(px(PAGE_CHIP_BELOW))
                .ml(px(-PAGE_CHIP_HANG))
                .children(images.iter().enumerate().map(chip))
        });
        let chip = page.map(|(title, favicon)| {
            let icon = match favicon {
                Some(favicon) => img(favicon).size(px(PAGE_CHIP_FAVICON)).into_any_element(),
                None => svg()
                    .path("icons/globe.svg")
                    .size(px(PAGE_CHIP_FAVICON))
                    .text_color(palette.text(SECONDARY))
                    .into_any_element(),
            };
            div().flex().mb(px(PAGE_CHIP_BELOW)).child(
                div()
                    .h(px(PAGE_CHIP_HEIGHT))
                    .max_w_full()
                    .ml(px(-PAGE_CHIP_HANG))
                    .px(px(PAGE_CHIP_X))
                    .flex()
                    .items_center()
                    .gap(px(PAGE_CHIP_GAP))
                    .rounded(px(CHIP_RADIUS))
                    .bg(palette.plate(PAGE_CHIP_FILL))
                    .text_size(px(text::SMALL))
                    .font_weight(FontWeight::MEDIUM)
                    .child(icon)
                    .child(div().min_w_0().truncate().child(title)),
            )
        });
        let (row_drawn, plate_drawn) = (self.plates_drawn.clone(), self.plates_drawn.clone());
        let (row_id, plate_id) = (id.clone(), id.clone());
        div()
            .relative()
            .flex()
            .justify_end()
            .when(turn, |row| row.mt(px(TURN_GAP)))
            .mb(px(BLOCK_GAP))
            .children(crate::draws_logged().then(|| {
                canvas(
                    move |bounds, _, _| {
                        (row_drawn.borrow_mut().entry(row_id).or_default()).0 = bounds
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full()
            }))
            .child(
                div()
                    .id(id.clone())
                    .relative()
                    .when(look.a11y, |plate| {
                        plate.role(Role::Label).aria_label(text.clone())
                    })
                    .min_w_0()
                    .max_w(gpui::relative(bubble.share))
                    .pt(px(bubble.top))
                    .pb(px(bubble.bottom))
                    .px(px(bubble.x))
                    .rounded(px(RADIUS))
                    .bg(bubble_fill(&palette))
                    .text_color(palette.text(WORDS))
                    .text_size(px(bubble.text))
                    .line_height(px(bubble.line))
                    .children(chip)
                    .children(tabs)
                    .children(images)
                    .children((!text.is_empty()).then(|| self.selection.text(group(&id), 0, text)))
                    .children(crate::draws_logged().then(|| {
                        canvas(
                            move |bounds, _, _| {
                                (plate_drawn.borrow_mut().entry(plate_id).or_default()).1 = bounds
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full()
                    }))
                    .when(landing, |plate| {
                        let landed = self.landed.clone();
                        plate.relative().opacity(0.).child(
                            canvas(
                                move |bounds, _, _| landed.set(Some(bounds)),
                                |_, _, _, _| {},
                            )
                            .absolute()
                            .size_full(),
                        )
                    }),
            )
            .into_any_element()
    }

    fn trace(&self, trace: &Trace, look: &Look, cx: &mut Context<Self>) -> gpui::AnyElement {
        let fold = Fold::Trace(trace.key);
        let open = self.is_open(fold, trace.running);
        let running = trace.running;
        let mut line = summary_line(trace, look.now);
        line.chevron = Some(self.chevron(fold, open, look));
        self.crossfade(fold, &mut line, look);
        let paged = pages::paged(&trace.items);
        let mut nest = nest();
        let earlier = Fold::Earlier(trace.key);
        let keys: Vec<usize> = (trace.items.iter())
            .filter_map(|item| match item {
                TraceItem::Step(step) => Some(step.key),
                _ => None,
            })
            .collect();
        let before = keys.len().saturating_sub(STEPS_LIVE as usize);
        let before = if running { before } else { 0 };
        let hidden = match self.is_open(earlier, false) {
            true => &[][..],
            false => &keys[..before],
        };
        let notes_hidden = notes_folded(&trace.items, hidden);
        nest = nest.children((before > 0).then(|| self.earlier_line(earlier, before, look, cx)));
        let mut split_at = None;
        for (at, each) in paged.iter().enumerate() {
            let run = pages::split_at(&paged, at);
            if let Some(count) = run {
                split_at = split_began(&paged[at..at + count]);
            }
            let split = run.and_then(words::split);
            if let (Some(split), pages::Paged::Item(_, TraceItem::Helper { step, .. })) =
                (split, each)
            {
                let mut line = TraceLine::new(LineKey::Split(step.key), split.into(), "".into());
                line.glyph = Some(SPLIT_GLYPH);
                let line = trace_line(look, line);
                let line = lifted(line, self.motion.came(Key::Step(step.key)), RISE, look);
                nest = nest.child(line);
            }
            let (index, item) = match each {
                pages::Paged::Page(page) => {
                    let steps = (page.steps.iter()).filter(|step| !hidden.contains(&step.key));
                    nest = nest.children(steps.flat_map(|step| self.step(step, true, look, cx)));
                    continue;
                }
                pages::Paged::Item(index, item) => (*index, *item),
            };
            nest = match item {
                TraceItem::Step(step) if hidden.contains(&step.key) => nest,
                TraceItem::Step(step) => nest.children(self.step(step, true, look, cx)),
                TraceItem::Helper {
                    step,
                    name,
                    tab,
                    began,
                    ended,
                    steps,
                } => {
                    let page = tab.and_then(|tab| look.helper_page(tab));
                    let time = split_at.map(|split| helper_time(split, *ended, look.now));
                    match helper_row(step, name, page, time) {
                        HelperRow::Known(line) => {
                            let row = div()
                                .flex_none()
                                .w_full()
                                .pt(px(HELPER_ABOVE))
                                .child(trace_line(look, line))
                                .children(self.helper_steps(
                                    step.key,
                                    steps,
                                    (*began).zip(*ended),
                                    look,
                                    cx,
                                ));
                            let row = row.into_any_element();
                            nest.child(risen(row, self.motion.came(Key::Step(step.key)), look))
                        }
                        HelperRow::Step => nest.children(self.step_line(step, true, look, cx)),
                        HelperRow::Nothing => nest,
                    }
                }
                TraceItem::Thinking => nest.child(self.between(trace.key, 1., look)),
                TraceItem::Said(_) if notes_hidden.contains(&index) => nest,
                TraceItem::Said(text) => {
                    let said = div()
                        .py(px((TRACE_LINE - TEXT_LINE) / 2.))
                        .text_color(said_ink(&look.palette))
                        .child(self.said(
                            "trace-said",
                            (trace.key << 16) | index,
                            text,
                            &[],
                            false,
                            look,
                            cx,
                        ));
                    #[cfg(test)]
                    let said =
                        said.child(drawn_as(&look.rows_drawn, format!("trace-said-{index}")));
                    nest.child(risen(
                        said.into_any_element(),
                        self.motion.came(Key::Aside(trace.key, index)),
                        look,
                    ))
                }
            };
        }
        let summary = trace_line(look, line)
            .on_click(cx.listener(move |view, _, _, cx| view.toggle(fold, running, cx)));
        let apart: Vec<_> = match open {
            true => Vec::new(),
            false => {
                let apart = trace.folded().apart;
                (trace_steps(trace).filter(|step| apart.contains(&step.key)))
                    .flat_map(|step| self.step(step, true, look, cx))
                    .collect()
            }
        };
        div()
            .flex()
            .flex_col()
            .items_start()
            .mb(px(TRACE_BELOW))
            .child(summary)
            .children(apart)
            .children(self.unfolding(fold, open, nest.w_full(), look))
            .into_any_element()
    }

    fn thinking(&self, key: usize, failed: Option<SharedString>, look: &Look) -> gpui::AnyElement {
        let fold = Fold::Trace(key);
        let line = match failed {
            None => TraceLine {
                shimmers: Some(look.shimmer(self.made)),
                ..TraceLine::new(fold, "Thinking".into(), "".into())
            },
            Some(why) => TraceLine {
                failed: true,
                ..TraceLine::new(fold, "Couldn't start".into(), why)
            },
        };
        div()
            .flex()
            .flex_col()
            .items_start()
            .mb(px(TRACE_BELOW))
            .child(trace_line(look, line))
            .into_any_element()
    }

    fn between(&self, key: usize, alpha: f32, look: &Look) -> gpui::AnyElement {
        let line = TraceLine {
            shimmers: Some(look.shimmer(self.made)),
            alpha,
            ..TraceLine::new(LineKey::Thinking(key), "Thinking".into(), "".into())
        };
        trace_line(look, line).into_any_element()
    }

    fn next_second(&self, now: Instant) -> Option<Duration> {
        let shown = self.shown.as_ref()?;
        (shown.lines.iter())
            .filter_map(|line| match line {
                Line::Trace(trace) if trace.running && trace.took.is_none() => trace.started,
                _ => None,
            })
            .map(|started| {
                let so_far = now.saturating_duration_since(started);
                Duration::from_secs(so_far.as_secs() + 1) - so_far
            })
            .min()
    }

    #[cfg(test)]
    pub(super) fn ticking(&self) -> bool {
        self.tick.is_some()
    }

    fn chevron(&self, fold: Fold, open: bool, look: &Look) -> f32 {
        let to = if open { 1. } else { 0. };
        let ended = match fold {
            Fold::Trace(key) => self.motion.folded(key),
            _ => None,
        };
        let since = ended
            .or_else(|| self.folding.get(&fold).copied())
            .filter(|_| !look.still);
        let Some(since) = since else { return to };
        let turned = eased(since, look.now, CHEVRON);
        if open { turned } else { 1. - turned }
    }

    fn crossfade(&self, swapped: Fold, line: &mut TraceLine, look: &Look) {
        let Some(was) = self.motion.swapped(swapped) else {
            return;
        };
        let (old, alpha) = motion::swap(was.since, look.now);
        if old {
            line.title = was.title.clone();
            line.note = was.note.clone();
            line.rolled = None;
            line.shimmers = None;
        }
        line.alpha = alpha;
        line.note_alpha = alpha;
        if !was.chevron {
            line.chevron_alpha = if old { 0. } else { alpha };
        }
    }

    fn moving(&self, still: bool) -> bool {
        let shimmers = self.shown.as_ref().is_some_and(|shown| {
            shown.lines.iter().any(|line| match line {
                Line::Trace(trace) => {
                    let under_way = |item: &TraceItem| match item {
                        TraceItem::Step(step) | TraceItem::Helper { step, .. } => step.running,
                        TraceItem::Thinking => true,
                        TraceItem::Said(_) => false,
                    };
                    trace.running
                        && self.is_open(Fold::Trace(trace.key), true)
                        && trace.items.iter().any(under_way)
                }
                Line::Thinking { failed, .. } => failed.is_none(),
                Line::Step(step) => step.running,
                _ => false,
            })
        });
        (shimmers && !still) || !self.folding.is_empty()
    }

    fn step(
        &self,
        step: &TraceStep,
        glyph: bool,
        look: &Look,
        cx: &mut Context<Self>,
    ) -> Vec<gpui::AnyElement> {
        self.step_line(step, glyph, look, cx)
    }

    fn rail_open(
        &self,
        pages: Option<bool>,
        fits: bool,
        now: Instant,
        still: bool,
    ) -> (f32, f32, bool) {
        let had = self.drawn_pages.replace(pages);
        let pages = pages.unwrap_or(false);
        if had
            .zip(self.drawn_pages.get())
            .is_some_and(|(had, has)| had != has)
            && fits
        {
            self.rail_slide.set(Some((pages, now)));
            self.rail_held.set(true);
        } else if self.rail_held.replace(false)
            && let Some((opening, _)) = self.rail_slide.get()
        {
            self.rail_slide.set(Some((opening, now)));
        }
        let at = if pages && fits { 1. } else { 0. };
        let slid = (self.rail_slide.get())
            .filter(|(opening, _)| *opening == pages && fits)
            .and_then(|(opening, since)| rail_slid(opening, since, now, still));
        if slid.is_none() {
            self.rail_slide.set(None);
        }
        let (open, opacity) = slid.unwrap_or((at, 1.));
        (open, opacity, slid.is_some())
    }

    fn turned(&self, look: &Look, cx: &mut Context<Self>) -> f32 {
        let Some(shell) = self.shell.upgrade() else {
            return 0.;
        };
        let turned = (shell.read(cx).breath).turned(LOOP_PERIOD, look.now);
        cx.defer(move |cx| shell.update(cx, |shell, cx| shell.breath.arm(cx)));
        turned
    }

    fn step_line(
        &self,
        step: &TraceStep,
        glyph: bool,
        look: &Look,
        cx: &mut Context<Self>,
    ) -> Vec<gpui::AnyElement> {
        let fold = match step.opens {
            Opens::Steps(_) => Fold::Group(step.key),
            _ => Fold::Step(step.key),
        };
        let opens = step.opens != Opens::Nothing;
        let open = opens && self.is_open(fold, false);
        let (title, note) = step_words(step);
        let mut line = TraceLine::new(fold, title, note);
        line.heard = self.heard(step);
        line.glyph = glyph.then_some(step.glyph);
        line.failed = step.failed;
        line.chevron = opens.then(|| self.chevron(fold, open, look));
        line.shimmers = step.running.then(|| look.shimmer(self.made));
        self.crossfade(Fold::Step(step.key), &mut line, look);
        line.note_alpha = line.note_alpha.min(self.motion.note(step.key, look.now));
        let thought = self.motion.thought(step.key);
        let took = thought.map(|(_, since)| motion::crossfaded(since, look.now));
        if let Some(took) = took {
            line.alpha *= took;
            line.note_alpha *= took;
            line.chevron_alpha *= took;
            line.glyph_alpha = took;
        }
        let words = group(&("step", step.key));
        line.selects = Some(words);
        let mut line = trace_line(look, line);
        if opens {
            line = line.on_click(cx.listener(move |view, _, _, cx| {
                if !view.selection.took_press() {
                    view.toggle(fold, false, cx)
                }
            }));
        }
        let line = match thought.zip(took) {
            Some(((trace, _), took)) => line.child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left(px(TRACE_HANG))
                    .right(px(TRACE_HANG))
                    .flex()
                    .child(self.between(trace, 1. - took, look)),
            ),
            None => lifted(line, self.motion.came(Key::Step(step.key)), RISE, look),
        };
        let line = line.into_any_element();
        let skill = (step.skill)
            .and_then(|name| notes::NOTES.iter().find(|note| note.name == name))
            .map(|note| self.skill_row(step, note, glyph, look, cx));
        let palette = look.palette;
        let under = if glyph { TRACE_GLYPH + TRACE_GAP } else { 0. };
        let content = match &step.opens {
            Opens::Nothing => None,
            Opens::Text(text) => Some(
                div()
                    .pl(px(under))
                    .pt(px(OPEN_TOP))
                    .pb(px(OPEN_BELOW))
                    .text_color(palette.gray(SECONDARY))
                    .child(self.selection.text(words, 2, text.clone())),
            ),
            Opens::Thought(text) => Some(
                div()
                    .pl(px(under))
                    .pt(px(OPEN_TOP))
                    .pb(px(OPEN_BELOW))
                    .child(assistant_words(palette, text.clone())),
            ),
            Opens::Picture(picture) => Some(
                div()
                    .pl(px(under))
                    .pt(px(OPEN_TOP))
                    .pb(px(OPEN_BELOW))
                    .child(
                        img(picture.clone())
                            .w(px(TRACE_PICTURE_WIDTH))
                            .h(px(TRACE_PICTURE_HEIGHT))
                            .object_fit(ObjectFit::Cover)
                            .rounded(px(TRACE_PICTURE_RADIUS)),
                    ),
            ),
            Opens::Steps(steps) => Some(
                nest().children(
                    steps
                        .iter()
                        .flat_map(|step| self.step(step, false, look, cx)),
                ),
            ),
        };
        let opened = content.and_then(|content| self.unfolding(fold, open, content.w_full(), look));
        let sub = (!step.under.is_empty()).then(|| {
            div()
                .pl(px(under))
                .text_color(palette.gray(TRACE_INK))
                .child(self.selection.text(words, 1, step.under.clone()))
                .into_any_element()
        });
        skill
            .into_iter()
            .chain([line])
            .chain(sub)
            .chain(opened)
            .collect()
    }

    fn skill_row(
        &self,
        step: &TraceStep,
        note: &'static notes::Note,
        glyph: bool,
        look: &Look,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let (words, name) = note.row();
        let mut line = TraceLine::new(LineKey::Skill(step.key), words.clone().into(), "".into());
        line.glyph = glyph.then_some(step.glyph);
        line.favicon = glyph
            .then(|| look.skill_icons.get(note.name).cloned())
            .flatten();
        let underline = UnderlineStyle {
            thickness: px(LINK_LINE),
            color: Some(look.palette.text(LINK_UNDERLINE)),
            wavy: false,
        };
        let link = HighlightStyle {
            underline: Some(underline),
            ..HighlightStyle::default()
        };
        line.highlights = vec![(name, link)];
        let skill = note.name;
        let row = trace_line(look, line)
            .when(look.a11y, |row| {
                (row.role(Role::Link).aria_label(words)).aria_description(notes::ROW_HINT)
            })
            .cursor_pointer()
            .on_click(cx.listener(move |view, _, _, cx| {
                view.shell
                    .update(cx, |shell, cx| shell.browser.skill(skill, cx))
                    .ok();
            }));
        risen(
            row.into_any_element(),
            self.motion.came(Key::Step(step.key)),
            look,
        )
    }

    fn heard(&self, step: &TraceStep) -> Option<String> {
        (!step.says.is_empty()).then(|| {
            let name = (self.shown.as_ref()).map_or("".into(), |shown| shown.name.clone());
            format!("{}, {}", step.title, words::says(&name, step.says.as_ref()))
        })
    }

    fn earlier_line(
        &self,
        fold: Fold,
        before: usize,
        look: &Look,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let open = self.is_open(fold, false);
        let mut line = TraceLine::new(fold, words::earlier(before).into(), "".into());
        line.chevron = Some(self.chevron(fold, open, look));
        let line = trace_line(look, line)
            .on_click(cx.listener(move |view, _, _, cx| view.toggle(fold, false, cx)));
        div()
            .pl(px(TRACE_GLYPH + TRACE_GAP))
            .child(line)
            .into_any_element()
    }

    fn helper_steps(
        &self,
        row: usize,
        steps: &[TraceStep],
        times: Option<(Instant, Instant)>,
        look: &Look,
        cx: &mut Context<Self>,
    ) -> Vec<gpui::AnyElement> {
        let mut lines = Vec::new();
        let shown = match times {
            Some((began, ended)) => {
                let took = ended.saturating_duration_since(began).as_secs().max(1);
                let did = words::summary(&crate::agents::task::folded(steps.iter()), 0, took);
                let Some(did) = did else { return lines };
                let fold = Fold::Helper(row);
                let open = self.is_open(fold, false);
                let mut line = TraceLine::new(fold, did.into(), "".into());
                line.quiet = true;
                line.chevron = Some(self.chevron(fold, open, look));
                self.crossfade(fold, &mut line, look);
                let line = trace_line(look, line)
                    .on_click(cx.listener(move |view, _, _, cx| view.toggle(fold, false, cx)));
                lines.push(under_row(line.into_any_element(), true));
                if !open {
                    return lines;
                }
                steps
            }
            None => {
                let before = steps.len().saturating_sub(HELPER_STEPS_LIVE as usize);
                let fold = Fold::HelperEarlier(row);
                if before > 0 {
                    let line = self.earlier_line(fold, before, look, cx);
                    lines.push(under_row(line, true));
                }
                match self.is_open(fold, false) {
                    true => steps,
                    false => &steps[before..],
                }
            }
        };
        for step in shown {
            let first = lines.is_empty();
            lines.extend(
                self.helper_step_line(step, look)
                    .map(|line| under_row(line, first)),
            );
        }
        lines
    }

    fn helper_step_line(&self, step: &TraceStep, look: &Look) -> Option<gpui::AnyElement> {
        let (title, note) = step_words(step);
        if title.is_empty() {
            return None;
        }
        let mut line = TraceLine::new(Fold::Step(step.key), title, note);
        line.heard = self.heard(step);
        line.quiet = true;
        line.glyph = Some(step.glyph);
        line.failed = step.failed;
        line.shimmers = step.running.then(|| look.shimmer(self.made));
        self.crossfade(Fold::Step(step.key), &mut line, look);
        line.note_alpha = line.note_alpha.min(self.motion.note(step.key, look.now));
        let line = trace_line(look, line).into_any_element();
        Some(risen(line, self.motion.came(Key::Step(step.key)), look))
    }

    fn lines(&self, look: &Look, cx: &mut Context<Self>) -> Vec<gpui::AnyElement> {
        let Some(shown) = self.shown.as_ref() else {
            return Vec::new();
        };
        let palette = look.palette;
        let page = (shown.page.as_ref()).map(|page| {
            let title = if page.title.is_empty() {
                page.url.clone()
            } else {
                page.title.clone()
            };
            (title, look.asked_favicon.clone())
        });
        let mut lines = Vec::new();
        if !shown.asked.is_empty() || shown.chips.iter().any(|(which, _)| *which == 0) {
            lines.push(self.you(
                "conversation-asked".into(),
                (shown.asked.clone(), &shown.asked_images),
                page,
                0,
                false,
                false,
                look,
            ));
        }
        let landing = (self.motion.landing.as_ref())
            .and_then(|landing| landing.line)
            .filter(|(_, since)| !look.still && eased(*since, look.now, LAND) < 1.)
            .map(|(index, _)| index);
        let answered =
            (self.motion.answered.as_ref()).filter(|_| !look.still && shown.answers.is_empty());
        let beside = self.beside(cx);
        let mut button_set = HashSet::new();
        let mut ilo_keys = HashSet::new();
        let mut has_widening = false;
        for line in &shown.lines {
            if let Line::Ilo(line) = line {
                ilo_keys.insert(line.key);
                for each in ilo::drawn(line, beside) {
                    if each.widens() {
                        has_widening = true;
                    }
                    button_set.insert((line.key, each));
                }
            }
        }
        self.ilo_drawn
            .borrow_mut()
            .retain(|key, _| button_set.contains(key));
        self.ilo_words_drawn
            .borrow_mut()
            .retain(|key, _| ilo_keys.contains(key));
        self.ilo_links
            .borrow_mut()
            .retain(|key, _| ilo_keys.contains(key));
        if !has_widening {
            self.ilo_hovered.set(false);
        }
        let mut said = 0;
        for (index, line) in shown.lines.iter().enumerate() {
            if matches!(line, Line::Ilo(line) if ilo::in_field(&line.kind)) {
                continue;
            }
            if let Some(answered) = answered.filter(|answered| answered.at == index) {
                lines.push(self.answered(answered, look));
            }
            let line = match line {
                Line::You(text, images) => {
                    let id = ("conversation-you", index).into();
                    said += 1;
                    let message = (text.clone(), images.as_slice());
                    self.you(id, message, None, said, landing == Some(index), true, look)
                }
                Line::Said(text) => {
                    let writing = shown.writing && index + 1 == shown.lines.len();
                    div()
                        .id(("conversation-said", index))
                        .when(look.a11y, |said| {
                            let plain = self.plain_said("said", index, text, writing);
                            said.role(Role::Label).aria_label(plain)
                        })
                        .mb(px(BLOCK_GAP))
                        .text_color(said_ink(&palette))
                        .child(self.said(
                            "said",
                            index,
                            text,
                            self.motion.runs(index),
                            writing,
                            look,
                            cx,
                        ))
                        .children(self.answer_foot(index, &shown.finished, look, cx))
                        .into_any_element()
                }
                Line::Trace(trace) => self.trace(trace, look, cx),
                Line::Thinking { key, failed } => self.thinking(*key, failed.clone(), look),
                Line::Step(step) => div()
                    .flex()
                    .flex_col()
                    .items_start()
                    .children(self.step(step, true, look, cx))
                    .into_any_element(),
                Line::Ilo(line) => self.ilo(line, &shown.name, look, cx),
            };
            lines.push(risen(line, self.motion.came(Key::Line(index)), look));
        }
        if let Some(answered) = answered.filter(|answered| answered.at >= shown.lines.len()) {
            lines.push(self.answered(answered, look));
        }
        let answers = shown.answers.iter().enumerate().map(|(index, answer)| {
            let drawn = self.answers_drawn.clone();
            let chip = page_chip(
                palette,
                ("conversation-answer", index),
                answer.clone(),
                None,
            )
            .relative()
            .child(
                canvas(
                    move |bounds, _, _| _ = drawn.borrow_mut().insert(index, bounds),
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .on_click(cx.listener(move |view, _, _, cx| view.pick(index, cx)));
            lifted(chip, self.motion.came(Key::Answer(index)), CHIPS, look)
        });
        let open = shown.open.as_ref().map(|label| {
            let chip = page_chip(palette, "conversation-open", label.clone(), None)
                .on_click(cx.listener(|view, _, _, cx| view.act(TaskAction::Open, cx)));
            lifted(chip, self.motion.came(Key::Open), CHIPS, look)
        });
        let ended = (self.shell.upgrade())
            .and_then(|shell| shell.read(cx).ended_chip(&shown.agent))
            .map(|chip| {
                let (agent, label) = (shown.agent.clone(), chip.label());
                let drawn = self.chip_drawn.clone();
                page_chip(palette, "conversation-chip", label.clone(), None)
                    .relative()
                    .children(crate::draws_logged().then(|| {
                        canvas(move |bounds, _, _| drawn.set(Some(bounds)), |_, _, _, _| {})
                            .absolute()
                            .size_full()
                    }))
                    .when(look.a11y, |button| {
                        button.role(Role::Button).aria_label(label)
                    })
                    .on_click(cx.listener(move |view, _, _, cx| {
                        let agent = agent.clone();
                        log!("browser: command run-chip via conversation");
                        (view.shell)
                            .update(cx, |shell, cx| shell.run_chip(agent, chip, cx))
                            .ok();
                    }))
            });
        let chips: Vec<_> = answers.chain(open).chain(ended).collect();
        if !chips.is_empty() {
            lines.push(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(CHIP_GAP))
                    .mt(px(CHIPS_TOP - BLOCK_GAP))
                    .mb(px(CHIPS_BELOW))
                    .children(chips)
                    .into_any_element(),
            );
        }
        lines
    }

    fn answer_foot(
        &self,
        index: usize,
        finished: &[(usize, SharedString)],
        look: &Look,
        cx: &mut Context<Self>,
    ) -> Option<gpui::Div> {
        let (_, time) = finished.iter().find(|(at, _)| *at == index)?;
        let quiet = trace_ink(&look.palette);
        let copy = div()
            .id(("conversation-copy", index))
            .when(look.a11y, |copy| {
                copy.role(Role::Button).aria_label(words::COPY_ANSWER)
            })
            .flex_none()
            .cursor_pointer()
            .child(
                svg()
                    .path("icons/copy.svg")
                    .size(px(COPY_GLYPH))
                    .text_color(quiet),
            )
            .on_click(cx.listener(move |view, _, _, cx| view.copy_answer(index, cx)));
        Some(
            div()
                .mt(px(ANSWER_FOOT_TOP))
                .h(px(ANSWER_FOOT))
                .flex()
                .items_center()
                .gap(px(ANSWER_FOOT_GAP))
                .child(copy)
                .child(
                    div()
                        .text_size(px(ANSWER_TIME))
                        .line_height(px(ANSWER_TIME_LINE))
                        .text_color(quiet)
                        .child(time.clone()),
                ),
        )
    }

    pub(super) fn copy_answer(&self, index: usize, cx: &mut Context<Self>) {
        let answer = (self.shown.as_ref()).and_then(|shown| match shown.lines.get(index) {
            Some(Line::Said(text)) => Some(source(text)),
            _ => None,
        });
        if let Some(answer) = answer {
            cx.write_to_clipboard(gpui::ClipboardItem::new_string(answer));
        }
    }

    fn answered(&self, answered: &Answered, look: &Look) -> gpui::AnyElement {
        let left = 1. - eased(answered.since, look.now, LAND);
        let fade = 1. - linear(answered.since, look.now, PICK_FADE);
        let chips = answered.answers.iter().enumerate().map(|(index, answer)| {
            let opacity = if answered.picked == Some(index) {
                0.
            } else {
                fade
            };
            page_chip(
                look.palette,
                ("conversation-answered", index),
                answer.clone(),
                None,
            )
            .opacity(opacity)
        });
        div()
            .flex_none()
            .mt(px((CHIPS_TOP - BLOCK_GAP) * left))
            .h(px((CHIP_HEIGHT + CHIPS_BELOW) * left))
            .overflow_hidden()
            .child(div().flex().flex_wrap().gap(px(CHIP_GAP)).children(chips))
            .into_any_element()
    }

    fn ghost(&self, look: &Look) -> Option<gpui::AnyElement> {
        let landing = self.motion.landing.as_ref()?;
        let (_, since) = landing.line?;
        let (to, view) = (self.landed.get()?, self.drawn_at.get()?);
        let done = eased(since, look.now, LAND);
        if look.still || done >= 1. {
            return None;
        }
        let between = |from: f32, to: f32| from + (to - from) * done;
        let (fill, radius, height, inset) = match landing.chip {
            true => (
                look.palette.state(CHIP_FILL, STATE_PRESSED).a,
                CHIP_RADIUS,
                CHIP_HEIGHT,
                CHIP_X,
            ),
            false => (
                REPLY_FILL,
                COMPOSER_RADIUS,
                COMPOSER_FIELD,
                COMPOSER_FIELD_X,
            ),
        };
        let from = landing.from;
        let at = |from: Pixels, to: Pixels| between(f32::from(from), f32::from(to));
        Some(
            div()
                .absolute()
                .left(px(at(from.origin.x, to.origin.x) - f32::from(view.origin.x)))
                .top(px(at(from.origin.y, to.origin.y) - f32::from(view.origin.y)))
                .w(px(at(from.size.width, to.size.width)))
                .h(px(at(from.size.height, to.size.height)))
                .overflow_hidden()
                .rounded(px(between(radius, RADIUS)))
                .bg(mixed(
                    look.palette.plate(fill),
                    bubble_fill(&look.palette),
                    done,
                ))
                .pt(px(between((height - TEXT_LINE) / 2., BUBBLE_TOP)))
                .px(px(between(inset, BUBBLE_X)))
                .text_size(px(TEXT))
                .line_height(px(TEXT_LINE))
                .text_color(look.palette.text(TITLE))
                .child(landing.text.clone())
                .into_any_element(),
        )
    }

    fn composer(&self, look: &Look, window: &Window, cx: &mut Context<Self>) -> gpui::AnyElement {
        let composer = self.composer_drawn.clone();
        div()
            .relative()
            .child(self.reply(look, window, cx))
            .children(crate::draws_logged().then(|| {
                canvas(
                    move |bounds, _, _| composer.set(Some(bounds)),
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full()
            }))
            .into_any_element()
    }

    fn title_knot(
        &self,
        look: &Look,
        line: f32,
        strength: Option<f32>,
    ) -> Option<gpui::AnyElement> {
        let sign = (self.shown.as_ref()).and_then(|shown| Knot::of(shown.stoppable, &shown.live));
        (sign.is_some() || self.replies).then_some(())?;
        let drawn = self.sign_drawn.clone();
        let ink = look.palette.text(TITLE);
        Some(
            div()
                .flex_none()
                .h(px(line))
                .flex()
                .items_center()
                .child(
                    div()
                        .relative()
                        .children(noted(|| "knot header".into()))
                        .child(knot::listed(&look.palette, ink, strength))
                        .children(crate::draws_logged().then(|| {
                            canvas(
                                move |bounds, _, _| {
                                    drawn.set(sign.map(|sign| (sign, strength, bounds)))
                                },
                                |_, _, _, _| {},
                            )
                            .absolute()
                            .top_0()
                            .left_0()
                            .size_full()
                        })),
                )
                .into_any_element(),
        )
    }

    fn reply(
        &self,
        look: &Look,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let tasks_off = crate::agents::global(cx).is_some_and(|agents| !agents.read(cx).threads());
        let name = (self.shown.as_ref()).map(|shown| shown.name.clone());
        let quiet = words::in_reply_place(self.replies, tasks_off, &name.unwrap_or_default());
        if let Some(quiet) = quiet {
            return div()
                .id("conversation-elsewhere")
                .flex_none()
                .h(px(REPLY_HEIGHT))
                .flex()
                .items_center()
                .text_color(look.palette.gray(SECONDARY))
                .child(quiet);
        }
        if let Some(line) = self.in_field() {
            let name = (self.shown.as_ref())
                .map(|shown| shown.name.clone())
                .unwrap_or_default();
            return div()
                .id("conversation-ended")
                .flex_none()
                .child(self.ilo(&line, &name, look, cx));
        }
        let reply = self.reply.clone();
        let drawn = self.reply_drawn.clone();
        let palette = look.palette;
        let form = Composer::of(look.standing);
        let field = div()
            .id("conversation-field")
            .relative()
            .min_h(px(form.field))
            .px(px(form.field_x))
            .flex()
            .items_center()
            .text_size(px(form.text))
            .line_height(px(form.line))
            .font_weight(FontWeight::NORMAL)
            .on_click(cx.listener(move |_, _, window, cx| {
                window.focus(&reply.focus_handle(cx), cx);
            }))
            .child(div().flex_1().min_w_0().child(self.reply.clone()))
            .child(
                canvas(move |bounds, _, _| drawn.set(Some(bounds)), |_, _, _, _| {})
                    .absolute()
                    .size_full(),
            );
        div()
            .id("conversation-reply")
            .capture_action(cx.listener(Self::fold_paste))
            .capture_key_down(cx.listener(|view, _, _, cx| {
                if view.pastes.key() {
                    cx.notify()
                }
            }))
            .flex_none()
            .flex()
            .flex_col()
            .rounded(px(form.radius))
            .bg(palette.plate(REPLY_FILL))
            .border_1()
            .border_color(palette.plate(COMPOSER_RIM))
            .children(self.queued(&form, look, cx))
            .children(self.picked_chips(look, cx))
            .child(field)
            .child(self.choices(&form, look, window, cx))
    }

    fn queued(
        &self,
        form: &Composer,
        look: &Look,
        cx: &mut Context<Self>,
    ) -> Vec<gpui::AnyElement> {
        let Some(shown) = self.shown.as_ref() else {
            return Vec::new();
        };
        let palette = look.palette;
        let dim = palette.gray(SECONDARY);
        let glyph = |path: &'static str| {
            svg()
                .flex_none()
                .path(path)
                .size(px(PAGE_CHIP_FAVICON))
                .text_color(dim)
        };
        (shown.queued.iter().enumerate())
            .map(|(at, text)| {
                let agent = self.agent.clone();
                let send = held_button(
                    palette,
                    ("conversation-queued-send", at),
                    words::SEND_NOW,
                    false,
                )
                .when(look.a11y, |button| {
                    button.role(Role::Button).aria_label(words::SEND_NOW)
                })
                .on_click(cx.listener(move |view, _, _, cx| {
                    let agent = agent.clone();
                    (view.shell)
                        .update(cx, |shell, cx| {
                            shell.browser.task(agent, TaskAction::SendQueued(at), cx)
                        })
                        .ok();
                }))
                .relative()
                .children(self.queued_place("send", at));
                let agent = self.agent.clone();
                let words_queued = text.clone();
                let edit = div()
                    .id(("conversation-queued-edit", at))
                    .flex_none()
                    .cursor_pointer()
                    .hover(|style| style.opacity(HELD_BUTTON_HOVER))
                    .when(look.a11y, |edit| {
                        edit.role(Role::Button).aria_label(words::EDIT)
                    })
                    .relative()
                    .child(glyph("icons/pencil.svg"))
                    .children(self.queued_place("edit", at))
                    .on_click(cx.listener(move |view, _, window, cx| {
                        view.edit_queued(at, words_queued.clone(), window, cx);
                        let agent = agent.clone();
                        (view.shell)
                            .update(cx, |shell, cx| {
                                shell.browser.task(agent, TaskAction::RemoveQueued(at), cx)
                            })
                            .ok();
                    }));
                let agent = self.agent.clone();
                let remove = div()
                    .id(("conversation-queued-remove", at))
                    .flex_none()
                    .cursor_pointer()
                    .hover(|style| style.opacity(HELD_BUTTON_HOVER))
                    .when(look.a11y, |remove| {
                        remove.role(Role::Button).aria_label(words::REMOVE)
                    })
                    .relative()
                    .child(glyph("icons/x.svg"))
                    .children(self.queued_place("remove", at))
                    .on_click(cx.listener(move |view, _, _, cx| {
                        let agent = agent.clone();
                        (view.shell)
                            .update(cx, |shell, cx| {
                                shell.browser.task(agent, TaskAction::RemoveQueued(at), cx)
                            })
                            .ok();
                    }));
                let tipped = self.shell.clone();
                let clock_at = Rc::new(Cell::new(None::<Bounds<Pixels>>));
                let drawn = clock_at.clone();
                let clock = div()
                    .id(("conversation-queued-clock", at))
                    .flex_none()
                    .relative()
                    .when(look.a11y, |clock| {
                        clock.role(Role::Label).aria_label(words::SENDS_WHEN)
                    })
                    .child(glyph("icons/clock.svg"))
                    .child(
                        canvas(move |bounds, _, _| drawn.set(Some(bounds)), |_, _, _, _| {})
                            .absolute()
                            .size_full(),
                    )
                    .on_hover(move |hovered, _, cx| {
                        let Some(shell) = tipped.upgrade() else {
                            return;
                        };
                        let at = clock_at.get();
                        shell.update(cx, |shell, cx| {
                            let tip = at.filter(|_| *hovered).map(|at| {
                                let tip = crate::tooltip::Tip::named(words::SENDS_WHEN.into());
                                (tip, crate::tooltip::Anchor::under(at, shell.viewport))
                            });
                            shell.hover_tip(tip, cx);
                        });
                    });
                div()
                    .id(("conversation-queued", at))
                    .flex_none()
                    .min_h(px(form.field))
                    .px(px(form.field_x))
                    .flex()
                    .items_center()
                    .gap(px(CHIP_GAP))
                    .text_size(px(form.text))
                    .line_height(px(form.line))
                    .text_color(dim)
                    .child(clock)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .text_ellipsis()
                            .whitespace_nowrap()
                            .child(text.text.replace('\n', " ")),
                    )
                    .child(send)
                    .child(edit)
                    .child(remove)
                    .into_any_element()
            })
            .collect()
    }

    fn queued_place(&self, what: &'static str, at: usize) -> Option<gpui::Canvas<()>> {
        let drawn = self.queued_drawn.clone();
        crate::draws_logged().then(|| {
            canvas(
                move |bounds, _, _| {
                    if drawn.borrow_mut().insert((what, at), bounds) != Some(bounds) {
                        log!(
                            "browser: queued {what} {at} at {:.0} {:.0} {:.0} {:.0}",
                            f32::from(bounds.origin.x),
                            f32::from(bounds.origin.y),
                            f32::from(bounds.size.width),
                            f32::from(bounds.size.height)
                        );
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full()
        })
    }

    fn edit_queued(
        &mut self,
        _: usize,
        queued: crate::agents::task::Queued,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let crate::agents::task::Queued {
            text,
            pictures,
            pages,
        } = queued;
        self.pastes.put_back(pictures);
        for page in pages {
            (self.pastes).add_page(page.title, page.site, page.url);
        }
        let typed = self.reply.read(cx).text().to_string();
        let text: SharedString = match typed.trim().is_empty() {
            true => text.into(),
            false => format!("{text}\n{typed}").into(),
        };
        let caret = text.len();
        self.reply
            .update(cx, |reply, cx| reply.set_text(text, caret, window, cx));
        window.focus(&self.reply.focus_handle(cx), cx);
    }

    fn just_sent_by_press(&self, cx: &gpui::App) -> bool {
        let now = cx.background_executor().now();
        (self.sent_by_press.get()).is_some_and(|sent| now.duration_since(sent) < SENT_GUARD)
    }

    fn choices(
        &self,
        form: &Composer,
        look: &Look,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let shown = self.shown.as_ref();
        let tier = shown.map(|shown| shown.tier).unwrap_or_default();
        let typed = !self.reply.read(cx).text().trim().is_empty() || self.picked();
        let stoppable = shown.is_some_and(|shown| shown.stoppable);
        let round = match (stoppable, typed) {
            (true, false) => choices::Round::Stop,
            _ => choices::Round::Go { ready: typed },
        };
        let (said, go): (
            SharedString,
            Box<dyn Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App)>,
        ) = match round {
            choices::Round::Stop => (
                words::STOP.into(),
                Box::new(cx.listener(|view, _, _, cx| {
                    if !view.just_sent_by_press(cx) {
                        view.shell.update(cx, |shell, cx| shell.stop_talk(cx)).ok();
                    }
                })),
            ),
            choices::Round::Go { .. } => (
                words::REPLY.into(),
                Box::new(cx.listener(|view, _, window, cx| {
                    if !view.reply.read(cx).text().trim().is_empty() {
                        view.sent_by_press.set(Some(cx.background_executor().now()));
                    }
                    view.send_reply(window, cx)
                })),
            ),
        };
        let stop = (round == choices::Round::Stop).then(|| stop_told(self.stop_logged.clone()));
        let drawn = self.round_drawn.clone();
        let round_at: Box<dyn Fn(Bounds<Pixels>)> = Box::new(move |bounds| {
            drawn.set(Some(bounds));
            if let Some(stop) = &stop {
                stop(bounds);
            }
        });
        let level = choices::Trigger {
            id: LEVEL,
            at: self.level_drawn.clone(),
            click: Some(Box::new(
                cx.listener(|view, _, window, cx| view.level_menu(window, cx)),
            )),
        };
        let model =
            (shown.and_then(|shown| shown.model.clone())).map(|(mark, said, word, opens)| {
                let click: Option<Box<dyn Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App)>> =
                    opens.then(|| {
                        Box::new(cx.listener(|view, _, window, cx| view.model_menu(window, cx)))
                            as _
                    });
                let trigger = choices::Trigger {
                    id: MODEL,
                    at: self.model_drawn.clone(),
                    click,
                };
                (mark, said, word, trigger)
            });
        let model_least = match (&model, form.row.model_word) {
            (Some((_, _, word, _)), true) => {
                let first = word.split_whitespace().next().unwrap_or_default();
                let first = SharedString::from(first.to_string());
                crate::tooltip::text_width(
                    &first,
                    form.row.text,
                    gpui::FontWeight::NORMAL,
                    window.text_system(),
                )
                .ceil()
            }
            _ => 0.,
        };
        let effort = self.effort_said().map(|said| {
            let trigger = choices::Trigger {
                id: EFFORT,
                at: self.effort_drawn.clone(),
                click: Some(Box::new(
                    cx.listener(|view, _, window, cx| view.effort_menu(window, cx)),
                )),
            };
            (said, trigger)
        });
        let inks = self.inks(look);
        let plus = choices::plus_look(
            inks.dim,
            inks.plate,
            crate::tokens::command_bar::PLUS,
            crate::tokens::command_bar::CHOICES_MENU_DROP,
            look.a11y,
        );
        let plus = (self.plus).draw(
            "conversation-plus",
            self.reply_rows(false, cx),
            &plus,
            cx.entity_id(),
        );
        choices::row(choices::Row {
            form: form.row,
            inks,
            a11y: look.a11y,
            plus: Some(plus),
            added: Vec::new(),
            level: (tier, level),
            model,
            model_least,
            effort,
            held: (self.folder_chip(look, cx).into_iter())
                .chain(self.files_chip(look, cx))
                .map(|chip| chip.into_any_element())
                .chain(self.paste_chips(inks, look.a11y, cx))
                .collect(),
            open: self.menu_open,
            round: ("conversation-round", said, round, go),
            round_at: Some(round_at),
        })
    }

    fn kept(&mut self, _: Entity<TextInput>, kept: &Kept, cx: &mut Context<Self>) {
        let said = match kept {
            Kept::Long(text) => Some(self.pastes.add_text(text.clone())),
            Kept::Images(offered) => {
                let takes = (self.shown.as_ref()).is_none_or(|shown| shown.images_in);
                self.pastes.add_images(offered.clone(), takes)
            }
        };
        if let Some(said) = said {
            self.tell(said);
        }
        cx.notify();
    }

    fn paste_chips(
        &self,
        inks: choices::Inks,
        a11y: bool,
        cx: &mut Context<Self>,
    ) -> Vec<gpui::AnyElement> {
        let chips = self.pastes.chips();
        let mut held: Vec<gpui::AnyElement> = (chips.iter().enumerate())
            .map(|(at, chip)| {
                let expand = (!chip.image).then(|| -> choices::Click {
                    Box::new(
                        cx.listener(move |view, _, window, cx| view.expand_paste(at, window, cx)),
                    )
                });
                let remove: choices::Click = Box::new(cx.listener(move |view, _, _, cx| {
                    if let Some(said) = view.pastes.remove(at) {
                        view.tell(said);
                    }
                    cx.notify();
                }));
                choices::paste_chip(inks, a11y, ("conversation-paste", at), chip, expand, remove)
            })
            .collect();
        held.extend((self.pastes.hint()).map(|hint| choices::paste_hint(inks, a11y, hint)));
        held
    }

    fn expand_paste(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.reply.read(cx).text().to_string();
        let Some(text) = self.pastes.expand(at, &typed) else {
            return;
        };
        let caret = text.len();
        self.reply.update(cx, |input, cx| {
            input.set_text(text.into(), caret, window, cx)
        });
        window.focus(&self.reply.focus_handle(cx), cx);
        cx.notify();
    }

    fn fold_paste(
        &mut self,
        _: &crate::text_input::Undo,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let now = self.reply.read(cx).text().to_string();
        let Some(before) = self.pastes.fold(&now) else {
            return;
        };
        cx.stop_propagation();
        let caret = before.len();
        self.reply.update(cx, |input, cx| {
            input.set_text(before.into(), caret, window, cx)
        });
        cx.notify();
    }

    fn reply_rows(&self, searched: bool, cx: &mut Context<Self>) -> Vec<crate::plus::Row> {
        let view = cx.entity().downgrade();
        let tabs = crate::plus::Tabs {
            tabs: (self.shell.upgrade()).map_or_else(Vec::new, |shell| shell.read(cx).bar_tabs(cx)),
            picked: Rc::new(move |tab, cx| {
                view.update(cx, |view, cx| view.add_page(tab, cx)).ok();
            }),
        };
        let view = cx.entity().downgrade();
        let added = (self.shown.as_ref().is_some_and(|talk| talk.adds_files)).then(|| {
            Rc::new(move |paths, cx: &mut gpui::App| {
                view.update(cx, |view, cx| view.added(paths, cx)).ok();
            }) as crate::plus::Added
        });
        crate::plus::rows(Some(tabs), added, searched)
    }

    fn add_page(&mut self, tab: super::BarTab, cx: &mut Context<Self>) {
        let (title, site) = crate::plus::titled(&tab);
        self.pastes.add_page(title, site, tab.url.to_string());
        log!("browser: reply pages {}", self.pastes.pages().len());
        cx.notify();
    }

    fn reply_edited(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = self.reply.read(cx);
        if input.composing() {
            return;
        }
        let (now, caret) = (input.text().to_string(), input.selection().start);
        if now == self.reply_seen.0 {
            return;
        }
        let before = std::mem::replace(&mut self.reply_seen.0, now);
        let Some(at) = crate::plus::at_typed(&before, &self.reply_seen.0, caret) else {
            return;
        };
        let view = cx.entity().downgrade();
        let first: Rc<dyn Fn(&mut Window, &mut gpui::App)> = Rc::new(move |window, cx| {
            view.update(cx, |view, cx| view.take_at(at, window, cx))
                .ok();
        });
        let rows = crate::plus::after(self.reply_rows(true, cx), first);
        let drop = crate::tokens::command_bar::CHOICES_MENU_DROP;
        self.plus.open(rows, cx.entity_id(), drop, window, cx);
    }

    fn take_at(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let mut text = self.reply.read(cx).text().to_string();
        if !(text.get(at..)).is_some_and(|rest| rest.starts_with(crate::plus::AT_SIGNS)) {
            return;
        }
        text.remove(at);
        self.reply
            .update(cx, |input, cx| input.set_text(text.into(), at, window, cx));
    }

    pub(super) fn added(&mut self, paths: Vec<std::path::PathBuf>, cx: &mut Context<Self>) {
        let mut picked = Picked::default();
        for path in paths {
            if path.is_dir() {
                let granted = files::grant(&path, &files::Never::here(None));
                picked.folder = granted.or(picked.folder.take());
            } else if path.is_file() && !picked.files.contains(&path) {
                picked.files.push(path);
            }
        }
        if picked.folder.is_none() && picked.files.is_empty() {
            return;
        }
        let agent = self.agent.clone();
        (self.shell)
            .update(cx, |shell, cx| {
                shell.browser.task(agent, TaskAction::AddFiles(picked), cx)
            })
            .ok();
    }

    fn files_chip(&self, look: &Look, cx: &mut Context<Self>) -> Option<gpui::Stateful<gpui::Div>> {
        let palette = look.palette;
        let names = self.shown.as_ref()?.files.clone();
        if names.is_empty() {
            return None;
        }
        let drawn = self.files_drawn.clone();
        let chip = chip_ground(palette, "conversation-files")
            .ml(px(CHIP_GAP))
            .gap(px(PAGE_CHIP_GAP))
            .child(
                svg()
                    .flex_none()
                    .path("icons/file.svg")
                    .size(px(PAGE_CHIP_FAVICON))
                    .text_color(palette.text(TITLE)),
            )
            .child(files_words::files(names.len()))
            .relative()
            .children(crate::draws_logged().then(|| {
                canvas(move |bounds, _, _| drawn.set(Some(bounds)), |_, _, _, _| {})
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
            }))
            .on_click(cx.listener(move |view, _, window, cx| {
                let at = window.mouse_position();
                let items = (names.iter().enumerate())
                    .map(|(index, name)| {
                        let agent = view.agent.clone();
                        let remove: MenuAction = Box::new(move |shell, cx| {
                            shell.browser.task(agent, TaskAction::RemoveFile(index), cx)
                        });
                        let entry = MenuEntry {
                            checked: true,
                            ..MenuEntry::named(name.clone(), true)
                        };
                        (entry, remove)
                    })
                    .collect();
                (view.shell)
                    .update(cx, |shell, cx| shell.show_menu(items, at, None, cx))
                    .ok();
            }));
        Some(chip)
    }

    fn folder_chip(
        &self,
        look: &Look,
        cx: &mut Context<Self>,
    ) -> Option<gpui::Stateful<gpui::Div>> {
        let palette = look.palette;
        let name = self.shown.as_ref()?.folder.clone()?;
        let drawn = self.folder_drawn.clone();
        let chip = chip_ground(palette, "conversation-folder")
            .ml(px(CHIP_GAP))
            .gap(px(PAGE_CHIP_GAP))
            .child(
                svg()
                    .flex_none()
                    .path("icons/folder.svg")
                    .size(px(PAGE_CHIP_FAVICON))
                    .text_color(palette.text(TITLE)),
            )
            .child(clip(&name, QUOTED_CHARS as usize))
            .relative()
            .children(crate::draws_logged().then(|| {
                canvas(move |bounds, _, _| drawn.set(Some(bounds)), |_, _, _, _| {})
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
            }))
            .on_click(cx.listener(|view, _, window, cx| {
                let at = window.mouse_position();
                let agent = view.agent.clone();
                let revoke: MenuAction = Box::new(move |shell, cx| {
                    shell.browser.task(agent, TaskAction::RevokeFolder, cx)
                });
                let items = vec![(MenuEntry::new(files_words::REVOKE, true), revoke)];
                (view.shell)
                    .update(cx, |shell, cx| shell.show_menu(items, at, None, cx))
                    .ok();
            }));
        Some(chip)
    }

    fn ilo(
        &self,
        line: &IloLine,
        agent: &SharedString,
        look: &Look,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let palette = look.palette;
        let ink = palette.text(ILO_INK);
        let mark = 0..words::MARK.len();
        let marked = HighlightStyle {
            font_weight: Some(FontWeight::MEDIUM),
            ..Default::default()
        };
        let IloHead {
            said,
            name,
            quoted,
            count,
        } = ilo_head(&line.kind, agent);
        let named = quoted.map(|quoted| {
            let style = HighlightStyle {
                color: Some(palette.text(TITLE)),
                ..Default::default()
            };
            (quoted, style)
        });
        let highlights: Vec<_> = [(mark.clone(), marked)].into_iter().chain(named).collect();
        let glyph = crate::product::mark_path(ILO_GLYPH);
        let head = trace_line(
            look,
            TraceLine {
                glyph: Some(glyph),
                mark: Some((mark, super::display_face::family(cx))),
                highlights,
                words_drawn: Some((line.key, self.ilo_words_drawn.clone())),
                ..TraceLine::new(
                    LineKey::Ilo(line.key),
                    said.into(),
                    count.unwrap_or_default().into(),
                )
            },
        );
        let under = px(ILO_GLYPH + TRACE_GAP);
        let buttons = ilo::drawn(line, self.beside(cx));
        let held = !buttons.is_empty();
        let body = words::body(&line.kind, name.as_deref().unwrap_or("")).map(|body| match held {
            true => div()
                .relative()
                .text_size(px(HELD_REASON))
                .line_height(px(HELD_REASON_LINE))
                .text_color(palette.gray(TRACE_INK))
                .child(body)
                .child(words_told(line.key)),
            false => div()
                .pl(under)
                .mt(px(TEXT_TOP))
                .line_height(px(ILO_TEXT_LINE))
                .text_color(ink)
                .child(body),
        });
        let link = words::link(&line.kind).map(|words| {
            let drawn = self.ilo_links.clone();
            let key = line.key;
            div()
                .id(SharedString::from(format!("ilo-{key}-link")))
                .when(look.a11y, |link| link.role(Role::Link).aria_label(words))
                .relative()
                .when(!held, |link| link.pl(under).mt(px(NOTE_TOP)))
                .text_size(px(text::SMALL))
                .text_color(palette.gray(NOTE_INK))
                .cursor_pointer()
                .child(words)
                .child(
                    canvas(
                        move |bounds, _, _| _ = drawn.borrow_mut().insert(key, bounds),
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full(),
                )
                .on_click(cx.listener(|view, _, _, cx| view.open_off_limits(cx)))
        });
        let note = words::note(&buttons).map(|note| {
            div()
                .id(("ilo-note", line.key))
                .when(look.a11y, |under| under.role(Role::Label).aria_label(note))
                .text_size(px(HELD_NOTE))
                .line_height(px(HELD_NOTE_LINE))
                .text_color(answer_text_3(&palette))
                .child(note)
        });
        let row = held.then(|| {
            div().flex().flex_wrap().gap(px(HELD_BUTTONS_GAP)).children(
                (buttons.into_iter().enumerate())
                    .map(|(at, button)| self.ilo_button(line, (at, button), look, cx)),
            )
        });
        let under_line = match held {
            true => vec![
                div()
                    .pl(under)
                    .mt(px(HELD_TOP))
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap(px(HELD_GAP))
                    .children(body)
                    .children(link.map(|link| link.into_any_element()))
                    .children(row)
                    .children(note)
                    .into_any_element(),
            ],
            false => body
                .map(|body| body.into_any_element())
                .into_iter()
                .chain(link.map(|link| link.into_any_element()))
                .collect(),
        };
        div()
            .id(("ilo-line", line.key))
            .when(look.a11y, |group| {
                group.role(Role::Group).aria_label(ilo_spoken(line, agent))
            })
            .flex()
            .flex_col()
            .items_start()
            .mb(px(ILO_BELOW))
            .child(head)
            .children(under_line)
            .into_any_element()
    }

    fn ilo_button(
        &self,
        line: &IloLine,
        (at, button): (usize, IloButton),
        look: &Look,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let key = (line.key, button);
        let keyed = self
            .ilo_keys
            .as_ref()
            .is_some_and(|keys| keys.line == line.key);
        let ringed = self.ilo_ring(line.key) == Some(at);
        let stop = (keyed && at < ilo_keys::MOST).then(|| self.ilo_stops[at].clone());
        let tab = ilo::tab(&line.kind);
        let drawn = self.ilo_drawn.clone();
        let hovered = self.ilo_hovered.clone();
        let id = SharedString::from(format!("ilo-{}-{button:?}", line.key));
        held_button(look.palette, id, words::button(button), at == 0)
            .when(look.a11y, |chip| {
                chip.role(Role::Button).aria_label(words::button(button))
            })
            .relative()
            .child(
                canvas(
                    move |bounds, _, _| {
                        let mut drawn = drawn.borrow_mut();
                        if drawn.get(&key).is_none_or(|(was, _)| *was != bounds) {
                            drawn.insert(key, (bounds, Instant::now()));
                            log!("{}", ilo_keys::place(key, bounds));
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
            .when(button.widens(), |chip| {
                chip.on_hover(move |over, _, _| hovered.set(*over))
            })
            .when_some(stop, |chip, stop| {
                chip.track_focus(&stop).key_context(ilo_keys::CONTEXT)
            })
            .when(ringed, |mut chip| {
                let style = chip.style();
                *style = crate::keyboard_ring::ring(look.palette.ink)(style.clone());
                chip
            })
            .on_click(cx.listener(move |view, _, _, cx| view.press_ilo(key, tab, cx)))
    }

    fn open_off_limits(&mut self, cx: &mut Context<Self>) {
        self.shell
            .update(cx, |shell, cx| shell.browser.off_limits(cx))
            .ok();
    }

    fn press_ilo(&mut self, key: (usize, IloButton), tab: Option<u64>, cx: &mut Context<Self>) {
        let (line, button) = key;
        let stood = self.ilo_drawn.borrow().get(&key).map(|(_, since)| *since);
        if button.widens() && !stood.is_some_and(|since| armed(since, Instant::now())) {
            log!("browser: task {} {button:?} too soon", self.agent);
            return;
        }
        let action = match button {
            IloButton::Raise(tier) => Some(TaskAction::SetTier(tier)),
            IloButton::PagesBack => Some(TaskAction::PagesBack),
            IloButton::ShowPage => {
                if let Some(tab) = tab {
                    self.watch(tab, cx);
                }
                None
            }
            IloButton::NotNow => Some(TaskAction::NotNow(line)),
            IloButton::StartAgain => {
                self.start_again(cx);
                None
            }
        };
        if let Some(action) = action {
            self.act(action, cx);
        }
    }

    fn follow_on(&mut self, now: Instant) {
        if self.ilo_hovered.get() {
            self.motion.follow = None;
            return;
        }
        let Some(follow) = self.motion.follow.as_mut() else {
            return;
        };
        let offset = self.scroll.offset();
        let to = -f32::from(self.scroll.max_offset().y);
        let done = eased(follow.since, now, LAND);
        if f32::from(offset.y) > follow.set + 1. {
            self.motion.follow = None;
        } else if done >= 1. {
            self.scroll.scroll_to_bottom();
            self.motion.follow = None;
        } else {
            let y = follow.from + (to - follow.from) * done;
            self.scroll.set_offset(point(offset.x, px(y)));
            follow.set = y;
        }
    }
}

fn armed(since: Instant, now: Instant) -> bool {
    now.saturating_duration_since(since).as_secs_f32() >= ARM
}

fn risen(line: gpui::AnyElement, since: Option<Instant>, look: &Look) -> gpui::AnyElement {
    if since.is_none() {
        return line;
    }
    lifted(div().max_w_full().child(line), since, RISE, look).into_any_element()
}

fn lifted<E: Styled>(element: E, since: Option<Instant>, length: f32, look: &Look) -> E {
    let Some(since) = since else { return element };
    let (opacity, by) = motion::rise(Some(since), look.now, length, CHIPS_RISE, look.still);
    element.relative().top(px(by)).opacity(opacity)
}

fn rolled(
    new: SharedString,
    old: Option<&(SharedString, Instant)>,
    line: f32,
    look: &Look,
) -> gpui::AnyElement {
    let Some((old, since)) = old else {
        return div().flex_none().child(new).into_any_element();
    };
    let [(old_opacity, old_by), (new_opacity, new_by)] = motion::roll(*since, look.now, look.still);
    div()
        .flex_none()
        .relative()
        .overflow_y_hidden()
        .h(px(line))
        .child(
            div()
                .relative()
                .top(px(new_by))
                .opacity(new_opacity)
                .whitespace_nowrap()
                .child(new),
        )
        .child(
            div()
                .absolute()
                .left_0()
                .top(px(old_by))
                .opacity(old_opacity)
                .whitespace_nowrap()
                .child(old.clone()),
        )
        .into_any_element()
}

fn primary(palette: super::Palette) -> (Hsla, Hsla) {
    match palette.tone == Tone::Dark {
        true => (rgba(HELD_PRIMARY).into(), rgba(HELD_ON_PRIMARY).into()),
        false => (
            rgba(LIGHT_HELD_PRIMARY).into(),
            rgba(LIGHT_HELD_ON_PRIMARY).into(),
        ),
    }
}

fn way_back(
    palette: super::Palette,
    a11y: bool,
    id: impl Into<ElementId>,
    back: impl Fn(&mut gpui::App) + 'static,
    tip: impl Fn(Option<Bounds<Pixels>>, &mut gpui::App) + 'static,
) -> gpui::Stateful<gpui::Div> {
    let plate: Hsla = rgba(palette.toned(HELD_BUTTON_FILL, LIGHT_HELD_BUTTON_FILL)).into();
    let tip = Rc::new(tip);
    let drawn: Rc<Cell<Option<Bounds<Pixels>>>> = Rc::default();
    let at = drawn.clone();
    div()
        .id(id)
        .relative()
        .flex_none()
        .size(px(panel::WAY_BACK))
        .rounded(px(panel::WAY_BACK_RADIUS))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(move |style| style.bg(plate))
        .when(a11y, |button| {
            button.role(Role::Button).aria_label(words::RETURN_TAB)
        })
        .child(
            canvas(move |bounds, _, _| at.set(Some(bounds)), |_, _, _, _| {})
                .absolute()
                .size_full(),
        )
        .child(
            svg()
                .path(WAY_BACK_GLYPH)
                .size(px(panel::WAY_BACK_GLYPH))
                .text_color(palette.text(panel::WAY_BACK_INK)),
        )
        .on_hover({
            let tip = tip.clone();
            move |hovered, _, cx| tip(drawn.get().filter(|_| *hovered), cx)
        })
        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
            cx.stop_propagation();
            tip(None, cx);
        })
        .on_click(move |_, _, cx| {
            cx.stop_propagation();
            back(cx);
        })
}

const WAY_BACK_GLYPH: &str = "icons/tab-return.svg";

fn held_button(
    palette: super::Palette,
    id: impl Into<ElementId>,
    words: impl Into<SharedString>,
    first: bool,
) -> gpui::Stateful<gpui::Div> {
    let dark = palette.tone == Tone::Dark;
    let pick = |dark_value: u32, light_value: u32| -> Hsla {
        rgba(if dark { dark_value } else { light_value }).into()
    };
    let (fill, ink, weight) = match first {
        true => (primary(palette).0, primary(palette).1, FontWeight::SEMIBOLD),
        false => (
            pick(HELD_BUTTON_FILL, LIGHT_HELD_BUTTON_FILL),
            palette.text(TITLE),
            FontWeight::MEDIUM,
        ),
    };
    div()
        .id(id)
        .flex_none()
        .h(px(HELD_BUTTON))
        .px(px(HELD_BUTTON_X))
        .flex()
        .items_center()
        .rounded(px(HELD_BUTTON_RADIUS))
        .bg(fill)
        .hover(|style| style.opacity(HELD_BUTTON_HOVER))
        .cursor_pointer()
        .whitespace_nowrap()
        .text_size(px(HELD_BUTTON_TEXT))
        .line_height(px(HELD_BUTTON_TEXT_LINE))
        .font_weight(weight)
        .text_color(ink)
        .child(words.into())
}

const LEVEL: &str = "conversation-level";
const MODEL: &str = "conversation-model";
const EFFORT: &str = "conversation-effort";

fn open_told(tab: u64, at: Rc<Cell<Option<Bounds<Pixels>>>>) -> impl Fn(Bounds<Pixels>) + 'static {
    move |bounds| {
        if at.replace(Some(bounds)) != Some(bounds) {
            log!(
                "browser: page row open {tab} at {:.0} {:.0} {:.0} {:.0}",
                f32::from(bounds.origin.x),
                f32::from(bounds.origin.y),
                f32::from(bounds.size.width),
                f32::from(bounds.size.height)
            );
        }
    }
}

fn words_told(line: usize) -> impl IntoElement {
    thread_local! {
        static TOLD: RefCell<HashMap<usize, Bounds<Pixels>>> = RefCell::default();
    }
    canvas(
        move |bounds, _, _| {
            if TOLD.with_borrow_mut(|told| told.insert(line, bounds)) != Some(bounds) {
                log!(
                    "browser: ilo line {line} words at {:.0} {:.0} {:.0} {:.0}",
                    f32::from(bounds.origin.x),
                    f32::from(bounds.origin.y),
                    f32::from(bounds.size.width),
                    f32::from(bounds.size.height)
                );
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

fn stop_told(logged: Rc<Cell<Option<Bounds<Pixels>>>>) -> impl Fn(Bounds<Pixels>) + 'static {
    move |bounds| {
        if logged.replace(Some(bounds)) != Some(bounds) {
            log!(
                "browser: task stop at {:.0} {:.0} {:.0} {:.0}",
                f32::from(bounds.origin.x),
                f32::from(bounds.origin.y),
                f32::from(bounds.size.width),
                f32::from(bounds.size.height)
            );
        }
    }
}

struct Composer {
    radius: f32,
    field: f32,
    field_x: f32,
    text: f32,
    line: f32,
    row: choices::Form,
}

impl Composer {
    fn of(standing: bool) -> Self {
        let stage = choices::Form {
            height: COMPOSER_ROW,
            under: COMPOSER_ROW_UNDER,
            left: COMPOSER_ROW_X,
            right: COMPOSER_ROW_X,
            gap: COMPOSER_ROW_GAP,
            round: COMPOSER_ROUND,
            arrow: COMPOSER_ARROW,
            square: COMPOSER_SQUARE,
            square_radius: COMPOSER_SQUARE_RADIUS,
            ..choices::Form::BAR
        };
        match standing {
            false => Composer {
                radius: COMPOSER_RADIUS,
                field: COMPOSER_FIELD,
                field_x: COMPOSER_FIELD_X,
                text: COMPOSER_TEXT,
                line: COMPOSER_LINE,
                row: stage,
            },
            true => Composer {
                radius: panel::COMPOSER_RADIUS,
                field: panel::COMPOSER_FIELD,
                field_x: panel::COMPOSER_FIELD_X,
                text: panel::COMPOSER_TEXT,
                line: panel::COMPOSER_LINE,
                row: choices::Form {
                    height: panel::COMPOSER_ROW,
                    left: panel::COMPOSER_ROW_X,
                    right: panel::COMPOSER_ROW_X,
                    level_x: panel::COMPOSER_LEVEL_X,
                    text: panel::COMPOSER_LEVEL,
                    line: panel::COMPOSER_LEVEL_LINE,
                    mark: false,
                    model_dim: true,
                    round: panel::COMPOSER_ROUND,
                    arrow: panel::COMPOSER_ARROW,
                    square: panel::COMPOSER_SQUARE,
                    round_space: panel::COMPOSER_ROUND_SPACE,
                    model_word: true,
                    ..stage
                },
            },
        }
    }
}

fn assistant_words(palette: super::Palette, text: SharedString) -> gpui::Div {
    div()
        .border_l(px(SAID_RULE))
        .border_color(palette.text(SAID_INK))
        .pl(px(SAID_GAP))
        .text_color(palette.gray(TRACE_INK))
        .child(text)
}

fn trace_ink(palette: &super::Palette) -> Hsla {
    palette.gray(TRACE_INK)
}

fn answer_text_3(palette: &super::Palette) -> Hsla {
    match palette.tone {
        Tone::Dark => rgba(TEXT_3).into(),
        Tone::Light => rgba(LIGHT_TEXT_3).into(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Bubble {
    share: f32,
    top: f32,
    bottom: f32,
    x: f32,
    text: f32,
    line: f32,
}

impl Bubble {
    fn of(standing: bool) -> Self {
        match standing {
            true => Bubble {
                share: panel::BUBBLE_SHARE,
                top: panel::BUBBLE_Y,
                bottom: panel::BUBBLE_Y,
                x: panel::BUBBLE_X,
                text: panel::BUBBLE_TEXT,
                line: panel::BUBBLE_LINE,
            },
            false => Bubble {
                share: BUBBLE_SHARE,
                top: BUBBLE_TOP,
                bottom: BUBBLE_BOTTOM,
                x: BUBBLE_X,
                text: TEXT,
                line: TEXT_LINE,
            },
        }
    }
}

fn bubble_fill(palette: &super::Palette) -> Hsla {
    match palette.tone {
        Tone::Dark => palette.plate(crate::tokens::group::FILL),
        Tone::Light => rgba(LIGHT_BUBBLE_FILL).into(),
    }
}

fn mixed(from: Hsla, to: Hsla, done: f32) -> Hsla {
    let (from, to) = (from.to_rgb(), to.to_rgb());
    let at = |a: f32, b: f32| a + (b - a) * done;
    gpui::Rgba {
        r: at(from.r, to.r),
        g: at(from.g, to.g),
        b: at(from.b, to.b),
        a: at(from.a, to.a),
    }
    .into()
}

fn nest() -> gpui::Div {
    div()
        .relative()
        .flex()
        .flex_col()
        .items_start()
        .gap(px(STRETCH_GAP))
}

#[derive(Debug, PartialEq)]
enum Follows {
    Not,
    AtOnce,
    Eased,
}

fn follows(grew: bool, opening: bool, pinned: bool, moves: bool) -> Follows {
    match (grew, opening, pinned, moves) {
        (false, ..) => Follows::Not,
        (_, true, ..) => Follows::AtOnce,
        (_, _, false, _) => Follows::Not,
        (_, _, true, false) => Follows::AtOnce,
        (_, _, true, true) => Follows::Eased,
    }
}

fn said(lines: &[Line]) -> usize {
    (lines.iter())
        .map(|line| match line {
            Line::Said(text) => text.len(),
            _ => 0,
        })
        .sum()
}

fn steps(lines: &[Line]) -> usize {
    (lines.iter())
        .map(|line| match line {
            Line::Trace(trace) => trace.items.len(),
            Line::Step(_) => 1,
            _ => 0,
        })
        .sum()
}

type WordsDrawn = Rc<RefCell<HashMap<usize, (Bounds<Pixels>, gpui::TextLayout)>>>;

#[derive(Clone, Copy, Debug, PartialEq)]
struct LineInks {
    words: Hsla,
    note: Hsla,
    glyph: Hsla,
    pointed: Option<Hsla>,
}

struct TraceLine {
    key: LineKey,
    glyph: Option<&'static str>,
    favicon: Option<Arc<Image>>,
    knot: Option<bool>,
    quiet: bool,
    mark: Option<(std::ops::Range<usize>, SharedString)>,
    highlights: Vec<(std::ops::Range<usize>, HighlightStyle)>,
    words_drawn: Option<(usize, WordsDrawn)>,
    failed: bool,
    title: SharedString,
    note: SharedString,
    chevron: Option<f32>,
    shimmers: Option<Option<f32>>,
    heard: Option<String>,
    head: Option<bool>,
    alpha: f32,
    note_alpha: f32,
    chevron_alpha: f32,
    glyph_alpha: f32,
    rolled: Option<(SharedString, Instant)>,
    joined: bool,
    selects: Option<u64>,
}

impl TraceLine {
    fn new(key: impl Into<LineKey>, title: SharedString, note: SharedString) -> Self {
        TraceLine {
            key: key.into(),
            glyph: None,
            favicon: None,
            knot: None,
            quiet: false,
            mark: None,
            highlights: Vec::new(),
            words_drawn: None,
            failed: false,
            title,
            note,
            chevron: None,
            shimmers: None,
            heard: None,
            head: None,
            alpha: 1.,
            note_alpha: 1.,
            chevron_alpha: 1.,
            glyph_alpha: 1.,
            rolled: None,
            joined: false,
            selects: None,
        }
    }

    fn inks(&self, palette: &super::Palette) -> LineInks {
        let ilos = self.mark.is_some();
        let words = match self.shimmers {
            _ if ilos => palette.text(ILO_INK),
            Some(None) => palette.text(TITLE),
            Some(Some(_)) => palette.lit(TRACE_INK, SHIMMER, 1.),
            None => trace_ink(palette),
        };
        let opens = self.chevron.is_some();
        let lit = opens && !matches!(self.shimmers, Some(Some(_)));
        LineInks {
            words,
            note: match self.shimmers {
                Some(None) => palette.text(TITLE),
                _ => trace_ink(palette),
            },
            glyph: match ilos {
                true => palette.text(MARK_INK),
                false => palette.glyph(TRACE_GLYPH_ALPHA),
            },
            pointed: lit.then(|| palette.text(TITLE)),
        }
    }

    fn note_at_right(&self) -> bool {
        self.mark.is_none() && self.head.is_none() && !self.joined
    }

    fn note_parts(&self) -> [String; 3] {
        let lead = if self.joined { " \u{b7}" } else { "" };
        let space = if self.joined { " " } else { "" };
        match self.note.split_once(' ') {
            Some((count, rest)) => [lead.into(), format!("{space}{count}"), format!(" {rest}")],
            None => [lead.into(), format!("{space}{}", self.note), String::new()],
        }
    }

    #[cfg(test)]
    fn text(&self) -> String {
        match self.note.is_empty() {
            true => self.title.to_string(),
            false if self.joined => format!("{}{}", self.title, self.note_parts().concat()),
            false => format!("{} {}", self.title, self.note_parts().concat()),
        }
    }
}

enum HelperRow {
    Known(TraceLine),
    Step,
    Nothing,
}

fn under_row(line: gpui::AnyElement, first: bool) -> gpui::AnyElement {
    div()
        .flex_none()
        .w_full()
        .pl(px(TRACE_GLYPH + TRACE_GAP))
        .when(first, |line| {
            line.pt(px(HELPER_QUIET_TOP - HELPER_NAME_LINE))
        })
        .child(line)
        .into_any_element()
}

fn helper_row(
    step: &TraceStep,
    name: &SharedString,
    page: Option<&HelperPage>,
    time: Option<String>,
) -> HelperRow {
    match helper_line(step, name, page, time) {
        Some(line) => HelperRow::Known(line),
        None if step.title.is_empty() => HelperRow::Nothing,
        None => HelperRow::Step,
    }
}

fn helper_line(
    step: &TraceStep,
    name: &SharedString,
    page: Option<&HelperPage>,
    time: Option<String>,
) -> Option<TraceLine> {
    let known = match name.is_empty() {
        false => name.clone(),
        true => (page.map(|page| page.title.clone())).filter(|title| !title.is_empty())?,
    };
    let time = time.unwrap_or_default().into();
    let mut line = TraceLine::new(LineKey::Helper(step.key), known, time);
    line.knot = Some(step.running);
    Some(line)
}

fn split_began(run: &[pages::Paged]) -> Option<Instant> {
    (run.iter())
        .filter_map(|each| match each {
            pages::Paged::Item(_, TraceItem::Helper { began, .. }) => *began,
            _ => None,
        })
        .min()
}

fn helper_time(split: Instant, ended: Option<Instant>, now: Instant) -> String {
    let to = ended.unwrap_or(now);
    crate::agents::task::duration(to.saturating_duration_since(split).as_secs().max(1))
}

fn summary_line(trace: &Trace, now: Instant) -> TraceLine {
    let (title, note) = fold_words(trace, now);
    TraceLine {
        head: Some(trace.took.is_none()),
        ..TraceLine::new(Fold::Trace(trace.key), title, note)
    }
}

fn fold_words(trace: &Trace, now: Instant) -> (SharedString, SharedString) {
    let summary =
        (trace.took).and_then(|took| words::summary(&trace.folded(), trace.helpers(), took));
    if let Some(summary) = summary {
        return (summary.into(), "".into());
    }
    let so_far = (trace.started).map_or(0, |started| {
        now.saturating_duration_since(started).as_secs()
    });
    let (title, note) = words::fold(trace.took, so_far.max(1));
    (title.into(), note.into())
}

pub(super) fn step_words(step: &TraceStep) -> (SharedString, SharedString) {
    match step.says.is_empty() {
        true => (step.title.clone(), step.description.clone()),
        false => (step.says.words().into(), step.title.clone()),
    }
}

fn notes_folded(items: &[TraceItem], hidden: &[usize]) -> Vec<usize> {
    let mut folded = Vec::new();
    let mut notes = Vec::new();
    for (index, item) in items.iter().enumerate() {
        match item {
            TraceItem::Said(_) => notes.push(index),
            TraceItem::Step(step) if hidden.contains(&step.key) => folded.append(&mut notes),
            TraceItem::Step(_) | TraceItem::Helper { .. } => notes.clear(),
            TraceItem::Thinking => {}
        }
    }
    folded
}

fn trace_steps(trace: &Trace) -> impl Iterator<Item = &TraceStep> {
    (trace.items.iter())
        .filter_map(|item| match item {
            TraceItem::Step(step) | TraceItem::Helper { step, .. } => Some(step),
            TraceItem::Said(_) | TraceItem::Thinking => None,
        })
        .flat_map(|step| match &step.opens {
            Opens::Steps(tabs) => std::iter::once(step).chain(tabs.iter()).collect(),
            _ => vec![step],
        })
}

#[derive(Clone, Copy)]
enum LineKey {
    Fold(Fold),
    Thinking(usize),
    Ilo(usize),
    Split(usize),
    Helper(usize),
    Skill(usize),
}

impl From<Fold> for LineKey {
    fn from(fold: Fold) -> Self {
        LineKey::Fold(fold)
    }
}

fn trace_line(look: &Look, line: TraceLine) -> gpui::Stateful<gpui::Div> {
    let palette = look.palette;
    let parts = line.note_parts();
    let at_right = line.note_at_right();
    let inks = line.inks(&palette);
    let TraceLine {
        key,
        glyph,
        favicon,
        knot,
        quiet,
        mark,
        highlights,
        words_drawn,
        failed,
        title,
        note: description,
        chevron,
        shimmers,
        heard,
        head,
        alpha,
        note_alpha,
        chevron_alpha,
        glyph_alpha,
        rolled,
        joined,
        selects,
    } = line;
    let [lead, count, rest] = parts;
    let space = if joined { " " } else { "" };
    let read = (look.a11y && mark.is_none()).then(|| match (heard, description.is_empty()) {
        (Some(heard), _) => heard,
        (None, true) => title.to_string(),
        (None, false) => format!("{title} {description}"),
    });
    let (id, group): (ElementId, SharedString) = match key {
        LineKey::Ilo(key) => (("ilo", key).into(), format!("ilo-{key}").into()),
        LineKey::Thinking(key) => (
            ("trace-thinking", key).into(),
            format!("trace-thinking-{key}").into(),
        ),
        LineKey::Split(key) => (
            ("trace-split", key).into(),
            format!("trace-split-{key}").into(),
        ),
        LineKey::Helper(key) => (
            ("trace-helper", key).into(),
            format!("trace-helper-{key}").into(),
        ),
        LineKey::Skill(key) => (
            ("trace-skill", key).into(),
            format!("trace-skill-{key}").into(),
        ),
        LineKey::Fold(Fold::Trace(key)) => (("trace", key).into(), format!("trace-{key}").into()),
        LineKey::Fold(Fold::Step(key)) => (
            ("trace-step", key).into(),
            format!("trace-step-{key}").into(),
        ),
        LineKey::Fold(Fold::Group(key)) => (
            ("trace-group", key).into(),
            format!("trace-group-{key}").into(),
        ),
        LineKey::Fold(Fold::Earlier(key)) => (
            ("trace-earlier", key).into(),
            format!("trace-earlier-{key}").into(),
        ),
        LineKey::Fold(Fold::HelperEarlier(key)) => (
            ("trace-helper-earlier", key).into(),
            format!("trace-helper-earlier-{key}").into(),
        ),
        LineKey::Fold(Fold::Helper(key)) => (
            ("trace-helper-did", key).into(),
            format!("trace-helper-did-{key}").into(),
        ),
    };
    let LineInks {
        words,
        note,
        glyph: glyph_ink,
        pointed,
    } = inks;
    let ilos = mark.is_some();
    let glyph = glyph.map(|glyph| {
        let size = if ilos { ILO_GLYPH } else { TRACE_GLYPH };
        let mut color = glyph_ink;
        color.a *= glyph_alpha;
        let path = if failed { "icons/x.svg" } else { glyph };
        match favicon {
            Some(favicon) if !failed => img(favicon).flex_none().size(px(size)).into_any_element(),
            _ => svg()
                .flex_none()
                .path(path)
                .size(px(size))
                .text_color(color)
                .into_any_element(),
        }
    });
    let knot_drawn = knot.map(|working| {
        crate::product::mark(TRACE_GLYPH, &palette)
            .opacity(if working { 1. } else { KNOT_DONE })
            .into_any_element()
    });
    let first = |part: gpui::AnyElement| match ilos {
        true => div()
            .flex_none()
            .h(px(TRACE_LINE))
            .flex()
            .items_center()
            .child(part)
            .into_any_element(),
        false => part,
    };
    let opens = chevron.is_some();
    let chevron = chevron.map(|open| {
        svg()
            .flex_none()
            .path("icons/chevron-down.svg")
            .size(px(TRACE_CHEVRON))
            .text_color(palette.glyph(TRACE_GLYPH_ALPHA))
            .opacity(chevron_alpha)
            .when(open < 1., |glyph| {
                glyph.with_transformation(Transformation::rotate(Radians(-FRAC_PI_2 * (1. - open))))
            })
    });
    let noted = !description.is_empty();
    let description = match rolled {
        Some((was, since)) if !rest.is_empty() => div()
            .flex_none()
            .flex()
            .child(lead)
            .child(self::rolled(
                count.into(),
                Some(&(format!("{space}{was}").into(), since)),
                TRACE_LINE,
                look,
            ))
            .child(rest)
            .into_any_element(),
        _ => div()
            .flex_none()
            .child(format!("{lead}{count}{rest}"))
            .into_any_element(),
    };
    let hover = group.clone();
    #[cfg(test)]
    let named = group.to_string();
    let mut laid = None;
    let title = div()
        .min_w_0()
        .when(at_right, |title| title.flex_1())
        .map(|title| match ilos {
            true => title
                .relative()
                .py(px((TRACE_LINE - ILO_TEXT_LINE) / 2.))
                .line_height(px(ILO_TEXT_LINE)),
            false => title.truncate(),
        })
        .opacity(alpha)
        .text_color(words)
        .when(head == Some(true), |title| {
            title.font_weight(FontWeight::MEDIUM)
        })
        .when_some(pointed, |title, pointed| {
            title.group_hover(hover, move |style| style.text_color(pointed))
        })
        .child(match shimmers {
            Some(Some(phase)) => shimmering(&palette, title, phase).into_any_element(),
            _ if mark.is_none()
                && let Some(words) = selects =>
            {
                (look.selection)
                    .text(words, 0, title)
                    .highlights(highlights)
                    .into_any_element()
            }
            _ => {
                let text = StyledText::new(title)
                    .with_highlights(highlights)
                    .with_font_family_overrides(mark);
                laid = Some(text.layout().clone());
                text.into_any_element()
            }
        })
        .children(words_drawn.zip(laid).map(|((key, drawn), laid)| {
            canvas(
                move |bounds, _, _| _ = drawn.borrow_mut().insert(key, (bounds, laid)),
                |_, _, _, _| {},
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full()
        }));
    #[cfg(test)]
    let title = title.child(drawn_as(&look.rows_drawn, format!("{named}-words")));
    let line = div()
        .id(id)
        .when_some(read, |line, read| line.role(Role::Label).aria_label(read))
        .group(group)
        .flex_none()
        .flex()
        .gap(px(TRACE_GAP))
        .rounded(px(NAV_RADIUS))
        .map(|line| match ilos {
            true => line.max_w_full().min_h(px(TRACE_LINE)).items_start(),
            false => line
                .mx(px(-TRACE_HANG))
                .when(at_right, |line| line.self_stretch())
                .relative()
                .h(px(match (head, knot, quiet) {
                    (Some(_), ..) => FOLD_HEAD,
                    (_, Some(_), _) => HELPER_NAME_LINE,
                    (.., true) => HELPER_QUIET_LINE,
                    _ => TRACE_LINE,
                }))
                .when(head.is_some(), |line| line.gap(px(FOLD_GAP)))
                .px(px(TRACE_HANG))
                .items_center()
                .whitespace_nowrap()
                .text_size(px(if quiet { HELPER_QUIET_TEXT } else { TRACE_TEXT }))
                .line_height(px(match (knot, quiet) {
                    (Some(_), _) => HELPER_NAME_LINE,
                    (_, true) => HELPER_QUIET_LINE,
                    _ => TRACE_TEXT_LINE,
                })),
        })
        .when(opens, |line| {
            line.cursor_pointer()
                .hover(move |style| style.bg(palette.plate(TRACE_HOVER)))
        })
        .children(glyph.map(first))
        .children(knot_drawn)
        .map(|line| {
            let note = noted.then(|| {
                first(
                    div()
                        .flex_none()
                        .opacity(note_alpha)
                        .text_color(note)
                        .when(knot.is_some(), |time| time.text_size(px(HELPER_TIME)))
                        .child(description)
                        .into_any_element(),
                )
            });
            match joined {
                true => line.child(
                    div()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .child(title)
                        .children(note),
                ),
                false => line.child(title).children(note),
            }
        })
        .children(chevron);
    #[cfg(test)]
    let line = line.child(drawn_as(&look.rows_drawn, named));
    line
}

#[cfg(test)]
type RowsDrawn = Rc<RefCell<HashMap<String, Bounds<Pixels>>>>;

#[cfg(test)]
fn drawn_as(rows: &RowsDrawn, name: String) -> impl IntoElement {
    let rows = rows.clone();
    canvas(
        move |bounds, _, _| _ = rows.borrow_mut().insert(name, bounds),
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

fn slid_column(wide: f32, open: f32) -> (f32, f32) {
    let rest = |open: f32| {
        let room = wide - (RAIL_WIDTH + RAIL_EDGE) * open;
        let inset = ((room - COLUMN) / 2.).max(INSET);
        let lines = (COLUMN + 2. * TRACE_HANG).min(room - 2. * INSET);
        (inset, (room - lines) / 2. - inset)
    };
    let ((inset, hang), (beside, hung)) = (rest(0.), rest(1.));
    (inset + (beside - inset) * open, hang + (hung - hang) * open)
}

fn rail_slid(opening: bool, since: Instant, now: Instant, still: bool) -> Option<(f32, f32)> {
    let gone = now.saturating_duration_since(since).as_secs_f32();
    let part = gone / crate::motion::LARGE;
    (part < 1.).then(|| match still {
        false => {
            let moved = crate::motion::large(gone);
            (if opening { moved } else { 1. - moved }, 1.)
        }
        true => {
            let there = part >= 0.5;
            (
                if opening == there { 1. } else { 0. },
                (1. - 2. * part).abs(),
            )
        }
    })
}

const SPLIT_GLYPH: &str = "icons/git-fork.svg";

const PAGE_GLYPH: &str = "icons/globe.svg";

fn shimmering(palette: &super::Palette, title: SharedString, phase: f32) -> StyledText {
    let count = title.chars().count().max(1) as f32;
    let middle = -SHIMMER_BAND + (1. + 2. * SHIMMER_BAND) * phase;
    let highlights: Vec<_> = (title.char_indices().enumerate())
        .map(|(index, (at, char))| {
            let along = (index as f32 + 0.5) / count;
            let near = (1. - (along - middle).abs() / SHIMMER_BAND).max(0.);
            let highlight = palette.lit_highlight(TRACE_INK, SHIMMER, near);
            (at..at + char.len_utf8(), highlight)
        })
        .collect();
    StyledText::new(title).with_highlights(highlights)
}

struct Look {
    palette: super::Palette,
    now: Instant,
    still: bool,
    asked_favicon: Option<Arc<Image>>,
    helper_pages: Vec<HelperPage>,
    thread_pages: Vec<(u64, SharedString)>,
    behind: bool,
    standing: bool,
    a11y: bool,
    selection: Selection,
    skill_icons: HashMap<&'static str, Arc<Image>>,
    #[cfg(test)]
    rows_drawn: RowsDrawn,
}

struct HelperPage {
    tab: u64,
    title: SharedString,
}

impl Look {
    fn helper_page(&self, tab: u64) -> Option<&HelperPage> {
        self.helper_pages.iter().find(|page| page.tab == tab)
    }

    fn shimmer(&self, since: Instant) -> Option<f32> {
        (!self.still).then(|| ((self.now - since).as_secs_f32() / crate::motion::LOOP).fract())
    }
}

impl Shell {
    pub(super) fn page_row_shown(&self, tab: u64, cx: &gpui::App) -> PageRow {
        let Some(talk) = self.talk.as_ref().filter(|_| self.task_standing()) else {
            return PageRow::default();
        };
        talk.view
            .read(cx)
            .page_row_for(tab, self.task_strip_open(tab))
    }

    fn favicon_at(&self, url: &str) -> Option<Arc<Image>> {
        (self.tabs.values())
            .find(|tab| tab.page.url.as_ref() == url)
            .and_then(|tab| tab.favicon.clone())
    }

    fn helper_pages(&self, agent: &SharedString, tabs: Vec<u64>) -> Vec<HelperPage> {
        if !self.task_cards.iter().any(|card| card.agent == *agent) {
            return Vec::new();
        }
        let page = |tab: u64| HelperPage {
            tab,
            title: (self.tabs.get(&tab))
                .map_or_else(SharedString::default, |tab| tab.title.clone()),
        };
        tabs.into_iter().map(page).collect()
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Linked {
    Page(u64),
    Web(SharedString),
}

fn linked_to(pages: &[(u64, SharedString)], url: &SharedString) -> Option<Linked> {
    if let Some(tab) = thread_tab(pages, url) {
        return Some(Linked::Page(tab));
    }
    let web = url.starts_with("https://") || url.starts_with("http://");
    web.then(|| Linked::Web(url.clone()))
}

fn link_tip(url: &str) -> Option<(SharedString, SharedString)> {
    let parsed = url::Url::parse(url).ok()?;
    let host = cut_middle(parsed.host_str()?, LINK_TIP_MOST);
    let rest = cut_middle(&parsed[url::Position::AfterHost..], LINK_TIP_MOST);
    Some((host.into(), rest.into()))
}

fn cut_middle(text: &str, most: usize) -> String {
    let text: String = text.chars().filter(|c| !c.is_control()).collect();
    let count = text.chars().count();
    if count <= most {
        return text;
    }
    let head = (most - 1) / 2;
    let start: String = text.chars().take(head).collect();
    let end: String = text.chars().skip(count - (most - 1 - head)).collect();
    format!("{start}\u{2026}{end}")
}

fn without_sign_in(url: &str) -> Option<String> {
    let mut parsed = url::Url::parse(url).ok()?;
    if parsed.username().is_empty() && parsed.password().is_none() {
        return None;
    }
    parsed.set_username("").ok()?;
    parsed.set_password(None).ok()?;
    Some(parsed.into())
}

const LINK_TIP_MOST: usize = 48;

fn mono(cx: &gpui::App) -> &'static str {
    static MONO: std::sync::OnceLock<&'static str> = std::sync::OnceLock::new();
    MONO.get_or_init(|| crate::face::mono(&cx.text_system().all_font_names()))
}

fn part(
    fading: &[(std::ops::Range<usize>, f32)],
    from: usize,
    length: usize,
) -> Vec<(std::ops::Range<usize>, f32)> {
    let end = from + length;
    (fading.iter())
        .filter_map(|(range, alpha)| {
            let (start, stop) = (range.start.max(from), range.end.min(end));
            (start < stop).then(|| (start - from..stop - from, *alpha))
        })
        .collect()
}

fn honest(mut inline: Inline) -> Inline {
    for (_, url) in &mut inline.links {
        if let Some(bare) = without_sign_in(url) {
            *url = bare.into();
        }
    }
    let mut links = inline.links.clone();
    links.sort_by_key(|(range, _)| std::cmp::Reverse(range.start));
    for (range, url) in links {
        let Some(words) = inline.text.get(range.clone()) else {
            continue;
        };
        let address =
            words.contains("://") || (words.contains('.') && !words.contains(char::is_whitespace));
        let host = crate::agents::fence::host_of;
        let signed_in = without_sign_in(words.trim()).is_some();
        let elsewhere = match (host(words), host(url.as_ref())) {
            (Some(said), Some(real)) => address && said != real,
            _ => false,
        };
        if !(signed_in || elsewhere) {
            continue;
        }
        let grown = url.len() as isize - range.len() as isize;
        let moved = |at: usize, end: bool| match at {
            at if at <= range.start => at,
            at if at >= range.end => (at as isize + grown) as usize,
            _ if end => range.start + url.len(),
            _ => range.start,
        };
        let map = |each: &std::ops::Range<usize>| moved(each.start, false)..moved(each.end, true);
        inline.text.replace_range(range.clone(), url.as_ref());
        for (each, _) in &mut inline.styled {
            *each = map(each);
        }
        for (each, _) in &mut inline.links {
            *each = map(each);
        }
    }
    inline
}

fn thread_tab(pages: &[(u64, SharedString)], url: &str) -> Option<u64> {
    let bare = |url: &str| {
        let url = url.split('#').next().unwrap_or(url);
        url.strip_suffix('/').unwrap_or(url).to_string()
    };
    let url = bare(url);
    (pages.iter())
        .find(|(_, page)| bare(page) == url)
        .map(|(tab, _)| *tab)
}

fn helper_tabs(lines: &[Line]) -> Vec<u64> {
    let traces = lines.iter().filter_map(|line| match line {
        Line::Trace(trace) => Some(&trace.items),
        _ => None,
    });
    (traces.flatten())
        .filter_map(|item| match item {
            TraceItem::Helper { tab, .. } => *tab,
            _ => None,
        })
        .collect()
}

impl Render for TalkView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.a11y = window.is_a11y_active();
        self.step_ilo_keys(window, cx);
        if self.reply_seen.1.is_none() {
            self.reply_seen.0 = self.reply.read(cx).text().to_string();
            let heard = cx.observe_in(&self.reply, window, |view: &mut Self, _, window, cx| {
                view.reply_edited(window, cx)
            });
            self.reply_seen.1 = Some(heard);
        }
        let now = clock();
        let still = crate::motion::still(cx);
        let asked = self
            .shown
            .as_ref()
            .and_then(|shown| shown.page.as_ref())
            .map(|page| page.url.clone());
        let helpers =
            (self.shown.as_ref()).map_or_else(Vec::new, |shown| helper_tabs(&shown.lines));
        let thread_tabs: Vec<u64> = (self.shown.as_ref()).map_or_else(Vec::new, |shown| {
            shown.tabs.iter().map(|(tab, _)| *tab).collect()
        });
        let Some(look) = self.shell.upgrade().map(|shell| {
            let shell = shell.read(cx);
            let asked_favicon = asked.and_then(|url| shell.favicon_at(&url));
            Look {
                palette: shell.palette,
                now,
                still,
                asked_favicon,
                helper_pages: shell.helper_pages(&self.agent, helpers),
                skill_icons: (thread_tabs.iter())
                    .filter_map(|tab| {
                        let tab = shell.tabs.get(tab)?;
                        let skill = notes::note_for(&tab.page.url)?;
                        Some((skill.name, tab.favicon.clone()?))
                    })
                    .collect(),
                thread_pages: (thread_tabs.into_iter())
                    .filter_map(|tab| Some((tab, shell.tabs.get(&tab)?.page.url.clone())))
                    .collect(),
                behind: shell.task_page_going_back(),
                standing: shell.task_standing(),
                a11y: self.a11y,
                selection: self.selection.clone(),
                #[cfg(test)]
                rows_drawn: {
                    self.rows_drawn.borrow_mut().clear();
                    self.rows_drawn.clone()
                },
            }
        }) else {
            return div().into_any_element();
        };
        self.selection.begin_frame(look.palette.selection());
        self.settle_folds(now, still);
        if look.standing
            && let Some(tab) = self.beside(cx)
        {
            self.visited.insert(tab);
        }
        let viewport = (window.viewport_size(), look.standing);
        if std::mem::replace(&mut self.viewport, viewport) != viewport
            && (self.at_end() || self.motion.follow.is_some())
        {
            self.scroll.scroll_to_bottom();
            self.motion.follow = None;
        }
        self.level_drawn.set(None);
        self.folder_drawn.set(None);
        self.files_drawn.set(None);
        self.plus.forget();
        self.reply_drawn.set(None);
        self.chip_drawn.set(None);
        self.sign_drawn.set(None);
        self.composer_drawn.set(None);
        self.speaker_drawn.set(None);
        let busy = self.motion.settle(now);
        self.follow_on(now);
        self.motion.live = true;
        let shimmers = self.moving(still);
        let sign = (self.shown.as_ref()).and_then(|shown| Knot::of(shown.stoppable, &shown.live));
        let headed = self.replies || !look.standing;
        let strength = (self.sign).strength(sign, now, headed && knot::moves(window, cx));
        if !self.folding.is_empty() || busy {
            window.request_animation_frame();
        } else if (shimmers || strength.is_some())
            && let Some(shell) = self.shell.upgrade()
        {
            shell.read(cx).breath.keep();
            cx.defer(move |cx| shell.update(cx, |shell, cx| shell.breath.arm(cx)));
        }
        match self.next_second(now).filter(|_| !(shimmers && !still)) {
            Some(wait) if self.tick.is_none() => {
                self.tick = Some(cx.spawn(async move |view, cx| {
                    cx.background_executor().timer(wait).await;
                    _ = view.update(cx, |view, cx| {
                        view.tick = None;
                        cx.notify();
                    });
                }));
            }
            Some(_) => {}
            None => self.tick = None,
        }
        if std::mem::replace(&mut self.shimmering, shimmers) != shimmers {
            match shimmers {
                true => log!("browser: task {} shimmers", self.agent),
                false => log!("browser: task {} still", self.agent),
            }
        }
        let palette = look.palette;
        let lines = div()
            .id("conversation-lines")
            .size_full()
            .track_scroll(&self.scroll)
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .px(px(TRACE_HANG))
            .pb(px(LINES_BELOW))
            .children(self.lines(&look, cx));
        #[cfg(test)]
        let lines = lines.child(drawn_as(&look.rows_drawn, "conversation-lines".into()));
        let on_column = |child: gpui::AnyElement| {
            div()
                .w_full()
                .flex()
                .justify_center()
                .child(div().w_full().max_w(px(COLUMN)).child(child))
        };
        let shut = |part: gpui::Div| {
            part.relative()
                .when(look.behind, |part| part.child(unpressed()))
        };
        let pages = (self.shown.as_ref()).is_some_and(|shown| !shown.tabs.is_empty());
        let standing = look.standing;
        let was_standing = self.drawn_standing.replace(standing);
        let wide = (self.drawn_at.get())
            .filter(|_| !was_standing)
            .map_or(window.viewport_size().width, |area| area.size.width);
        let across = pages && !standing && f32::from(wide) < RAIL_BREAKPOINT;
        let held = look.behind
            || (self.shell.upgrade())
                .is_some_and(|shell| shell.read(cx).watched_task_page().is_some());
        let (rail_open, opacity, sliding) = self.rail_open(
            self.shown.as_ref().map(|_| pages),
            !across && !standing,
            now,
            still,
        );
        let slid =
            (sliding && !standing && !across).then(|| slid_column(f32::from(wide), rail_open));
        let middle = shut(
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .flex()
                .justify_center()
                .mb(px(REPLY_GAP))
                .when_some(slid, |middle, (_, hang)| middle.mx(px(hang)))
                .when(standing, |middle| {
                    middle
                        .px(px(panel::BODY_X - TRACE_HANG))
                        .pt(px(panel::BODY_TOP))
                })
                .child(
                    div()
                        .size_full()
                        .max_w(px(COLUMN + 2. * TRACE_HANG))
                        .child(lines),
                ),
        );
        let foot = |part: gpui::Div| part.when(standing, |part| part.px(px(panel::FOOT)));
        let head = match standing {
            true => self.panel_head(&look, strength, cx),
            false => on_column(self.header(&look, strength, cx).into_any_element()),
        };
        let column = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .when(!standing, |column| {
                let inset = slid.map_or(INSET, |(inset, _)| inset);
                column.px(px(inset)).pt(px(TOP))
            })
            .pb(px(if standing { panel::FOOT } else { REPLY_BOTTOM }))
            .flex()
            .flex_col()
            .text_size(px(TEXT))
            .line_height(px(TEXT_LINE))
            .text_color(palette.text(TITLE))
            .child(shut(head))
            .children(across.then(|| {
                div()
                    .flex_none()
                    .w_full()
                    .mb(px(RAIL_GAP))
                    .child(
                        self.tiles
                            .over(self.rail(true, &look, cx), self.drawn.clone(), held),
                    )
            }))
            .child(middle)
            .children(
                standing
                    .then(|| self.page_row(&look, cx))
                    .flatten()
                    .map(|row| shut(foot(row))),
            )
            .children(
                (self.replies || !standing)
                    .then(|| shut(foot(on_column(self.composer(&look, window, cx))))),
            );
        let beside = pages && !across && !standing;
        let rail = (rail_open > 0.).then(|| {
            div()
                .flex_none()
                .w(px((RAIL_WIDTH + RAIL_EDGE) * rail_open))
                .h_full()
                .overflow_hidden()
                .child(
                    div()
                        .w(px(RAIL_WIDTH))
                        .h_full()
                        .py(px(RAIL_EDGE))
                        .flex()
                        .flex_col()
                        .children(beside.then(|| {
                            (self.tiles).over(
                                self.rail(false, &look, cx),
                                self.drawn.clone(),
                                held || sliding,
                            )
                        })),
                )
        });
        if sliding {
            window.request_animation_frame();
        }
        if !pages {
            self.drawn.borrow_mut().clear();
            self.crashed_drawn.borrow_mut().clear();
            self.tiles.end_all(cx);
        } else if standing {
            self.tiles.end_all(cx);
        }
        let column = div()
            .size_full()
            .flex()
            .when(opacity < 1., |column| column.opacity(opacity))
            .child(column)
            .children(rail);
        let drawn = self.drawn_at.clone();
        let root = div()
            .id("conversation")
            .key_context(KEY_CONTEXT)
            .on_action(cx.listener(|view, _: &SendReply, window, cx| view.send_reply(window, cx)))
            .capture_action(
                cx.listener(|view, _: &crate::text_input::Backspace, _, cx| {
                    if view.unpick_last(cx) {
                        cx.stop_propagation();
                    }
                }),
            )
            .on_action(cx.listener(|view, _: &SendReplyOtherWay, window, cx| {
                view.send_reply_as(true, window, cx)
            }))
            .on_action(cx.listener(|view, _: &crate::text_input::Up, window, cx| {
                view.recall(true, window, cx)
            }))
            .on_action(
                cx.listener(|view, _: &crate::text_input::Down, window, cx| {
                    view.recall(false, window, cx)
                }),
            )
            .on_action(cx.listener(Self::ilo_press))
            .on_action(cx.listener(Self::ilo_next))
            .on_action(cx.listener(Self::ilo_back))
            .on_action(cx.listener(Self::ilo_leave))
            .size_full()
            .flex()
            .justify_center()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .relative()
            .child(column)
            .child(
                canvas(move |bounds, _, _| drawn.set(Some(bounds)), |_, _, _, _| {})
                    .absolute()
                    .size_full(),
            )
            .children(self.ghost(&look))
            .children(self.announcer());
        self.selection
            .keys(div().size_full().child(root))
            .into_any_element()
    }
}

struct IloHead {
    said: String,
    name: Option<String>,
    quoted: Option<std::ops::Range<usize>>,
    count: Option<String>,
}

fn ilo_head(kind: &IloKind, agent: &str) -> IloHead {
    let (own, name) = words::head(kind, agent);
    let own = format!("{} {own}", words::MARK);
    let name = name.map(|name| clip(&name, QUOTED_CHARS as usize));
    let (said, quoted) = match &name {
        Some(name) => {
            let (mut said, quoted) = words::with_name(kind, &own, name);
            said.extend(words::tail(kind));
            (said, Some(quoted))
        }
        None => (own, None),
    };
    let count = match kind {
        IloKind::Stopped { count, .. } => words::count(*count),
        _ => None,
    };
    IloHead {
        said,
        name,
        quoted,
        count,
    }
}

fn ilo_spoken(line: &IloLine, agent: &str) -> String {
    let IloHead {
        mut said,
        name,
        count,
        ..
    } = ilo_head(&line.kind, agent);
    let body = words::body(&line.kind, name.as_deref().unwrap_or(""));
    for more in count.into_iter().chain(body) {
        said.push(' ');
        said.push_str(&more);
    }
    said
}

fn group(key: &impl std::hash::Hash) -> u64 {
    use std::hash::{BuildHasher as _, BuildHasherDefault, DefaultHasher};
    BuildHasherDefault::<DefaultHasher>::default().hash_one(key)
}

struct SaidBlock {
    block: Block,
    chars: usize,
}

impl SaidBlock {
    fn honest(block: Block) -> Rc<SaidBlock> {
        let block = block.map(honest);
        let chars = (block.texts().into_iter())
            .map(|text| text.text.chars().count())
            .sum();
        Rc::new(SaidBlock { block, chars })
    }
}

#[derive(Default)]
struct SaidParse {
    source: SharedString,
    writing: bool,
    stream: markdown::Stream,
    settled: Vec<Rc<SaidBlock>>,
    settled_plain: Vec<String>,
    blocks: Rc<Vec<Rc<SaidBlock>>>,
    plain: Option<SharedString>,
}

impl SaidParse {
    fn update(&mut self, text: &SharedString, writing: bool) {
        self.source = text.clone();
        self.writing = writing;
        self.plain = None;
        if !writing {
            self.forget_settled();
            let blocks = markdown::blocks(text).into_iter().map(SaidBlock::honest);
            self.blocks = Rc::new(blocks.collect());
            return;
        }
        let tail = match self.stream.step(text) {
            markdown::Step::Whole => {
                self.forget_settled();
                text.as_ref()
            }
            markdown::Step::Grew { settled, tail } => {
                for block in settled {
                    self.settled_plain.push(plain_line(block.clone()));
                    self.settled.push(SaidBlock::honest(block));
                }
                tail
            }
        };
        let mut blocks = self.settled.clone();
        blocks.extend(markdown::writing(tail).into_iter().map(SaidBlock::honest));
        self.blocks = Rc::new(blocks);
    }

    fn forget_settled(&mut self) {
        self.stream = markdown::Stream::default();
        self.settled.clear();
        self.settled_plain.clear();
    }

    fn plain(&mut self) -> SharedString {
        if let Some(plain) = &self.plain {
            return plain.clone();
        }
        let tail = &self.source[self.stream.settled_len()..];
        let tail = markdown::blocks(tail).into_iter().map(plain_line);
        let lines: Vec<String> = self.settled_plain.iter().cloned().chain(tail).collect();
        let plain: SharedString = lines.join("\n").into();
        self.plain = Some(plain.clone());
        plain
    }
}

#[cfg(test)]
fn plain(text: &str) -> String {
    let lines = markdown::blocks(text).into_iter().map(plain_line);
    lines.collect::<Vec<_>>().join("\n")
}

fn plain_line(block: Block) -> String {
    match block {
        Block::Paragraph(text) | Block::Heading { text, .. } | Block::Code(text) => addressed(text),
        Block::Item { marker, text, .. } if marker.is_empty() => addressed(text),
        Block::Item { marker, text, .. } => format!("{marker} {}", addressed(text)),
        Block::Table { head, rows } => (std::iter::once(head).chain(rows))
            .map(|row| {
                row.into_iter()
                    .map(addressed)
                    .collect::<Vec<_>>()
                    .join("\t")
            })
            .collect::<Vec<_>>()
            .join("\n"),
    }
}

fn source(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = (["https://", "http://"].iter())
        .filter_map(|scheme| rest.find(scheme))
        .min()
    {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let end = rest
            .find(|char: char| char.is_whitespace() || "()<>[]\"'`".contains(char))
            .unwrap_or(rest.len());
        match without_sign_in(&rest[..end]) {
            Some(bare) => out.push_str(&bare),
            None => out.push_str(&rest[..end]),
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

fn addressed(inline: markdown::Inline) -> String {
    let inline = honest(inline);
    let mut text = inline.text;
    let mut links = inline.links;
    links.sort_by_key(|(range, _)| std::cmp::Reverse(range.end));
    for (range, url) in links {
        if text.get(range.clone()) != Some(url.as_ref()) && text.is_char_boundary(range.end) {
            text.insert_str(range.end, &format!(" ({url})"));
        }
    }
    text
}

fn unpressed() -> gpui::Div {
    div()
        .absolute()
        .left_0()
        .top_0()
        .size_full()
        .block_mouse_except_scroll()
}

#[cfg(test)]
mod reply_tests;
#[cfg(test)]
mod selection_tests;
#[cfg(test)]
mod spoken_tests;
#[cfg(test)]
pub(super) mod tests;

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct PageRow {
    pub(super) case: Option<RowCase>,
    pub(super) stop: bool,
    pub(super) back: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum RowCase {
    Working(SharedString),
    Ended(SharedString),
}

impl RowCase {
    pub(super) fn button(&self) -> Option<StripStop> {
        match self {
            RowCase::Working(_) => None,
            RowCase::Ended(_) => Some(StripStop::Open),
        }
    }

    pub(super) fn said(&self) -> Option<&SharedString> {
        match self {
            RowCase::Working(said) => Some(said),
            RowCase::Ended(_) => None,
        }
    }
}

fn under_way(lines: &[Line]) -> Option<&TraceStep> {
    let step = match lines.last()? {
        Line::Trace(trace) => match trace.items.last()? {
            TraceItem::Step(step) => step,
            _ => return None,
        },
        Line::Step(step) => step,
        _ => return None,
    };
    (step.running && !step.failed).then_some(step)
}
