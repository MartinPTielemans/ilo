use std::collections::{HashSet, VecDeque};
use std::time::Instant;

use serde_json::Value;

use super::model::{Caps, Delta, Failure, Item, Part, Request, Steer, Thinking, Tool};
use super::runner::Out;

pub mod run;
#[cfg(test)]
mod tests;

const ROOM: (u32, u32) = (4, 5);
const PICTURE: usize = 1600;
const STOPPED: &str = "The user stopped this before it finished.";
const SUMMARIZE: &str = "Summarize the conversation so far for yourself to go on from: what the \
     user asked, what you found and did, and what is left. Keep names, addresses and numbers \
     exactly. Write only the summary.";
const SUMMARY: &str = "The conversation before this point, summarized:";
pub const WITHHELD: &str = "[page not kept]";

#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    Model {
        turn: u32,
        request: Request,
    },
    Cancel(u32),
    Run {
        id: String,
        name: String,
        args: Value,
    },
    Out(Out),
    Ended(Option<Failure>),
}

struct Waiting {
    id: String,
    result: Option<(Vec<Part>, bool)>,
}

pub struct Turns {
    pub items: Vec<Item>,
    instructions: String,
    tools: Vec<Tool>,
    effort: Option<String>,
    max_out: u32,
    caps: Caps,
    queued: VecDeque<Vec<Part>>,
    steer: Vec<Vec<Part>>,
    turn: u32,
    calling: Option<u32>,
    summing: Option<(u32, usize, String)>,
    summed: bool,
    waiting: Vec<Waiting>,
    writing: String,
    thinking: Option<(String, Instant)>,
    withheld: HashSet<String>,
}

impl Turns {
    pub fn new(
        caps: Caps,
        instructions: String,
        tools: Vec<Tool>,
        effort: Option<String>,
        max_out: u32,
    ) -> Self {
        Self {
            items: Vec::new(),
            instructions,
            tools,
            effort,
            max_out,
            caps,
            queued: VecDeque::new(),
            steer: Vec::new(),
            turn: 0,
            calling: None,
            summing: None,
            summed: false,
            waiting: Vec::new(),
            writing: String::new(),
            thinking: None,
            withheld: HashSet::new(),
        }
    }

    pub fn resume(&mut self, items: Vec<Item>) {
        self.items = items;
    }

    pub fn withhold(&mut self, id: &str) {
        self.withheld.insert(id.to_string());
    }

    pub fn kept(&self) -> Vec<Item> {
        (self.items.iter())
            .map(|item| match item {
                Item::Result { id, error, .. } if self.withheld.contains(id) => Item::Result {
                    id: id.clone(),
                    parts: vec![Part::Text(WITHHELD.into())],
                    error: *error,
                },
                item => item.clone(),
            })
            .collect()
    }

    pub fn busy(&self) -> bool {
        self.calling.is_some() || self.summing.is_some() || !self.waiting.is_empty()
    }

    pub fn queued(&self) -> impl Iterator<Item = &Vec<Part>> {
        self.queued.iter()
    }

    pub fn say(&mut self, parts: Vec<Part>, now: bool) -> Vec<Step> {
        if self.busy() {
            match now && self.caps.steer == Steer::BetweenCalls {
                true => self.steer.push(parts),
                false => self.queued.push_back(parts),
            }
            return Vec::new();
        }
        let queued: Vec<_> = self.queued.drain(..).collect();
        self.items.extend(queued.into_iter().map(Item::User));
        self.items.push(Item::User(parts));
        self.summed = false;
        self.ask()
    }

