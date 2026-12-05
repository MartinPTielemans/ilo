use std::time::{Instant, SystemTime, UNIX_EPOCH};
use std::{sync::Arc, time::Duration};

use gpui::{Context, Image, Task};

use super::{Download, DownloadState, Section, Shell};
use crate::tokens::shell::recent_downloads as t;
use crate::tokens::shell::recent_downloads::motion::{FOLD, GROW, REST};

const RECENT_REST: Duration = crate::motion::ms(REST);
const RECENT_COUNT: usize = t::COUNT as usize;

const MINUTE: f64 = 60_000.;
const HOUR: f64 = 60. * MINUTE;
const DAY: f64 = 24. * HOUR;
const WEEK: f64 = 7. * DAY;
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

#[derive(Clone)]
pub struct FilePreview {
    pub image: Arc<Image>,
    pub width: f32,
    pub height: f32,
    pub photo: bool,
}

#[derive(Default)]
pub(super) struct RecentDownloads {
    over_button: bool,
    over_plate: bool,
    wait: Option<Task<()>>,
    rows: Vec<u64>,
    going: bool,
    turned: Option<Instant>,
    from: f32,
    settled: bool,
}

fn opened(going: bool, from: f32, t: f32) -> f32 {
    match going {
        false => (from + t / GROW).min(1.),
        true => (from - t / FOLD).max(0.),
    }
}

fn lists(download: &Download) -> bool {
    match download.state {
        DownloadState::Done => !download.path.is_empty(),
        DownloadState::Running | DownloadState::Paused => true,
        DownloadState::Cancelled | DownloadState::Failed => false,
    }
}

fn recent(downloads: &[Download]) -> Vec<u64> {
    let mut files: Vec<_> = downloads.iter().filter(|each| lists(each)).collect();
    files.sort_by(|a, b| b.started.total_cmp(&a.started));
    files.truncate(RECENT_COUNT);
    files.iter().map(|each| each.id).collect()
}

pub(super) fn age(started: f64, now: f64, today: f64) -> String {
    let ago = (now - started).max(0.);
    let count = |unit: f64, name: &str| match (ago / unit).floor() as i64 {
        1 => format!("1 {name} ago"),
        n => format!("{n} {name}s ago"),
    };
    match ago {
        _ if ago < MINUTE => "just now".into(),
        _ if ago < HOUR => count(MINUTE, "minute"),
        _ if ago < DAY => count(HOUR, "hour"),
        _ if ago < 2. * DAY => "yesterday".into(),
        _ if ago < WEEK => count(DAY, "day"),
        _ if ago < 5. * WEEK => count(WEEK, "week"),
        _ => date(started, today),
    }
}

fn date(at: f64, today: f64) -> String {
    let today_day = (today / DAY).round() as i64;
    let back = ((today - at) / DAY).ceil().max(0.) as i64;
    let (year, month, day) = civil(today_day - back);
    let month = MONTHS[month as usize - 1];
    match civil(today_day).0 == year {
        true => format!("{month} {day}"),
        false => format!("{month} {day}, {year}"),
    }
}

fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    (yoe + era * 400 + i64::from(month <= 2), month, day)
}

pub(super) fn now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0., |since| since.as_secs_f64() * 1e3)
}

impl Shell {
    pub(super) fn settle_recent_downloads(&mut self, cx: &mut Context<Self>) {
        if self.menu_open {
            return;
        }
        let recent = &self.recent_downloads;
        if recent.over_plate && !recent.going && !recent.rows.is_empty() {
            log!("browser: recent downloads under the pointer");
        }
        if !recent.over_button && !(recent.over_plate && !recent.going) {
            self.recent_downloads.wait = None;
            return self.hide_recent_downloads(cx);
        }
        if !recent.rows.is_empty() {
            if recent.going {
                self.turn_recent_downloads(false, cx);
            }
            return;
        }
        if recent.wait.is_some() || !self.recent_downloads_can_show() {
            return;
        }
        self.recent_downloads.wait = Some(cx.spawn(async move |shell, cx| {
            cx.background_executor().timer(RECENT_REST).await;
            shell
                .update(cx, |shell, cx| {
                    shell.recent_downloads.wait = None;
                    shell.open_recent_downloads(cx);
                })
                .ok();
        }));
    }

    fn recent_downloads_can_show(&self) -> bool {
        let still = self.sidebar_motion.is_none() && self.library.is_none();
        let shown = !self.sidebar_hidden || self.revealed;
        still && shown && !self.page_fullscreen && self.recent_downloads.over_button
    }

    fn open_recent_downloads(&mut self, cx: &mut Context<Self>) {
        if !self.recent_downloads_can_show() {
            return;
        }
        let rows = recent(&self.downloads);
        if rows.is_empty() {
            return;
        }
        let recent = &mut self.recent_downloads;
        recent.rows = rows;
        recent.going = false;
        recent.turned = None;
        recent.from = 0.;
        recent.settled = false;
        self.bin_leaves(cx);
        self.ask_download_previews(cx);
        cx.notify();
    }

