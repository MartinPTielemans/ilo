const TRACKERS: &[&str] = &[
    "_hsenc", "_hsmi", "dclid", "fbclid", "gbraid", "gclid", "igshid", "mc_cid", "mc_eid",
    "mkt_tok", "msclkid", "ttclid", "twclid", "wbraid", "yclid",
];

const SITE_TRACKERS: &[(&[&str], &[&str])] = &[
    (&["youtube.com", "youtu.be"], &["si"]),
    (&["instagram.com"], &["igsh"]),
    (&["x.com", "twitter.com"], &["s", "t"]),
];

pub fn clean_link(url: &str) -> String {
    let (rest, fragment) = match url.split_once('#') {
        Some((rest, fragment)) => (rest, Some(fragment)),
        None => (url, None),
    };
    let Some((base, query)) = rest.split_once('?') else {
        return url.to_string();
    };
    let host = host(base);
    let on_site = |sites: &[&str]| {
        (sites.iter()).any(|site| {
            host == *site
                || host
                    .strip_suffix(site)
                    .is_some_and(|sub| sub.ends_with('.'))
        })
    };
    let site_trackers: Vec<&str> = (SITE_TRACKERS.iter())
        .filter(|(sites, _)| on_site(sites))
        .flat_map(|(_, names)| names.iter().copied())
        .collect();
    let kept: Vec<&str> = query
        .split('&')
        .filter(|param| {
            let name = param
                .split('=')
                .next()
                .unwrap_or_default()
                .to_ascii_lowercase();
            let name = name.as_str();
            !name.starts_with("utm_") && !TRACKERS.contains(&name) && !site_trackers.contains(&name)
        })
        .collect();
    let mut clean = base.to_string();
    if !kept.is_empty() {
        clean.push('?');
        clean.push_str(&kept.join("&"));
    }
    if let Some(fragment) = fragment {
        clean.push('#');
        clean.push_str(fragment);
    }
    clean
}

fn host(base: &str) -> String {
    let after = base.split_once("://").map_or(base, |(_, after)| after);
    let authority = after.split('/').next().unwrap_or_default();
    let authority = authority.rsplit('@').next().unwrap_or_default();
    let host = match authority.rsplit_once(':') {
        Some((host, port)) if port.bytes().all(|byte| byte.is_ascii_digit()) => host,
        _ => authority,
    };
    host.trim_end_matches('.').to_ascii_lowercase()
}

#[cfg(test)]
mod tests {
    use super::clean_link;
    use proptest::prelude::*;

    fn unchanged(urls: &[&str]) {
        for url in urls {
            assert_eq!(clean_link(url), *url, "{url}");
        }
    }

    #[test]
    fn leaves_out_trackers_and_keeps_the_rest() {
        let cases = [
            (
                "https://a.test/p?utm_source=x&id=3&utm_Medium=y#top",
                "https://a.test/p?id=3#top",
            ),
            ("https://a.test/?fbclid=1&gclid=2", "https://a.test/"),
            (
                "https://a.test/?q=utm_source&page=2",
                "https://a.test/?q=utm_source&page=2",
            ),
            (
                "https://a.test/#utm_source=x",
                "https://a.test/#utm_source=x",
            ),
            ("https://a.test/path", "https://a.test/path"),
            ("https://a.test/?", "https://a.test/?"),
        ];
        for (url, clean) in cases {
            assert_eq!(clean_link(url), clean, "{url}");
        }
    }

    #[test]
    fn a_videos_time_stays() {
        let cases = [
            ("https://youtu.be/ID?si=X&t=42", "https://youtu.be/ID?t=42"),
            (
                "https://www.youtube.com/watch?v=ID&si=X&t=1m30s",
                "https://www.youtube.com/watch?v=ID&t=1m30s",
            ),
            (
                "https://m.youtube.com/watch?si=X&v=ID",
                "https://m.youtube.com/watch?v=ID",
            ),
        ];
        for (url, clean) in cases {
            assert_eq!(clean_link(url), clean, "{url}");
        }
        unchanged(&[
            "https://www.youtube.com/watch?v=ID&t=1m30s&list=L&index=3",
            "https://youtu.be/ID?t=42",
            "https://www.youtube.com/watch?v=ID#t=42",
            "https://youtu.be/ID#t=1m30s",
            "https://www.youtube.com/watch?v=ID&start=10&end=20",
        ]);
    }