    pub fn delta(&mut self, turn: u32, delta: Delta, at: Instant) -> Vec<Step> {
        if let Some((summing, cut, summary)) = &mut self.summing
            && *summing == turn
        {
            match delta {
                Delta::Text(text) => summary.push_str(&text),
                Delta::Ended(_) => {
                    let (cut, summary) = (*cut, std::mem::take(summary));
                    self.summing = None;
                    self.summed = true;
                    if !summary.trim().is_empty() {
                        let head = Item::User(vec![Part::Text(format!(
                            "{SUMMARY}\n\n{}",
                            summary.trim()
                        ))]);
                        self.items.splice(..cut, [head]);
                    }
                    return self.ask();
                }
                Delta::Failed(failure) => {
                    self.summing = None;
                    return self.fail(failure);
                }
                _ => {}
            }
            return Vec::new();
        }
        if self.calling != Some(turn) {
            return Vec::new();
        }
        match delta {
            Delta::Thinking(text) => {
                self.thinking
                    .get_or_insert_with(|| (String::new(), at))
                    .0
                    .push_str(&text);
                Vec::new()
            }
            Delta::Signed(signed) => {
                let steps = self.thought(at);
                self.items.push(Item::Thought(signed));
                steps
            }
            Delta::Text(text) => {
                let mut steps = self.thought(at);
                self.writing.push_str(&text);
                if !self.writing.trim().is_empty() {
                    steps.push(Step::Out(Out::Writing(self.writing.trim().to_string())));
                }
                steps
            }
            Delta::Call { id, name, args } => {
                let mut steps = self.thought(at);
                steps.extend(self.said(true));
                self.items.push(Item::Call {
                    id: id.clone(),
                    name: name.clone(),
                    args: args.clone(),
                });
                self.waiting.push(Waiting {
                    id: id.clone(),
                    result: None,
                });
                steps.push(Step::Run { id, name, args });
                steps
            }
            Delta::Usage { .. } => Vec::new(),
            Delta::Ended(_) => {
                let mut steps = self.thought(at);
                steps.extend(self.said(false));
                self.calling = None;
                steps.extend(match self.waiting.is_empty() {
                    true => self.next(),
                    false => self.go_on(),
                });
                steps
            }
            Delta::Failed(failure) => {
                let mut steps = self.thought(at);
                steps.extend(self.said(false));
                self.calling = None;
                steps.extend(self.fail(failure));
                steps
            }
        }
    }

    pub fn result(&mut self, id: &str, parts: Vec<Part>, error: bool) -> Vec<Step> {
        let Some(waiting) = self
            .waiting
            .iter_mut()
            .find(|waiting| waiting.id == id && waiting.result.is_none())
        else {
            return Vec::new();
        };
        waiting.result = Some((parts, error));
        self.go_on()
    }

    pub fn stop(&mut self) -> Vec<Step> {
        if !self.busy() {
            return Vec::new();
        }
        let mut steps: Vec<Step> = [self.calling.take(), self.summing.take().map(|it| it.0)]
            .into_iter()
            .flatten()
            .map(Step::Cancel)
            .collect();
        steps.extend(self.thought(Instant::now()));
        steps.extend(self.said(false));
        self.answer_waiting();
        steps.push(Step::Ended(None));
        steps
    }

    fn go_on(&mut self) -> Vec<Step> {
        if self.calling.is_some() || self.waiting.iter().any(|it| it.result.is_none()) {
            return Vec::new();
        }
        for Waiting { id, result } in self.waiting.drain(..) {
            let (parts, error) = result.unwrap_or_default();
            self.items.push(Item::Result { id, parts, error });
        }
        let steer: Vec<_> = self.steer.drain(..).collect();
        self.items.extend(steer.into_iter().map(Item::User));
        self.ask()
    }

    fn next(&mut self) -> Vec<Step> {
        self.requeue();
        match self.queued.pop_front() {
            Some(parts) => {
                self.items.push(Item::User(parts));
                self.summed = false;
                self.ask()
            }
            None => vec![Step::Ended(None)],
        }
    }

    fn fail(&mut self, failure: Failure) -> Vec<Step> {
        self.answer_waiting();
        vec![Step::Ended(Some(failure))]
    }

    fn answer_waiting(&mut self) {
        for Waiting { id, result } in self.waiting.drain(..) {
            let (parts, error) = result.unwrap_or_else(|| (vec![Part::Text(STOPPED.into())], true));
            self.items.push(Item::Result { id, parts, error });
        }
        self.requeue();
    }

    fn requeue(&mut self) {
        for parts in self.steer.drain(..).rev() {
            self.queued.push_front(parts);
        }
    }

