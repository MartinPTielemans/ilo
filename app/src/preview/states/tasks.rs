use crate::*;
use browser::agents::runner::Cli;
use browser::product::PRODUCT;

pub(crate) const FIRST_TASK: u64 = 9001;

pub(crate) const TASKS: [(&str, &str, Dot); 3] = [
    (
        "Find two tickets for Saturday",
        "Step 3 · Clicking “Tickets”",
        Dot::Working,
    ),
    (
        "Compare the museum passes",
        "Stopped after 6 steps",
        Dot::Ended,
    ),
    (
        "Book a table for four",
        "A table for four at 20:00 is held",
        Dot::Done,
    ),
];

const RECIPE: &str = "## Pancakes for four\n\nFrom [Simple pancakes · Recipes](https://recipes.example/pancakes), 4.8 stars from 1,284 reviews.\n\n**Ingredients**\n\n- 200 g plain flour\n- 2 eggs\n  - at room temperature\n- 300 ml milk\n- A pinch of salt\n\n| Pancakes | Flour | Milk | Eggs |\n|---|---|---|---|\n| 8 | 200 g | 300 ml | 2 |\n| 16 | 400 g | 600 ml | 4 |\n\n1. Whisk the flour, eggs and milk into a smooth batter.\n2. Rest it for *30 minutes*.\n3. Fry a ladleful at a time in a hot, buttered pan.\n\n```\nbatter = flour + eggs + milk\n```";

const ASKED: [&str; 3] = [
    "Find two tickets for Saturday's concert, in the stalls",
    "Compare the museum passes for a weekend in the city",
    "Book a table for four on Friday at 20:00",
];

const WORKING_STEPS: [&str; 3] = [
    "Opened encore.example",
    "Read encore.example",
    "Clicking “Tickets”",
];

const WORKING_PAGES: [(&str, &str); 4] = [
    ("Seats · Saturday", "https://tickets.example/seats"),
    ("Stalls · Seat map", "https://seatmap.example/stalls"),
    ("Basket · Tickets", "https://tickets.example/basket"),
    ("Directions · Concert hall", "https://maps.example/hall"),
];

const STOPPED_PAGES: [(&str, &str); 2] = [
    ("Passes · City Museums", "https://museums.example/passes"),
    ("Weekend pass · Gallery", "https://gallery.example/weekend"),
];

pub(crate) const TASK_PAGES: [(&str, &str); 3] = [
    ("Booking · Taberna", "https://taberna.example/booking"),
    ("Menu · Taberna", "https://taberna.example/menu"),
    ("Directions", "https://maps.example/taberna"),
];

pub(crate) fn task_pages(at: usize) -> Vec<(u64, &'static str, &'static str)> {
    let (first, pages): (u64, &[(&str, &str)]) = match at {
        0 if states::var_os("PREVIEW_TASK").is_some() => {
            (200, &HELPER_PAGES[..bench_helpers().unwrap_or(1)])
        }
        0 => (200, &WORKING_PAGES),
        1 => (150, &STOPPED_PAGES),
        _ => (100, &TASK_PAGES),
    };
    let tabs = FIRST_TASK + first..;
    (tabs
        .zip(pages)
        .map(|(tab, &(title, url))| (tab, title, url)))
    .collect()
}

pub(crate) fn group_state() -> Option<String> {
    let state = states::var("PREVIEW_TASKS").ok()?;
    let one = [
        "done",
        "needs-you",
        "stopped",
        "interrupted",
        "not-installed",
        "two",
    ];
    one.contains(&state.as_str()).then_some(state)
}

pub(crate) fn shown_task(state: &str) -> Option<usize> {
    match state {
        "open" | "needs-you" | "interrupted" => Some(0),
        "stopped" => Some(1),
        "done" | "two" => Some(2),
        _ => None,
    }
}

