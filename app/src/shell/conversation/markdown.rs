use std::borrow::Cow;
use std::ops::Range;

use gpui::SharedString;
use pulldown_cmark::{Event, LinkType, Options, Parser, Tag, TagEnd};

#[derive(Debug, PartialEq)]
pub(super) enum Block {
    Paragraph(Inline),
    Heading {
        level: usize,
        text: Inline,
    },
    Item {
        depth: usize,
        marker: SharedString,
        text: Inline,
    },
    Code(Inline),
    Table {
        head: Vec<Inline>,
        rows: Vec<Vec<Inline>>,
    },
}

impl Block {
    pub(super) fn texts(&self) -> Vec<&Inline> {
        match self {
            Block::Paragraph(text)
            | Block::Heading { text, .. }
            | Block::Item { text, .. }
            | Block::Code(text) => vec![text],
            Block::Table { head, rows } => head.iter().chain(rows.iter().flatten()).collect(),
        }
    }

    pub(super) fn map(self, mut made: impl FnMut(Inline) -> Inline) -> Block {
        match self {
            Block::Paragraph(text) => Block::Paragraph(made(text)),
            Block::Heading { level, text } => Block::Heading {
                level,
                text: made(text),
            },
            Block::Item {
                depth,
                marker,
                text,
            } => Block::Item {
                depth,
                marker,
                text: made(text),
            },
            Block::Code(text) => Block::Code(made(text)),
            Block::Table { head, rows } => Block::Table {
                head: head.into_iter().map(&mut made).collect(),
                rows: (rows.into_iter())
                    .map(|row| row.into_iter().map(&mut made).collect())
                    .collect(),
            },
        }
    }
}

#[derive(Debug, Default, PartialEq)]
pub(super) struct Inline {
    pub text: String,
    pub styled: Vec<(Range<usize>, Style)>,
    pub links: Vec<(Range<usize>, SharedString)>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Style {
    pub bold: bool,
    pub italic: bool,
    pub code: bool,
    pub link: bool,
}

const DEPTH: usize = 3;

pub(super) fn blocks(source: &str) -> Vec<Block> {
    read(&apart(source))
}

pub(super) fn writing(source: &str) -> Vec<Block> {
    read(&settled(&apart(source)))
}

fn read(source: &str) -> Vec<Block> {
    let mut reading = Reading::default();
    for event in Parser::new_ext(source, Options::ENABLE_TABLES) {
        reading.event(event);
    }
    reading.end_block();
    reading.blocks
}

#[derive(Clone, Debug)]
enum Kind {
    Paragraph,
    Heading(usize),
    Item(usize, SharedString),
    Code,
    Cell,
}

#[derive(Default)]
struct Reading {
    blocks: Vec<Block>,
    kind: Option<Kind>,
    text: Inline,
    words: String,
    bold: usize,
    italic: usize,
    link: Option<(usize, Option<SharedString>)>,
    lists: Vec<Option<u64>>,
    items: Vec<usize>,
    table: Option<(Vec<Inline>, Vec<Vec<Inline>>)>,
    in_head: bool,
}

impl Reading {
    fn style(&self) -> Style {
        Style {
            bold: self.bold > 0,
            italic: self.italic > 0,
            code: false,
            link: self.link.as_ref().is_some_and(|(_, url)| url.is_some()),
        }
    }

    fn event(&mut self, event: Event) {
        match event {
            Event::Text(text) if matches!(self.kind, Some(Kind::Code)) => {
                self.text.push(&text, Style::default())
            }
            Event::Text(text) | Event::InlineHtml(text) | Event::Html(text) => {
                self.begin();
                self.words.push_str(&text);
            }
            Event::SoftBreak | Event::HardBreak => self.words.push('\n'),
            Event::Code(code) => {
                self.begin();
                self.flush();
                let style = Style {
                    code: true,
                    ..self.style()
                };
                self.text.push(&code, style);
            }
            Event::Start(tag) => {
                self.flush();
                self.start(tag);
            }
            Event::End(tag) => {
                self.flush();
                self.end(tag);
            }
            Event::Rule => self.end_block(),
            _ => {}
        }
    }

