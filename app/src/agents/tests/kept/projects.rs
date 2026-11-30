use std::path::{Path, PathBuf};
use std::rc::Rc;

use super::super::*;
use super::{Run, beside};
use crate::agents::kept::{self, Id};
use crate::agents::runner::Cli;
use crate::agents::task::TaskAction;
use crate::agents::tier::Tier;
use crate::agents::wall::{Wall, WallFor};

fn boxed(name: &str, cx: &mut TestAppContext) -> (Run, PathBuf) {
    let run = Run::new(name, cx);
    let projects = run.profile.join("home/.claude/projects");
    std::fs::create_dir_all(&projects).unwrap();
    let home = projects.clone();
    (run.agents).update(cx, |agents, _| {
        agents.tasks.box_available = Some(Ok(()));
        agents.tasks.wall = Some(Rc::new(move |wall: &WallFor| {
            if !wall.keeps {
                return Ok(Wall::for_test(None));
            }
            let dir = wall.task_dir.canonicalize().unwrap();
            let project = home.join(kept::project_name(&dir).unwrap());
            std::fs::create_dir_all(project.join("memory")).unwrap();
            std::fs::write(project.join("conversation.jsonl"), "{}\n").unwrap();
            Ok(Wall::for_test_keeping(project))
        }));
    });
    (run, projects)
}

fn under(projects: &Path) -> Vec<String> {
    let mut names: Vec<String> = (std::fs::read_dir(projects).unwrap())
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn finished(run: &Run, projects: &Path, home: u64, cx: &mut TestAppContext) -> (String, PathBuf) {
    let before = under(projects);
    let agent = (run.agents)
        .update(cx, |agents, cx| {
            let asked = "Find two seats to Lisbon for Saturday";
            agents.start_task(Cli::Claude, asked, None, home, Tier::default(), cx)
        })
        .expect("started");
    run.finish(&agent, cx);
    let made: Vec<_> = (under(projects).into_iter())
        .filter(|name| !before.contains(name))
        .collect();
    assert_eq!(made.len(), 1, "its run made one folder");
    (agent, projects.join(&made[0]))
}

fn purged_none(run: &Run, cx: &mut TestAppContext) {
    cx.run_until_parked();
    assert!(!beside(&run.program, "purge").exists(), "purge was asked");
}

fn unrecorded(projects: &Path) -> Vec<PathBuf> {
    let theirs = projects.join("-Users-someone-Code-app");
    let shaped = projects.join(format!("-tmp-Kept-tasks-{}", Id::new().as_str()));
    for each in [&theirs, &shaped] {
        std::fs::create_dir_all(each).unwrap();
        std::fs::write(each.join("conversation.jsonl"), "{}\n").unwrap();
    }
    vec![theirs, shaped]
}

#[gpui::test]
fn a_thread_removed_by_hand_takes_its_projects_folder(cx: &mut TestAppContext) {
    let (run, projects) = boxed("projects-hand", cx);
    let (agent, folder) = finished(&run, &projects, 1, cx);
    let (_, other) = finished(&run, &projects, 1, cx);
    (run.agents).update(cx, |agents, cx| agents.remove_kept_task(&agent, cx));
    purged_none(&run, cx);
    assert!(folder.symlink_metadata().is_err(), "its folder stayed");
    assert!(
        other.join("conversation.jsonl").exists(),
        "another thread's went"
    );
    assert_eq!(run.kept(cx), (1, 0));
}

#[gpui::test]
fn remove_all_takes_each_threads_projects_folder(cx: &mut TestAppContext) {
    let (run, projects) = boxed("projects-all", cx);
    let (_, one) = finished(&run, &projects, 1, cx);
    let (_, two) = finished(&run, &projects, 1, cx);
    (run.agents).update(cx, |agents, cx| agents.remove_kept_tasks(cx));
    purged_none(&run, cx);
    assert!(one.symlink_metadata().is_err() && two.symlink_metadata().is_err());
    assert_eq!(run.kept(cx), (0, 0));
}

#[gpui::test]
fn a_deleted_profile_takes_its_threads_projects_folders(cx: &mut TestAppContext) {
    let (run, projects) = boxed("projects-profile", cx);
    run.browser.profiles.borrow_mut().push((7, "Profile 2"));
    let (_, stays) = finished(&run, &projects, 1, cx);
    let (_, goes) = finished(&run, &projects, 7, cx);
    let both = vec!["Default".to_string(), "Profile 2".to_string()];
    (run.agents).update(cx, |agents, cx| agents.profiles_are(both, cx));
    let one = vec!["Default".to_string()];
    (run.agents).update(cx, |agents, cx| agents.profiles_are(one, cx));
    purged_none(&run, cx);
    assert!(
        goes.symlink_metadata().is_err(),
        "the deleted profile's stayed"
    );
    assert!(
        stays.join("conversation.jsonl").exists(),
        "the other profile's went"
    );
}

#[gpui::test]
fn the_archives_limit_takes_the_oldest_threads_projects_folder(cx: &mut TestAppContext) {
    let (run, projects) = boxed("projects-archive", cx);
    let (oldest, folder) = finished(&run, &projects, 1, cx);
    let dismiss = |agent: &str, cx: &mut TestAppContext| {
        (run.agents).update(cx, |agents, cx| {
            _ = agents.task_action(agent, TaskAction::Dismiss, cx)
        });
    };
    dismiss(&oldest, cx);
    let mut after = Vec::new();
    while (run.agents).read_with(cx, |agents, _| agents.task(&oldest).is_some()) {
        assert!(after.len() < 30, "the Archive kept it");
        let (agent, folder) = finished(&run, &projects, 1, cx);
        dismiss(&agent, cx);
        after.push(folder);
    }
    purged_none(&run, cx);
    assert!(folder.symlink_metadata().is_err(), "its folder stayed");
    assert!(
        after
            .iter()
            .all(|each| each.join("conversation.jsonl").exists())
    );
}

#[gpui::test]
fn nothing_under_projects_no_thread_recorded_is_touched(cx: &mut TestAppContext) {
    let (run, projects) = boxed("projects-unrecorded", cx);
    let theirs = unrecorded(&projects);
    let (agent, folder) = finished(&run, &projects, 1, cx);
    (run.agents).update(cx, |agents, cx| agents.drop_task(&agent, cx));
    (run.agents).update(cx, |agents, cx| agents.remove_kept_tasks(cx));
    purged_none(&run, cx);
    assert!(folder.symlink_metadata().is_err());
    for each in theirs {
        assert!(
            each.join("conversation.jsonl").exists(),
            "{} was touched",
            each.display()
        );
    }
}