pub(crate) const HELPER_PAGES: [(&str, &str); 4] = [
    ("Seats · Saturday", "https://tickets.example/seats"),
    ("Stalls · Saturday", "https://stalls.example/saturday"),
    ("Sign in · Box Office", "https://boxoffice.example/sign-in"),
    ("Saturday · Encore", "https://encore.example/saturday"),
];

const FOUR_SHOPS: &str = "Four shops sell Saturday's stalls. I'll look at all four at once.";

const FINDING: &str = "Finding two seats together in the stalls";

const HELPER_NAMES: [&str; 4] = [
    "Stalls at Tickets",
    "Stalls at Stalls",
    "Stalls at Box Office",
    "Stalls at Encore",
];

pub(crate) const HELPER_WAITING: usize = 2;

pub(crate) fn bench_helpers() -> Option<usize> {
    match states::var("PREVIEW_TASK").ok()?.as_str() {
        "helpers" | "helpers-limit" | "helpers-ended" => Some(HELPER_PAGES.len()),
        "helper" => Some(1),
        _ => None,
    }
}

pub(crate) fn bench_helper_waits() -> bool {
    states::var("PREVIEW_TASK").as_deref() == Ok("helpers")
}

pub(crate) fn bench_yours() -> bool {
    states::var("PREVIEW_TASK").as_deref() == Ok("yours")
}

fn helper_lines(count: usize, waits: bool, running: bool) -> Vec<TraceItem> {
    let sites = helper_tabs();
    let now = std::time::Instant::now();
    let began = now.checked_sub(std::time::Duration::from_secs(21));
    let step = |key: usize, tool: &str, title: String, words: &str, under_way| TraceStep {
        kind: Default::default(),
        key,
        glyph: browser::agents::tools::step_glyph(tool),
        title: title.into(),
        description: "".into(),
        running: under_way,
        failed: false,
        opens: Opens::Nothing,
        skill: None,
        under: "".into(),
        page: None,
        says: words.into(),
    };
    let before = |at: usize, site: &str| -> Vec<TraceStep> {
        let done = [
            ("open_tab", format!("Opened {site}")),
            ("click", "Clicked “Seating plan”".to_string()),
            ("scroll", "Scrolled to “Stalls”".to_string()),
            ("click", "Clicked “Saturday 14 Dec”".to_string()),
        ];
        let done = if at == 0 { &done[..] } else { &done[..1] };
        (done.iter().enumerate())
            .map(|(each, (tool, title))| {
                step(100 * (at + 1) + each, tool, title.clone(), "", false)
            })
            .collect()
    };
    let helper = |at: usize, tool: &str, did: &str, words: &str, under_way| {
        let on = step(
            10 + at,
            tool,
            format!("{did} {}", sites[at].1),
            words,
            under_way,
        );
        let mut steps = before(at, &sites[at].1);
        steps.push(TraceStep {
            key: 100 * (at + 1) + 50,
            ..on.clone()
        });
        TraceItem::Helper {
            step: on,
            name: HELPER_NAMES[at].into(),
            tab: Some(sites[at].0),
            began,
            ended: (!running).then_some(now),
            steps,
        }
    };
    (0..count)
        .map(|at| match (at == HELPER_WAITING && waits, running) {
            (true, _) => helper(at, "hand_off", "Handed you", "", false),
            (false, true) => helper(at, "read_page", "Reading", FINDING, true),
            (false, false) => helper(at, "read_page", "Read", FINDING, false),
        })
        .collect()
}

fn helper_trace(count: usize, waits: bool) -> Trace {
    Trace {
        key: 10,
        running: true,
        took: None,
        started: None,
        items: helper_lines(count, waits, true),
    }
}

pub(crate) fn helper_tabs() -> Vec<(u64, SharedString)> {
    let site = |url: &str| url.split('/').nth(2).unwrap_or("").to_string().into();
    let pages = (FIRST_TASK + 200..).zip(HELPER_PAGES);
    pages.map(|(tab, (_, url))| (tab, site(url))).collect()
}

