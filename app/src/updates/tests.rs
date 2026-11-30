use std::cell::RefCell;
use std::rc::Rc;

use gpui::{App, Entity, Modifiers, TestAppContext, VisualTestContext};

use super::*;

#[derive(Default)]
struct Recorder {
    asked: RefCell<Vec<&'static str>>,
}

impl Host for Recorder {
    fn check(&self, _: &mut App) {
        self.asked.borrow_mut().push("check");
    }

    fn show(&self, _: &mut App) {
        self.asked.borrow_mut().push("show");
    }

    fn restart(&self, _: &mut App) {
        self.asked.borrow_mut().push("restart");
    }

    fn follow(&self, track: Track, _: &mut App) {
        self.asked.borrow_mut().push(match track {
            Track::Release => "follow releases",
            Track::Nightly => "follow nightlies",
        });
    }
}

struct Shown<'a> {
    row: Entity<VersionRow>,
    cx: &'a mut VisualTestContext,
    host: Rc<Recorder>,
}

fn shown(updater: Updater, cx: &mut TestAppContext) -> Shown<'_> {
    let host = Rc::new(Recorder::default());
    let asked = host.clone();
    cx.update(|cx| start(updater, asked, cx));
    let (row, cx) = cx.add_window_view(|_, cx| VersionRow::new("Version 0.1.0", cx));
    cx.run_until_parked();
    Shown { row, cx, host }
}

impl Shown<'_> {
    fn says(&mut self, stage: Stage) {
        self.cx.update(|_, cx| changed(stage, cx));
        self.cx.run_until_parked();
    }

    fn reads(&mut self) -> (Option<String>, Option<&'static str>) {
        let drawn = self
            .row
            .read_with(self.cx, |row, _| row.button_bounds().is_some());
        let (said, action) = self.cx.update(|_, cx| words(updater(cx), &stage(cx)));
        assert_eq!(
            drawn,
            action.is_some(),
            "the button drawn isn't the one offered"
        );
        (
            said.map(|said| said.to_string()),
            action.map(|(_, title)| title),
        )
    }

    fn click(&mut self) {
        let bounds = self.row.read_with(self.cx, |row, _| row.button_bounds());
        let bounds = bounds.expect("no button drawn");
        self.cx.simulate_click(bounds.center(), Modifiers::none());
        self.cx.run_until_parked();
    }

    fn asked(&self) -> Vec<&'static str> {
        self.host.asked.take()
    }
}

#[gpui::test]
fn the_button_asks_the_updater_to_check(cx: &mut TestAppContext) {
    let mut about = shown(Updater::Own, cx);
    assert_eq!(about.reads(), (None, Some("Check for Updates")));
    about.click();
    assert_eq!(about.asked(), ["check"]);
}

#[gpui::test]
fn checking_says_so(cx: &mut TestAppContext) {
    let mut about = shown(Updater::Own, cx);
    about.click();
    about.says(Stage::Checking);
    assert_eq!(about.reads(), (Some("Checking…".into()), None));
    assert_eq!(about.asked(), ["check"]);
}

#[gpui::test]
fn up_to_date_says_so_and_checks_again(cx: &mut TestAppContext) {
    let mut about = shown(Updater::Own, cx);
    about.says(Stage::Checking);
    about.says(Stage::Current);
    let up_to_date = concat!(env!("PRODUCT_NAME"), " is up to date");
    assert_eq!(
        about.reads(),
        (Some(up_to_date.into()), Some("Check for Updates"))
    );
    about.click();
    assert_eq!(about.asked(), ["check"]);
}

#[gpui::test]
fn downloading_names_the_version(cx: &mut TestAppContext) {
    let mut about = shown(Updater::Own, cx);
    about.says(Stage::Checking);
    about.says(Stage::Downloading(Some("0.1.1".into())));
    assert_eq!(about.reads(), (Some("Downloading 0.1.1…".into()), None));
    about.says(Stage::Downloading(None));
    assert_eq!(
        about.reads(),
        (Some("Downloading the update…".into()), None)
    );
    assert!(about.asked().is_empty());
}

