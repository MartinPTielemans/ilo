use super::*;

pub(crate) fn first_launch_notes() -> Option<String> {
    #[cfg(target_os = "windows")]
    unsafe {
        platform::host_take_update_notes(keep_update_notes)
    };
    #[cfg(target_os = "linux")]
    if cfg!(feature = "prod") {
        let file = std::path::PathBuf::from(profile_dir()).join("last-version");
        return updates::first_launch_notes(&file, browser::build_info::VERSION);
    }
    UPDATE_NOTES.take()
}

#[cfg(not(target_os = "linux"))]
pub(crate) extern "C" fn keep_update_notes(url: *const c_char) {
    let url = unsafe { CStr::from_ptr(url) }
        .to_string_lossy()
        .into_owned();
    UPDATE_NOTES.set(Some(url));
}

pub(crate) fn updates_available() -> bool {
    static AVAILABLE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    #[cfg(target_os = "linux")]
    let available = flatpak::in_flatpak;
    #[cfg(not(target_os = "linux"))]
    let available = || unsafe { platform::host_updates_available() };
    *AVAILABLE.get_or_init(available)
}

pub(crate) fn start_updates(cx: &mut App) {
    let updater = if updates_available() {
        updates::Updater::Own
    } else if updated_by_store() {
        updates::Updater::Store
    } else {
        updates::Updater::None
    };
    updates::start(updater, Rc::new(SystemUpdater), cx);
    #[cfg(not(target_os = "linux"))]
    updates::checks(Some(automatic_checks()), cx);
    updates::observe(cx, |cx| {
        let ready = updates::ready(cx);
        if MENUS.with_borrow(|menus| menus.update_ready) != ready {
            MENUS.with_borrow_mut(|menus| menus.update_ready = ready);
            show_menus(cx);
        }
    })
    .detach();
    #[cfg(not(target_os = "linux"))]
    {
        let built = match unsafe { platform::host_nightly_build() } {
            true => updates::Track::Nightly,
            false => updates::Track::Release,
        };
        let own = updater == updates::Updater::Own;
        let followed = (own && unsafe { platform::host_nightly_feed() })
            .then(|| followed_track().unwrap_or(built));
        updates::tracks(built, followed, cx);
        unsafe { platform::host_follow_nightly(followed == Some(updates::Track::Nightly)) };
        extern "C" fn restart() {
            restart_because("the updater's install");
        }
        #[cfg(target_os = "windows")]
        {
            extern "C" fn installed(build: u64, own: u64) -> bool {
                let went_in = updates::went_in(build, own);
                if !went_in {
                    update_app_later(updates::didnt_install);
                }
                went_in
            }
            unsafe { platform::host_take_install(installed) };
        }
        unsafe { platform::host_set_automatic_update_checks(automatic_checks()) };
        unsafe { platform::host_start_updater(restart, update_changed) };
    }
    #[cfg(target_os = "linux")]
    if updates_available() {
        cx.spawn(async move |cx| {
            let (portal, events) = match flatpak::Portal::open_session().await {
                Ok(opened) => opened,
                Err(error) => {
                    log!("browser: no updates: {error}");
                    let why = format!("Flatpak’s portal didn’t answer: {error}");
                    return cx.update(|cx| flatpak::changed(flatpak::State::Failed(why), cx));
                }
            };
            log!("browser: updater started");
            let relaunching = portal.clone();
            let retries = cx.update(|cx| {
                flatpak::on_restart(|_| restart_because("the restart into the newest build"), cx);
                flatpak::on_relaunch(move || relaunch_into_newest(&relaunching), cx);
                flatpak::changed(flatpak::State::Current, cx);
                flatpak::retries(cx)
            });
            flatpak::watch(&portal, events, retries, flatpak::ANSWER, |state| {
                log!("browser: update {state:?}");
                cx.update(|cx| flatpak::changed(state.clone(), cx));
            })
            .await;
        })
        .detach();
    }
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn automatic_checks_path() -> String {
    format!("{}/no-automatic-update-checks", profile_dir())
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn automatic_checks() -> bool {
    !std::path::Path::new(&automatic_checks_path()).exists()
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn set_automatic_checks(on: bool) {
    let path = automatic_checks_path();
    _ = match on {
        true => std::fs::remove_file(path),
        false => std::fs::write(path, ""),
    };
    unsafe { platform::host_set_automatic_update_checks(on) };
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn followed_track_path() -> String {
    format!("{}/update-track", profile_dir())
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn followed_track() -> Option<updates::Track> {
    match std::fs::read_to_string(followed_track_path()).ok()?.trim() {
        "nightly" => Some(updates::Track::Nightly),
        "release" => Some(updates::Track::Release),
        _ => None,
    }
}

pub(crate) fn check_for_updates(cx: &mut App) {
    if updates::ready(cx) {
        return updates::act(updates::Action::Restart, cx);
    }
    #[cfg(target_os = "windows")]
    settings::show_room(woven_ui::settings::SettingsRoom::About, cx);
    #[cfg(not(target_os = "linux"))]
    unsafe {
        platform::host_check_for_updates()
    };
    #[cfg(target_os = "linux")]
    flatpak::check(cx);
}

pub(crate) fn updated_by_store() -> bool {
    #[cfg(not(target_os = "linux"))]
    return unsafe { platform::host_updated_by_store() };
    #[cfg(target_os = "linux")]
    false
}

pub(crate) struct SystemUpdater;

impl updates::Host for SystemUpdater {
    fn check(&self, cx: &mut App) {
        #[cfg(not(target_os = "linux"))]
        {
            _ = cx;
            unsafe { platform::host_check_for_updates_quietly() };
        }
        #[cfg(target_os = "linux")]
        if !flatpak::retry(cx) {
            flatpak::check(cx);
        }
    }

    fn show(&self, cx: &mut App) {
        #[cfg(not(target_os = "linux"))]
        {
            _ = cx;
            unsafe { platform::host_check_for_updates() };
        }
        #[cfg(target_os = "linux")]
        flatpak::check(cx);
    }

    fn restart(&self, cx: &mut App) {
        #[cfg(not(target_os = "linux"))]
        {
            _ = cx;
            unsafe { platform::host_install_update() };
        }
        #[cfg(target_os = "linux")]
        flatpak::restart(cx);
    }

    fn check_automatically(&self, on: bool, _: &mut App) {
        #[cfg(not(target_os = "linux"))]
        set_automatic_checks(on);
        #[cfg(target_os = "linux")]
        let _ = on;
    }

    fn follow(&self, track: updates::Track, _: &mut App) {
        #[cfg(not(target_os = "linux"))]
        {
            let name = match track {
                updates::Track::Nightly => "nightly",
                updates::Track::Release => "release",
            };
            if let Err(error) = std::fs::write(followed_track_path(), name) {
                log!("browser: the update track wasn't kept: {error}");
            }
            unsafe { platform::host_follow_nightly(track == updates::Track::Nightly) };
        }
        #[cfg(target_os = "linux")]
        let _ = track;
    }
}

#[cfg(not(target_os = "linux"))]
pub(crate) extern "C" fn update_changed(stage: c_int, version: *const c_char) {
    use updates::Stage;
    let version = (!version.is_null())
        .then(|| {
            unsafe { CStr::from_ptr(version) }
                .to_string_lossy()
                .into_owned()
        })
        .filter(|version| !version.is_empty())
        .map(SharedString::from);
    let stage = match stage {
        platform::UPDATE_CHECKING => Stage::Checking,
        platform::UPDATE_CURRENT => Stage::Current,
        platform::UPDATE_FOUND => Stage::Found(version),
        platform::UPDATE_AVAILABLE => Stage::Available(version),
        platform::UPDATE_DOWNLOADING => Stage::Downloading(version),
        platform::UPDATE_READY => Stage::Ready(version),
        platform::UPDATE_FAILED => Stage::Failed { found: false },
        _ => Stage::Idle,
    };
    update_app_later(move |cx| updates::changed(stage, cx));
}

#[cfg(target_os = "linux")]
pub(crate) fn relaunch_into_newest(portal: &flatpak::Portal) -> bool {
    let lock = std::path::Path::new(&profile_dir()).join("SingletonLock");
    match flatpak::start_newest(portal, &lock, flatpak::SPAWN) {
        Ok(()) => true,
        Err(error) => {
            log!("browser: no relaunch: {error}");
            false
        }
    }
}

pub(crate) fn relaunch_into_update() -> bool {
    #[cfg(not(target_os = "linux"))]
    return unsafe { platform::host_relaunch_into_update() };
    #[cfg(target_os = "linux")]
    {
        let mut relaunched = false;
        update_app(|cx| relaunched = flatpak::relaunch(cx));
        relaunched
    }
}
