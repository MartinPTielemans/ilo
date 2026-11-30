use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;
use std::time::Instant;

use crate::list_keys::Named;
use gpui::{
    App, Bounds, ClipboardItem, Context, Entity, EventEmitter, FocusHandle, Focusable, FontWeight,
    Global, KeyBinding, Pixels, Render, SharedString, Window, actions, canvas, div, prelude::*, px,
    svg,
};

use crate::dialog::{Question, Return, Tone};
use crate::settings_rows::{
    Look, SLIDE, button, detailed_row, end, frame, group, named_button, ring, row, stop_switch,
    text as row_text,
};
use crate::text_input::TextInput;
use crate::tokens::menu::{DARK_DESTRUCTIVE, LIGHT_DESTRUCTIVE};
use crate::tokens::settings::sync;
use crate::tokens::settings::{
    BUTTONS_TOP, END_GAP, HEADER_GAP, HEADING_BOTTOM, HEADING_TOP, PADDING, ROW_X, STATUS_DOT,
    STATUS_DOT_GAP, WORD_GAP, WORD_NUMBER, WORD_SPACE, WORDS_COLUMNS,
};
use crate::tokens::text;

actions!(account, [Keep, Leave]);

const COPIED: Duration = Duration::from_secs(2);
pub const WORDS_KEPT: Duration = Duration::from_secs(90);
#[cfg(not(target_os = "linux"))]
pub const COPIED_NOTE: &str =
    "Copied for this device only. The clipboard forgets them in a minute and a half.";
