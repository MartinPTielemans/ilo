use std::path::{Component, Path, PathBuf};

const LINK: &str = "private/var/select/developer_dir";

pub fn developer_folder(target: &Path) -> Option<&Path> {
    let mut names = Vec::new();
    for (at, component) in target.components().enumerate() {
        match (at, component) {
            (0, Component::RootDir) => {}
            (0, _) => return None,
            (_, Component::Normal(name)) => names.push(name.to_str()?),
            _ => return None,
        }
    }
    let ["Applications", app, "Contents", "Developer"] = names[..] else {
        return None;
    };
    let stem = app.strip_suffix(".app")?;
    let spelled = format!("/Applications/{app}/Contents/Developer");
    let exact = target.as_os_str() == spelled.as_str();
    (exact && !stem.is_empty() && !app.starts_with('.')).then_some(target)
}

#[cfg(unix)]
pub fn developer(root: &Path, owner: u32, home: &Path) -> Option<PathBuf> {
    use std::os::unix::fs::MetadataExt;
    let held = |path: &Path, link: bool| {
        std::fs::symlink_metadata(path).is_ok_and(|meta| {
            let kind = meta.file_type();
            let shaped = match link {
                true => kind.is_symlink(),
                false => kind.is_dir() && meta.mode() & 0o022 == 0,
            };
            shaped && meta.uid() == owner
        })
    };
    let link = root.join(LINK);
    if !held(&link, true) || !held(link.parent()?, false) {
        return None;
    }
    let target = std::fs::read_link(&link).ok()?;
    let inside = developer_folder(&target)?.strip_prefix("/").ok()?;
    let root = std::fs::canonicalize(root).ok()?;
    let folder = root.join(inside);
    if std::fs::canonicalize(&folder).ok()? != folder || folder.starts_with(home) {
        return None;
    }
    let contents = folder.parent()?;
    let plain = [contents.parent()?, contents, &folder]
        .into_iter()
        .all(|each| held(each, false));
    plain.then_some(folder)
}
