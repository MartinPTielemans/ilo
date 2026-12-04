pub use woven_agents::child::*;

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    fn sources(dir: &Path, found: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                sources(&path, found);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                found.push(path);
            }
        }
    }

    #[test]
    fn every_program_starts_through_command() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut files = Vec::new();
        for dir in ["src", "platform", "windows"] {
            sources(&root.join(dir), &mut files);
        }
        for krate in std::fs::read_dir(root.join("crates")).unwrap().flatten() {
            sources(&krate.path().join("src"), &mut files);
        }
        assert!(files.len() > 50, "the scan found the app's code");
        let bare: Vec<String> = (files.iter())
            .filter(|file| !file.ends_with("src/child.rs"))
            .flat_map(|file| {
                let text = std::fs::read_to_string(file).unwrap();
                let file = file.strip_prefix(root).unwrap().display().to_string();
                (text.lines().enumerate())
                    .filter(|(_, line)| line.contains("Command::new("))
                    .map(move |(number, line)| format!("{file}:{}: {}", number + 1, line.trim()))
                    .collect::<Vec<_>>()
            })
            .collect();
        assert!(
            bare.is_empty(),
            "start these with browser::child::command:\n{}",
            bare.join("\n")
        );
    }
}
