use super::found::{Page, Tab};

pub const MOST: usize = 8;

const LEAST_VISITS: u32 = 3;

pub fn favorites(history: &[Page], skip: &[String]) -> Vec<Tab> {
    let skip: Vec<String> = skip
        .iter()
        .filter_map(|url| site(url))
        .map(|(_, site)| site)
        .collect();
    let mut sites: Vec<(String, String, u32)> = Vec::new();
    for page in history {
        let Some((root, site)) = site(&page.url) else {
            continue;
        };
        match sites.iter_mut().find(|(_, each, _)| *each == site) {
            Some((_, _, visits)) => *visits += page.visits,
            None => sites.push((root, site, page.visits)),
        }
    }
    sites.retain(|(_, site, visits)| *visits >= LEAST_VISITS && !skip.contains(site));
    sites.sort_by(|a, b| b.2.cmp(&a.2));
    let tabs = sites.into_iter().take(MOST);
    tabs.map(|(url, _, _)| Tab {
        url,
        name: String::new(),
    })
    .collect()
}

pub fn site_name(url: &str) -> String {
    site(url).map_or_else(|| url.to_string(), |(_, site)| site)
}

fn site(url: &str) -> Option<(String, String)> {
    let (scheme, rest) = url.split_once("://")?;
    let scheme = scheme.to_ascii_lowercase();
    if scheme != "http" && scheme != "https" {
        return None;
    }
    let host = rest.split(['/', '?', '#']).next()?;
    let host = host
        .rsplit_once('@')
        .map_or(host, |(_, host)| host)
        .to_ascii_lowercase();
    let name = host.split(':').next()?;
    let numeric = name.chars().all(|c| c.is_ascii_digit() || c == '.');
    let local = !name.contains('.') || name.ends_with(".local") || name.ends_with(".localhost");
    if name.is_empty() || host.starts_with('[') || numeric || local {
        return None;
    }
    let site = host.strip_prefix("www.").unwrap_or(&host).to_string();
    Some((format!("{scheme}://{host}/"), site))
}