#[cfg(target_os = "linux")]
pub const COPIED_NOTE: &str = "Copied. The clipboard forgets them in a minute and a half.";
pub(crate) const REFUSED_WORDS: &str = "These aren't 24 recovery words. Check each one.";
pub(crate) const ASK_ANOTHER: &str = "Ask a device already signed in to add this one.";
pub(crate) const FINISH_SIGN_IN: &str = crate::agents::sign_in::CHATGPT_WAITING;
pub(crate) const GOOGLE: &str = "Continue with Google";
pub(crate) const GOOGLE_UNFINISHED: &str = "Google sign-in didn't finish.";
const GOOGLE_ROW: &str = "Google sign-in";
pub(crate) const GOOGLE_REMOVE_FAILED: &str = "Couldn't remove Google sign-in. Try again.";
pub const SECRET_HINT: &str = "x-kde-passwordManagerHint";

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Status {
    #[default]
    SignedOut,
    SigningIn,
    FirstDevice,
    NeedsSecret,
    Pairing,
    On,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Problem {
    WrongWords,
    Declined,
    Expired,
    Removed,
    Server,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct State {
    pub status: Status,
    pub problem: Option<Problem>,
    pub server: SharedString,
    pub default_server: bool,
    pub email: SharedString,
    pub code: SharedString,
    pub settings: bool,
    pub extensions: bool,
    pub google: bool,
    pub google_email: SharedString,
    pub google_remove_failed: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Choice {
    Settings,
    Extensions,
}

#[derive(Default)]
pub struct Synced(pub State);

impl Global for Synced {}

pub fn synced(cx: &App) -> State {
    cx.try_global::<Synced>()
        .map(|synced| synced.0.clone())
        .unwrap_or_default()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Trouble {
    Offline,
    ServerError,
    Refused { kind: Kind, count: u32 },
    SignIn,
    Throttled,
    Stopped,
    Update,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Spaces,
    Bookmarks,
    Passwords,
    OpenTabs,
    Settings,
    Extensions,
    Other,
}

impl Kind {
    fn words(self) -> Option<&'static str> {
        match self {
            Kind::Spaces => Some("Spaces"),
            Kind::Bookmarks => Some("bookmarks"),
            Kind::Passwords => Some("passwords"),
            Kind::OpenTabs => Some("open tabs"),
            Kind::Settings => Some("settings"),
            Kind::Extensions => Some("extensions"),
            Kind::Other => None,
        }
    }
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Activity {
    pub synced: SharedString,
    pub trouble: Option<Trouble>,
    pub since: SharedString,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AccountEvent {
    Finished,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Device {
    pub id: SharedString,
    pub name: SharedString,
    pub os: SharedString,
    pub current: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Pairing {
    pub id: SharedString,
    pub name: SharedString,
    pub os: SharedString,
    pub code: SharedString,
    pub asked: SharedString,
    pub signed_in: SharedString,
}

pub trait Host {
    fn set_server(&self, server: &str) -> bool;
    fn sign_in(&self);
    fn sign_in_google(&self);
    fn read_google(&self);
    fn remove_google(&self);
    fn cancel(&self);
    fn sign_out(&self);
    fn recovery_words(&self) -> String;
    fn enter_recovery_words(&self, words: &str) -> bool;
    fn start_over(&self);
    fn request_pairing(&self);
    fn read_devices(&self);
    fn remove_device(&self, id: &str);
    fn choose(&self, what: Choice, on: bool);
    fn activity(&self) -> Activity;
    fn open_sync_details(&self, cx: &mut App);
    fn delete_account(&self);
    fn copy_secret(&self, text: &str, kept: Duration, cx: &mut App);
    fn confirm(
        &self,
        message: String,
        detail: String,
        action: &'static str,
        on_return: Return,
        confirmed: Box<dyn FnOnce(&mut App)>,
        window: &mut Window,
        cx: &mut App,
    );
}

struct Words {
    words: Vec<String>,
    copied: Option<Instant>,
}

struct Field {
    input: Entity<TextInput>,
    refused: bool,
    focus: bool,
}

pub struct Account {
    host: Rc<dyn Host>,
    focus: FocusHandle,
    state: State,
    devices: Option<Vec<Device>>,
    activity: Activity,
    words: Option<Words>,
    server: Option<Field>,
    entering: Option<Field>,
    asked: bool,
    drawn: Rc<RefCell<HashMap<String, Bounds<Pixels>>>>,
    google_trip: bool,
    google_unfinished: bool,
    google_read: bool,
    look: Look,
    step: bool,
    a11y: bool,
    switched: Option<(Choice, Instant)>,
}

impl EventEmitter<AccountEvent> for Account {}

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("enter", Keep, Some("AccountField")),
        KeyBinding::new("escape", Leave, Some("AccountField")),
    ]);
}

pub fn copy_for(text: &str, kept: Duration, cx: &mut App) {
    cx.write_to_clipboard(ClipboardItem::new_string_with_metadata(
        text.to_owned(),
        SECRET_HINT.to_owned(),
    ));
    let text = text.to_owned();
    cx.spawn(async move |cx| {
        cx.background_executor().timer(kept).await;
        cx.update(|cx| {
            if crate::clipboard::holds_own(cx, &text) {
                cx.write_to_clipboard(ClipboardItem::new_string(String::new()));
            }
        });
    })
    .detach();
}

pub fn grouped(code: &str) -> String {
    match code.len() == 6 && code.is_ascii() {
        true => format!("{}\u{a0}{}", &code[..3], &code[3..]),
        false => code.to_owned(),
    }
}

pub fn pairing_question(pairing: &Pairing) -> Question {
    let name = given(&pairing.name);
    let said = match (name.is_empty(), given(&pairing.os)) {
        (true, os) if os.is_empty() => String::new(),
        (true, os) => format!("It says it runs {os}, which nothing checks. "),
        (false, os) if os.is_empty() => format!("It calls itself “{name}”, which nothing checks. "),
        (false, os) => format!("It calls itself “{name}” on {os}, which nothing checks. "),
    };
    let code = grouped(&pairing.code);
    let signed_in = match pairing.signed_in.is_empty() {
        true => String::new(),
        false => format!("It signed in to your account {}. ", pairing.signed_in),
    };
    Question {
        choice: None,
        icon: None,
        message: format!("Add the device that asked at {}?", pairing.asked).into(),
        detail: format!("{signed_in}{said}Add it only if the device in front of you shows {code}.")
            .into(),
        list: Vec::new(),
        action: "Add".into(),
        cancel: "Not me".into(),
        tone: Tone::Accent,
        also: None,
        fields: Vec::new(),
        check: None,
        on_return: Return::Cancel,
    }
}

fn given(text: &str) -> String {
    const LONGEST: usize = 40;
    let line: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
    match line.chars().count() > LONGEST {
        true => format!("{}…", line.chars().take(LONGEST - 1).collect::<String>()),
        false => line,
    }
}

pub fn since(past: f64) -> String {
    let minutes = (past / 60_000.).floor().max(0.) as u64;
    let (count, unit) = match minutes {
        0 => return "just now".into(),
        1..60 => (minutes, "minute"),
        60..2880 => (minutes / 60, "hour"),
        _ => (minutes / 1440, "day"),
    };
    format!("{count} {unit}{} ago", if count == 1 { "" } else { "s" })
}

pub fn synced_when(at: f64, day_starts: [f64; 4]) -> String {
    if at <= 0. {
        return String::new();
    }
    let [today, yesterday, ..] = day_starts;
    if at >= today {
        format!("at {}", clock(at, today))
    } else if at >= yesterday {
        format!("yesterday at {}", clock(at, yesterday))
    } else {
        let days = ((yesterday - at) / 86_400_000.).floor() as u64 + 2;
        format!("{days} days ago")
    }
}

pub fn since_when(at: f64, day_starts: [f64; 4]) -> String {
    let when = synced_when(at, day_starts);
    match when.strip_suffix(" ago") {
        Some(days) => format!("for {days}"),
        None if when.is_empty() => when,
        None => format!("since {}", when.strip_prefix("at ").unwrap_or(&when)),
    }
}

pub fn clock(at: f64, today: f64) -> String {
    let minutes = ((at - today) / 60_000.).floor().rem_euclid(24. * 60.) as u32;
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

pub(crate) fn problem_text(problem: Problem) -> &'static str {
    match problem {
        Problem::WrongWords => "These words are for another account.",
        Problem::Declined => "Your other device didn't add this one.",
        Problem::Expired => "No device added this one in time.",
        Problem::Removed => "This device was removed from your account.",
        Problem::Server => "Couldn't reach the server. Try again in a while.",
    }
}

impl Account {
    pub fn new(host: Rc<dyn Host>, cx: &mut Context<Self>) -> Self {
        Account {
            host,
            focus: cx.focus_handle(),
            state: State::default(),
            devices: None,
            activity: Activity::default(),
            words: None,
            server: None,
            entering: None,
            asked: false,
            google_trip: false,
            google_unfinished: false,
            google_read: false,
            drawn: Rc::default(),
            a11y: false,
            switched: None,
            look: Look::settings(true),
            step: false,
        }
    }

    pub fn as_step(mut self) -> Account {
        self.step = true;
        self
    }

    pub fn set_look(&mut self, look: Look, cx: &mut Context<Self>) {
        if self.look != look {
            self.look = look;
            cx.notify();
        }
    }

    pub fn keeping_words(&self) -> bool {
        self.words.is_some() || self.state.status == Status::FirstDevice
    }

    pub fn state(&self) -> &State {
        &self.state
    }

    pub fn device_count(&self) -> Option<usize> {
        self.devices
            .as_ref()
            .map(Vec::len)
            .filter(|&count| count > 0)
    }

    pub fn read_activity(&mut self, cx: &mut Context<Self>) {
        let activity = match self.state.status {
            Status::On => self.host.activity(),
            _ => Activity::default(),
        };
        if activity != self.activity {
            self.activity = activity;
            cx.notify();
        }
    }

    pub fn set_state(&mut self, state: State, cx: &mut Context<Self>) {
        if state == self.state {
            self.read_activity(cx);
            return;
        }
        log!("browser: account {:?} {:?}", state.status, state.problem);
        if (state.settings, state.extensions) != (self.state.settings, self.state.extensions) {
            log!(
                "browser: account syncs settings {} extensions {}",
                state.settings,
                state.extensions
            );
        }
        let was = self.state.status;
        if state.status != Status::On {
            self.devices = None;
            self.google_read = false;
        }
        match state.status {
            Status::SignedOut if was == Status::SigningIn => {
                self.google_unfinished = std::mem::take(&mut self.google_trip);
            }
            Status::SignedOut | Status::SigningIn => {}
            _ => {
                self.google_trip = false;
                self.google_unfinished = false;
            }
        }
        match state.status {
            Status::SignedOut | Status::SigningIn => {
                self.asked = false;
                self.entering = None;
                self.words = None;
            }
            Status::FirstDevice => self.entering = None,
            Status::On if matches!(was, Status::NeedsSecret | Status::Pairing) => {
                self.entering = None;
            }
            _ => {}
        }
        if let Some(entering) = &mut self.entering {
            entering.refused = false;
        }
        let had_server = !self.state.server.is_empty();
        let finished = state.status == Status::On && was != Status::On && self.words.is_none();
        self.state = state;
        self.read_activity(cx);
        if finished {
            cx.emit(AccountEvent::Finished);
        }
        let signed_out = self.state.status == Status::SignedOut;
        match self.no_server() {
            true if signed_out && self.server.is_none() => self.change_server(cx),
            false if !had_server => self.server = None,
            _ => {}
        }
        cx.notify();
    }

    fn no_server(&self) -> bool {
        self.state.server.is_empty()
    }

    pub fn set_devices(&mut self, devices: Vec<Device>, cx: &mut Context<Self>) {
        self.devices = Some(devices);
        cx.notify();
    }

    pub fn drawn(&self, name: &str) -> Option<Bounds<Pixels>> {
        self.drawn.borrow().get(name).copied()
    }

    fn ask_what_shows(&mut self) {
        if self.words.is_some() {
            return;
        }
        match self.state.status {
            Status::FirstDevice => {
                let words = self.host.recovery_words();
                if !words.is_empty() {
                    self.show_words(words);
                }
            }
            Status::NeedsSecret if !self.asked && self.entering.is_none() => {
                if self.state.problem.is_none() {
                    self.asked = true;
                    self.host.request_pairing();
                }
            }
            Status::On if self.devices.is_none() => {
                self.devices = Some(Vec::new());
                self.host.read_devices();
            }
            _ => {}
        }
        if self.state.status == Status::On && self.state.google && !self.google_read {
            self.google_read = true;
            self.host.read_google();
        }
    }

    fn show_words(&mut self, words: String) {
        let words = words.split_whitespace().map(str::to_owned).collect();
        self.words = Some(Words {
            words,
            copied: None,
        });
    }

    fn server_name(&self) -> SharedString {
        match self.state.default_server {
            true => env!("PRODUCT_NAME").into(),
            false => host_of(&self.state.server).to_owned().into(),
        }
    }

    pub fn sign_in(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.no_server() {
            true if !self.keep_server(window, cx) => return,
            true => {}
            false => self.server = None,
        }
        self.google_trip = false;
        self.google_unfinished = false;
        self.host.sign_in();
        cx.notify();
    }

    pub fn sign_in_google(&mut self, cx: &mut Context<Self>) {
        if !self.state.google || self.no_server() {
            return;
        }
        self.server = None;
        self.google_trip = true;
        self.google_unfinished = false;
        self.host.sign_in_google();
        cx.notify();
    }

    pub(crate) fn google_unfinished(&self) -> bool {
        self.google_unfinished && self.state.problem.is_none()
    }

    pub(crate) fn google_line(&self) -> Option<&'static str> {
        self.state
            .google_remove_failed
            .then_some(GOOGLE_REMOVE_FAILED)
    }

    fn remove_google(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let host = self.host.clone();
        self.host.confirm(
            "Remove Google sign-in?".into(),
            format!(
                "You'll sign in with a code sent to {} instead. To use Google sign-in again, \
                 enter a code once.",
                self.state.google_email
            ),
            "Remove",
            Return::Action,
            Box::new(move |_| host.remove_google()),
            window,
            cx,
        );
    }

    fn change_server(&mut self, cx: &mut Context<Self>) {
        let server = self.state.server.clone();
        let colors = crate::settings_rows::field_colors(cx, |account: &Self| account.look);
        let input = cx.new(|cx| {
            TextInput::new("https://", cx)
                .spoken("Sync Server Address")
                .follows(colors)
                .with_text(server)
        });
        self.server = Some(Field {
            input,
            refused: false,
            focus: true,
        });
        cx.notify();
    }

    fn keep_server(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let no_server = self.no_server();
        let Some(field) = &mut self.server else {
            return false;
        };
        let server = field.input.read(cx).text().trim().to_owned();
        let kept = !server.is_empty()
            && (server == self.state.server.as_ref() || self.host.set_server(&server));
        field.refused = !kept;
        if kept && !no_server {
            self.server = None;
        }
        if kept {
            window.focus(&self.focus, cx);
        }
        cx.notify();
        kept
    }

    pub(crate) fn enter_words(&mut self, cx: &mut Context<Self>) {
        if self.state.status == Status::Pairing {
            self.host.cancel();
        }
        let colors = crate::settings_rows::field_colors(cx, |account: &Self| account.look);
        let input = cx.new(|cx| {
            TextInput::new("24 words", cx)
                .spoken("Recovery Words")
                .follows(colors)
        });
        self.entering = Some(Field {
            input,
            refused: false,
            focus: true,
        });
        cx.notify();
    }

    pub(crate) fn keep_words(&mut self, cx: &mut Context<Self>) {
        let Some(field) = &mut self.entering else {
            return;
        };
        let words = field.input.read(cx).text().to_owned();
        field.refused = !self.host.enter_recovery_words(&words);
        cx.notify();
    }

    pub(crate) fn open_field(&self) -> Option<Entity<TextInput>> {
        (self.server.as_ref().or(self.entering.as_ref())).map(|field| field.input.clone())
    }

    pub(crate) fn leave_field(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let stays = self.no_server() && self.server.is_some();
        if !stays && self.server.take().is_none() {
            self.entering = None;
        }
        window.focus(&self.focus, cx);
        cx.notify();
    }

    pub(crate) fn ask_again(&mut self, cx: &mut Context<Self>) {
        self.asked = true;
        self.host.request_pairing();
        cx.notify();
    }

    pub(crate) fn copy_words(&mut self, cx: &mut Context<Self>) {
        let Some(words) = &mut self.words else {
            return;
        };
        self.host
            .copy_secret(&words.words.join(" "), WORDS_KEPT, cx);
        words.copied = Some(cx.background_executor().now());
        for after in [COPIED, WORDS_KEPT] {
            cx.spawn(async move |account, cx| {
                cx.background_executor().timer(after).await;
                account.update(cx, |_, cx| cx.notify()).ok();
            })
            .detach();
        }
        cx.notify();
    }

    pub(crate) fn words_kept(&mut self, cx: &mut Context<Self>) {
        self.words = None;
        if self.state.status == Status::On {
            cx.emit(AccountEvent::Finished);
        }
        cx.notify();
    }

    pub(crate) fn shown_words(&self) -> Option<&[String]> {
        self.words.as_ref().map(|words| words.words.as_slice())
    }

    pub(crate) fn copied(&self, now: Instant) -> (bool, bool) {
        let at = self.words.as_ref().and_then(|words| words.copied);
        let within = |kept: Duration| at.is_some_and(|at| now - at < kept);
        (within(COPIED), within(WORDS_KEPT))
    }

    pub(crate) fn asked(&self) -> bool {
        self.asked
    }

    pub(crate) fn entering(&self) -> Option<(Entity<TextInput>, bool)> {
        (self.entering.as_ref()).map(|field| (field.input.clone(), field.refused))
    }

    pub(crate) fn cancel(&mut self, cx: &mut Context<Self>) {
        self.host.cancel();
        cx.notify();
    }

    pub(crate) fn showing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.ask_what_shows();
        self.focus_field(window, cx);
    }

    fn sign_out(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let alone = self
            .devices
            .as_ref()
            .is_some_and(|devices| devices.len() == 1);
        if !alone || self.state.status != Status::On {
            self.host.sign_out();
            return;
        }
        let host = self.host.clone();
        self.host.confirm(
            format!("Sign out of {}?", self.state.email),
            "This is the account's only device. To sync again, you'll need your recovery words."
                .into(),
            "Sign Out",
            Return::Action,
            Box::new(move |_| host.sign_out()),
            window,
            cx,
        );
    }

    fn start_over(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let host = self.host.clone();
        self.host.confirm(
            "Erase your synced data and start over?".into(),
            "This erases everything synced on the server, for every device. What's on this \
             device stays, and syncs again under new recovery words. Your old words stop working."
                .into(),
            "Erase and Start Over",
            Return::Nothing,
            Box::new(move |_| host.start_over()),
            window,
            cx,
        );
    }

    fn show_recovery_words(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let account = cx.entity().downgrade();
        self.host.confirm(
            "Show your recovery words?".into(),
            "Anyone who sees them can read what you sync, passwords too.".into(),
            "Show",
            Return::Action,
            Box::new(move |cx| {
                account
                    .update(cx, |account, cx| {
                        let words = account.host.recovery_words();
                        if !words.is_empty() {
                            account.show_words(words);
                            cx.notify();
                        }
                    })
                    .ok();
            }),
            window,
            cx,
        );
    }

    fn button(
        &self,
        name: impl Into<String>,
        title: impl Into<SharedString>,
        cx: &mut Context<Self>,
        clicked: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> gpui::Stateful<gpui::Div> {
        let title = title.into();
        self.button_said(name, title.clone(), title, cx, clicked)
    }

    fn button_said(
        &self,
        name: impl Into<String>,
        title: impl Into<SharedString>,
        spoken: impl Into<SharedString>,
        cx: &mut Context<Self>,
        clicked: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> gpui::Stateful<gpui::Div> {
        let name = name.into();
        button(&self.look, SharedString::from(name.clone()), title)
            .when(self.a11y, |button| named_button(button, spoken))
            .relative()
            .child(self.place(name))
            .on_click(cx.listener(move |account, _, window, cx| clicked(account, window, cx)))
    }

    fn link(
        &self,
        name: &'static str,
        title: &'static str,
        spoken: &'static str,
        cx: &mut Context<Self>,
        clicked: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> gpui::Stateful<gpui::Div> {
        let ink = self.look.ink;
        div()
            .id(name)
            .when(self.a11y, |link| named_button(link, spoken))
            .relative()
            .hover(move |link| link.text_color(ink))
            .child(title)
            .child(self.place(name.into()))
            .on_click(cx.listener(move |account, _, window, cx| clicked(account, window, cx)))
    }

    fn place(&self, name: String) -> impl IntoElement + use<> {
        let drawn = self.drawn.clone();
        canvas(
            move |bounds, _, _| {
                if drawn.borrow_mut().insert(name.clone(), bounds) != Some(bounds) {
                    let (x, y) = (f32::from(bounds.center().x), f32::from(bounds.center().y));
                    log!("browser: settings sync {name} at {x:.0} {y:.0}");
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
    }

    fn signed_out(&self, cx: &mut Context<Self>) -> gpui::Div {
        let signing_in = self.state.status == Status::SigningIn;
        let control = match signing_in {
            true => self.button_said(
                "cancel",
                "Cancel",
                "Cancel Sign In",
                cx,
                |account, _, cx| {
                    account.host.cancel();
                    cx.notify();
                },
            ),
            false => self.button("sign-in", "Sign In", cx, |account, window, cx| {
                account.sign_in(window, cx)
            }),
        };
        let google = (!signing_in && self.state.google && !self.no_server()).then(|| {
            self.button("sign-in-google", GOOGLE, cx, |account, _, cx| {
                account.sign_in_google(cx)
            })
        });
        let control = match google {
            Some(google) => div()
                .flex()
                .gap(px(END_GAP))
                .child(google)
                .child(control)
                .into_any_element(),
            None => control.into_any_element(),
        };
        let detail = match (signing_in, self.state.problem) {
            (true, _) => Some(FINISH_SIGN_IN),
            (false, _) if self.no_server() => Some("Enter your sync server's address to sign in."),
            (false, Some(problem)) => Some(problem_text(problem)),
            (false, None) if self.google_unfinished => Some(GOOGLE_UNFINISHED),
            (false, None) => None,
        };
        let server = match &self.server {
            Some(field) => self.field(
                field,
                concat!(
                    "That isn't a server address ",
                    env!("PRODUCT_NAME"),
                    " can use."
                ),
                cx,
            ),
            None => {
                let name = self.server_name();
                div()
                    .pl(px(ROW_X))
                    .flex()
                    .when(self.step, |line| line.pl_0())
                    .text_size(px(text::SMALL))
                    .text_color(self.look.detail)
                    .child(format!("Server: {name} · "))
                    .when(!signing_in, |row| {
                        row.child(self.link(
                            "change-server",
                            "Change…",
                            "Change Server…",
                            cx,
                            |account, _, cx| account.change_server(cx),
                        ))
                    })
            }
        };
        let said = match self.step {
            true => detail.map(|detail| {
                let control = signing_in.then_some(control);
                lines(&self.look, detail, None, control)
            }),
            false => Some(lines(
                &self.look,
                "Spaces, tabs, bookmarks and passwords, encrypted end to end.",
                detail.map(SharedString::from),
                Some(control),
            )),
        };
        let boxed = said.is_some();
        div()
            .children(said.map(|said| group(&self.look, [said])))
            .child(
                div()
                    .when(boxed, |below| below.mt(px(BUTTONS_TOP)))
                    .child(server),
            )
    }

    fn field(&self, field: &Field, refused: &'static str, cx: &mut Context<Self>) -> gpui::Div {
        div()
            .child(group(
                &self.look,
                [div()
                    .relative()
                    .px(px(ROW_X))
                    .py(px(PADDING))
                    .key_context("AccountField")
                    .on_action(cx.listener(|account, _: &Keep, window, cx| {
                        if !crate::dismissal::submits(&account.open_field(), cx) {
                            return;
                        }
                        match account.server.is_some() {
                            true => _ = account.keep_server(window, cx),
                            false => account.keep_words(cx),
                        }
                    }))
                    .on_action(cx.listener(|account, _: &Leave, window, cx| {
                        let field = account.open_field();
                        if crate::dismissal::Close::escape_from(&field, cx).is_some() {
                            account.leave_field(window, cx)
                        }
                    }))
                    .child(self.place("field".into()))
                    .child(field.input.clone())],
            ))
            .when(field.refused, |below| {
                below.child(
                    div()
                        .mt(px(HEADER_GAP))
                        .pl(px(ROW_X))
                        .text_size(px(text::SMALL))
                        .text_color(self.look.detail)
                        .child(refused),
                )
            })
    }

    fn words(&self, words: &Words, cx: &mut Context<Self>) -> gpui::Div {
        let columns = WORDS_COLUMNS as usize;
        let rows = words.words.len().div_ceil(columns);
        let column = |c: usize| {
            div()
                .flex_1()
                .flex()
                .flex_col()
                .gap(px(WORD_GAP))
                .children((0..rows).filter_map(|r| {
                    let index = c * rows + r;
                    let word = words.words.get(index)?;
                    Some(
                        div()
                            .flex()
                            .child(
                                div()
                                    .w(px(WORD_NUMBER))
                                    .text_color(self.look.detail)
                                    .child(format!("{}", index + 1)),
                            )
                            .child(word.clone()),
                    )
                }))
        };
        let now = cx.background_executor().now();
        let copied = words.copied.is_some_and(|at| now - at < COPIED);
        let title = if copied { "Copied" } else { "Copy" };
        let spoken = match copied {
            true => "Recovery Words Copied",
            false => "Copy Recovery Words",
        };
        let copy = self.button_said("copy", title, spoken, cx, |account, _, cx| {
            account.copy_words(cx)
        });
        let check = svg()
            .path("icons/check.svg")
            .ml(px(HEADER_GAP))
            .size(px(text::BODY));
        let copy = copy.when(copied, |copy| copy.child(check.text_color(self.look.ink)));
        div()
            .child(header(&self.look, "Your recovery words", true))
            .child(group(
                &self.look,
                [div()
                    .px(px(ROW_X))
                    .py(px(PADDING))
                    .flex()
                    .children((0..columns).map(column))],
            ))
            .child(note(
                &self.look,
                "Save these somewhere safe. You need them only if you lose every device.",
            ))
            .when(
                words.copied.is_some_and(|at| now - at < WORDS_KEPT),
                |words| {
                    words.child(
                        note(&self.look, COPIED_NOTE)
                            .relative()
                            .child(self.place("copied".into())),
                    )
                },
            )
            .child(
                div()
                    .mt(px(BUTTONS_TOP))
                    .flex()
                    .justify_between()
                    .child(copy)
                    .child(
                        self.button("done", "Done", cx, |account, _, cx| account.words_kept(cx)),
                    ),
            )
    }

    fn new_device(&self, cx: &mut Context<Self>) -> gpui::Div {
        if let Some(field) = &self.entering {
            let refused = REFUSED_WORDS;
            let wrong = self.state.problem == Some(Problem::WrongWords) && !field.refused;
            return div()
                .child(header(&self.look, "Enter your recovery words", true))
                .child(self.field(field, refused, cx))
                .child(note(
                    &self.look,
                    match wrong {
                        true => problem_text(Problem::WrongWords),
                        false => "The 24 words you saved when you first turned on sync.",
                    },
                ))
                .child(
                    div()
                        .mt(px(BUTTONS_TOP))
                        .flex()
                        .justify_between()
                        .child(self.button("back", "Back", cx, |account, window, cx| {
                            account.leave_field(window, cx)
                        }))
                        .child(self.button("continue", "Continue", cx, |account, _, cx| {
                            account.keep_words(cx)
                        })),
                )
                .child(
                    div()
                        .mt(px(BUTTONS_TOP))
                        .pl(px(ROW_X))
                        .flex()
                        .text_size(px(text::SMALL))
                        .text_color(self.look.detail)
                        .child("Lost your devices and words? ")
                        .child(self.link(
                            "start-over",
                            "Start over…",
                            "Start Over…",
                            cx,
                            |account, window, cx| account.start_over(window, cx),
                        )),
                );
        }
        let pairing = self.state.status == Status::Pairing;
        let waiting = match pairing {
            true => {
                let code = match self.state.code.is_empty() {
                    true => div().text_color(self.look.detail).child("––– –––"),
                    false => div().child(grouped(&self.state.code)),
                };
                lines(
                    &self.look,
                    format!(
                        "On a device signed in to {}, {} asks to add this one. Add it there if it \
                         shows this code.",
                        self.state.email,
                        env!("PRODUCT_NAME"),
                    ),
                    None,
                    Some(
                        self.button_said(
                            "cancel",
                            "Cancel",
                            "Cancel Request",
                            cx,
                            |account, _, cx| {
                                account.host.cancel();
                                cx.notify();
                            },
                        )
                        .into_any_element(),
                    ),
                )
                .child(
                    code.mt(px(PADDING))
                        .text_size(px(text::HEADING))
                        .font_weight(FontWeight::SEMIBOLD),
                )
            }
            false => lines(
                &self.look,
                self.state.problem.map_or(ASK_ANOTHER, problem_text),
                None,
                Some(
                    self.button("ask-again", "Ask Again", cx, |account, _, cx| {
                        account.ask_again(cx)
                    })
                    .into_any_element(),
                ),
            ),
        };
        div()
            .child(header(&self.look, "Approve on another device", true))
            .child(group(&self.look, [waiting]))
            .child(
                div()
                    .mt(px(BUTTONS_TOP))
                    .flex()
                    .justify_between()
                    .child(self.button(
                        "use-words",
                        "Use Recovery Words Instead",
                        cx,
                        |a, _, cx| a.enter_words(cx),
                    ))
                    .child(
                        self.button("sign-out", "Sign Out", cx, |account, window, cx| {
                            account.sign_out(window, cx)
                        }),
                    ),
            )
            .child(self.delete_group(cx))
    }

    fn signed_in(&self, cx: &mut Context<Self>) -> gpui::Div {
        let look = &self.look;
        let sign_out = self.button("sign-out", "Sign Out", cx, |account, window, cx| {
            account.sign_out(window, cx)
        });
        let initial: String = (self.state.email.chars().next())
            .map(|first| first.to_uppercase().collect())
            .unwrap_or_default();
        let tile = div()
            .flex_none()
            .size(px(sync::TILE))
            .rounded_full()
            .bg(look.control)
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(sync::TILE_TEXT))
            .font_weight(FontWeight::MEDIUM)
            .child(initial);
        let account = div()
            .min_h(px(sync::ACCOUNT))
            .px(px(ROW_X))
            .py(px(PADDING))
            .flex()
            .items_center()
            .gap(px(sync::TILE_GAP))
            .child(tile)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(div().truncate().child(self.state.email.clone()))
                    .child(self.status_line(cx)),
            )
            .child(div().flex_none().ml(px(END_GAP)).child(sign_out));
        let show = self.button_said(
            "show-words",
            "Show…",
            "Show Recovery Words…",
            cx,
            |account, window, cx| account.show_recovery_words(window, cx),
        );
        let words = detailed_row(
            look,
            "Recovery words",
            "The only way back in if you lose every device.",
            Some(show.into_any_element()),
        );
        let google = (self.state.google && !self.state.google_email.is_empty()).then(|| {
            let remove = self.button_said(
                "remove-google",
                "Remove…",
                "Remove Google sign-in",
                cx,
                |account, window, cx| account.remove_google(window, cx),
            );
            match self.google_line() {
                Some(line) => detailed_row(look, GOOGLE_ROW, line, Some(remove.into_any_element())),
                None => row(GOOGLE_ROW, remove.into_any_element()),
            }
        });

        let removable: Vec<_> = (self.devices.iter().flatten())
            .filter(|device| !device.current)
            .map(|device| device.id.clone())
            .collect();
        let devices = self.devices.iter().flatten().map(|device| {
            let control = match device.current {
                true => div().flex_none().w(px(sync::CLOSE_BOX)).into_any_element(),
                false => {
                    let id = device.id.clone();
                    let remove =
                        move |account: &mut Self, _: &mut Window, cx: &mut Context<Self>| {
                            account.host.remove_device(&id);
                            cx.notify();
                        };
                    let spoken = format!("Remove {}", device.name);
                    let (gone, listed) = (device.id.clone(), removable.clone());
                    let hand_on = move |_: &mut Self,
                                        click: &gpui::ClickEvent,
                                        window: &mut Window,
                                        cx: &mut Context<Self>| {
                        let keys = click.is_keyboard();
                        crate::list_keys::removing(&gone, &listed, Named::ByRow, keys, window, cx)
                    };
                    let name = format!("remove {}", device.id);
                    let hovered = look.control;
                    div()
                        .id(SharedString::from(name.clone()))
                        .when(self.a11y, |close| named_button(close, spoken))
                        .tab_index(0)
                        .focus_from_keys_only()
                        .focus_visible(ring(look.ink))
                        .relative()
                        .flex_none()
                        .size(px(sync::CLOSE_BOX))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .hover(move |close| close.bg(hovered))
                        .child(
                            svg()
                                .path("icons/x.svg")
                                .size(px(sync::CLOSE))
                                .text_color(look.detail),
                        )
                        .child(self.place(name))
                        .on_click(
                            cx.listener(move |account, _, window, cx| remove(account, window, cx)),
                        )
                        .on_click(cx.listener(hand_on))
                        .into_any_element()
                }
            };
            let said = match device.current {
                true => SharedString::from("This device"),
                false => device.os.clone(),
            };
            div()
                .min_h(px(sync::DEVICE))
                .px(px(ROW_X))
                .py(px(PADDING))
                .flex()
                .items_center()
                .gap(px(sync::DEVICE_GAP))
                .child(
                    svg()
                        .flex_none()
                        .path(device_glyph(&device.os))
                        .size(px(sync::DEVICE_GLYPH))
                        .text_color(look.detail),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(device.name.clone()),
                )
                .child(
                    div()
                        .flex_none()
                        .text_size(px(text::SMALL))
                        .text_color(look.detail)
                        .child(said),
                )
                .child(control)
        });
        let devices: Vec<gpui::Div> = devices.collect();
        let chosen = [
            frame()
                .child(row_text(look, "Settings", None))
                .child(end([self.choice(Choice::Settings, cx)])),
            frame()
                .child(row_text(look, "Extensions", None))
                .child(end([self.choice(Choice::Extensions, cx)])),
        ];
        let always = div()
            .flex()
            .items_baseline()
            .justify_between()
            .gap(px(END_GAP))
            .child(header(look, "What syncs", false))
            .child(
                div()
                    .mb(px(HEADING_BOTTOM))
                    .px(px(ROW_X))
                    .text_size(px(text::SMALL))
                    .text_color(look.detail)
                    .child("Spaces, tabs, bookmarks and passwords always do"),
            );
        div()
            .flex()
            .flex_col()
            .child(group(look, [account, words].into_iter().chain(google)))
            .child(always)
            .child(group(look, chosen))
            .when(!devices.is_empty(), |section| {
                section
                    .child(header(look, "Devices", false))
                    .child(group(look, devices))
            })
            .child(self.delete_group(cx))
    }

    fn choice(&self, what: Choice, cx: &mut Context<Self>) -> gpui::AnyElement {
        let (name, on) = match what {
            Choice::Settings => ("settings", self.state.settings),
            Choice::Extensions => ("extensions", self.state.extensions),
        };
        let slid = match self.switched {
            Some((switched, at)) if switched == what => {
                (at.elapsed().as_secs_f32() / SLIDE).min(1.)
            }
            _ => 1.,
        };
        let spoken = match what {
            Choice::Settings => "Sync Settings",
            Choice::Extensions => "Sync Extensions",
        };
        stop_switch(&self.look, name, spoken, on, slid, self.look.on, self.a11y)
            .on_click(cx.listener(move |account, _, _, cx| {
                log!("browser: sync {name} {}", if on { "off" } else { "on" });
                match what {
                    Choice::Settings => account.state.settings = !on,
                    Choice::Extensions => account.state.extensions = !on,
                }
                account.host.choose(what, !on);
                account.switched = Some((what, crate::motion::start(cx)));
                cx.notify();
            }))
            .child(self.place(format!("switch {name}")))
            .into_any_element()
    }

    fn delete_group(&self, cx: &mut Context<Self>) -> gpui::Div {
        let delete = self.button("delete-account", "Delete…", cx, |account, window, cx| {
            account.delete_account(window, cx)
        });
        let delete = detailed_row(
            &self.look,
            "Delete Account",
            format!(
                "Deletes your account and its encrypted data on {}, and signs out every device. \
                 What's on this device stays.",
                self.server_phrase()
            ),
            Some(delete.into_any_element()),
        );
        div().mt(px(HEADING_TOP)).child(group(&self.look, [delete]))
    }

    fn server_phrase(&self) -> String {
        match self.state.default_server {
            true => format!("{}'s server", env!("PRODUCT_NAME")),
            false => host_of(&self.state.server).to_owned(),
        }
    }

    fn status_words(&self) -> (Option<String>, String) {
        let app = env!("PRODUCT_NAME");
        let synced = &self.activity.synced;
        let since = &self.activity.since;
        let last = match synced.is_empty() {
            true => String::new(),
            false => format!("Last synced {synced}; "),
        };
        match (self.state.problem, self.activity.trouble) {
            (Some(problem), _) => (Some(problem_text(problem).into()), String::new()),
            (None, Some(Trouble::Offline)) => (
                Some(format!("No connection {since}.")),
                format!("{app} syncs once it's back."),
            ),
            (None, Some(Trouble::ServerError)) => (
                Some(format!("{} has had errors {since}.", self.server_phrase())),
                format!("{app} keeps trying."),
            ),
            (None, Some(Trouble::Refused { kind, count })) => {
                let changes = if count == 1 { "change" } else { "changes" };
                let what = match kind.words() {
                    Some(kind) => format!("{count} {changes} to {kind}"),
                    None => format!("{count} {changes}"),
                };
                (
                    Some(format!("{what} refused {since}.")),
                    "The rest syncs.".into(),
                )
            }
            (None, Some(Trouble::SignIn)) => (
                Some("Sign in again to keep syncing.".into()),
                format!("Not synced {since}."),
            ),
            (None, Some(Trouble::Throttled)) => (
                Some("The server asked to wait.".into()),
                format!("{last}{app} syncs again soon."),
            ),
            (None, Some(Trouble::Stopped)) => (
                Some("Sync stopped after an error.".into()),
                format!("Quit and reopen {app} to start it again."),
            ),
            (None, Some(Trouble::Update)) => (
                Some(format!("Update {app} to keep syncing Spaces.")),
                format!("A newer {app} on another device changed them. The rest still syncs."),
            ),
            (None, None) if synced.is_empty() => {
                (None, format!("Syncing through {}", self.server_name()))
            }
            (None, None) => (
                None,
                format!("Synced {synced}, through {}", self.server_name()),
            ),
        }
    }

    fn status_line(&self, cx: &mut Context<Self>) -> gpui::Div {
        let (trouble, rest) = self.status_words();
        let details = self.state.problem.is_none()
            && matches!(
                self.activity.trouble,
                Some(
                    Trouble::Offline
                        | Trouble::ServerError
                        | Trouble::Refused { .. }
                        | Trouble::SignIn
                        | Trouble::Stopped
                )
            );
        let red = match self.look.light() {
            true => gpui::rgba(LIGHT_DESTRUCTIVE),
            false => gpui::rgba(DARK_DESTRUCTIVE),
        };
        let dot = if trouble.is_some() {
            red
        } else {
            self.look.primary
        };
        let mut text = vec![];
        if let Some(trouble) = trouble {
            text.push(div().text_color(red).child(trouble));
        }
        if !rest.is_empty() {
            text.push(div().child(rest));
        }
        if details {
            let details = self.link(
                "details",
                "Details…",
                "Sync details, in a new tab",
                cx,
                |account, _, cx| {
                    log!("browser: settings sync details");
                    account.host.open_sync_details(cx);
                },
            );
            text.push(
                div().child(
                    details
                        .tab_index(0)
                        .focus_from_keys_only()
                        .focus_visible(ring(self.look.ink)),
                ),
            );
        }
        div()
            .flex()
            .items_center()
            .text_size(px(text::SMALL))
            .text_color(self.look.detail)
            .child(
                div()
                    .flex_none()
                    .size(px(STATUS_DOT))
                    .mr(px(STATUS_DOT_GAP))
                    .rounded_full()
                    .bg(dot),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_wrap()
                    .gap_x(px(WORD_SPACE))
                    .children(text),
            )
    }

    fn delete_account(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let host = self.host.clone();
        self.host.confirm(
            format!("Delete the account {}?", self.state.email),
            format!(
                "This deletes the account and everything {} keeps of it: its synced data, which \
                 is encrypted, and its devices, which are all signed out. This browser keeps its \
                 Spaces, bookmarks and passwords.",
                self.server_phrase()
            ),
            "Delete Account",
            Return::Nothing,
            Box::new(move |_| host.delete_account()),
            window,
            cx,
        );
    }

    pub(crate) fn focus_field(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for field in [&mut self.server, &mut self.entering].into_iter().flatten() {
            if std::mem::take(&mut field.focus) {
                window.focus(&field.input.focus_handle(cx), cx);
            }
        }
    }
}

fn host_of(server: &str) -> &str {
    let rest = server.split_once("://").map_or(server, |(_, rest)| rest);
    rest.split(['/', '?', '#']).next().unwrap_or(rest)
}

fn header(look: &Look, title: &'static str, first: bool) -> gpui::Div {
    div()
        .when(!first, |header| header.mt(px(HEADING_TOP)))
        .mb(px(HEADING_BOTTOM))
        .px(px(ROW_X))
        .font_weight(FontWeight::MEDIUM)
        .text_color(look.heading)
        .child(title)
}

fn device_glyph(os: &str) -> &'static str {
    match ["iOS", "iPadOS", "Android"]
        .iter()
        .any(|phone| os.starts_with(phone))
    {
        true => "icons/device-phone.svg",
        false => "icons/device-laptop.svg",
    }
}

fn note(look: &Look, text: &'static str) -> gpui::Div {
    div()
        .mt(px(HEADER_GAP))
        .pl(px(ROW_X))
        .text_size(px(text::SMALL))
        .text_color(look.detail)
        .child(text)
}

fn lines(
    look: &Look,
    text: impl Into<SharedString>,
    detail: Option<SharedString>,
    control: Option<gpui::AnyElement>,
) -> gpui::Div {
    div().px(px(ROW_X)).py(px(PADDING)).child(
        div()
            .flex()
            .items_center()
            .gap(px(END_GAP))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(text.into())
                    .children(detail.map(|detail| {
                        div()
                            .text_size(px(text::SMALL))
                            .text_color(look.detail)
                            .child(detail)
                    })),
            )
            .children(control.map(|control| div().flex_none().child(control))),
    )
}

impl Focusable for Account {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Account {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.a11y = window.is_a11y_active();
        self.ask_what_shows();
        self.focus_field(window, cx);
        self.drawn.borrow_mut().clear();
        if self
            .switched
            .is_some_and(|(_, at)| at.elapsed().as_secs_f32() < SLIDE)
        {
            window.request_animation_frame();
        }
        let content = match (&self.words, self.state.status) {
            (Some(words), _) => self.words(words, cx),
            (None, Status::SignedOut | Status::SigningIn) => self.signed_out(cx),
            (None, Status::NeedsSecret | Status::Pairing) => self.new_device(cx),
            (None, Status::On) => self.signed_in(cx),
            (None, Status::FirstDevice) => div(),
        };
        div()
            .track_focus(&self.focus)
            .text_color(self.look.ink)
            .child(content)
    }
}

#[cfg(test)]
mod tests;
