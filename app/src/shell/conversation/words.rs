use crate::agents::kept;
use crate::agents::task::Folded;
use crate::agents::task::ilo::{
    HelpersLimit as Limit, IloButton, IloKind, LeftOut, NotGiven, SignedInWith,
};
use crate::agents::tier::{self, Tier, Why};
use crate::agents::tools::StepKind;
use crate::product::PRODUCT;

pub const MARK: &str = PRODUCT;
pub const STOP: &str = "Stop";

pub fn says(assistant: &str, said: &str) -> String {
    format!("{assistant} says {said}")
}

const YOU_STOPPED: &str = "You stopped it";
const RESUME_FROM: &str = "Resume from";

pub const COPY_ANSWER: &str = "Copy Answer";

pub fn earlier(steps: usize) -> String {
    match steps {
        1 => "1 earlier step".to_string(),
        steps => format!("{steps} earlier steps"),
    }
}

pub fn split(strands: usize) -> Option<String> {
    (strands > 1).then(|| format!("Split into {strands} strands"))
}

pub fn summary(folded: &Folded, helpers: usize, took: u64) -> Option<String> {
    use crate::agents::task::duration;
    let clause = |&(kind, count): &(StepKind, usize)| match (kind, count) {
        (StepKind::Searched, 1) => Some("Searched the web".to_string()),
        (StepKind::Searched, n) => Some(format!("Searched the web {n} times")),
        (StepKind::Opened, 1) => Some("Opened 1 page".to_string()),
        (StepKind::Opened, n) => Some(format!("Opened {n} pages")),
        (StepKind::Read, _) => match folded.read {
            0 => None,
            1 => Some("Read 1 page".to_string()),
            n => Some(format!("Read {n} pages")),
        },
        _ => None,
    };
    let clauses: Vec<String> = (split(helpers).into_iter())
        .chain(folded.kinds.iter().filter_map(clause))
        .take(3)
        .collect();
    let Some((first, rest)) = clauses.split_first() else {
        let thought = |kind: &StepKind| *kind == StepKind::Thought;
        let steps: usize = (folded.kinds.iter())
            .filter(|(kind, _)| !thought(kind))
            .map(|(_, count)| count)
            .sum();
        return match steps {
            0 if folded.kinds.is_empty() => None,
            0 => Some(format!("Thought for {}", duration(took.max(1)))),
            1 => Some("Ran 1 step".to_string()),
            steps => Some(format!("Ran {steps} steps")),
        };
    };
    let rest = rest.iter().map(|clause| {
        let mut chars = clause.chars();
        let lead = chars.next().map(|lead| lead.to_lowercase().to_string());
        lead.unwrap_or_default() + chars.as_str()
    });
    Some(
        std::iter::once(first.clone())
            .chain(rest)
            .collect::<Vec<_>>()
            .join(", "),
    )
}

pub fn fold(took: Option<u64>, so_far: u64) -> (String, String) {
    use crate::agents::task::duration;
    match took {
        Some(took) => (format!("Woven in {}", duration(took)), String::new()),
        None => ("Weaving".to_string(), duration(so_far)),
    }
}

pub const RETURN_TAB: &str = "Return to Your Tabs";