    fn start(&mut self, tag: Tag) {
        match tag {
            Tag::Paragraph | Tag::HtmlBlock => match &self.kind {
                Some(Kind::Item(..)) if !self.text.text.is_empty() => self.words.push('\n'),
                Some(_) => {}
                None => self.begin(),
            },
            Tag::Heading { level, .. } => {
                self.end_block();
                self.kind = Some(Kind::Heading(level as usize));
            }
            Tag::CodeBlock(_) => {
                self.end_block();
                self.kind = Some(Kind::Code);
            }
            Tag::List(start) => {
                self.end_block();
                self.lists.push(start);
            }
            Tag::Item => {
                self.end_block();
                let depth = self.lists.len().saturating_sub(1).min(DEPTH);
                let marker = match self.lists.last_mut() {
                    Some(Some(number)) => {
                        *number += 1;
                        format!("{}.", *number - 1).into()
                    }
                    _ => "•".into(),
                };
                self.items.push(depth);
                self.kind = Some(Kind::Item(depth, marker));
            }
            Tag::Table(_) => {
                self.end_block();
                self.table = Some((Vec::new(), Vec::new()));
            }
            Tag::TableHead => self.in_head = true,
            Tag::TableRow => {
                if let Some((_, rows)) = self.table.as_mut() {
                    rows.push(Vec::new());
                }
            }
            Tag::TableCell => self.kind = Some(Kind::Cell),
            Tag::Emphasis => self.italic += 1,
            Tag::Strong => self.bold += 1,
            Tag::Link {
                link_type,
                dest_url,
                ..
            } => {
                self.begin();
                let url = match link_type {
                    LinkType::Email => Some(format!("mailto:{dest_url}")),
                    _ => ["https://", "http://", "mailto:"]
                        .iter()
                        .any(|scheme| dest_url.starts_with(scheme))
                        .then(|| dest_url.to_string()),
                };
                self.link = Some((self.text.text.len(), url.map(Into::into)));
            }
            Tag::Image { .. } => self.begin(),
            _ => {}
        }
    }

    fn end(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Paragraph | TagEnd::HtmlBlock => {
                if matches!(self.kind, Some(Kind::Paragraph)) {
                    self.end_block();
                }
            }
            TagEnd::Heading(_) | TagEnd::CodeBlock => self.end_block(),
            TagEnd::List(_) => {
                self.end_block();
                self.lists.pop();
            }
            TagEnd::Item => {
                self.end_block();
                self.items.pop();
            }
            TagEnd::TableHead => self.in_head = false,
            TagEnd::TableCell => {
                let cell = std::mem::take(&mut self.text);
                self.kind = None;
                if let Some((head, rows)) = self.table.as_mut() {
                    match (self.in_head, rows.last_mut()) {
                        (true, _) | (false, None) => head.push(cell),
                        (false, Some(row)) => row.push(cell),
                    }
                }
            }
            TagEnd::Table => {
                if let Some((head, mut rows)) = self.table.take() {
                    for row in &mut rows {
                        row.resize_with(head.len(), Inline::default);
                        row.truncate(head.len());
                    }
                    self.blocks.push(Block::Table { head, rows });
                }
            }
            TagEnd::Emphasis => self.italic = self.italic.saturating_sub(1),
            TagEnd::Strong => self.bold = self.bold.saturating_sub(1),
            TagEnd::Link => {
                if let Some((start, Some(url))) = self.link.take() {
                    let end = self.text.text.len();
                    if end > start {
                        self.text.links.push((start..end, url));
                    }
                }
            }
            _ => {}
        }
    }

    fn begin(&mut self) {
        if self.kind.is_none() {
            self.kind = Some(match self.items.last() {
                Some(&depth) => Kind::Item(depth, "".into()),
                None => Kind::Paragraph,
            });
        }
    }