    #[test]
    fn a_sites_trackers_go_on_that_site_alone() {
        let cases = [
            (
                "https://x.com/user/status/1?s=20&t=abc",
                "https://x.com/user/status/1",
            ),
            (
                "https://twitter.com/user/status/1?t=abc&s=46",
                "https://twitter.com/user/status/1",
            ),
            (
                "https://mobile.twitter.com/user/status/1?s=20",
                "https://mobile.twitter.com/user/status/1",
            ),
            (
                "https://www.instagram.com/p/ID/?igsh=X",
                "https://www.instagram.com/p/ID/",
            ),
            (
                "https://WWW.YouTube.com:443/watch?v=ID&SI=X",
                "https://WWW.YouTube.com:443/watch?v=ID",
            ),
        ];
        for (url, clean) in cases {
            assert_eq!(clean_link(url), clean, "{url}");
        }
        unchanged(&[
            "https://example.com/?t=42&s=3",
            "https://www.youtube.com/watch?v=ID&t=42&s=3",
            "https://open.spotify.com/track/ID?si=X",
            "https://example.com/?si=X&igsh=Y",
            "https://x.com/search?q=rust&src=typed_query",
            "https://notx.com/?t=1",
            "https://youtube.com.example/?si=X",
            "https://example.com/?next=https://x.com/a?t=1",
        ]);
    }

    #[test]
    fn a_pages_content_stays() {
        unchanged(&[
            "https://www.google.com/search?q=gpui&hl=en",
            "https://shop.example/item?id=42&page=2&ref=nav&lang=de",
            "https://www.youtube.com/watch?v=ID&list=L",
            "https://files.example/doc.pdf?token=abc&sig=def&expires=1700000000",
            "https://bucket.s3.amazonaws.com/f?X-Amz-Signature=abc&X-Amz-Expires=60",
        ]);
    }

    proptest::proptest! {
        #[test]
        fn clean_link_is_idempotent_strips_trackers_and_preserves_other_params(
            a in "[a-z][a-z0-9]{0,7}",
            b in "[a-z][a-z0-9]{0,7}",
            path in "[a-z0-9/_-]{0,16}",
            kept_key in "[a-z]{2,6}".prop_filter("non-tracker", |k| {
                !k.starts_with("utm_")
                    && !matches!(
                        k.as_str(),
                        "_hsenc" | "_hsmi" | "dclid" | "fbclid" | "gbraid" | "gclid" | "igshid"
                            | "mc_cid" | "mc_eid" | "mkt_tok" | "msclkid" | "ttclid" | "twclid"
                            | "wbraid" | "yclid" | "si" | "igsh" | "s" | "t"
                    )
            }),
            kept_val in "[a-z0-9]{1,8}",
            tracker in proptest::prop_oneof!["utm_source", "UTM_CAMPAIGN", "fbclid", "GCLID", "mc_eid"],
            tracker_val in "[a-z0-9]{1,8}",
            frag in proptest::prop_oneof!["", "top", "utm_source=kept"],
        ) {
            let d = format!("{a}.{b}");
            let suffix = if frag.is_empty() { String::new() } else { format!("#{frag}") };
            let url = format!("https://{d}/{path}?{tracker}={tracker_val}&{kept_key}={kept_val}{suffix}");
            let cleaned = clean_link(&url);
            proptest::prop_assert_eq!(clean_link(&cleaned), cleaned.clone());
            proptest::prop_assert_eq!(cleaned, format!("https://{d}/{path}?{kept_key}={kept_val}{suffix}"));
        }

        #[test]
        fn clean_link_keeps_site_specific_params_off_other_hosts(
            a in "[a-z][a-z0-9]{0,7}",
            b in "[a-z][a-z0-9]{0,7}",
            key in proptest::prop_oneof!["si", "igsh", "s", "t"],
            val in "[a-z0-9]{1,8}",
        ) {
            let d = format!("{a}.{b}");
            proptest::prop_assume!(!matches!(
                d.as_str(),
                "youtube.com" | "youtu.be" | "instagram.com" | "x.com" | "twitter.com"
            ));
            let url = format!("https://{d}/p?{key}={val}");
            proptest::prop_assert_eq!(clean_link(&url), url);
        }
    }
}
