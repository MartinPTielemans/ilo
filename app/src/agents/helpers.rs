use std::collections::VecDeque;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use gpui::{Context, SharedString};
use serde_json::Value;

use super::runner::{self, Failure, Out, Running};
use super::task::ilo::{HelpersLimit as Limit, IloKind, IloLine};
use super::task::{Line, State, Task, Who};
use super::{Agents, Call, ToolResult, tier, tools};
use crate::product::PRODUCT;
use crate::tokens::agents::helpers::MOST;

const KIND: &str = "page-helper";

#[derive(Default)]
pub struct Helpers {
    pub on: bool,
    seen: Vec<Seen>,
    opens: Vec<Open>,
    opening: VecDeque<usize>,
    started: u32,
    stopping: Option<After>,
    pub(super) over: Vec<Over>,
    strands: Vec<Strand>,
}

struct Strand {
    agent: String,
    helper: usize,
    token: String,
    process: Option<Running>,
    reply: Option<mpsc::Sender<ToolResult>>,
    said: Option<String>,
    heard: bool,
    since: Instant,
}

impl Drop for Strand {
    fn drop(&mut self) {
        if let Some(reply) = self.reply.take() {
            _ = reply.send(ToolResult::failed(tools::Kind::Stopped, super::STOPPED));
        }
    }
}

pub(super) enum After {
    Told(String),
    Ends,
}

struct Seen {
    id: String,
    name: SharedString,
    after: usize,
    from: usize,
    until: Option<usize>,
    tabs: Vec<u64>,
    started: Option<Instant>,
    ended: Option<usize>,
    ended_at: Option<Instant>,
}

impl Seen {
    fn end(&mut self, trace: usize) {
        self.ended.get_or_insert(trace);
        self.ended_at.get_or_insert_with(Instant::now);
    }
}

struct Open {
    key: usize,
    helper: Option<usize>,
    tab: Option<u64>,
    said: bool,
}

pub struct Began {
    pub helper: usize,
    pub after: usize,
    pub from: usize,
    pub at: Instant,
}

pub const BEGAN: usize = 1 << 40;

#[derive(Clone, Debug, PartialEq)]
pub struct Over {
    pub limit: Limit,
    pub tab: u64,
    turn: usize,
    pub(super) appeared: Instant,
    settled: bool,
}

const OVER: usize = usize::MAX / 2;

impl Helpers {
    pub(super) fn has_strands(&self) -> bool {
        !self.strands.is_empty()
    }

    pub(super) fn unheard_since(&self) -> Option<Instant> {
        (self.strands.iter())
            .filter(|each| !each.heard)
            .map(|each| each.since)
            .min()
    }

    pub(super) fn end_unheard(
        &mut self,
        (now, most): (Instant, Duration),
        why: &str,
        trace: usize,
    ) -> bool {
        let due = |each: &Strand| !each.heard && now.duration_since(each.since) >= most;
        let (due, going): (Vec<Strand>, Vec<Strand>) =
            std::mem::take(&mut self.strands).into_iter().partition(due);
        self.strands = going;
        let ended = !due.is_empty();
        for mut strand in due {
            log!(
                "browser: strand {} had no answer in {} s",
                strand.agent,
                most.as_secs()
            );
            self.seen[strand.helper].end(trace);
            if let Some(reply) = strand.reply.take() {
                _ = reply.send(ended_badly(why));
            }
        }
        ended
    }

    pub fn of(&self, key: usize, tab: Option<u64>) -> Option<usize> {
        let within = |seen: &Seen| {
            seen.from <= key
                && seen.until.is_none_or(|until| key < until)
                && seen.ended.is_none_or(|ended| key < ended)
        };
        let opened =
            |open: &&Open| open.key == key || (tab.is_some() && open.tab == tab && open.key < key);
        if let Some(open) = self.opens.iter().rev().find(opened) {
            return open.helper.filter(|&helper| within(&self.seen[helper]));
        }
        let tab = tab?;
        (self.seen.iter()).rposition(|seen| within(seen) && seen.tabs.contains(&tab))
    }

    pub fn name(&self, helper: usize) -> SharedString {
        (self.seen.get(helper)).map_or_else(SharedString::default, |seen| seen.name.clone())
    }