pub const YOUR_TAB: &str = "Your tab";
pub fn head(kind: &IloKind, agent: &str) -> (String, Option<String>) {
    match kind {
        IloKind::Stopped {
            why: Why::Fenced,
            at,
            ..
        } => (
            format!("stopped {agent} from going to"),
            Some(at.to_string()),
        ),
        IloKind::Stopped { doing, .. } if !doing.is_empty() => {
            (format!("stopped {agent} from {doing}"), None)
        }
        IloKind::Stopped { .. } => (format!("stopped one of {agent}'s steps"), None),
        IloKind::Yours {
            site: Some(site), ..
        } => ("handed this step on".into(), Some(site.to_string())),
        IloKind::Yours { .. } => ("handed this step to you".into(), None),
        IloKind::TabBack { .. } => (format!("· {agent} needs this tab back"), None),
        IloKind::SignedIn { site, .. } => (
            "filled and sent the sign-in form on".into(),
            Some(site.to_string()),
        ),
        IloKind::TierChanged { to, .. } => {
            (format!("· You set this thread to {}", to.label()), None)
        }
        IloKind::KeptTab { title } => ("· You kept".into(), Some(title.to_string())),
        IloKind::Switched { model } => ("· You switched to".into(), Some(model.to_string())),
        IloKind::YouStopped { pages, client } => {
            let mut said = format!("· {YOU_STOPPED}");
            if let Some(pages) = crate::agents::tools::pages_counted(*pages) {
                said = format!("{said} · {pages}");
            }
            if let Some(client) = client {
                said = format!("{said} · {RESUME_FROM} {client}");
            }
            (said, None)
        }
        IloKind::Helpers { limit, .. } => (
            match (*limit, crate::tokens::agents::helpers::MOST) {
                (Limit::Depth, _) => {
                    format!("stopped {agent} when a strand started a strand of its own")
                }
                (Limit::Kind, _) => {
                    format!("stopped {agent} after it started a strand that isn't allowed")
                }
                (Limit::Count, 1) => format!("stopped {agent} after it started more than 1 strand"),
                (Limit::Count, most) => {
                    format!("stopped {agent} after it started more than {most} strands")
                }
            },
            None,
        ),
        IloKind::NotOurTools => (
            format!("stopped {agent}: it started with tools {PRODUCT} doesn't allow"),
            None,
        ),
        IloKind::StartedWithout { folder, .. } => (
            "started this thread without".into(),
            Some(folder.to_string()),
        ),
        IloKind::EndedLeft => (format!("ended what {agent} had left running"), None),
        IloKind::Revoked { folder } => ("\u{b7} You revoked".into(), Some(folder.to_string())),
        IloKind::Added {
            what: LeftOut::Folder(name) | LeftOut::File(name),
        } => ("\u{b7} You added".into(), Some(name.to_string())),
        IloKind::Added {
            what: LeftOut::Files(files),
        } => (format!("\u{b7} You added {files} files"), None),
        IloKind::Removed {
            what: LeftOut::Folder(name) | LeftOut::File(name),
        } => ("\u{b7} You removed".into(), Some(name.to_string())),
        IloKind::Removed {
            what: LeftOut::Files(files),
        } => (format!("\u{b7} You removed {files} files"), None),
        IloKind::NotCopiedHere {
            what: LeftOut::Folder(name) | LeftOut::File(name),
        } => ("\u{b7} Couldn\u{2019}t copy".into(), Some(name.to_string())),
        IloKind::NotCopiedHere {
            what: LeftOut::Files(files),
        } => (
            format!("\u{b7} Couldn\u{2019}t copy {files} files to this thread"),
            None,
        ),
        IloKind::FolderGone { folder } => ("revoked".into(), Some(folder.to_string())),
        IloKind::NotCopied {
            left: LeftOut::File(name) | LeftOut::Folder(name),
        } => ("started this thread without".into(), Some(name.to_string())),
        IloKind::NotCopied {
            left: LeftOut::Files(files),
        } => (
            format!("started this thread without {files} files: {PRODUCT} couldn't copy them"),
            None,
        ),
        IloKind::Resumed { tier } => (format!("resumed this thread at {}", tier.label()), None),
        IloKind::KeptHere => (format!("· {agent} still has this conversation."), None),
        IloKind::Gone => (format!("· {}", kept::gone_words(agent)), None),
        IloKind::NotKept => (format!("· {agent} didn't keep this conversation."), None),
        IloKind::NoProfile => ("· This thread's profile was deleted.".into(), None),
        IloKind::NoSpace => ("· This thread's profile has no Space left.".into(), None),
        IloKind::Kept { words } => (words.to_string(), None),
    }
}

pub fn with_name(kind: &IloKind, own: &str, name: &str) -> (String, std::ops::Range<usize>) {
    let site = matches!(
        kind,
        IloKind::Stopped {
            why: Why::Fenced,
            ..
        } | IloKind::SignedIn { .. }
            | IloKind::Yours { .. }
    );
    let start = own.len() + 1;
    match (site, kind) {
        (true, IloKind::Yours { .. }) => {
            (format!("{own} {name} to you"), start..start + name.len())
        }
        (true, _) => (format!("{own} {name}"), start..start + name.len()),
        (false, _) => {
            let said = format!("{own} \u{201c}{name}\u{201d}");
            let end = said.len();
            (said, start..end)
        }
    }
}