pub(crate) fn task_space(id: u64) -> SpaceEntry {
    (
        id,
        "Task".into(),
        None,
        0,
        "".into(),
        "Claude".into(),
        "".into(),
    )
}

pub(crate) fn task_cards(home: u64) -> Vec<TaskCard> {
    let card = |(at, (title, status, dot)): (u64, (&str, &str, Dot))| TaskCard {
        agent: format!("task-{at}").into(),
        home,
        space: at,
        name: "Claude".into(),
        replies: true,
        title: title.into(),
        unnamed: false,
        status: status.into(),
        steps: match dot {
            Dot::Working => WORKING_STEPS.map(SharedString::from).to_vec(),
            _ => Vec::new(),
        },
        last_tab: None,
        line: (dot == Dot::Done).then(|| status.into()),
        ended_at: None,
        asks: false,
        dot,
        wait: Default::default(),
        word: Word::for_dot(dot),
        pages: (task_pages((at - FIRST_TASK) as usize).iter())
            .map(|&(tab, ..)| tab)
            .collect(),
        kept_picture: None,
        tier: Default::default(),
        question: None,
        open: match dot {
            Dot::Done => {
                let site = |url: &str| url.split('/').nth(2).unwrap_or("").into();
                let pages = task_pages((at - FIRST_TASK) as usize).into_iter();
                pages.map(|(tab, _, url)| (tab, site(url))).collect()
            }
            _ => Vec::new(),
        },
        page_steps: Vec::new(),
        retry: false,
        fix: None,
        kept: Vec::new(),
    };
    let mut cards: Vec<TaskCard> = (FIRST_TASK..).zip(TASKS).map(card).collect();
    if let Ok(which) = states::var("PREVIEW_SESSION") {
        let (status, dot, open) = match which.as_str() {
            "working" => ("Step 4 · Closed example.com", Dot::Working, Vec::new()),
            "open" => {
                let page = (FIRST_TASK + 100, "example.com".into());
                ("10:42", Dot::Done, vec![page])
            }
            _ => ("10:42", Dot::Done, Vec::new()),
        };
        return vec![TaskCard {
            agent: "session-1".into(),
            name: "Claude Code".into(),
            replies: false,
            title: "Claude Code".into(),
            status: status.into(),
            dot,
            wait: Default::default(),
            word: Word::for_dot(dot),
            pages: Vec::new(),
            tier: Default::default(),
            open,
            ..card((FIRST_TASK, TASKS[0]))
        }];
    }
    if states::var("PREVIEW_TASK_STEP").as_deref() == Ok("long") {
        cards[0].status =
            "Step 3 · Comparing the seats in rows 12 to 18 for two on the aisle".into();
    }
    match (bench_helpers(), bench_helper_waits()) {
        (Some(_), true) => {
            let (_, site) = helper_tabs().swap_remove(HELPER_WAITING);
            cards[0].status =
                format!("{} · Sign in to {site}", browser::agents::task::NEEDS_YOU).into();
            cards[0].dot = Dot::Waiting;
            cards[0].word = Word::NeedsYou;
        }
        (Some(count), false) => {
            cards[0].status = helper_trace(count, false).line();
        }
        (None, _) => {}
    }
    if bench_yours() {
        cards[0].status = format!(
            "{} · Sign in to tickets.example",
            browser::agents::task::NEEDS_YOU
        )
        .into();
        cards[0].dot = Dot::Waiting;
    }
    if let Some(count) = bench_helpers().filter(|_| bench_ended().is_none()) {
        let steps = helper_lines(count, bench_helper_waits(), true);
        cards[0].page_steps = (helper_tabs().into_iter().zip(steps))
            .filter_map(|((tab, _), step)| match step {
                TraceItem::Helper { step, .. } => Some((tab, step.title)),
                _ => None,
            })
            .collect();
    }
    if let Some(name) = bench_ended() {
        cards[0].name = name.into();
        cards[0].status = "Two seats in row 12 are in your basket".into();
        cards[0].dot = Dot::Done;
        cards[0].open = vec![(FIRST_TASK + 200, "tickets.example".into())];
    }
    if states::var("PREVIEW_TASK").is_ok_and(|state| state == "not-our-tools") {
        let name = cards[0].name.clone();
        cards[0].status =
            format!("{PRODUCT} stopped {name}: it started with tools {PRODUCT} doesn't allow.")
                .into();
        cards[0].dot = Dot::Ended;
        cards[0].word = Word::Interrupted;
    }
    match group_state().as_deref() {
        Some("needs-you") => {
            cards[0].status = format!(
                "{} · Sign in to tickets.example",
                browser::agents::task::NEEDS_YOU
            )
            .into();
            cards[0].dot = Dot::Waiting;
            cards[0].word = Word::NeedsYou;
            cards.truncate(1);
        }
        Some("interrupted") => {
            cards[0].status = "Claude Code isn't signed in.".into();
            cards[0].dot = Dot::Ended;
            cards[0].word = Word::Interrupted;
            cards[0].fix = Some((
                browser::agents::runner::Cli::Claude,
                browser::agents::sign_in::Offer::SignIn,
            ));
            cards.truncate(1);
        }
        Some("not-installed") => {
            cards[0].status = "Claude isn't installed.".into();
            cards[0].dot = Dot::Ended;
            cards[0].word = Word::Interrupted;
            cards[0].fix = Some((
                browser::agents::runner::Cli::Claude,
                browser::agents::sign_in::Offer::Install,
            ));
            cards.truncate(1);
        }
        Some("stopped") => cards = vec![cards.swap_remove(1)],
        Some("done") => cards = vec![cards.swap_remove(2)],
        Some("two") => drop(cards.remove(1)),
        _ => {}
    }
    if preview_knot() {
        cards[0].title = "Hey".into();
    }
    cards.reverse();
    cards
}