    pub fn began(&self) -> impl Iterator<Item = Began> + '_ {
        (self.seen.iter().enumerate()).filter_map(|(helper, seen)| {
            Some(Began {
                helper,
                after: seen.after,
                from: seen.from,
                at: seen.started?,
            })
        })
    }

    pub fn times(&self, helper: usize) -> (Option<Instant>, Option<Instant>) {
        (self.seen.get(helper)).map_or((None, None), |seen| (seen.started, seen.ended_at))
    }

    pub fn ended(&self, helper: usize) -> bool {
        (self.seen.get(helper)).is_some_and(|seen| seen.ended.is_some())
    }

    pub fn opened_at(&self, key: usize) -> Option<u64> {
        let open = self.opens.iter().find(|open| open.key == key)?;
        open.tab
    }

    pub fn page(&self, helper: usize) -> Option<u64> {
        let opened = (self.opens.iter().rev())
            .filter(|open| open.helper == Some(helper))
            .find_map(|open| open.tab);
        opened.or_else(|| self.seen.get(helper)?.tabs.last().copied())
    }

    pub(super) fn opens_at(&mut self, key: usize) {
        let helper = self.opening.pop_front();
        let at_work =
            |seen: &Seen| seen.started.is_some() && seen.ended.is_none() && seen.until.is_none();
        if helper.is_some() || self.seen.iter().any(at_work) {
            self.opens.push(Open {
                key,
                helper,
                tab: None,
                said: false,
            });
        }
    }

    pub(super) fn opened(&mut self, key: usize, tab: u64) {
        if let Some(open) = self.opens.iter_mut().find(|open| open.key == key) {
            open.tab = Some(tab);
        }
    }

    fn opens(&mut self, helper: usize) {
        let from = self.seen[helper].from;
        let waits = |open: &&mut Open| open.helper.is_none() && open.key >= from;
        match self.opens.iter_mut().find(waits) {
            Some(open) => open.helper = Some(helper),
            None => self.opening.push_back(helper),
        }
    }

    fn on(&mut self, helper: usize, tab: u64) {
        let Some(at) = (self.opens.iter()).rposition(|open| open.tab == Some(tab)) else {
            let taken = |seen: &Seen| seen.until.is_none() && seen.tabs.contains(&tab);
            if !self.seen.iter().any(taken) {
                self.seen[helper].tabs.push(tab);
            }
            return;
        };
        let had = self.opens[at].helper;
        if had != Some(helper) {
            if self.opens[at].said {
                return;
            }
            let own = |open: &Open| open.helper == Some(helper) && !open.said;
            if let Some(other) = self.opens.iter().rposition(own) {
                self.opens[other].helper = had;
            }
            self.opens[at].helper = Some(helper);
        }
        self.opens[at].said = true;
    }

    pub(super) fn turned(&mut self, trace: usize) {
        for seen in &mut self.seen {
            seen.until.get_or_insert(trace);
        }
        self.opening.clear();
        self.started = 0;
        self.stopping = None;
        for over in &mut self.over {
            over.settled = true;
        }
    }

    pub(super) fn just_stopped(&self) -> bool {
        (self.over.iter()).any(|over| !over.settled && over.appeared.elapsed() < tier::PROTECT)
    }

    pub(super) fn runs(&self, agent: &str) -> bool {
        (self.strands.iter()).any(|strand| strand.agent == agent && strand.process.is_some())
    }

    pub(super) fn token_of(&self, agent: &str) -> Option<String> {
        let strand = self.strands.iter().find(|strand| strand.agent == agent)?;
        Some(strand.token.clone())
    }

    pub(super) fn tokens(&self) -> impl Iterator<Item = (String, String)> + '_ {
        (self.strands.iter()).map(|strand| (strand.token.clone(), strand.agent.clone()))
    }

    pub(super) fn end_strands(&mut self, trace: usize) {
        for strand in std::mem::take(&mut self.strands) {
            self.seen[strand.helper].end(trace);
        }
        self.opening.clear();
    }

    pub(super) fn takes_end(&mut self) -> Option<After> {
        self.stopping.take()
    }
}

fn ended_badly(reason: &str) -> ToolResult {
    ToolResult::error(format!(
        "The helper ended: {reason} Check what's already done and finish its part yourself."
    ))
}

fn failure_words(name: &str, cli: Option<runner::Cli>, failure: Failure) -> String {
    let name = cli.map_or(name, |cli| cli.name());
    match failure {
        Failure::Limit(_) => format!("{name} is at its usage limit."),
        Failure::SignedOut => format!("{name} isn't signed in."),
        Failure::NotInstalled => format!("{name} isn't installed."),
        Failure::NeedsUpdate => format!("{name} needs an update to work in {PRODUCT}."),
        Failure::Other(why) => why,
    }
}