    fn flush(&mut self) {
        if self.words.is_empty() {
            return;
        }
        let words = std::mem::take(&mut self.words);
        let style = self.style();
        if self.link.is_some() {
            self.text.push(&words, style);
            return;
        }
        let (mut plain, mut at) = (0, 0);
        while at < words.len() {
            let before = match words[..at].chars().next_back() {
                Some(char) => Some(char),
                None => self.text.text.chars().next_back(),
            };
            let Some((url, length)) = bare_link(&words[at..], before) else {
                at += words[at..].chars().next().map_or(1, char::len_utf8);
                continue;
            };
            self.text.push(&words[plain..at], style);
            let start = self.text.text.len();
            self.text.push(
                url,
                Style {
                    link: true,
                    ..style
                },
            );
            self.text
                .links
                .push((start..self.text.text.len(), url.to_string().into()));
            at += length;
            plain = at;
        }
        self.text.push(&words[plain..], style);
    }

    fn end_block(&mut self) {
        self.flush();
        let Some(kind) = self.kind.take() else { return };
        let mut text = std::mem::take(&mut self.text);
        let kept = text.text.trim_end_matches('\n').len();
        text.text.truncate(kept);
        for range in (text.styled.iter_mut().map(|(range, _)| range))
            .chain(text.links.iter_mut().map(|(range, _)| range))
        {
            range.end = range.end.min(kept);
        }
        let block = match kind {
            Kind::Paragraph => Block::Paragraph(text),
            Kind::Heading(level) => Block::Heading { level, text },
            Kind::Item(depth, marker) => {
                if text.text.is_empty() && marker.is_empty() {
                    return;
                }
                Block::Item {
                    depth,
                    marker,
                    text,
                }
            }
            Kind::Code => Block::Code(text),
            Kind::Cell => return,
        };
        self.blocks.push(block);
    }
}

impl Inline {
    fn push(&mut self, text: &str, style: Style) {
        if text.is_empty() {
            return;
        }
        let start = self.text.len();
        self.text.push_str(text);
        let end = self.text.len();
        if style == Style::default() {
            return;
        }
        match self.styled.last_mut() {
            Some((range, last)) if *last == style && range.end == start => range.end = end,
            _ => self.styled.push((start..end, style)),
        }
    }
}

fn apart(source: &str) -> Cow<'_, str> {
    let mut out = String::with_capacity(source.len() + 16);
    let (mut fence, mut listed, mut blank, mut changed) = (None::<char>, false, true, false);
    for line in source.split_inclusive('\n') {
        let text = line.trim_start();
        let indent = line.len() - text.len();
        if let Some(mark) = fence {
            if text.starts_with(&String::from(mark).repeat(3)) {
                fence = None;
            }
            out.push_str(line);
            continue;
        }
        if text.starts_with("```") || text.starts_with("~~~") {
            fence = text.chars().next();
        }
        let empty = text.trim().is_empty();
        if !empty && starts_item(text) {
            listed = true;
        } else if !empty && indent == 0 {
            if listed && !blank {
                out.push('\n');
                changed = true;
            }
            listed = false;
        }
        blank = empty;
        match text.strip_prefix("• ") {
            Some(rest) => {
                out.push_str(&line[..indent]);
                out.push_str("- ");
                out.push_str(rest);
                changed = true;
            }
            None => out.push_str(line),
        }
    }
    match changed {
        true => Cow::Owned(out),
        false => Cow::Borrowed(source),
    }
}

fn starts_item(line: &str) -> bool {
    if ["- ", "* ", "+ ", "• "]
        .iter()
        .any(|bullet| line.starts_with(bullet))
    {
        return true;
    }
    let Some(digits) = line.find(|char: char| !char.is_ascii_digit()) else {
        return false;
    };
    let rest = &line[digits..];
    (1..=9).contains(&digits) && (rest.starts_with(". ") || rest.starts_with(") "))
}

