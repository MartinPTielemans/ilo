use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;
use std::time::Duration;

use futures_lite::{Stream, StreamExt, future};
use gpui::{App, Global};
use zbus::zvariant::{Fd, OwnedObjectPath, OwnedValue, Value};

use crate::dialog::{self, Question, Tone};

const PORTAL: &str = "org.freedesktop.portal.Flatpak";
const PATH: &str = "/org/freedesktop/portal/Flatpak";
const MONITOR: &str = "org.freedesktop.portal.Flatpak.UpdateMonitor";
const LATEST_VERSION: u32 = 2;
const RUNNING: u32 = 0;
const EMPTY: u32 = 1;
const DONE: u32 = 2;
const ERROR: u32 = 3;
const RESTART: &str = r#"lock=$1; shift; i=0
while [ -L "$lock" ] && [ $i -lt 300 ]; do sleep 0.1; i=$((i + 1)); done
exec "$@""#;

const COMMAND: &str = "ilo";

pub fn in_flatpak() -> bool {
    Path::new("/.flatpak-info").exists()
}

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    Current,
    Installing,
    Ready,
    Failed(String),
}

#[derive(Debug, PartialEq)]
pub enum Event {
    Available {
        running: String,
        local: String,
        remote: String,
    },
    Progress {
        status: u32,
        error: String,
    },
}

impl State {
    pub fn after(&self, event: &Event) -> (State, bool) {
        match event {
            Event::Available { running, local, .. } if local != running => (State::Ready, false),
            Event::Available { local, remote, .. } if remote != local => (State::Installing, true),
            Event::Available { .. } => (self.clone(), false),
            Event::Progress {
                status: RUNNING, ..
            } => (State::Installing, false),
            Event::Progress { status: EMPTY, .. } if *self == State::Installing => {
                (State::Current, false)
            }
            Event::Progress { status: DONE, .. } => (State::Ready, false),
            Event::Progress {
                status: ERROR,
                error,
            } => (State::Failed(error.clone()), false),
            Event::Progress { .. } => (self.clone(), false),
        }
    }
}

impl Event {
    fn read(message: &zbus::Message) -> Option<Event> {
        let header = message.header();
        let info: HashMap<String, OwnedValue> = message.body().deserialize().ok()?;
        let text = |key: &str| {
            info.get(key)
                .and_then(|value| value.downcast_ref::<&str>().ok())
                .unwrap_or("")
                .to_string()
        };
        match header.member()?.as_str() {
            "UpdateAvailable" => Some(Event::Available {
                running: text("running-commit"),
                local: text("local-commit"),
                remote: text("remote-commit"),
            }),
            "Progress" => Some(Event::Progress {
                status: info.get("status")?.downcast_ref::<u32>().ok()?,
                error: text("error_message"),
            }),
            _ => None,
        }
    }
}

#[derive(Clone)]
pub struct Portal {
    connection: zbus::Connection,
    monitor: OwnedObjectPath,
}

pub struct Events(zbus::MessageStream);

impl Portal {
    pub async fn open_session() -> zbus::Result<(Portal, Events)> {
        Portal::open(zbus::Connection::session().await?).await
    }

    pub async fn open(connection: zbus::Connection) -> zbus::Result<(Portal, Events)> {
        let options: HashMap<&str, Value> = HashMap::new();
        let reply = connection
            .call_method(
                Some(PORTAL),
                PATH,
                Some(PORTAL),
                "CreateUpdateMonitor",
                &(options,),
            )
            .await?;
        let monitor: OwnedObjectPath = reply.body().deserialize()?;
        let rule = zbus::MatchRule::builder()
            .msg_type(zbus::message::Type::Signal)
            .interface(MONITOR)?
            .path(monitor.clone())?
            .build();
        let events = zbus::MessageStream::for_match_rule(rule, &connection, None).await?;
        Ok((
            Portal {
                connection,
                monitor,
            },
            Events(events),
        ))
    }

