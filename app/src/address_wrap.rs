use gpui::{AnyElement, IntoElement, ParentElement, SharedString, Styled, div};

const BREAK: char = '\u{200B}';

const LONG_LABEL: usize = 20;

pub fn text(text: &str) -> AnyElement {
    let Some(lines) = lines(text) else {
        return SharedString::from(text.to_owned()).into_any_element();
    };
    div()
        .flex()
        .flex_col()
        .children(lines.into_iter().map(|parts| {
            match <[String; 1]>::try_from(parts) {
                Ok([line]) => SharedString::from(line).into_any_element(),
                Err(parts) => div()
                    .flex()
                    .flex_wrap()
                    .children(parts.into_iter().map(|part| div().min_w_0().child(part)))
                    .into_any_element(),
            }
        }))
        .into_any_element()
}

fn lines(text: &str) -> Option<Vec<Vec<String>>> {
    let marked = marked(text);
    if !marked.contains(BREAK) {
        return None;
    }
    let lines = marked.split('\n').map(|line| {
        if !line.contains(BREAK) {
            return vec![if line.is_empty() {
                " ".into()
            } else {
                line.into()
            }];
        }
        let mut parts = Vec::new();
        let mut part = String::new();
        for c in line.chars() {
            if c != BREAK {
                part.push(c);
            }
            if (c == BREAK || c == ' ') && !part.is_empty() {
                parts.push(std::mem::take(&mut part));
            }
        }
        if !part.is_empty() || parts.is_empty() {
            parts.push(if part.is_empty() { " ".into() } else { part });
        }
        parts
    });
    Some(lines.collect())
}

fn marked(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 16);
    for piece in text.split_inclusive(char::is_whitespace) {
        let word = piece.trim_end_matches(char::is_whitespace);
        let space = &piece[word.len()..];
        let core = word.trim_start_matches(OPENING);
        let lead = &word[..word.len() - core.len()];
        let core = core.trim_end_matches(CLOSING);
        let trail = &word[lead.len() + core.len()..];
        match broken(core) {
            Some(core) => {
                out.push_str(lead);
                out.push_str(&core);
                out.push_str(trail);
            }
            None => out.push_str(word),
        }
        out.push_str(space);
    }
    out
}

const OPENING: &[char] = &['(', '<', '"', '\'', '“', '‘'];
const CLOSING: &[char] = &['.', ',', ';', ':', '!', '?', ')', '>', '"', '\'', '”', '’'];

fn broken(word: &str) -> Option<String> {
    let (scheme, rest) = match word.split_once("://") {
        Some((scheme, rest)) if is_scheme(scheme) => (&word[..scheme.len() + 3], rest),
        _ => ("", word),
    };
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, path) = rest.split_at(end);
    let user = authority.rfind('@').map_or(0, |at| at + 1);
    let (user, host_port) = authority.split_at(user);
    let (host, port) = match host_port.strip_prefix('[') {
        Some(inside) => {
            let close = inside.find(']')? + 2;
            host_port.split_at(close)
        }
        None => match host_port.rfind(':') {
            Some(colon) => host_port.split_at(colon),
            None => (host_port, ""),
        },
    };
    let port_ok = port.is_empty()
        || (port.strip_prefix(':'))
            .is_some_and(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()));
    if host.is_empty() || !port_ok {
        return None;
    }
    let bracketed = host.starts_with('[');
    if !bracketed && !is_host(host, !scheme.is_empty(), !port.is_empty()) {
        return None;
    }
    let mut out = String::with_capacity(word.len() + 8);
    out.push_str(scheme);
    if !scheme.is_empty() {
        out.push(BREAK);
    }
    out.push_str(user);
    match bracketed {
        true => out.push_str(host),
        false => {
            let mut labels = host.split('.').peekable();
            while let Some(label) = labels.next() {
                hyphens_broken(label, &mut out);
                if labels.peek().is_some() {
                    out.push('.');
                    out.push(BREAK);
                }
            }
        }
    }
    if !port.is_empty() {
        out.push(BREAK);
        out.push_str(port);
    }
    out.push_str(path);
    Some(out)
}