fn settled(source: &str) -> Cow<'_, str> {
    let mut source = Cow::Borrowed(source);
    let last = source.rsplit('\n').next().unwrap_or_default();
    if !last.is_empty()
        && last
            .chars()
            .all(|char| char.is_ascii_digit() || "-*+=#`~|.) :".contains(char))
    {
        let kept = source.len() - last.len();
        source = Cow::Owned(source[..kept].to_string());
    }
    let lines: Vec<&str> = source.lines().collect();
    let fences = (lines.iter())
        .filter(|line| {
            let line = line.trim_start();
            line.starts_with("```") || line.starts_with("~~~")
        })
        .count();
    let piped = (lines.iter().rev())
        .take_while(|line| line.trim_start().starts_with('|'))
        .count();
    if fences % 2 == 1 || piped == 0 {
        return source;
    }
    let first = lines.len() - piped;
    let head = lines[first];
    let columns = cells(head);
    let rule = format!("|{}", "---|".repeat(columns));
    let ruled = lines.get(first + 1).filter(|line| {
        let line = line.trim();
        line.chars().all(|char| "|-: ".contains(char)) && cells(line) == columns && {
            line.trim_matches('|')
                .split('|')
                .all(|cell| cell.contains('-'))
        }
    });
    if ruled.is_some() {
        return source;
    }
    let mut out: Vec<&str> = lines[..=first].to_vec();
    out.push(&rule);
    let rest = match lines.get(first + 1) {
        Some(line) if line.trim().chars().all(|char| "|-: ".contains(char)) => first + 2,
        _ => first + 1,
    };
    out.extend(&lines[rest..]);
    Cow::Owned(out.join("\n"))
}

fn cells(line: &str) -> usize {
    let line = line.trim();
    let line = line.strip_prefix('|').unwrap_or(line);
    let line = line.strip_suffix('|').unwrap_or(line);
    line.split('|').count()
}