    pub async fn update(&self) -> zbus::Result<()> {
        let options: HashMap<&str, Value> = HashMap::new();
        let monitor = self.monitor.as_ref();
        self.connection
            .call_method(
                Some(PORTAL),
                monitor,
                Some(MONITOR),
                "Update",
                &("", options),
            )
            .await?;
        Ok(())
    }

    pub async fn restart(&self, lock: &Path) -> zbus::Result<()> {
        let mut command = vec![
            "/bin/sh".to_string(),
            "-c".into(),
            RESTART.into(),
            "sh".into(),
        ];
        command.push(lock.to_string_lossy().into_owned());
        command.push(COMMAND.into());
        let bytes = |text: &str| [text.as_bytes(), b"\0"].concat();
        let argv: Vec<Vec<u8>> = command.iter().map(|arg| bytes(arg)).collect();
        let fds: HashMap<u32, Fd> = HashMap::new();
        let envs: HashMap<&str, &str> = HashMap::new();
        let options: HashMap<&str, Value> = HashMap::new();
        let body = (bytes(""), argv, fds, envs, LATEST_VERSION, options);
        self.connection
            .call_method(Some(PORTAL), PATH, Some(PORTAL), "Spawn", &body)
            .await?;
        Ok(())
    }
}

pub const ANSWER: Duration = Duration::from_secs(120);

pub const UNANSWERED: &str = concat!(
    "Flatpak asked whether ",
    env!("PRODUCT_NAME"),
    " may update itself, and nothing answered."
);

pub async fn watch(
    portal: &Portal,
    mut events: Events,
    mut retries: impl Stream<Item = ()> + Unpin,
    answer: Duration,
    mut changed: impl FnMut(&State),
) {
    enum Heard {
        Said(zbus::Result<zbus::Message>),
        Retry,
    }
    let mut state = State::Current;
    loop {
        let said = async { events.0.next().await.map(Heard::Said) };
        let retry = async {
            match retries.next().await {
                Some(()) => Some(Heard::Retry),
                None => future::pending().await,
            }
        };
        let (next, install) = match future::or(said, retry).await {
            None => return,
            Some(Heard::Retry) if matches!(state, State::Failed(_)) => (State::Installing, true),
            Some(Heard::Retry) => continue,
            Some(Heard::Said(message)) => {
                let Some(event) = message.ok().as_ref().and_then(Event::read) else {
                    continue;
                };
                state.after(&event)
            }
        };
        if next != state {
            state = next;
            changed(&state);
        }
        if install && let Some(failed) = install_waiting(portal, answer).await {
            state = failed;
            changed(&state);
        }
    }
}

async fn install_waiting(portal: &Portal, answer: Duration) -> Option<State> {
    let answered = async { Some(portal.update().await) };
    let unanswered = async {
        async_io::Timer::after(answer).await;
        None
    };
    match future::or(answered, unanswered).await {
        Some(Ok(())) => None,
        Some(Err(error)) => Some(State::Failed(error.to_string())),
        None => Some(State::Failed(UNANSWERED.into())),
    }
}

#[derive(Default)]
struct Told {
    state: Option<State>,
    restart: Option<Rc<dyn Fn(&mut App)>>,
    relaunch: Option<Rc<dyn Fn() -> bool>>,
    retry: Option<Rc<dyn Fn(&mut App)>>,
}

impl Global for Told {}

pub fn on_restart(restart: impl Fn(&mut App) + 'static, cx: &mut App) {
    cx.default_global::<Told>().restart = Some(Rc::new(restart));
}

pub fn on_relaunch(relaunch: impl Fn() -> bool + 'static, cx: &mut App) {
    cx.default_global::<Told>().relaunch = Some(Rc::new(relaunch));
}

pub fn on_retry(retry: impl Fn(&mut App) + 'static, cx: &mut App) {
    cx.default_global::<Told>().retry = Some(Rc::new(retry));
}

