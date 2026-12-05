use gpui::TestAppContext;

use super::detents::shell_with;
use crate::shell::Folders;

fn today_folder(open: bool) -> Folders {
    Folders {
        folders: [(20, ("Trips".into(), open))].into(),
        parents: [(5, 20), (6, 20)].into(),
        ..Default::default()
    }
}

#[gpui::test]
fn a_todays_folder_is_a_line_above_its_tabs(cx: &mut TestAppContext) {
    let (shell, _) = shell_with(cx, &[1], &[4, 5, 6, 7], today_folder(true));
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.rows().1),
        [4, 20, 5, 6, 7]
    );
    let numbered = shell.read_with(cx, |shell, _| shell.sidebar_rows());
    assert_eq!(numbered, [1, 4, 5, 6, 7]);
    let (shell, _) = shell_with(cx, &[1], &[4, 5, 6, 7], today_folder(false));
    assert_eq!(shell.read_with(cx, |shell, _| shell.rows().1), [4, 20, 7]);
    let numbered = shell.read_with(cx, |shell, _| shell.sidebar_rows());
    assert_eq!(numbered, [1, 4, 7]);
}
