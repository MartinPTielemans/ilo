use serde_json::{Value, json};

use crate::agents::model::{Item, Part, Signed};

pub const MOST: u64 = 32 << 20;

pub fn write(items: &[Item]) -> String {
    let mut file = String::new();
    for item in items {
        let line = match item {
            Item::User(parts) => json!({ "user": parts_json(parts) }),
            Item::Said(text) => json!({ "said": text }),
            Item::Thought(signed) => json!({ "thought": {
                "maker": signed.maker,
                "text": signed.text,
                "signature": signed.signature,
            }}),
            Item::Call { id, name, args } => {
                json!({ "call": { "id": id, "name": name, "args": args } })
            }
            Item::Result { id, parts, error } => {
                json!({ "result": { "id": id, "parts": parts_json(parts), "error": error } })
            }
        };
        file.push_str(&line.to_string());
        file.push('\n');
    }
    file
}

pub fn read(file: &str) -> Option<Vec<Item>> {
    (file.lines().filter(|line| !line.trim().is_empty()))
        .map(|line| item(&serde_json::from_str(line).ok()?))
        .collect()
}

fn item(line: &Value) -> Option<Item> {
    let text = |value: &Value, key: &str| value.get(key)?.as_str().map(String::from);
    if let Some(parts) = line.get("user") {
        return Some(Item::User(parts_of(parts)?));
    }
    if let Some(said) = line.get("said") {
        return Some(Item::Said(said.as_str()?.to_string()));
    }
    if let Some(thought) = line.get("thought") {
        return Some(Item::Thought(Signed {
            maker: text(thought, "maker")?,
            text: text(thought, "text")?,
            signature: text(thought, "signature")?,
        }));
    }
    if let Some(call) = line.get("call") {
        return Some(Item::Call {
            id: text(call, "id")?,
            name: text(call, "name")?,
            args: call.get("args")?.clone(),
        });
    }
    let result = line.get("result")?;
    Some(Item::Result {
        id: text(result, "id")?,
        parts: parts_of(result.get("parts")?)?,
        error: result.get("error")?.as_bool()?,
    })
}

fn parts_json(parts: &[Part]) -> Value {
    (parts.iter())
        .map(|part| match part {
            Part::Text(text) => json!({ "text": text }),
            Part::Image { media, base64 } => json!({ "image": media, "base64": base64 }),
        })
        .collect()
}

fn parts_of(parts: &Value) -> Option<Vec<Part>> {
    (parts.as_array()?.iter())
        .map(|part| match (part.get("text"), part.get("image")) {
            (Some(text), _) => Some(Part::Text(text.as_str()?.to_string())),
            (_, Some(media)) => Some(Part::Image {
                media: media.as_str()?.to_string(),
                base64: part.get("base64")?.as_str()?.to_string(),
            }),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_conversation_reads_back_as_written() {
        let items = vec![
            Item::User(vec![Part::Text("Find a flight".into())]),
            Item::Thought(Signed {
                maker: "maker".into(),
                text: "thinking".into(),
                signature: "sig".into(),
            }),
            Item::Call {
                id: "call-1".into(),
                name: "read_page".into(),
                args: json!({ "tab": 3 }),
            },
            Item::Result {
                id: "call-1".into(),
                parts: vec![
                    Part::Text("Flights".into()),
                    Part::Image {
                        media: "image/jpeg".into(),
                        base64: "AAAA".into(),
                    },
                ],
                error: false,
            },
            Item::Said("Here".into()),
        ];
        assert_eq!(read(&write(&items)), Some(items));
    }

    #[test]
    fn a_line_the_app_didnt_write_reads_as_none() {
        let file = write(&[Item::Said("Here".into())]);
        assert_eq!(read(&format!("{file}{{\"said\": 3}}\n")), None);
        assert_eq!(read("not json\n"), None);
    }
}