fn hyphens_broken(label: &str, out: &mut String) {
    if label.chars().count() <= LONG_LABEL {
        out.push_str(label);
        return;
    }
    let mut chars = label.chars().peekable();
    while let Some(c) = chars.next() {
        out.push(c);
        if c == '-' && chars.peek().is_some_and(|next| *next != '-') {
            out.push(BREAK);
        }
    }
}

fn is_scheme(scheme: &str) -> bool {
    let mut chars = scheme.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}

fn is_host(host: &str, scheme: bool, port: bool) -> bool {
    let labels: Vec<&str> = host.split('.').collect();
    let named = labels
        .iter()
        .all(|label| !label.is_empty() && label.chars().all(|c| c.is_alphanumeric() || c == '-'));
    if !named {
        return false;
    }
    let last = labels[labels.len() - 1];
    let dotted = labels.len() > 1;
    match (scheme, port) {
        (true, _) => true,
        (false, true) => dotted || host.chars().any(char::is_alphabetic),
        (false, false) => {
            dotted && last.chars().count() > 1 && last.chars().any(char::is_alphabetic)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(text: &str) -> String {
        marked(text).replace(BREAK, "|")
    }

    fn same_text(text: &str) {
        assert_eq!(marked(text).replace(BREAK, ""), text, "{text}");
    }

    #[test]
    fn an_address_breaks_after_its_slashes_its_dots_and_before_its_port() {
        let address = "http://sign-in.accounts.example-host.localhost:49217";
        assert_eq!(
            shown(address),
            "http://|sign-in.|accounts.|example-host.|localhost|:49217"
        );
        same_text(address);
    }

    #[test]
    fn a_host_in_a_sentence_breaks_and_the_sentence_does_not() {
        let card = "sign-in.accounts.a-long-example-host-for-the-card.localhost asks you to sign \
                    in. Hand the tab back when you’re done.";
        assert_eq!(
            shown(card),
            "sign-in.|accounts.|a-|long-|example-|host-|for-|the-|card.|localhost asks you to \
             sign in. Hand the tab back when you’re done."
        );
        same_text(card);
    }

    #[test]
    fn a_path_and_a_closing_mark_stay_as_they_are() {
        assert_eq!(
            shown("(see https://docs.example.org/a.b/c?d=e.f)."),
            "(see https://|docs.|example.|org/a.b/c?d=e.f)."
        );
        assert_eq!(shown("“shop.example.com”,"), "“shop.|example.|com”,");
    }

    #[test]
    fn an_international_host_breaks_at_its_dots_in_either_form() {
        assert_eq!(shown("bücher.beispiel.de"), "bücher.|beispiel.|de");
        assert_eq!(
            shown("xn--bcher-kva.xn--beispiel-q4a.de"),
            "xn--bcher-kva.|xn--beispiel-q4a.|de"
        );
        assert_eq!(shown("https://例え.テスト/"), "https://|例え.|テスト/");
    }

    #[test]
    fn an_ipv6_host_keeps_its_colons_and_breaks_before_its_port() {
        assert_eq!(
            shown("http://[2001:db8::1]:8443/"),
            "http://|[2001:db8::1]|:8443/"
        );
        assert_eq!(shown("[::1]"), "[::1]");
        assert_eq!(shown("[::1]例"), "[::1]例");
        assert_eq!(shown("http://[::1]x80/"), "http://[::1]x80/");
        same_text("http://[2001:db8::1]:8443/");
    }

    #[test]
    fn a_long_label_also_breaks_after_its_hyphens_and_a_short_one_does_not() {
        assert_eq!(
            shown("https://my-app-git-feature-branch-team.example.app/"),
            "https://|my-|app-|git-|feature-|branch-|team.|example.|app/"
        );
        assert_eq!(
            shown("one-two-three-four-5.example.com"),
            "one-two-three-four-5.|example.|com"
        );
        same_text("https://my-app-git-feature-branch-team.example.app/");
    }

    #[test]
    fn a_long_punycode_label_keeps_its_prefix_whole() {
        let host = "xn--a-long-label-for-the-test-qva.example";
        assert_eq!(
            shown(host),
            "xn--|a-|long-|label-|for-|the-|test-|qva.|example"
        );
        same_text(host);
        let parts: Vec<String> = lines(host).unwrap().concat();
        assert!(parts.iter().all(|part| !part.starts_with('-')), "{parts:?}");
        assert_eq!(parts.concat(), host);
    }

    #[test]
    fn one_long_label_has_no_place_to_break_inside_it() {
        let label = "a".repeat(80);
        let host = format!("{label}.example");
        assert_eq!(shown(&host), format!("{label}.|example"));
    }

    #[test]
    fn a_host_with_a_port_and_no_dot_breaks_before_the_port() {
        assert_eq!(shown("localhost:8080"), "localhost|:8080");
        assert_eq!(shown("http://localhost/"), "http://|localhost/");
        assert_eq!(shown("10.0.0.1:80"), "10.|0.|0.|1|:80");
    }

    #[test]
    fn prose_is_not_taken_for_an_address() {
        for text in [
            "Sign in. Hand the tab back when you’re done.",
            "e.g. 2.5 MB of 3.14 at 12:30, 3:2",
            "Settings › Agents: on.",
            "note: done",
            "a: b",
            "",
        ] {
            assert_eq!(marked(text), text);
            assert_eq!(lines(text), None, "{text}");
        }
    }

    #[test]
    fn whitespace_and_line_ends_are_kept() {
        let message = "http://a.example:81\n\nYour connection to this site isn’t private.";
        assert_eq!(
            shown(message),
            "http://|a.|example|:81\n\nYour connection to this site isn’t private."
        );
        same_text(message);
    }

    #[test]
    fn a_line_with_an_address_wraps_between_its_parts_and_its_words() {
        let card = "sign-in.accounts.long-host.localhost asks you to sign in.";
        assert_eq!(
            lines(card).unwrap(),
            [vec![
                "sign-in.",
                "accounts.",
                "long-host.",
                "localhost ",
                "asks ",
                "you ",
                "to ",
                "sign ",
                "in."
            ]]
        );
        let title = "shop.example.com wants\u{a0}to";
        assert_eq!(
            lines(title).unwrap(),
            [vec!["shop.", "example.", "com ", "wants\u{a0}to"]]
        );
    }

    #[test]
    fn a_line_without_an_address_stays_one_text() {
        let message = "http://a.example:81\n\nYour connection to this site isn’t private.";
        assert_eq!(
            lines(message).unwrap(),
            [
                vec!["http://", "a.", "example", ":81"],
                vec![" "],
                vec!["Your connection to this site isn’t private."]
            ]
        );
    }

    #[test]
    fn the_parts_together_are_the_text() {
        for text in [
            "http://sign-in.accounts.a-long-example-host-for-the-dialog.localhost:49217",
            "(see https://docs.example.org/a.b/c?d=e.f).",
            "http://[2001:db8::1]:8443/ and bücher.beispiel.de",
        ] {
            let parts: String = lines(text).unwrap().concat().concat();
            assert_eq!(parts, text);
        }
    }

    fn breaks(text: &str, chars: f32, cx: &mut gpui::VisualTestContext) -> Vec<usize> {
        use gpui::{TextRun, px};
        let (font, size) = (gpui::font(crate::face::UI), px(10.));
        let run = TextRun {
            len: text.len(),
            font: font.clone(),
            color: Default::default(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let text = gpui::SharedString::from(text.to_string());
        cx.update(|window, _| {
            let system = window.text_system();
            let each = system
                .advance(system.resolve_font(&font), size, 'm')
                .unwrap()
                .width;
            let shaped = system.shape_text(text, size, &[run], Some(each * chars), None);
            let line = shaped.unwrap().into_iter().next().unwrap();
            let runs = &line.unwrapped_layout.runs;
            (line.wrap_boundaries.iter())
                .map(|at| runs[at.run_ix].glyphs[at.glyph_ix].index)
                .collect()
        })
    }

    #[gpui::test]
    fn a_path_that_fits_a_line_wraps_whole(cx: &mut gpui::TestAppContext) {
        let cx = cx.add_empty_window();
        let within = |text: &str, path: &str, cx: &mut gpui::VisualTestContext, chars: f32| {
            let start = text.find(path).unwrap();
            let all = breaks(text, chars, cx);
            let inside = (all.iter().copied()).filter(|&at| at > start && at < start + path.len());
            (all.clone(), inside.collect::<Vec<_>>())
        };
        let path = "~/.codex/config.toml";
        let text = format!("Connect adds the browser to {path} for Codex.");
        let (all, inside) = within(&text, path, cx, 22.);
        assert!(
            !all.is_empty() && inside.is_empty(),
            "{text:?} broke at {all:?}"
        );

        let long = "/usr/local/share/applications/ilo/bin/ilo-command";
        let text = format!("Run it from {long} once.");
        let (all, inside) = within(&text, long, cx, 20.);
        assert!(!inside.is_empty(), "{text:?} broke at {all:?}");
        for at in inside {
            assert_eq!(&text[at..at + 1], "/", "{text:?} broke at {all:?}");
        }

        let text = "A row's detail line wraps at its spaces as any sentence does.";
        let all = breaks(text, 20., cx);
        assert!(all.len() > 1, "{all:?}");
        for at in all {
            assert_eq!(&text[at - 1..at], " ", "{text:?} broke at {at}");
        }
    }

    fn joined(lines: &[Vec<String>]) -> String {
        let lines: Vec<String> = lines.iter().map(|parts| parts.concat()).collect();
        lines.join("\n")
    }

    fn expected(text: &str) -> String {
        let text = text.replace(BREAK, "");
        let lines: Vec<&str> = (text.split('\n'))
            .map(|line| if line.is_empty() { " " } else { line })
            .collect();
        lines.join("\n")
    }

    const PIECES: &[&str] = &[
        "https://",
        "http://",
        "HTTP://",
        "ftp://",
        "://",
        "example",
        "a-long-label-with-many-hyphens",
        "--",
        "-",
        ".",
        "..",
        ":",
        ":8080",
        ":x",
        "@",
        "user:pass@",
        "[",
        "]",
        "[2001:db8::1]",
        "/",
        "?q=1",
        "#top",
        "com",
        "例え",
        "テスト",
        "bücher",
        "xn--bcher-kva",
        "👩\u{200D}👩\u{200D}👧",
        "e\u{301}",
        "\u{200B}",
        "\u{200D}",
        "\u{a0}",
        "\u{3000}",
        " ",
        "\n",
        "\r\n",
        "\t",
        "(",
        ")",
        "“",
        "”",
        "’",
        "\"",
        ",",
    ];

    fn text() -> impl Strategy<Value = String> {
        prop_oneof![
            4 => prop::collection::vec(prop::sample::select(PIECES), 0..30)
                .prop_map(|pieces| pieces.concat()),
            1 => any::<String>(),
        ]
    }

    use proptest::prelude::*;

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(2048))]

        #[test]
        fn marking_only_adds_breaks(text in text()) {
            let marked = marked(&text);
            prop_assert_eq!(marked.replace(BREAK, ""), text.replace(BREAK, ""));
            prop_assert!(marked.chars().filter(|&c| c != BREAK).eq(text.chars().filter(|&c| c != BREAK)));
        }

        #[test]
        fn the_parts_together_are_the_text_on_its_lines(text in text()) {
            let Some(lines) = lines(&text) else {
                prop_assert!(!marked(&text).contains(BREAK));
                return Ok(());
            };
            prop_assert_eq!(lines.len(), text.split('\n').count());
            for parts in &lines {
                prop_assert!(!parts.is_empty());
                prop_assert!(parts.iter().all(|part| !part.is_empty() && !part.contains(BREAK) && !part.contains('\n')));
            }
            prop_assert_eq!(joined(&lines), expected(&text));
        }
    }

    #[test]
    fn a_line_of_breaks_alone_still_takes_a_line() {
        let text = "example.com\n\u{200B}\nnext";
        assert_eq!(
            lines(text).unwrap(),
            [vec!["example.", "com"], vec![" "], vec!["next"]]
        );
    }
}
