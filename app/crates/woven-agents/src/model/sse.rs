#[derive(Default)]
pub struct Sse {
    event: Option<String>,
    data: Option<String>,
}

impl Sse {
    pub fn line(&mut self, line: &str) -> Option<(Option<String>, String)> {
        let line = line.trim_end_matches(['\r', '\n']);
        if line.is_empty() {
            return self.finish();
        }
        if line.starts_with(':') {
            return None;
        }
        let (field, value) = line.split_once(':').unwrap_or((line, ""));
        let value = value.strip_prefix(' ').unwrap_or(value);
        match field {
            "event" => self.event = Some(value.to_string()),
            "data" => match &mut self.data {
                Some(data) => {
                    data.push('\n');
                    data.push_str(value);
                }
                None => self.data = Some(value.to_string()),
            },
            _ => {}
        }
        None
    }

    pub fn finish(&mut self) -> Option<(Option<String>, String)> {
        let event = self.event.take();
        self.data.take().map(|data| (event, data))
    }
}