#[gpui::test]
fn an_update_the_updater_waits_on_offers_its_window(cx: &mut TestAppContext) {
    let mut about = shown(Updater::Own, cx);
    about.says(Stage::Found(Some("0.1.5".into())));
    about.says(Stage::Available(Some("0.1.5".into())));
    let available = concat!(env!("PRODUCT_NAME"), " 0.1.5 is available");
    assert_eq!(about.reads(), (Some(available.into()), Some("Show Update")));
    about.click();
    assert_eq!(about.asked(), ["show"]);
    about.says(Stage::Failed { found: false });
    assert_eq!(
        about.reads(),
        (Some("The update didn’t install".into()), Some("Try Again"))
    );
}

#[gpui::test]
fn ready_restarts_into_the_update(cx: &mut TestAppContext) {
    let mut about = shown(Updater::Own, cx);
    about.says(Stage::Downloading(Some("0.1.1".into())));
    about.says(Stage::Ready(Some("0.1.1".into())));
    let ready = concat!(env!("PRODUCT_NAME"), " 0.1.1 is ready");
    assert_eq!(
        about.reads(),
        (Some(ready.into()), Some("Restart to Update"))
    );
    assert_eq!(
        about.cx.update(|_, cx| command_title(cx)),
        "Restart to Update"
    );
    about.click();
    assert_eq!(about.asked(), ["restart"]);
    about.says(Stage::Checking);
    about.says(Stage::Current);
    assert_eq!(about.reads().1, Some("Restart to Update"));
    about.click();
    assert_eq!(about.asked(), ["restart"]);
}

#[gpui::test]
fn a_store_copy_says_the_store_updates_it(cx: &mut TestAppContext) {
    let mut about = shown(Updater::Store, cx);
    let store = concat!("The Microsoft Store updates ", env!("PRODUCT_NAME"));
    assert_eq!(about.reads(), (Some(store.into()), None));
    about.cx.update(|_, cx| act(Action::Check, cx));
    assert!(about.asked().is_empty());
}

#[gpui::test]
fn a_dev_build_has_no_button(cx: &mut TestAppContext) {
    let mut about = shown(Updater::None, cx);
    assert_eq!(about.reads(), (None, None));
    about.cx.update(|_, cx| act(Action::Check, cx));
    assert!(about.asked().is_empty());
    assert_eq!(
        about.cx.update(|_, cx| command_title(cx)),
        "Check for Updates…"
    );
}

#[gpui::test]
fn a_launch_older_than_the_update_installed_says_it_didn_t_install(cx: &mut TestAppContext) {
    assert!(went_in(1572, 1572), "the update's own build");
    assert!(
        went_in(1572, 1580),
        "a newer build, as one installed by hand"
    );
    assert!(!went_in(1572, 1571), "the build it was to replace");
    let mut about = shown(Updater::Own, cx);
    about.cx.update(|_, cx| didnt_install(cx));
    about.cx.run_until_parked();
    assert_eq!(
        about.reads(),
        (Some("The update didn’t install".into()), Some("Try Again"))
    );
    about.click();
    assert_eq!(about.asked(), ["check"]);
    about.says(Stage::Checking);
    assert_eq!(about.reads(), (Some("Checking…".into()), None));
}