pub(crate) fn preview_knot() -> bool {
    states::var_os("PREVIEW_KNOT").is_some()
}

pub(crate) fn bench_ended() -> Option<&'static str> {
    match states::var("PREVIEW_TASK").ok()?.as_str() {
        "ended" | "gone" | "not-kept" | "helpers-ended" => Some("Claude"),
        "past" | "past-no-profile" | "past-no-space" => Some("Claude"),
        "codex-ended" => Some("Codex"),
        _ => None,
    }
}

pub(crate) fn task_conversation(agent: SharedString) -> Conversation {
    let (title, _, _) = TASKS[0];
    let step = |key, glyph, title: &str, description: &str, running, failed| TraceStep {
        kind: match glyph {
            "icons/globe.svg" => browser::agents::tools::StepKind::Opened,
            "icons/text-align-start.svg" => browser::agents::tools::StepKind::Read,
            _ => browser::agents::tools::StepKind::Clicked,
        },
        key,
        glyph,
        title: title.into(),
        description: description.into(),
        running,
        failed,
        opens: match failed {
            true => Opens::Text("No element matches “Tickets” on the page".into()),
            false => Opens::Nothing,
        },
        skill: None,
        under: "".into(),
        page: Some(OnPage {
            tab: (key != 0).then_some(FIRST_TASK + 200),
            site: "tickets.example".into(),
            title: match key {
                0 => "".into(),
                _ => WORKING_PAGES[0].0.into(),
            },
            went: key == 0,
        }),
        says: "".into(),
    };
    let (click, read) = ("icons/mouse-pointer-2.svg", "icons/text-align-start.svg");
    let items = vec![
        TraceItem::Step(step(
            0,
            "icons/globe.svg",
            "Opened tickets.example",
            &browser::agents::task::duration(2),
            false,
            false,
        )),
        TraceItem::Step(step(1, read, "Read tickets.example", "", false, false)),
        TraceItem::Step(TraceStep {
            says: "Opening Saturday's tickets".into(),
            ..step(2, click, "Couldn't click: not found", "", false, true)
        }),
        TraceItem::Said("The banner is in the way, so I'll close it first.".into()),
        TraceItem::Step(step(3, click, "Clicked “Accept”", "", false, false)),
        TraceItem::Step(step(4, click, "Clicking “Tickets”", "", true, false)),
    ];
    let mut talk = Conversation {
        agent,
        name: "Claude".into(),
        title: title.into(),
        about: format!("{PRODUCT} · Working").into(),
        asked: "Find two tickets for Saturday's concert, in the stalls".into(),
        asked_images: Vec::new(),
        page: None,
        chips: Vec::new(),
        lines: vec![Line::Trace(Trace {
            key: 0,
            running: true,
            took: None,
            started: None,
            items: items.clone(),
        })],
        tabs: vec![
            (FIRST_TASK + 200, "tickets.example".into()),
            (FIRST_TASK + 201, "seatmap.example".into()),
            (FIRST_TASK + 202, "tickets.example".into()),
            (FIRST_TASK + 203, "maps.example".into()),
        ],
        on: Some(FIRST_TASK + 200),
        handed: Vec::new(),
        stoppable: true,
        live: Default::default(),
        open: None,
        answers: Vec::new(),
        writing: false,
        tier: Default::default(),
        finished: Vec::new(),
        folder: None,
        files: Vec::new(),
        adds_files: false,
        images_in: true,
        model: Some(model(Cli::Claude, Some("Opus"))),
        effort: Some((Cli::Claude.efforts().to_vec(), None, None)),
        queued: Vec::new(),
    };
    group_talk(&mut talk, &items);
    bench_task(&mut talk, items);
    if states::var("PREVIEW_TASK_QUEUED").is_ok() {
        talk.queued = vec!["And check whether the circle has two together".into()];
    }
    if thinking_runs() {
        let stage = THINKING_STAGE.load(std::sync::atomic::Ordering::Relaxed);
        let mut items = Vec::new();
        if stage >= 1 {
            let (did, took) = match stage {
                1 => ("Opening tickets.example", String::new()),
                _ => ("Opened tickets.example", browser::agents::task::duration(2)),
            };
            let step = step(0, "icons/globe.svg", did, &took, stage == 1, false);
            items.push(TraceItem::Step(step));
        }
        if stage >= 3 {
            let did = if stage == 3 { "Reading" } else { "Read" };
            let did = format!("{did} tickets.example");
            items.push(TraceItem::Step(step(1, read, &did, "", stage == 3, false)));
        }
        if stage % 2 == 0 {
            items.push(TraceItem::Thinking);
        }
        if stage == 0 {
            talk.title = ASKED[0].into();
        }
        talk.tabs.truncate((stage > 0) as usize);
        talk.on = (stage > 0).then_some(FIRST_TASK + 200);
        talk.lines = vec![Line::Trace(Trace {
            key: 0,
            running: true,
            took: None,
            started: Some(*THINKING_SENT.get_or_init(std::time::Instant::now)),
            items,
        })];
    } else if states::var("PREVIEW_TASK_THINKING").is_ok()
        && let Some(Line::Trace(trace)) = talk.lines.last_mut()
    {
        trace.started = std::time::Instant::now().checked_sub(std::time::Duration::from_secs(12));
        for item in &mut trace.items {
            if let TraceItem::Step(step) = item {
                step.running = false;
            }
        }
        trace.items.push(TraceItem::Thinking);
    }
    if let Some(count) = states::var("PREVIEW_TASK_PAGES")
        .ok()
        .and_then(|n| n.parse().ok())
    {
        talk.tabs.truncate(count);
    }
    talk
}

