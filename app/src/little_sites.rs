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
    let (scheme, rest) = url.split_once("://")?;
    if !scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https") {
        return None;
    }
    let authority = rest.split(['/', '?', '#']).next()?;
    let host = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    let host = match host.rfind(':') {
        Some(at) if !host[at..].contains(']') => &host[..at],
        _ => host,
    };
    let host = host.to_ascii_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host);
    (!host.is_empty()).then(|| host.to_string())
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
}