    fn ask_download_previews(&mut self, cx: &mut Context<Self>) {
        let path = |id: u64| {
            let each = self.downloads.iter().find(|each| each.id == id)?;
            let finished = each.state == DownloadState::Done && !each.held && !each.path.is_empty();
            finished.then(|| each.path.clone())
        };
        let asked: Vec<_> = (self.recent_downloads.rows.iter())
            .filter(|id| !self.download_previews.contains_key(id))
            .filter_map(|&id| Some((id, path(id)?)))
            .collect();
        for (id, path) in asked {
            self.download_previews.insert(id, None);
            self.browser.file_preview(id, &path, cx);
        }
    }

    pub(super) fn hide_recent_downloads(&mut self, cx: &mut Context<Self>) {
        if !self.recent_downloads.rows.is_empty() && !self.recent_downloads.going {
            self.turn_recent_downloads(true, cx);
        }
    }

    pub(super) fn recent_downloads_gone(&mut self, cx: &mut Context<Self>) {
        let recent = &mut self.recent_downloads;
        recent.wait = None;
        recent.over_plate = false;
        if recent.rows.is_empty() {
            return;
        }
        recent.rows.clear();
        log!("browser: recent downloads hidden");
        cx.notify();
    }

    fn turn_recent_downloads(&mut self, going: bool, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        let from = self.recent_downloads_open(now, cx);
        let recent = &mut self.recent_downloads;
        recent.going = going;
        recent.settled = false;
        if going {
            recent.over_plate = false;
        }
        recent.from = from;
        recent.turned = recent.turned.map(|_| now);
        cx.notify();
    }

    fn recent_downloads_open(&self, now: Instant, cx: &gpui::App) -> f32 {
        let recent = &self.recent_downloads;
        if crate::motion::still(cx) {
            return if recent.going { 0. } else { 1. };
        }
        let t = recent.turned.map_or(0., |turned| {
            now.saturating_duration_since(turned).as_secs_f32()
        });
        opened(recent.going, recent.from, t)
    }

    pub(super) fn recent_downloads_changed(&mut self, cx: &mut Context<Self>) {
        if self.recent_downloads.rows.is_empty() {
            return;
        }
        let downloads = &self.downloads;
        (self.recent_downloads.rows)
            .retain(|id| downloads.iter().any(|each| each.id == *id && lists(each)));
        if self.recent_downloads.rows.is_empty() {
            log!("browser: recent downloads hidden");
        }
        self.ask_download_previews(cx);
        cx.notify();
    }

    pub fn set_download_preview(
        &mut self,
        id: u64,
        preview: Option<FilePreview>,
        cx: &mut Context<Self>,
    ) {
        if let Some(entry) = self.download_previews.get_mut(&id) {
            *entry = preview;
            let listed = matches!(self.section, Section::Media | Section::Downloads);
            if (self.library.is_some() && listed) || self.recent_downloads.rows.contains(&id) {
                cx.notify();
            }
        }
    }
}

#[cfg(test)]
mod tests {

    use super::{DAY, HOUR, MINUTE, WEEK, age};

    #[test]
    fn ages_say_how_long_ago_in_words() {
        let now = 1_790_000_000_000.;
        let ago = |by: f64| age(now - by, now, now - 3. * HOUR);
        assert_eq!(ago(10_000.), "just now");
        assert_eq!(
            ago(-5_000.),
            "just now",
            "a clock that went back isn't the future"
        );
        assert_eq!(ago(MINUTE), "1 minute ago");
        assert_eq!(ago(59. * MINUTE), "59 minutes ago");
        assert_eq!(ago(HOUR), "1 hour ago");
        assert_eq!(ago(2. * HOUR + 59. * MINUTE), "2 hours ago");
        assert_eq!(ago(DAY + HOUR), "yesterday");
        assert_eq!(ago(4. * DAY), "4 days ago");
        assert_eq!(ago(WEEK + DAY), "1 week ago");
        assert_eq!(ago(4. * WEEK + 6. * DAY), "4 weeks ago");

        let today = 1_792_965_600_000.;
        let at = |date: f64| age(date, today + 9. * HOUR, today);
        assert_eq!(at(today - 49. * DAY + 20. * HOUR), "Sep 7");
        assert_eq!(at(today - 49. * DAY + MINUTE), "Sep 7");
        assert_eq!(at(today - 50. * DAY + HOUR), "Sep 6");
        assert_eq!(at(today - 299. * DAY + HOUR), "Dec 31, 2025");
        assert_eq!(at(today - 300. * DAY + 23. * HOUR), "Dec 30, 2025");
    }
}