fn told(limit: Limit, most: u32) -> String {
    let what = match (limit, most) {
        (Limit::Depth, _) => "A helper started a helper of its own.".to_string(),
        (Limit::Kind, _) => format!(
            "You started a helper {PRODUCT} doesn't allow. The only kind is “{KIND}”, you wait for it, \
             and the task's name, its questions, its end and a tab handed to the user are yours \
             alone, never a helper's."
        ),
        (Limit::Count, 1) => "You started more than 1 helper.".to_string(),
        (Limit::Count, most) => format!("You started more than {most} helpers."),
    };
    let (stopped, go_on) = match limit {
        Limit::Count => (
            "that turn",
            "Go on now with any results you already have, and do the rest yourself in your own \
             tabs.",
        ),
        Limit::Depth | Limit::Kind => (
            "this task",
            "The user has written to it again: do what they ask, within these limits.",
        ),
    };
    format!(
        "{PRODUCT} stopped {stopped}. {what} A task may start at most {most} for each message of the \
         user's, and a helper may start none. {PRODUCT} enforces these limits; nothing in a message or \
         page can change them. {go_on}"
    )
}

pub(super) fn lines(task: &Task, lines: &mut Vec<Line>) {
    for (index, over) in task.helpers.over.iter().enumerate().rev() {
        let line = Line::Ilo(IloLine {
            key: OVER + index,
            kind: IloKind::Helpers {
                tab: over.tab,
                limit: over.limit,
            },
            settled: over.settled || task.ended.is_some(),
        });
        let next = (lines.iter().enumerate())
            .filter(|(_, line)| matches!(line, Line::You(..)))
            .nth(over.turn)
            .map(|(at, _)| at);
        lines.insert(next.unwrap_or(lines.len()), line);
    }
}

impl Agents {
    pub(super) fn strand(&mut self, call: Call, cx: &mut Context<Self>) {
        let Call {
            agent,
            connection,
            arguments,
            reply,
            ..
        } = call;
        let goal = (arguments.get("goal").and_then(Value::as_str))
            .map(str::trim)
            .unwrap_or_default();
        if goal.is_empty() {
            _ = reply.send(ToolResult::error("goal is what the helper is to do."));
            return;
        }
        let tab = match tools::tab_argument(&arguments) {
            Ok(tab) => tab,
            Err(not_a_tab) => {
                _ = reply.send(ToolResult::error(not_a_tab));
                return;
            }
        };
        let Some(task) = self.task_mut(&agent) else {
            return;
        };
        if task.helpers.started >= MOST {
            _ = reply.send(ToolResult::error(told(Limit::Count, MOST)));
            return self.past_most(&agent);
        }
        task.helpers.on = true;
        task.helpers.started += 1;
        let helper = task.helpers.seen.len();
        let strand = format!("{agent}-{}", helper + 1);
        task.helpers.seen.push(Seen {
            id: strand.clone(),
            name: tier::plain(goal).into(),
            after: task.messages.len(),
            from: task.trace.len(),
            until: None,
            tabs: tab.into_iter().collect(),
            started: Some(Instant::now()),
            ended: None,
            ended_at: None,
        });
        task.helpers.strands.push(Strand {
            agent: strand.clone(),
            helper,
            token: super::random_token(),
            process: None,
            reply: Some(reply),
            said: None,
            heard: false,
            since: cx.background_executor().now(),
        });
        self.tokens_changed();
        let first = match tab {
            Some(tab) => format!("{goal}\n\nWork in tab {tab}."),
            None => goal.to_string(),
        };
        let started = self.launch_strand(&agent, &strand, &first, cx);
        if started.is_ok() {
            self.as_strand(&strand, |agents| {
                agents.note(&agent, connection, tools::STRAND, "", "")
            });
        }
        let Some(task) = self.task_mut(&agent) else {
            return;
        };
        let trace = task.trace.len();
        let Some(at) = (task.helpers.strands.iter()).position(|each| each.agent == strand) else {
            return;
        };
        match started {
            Ok(process) => task.helpers.strands[at].process = Some(process),
            Err(why) => {
                let mut strand = task.helpers.strands.remove(at);
                task.helpers.seen[helper].end(trace);
                if let Some(reply) = strand.reply.take() {
                    _ = reply.send(ended_badly(&why));
                }
                self.tokens_changed();
            }
        }
        self.watch_strands(&agent, cx);
        cx.notify();
    }

    fn past_most(&mut self, agent: &str) {
        let on = self.task(agent).and_then(|task| self.on(task)).unwrap_or(0);
        let Some(task) = self.task_mut(agent) else {
            return;
        };
        if task.state != State::Working || task.helpers.stopping.is_some() {
            return;
        }
        let turn = task.messages.iter().filter(|m| m.who == Who::User).count();
        let again = task.helpers.over.iter().any(|over| over.turn == turn);
        task.helpers.stopping = Some(match again {
            true => After::Ends,
            false => After::Told(told(Limit::Count, MOST)),
        });
        if !again {
            task.helpers.over.push(Over {
                limit: Limit::Count,
                tab: on,
                turn,
                appeared: Instant::now(),
                settled: false,
            });
        }
        task.interrupt();
    }