    fn ask(&mut self) -> Vec<Step> {
        self.make_room();
        self.turn += 1;
        if self.estimate() > self.room()
            && !self.summed
            && let Some(cut) = self.cut()
        {
            self.summing = Some((self.turn, cut, String::new()));
            let mut items = self.kept();
            items.truncate(cut);
            items.push(Item::User(vec![Part::Text(SUMMARIZE.into())]));
            let request = Request {
                items,
                effort: None,
                schema: None,
                calls: false,
                ..self.request()
            };
            return vec![Step::Model {
                turn: self.turn,
                request,
            }];
        }
        self.calling = Some(self.turn);
        self.writing.clear();
        vec![
            Step::Out(Out::Writing(String::new())),
            Step::Model {
                turn: self.turn,
                request: self.request(),
            },
        ]
    }

    fn request(&self) -> Request {
        Request {
            instructions: self.instructions.clone(),
            items: self.items.clone(),
            tools: self.tools.clone(),
            effort: self.effort.clone(),
            schema: None,
            thinking: self.caps.thinking != Thinking::None,
            max_out: self.max_out,
            calls: true,
        }
    }

    fn said(&mut self, calling: bool) -> Vec<Step> {
        let text = std::mem::take(&mut self.writing);
        let text = text.trim();
        let mut steps = Vec::new();
        if !text.is_empty() {
            self.items.push(Item::Said(text.to_string()));
            steps.push(Step::Out(Out::Said(text.to_string())));
        }
        if calling {
            steps.push(Step::Out(Out::Calling));
        }
        steps
    }

    fn thought(&mut self, at: Instant) -> Vec<Step> {
        match self.thinking.take() {
            Some((text, since)) if !text.trim().is_empty() => vec![Step::Out(Out::Thought {
                text: text.trim().to_string(),
                took: at.saturating_duration_since(since),
            })],
            _ => Vec::new(),
        }
    }

    fn room(&self) -> usize {
        (self.caps.context as usize * ROOM.0 as usize / ROOM.1 as usize)
            .saturating_sub(self.max_out as usize)
    }

    fn estimate(&self) -> usize {
        let parts = |parts: &[Part]| -> usize {
            parts
                .iter()
                .map(|part| match part {
                    Part::Text(text) => text.len() / 4,
                    Part::Image { .. } => PICTURE,
                })
                .sum()
        };
        let items: usize = self
            .items
            .iter()
            .map(|item| match item {
                Item::User(it) | Item::Result { parts: it, .. } => parts(it),
                Item::Said(text) => text.len() / 4,
                Item::Thought(signed) => (signed.text.len() + signed.signature.len()) / 4,
                Item::Call { name, args, .. } => (name.len() + args.to_string().len()) / 4,
            })
            .sum();
        let tools: usize = self
            .tools
            .iter()
            .map(|tool| {
                (tool.name.len() + tool.description.len() + tool.schema.to_string().len()) / 4
            })
            .sum();
        self.instructions.len() / 4 + items + tools
    }

    fn make_room(&mut self) {
        let fresh = self.items.len()
            - self
                .items
                .iter()
                .rev()
                .take_while(|item| matches!(item, Item::Result { .. } | Item::User(_)))
                .count();
        let steps: Vec<(String, String)> = self
            .items
            .iter()
            .filter_map(|item| match item {
                Item::Call { id, name, .. } => Some((id.clone(), name.clone())),
                _ => None,
            })
            .collect();
        for index in 0..fresh {
            if self.estimate() <= self.room() {
                return;
            }
            let Item::Result { id, parts, .. } = &self.items[index] else {
                continue;
            };
            let Some(step) = steps.iter().position(|(call, _)| call == id) else {
                continue;
            };
            let stub = format!(
                "[{} result from step {} dropped to save room]",
                steps[step].1,
                step + 1
            );
            if matches!(parts.as_slice(), [Part::Text(text)] if *text == stub) {
                continue;
            }
            if let Item::Result { parts, .. } = &mut self.items[index] {
                *parts = vec![Part::Text(stub)];
            }
        }
    }

    fn cut(&self) -> Option<usize> {
        (1..self.items.len()).rev().find(|&index| {
            matches!(self.items[index], Item::User(_))
                && !matches!(self.items[index - 1], Item::Result { .. })
        })
    }
}
