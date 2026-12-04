#[derive(Default, Debug, PartialEq)]
pub struct Sites {
    sites: Vec<(String, String)>,
}

impl Sites {
    pub fn parse(text: &str) -> Self {
        let sites = text
            .lines()
            .filter_map(|line| line.split_once('\t'))
            .filter(|(host, profile)| !host.is_empty() && !profile.is_empty())
            .map(|(host, profile)| (host.to_string(), profile.to_string()))
            .collect();
        Sites { sites }
    }

    pub fn to_text(&self) -> String {
        self.sites
            .iter()
            .map(|(host, profile)| format!("{host}\t{profile}\n"))
            .collect()
    }

    pub fn profile(&self, url: &str) -> Option<&str> {
        let site = site(url)?;
        self.sites
            .iter()
            .find(|(host, _)| *host == site)
            .map(|(_, profile)| profile.as_str())
    }

    pub fn remember(&mut self, url: &str, profile: &str) -> bool {
        let Some(site) = site(url) else {
            return false;
        };
        match self.sites.iter_mut().find(|(host, _)| *host == site) {
            Some((_, kept)) if kept == profile => false,
            Some((_, kept)) => {
                *kept = profile.to_string();
                true
            }
            None => {
                self.sites.push((site, profile.to_string()));
                true
            }
        }
    }

    pub fn rename(&mut self, from: &str, to: &str) -> bool {
        let mut changed = false;
        for (_, profile) in self.sites.iter_mut().filter(|(_, profile)| profile == from) {
            *profile = to.to_string();
            changed = true;
        }
        changed
    }

    pub fn keep_profiles(&mut self, names: &[&str]) -> bool {
        let before = self.sites.len();
        self.sites
            .retain(|(_, profile)| names.contains(&profile.as_str()));
        self.sites.len() != before
    }
}

pub fn site(url: &str) -> Option<String> {
    let (scheme, _) = url.split_once("://")?;
    if !scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https") {
        return None;
    }
    crate::agents::fence::host_of(url)
}

#[cfg(test)]
mod tests {
    use super::{Sites, site};

    #[test]
    fn a_site_is_its_host_without_www() {
        assert_eq!(
            site("https://www.Example.com/a?b#c").as_deref(),
            Some("example.com")
        );
        assert_eq!(
            site("http://user@mail.example.com:8080/").as_deref(),
            Some("mail.example.com")
        );
        assert_eq!(site("https://[::1]:443/").as_deref(), Some("[::1]"));
        assert_eq!(site("file:///tmp/a.html"), None);
        assert_eq!(site("about:blank"), None);
        assert_eq!(
            site("https://work.example\\@personal.example/").as_deref(),
            Some("work.example")
        );
        assert_eq!(
            site("https://WWW.Example.COM.:8443/").as_deref(),
            Some("example.com")
        );
        assert_eq!(
            site("https://Bücher.example/").as_deref(),
            Some("xn--bcher-kva.example")
        );
    }

    #[test]
    fn the_profile_picked_for_a_site_is_kept() {
        let mut sites = Sites::default();
        assert!(sites.remember("https://www.example.com/a", "Work"));
        assert!(!sites.remember("https://example.com/b", "Work"));
        assert_eq!(sites.profile("https://example.com/c"), Some("Work"));
        assert_eq!(sites.profile("https://other.example/"), None);
        assert!(sites.remember("https://example.com/", "Default"));
        assert!(!sites.remember("about:blank", "Work"));
        sites.remember("https://news.example/", "Work");

        let read = Sites::parse(&sites.to_text());
        assert_eq!(read, sites);
        assert_eq!(Sites::parse("bad line\n\tWork\nhost\t\n"), Sites::default());

        let mut renamed = read;
        assert!(renamed.rename("Work", "Office"));
        assert_eq!(renamed.profile("https://news.example/"), Some("Office"));
        assert!(renamed.keep_profiles(&["Default"]));
        assert_eq!(renamed.profile("https://news.example/"), None);
        assert_eq!(renamed.profile("https://example.com/"), Some("Default"));
    }

    use proptest::prelude::*;

    const PIECES: &[&str] = &[
        "https://",
        "HTTP://",
        "http://",
        "file://",
        "chrome://",
        "javascript:",
        "://",
        "www.",
        "WWW.",
        "example",
        "Example",
        "com",
        ".",
        "..",
        ":",
        ":8443",
        "@",
        "user:pass@",
        "\\",
        "/",
        "?",
        "#",
        "[::1]",
        "[",
        "]",
        "ü",
        "例え",
        " ",
        "\t",
        "%40",
        "%2F",
    ];

    fn url() -> impl Strategy<Value = String> {
        prop_oneof![
            4 => prop::collection::vec(prop::sample::select(PIECES), 0..12)
                .prop_map(|pieces| pieces.concat()),
            1 => any::<String>(),
        ]
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(2048))]

        #[test]
        fn a_site_is_the_host_a_browser_goes_to(url in url()) {
            let Some(found) = site(&url) else {
                return Ok(());
            };
            let parsed = url::Url::parse(url.trim()).expect("a site comes from an address");
            prop_assert!(matches!(parsed.scheme(), "http" | "https"));
            let mut host = parsed.host_str().expect("an http address has a host");
            host = host.trim_end_matches('.');
            while let Some(rest) = host.strip_prefix("www.") {
                if rest.is_empty() {
                    break;
                }
                host = rest;
            }
            prop_assert_eq!(host, found.as_str());
            prop_assert!(!found.is_empty() && found == found.to_lowercase() && found.is_ascii());
            prop_assert_eq!(site(&format!("https://{found}/")), Some(found.clone()));
        }

        #[test]
        fn the_sites_text_reads_back_as_it_was(
            pairs in prop::collection::vec(("[a-vx-z][a-z]{0,7}\\.[a-z]{2,4}", "[A-Za-z ]{1,10}"), 0..8),
        ) {
            let mut sites = Sites::default();
            for (host, profile) in &pairs {
                sites.remember(&format!("https://{host}/"), profile);
            }
            let read = Sites::parse(&sites.to_text());
            prop_assert_eq!(&read, &sites);
            for (host, _) in &pairs {
                let last = pairs.iter().rev().find(|(each, _)| each == host).map(|(_, profile)| profile.as_str());
                prop_assert_eq!(read.profile(&format!("http://WWW.{host}:80/x")), last);
            }
            let hosts: std::collections::HashSet<&String> = sites.sites.iter().map(|(host, _)| host).collect();
            prop_assert_eq!(hosts.len(), sites.sites.len());
        }
    }
}
