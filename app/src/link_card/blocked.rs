use crate::ad_block::{self, Engine, Verdict};

pub fn picture_to_ask(
    engine: Option<&Engine>,
    off_sites: &str,
    picture: &str,
    page: &str,
) -> Option<String> {
    let Some(engine) = engine else {
        return Some(picture.to_string());
    };
    if off_at(off_sites, page) {
        return Some(picture.to_string());
    }
    match ad_block::check(engine, picture, page, "image") {
        Verdict::Block | Verdict::Redirect(_) => None,
        Verdict::Rewrite(url) => Some(url),
        Verdict::Allow | Verdict::AtResponse(_) => Some(picture.to_string()),
    }
}

fn off_at(off_sites: &str, page: &str) -> bool {
    let Some(host) = url::Url::parse(page)
        .ok()
        .and_then(|url| url.host_str().map(str::to_ascii_lowercase))
    else {
        return false;
    };
    off_sites
        .lines()
        .map(|site| site.trim().to_ascii_lowercase())
        .filter(|site| !site.is_empty())
        .any(|site| host == site || host.ends_with(&format!(".{site}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ad_block::{Setup, compile};

    fn engine() -> Engine {
        compile(&Setup {
            folder: std::env::temp_dir().join("ilo-link-card-blocked-none"),
            lists: Vec::new(),
            filters: "||ads.example^\n||img.example/*$image,removeparam=utm_source\n".into(),
        })
    }

    const PAGE: &str = "https://blog.example.com/post";

    #[test]
    fn a_blocked_picture_is_no_picture() {
        let engine = engine();
        let ask = |picture| picture_to_ask(Some(&engine), "", picture, PAGE);
        assert_eq!(ask("https://ads.example/share.png"), None);
        assert_eq!(
            ask("https://cdn.example.net/share.png").as_deref(),
            Some("https://cdn.example.net/share.png")
        );
    }

    #[test]
    fn a_rewritten_picture_is_asked_as_rewritten() {
        let engine = engine();
        assert_eq!(
            picture_to_ask(
                Some(&engine),
                "",
                "https://img.example/a.png?utm_source=x",
                PAGE
            )
            .as_deref(),
            Some("https://img.example/a.png")
        );
    }

    #[test]
    fn the_sites_it_is_off_on_and_no_blocker_ask_it_as_it_is() {
        let engine = engine();
        let ad = "https://ads.example/share.png";
        assert_eq!(
            picture_to_ask(Some(&engine), "other.org\nexample.com\n", ad, PAGE).as_deref(),
            Some(ad)
        );
        assert_eq!(
            picture_to_ask(Some(&engine), "notexample.com", ad, PAGE),
            None
        );
        assert_eq!(picture_to_ask(None, "", ad, PAGE).as_deref(), Some(ad));
    }
}
