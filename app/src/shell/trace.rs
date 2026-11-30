use std::{path::PathBuf, rc::Rc, time::Duration};

use gpui::{App, Global};

use super::Browser;

pub(super) const RECORD: &str = "Record a Trace";
pub(super) const STOP_RECORDING: &str = "Stop Recording Trace";
pub const RECORDING: &str = "Recording a trace";
pub const STOP: &str = "Stop";
const NOT_STARTED: &str = "Couldn't start a trace";
const NOT_SAVED: &str = "Couldn't save the trace";
const NOTE_TIME: Duration = Duration::from_secs(3);

struct Recording;

impl Global for Recording {}

pub(super) fn recording(cx: &App) -> bool {
    cx.has_global::<Recording>()
}

pub(super) fn title(recording: bool) -> &'static str {
    if recording { STOP_RECORDING } else { RECORD }
}

pub(super) fn toggle(browser: Rc<dyn Browser>, cx: &mut App) {
    if recording(cx) {
        return stop(&*browser, cx);
    }
    if !browser.start_trace() {
        log!("browser: trace not started");
        return browser.toast(NOT_STARTED, None, NOTE_TIME, cx);
    }
    cx.set_global(Recording);
    log!("browser: trace recording");
    let stopping = browser.clone();
    let stop = Rc::new(move |cx: &mut App| {
        stop(&*stopping, cx);
        if let Some(shell) = super::commands::key_shell(cx) {
            shell.update(cx, |shell, cx| shell.update_menus(cx)).ok();
        }
    });
    browser.trace_note(Some(stop), cx);
}

fn stop(browser: &dyn Browser, cx: &mut App) {
    if !recording(cx) {
        return;
    }
    cx.remove_global::<Recording>();
    browser.trace_note(None, cx);
    browser.stop_trace();
    log!("browser: trace stopped");
}

pub fn recorded(json: Option<Vec<u8>>, cx: &mut App) {
    let shell = super::commands::key_shell(cx).and_then(|shell| shell.upgrade());
    let Some(browser) = shell.map(|shell| shell.read(cx).browser.clone()) else {
        return;
    };
    let Some(json) = json.filter(|json| !json.is_empty()) else {
        return browser.toast(NOT_SAVED, None, NOTE_TIME, cx);
    };
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    let downloads = home.join("Downloads");
    let folder = if downloads.is_dir() { downloads } else { home };
    let chosen = cx.prompt_for_new_path(&folder, Some(concat!(env!("APP_NAME"), " Trace.json")));
    log!("browser: trace save panel shown");
    cx.spawn(async move |cx| {
        let Ok(Ok(Some(path))) = chosen.await else {
            return;
        };
        let written = cx
            .background_executor()
            .spawn({
                let path = path.clone();
                async move { std::fs::write(path, json) }
            })
            .await;
        match written {
            Ok(()) => log!("browser: trace saved {}", path.display()),
            Err(error) => {
                log!("browser: trace not saved: {error}");
                cx.update(|cx| browser.toast(NOT_SAVED, None, NOTE_TIME, cx));
            }
        }
    })
    .detach();
}