pub fn stored(kind: &IloKind, agent: &str) -> String {
    let (own, name) = head(kind, agent);
    let unnamed = match kind {
        IloKind::NotCopied {
            left: LeftOut::File(_),
        }
        | IloKind::Added {
            what: LeftOut::File(_),
        }
        | IloKind::Removed {
            what: LeftOut::File(_),
        }
        | IloKind::NotCopiedHere {
            what: LeftOut::File(_),
        } => Some("a file"),
        IloKind::StartedWithout { .. }
        | IloKind::NotCopied { .. }
        | IloKind::Revoked { .. }
        | IloKind::Added { .. }
        | IloKind::FolderGone { .. } => Some("a folder"),
        _ => None,
    };
    let mut words = match (name.as_deref(), unnamed) {
        (Some(_), Some(unnamed)) => format!("{own} {unnamed}"),
        (Some(name), None) => with_name(kind, &own, name).0,
        (None, _) => own,
    };
    words.extend(tail(kind));
    let why = match kind {
        IloKind::SignedIn { .. } => None,
        _ => body(kind, name.as_deref().unwrap_or_default()),
    };
    if let Some(why) = why {
        words.push('\n');
        words.push_str(&why);
    }
    words
}

pub fn tail(kind: &IloKind) -> Option<String> {
    match kind {
        IloKind::StartedWithout {
            why: NotGiven::Gone,
            ..
        } => Some(format!(": {PRODUCT} couldn't find it")),
        IloKind::StartedWithout {
            why: NotGiven::Never,
            ..
        } => Some(format!(": {PRODUCT} keeps it from threads")),
        IloKind::FolderGone { .. } => Some(format!(": {PRODUCT} couldn't find it")),
        IloKind::KeptTab { .. } => Some(" as your tab".into()),
        IloKind::NotCopiedHere {
            what: LeftOut::File(_) | LeftOut::Folder(_),
        } => Some(" to this thread".into()),
        IloKind::NotCopied {
            left: LeftOut::File(_) | LeftOut::Folder(_),
        } => Some(format!(": {PRODUCT} couldn't copy it")),
        _ => None,
    }
}

const KEPT_IN: &str = "Settings › Agents";

pub fn link(kind: &IloKind) -> Option<&'static str> {
    match kind {
        IloKind::Stopped {
            why: Why::Fenced, ..
        } => Some(KEPT_IN),
        _ => None,
    }
}

pub fn body(kind: &IloKind, at: &str) -> Option<String> {
    match kind {
        IloKind::Stopped { why, tier, .. } => Some(tier::why_line(*why, *tier, at)),
        IloKind::SignedIn { with, .. } => Some(match with {
            SignedInWith::Saved(account) => format!("With your saved login, {account}"),
            SignedInWith::Extension(name) => format!("With {name}"),
        }),
        IloKind::Yours { .. }
        | IloKind::TabBack { .. }
        | IloKind::TierChanged { .. }
        | IloKind::Switched { .. } => None,
        IloKind::YouStopped { .. } => None,
        IloKind::Helpers { .. } | IloKind::NotOurTools => None,
        IloKind::StartedWithout { .. }
        | IloKind::EndedLeft
        | IloKind::Revoked { .. }
        | IloKind::Added { .. }
        | IloKind::Removed { .. }
        | IloKind::NotCopiedHere { .. }
        | IloKind::FolderGone { .. }
        | IloKind::NotCopied { .. } => None,
        IloKind::Resumed { .. } => None,
        IloKind::KeptHere
        | IloKind::Gone
        | IloKind::NotKept
        | IloKind::NoProfile
        | IloKind::NoSpace => None,
        IloKind::Kept { .. } | IloKind::KeptTab { .. } => None,
    }
}

pub fn count(count: u32) -> Option<String> {
    (count > 1).then(|| format!("· {count} times"))
}

pub fn button(button: IloButton) -> &'static str {
    match button {
        IloButton::Raise(Tier::Look) => "Look only",
        IloButton::Raise(Tier::Work) => "Give Work on pages",
        IloButton::Raise(Tier::Full) => "Give Full access",
        IloButton::PagesBack => "Hand Back",
        IloButton::ShowPage => "Show Page",
        IloButton::NotNow => "Not Now",
        IloButton::StartAgain => "Start Again",
    }
}

pub fn note(buttons: &[IloButton]) -> Option<&'static str> {
    (buttons.contains(&IloButton::Raise(Tier::Full))).then_some("For this thread only")
}

pub fn in_reply_place(replies: bool, threads_off: bool, name: &str) -> Option<String> {
    match (replies, threads_off) {
        (false, _) => Some(format!("Reply in {name}.")),
        (true, true) => Some("Threads are off in Settings › Threads.".to_string()),
        (true, false) => None,
    }
}

pub const REPLY: &str = "Reply";

pub const SEND_NOW: &str = "Send Now";
pub const EDIT: &str = "Edit";
pub const REMOVE: &str = "Remove";
pub const SENDS_WHEN: &str = "Sends when this step ends";