#[test]
fn only_the_first_launch_of_a_newer_version_opens_its_notes() {
    let dir = std::env::temp_dir().join(format!("ilo-last-version-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("last-version");
    let launch = |version: &str| first_launch_notes(&file, version);
    let notes = |version: &str| Some(format!("{}#{version}", crate::build_info::WHATS_NEW));
    assert_eq!(launch("0.1.9"), None, "a new profile's first launch");
    assert_eq!(launch("0.1.9"), None, "the same version again");
    assert_eq!(
        launch("0.1.10"),
        notes("0.1.10"),
        "an update, numbered past 0.1.9"
    );
    assert_eq!(launch("0.1.10"), None, "the update's next launch");
    assert_eq!(launch("0.1.9"), None, "a downgrade");
    assert_eq!(
        launch("0.2.0"),
        notes("0.2.0"),
        "an update after the downgrade"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[gpui::test]
fn a_failure_or_a_cancel_offers_the_check_again(cx: &mut TestAppContext) {
    let mut about = shown(Updater::Own, cx);
    about.says(Stage::Checking);
    about.says(Stage::Failed { found: true });
    assert_eq!(
        about.reads(),
        (Some("Couldn’t check for updates".into()), Some("Try Again"))
    );
    about.click();
    assert_eq!(about.asked(), ["check"]);
    about.says(Stage::Downloading(Some("0.1.1".into())));
    about.says(Stage::Failed { found: false });
    assert_eq!(
        about.reads(),
        (Some("The update didn’t install".into()), Some("Try Again"))
    );
    about.says(Stage::Found(None));
    assert_eq!(about.reads(), (Some("An update is available".into()), None));
    about.says(Stage::Idle);
    assert_eq!(about.reads(), (None, Some("Check for Updates")));
}

struct Nightly<'a> {
    row: Entity<NightlyRow>,
    version: Entity<VersionRow>,
    cx: &'a mut VisualTestContext,
    host: Rc<Recorder>,
}

fn nightly(
    updater: Updater,
    built: Track,
    followed: Option<Track>,
    cx: &mut TestAppContext,
) -> Nightly<'_> {
    let host = Rc::new(Recorder::default());
    let asked = host.clone();
    cx.update(|cx| {
        start(updater, asked, cx);
        tracks(built, followed, cx);
    });
    let (row, cx) = cx.add_window_view(|_, cx| NightlyRow::new(cx));
    let version = cx.new(|cx| VersionRow::new("Version 0.2.0 (1688)", cx));
    cx.run_until_parked();
    Nightly {
        row,
        version,
        cx,
        host,
    }
}

impl Nightly<'_> {
    fn reads(&mut self) -> Option<(&'static str, bool)> {
        let drawn = self
            .row
            .read_with(self.cx, |row, _| row.switch_bounds().is_some());
        let shown = self
            .cx
            .update(|_, cx| followed(cx).map(|followed| (built(cx), followed)));
        assert_eq!(
            drawn,
            shown.is_some(),
            "the switch drawn isn't the row offered"
        );
        shown.map(|(built, followed)| (nightly_words(built, followed), followed == Track::Nightly))
    }

    fn click(&mut self) {
        let bounds = self.row.read_with(self.cx, |row, _| row.switch_bounds());
        let bounds = bounds.expect("no switch drawn");
        self.cx.simulate_click(bounds.center(), Modifiers::none());
        self.cx.run_until_parked();
    }

    fn says(&mut self, stage: Stage) {
        self.cx.update(|_, cx| changed(stage, cx));
        self.cx.run_until_parked();
    }

    fn version_reads(&mut self) -> (Option<String>, Option<&'static str>) {
        _ = &self.version;
        let (said, action) = self.cx.update(|_, cx| words(updater(cx), &stage(cx)));
        (
            said.map(|said| said.to_string()),
            action.map(|(_, title)| title),
        )
    }

    fn asked(&self) -> Vec<&'static str> {
        self.host.asked.take()
    }
}

const NIGHTLY_LINE: &str = concat!(
    "Each night’s build of ",
    env!("PRODUCT_NAME"),
    ", ahead of the next release."
);
const KEEPS_LINE: &str = concat!(
    env!("PRODUCT_NAME"),
    " keeps this build until a release is newer."
);

#[gpui::test]
fn the_switch_turns_nightly_builds_on_and_off(cx: &mut TestAppContext) {
    let mut about = nightly(Updater::Own, Track::Release, Some(Track::Release), cx);
    assert_eq!(about.reads(), Some((NIGHTLY_LINE, false)));
    about.click();
    assert_eq!(about.asked(), ["follow nightlies", "check"]);
    assert_eq!(about.reads(), Some((NIGHTLY_LINE, true)));
    about.click();
    assert_eq!(about.asked(), ["follow releases"]);
    assert_eq!(about.reads(), Some((NIGHTLY_LINE, false)));
}

