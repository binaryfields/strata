use std::mem;

use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};

use crate::text::{display_width, split_at_width, truncate_to_width};

const MIN_WIDTH: usize = 8;

const RULE_WIDTH: usize = 32;

const QUOTE_BAR: &str = "\u{258e} ";

pub type Line = Vec<Run>;

#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    pub text: String,
    pub kind: RunKind,
}

impl Run {
    fn new(text: impl Into<String>, kind: RunKind) -> Run {
        Run {
            text: text.into(),
            kind,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunKind {
    Plain,
    Heading,
    Emph,
    Strong,
    Code,
    Quote,
    Link,
    Dim,
}

pub struct Doc {
    blocks: Vec<Block>,
}

enum Block {
    Text {
        runs: Vec<Run>,
        quote: bool,
        item: Option<usize>,
    },
    Lines {
        lines: Vec<String>,
        quote: bool,
    },
    Rule,
}

pub fn parse(text: &str) -> Doc {
    let mut builder = Builder::default();
    for event in Parser::new_ext(text, Options::ENABLE_TABLES) {
        builder.push(event);
    }
    builder.flush();
    Doc {
        blocks: builder.blocks,
    }
}

#[derive(Default)]
struct Builder {
    blocks: Vec<Block>,
    runs: Vec<Run>,
    kinds: Vec<RunKind>,
    quote: usize,
    lists: usize,
    item: Option<usize>,
    alt: Option<String>,
    code: Option<(String, String)>,
    cells: Vec<String>,
    rows: Vec<String>,
}

impl Builder {
    fn push(&mut self, event: Event) {
        match event {
            Event::Start(tag) => self.start(tag),
            Event::End(tag) => self.end(tag),
            Event::Text(text) => self.text(&text),
            Event::Code(text) => self.run(&text, RunKind::Code),
            Event::SoftBreak | Event::HardBreak => self.text(" "),
            Event::Rule => self.block(Block::Rule),
            _ => {}
        }
    }

    fn start(&mut self, tag: Tag) {
        match tag {
            Tag::Heading { .. } => self.kinds.push(RunKind::Heading),
            Tag::Emphasis => self.kinds.push(RunKind::Emph),
            Tag::Strong => self.kinds.push(RunKind::Strong),
            Tag::Link { .. } => self.kinds.push(RunKind::Link),
            Tag::BlockQuote(_) => self.quote += 1,
            Tag::List(_) => {
                self.flush();
                self.lists += 1;
            }
            Tag::Item => {
                self.flush();
                self.item = Some(self.lists.saturating_sub(1));
            }
            Tag::Image { .. } => self.alt = Some(String::new()),
            Tag::CodeBlock(CodeBlockKind::Fenced(lang)) => {
                let lang = lang.split_whitespace().next().unwrap_or("").to_owned();
                self.code = Some((lang, String::new()));
            }
            Tag::CodeBlock(CodeBlockKind::Indented) => self.code = Some(Default::default()),
            _ => {}
        }
    }

    fn end(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Heading(_) | TagEnd::Emphasis | TagEnd::Strong | TagEnd::Link => {
                self.kinds.pop();
            }
            TagEnd::BlockQuote(_) => self.quote = self.quote.saturating_sub(1),
            TagEnd::List(_) => self.lists = self.lists.saturating_sub(1),
            TagEnd::Item => {
                self.flush();
                self.item = None;
            }
            TagEnd::Image => {
                if let Some(alt) = self.alt.take() {
                    self.run(&format!("[image: {alt}]"), RunKind::Dim);
                }
            }
            TagEnd::CodeBlock => {
                if let Some((lang, body)) = self.code.take() {
                    let lang = Some(lang.as_str()).filter(|lang| !lang.is_empty());
                    let lines = lang.into_iter().chain(body.lines());
                    self.lines(lines.map(|line| format!("   {line}")).collect());
                }
            }
            TagEnd::TableCell => {
                let cell = mem::take(&mut self.runs)
                    .into_iter()
                    .map(|run| run.text)
                    .collect();
                self.cells.push(cell);
            }
            TagEnd::TableHead | TagEnd::TableRow => {
                let row = format!("| {} |", mem::take(&mut self.cells).join(" | "));
                self.rows.push(row);
            }
            TagEnd::Table => {
                let rows = mem::take(&mut self.rows);
                self.lines(rows);
            }
            _ => {}
        }
        if matches!(tag, TagEnd::Paragraph | TagEnd::Heading(_)) && self.item.is_none() {
            self.flush();
        }
    }

    fn text(&mut self, text: &str) {
        if let Some(alt) = &mut self.alt {
            alt.push_str(text);
        } else if let Some((_, body)) = &mut self.code {
            body.push_str(text);
        } else if self.kinds.contains(&RunKind::Heading) {
            self.run(text, RunKind::Heading);
        } else {
            self.run(text, self.kinds.last().copied().unwrap_or(RunKind::Plain));
        }
    }

    fn run(&mut self, text: &str, kind: RunKind) {
        if !text.is_empty() {
            self.runs.push(Run::new(text, kind));
        }
    }

    fn block(&mut self, block: Block) {
        self.flush();
        self.blocks.push(block);
    }

    fn flush(&mut self) {
        if !self.runs.is_empty() {
            let runs = mem::take(&mut self.runs);
            self.blocks.push(Block::Text {
                runs,
                quote: self.quote > 0,
                item: self.item,
            });
        }
    }

    fn lines(&mut self, lines: Vec<String>) {
        let quote = self.quote > 0;
        self.block(Block::Lines { lines, quote });
    }
}

pub fn layout(doc: &Doc, width: usize, limit: usize) -> Vec<Line> {
    let width = width.max(MIN_WIDTH);
    let mut out = Vec::new();
    let mut in_list = false;
    for block in &doc.blocks {
        if out.len() >= limit {
            break;
        }
        let item = matches!(block, Block::Text { item: Some(_), .. });
        if !out.is_empty() && !(item && in_list) {
            out.push(Line::new());
        }
        in_list = item;
        match block {
            Block::Text { runs, quote, item } => {
                let pad = item.map_or(String::new(), |depth| "  ".repeat(depth + 1));
                let (bullet, indent) = match item {
                    Some(_) => ("\u{2022} ", "  "),
                    None => ("", ""),
                };
                let lead = prefix(*quote, format!("{pad}{bullet}"));
                let hang = prefix(*quote, format!("{pad}{indent}"));
                wrap(runs, width, lead, &hang, &mut out);
            }
            Block::Lines { lines, quote } => out.extend(lines.iter().map(|line| {
                let mut runs = prefix(*quote, String::new());
                let room = width.saturating_sub(line_width(&runs));
                runs.push(Run::new(truncate_to_width(line, room), RunKind::Dim));
                runs
            })),
            Block::Rule => {
                let rule = "\u{2500}".repeat(width.min(RULE_WIDTH));
                out.push(vec![Run::new(rule, RunKind::Dim)]);
            }
        }
    }
    out
}

fn prefix(quote: bool, indent: String) -> Line {
    let bar = quote.then(|| Run::new(QUOTE_BAR, RunKind::Quote));
    bar.into_iter()
        .chain([Run::new(indent, RunKind::Plain)])
        .filter(|run| !run.text.is_empty())
        .collect()
}

fn wrap(runs: &[Run], width: usize, lead: Line, hang: &[Run], out: &mut Vec<Line>) {
    let mut used = line_width(&lead);
    let mut line = lead;
    let mut empty = true;
    for run in runs {
        for word in run.text.split_whitespace() {
            let mut word = word;
            loop {
                let sep = usize::from(!empty);
                if !empty && used + sep + display_width(word) > width {
                    out.push(mem::replace(&mut line, hang.to_vec()));
                    used = line_width(hang);
                    empty = true;
                    continue;
                }
                let (head, tail) = split_at_width(word, width.saturating_sub(used));
                push_word(&mut line, head, run.kind, !empty);
                used += sep + display_width(head);
                empty = false;
                if tail.is_empty() {
                    break;
                }
                word = tail;
            }
        }
    }
    if !empty {
        out.push(line);
    }
}

fn line_width(line: &[Run]) -> usize {
    line.iter().map(|run| display_width(&run.text)).sum()
}

fn push_word(line: &mut Line, word: &str, kind: RunKind, space: bool) {
    if let (true, Some(last)) = (space, line.last_mut()) {
        last.text.push(' ');
    }
    match line.last_mut() {
        Some(last) if last.kind == kind => last.text.push_str(word),
        _ => line.push(Run::new(word, kind)),
    }
}
