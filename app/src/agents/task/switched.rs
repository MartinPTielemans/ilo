use super::super::kept::log::Record;
use super::super::model::{Item, Part};
use super::{Agents, Road, Task, Who, first_message, with_added};

const TEMPLATE_MOST: usize = 200_000;

impl Agents {
    pub(super) fn take_switch(&mut self, agent: &str) {
        let items = match self.task(agent) {
            Some(task) => carried(task, self.kept_log(task).unwrap_or_default()),
            None => return,
        };
        let Some(task) = self.task_mut(agent) else {
            return;
        };
        let Some(from) = task.switched.take() else {
            return;
        };
        if let (Road::Program(_), Some(Road::Loop { .. })) = (&from, &task.road) {
            task.transcript = Some(items);
        }
    }

    pub(super) fn first_again(&self, task: &Task, text: &str, last: Option<&str>) -> String {
        let program = matches!(task.road, Some(Road::Program(_)));
        let log = self.kept_log(task).unwrap_or_default();
        match &task.transcript {
            Some(items) if program => template(items, text),
            _ if program && !log.is_empty() => {
                let mut items = carried(task, log);
                if matches!(items.last(), Some(Item::User(_))) {
                    items.pop();
                }
                template(&items, text)
            }
            _ => super::conversation_to(task, last),
        }
    }
}

fn carried(task: &Task, log: &[Record]) -> Vec<Item> {
    let user = |text: &str| Item::User(vec![Part::Text(text.to_string())]);
    let mut items: Vec<Item> = (log.iter())
        .filter_map(|record| match record {
            Record::You(text) => Some(user(text)),
            Record::Said(text) | Record::Aside(text) | Record::Answer { text, .. } => {
                Some(Item::Said(text.clone()))
            }
            _ => None,
        })
        .collect();
    if !task.from_before() {
        let asked = first_message(&task.asked, task.page.as_ref());
        items.push(user(&with_added(asked, &task.added)));
    }
    for message in &task.messages {
        items.push(match message.who {
            Who::User => user(&message.given()),
            _ => Item::Said(message.text.to_string()),
        });
    }
    items
}

pub(super) fn template(items: &[Item], text: &str) -> String {
    let lines: Vec<String> = items.iter().filter_map(line).collect();
    let mut kept = 0;
    let mut size = text.len();
    for line in lines.iter().rev() {
        if size + line.len() + 2 > TEMPLATE_MOST {
            break;
        }
        size += line.len() + 2;
        kept += 1;
    }
    let left = lines.len() - kept;
    let mut first = String::from(
        "You're taking over this thread from another assistant. Here it is so far, oldest \
         first: what I said, what was said back, and each step taken in the browser with what \
         came of it. Go on from it.",
    );
    if left > 0 {
        first.push_str(&format!(
            "\n\n({left} earlier {} left out to fit.)",
            if left == 1 { "entry is" } else { "entries are" }
        ));
    }
    for line in &lines[left..] {
        first.push_str("\n\n");
        first.push_str(line);
    }
    first.push_str(&format!("\n\nMe: {text}"));
    first
}

fn line(item: &Item) -> Option<String> {
    let parts = |parts: &[Part]| -> String {
        let said: Vec<&str> = (parts.iter())
            .map(|part| match part {
                Part::Text(text) => text.as_str(),
                Part::Image { .. } => "[a picture]",
            })
            .collect();
        said.join("\n")
    };
    Some(match item {
        Item::User(said) => format!("Me: {}", parts(said)),
        Item::Said(text) => format!("You: {text}"),
        Item::Thought(_) => return None,
        Item::Call { id, name, args } => format!("You called {name} ({id}): {args}"),
        Item::Result {
            id,
            parts: said,
            error,
        } => match error {
            true => format!("It failed ({id}): {}", parts(said)),
            false => format!("It gave ({id}): {}", parts(said)),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(text: &str) -> Item {
        Item::Said(text.into())
    }

    #[test]
    fn the_template_keeps_the_newest_whole_entries_that_fit_and_counts_the_rest() {
        let long = "x".repeat(TEMPLATE_MOST / 2);
        let items = [said(&long), said(&long), said("The flight is at nine.")];
        let first = template(&items, "Is it on time?");
        assert!(first.len() <= TEMPLATE_MOST + 1000, "{}", first.len());
        assert!(first.contains("(1 earlier entry is left out to fit.)"));
        assert_eq!(first.matches(&long).count(), 1, "whole entries only");
        assert!(first.ends_with("You: The flight is at nine.\n\nMe: Is it on time?"));
        let all = template(&[said("Hi")], "Go");
        assert!(!all.contains("left out"), "{all}");
    }
}
