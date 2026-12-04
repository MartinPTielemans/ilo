use crate::runner::Cli;
use crate::tools;

pub const SUMMARY_LENGTH: usize = 28;
pub const PAGES: usize = 10;

#[derive(Clone, Debug, PartialEq)]
pub enum Road {
    Program(Cli),
    Loop { account: String, model: String },
}

impl From<Cli> for Road {
    fn from(cli: Cli) -> Self {
        Road::Program(cli)
    }
}

impl Road {
    pub fn cli(&self) -> Option<Cli> {
        match self {
            Road::Program(cli) => Some(*cli),
            Road::Loop { .. } => None,
        }
    }
}

pub fn with_added(first: String, pages: &[String]) -> String {
    let added = |pages: &[String]| {
        format!(
            "Pages I added, to open in tabs of your own:\n{}",
            pages.join("\n")
        )
    };
    match (pages, first.is_empty()) {
        ([], _) => first,
        (pages, true) => added(pages),
        (pages, false) => format!("{first}\n\n{}", added(pages)),
    }
}

pub mod handed {
    use super::tools;

    pub const HANDED: &str = "tab_handed";
    pub const TAKEN_BACK: &str = "tab_taken_back";
    pub const GIVEN_BACK: &str = "tab_given_back";
    pub const FOLDERED: &str = "tab_put_in_folder_by_thread";
    pub const ARCHIVED: &str = "tab_archived_by_thread";

    pub fn entry(action: &str, site: &str, folder: &str) -> Option<String> {
        let site = tools::stopped_site(site);
        match action {
            HANDED => Some(format!("You moved {site} to the thread")),
            TAKEN_BACK => Some(format!("You returned {site} to your tabs")),
            GIVEN_BACK => Some(format!("{site} returned to your tabs")),
            FOLDERED => Some(format!("The thread put {site} in \u{201c}{folder}\u{201d}")),
            ARCHIVED => Some(format!("The thread archived {site}")),
            _ => None,
        }
    }
}