pub fn retries(cx: &mut App) -> futures::channel::mpsc::UnboundedReceiver<()> {
    let (retry, retries) = futures::channel::mpsc::unbounded();
    on_retry(move |_| _ = retry.unbounded_send(()), cx);
    retries
}

pub fn changed(state: State, cx: &mut App) {
    crate::updates::changed(state.stage(), cx);
    cx.default_global::<Told>().state = Some(state);
}

impl State {
    fn stage(&self) -> crate::updates::Stage {
        use crate::updates::Stage;
        match self {
            State::Current => Stage::Current,
            State::Installing => Stage::Downloading(None),
            State::Ready => Stage::Ready(None),
            State::Failed(_) => Stage::Failed { found: true },
        }
    }
}

pub fn restart(cx: &mut App) {
    if let Some(restart) = cx.default_global::<Told>().restart.clone() {
        restart(cx);
    }
}

pub fn relaunch(cx: &mut App) -> bool {
    let told = cx.default_global::<Told>();
    let relaunch = told
        .relaunch
        .clone()
        .filter(|_| told.state == Some(State::Ready));
    relaunch.is_some_and(|relaunch| relaunch())
}

pub const SPAWN: Duration = Duration::from_secs(5);

pub fn start_newest(portal: &Portal, lock: &Path, answer: Duration) -> Result<(), String> {
    let started = async { Some(portal.restart(lock).await) };
    let unanswered = async {
        async_io::Timer::after(answer).await;
        None
    };
    match async_io::block_on(future::or(started, unanswered)) {
        Some(Ok(())) => Ok(()),
        Some(Err(error)) => Err(error.to_string()),
        None => Err("Flatpak’s portal didn’t answer".into()),
    }
}

pub fn retry(cx: &mut App) -> bool {
    let told = cx.default_global::<Told>();
    let retry = told
        .retry
        .clone()
        .filter(|_| matches!(told.state, Some(State::Failed(_))));
    retry.map(|retry| retry(cx)).is_some()
}

pub fn check(cx: &mut App) {
    let told = cx.default_global::<Told>();
    let failed = matches!(told.state, Some(State::Failed(_)));
    let action = if failed {
        told.retry.clone()
    } else {
        told.restart.clone()
    };
    let question = question(told.state.as_ref(), told.retry.is_some());
    dialog::pose(
        None,
        question,
        Box::new(move |_, cx| {
            if let Some(action) = action {
                action(cx)
            }
        }),
        cx,
    );
}

pub fn question(state: Option<&State>, retries: bool) -> Question {
    let (message, detail) = match state {
        Some(State::Ready) => {
            return Question {
                choice: None,
                action: "Restart".into(),
                cancel: "Later".into(),
                ..notice(
                    concat!("A new version of ", env!("PRODUCT_NAME"), " is ready"),
                    concat!("Restart ", env!("PRODUCT_NAME"), " to use it.").into(),
                )
            };
        }
        Some(State::Installing) => (
            concat!(env!("PRODUCT_NAME"), " is updating"),
            "Restart to Update shows in the sidebar once the new version is in.".to_string(),
        ),
        Some(State::Failed(error)) => {
            let failed = notice(
                concat!(env!("PRODUCT_NAME"), " couldn’t update"),
                error.clone(),
            );
            if !retries {
                return failed;
            }
            return Question {
                choice: None,
                action: "Try Again".into(),
                cancel: "Later".into(),
                ..failed
            };
        }
        Some(State::Current) | None => (
            "No update yet",
            concat!(
                env!("PRODUCT_NAME"),
                " looks for one every half hour while it’s open."
            )
            .into(),
        ),
    };
    notice(message, detail)
}

fn notice(message: &str, detail: String) -> Question {
    Question {
        choice: None,
        icon: None,
        message: message.to_string().into(),
        detail: detail.into(),
        list: Vec::new(),
        action: "".into(),
        cancel: "OK".into(),
        tone: Tone::Accent,
        also: None,
        fields: Vec::new(),
        check: None,
        on_return: crate::dialog::Return::Action,
    }
}

#[cfg(test)]
mod tests;
