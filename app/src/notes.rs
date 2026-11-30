pub const SERVICES: &[(&str, &str, &str)] = &[
    ("notion", "Notion", "https://notion.new"),
    ("google-docs", "Google Docs", "https://docs.new"),
    ("word", "Word", "https://word.new"),
    ("confluence", "Confluence", "https://confluence.new"),
];

const DEFAULT: usize = 1;

pub fn service(kept: &str) -> usize {
    SERVICES
        .iter()
        .position(|&(name, _, _)| name == kept)
        .unwrap_or(DEFAULT)
}

pub fn new_document(kept: &str) -> &'static str {
    SERVICES[service(kept)].2
}

pub const NEW_ADDRESSES: &[(&str, &str)] = &[
    ("docs.new", "New Google Doc"),
    ("sheets.new", "New Google Sheet"),
    ("slides.new", "New Google Slides"),
    ("forms.new", "New Google Form"),
    ("meet.new", "New Google Meet"),
    ("linear.new", "New Linear Issue"),
    ("figma.new", "New Figma Design"),
    ("figjam.new", "New FigJam Board"),
    ("replit.new", "New Repl"),
    ("notion.new", "New Notion Page"),
    ("word.new", "New Word Document"),
    ("confluence.new", "New Confluence Page"),
];

pub fn typed_new(typed: &str) -> Option<(&'static str, &'static str)> {
    let typed = typed.trim().to_lowercase();
    let typed = typed.strip_prefix("https://").unwrap_or(&typed);
    let typed = typed.strip_suffix('/').unwrap_or(typed);
    if !typed.contains('.') {
        return None;
    }
    NEW_ADDRESSES
        .iter()
        .copied()
        .find(|(address, _)| address.starts_with(typed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_profile_with_no_service_picked_gets_google_docs() {
        assert_eq!(new_document(""), "https://docs.new");
        assert_eq!(new_document("arc-notes"), "https://docs.new");
        assert_eq!(new_document("notion"), "https://notion.new");
    }

    #[test]
    fn a_new_address_is_named_once_typed_to_its_dot() {
        assert_eq!(typed_new("docs.new"), Some(("docs.new", "New Google Doc")));
        assert_eq!(typed_new(" Meet.N"), Some(("meet.new", "New Google Meet")));
        assert_eq!(
            typed_new("linear."),
            Some(("linear.new", "New Linear Issue"))
        );
        assert_eq!(
            typed_new("https://figjam.new/"),
            Some(("figjam.new", "New FigJam Board"))
        );
        for typed in [
            "",
            "docs",
            "meet",
            "linear",
            "docs.google.com",
            "docs.new/x",
            "d.",
            "new",
        ] {
            assert_eq!(typed_new(typed), None, "{typed:?}");
        }
        for (address, name) in NEW_ADDRESSES {
            assert!(
                address.ends_with(".new") && name.starts_with("New "),
                "{address}"
            );
        }
        for (_, _, url) in SERVICES {
            let address = url.strip_prefix("https://").unwrap_or(url);
            assert!(typed_new(address).is_some(), "{address} has no row");
        }
    }
}
