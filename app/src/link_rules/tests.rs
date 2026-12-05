use super::*;

const WORK: u64 = 1;
const HOME: u64 = 2;

fn rule(condition: Condition, text: &str, space: u64) -> Rule {
    Rule {
        condition,
        text: text.to_string(),
        space,
    }
}

#[test]
fn rules_send_links_to_their_spaces() {
    let rules = Rules {
        rules: vec![
            rule(Condition::Contains, "", HOME),
            rule(Condition::Contains, "Work.Example", WORK),
            rule(Condition::Is, "https://home.example/", HOME),
            rule(Condition::Contains, "home", 9),
            rule(Condition::Contains, "home.example", WORK),
        ],
        otherwise: 0,
    };
    let spaces = [WORK, HOME];
    assert_eq!(
        rules.route("https://mail.work.example/inbox", &spaces),
        (WORK, Some(1))
    );
    assert_eq!(
        rules.route("https://home.example/", &spaces),
        (HOME, Some(2))
    );
    assert_eq!(
        rules.route("https://home.example/more", &spaces),
        (WORK, Some(4))
    );
    assert_eq!(rules.route("https://news.example/", &spaces), (0, None));
    let otherwise = Rules {
        otherwise: HOME,
        ..rules.clone()
    };
    assert_eq!(
        otherwise.route("https://news.example/", &spaces),
        (HOME, None)
    );
    let gone = Rules {
        otherwise: 9,
        ..rules
    };
    assert_eq!(gone.route("https://news.example/", &spaces), (0, None));
}

#[test]
fn is_equal_to_compares_host_and_path() {
    let rule = rule(Condition::Is, "example.com/atc-eq", WORK);
    for url in [
        "https://example.com/atc-eq",
        "https://example.com/atc-eq?x=1",
        "https://example.com/atc-eq#frag",
        "http://example.com/atc-eq",
        "https://www.example.com/atc-eq",
        "https://EXAMPLE.com/ATC-EQ",
        "https://example.com/atc-eq/",
        "https://user@example.com/atc-eq",
    ] {
        assert!(rule.matches(url), "{url}");
    }
    for url in [
        "https://example.com/atc-eq/more",
        "https://example.com/atc",
        "https://example.com/",
        "https://sub.example.com/atc-eq",
        "https://example.com:8080/atc-eq",
        "https://other.example/?u=https://example.com/atc-eq",
    ] {
        assert!(!rule.matches(url), "{url}");
    }
    let pasted = Rule {
        text: "HTTPS://www.example.com/atc-eq/?from=mail#top".into(),
        ..rule.clone()
    };
    assert!(pasted.matches("http://example.com/atc-eq"));
    let home = Rule {
        text: "example.com".into(),
        ..rule.clone()
    };
    assert!(home.matches("https://www.example.com/"));
    assert!(!home.matches("https://example.com/atc-eq"));
    for text in ["https://", "www.", "?x=1"] {
        let empty = Rule {
            text: text.into(),
            ..rule.clone()
        };
        assert!(!empty.matches("https://example.com/"), "{text}");
    }
}

#[test]
fn contains_ignores_the_scheme_www_and_case() {
    let rule = rule(Condition::Contains, "https://example.com/atc-scheme", WORK);
    for url in [
        "http://example.com/atc-scheme",
        "https://www.example.com/atc-scheme",
        "https://EXAMPLE.com/ATC-SCHEME/more",
    ] {
        assert!(rule.matches(url), "{url}");
    }
    let query = Rule {
        text: "tab=Work".into(),
        ..rule.clone()
    };
    assert!(query.matches("https://example.com/?tab=work"));
    assert!(query.matches("https://example.com/#TAB=WORK"));
    let inner = Rule {
        text: "u=https://example.com".into(),
        ..rule.clone()
    };
    assert!(inner.matches("https://other.example/?u=https://example.com/x"));
    let empty = Rule {
        text: "www.".into(),
        ..rule
    };
    assert!(!empty.matches("https://www.example.com/"));
}

#[test]
fn a_rule_sends_a_previews_link_to_another_space() {
    let rules = Rules {
        rules: vec![
            rule(Condition::Contains, "work.example", WORK),
            rule(Condition::Contains, "home.example", HOME),
        ],
        otherwise: HOME,
    };
    let spaces = [WORK, HOME];
    assert_eq!(
        rules.preview_route("https://work.example/doc", &spaces, HOME),
        Some((WORK, 0))
    );
    assert_eq!(
        rules.preview_route("https://work.example/home.example", &spaces, WORK),
        None
    );
    assert_eq!(
        rules.preview_route("https://news.example/", &spaces, WORK),
        None
    );
    let gone = Rules {
        rules: vec![rule(Condition::Contains, "work", 9)],
        otherwise: 0,
    };
    assert_eq!(
        gone.preview_route("https://work.example/", &spaces, HOME),
        None
    );
}

#[test]
fn the_file_keeps_spaces_by_their_place() {
    let rules = Rules {
        rules: vec![
            rule(Condition::Contains, "work\texample", 7),
            rule(Condition::Is, "https://home.example/", 5),
            rule(Condition::Contains, "gone", 9),
        ],
        otherwise: 7,
    };
    let text = rules.to_text(&[5, 7]);
    assert_eq!(
        text,
        "rule\tcontains\t2\twork example\nrule\tis\t1\thttps://home.example/\n\
         rule\tcontains\t-\tgone\notherwise\t2\nseeded\tmeet\n"
    );
    let back = Rules::parse(&text, &[15, 17]);
    assert_eq!(
        back,
        Rules {
            rules: vec![
                rule(Condition::Contains, "work example", 17),
                rule(Condition::Is, "https://home.example/", 15),
                rule(Condition::Contains, "gone", 0),
            ],
            otherwise: 17,
        }
    );
    assert_eq!(
        Rules::parse("rule\tnear\t1\tx\nnonsense\n", &[15]),
        Rules::default()
    );
}