pub(crate) fn thinking_runs() -> bool {
    states::var("PREVIEW_TASK_THINKING").as_deref() == Ok("run")
}

pub(crate) const THINKING_LEAD: u64 = 3000;

pub(crate) const THINKING_GAPS: [u64; 4] = [2400, 1800, 2600, 1600];

pub(crate) static THINKING_STAGE: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(0);

static THINKING_SENT: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

type Model = (
    Option<browser::shell::MakerMark>,
    SharedString,
    SharedString,
    bool,
);

fn model(cli: Cli, name: Option<&str>) -> Model {
    let caps = cli.caps();
    let word = SharedString::from(name.map_or_else(
        || browser::agents::task::model_name(caps, &crate::recorded_models(caps.id), ""),
        String::from,
    ));
    (
        browser::agents::provider::mark(caps.id),
        word.clone(),
        word,
        cli.switches_model(),
    )
}

fn group_talk(talk: &mut Conversation, items: &[TraceItem]) {
    let cards = task_cards(0);
    let Some(card) = cards.iter().find(|card| card.agent == talk.agent) else {
        return;
    };
    if card.word == Word::Working {
        return;
    }
    let at = (card.space - FIRST_TASK) as usize;
    let site =
        |url: &str| -> SharedString { url.split('/').nth(2).unwrap_or("").to_string().into() };
    let pages = task_pages(at);
    talk.title = card.title.clone();
    talk.asked = ASKED[at].into();
    let name = browser::agents::task::head_name(&card.name, !card.replies);
    talk.about = match card.word {
        Word::Done => format!("{name} · 14:02").into(),
        word => format!("{name} · {}", word.after_name()).into(),
    };
    talk.tabs = (pages.iter().map(|&(tab, _, url)| (tab, site(url)))).collect();
    talk.on = None;
    talk.stoppable = card.word == Word::NeedsYou;
    let read = |key, glyph, did: &str| {
        TraceItem::Step(TraceStep {
            kind: Default::default(),
            key,
            glyph,
            title: format!("{did} {}", site(pages[0].2)).into(),
            description: "".into(),
            running: false,
            failed: false,
            opens: Opens::Nothing,
            skill: None,
            under: "".into(),
            page: Some(OnPage {
                tab: (key != 0).then_some(pages[0].0),
                site: site(pages[0].2),
                title: match key {
                    0 => "".into(),
                    _ => pages[0].1.into(),
                },
                went: key == 0,
            }),
            says: "".into(),
        })
    };
    let steps = match at {
        0 => items[..items.len() - 1].to_vec(),
        _ => vec![
            read(0, "icons/globe.svg", "Opened"),
            read(1, "icons/text-align-start.svg", "Read"),
        ],
    };
    let worked = Line::Trace(Trace {
        key: 0,
        running: false,
        took: Some(40),
        started: None,
        items: steps,
    });
    talk.lines = match card.word {
        Word::Done => {
            talk.finished = vec![(1, "14:02".into())];
            let answer = match states::var("PREVIEW_REPLY").as_deref() {
                Ok("recipe") => RECIPE.into(),
                _ => card.status.clone(),
            };
            vec![worked, Line::Said(answer)]
        }
        Word::NeedsYou => vec![
            worked,
            Line::Ilo(IloLine {
                key: 100,
                kind: IloKind::Yours {
                    tab: pages[0].0,
                    site: None,
                },
                settled: false,
            }),
        ],
        _ => vec![worked],
    };
}

