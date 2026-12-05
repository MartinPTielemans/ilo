use super::*;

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

#[test]
fn words_reflect_updater_and_stage() {
    assert_eq!(words(Updater::None, &Stage::Idle), (None, None));
    assert_eq!(
        words(Updater::Own, &Stage::Idle),
        (None, Some((Action::Check, "Check for Updates")))
    );
    assert_eq!(
        words(Updater::Own, &Stage::Checking),
        (Some("Checking…".into()), None)
    );
    assert_eq!(
        words(Updater::Own, &Stage::Ready(Some("0.2.0".into()))).1,
        Some((Action::Restart, RESTART))
    );
}