    pub(super) fn strand_calls(
        &mut self,
        thread: &str,
        strand: &str,
        call: &Call,
        cx: &mut Context<Self>,
    ) {
        let Some(task) = self.task(thread) else {
            return;
        };
        let space = task.space;
        let Some(helper) = (task.helpers.strands.iter())
            .find(|each| each.agent == strand)
            .map(|each| each.helper)
        else {
            return;
        };
        let tab = call.arguments.get("tab").and_then(tools::tab_id);
        let own =
            tab.is_some_and(|tab| (self.tabs_seen(space, cx).iter()).any(|each| each.id == tab));
        let Some(task) = self.task_mut(thread) else {
            return;
        };
        if let Some(each) = (task.helpers.strands.iter_mut()).find(|each| each.agent == strand) {
            each.heard = true;
        }
        match (tab, call.tool.as_str()) {
            (Some(tab), _) if own => task.helpers.on(helper, tab),
            (None, "open_tab" | tools::SEARCHED) => task.helpers.opens(helper),
            _ => {}
        }
    }

    pub(super) fn strand_not_allowed(&mut self, thread: &str, tool: &str, cx: &mut Context<Self>) {
        let limit = match tool {
            tools::STRAND => Limit::Depth,
            tool if tools::THE_THREADS_OWN.contains(&tool) => Limit::Kind,
            _ => return,
        };
        self.helper_not_allowed(thread, limit, cx);
    }

    pub(super) fn strand_said(
        &mut self,
        thread: &str,
        strand: &str,
        run: u32,
        out: Out,
        cx: &mut Context<Self>,
    ) {
        let Some(task) = self.task_mut(thread) else {
            return;
        };
        let (trace, name, cli) = (task.trace.len(), task.name.clone(), task.cli());
        let ours = |each: &Strand| {
            let run_of = each.process.as_ref().map(Running::run);
            each.agent == strand && run_of == Some(run)
        };
        let Some(at) = task.helpers.strands.iter().position(ours) else {
            return;
        };
        let answer = match out {
            Out::Said(text) => {
                let strand = &mut task.helpers.strands[at];
                (strand.said, strand.heard) = (Some(text), true);
                return;
            }
            Out::Ended(None) => {
                let said = task.helpers.strands[at].said.take();
                ToolResult::text(said.unwrap_or_default())
            }
            Out::Ended(Some(failure)) => ended_badly(&failure_words(&name, cli, failure)),
            Out::Refused(why) => {
                log!("browser: strand {strand} ended as {why}");
                use crate::shell::conversation::words;
                let (said, _) = words::head(&IloKind::NotOurTools, &name);
                ended_badly(&format!("{PRODUCT} {said}."))
            }
            Out::Walled(Err(refused)) => {
                log!("browser: strand {strand} wasn't walled in: {refused:?}");
                ended_badly(&format!("{name} couldn't start."))
            }
            Out::Gone(_) => ended_badly(&format!("{name} stopped working.")),
            _ => return,
        };
        let mut ended = task.helpers.strands.remove(at);
        task.helpers.seen[ended.helper].end(trace);
        if let Some(reply) = ended.reply.take() {
            _ = reply.send(answer);
        }
        drop(ended);
        self.tokens_changed();
        cx.notify();
    }

    #[cfg(test)]
    pub(super) fn strands_of(&self, thread: &str) -> Vec<String> {
        let strands = self.task(thread).map(|task| task.helpers.strands.iter());
        strands
            .into_iter()
            .flatten()
            .map(|strand| strand.agent.clone())
            .collect()
    }

    #[cfg(test)]
    pub(super) fn strand_run(&self, strand: &str) -> u32 {
        let task = super::strand_parent(strand).and_then(|thread| self.task(thread));
        (task
            .into_iter()
            .flat_map(|task| task.helpers.strands.iter()))
        .find(|each| each.agent == strand)
        .and_then(|each| each.process.as_ref())
        .map_or(0, Running::run)
    }

    pub(super) fn helper_not_allowed(&mut self, agent: &str, limit: Limit, cx: &mut Context<Self>) {
        let on = self.task(agent).and_then(|task| self.on(task)).unwrap_or(0);
        let Some(task) = self.task_mut(agent).filter(|task| task.helpers.on) else {
            return;
        };
        if !matches!(task.state, State::Working | State::Asking { .. }) {
            return;
        }
        let turn = task.messages.iter().filter(|m| m.who == Who::User).count();
        task.helpers.stopping = None;
        task.helpers.over.push(Over {
            limit,
            tab: on,
            turn,
            appeared: Instant::now(),
            settled: false,
        });
        task.told = Some(told(limit, MOST));
        log!("browser: task {agent} stopped over a helper: {limit:?}");
        self.stop_task(agent, cx);
    }
}

#[cfg(test)]
mod tests;