#[gpui::test]
fn a_nightly_turned_off_keeps_its_build(cx: &mut TestAppContext) {
    let mut about = nightly(Updater::Own, Track::Nightly, Some(Track::Nightly), cx);
    assert_eq!(about.reads(), Some((NIGHTLY_LINE, true)));
    about.click();
    assert_eq!(about.asked(), ["follow releases"]);
    assert_eq!(about.reads(), Some((KEEPS_LINE, false)));
    about.says(Stage::Checking);
    about.says(Stage::Current);
    let up_to_date = concat!(env!("PRODUCT_NAME"), " is up to date");
    assert_eq!(
        about.version_reads(),
        (Some(up_to_date.into()), Some("Check for Updates"))
    );
    assert!(about.asked().is_empty());
    about.click();
    assert_eq!(about.asked(), ["follow nightlies", "check"]);
    assert_eq!(about.reads(), Some((NIGHTLY_LINE, true)));
}

#[gpui::test]
fn a_nightly_turned_off_before_starts_off(cx: &mut TestAppContext) {
    let mut about = nightly(Updater::Own, Track::Nightly, Some(Track::Release), cx);
    assert_eq!(about.reads(), Some((KEEPS_LINE, false)));
    assert!(about.asked().is_empty());
}

#[gpui::test]
fn only_a_copy_with_a_nightly_feed_offers_it(_: &mut TestAppContext) {
    let cases = [
        (Updater::Own, None),
        (Updater::Store, Some(Track::Release)),
        (Updater::None, Some(Track::Release)),
    ];
    for (updater, followed) in cases {
        let mut cx = TestAppContext::single();
        let mut about = nightly(updater, Track::Release, followed, &mut cx);
        assert_eq!(
            about.reads(),
            None,
            "{updater:?} with {followed:?} offers nightly builds"
        );
        about.cx.update(|_, cx| follow(Track::Nightly, cx));
        assert!(about.asked().is_empty());
    }
}

#[test]
fn with_whats_new_off_an_update_opens_no_notes() {
    let dir = std::env::temp_dir().join(format!("ilo-whats-new-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let notes = || Some(format!("{}#0.1.10", crate::build_info::WHATS_NEW));
    assert_eq!(notes_to_open(notes(), &dir), notes(), "on, the default");
    std::fs::write(dir.join(NO_WHATS_NEW), "").unwrap();
    assert_eq!(notes_to_open(notes(), &dir), None, "off");
    assert_eq!(notes_to_open(None, &dir), None);
    std::fs::remove_file(dir.join(NO_WHATS_NEW)).unwrap();
    assert_eq!(notes_to_open(notes(), &dir), notes(), "on again");
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui::test]
fn the_version_rows_button_says_what_it_does(cx: &mut TestAppContext) {
    use crate::settings_rows::spoken::{pressable, stops, unnamed};
    use gpui::accesskit::Role;
    let mut about = shown(Updater::Own, cx);
    for (stage, said) in [
        (Stage::Idle, "Check for Updates"),
        (Stage::Failed { found: true }, "Check for Updates Again"),
        (Stage::Ready(Some("0.1.1".into())), "Restart to Update"),
    ] {
        about.says(stage);
        let pressable = pressable(about.cx);
        assert_eq!(unnamed(&pressable), [], "{pressable:?}");
        assert_eq!(
            pressable,
            [(Role::Button, said.to_string(), None)],
            "{said}"
        );
        let stops = stops(about.cx);
        assert_eq!(stops, [(Role::Button, said.to_string(), None)], "{said}");
    }
}

#[gpui::test]
fn the_nightly_switch_is_named(cx: &mut TestAppContext) {
    use crate::settings_rows::spoken::{pressable, unnamed};
    use gpui::accesskit::{Role, Toggled};
    let mut about = nightly(Updater::Own, Track::Release, Some(Track::Release), cx);
    let switch = |about: &mut Nightly| {
        let pressable = pressable(about.cx);
        assert_eq!(unnamed(&pressable), [], "{pressable:?}");
        let tree = about.cx.a11y_tree().expect("a tree");
        (tree.nodes.iter())
            .find(|(_, node)| node.role() == Role::Switch)
            .map(|(_, node)| (node.label().unwrap_or_default().to_string(), node.toggled()))
    };
    assert_eq!(
        switch(&mut about),
        Some(("Get nightly builds".into(), Some(Toggled::False)))
    );
    about.click();
    assert_eq!(about.asked(), ["follow nightlies", "check"]);
    assert_eq!(
        switch(&mut about),
        Some(("Get nightly builds".into(), Some(Toggled::True)))
    );
}