fn bare_link(rest: &str, before: Option<char>) -> Option<(&str, usize)> {
    if !rest.starts_with("https://") && !rest.starts_with("http://") {
        return None;
    }
    if before.is_some_and(|char| char.is_alphanumeric() || char == '/') {
        return None;
    }
    let end = rest
        .find(|char: char| char.is_whitespace() || matches!(char, '<' | '>' | '"'))
        .unwrap_or(rest.len());
    let mut url = rest[..end].trim_end_matches(['.', ',', ';', ':', '!', '?', '\'', '*', '_']);
    while url.ends_with(')') && url.matches('(').count() < url.matches(')').count() {
        url = &url[..url.len() - 1];
    }
    Some((url, url.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn styled(inline: &Inline) -> Vec<(&str, Style)> {
        (inline.styled.iter())
            .map(|(range, style)| (&inline.text[range.clone()], *style))
            .collect()
    }

    fn inline(source: &str) -> Inline {
        match blocks(source).remove(0) {
            Block::Paragraph(text) => text,
            other => panic!("not a paragraph: {other:?}"),
        }
    }

    const BOLD: Style = Style {
        bold: true,
        italic: false,
        code: false,
        link: false,
    };
    const ITALIC: Style = Style {
        bold: false,
        italic: true,
        code: false,
        link: false,
    };
    const CODE: Style = Style {
        bold: false,
        italic: false,
        code: true,
        link: false,
    };
    const LINK: Style = Style {
        bold: false,
        italic: false,
        code: false,
        link: true,
    };

    fn shape(blocks: &[Block]) -> Vec<(String, String)> {
        (blocks.iter())
            .map(|block| match block {
                Block::Paragraph(text) => ("p".into(), text.text.clone()),
                Block::Heading { level, text } => (format!("h{level}"), text.text.clone()),
                Block::Item {
                    depth,
                    marker,
                    text,
                } => (format!("{depth}{marker}"), text.text.clone()),
                Block::Code(text) => ("code".into(), text.text.clone()),
                Block::Table { head, rows } => {
                    let row = |cells: &[Inline]| {
                        (cells.iter().map(|cell| cell.text.as_str()))
                            .collect::<Vec<_>>()
                            .join("|")
                    };
                    let mut all = vec![row(head)];
                    all.extend(rows.iter().map(|cells| row(cells)));
                    ("table".into(), all.join("/"))
                }
            })
            .collect()
    }

    fn pairs(expected: &[(&str, &str)]) -> Vec<(String, String)> {
        (expected.iter())
            .map(|(kind, text)| (kind.to_string(), text.to_string()))
            .collect()
    }

    #[test]
    fn an_answer_shows_its_paragraphs_and_lists() {
        let answer = "Both are open **Saturday**.\n\n- **Gulbenkian**: 10:00–18:00\n- *MAAT*: 11:00–19:00,\n  closed Tuesdays\n\n1. Book online\n2. Go early\nWhich would you rather visit?";
        let blocks = blocks(answer);
        assert_eq!(
            shape(&blocks),
            pairs(&[
                ("p", "Both are open Saturday."),
                ("0•", "Gulbenkian: 10:00–18:00"),
                ("0•", "MAAT: 11:00–19:00,\nclosed Tuesdays"),
                ("01.", "Book online"),
                ("02.", "Go early"),
                ("p", "Which would you rather visit?"),
            ])
        );
        let Block::Item { text, .. } = &blocks[1] else {
            panic!()
        };
        assert_eq!(styled(text), [("Gulbenkian", BOLD)]);
        let Block::Item { text, .. } = &blocks[2] else {
            panic!()
        };
        assert_eq!(styled(text), [("MAAT", ITALIC)]);
    }

    #[test]
    fn a_recipe_reads_as_headings_lists_a_table_and_code() {
        let reply = "## Pancakes\n\nIngredients:\n- 200 g flour\n- 2 eggs\n  - at room temperature\n    - or one more\n- 300 ml milk\n\n3. Whisk\n4. Fry\n\n| Pancakes | Flour | Milk |\n|---|:-:|---:|\n| 8 | 200 g | 300 ml |\n| 16 | 400 g |\n\n```\nflour = 200 * **people**\n```\n\n# Done";
        assert_eq!(
            shape(&blocks(reply)),
            pairs(&[
                ("h2", "Pancakes"),
                ("p", "Ingredients:"),
                ("0•", "200 g flour"),
                ("0•", "2 eggs"),
                ("1•", "at room temperature"),
                ("2•", "or one more"),
                ("0•", "300 ml milk"),
                ("03.", "Whisk"),
                ("04.", "Fry"),
                ("table", "Pancakes|Flour|Milk/8|200 g|300 ml/16|400 g|"),
                ("code", "flour = 200 * **people**"),
                ("h1", "Done"),
            ])
        );
    }

    #[test]
    fn a_list_across_two_messages_is_one_list() {
        let reply = "1. Flour\n2. Eggs\n\n3. Milk";
        assert_eq!(
            shape(&blocks(reply)),
            pairs(&[("01.", "Flour"), ("02.", "Eggs"), ("03.", "Milk")])
        );
    }

    #[test]
    fn raw_html_shows_as_written() {
        let blocks =
            blocks("<script>alert(1)</script>\n\nSee <b>this</b> and <img src=x onerror=y>.");
        assert_eq!(
            shape(&blocks),
            pairs(&[
                ("p", "<script>alert(1)</script>"),
                ("p", "See <b>this</b> and <img src=x onerror=y>."),
            ])
        );
        assert!(
            blocks
                .iter()
                .all(|block| block.texts()[0].styled.is_empty())
        );
    }

    #[test]
    fn a_nested_list_and_a_heading() {
        let blocks = blocks("## Opening hours ##\n- Lisbon\n  - Gulbenkian\n---\nThat's all.");
        assert_eq!(
            shape(&blocks),
            pairs(&[
                ("h2", "Opening hours"),
                ("0•", "Lisbon"),
                ("1•", "Gulbenkian"),
                ("p", "That's all."),
            ])
        );
    }

    #[test]
    fn bold_italic_and_code_mark_their_text() {
        let text = inline("Use **SPRING10** at *checkout*, or `GIFT-5` — ***both*** if you can.");
        assert_eq!(
            text.text,
            "Use SPRING10 at checkout, or GIFT-5 — both if you can."
        );
        let both = Style {
            bold: true,
            italic: true,
            ..Style::default()
        };
        assert_eq!(
            styled(&text),
            [
                ("SPRING10", BOLD),
                ("checkout", ITALIC),
                ("GIFT-5", CODE),
                ("both", both)
            ]
        );
        let text = inline("Run `a_*b*_c` then __go__.");
        assert_eq!(
            (text.text.as_str(), styled(&text)),
            (
                "Run a_*b*_c then go.",
                vec![("a_*b*_c", CODE), ("go", BOLD)]
            )
        );
    }

    #[test]
    fn what_isnt_a_mark_shows_as_written() {
        for written in [
            "snake_case_name",
            "2 * 3 * 4",
            "a **bold start",
            "price*",
            "it's _open",
        ] {
            let text = inline(written);
            assert_eq!(
                (text.text.as_str(), text.styled.len()),
                (written, 0),
                "{written}"
            );
        }
        assert_eq!(inline(r"\*not italic\*").text, "*not italic*");
    }

    #[test]
    fn links_show_their_label_and_open_their_address() {
        let text = inline(
            "Tickets on [the **museum's** site](https://gulbenkian.pt/tickets \"Tickets\"), or https://maat.pt/en/visit. See [notes](file:///etc/hosts).",
        );
        assert_eq!(
            text.text,
            "Tickets on the museum's site, or https://maat.pt/en/visit. See notes."
        );
        let links: Vec<(&str, &str)> = text
            .links
            .iter()
            .map(|(range, url)| (&text.text[range.clone()], url.as_ref()))
            .collect();
        assert_eq!(
            links,
            [
                ("the museum's site", "https://gulbenkian.pt/tickets"),
                ("https://maat.pt/en/visit", "https://maat.pt/en/visit")
            ]
        );
        let bold_link = Style {
            bold: true,
            link: true,
            ..Style::default()
        };
        assert_eq!(
            styled(&text),
            [
                ("the ", LINK),
                ("museum's", bold_link),
                (" site", LINK),
                ("https://maat.pt/en/visit", LINK)
            ]
        );
        let text =
            inline("(see https://en.wikipedia.org/wiki/Arc_(web_browser)) and <https://maat.pt>");
        let urls: Vec<&str> = text.links.iter().map(|(_, url)| url.as_ref()).collect();
        assert_eq!(
            urls,
            [
                "https://en.wikipedia.org/wiki/Arc_(web_browser)",
                "https://maat.pt"
            ]
        );
        assert_eq!(
            text.text,
            "(see https://en.wikipedia.org/wiki/Arc_(web_browser)) and https://maat.pt"
        );
    }

    #[test]
    fn a_tables_cells_keep_their_marks_and_links() {
        let blocks =
            blocks("| Museum | Hours |\n|---|---|\n| **[MAAT](https://maat.pt)** | `11–19` |");
        let Block::Table { rows, .. } = &blocks[0] else {
            panic!("not a table: {blocks:?}")
        };
        assert_eq!(rows[0][0].links[0].1.as_ref(), "https://maat.pt");
        assert_eq!(styled(&rows[0][1]), [("11–19", CODE)]);
    }

    #[test]
    fn a_table_being_written_reads_as_it_will_settle() {
        let whole = "Costs:\n\n| Item | Price |\n|---|---|\n| Flour | 2 € |\n| Milk | 1 € |";
        let settled = shape(&blocks(whole));
        for cut in [
            "| Item | Price |",
            "| Item | Price |\n|--",
            "| Item | Price |\n|---|---|\n| Flour | 2",
        ] {
            let at = whole.find(cut).unwrap() + cut.len();
            let shown = shape(&writing(&whole[..at]));
            assert_eq!(shown[0], settled[0], "{cut}");
            assert!(shown[1].0 == "table", "{cut}: {shown:?}");
            assert!(
                settled[1]
                    .1
                    .starts_with(&shown[1].1[..shown[1].1.len() - 1]),
                "{cut}: {shown:?}"
            );
        }
        assert_eq!(
            shape(&writing("Steps:\n\n1. Mix\n2")),
            pairs(&[("p", "Steps:"), ("01.", "Mix")])
        );
        assert_eq!(
            shape(&writing("Ingredients\n-")),
            pairs(&[("p", "Ingredients")])
        );
        assert_eq!(shape(&writing("```\n| a |")), pairs(&[("code", "| a |")]));
    }
}
