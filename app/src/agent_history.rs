use serde_json::{Value, json};

use crate::agents::request::Sent;

pub const FILE: &str = "Agent sessions";

pub const KEEP: u64 = 30 * 24 * 60 * 60;

pub const STEPS: usize = 200;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Step {
    pub at: u64,
    pub action: String,
    pub site: String,
    pub refused: String,
    pub target: String,
    pub url: String,
    pub sent: Vec<Sent>,
    pub tier: String,
    pub failed: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Past {
    pub id: String,
    pub title: String,
    pub agent: String,
    pub started: u64,
    pub ended: u64,
    pub pages: Vec<(String, String)>,
    pub orders: usize,
    pub messages: usize,
    pub steps: Vec<Step>,
    pub answers: String,
    pub end: Option<crate::agents::kept::End>,
    pub sorted: Option<Sorted>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sorted {
    pub handed: usize,
    pub moved: usize,
    pub folders: usize,
}

impl Past {
    pub fn thread(&self) -> bool {
        self.id.starts_with("task-")
    }

    pub fn sort(assistant: &str, started: u64, ended: u64, sorted: Sorted) -> Past {
        Past {
            id: format!("sort-{started}"),
            title: String::new(),
            agent: assistant.to_string(),
            started,
            ended,
            pages: Vec::new(),
            orders: 0,
            messages: 0,
            steps: Vec::new(),
            answers: String::new(),
            end: None,
            sorted: Some(sorted),
        }
    }

    pub fn about(&self, when: &str) -> String {
        let count = |n: usize, one: &str, many: &str| match n {
            0 => None,
            1 => Some(format!("1 {one}")),
            n => Some(format!("{n} {many}")),
        };
        let parts = [
            Some(self.agent.clone()).filter(|agent| !agent.is_empty()),
            Some(when.to_string()).filter(|when| !when.is_empty()),
            count(self.orders, "order placed", "orders placed"),
            count(self.messages, "message sent", "messages sent"),
            count(self.pages.len(), "page", "pages"),
        ];
        parts.into_iter().flatten().collect::<Vec<_>>().join(" · ")
    }

    pub fn ended(&self, when: &str) -> String {
        let word = self
            .end
            .map(|end| crate::agents::task::Word::from(end).alone(&self.agent));
        match word.filter(|word| !word.is_empty()) {
            Some(word) => format!("{word} {when}"),
            None => when.to_string(),
        }
    }

    pub fn page_about(&self) -> String {
        let about = self.about(&crate::agents::local_time(self.ended));
        match about
            .strip_prefix(&self.agent)
            .filter(|_| !self.agent.is_empty())
        {
            Some(rest) => format!("{} · {}{rest}", self.agent, self.length()),
            None => format!("{} · {about}", self.length()),
        }
    }

    pub fn length(&self) -> String {
        let minutes = self.ended.saturating_sub(self.started) / 60;
        match (minutes / 60, minutes % 60) {
            (0, 0) => "Under a minute".to_string(),
            (0, minutes) => format!("{minutes} min"),
            (hours, 0) => format!("{hours} h"),
            (hours, minutes) => format!("{hours} h {minutes} min"),
        }
    }

    pub fn sites(&self) -> Vec<String> {
        let pages = self.pages.iter().map(|(_, url)| crate::agents::site(url));
        let mut sites: Vec<String> = Vec::new();
        for site in (self.steps.iter().map(|step| step.site.clone())).chain(pages) {
            if !site.is_empty() && !sites.contains(&site) {
                sites.push(site);
            }
        }
        sites
    }

    pub(crate) fn to_json(&self) -> Value {
        if let Some(sorted) = self.sorted {
            return json!({
                "id": self.id, "agent": self.agent, "started": self.started, "ended": self.ended,
                "sorted": {
                    "handed": sorted.handed, "moved": sorted.moved, "folders": sorted.folders,
                },
            });
        }
        let pages: Vec<Value> = (self.pages.iter())
            .map(|(title, url)| json!({ "title": title, "url": url }))
            .collect();
        let steps: Vec<Value> = (self.steps.iter())
            .map(|step| {
                let mut kept = json!({
                    "at": step.at, "action": step.action, "site": step.site,
                    "refused": step.refused,
                });
                if !step.url.is_empty() {
                    let sent: Vec<Value> = (step.sent.iter())
                        .map(|line| json!([line.depth, line.name, line.value]))
                        .collect();
                    kept["target"] = json!(step.target);
                    kept["url"] = json!(step.url);
                    kept["sent"] = json!(sent);
                }
                if step.action == crate::agents::tools::SEARCHED {
                    kept["target"] = json!(step.target);
                }
                if !step.tier.is_empty() {
                    kept["tier"] = json!(step.tier);
                }
                if let Some(failed) = &step.failed {
                    kept["failed"] = json!(failed);
                }
                kept
            })
            .collect();
        let mut kept = json!({
            "id": self.id, "title": self.title, "agent": self.agent,
            "started": self.started, "ended": self.ended, "pages": pages,
            "orders": self.orders, "messages": self.messages, "steps": steps,
            "answers": self.answers,
        });
        if let Some(end) = self.end {
            kept["end"] = json!(end.id());
        }
        kept
    }

    fn from_json(value: &Value) -> Option<Past> {
        let text = |key: &str| value.get(key).and_then(Value::as_str).map(str::to_string);
        let number = |key: &str| value.get(key).and_then(Value::as_u64);
        if let Some(sorted) = value.get("sorted") {
            let count = |key: &str| Some(sorted.get(key)?.as_u64()? as usize);
            let sorted = Sorted {
                handed: count("handed")?,
                moved: count("moved")?,
                folders: count("folders")?,
            };
            let past = Past::sort(
                &text("agent")?,
                number("started")?,
                number("ended")?,
                sorted,
            );
            return Some(Past {
                id: text("id")?,
                ..past
            });
        }
        let pages = (value.get("pages")?.as_array()?.iter())
            .filter_map(|page| {
                let field = |key: &str| page.get(key).and_then(Value::as_str).map(str::to_string);
                Some((field("title")?, field("url")?))
            })
            .collect();
        let steps = (value
            .get("steps")
            .and_then(Value::as_array)
            .into_iter()
            .flatten())
        .filter_map(|step| {
            let field = |key: &str| step.get(key).and_then(Value::as_str).map(str::to_string);
            let sent = (step
                .get("sent")
                .and_then(Value::as_array)
                .into_iter()
                .flatten())
            .filter_map(|line| {
                let line = line.as_array()?;
                Some(Sent {
                    depth: u8::try_from(line.first()?.as_u64()?).ok()?,
                    name: line.get(1)?.as_str()?.to_string(),
                    value: line.get(2)?.as_str()?.to_string(),
                })
            })
            .collect();
            Some(Step {
                at: step.get("at")?.as_u64()?,
                action: field("action")?,
                site: field("site").unwrap_or_default(),
                refused: field("refused").unwrap_or_default(),
                target: field("target").unwrap_or_default(),
                url: field("url").unwrap_or_default(),
                sent,
                tier: field("tier").unwrap_or_default(),
                failed: field("failed"),
            })
        })
        .collect();
        Some(Past {
            id: text("id")?,
            title: text("title")?,
            agent: text("agent")?,
            started: number("started")?,
            ended: number("ended")?,
            pages,
            orders: number("orders")? as usize,
            messages: number("messages")? as usize,
            steps,
            answers: text("answers").unwrap_or_default(),
            end: text("end").and_then(|end| {
                (crate::agents::kept::End::ALL.into_iter()).find(|each| each.id() == end)
            }),
            sorted: None,
        })
    }
}

pub fn read(text: &str) -> Vec<Past> {
    (text.lines())
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter_map(|value| Past::from_json(&value))
        .collect()
}

pub fn write(entries: &[Past]) -> String {
    entries
        .iter()
        .map(|past| format!("{}\n", past.to_json()))
        .collect()
}

pub fn living(entries: Vec<Past>, now: u64) -> Vec<Past> {
    (entries.into_iter())
        .filter(|past| past.ended.saturating_add(KEEP) > now)
        .collect()
}

pub fn kept(entries: Vec<Past>, past: Past, now: u64) -> Vec<Past> {
    let rest: Vec<Past> = entries
        .into_iter()
        .filter(|each| each.id != past.id)
        .collect();
    living(std::iter::once(past).chain(rest).collect(), now)
}

pub fn outside(entries: Vec<Past>, begin: u64, end: u64) -> Vec<Past> {
    (entries.into_iter())
        .filter(|past| begin >= end || past.ended < begin || past.started > end)
        .collect()
}

pub fn restored(mut entries: Vec<Past>, past: Past) -> Vec<Past> {
    if entries.iter().any(|each| each.id == past.id) {
        return entries;
    }
    let at = (entries.iter())
        .position(|each| each.ended < past.ended)
        .unwrap_or(entries.len());
    entries.insert(at, past);
    entries
}

pub fn deleted(entries: Vec<Past>, id: &str) -> Vec<Past> {
    entries.into_iter().filter(|each| each.id != id).collect()
}

#[cfg(test)]
mod tests;