pub(crate) fn bench_task(talk: &mut Conversation, items: Vec<TraceItem>) {
    let Ok(state) = states::var("PREVIEW_TASK") else {
        return;
    };
    let tab = FIRST_TASK + 200;
    let done = |key, items: &[TraceItem]| {
        Line::Trace(Trace {
            key,
            running: false,
            took: Some(40),
            started: None,
            items: items.to_vec(),
        })
    };
    let working = |key: usize, title: &str| {
        Line::Trace(Trace {
            key,
            running: true,
            took: None,
            started: None,
            items: vec![TraceItem::Step(TraceStep {
                kind: Default::default(),
                key,
                glyph: "icons/mouse-pointer-2.svg",
                title: title.to_string().into(),
                description: "".into(),
                running: true,
                failed: false,
                opens: Opens::Nothing,
                skill: None,
                under: "".into(),
                page: None,
                says: "".into(),
            })],
        })
    };
    let ilo = |key, kind, settled| Line::Ilo(IloLine { key, kind, settled });
    let line = |key, kind| ilo(key, kind, false);
    let before = &items[..items.len() - 1];
    let stopped = |why, at: &str, count| IloKind::Stopped {
        tab,
        at: at.to_string().into(),
        doing: format!("clicking \u{201c}{at}\u{201d}").into(),
        why,
        tier: Tier::Work,
        count,
    };
    talk.tabs.truncate(1);
    talk.lines = match state.as_str() {
        "refused" => vec![
            done(0, before),
            Line::Said(
                "Two seats in row 12 are in the basket. Placing the order is the last step.".into(),
            ),
            line(100, stopped(Why::Order, "Place order", 2)),
        ],
        "off-limits" => vec![
            done(0, before),
            line(100, stopped(Why::Fenced, "seatmap.example", 1)),
        ],
        "you-stopped" => {
            talk.about = format!("{} · Stopped", talk.name).into();
            talk.stoppable = false;
            talk.on = None;
            vec![
                done(0, before),
                ilo(
                    100,
                    IloKind::YouStopped {
                        pages: 1,
                        client: None,
                    },
                    true,
                ),
            ]
        }
        "yours" => {
            talk.about = format!("{PRODUCT} · {}", browser::agents::task::NEEDS_YOU).into();
            talk.on = None;
            vec![
            done(0, before),
            Line::Said("tickets.example wants you to sign in before it shows the seats. I'll carry on once you hand the tab back.".into()),
            line(100, IloKind::Yours { tab, site: None }),
        ]
        }
        "tab-back" => vec![
            done(0, before),
            Line::Said("I need the seat map back to pick two seats together.".into()),
            line(
                100,
                IloKind::TabBack {
                    tab: FIRST_TASK + 201,
                },
            ),
        ],
        "signed-in" => vec![
            done(0, before),
            line(
                100,
                IloKind::SignedIn {
                    tab,
                    site: "tickets.example".into(),
                    with: SignedInWith::Saved("ada@example.com".into()),
                },
            ),
            working(10, "Reading this page"),
        ],
        "raised" => {
            talk.tier = Tier::Full;
            vec![
                done(0, before),
                ilo(100, stopped(Why::Order, "Place order", 1), true),
                line(
                    101,
                    IloKind::TierChanged {
                        from: Tier::Work,
                        to: Tier::Full,
                    },
                ),
                working(10, "Clicking “Place order”"),
            ]
        }
        "files-wall" => {
            let said = |key, kind| ilo(key, kind, true);
            talk.about = format!("{PRODUCT} · Stopped").into();
            talk.stoppable = false;
            talk.on = None;
            vec![
                said(
                    100,
                    IloKind::StartedWithout {
                        folder: "Lisbon trip".into(),
                        why: browser::agents::task::ilo::NotGiven::Gone,
                    },
                ),
                done(0, before),
                Line::Said("Two seats in row 12 are in the basket.".into()),
                Line::you("Put the tickets in the folder too."),
                said(
                    102,
                    IloKind::TierChanged {
                        from: Tier::Work,
                        to: Tier::Full,
                    },
                ),
                said(103, IloKind::EndedLeft),
            ]
        }
        "ended" | "picked-up" | "gone" | "not-kept" | "codex-ended" => {
            let ended = state != "picked-up";
            if state == "codex-ended" {
                talk.name = "Codex".into();
                talk.model = Some(model(Cli::Codex, None));
            }
            talk.about = match ended {
                true => format!("{PRODUCT} · 14:02").into(),
                false => talk.about.clone(),
            };
            talk.stoppable = !ended;
            if ended {
                talk.on = None;
            }
            talk.finished = vec![(1, "14:02".into())];
            let mut lines = vec![
                done(0, &items),
                Line::Said(
                    "Two seats in row 12 of the stalls are in your basket on tickets.example."
                        .into(),
                ),
            ];
            match state.as_str() {
                "picked-up" => lines.extend([
                    line(100, IloKind::Resumed { tier: Tier::Work }),
                    Line::you("Are there two together for Sunday too?"),
                    working(10, "Reading this page"),
                ]),
                "gone" => lines.push(line(100, IloKind::Gone)),
                "not-kept" => lines.push(line(100, IloKind::NotKept)),
                _ => {}
            }
            lines
        }
        "not-our-tools" => {
            talk.about = format!("{PRODUCT} · {}", Word::Interrupted.after_name()).into();
            talk.stoppable = false;
            talk.on = None;
            vec![line(100, IloKind::NotOurTools)]
        }
        "past" | "past-no-profile" | "past-no-space" => {
            talk.title = "Concert tickets".into();
            talk.about = format!("{PRODUCT} · 21 Nov").into();
            talk.asked = "".into();
            talk.tabs.clear();
            talk.on = None;
            talk.stoppable = false;
            vec![line(
                100,
                match state.as_str() {
                    "past" => IloKind::KeptHere,
                    "past-no-profile" => IloKind::NoProfile,
                    _ => IloKind::NoSpace,
                },
            )]
        }
        "helpers" => {
            talk.about = format!("{PRODUCT} · {}", browser::agents::task::NEEDS_YOU).into();
            let (tab, site) = helper_tabs().remove(HELPER_WAITING);
            let yours = IloKind::Yours {
                tab,
                site: Some(site),
            };
            vec![
                done(0, before),
                Line::Said(FOUR_SHOPS.into()),
                Line::Trace(helper_trace(HELPER_PAGES.len(), true)),
                line(100, yours),
            ]
        }
        "helper" => vec![
            done(0, before),
            Line::Said("The stalls are on another page. A helper reads them while I go on.".into()),
            Line::Trace(helper_trace(1, false)),
        ],
        "helpers-limit" => vec![
            done(0, before),
            Line::Said(FOUR_SHOPS.into()),
            Line::Trace(helper_trace(HELPER_PAGES.len(), false)),
            line(
                100,
                IloKind::Helpers {
                    tab,
                    limit: browser::agents::task::ilo::HelpersLimit::Count,
                },
            ),
        ],
        "helpers-ended" => {
            talk.about = format!("{PRODUCT} · 14:02").into();
            talk.stoppable = false;
            talk.on = None;
            vec![
                done(0, before),
                Line::Said(FOUR_SHOPS.into()),
                Line::Trace(Trace {
                    key: 10,
                    running: false,
                    took: Some(52),
                    started: None,
                    items: helper_lines(HELPER_PAGES.len(), false, false),
                }),
                Line::Said(
                    "Two seats together in row 12 of the stalls are in your basket at \
                     tickets.example, 38 € each. The other three shops have none left."
                        .into(),
                ),
            ]
        }
        "notes" => {
            let github = browser::agents::notes::note_for("https://github.com/").unwrap();
            let opened = TraceStep {
                kind: Default::default(),
                key: 10,
                glyph: "icons/globe.svg",
                title: "Opened GitHub".into(),
                description: browser::agents::task::duration(2).into(),
                running: false,
                failed: false,
                opens: Opens::Nothing,
                skill: Some(github.name),
                under: "".into(),
                page: None,
                says: "".into(),
            };
            let reading = TraceStep {
                kind: Default::default(),
                key: 11,
                glyph: "icons/text-align-start.svg",
                title: "Reading GitHub".into(),
                description: "".into(),
                running: true,
                failed: false,
                opens: Opens::Nothing,
                skill: None,
                under: "".into(),
                page: None,
                says: "Looking for the pull requests that wait on a review".into(),
            };
            let trace = Trace {
                key: 10,
                running: true,
                took: None,
                started: None,
                items: vec![TraceItem::Step(opened), TraceItem::Step(reading)],
            };
            vec![done(0, before), Line::Trace(trace)]
        }
        _ => vec![done(0, before), working(10, "Reading this page")],
    };
}
