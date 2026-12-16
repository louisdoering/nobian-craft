//! Markdown in Blöcke zerlegen (für den Editor wie in Notion) und verlustfrei zurückschreiben.

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Paragraph,
    Heading(usize),
    Bullet(char),
    Numbered(String),
    Todo(bool),
    Quote,
    Callout,
    Code { lang: String, closed: bool },
    Divider,
    Table,
}

#[derive(Clone, Debug)]
pub struct Block {
    pub id: u64,
    pub kind: Kind,
    pub indent: String,
    pub text: String,
}

impl Block {
    pub fn new(kind: Kind, text: impl Into<String>) -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Block {
            id: NEXT.fetch_add(1, Ordering::Relaxed),
            kind,
            indent: String::new(),
            text: text.into(),
        }
    }

    /// Mehrzeilige Blöcke behalten Enter als Zeilenumbruch.
    pub fn multiline(&self) -> bool {
        matches!(self.kind, Kind::Code { .. } | Kind::Table | Kind::Callout)
    }

    pub fn to_markdown(&self) -> String {
        let i = &self.indent;
        let t = &self.text;
        match &self.kind {
            Kind::Paragraph => format!("{i}{t}"),
            Kind::Heading(n) => format!("{i}{} {t}", "#".repeat(*n)),
            Kind::Bullet(c) => format!("{i}{c} {t}"),
            Kind::Numbered(n) => format!("{i}{n}. {t}"),
            Kind::Todo(done) => format!("{i}- [{}] {t}", if *done { 'x' } else { ' ' }),
            Kind::Quote => format!("{i}> {t}"),
            Kind::Callout => t
                .split('\n')
                .map(|l| {
                    if l.is_empty() {
                        ">".to_string()
                    } else {
                        format!("> {l}")
                    }
                })
                .collect::<Vec<_>>()
                .join("\n"),
            Kind::Code { lang, closed } => {
                let mut out = format!("{i}```{lang}\n");
                if !t.is_empty() {
                    out.push_str(t);
                    out.push('\n');
                }
                if *closed {
                    out.push_str(i);
                    out.push_str("```");
                } else {
                    out.pop();
                }
                out
            }
            Kind::Divider => {
                if t.is_empty() {
                    "---".to_string()
                } else {
                    t.clone()
                }
            }
            Kind::Table => t.clone(),
        }
    }

    /// Text ohne Aufzählungszeichen usw. neu einordnen (z. B. nach dem Tippen von "# ").
    pub fn autoformat(&mut self) -> usize {
        if self.kind == Kind::Paragraph {
            let t = self.text.clone();
            let take = |prefix: &str| t.strip_prefix(prefix).map(str::to_string);
            let found = [
                ("# ", Kind::Heading(1)),
                ("## ", Kind::Heading(2)),
                ("### ", Kind::Heading(3)),
                ("- ", Kind::Bullet('-')),
                ("* ", Kind::Bullet('-')),
                ("[] ", Kind::Todo(false)),
                ("[ ] ", Kind::Todo(false)),
                ("> ", Kind::Quote),
                ("1. ", Kind::Numbered("1".into())),
            ]
            .into_iter()
            .find_map(|(prefix, kind)| take(prefix).map(|rest| (prefix.len(), kind, rest)));
            if let Some((removed, kind, rest)) = found {
                self.kind = kind;
                self.text = rest;
                return removed;
            }
            if t == "---" {
                self.kind = Kind::Divider;
                self.text.clear();
                return 3;
            }
            if t == "```" {
                self.kind = Kind::Code {
                    lang: String::new(),
                    closed: true,
                };
                self.text.clear();
                return 3;
            }
        }
        if let Kind::Bullet(_) = self.kind {
            for (prefix, done) in [("[] ", false), ("[ ] ", false), ("[x] ", true)] {
                if let Some(rest) = self.text.strip_prefix(prefix) {
                    self.text = rest.to_string();
                    self.kind = Kind::Todo(done);
                    return prefix.len();
                }
            }
        }
        0
    }
}

fn parse_line(line: &str) -> Block {
    let body = line.trim_start_matches([' ', '\t']);
    let indent = &line[..line.len() - body.len()];
    let block = |kind, text: &str| {
        let mut b = Block::new(kind, text);
        b.indent = indent.to_string();
        b
    };
    let hashes = body.chars().take_while(|c| *c == '#').count();
    if (1..=6).contains(&hashes)
        && let Some(rest) = body[hashes..].strip_prefix(' ')
    {
        return block(Kind::Heading(hashes), rest);
    }
    if body == "---" || body == "***" || body == "___" {
        let mut b = Block::new(Kind::Divider, "");
        if line != "---" {
            b.text = line.to_string();
        }
        return b;
    }
    for (prefix, done) in [("- [ ] ", false), ("- [x] ", true)] {
        if let Some(rest) = body.strip_prefix(prefix) {
            return block(Kind::Todo(done), rest);
        }
    }
    for c in ['-', '*', '+'] {
        if let Some(rest) = body.strip_prefix(c).and_then(|r| r.strip_prefix(' ')) {
            return block(Kind::Bullet(c), rest);
        }
    }
    let digits = body.chars().take_while(char::is_ascii_digit).count();
    if digits > 0
        && digits < 6
        && let Some(rest) = body[digits..].strip_prefix(". ")
    {
        return block(Kind::Numbered(body[..digits].to_string()), rest);
    }
    if let Some(rest) = body.strip_prefix("> ") {
        return block(Kind::Quote, rest);
    }
    block(Kind::Paragraph, body)
}

pub fn parse(source: &str) -> Vec<Block> {
    let lines: Vec<&str> = source.split('\n').collect();
    let mut blocks = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim_start_matches([' ', '\t']);
        if let Some(lang) = trimmed.strip_prefix("```") {
            let indent = &line[..line.len() - trimmed.len()];
            let mut inner = Vec::new();
            let mut closed = false;
            i += 1;
            while i < lines.len() {
                if lines[i] == format!("{indent}```") {
                    closed = true;
                    i += 1;
                    break;
                }
                inner.push(lines[i]);
                i += 1;
            }
            let mut b = Block::new(
                Kind::Code {
                    lang: lang.to_string(),
                    closed,
                },
                inner.join("\n"),
            );
            b.indent = indent.to_string();
            blocks.push(b);
            // Ein offener Block mit nur einer Leerzeile: sonst ginge der Umbruch am Ende verloren.
            if !closed && inner == [""] {
                blocks.push(Block::new(Kind::Paragraph, ""));
            }
            continue;
        }
        if line.starts_with('|') {
            let start = i;
            while i < lines.len() && lines[i].starts_with('|') {
                i += 1;
            }
            blocks.push(Block::new(Kind::Table, lines[start..i].join("\n")));
            continue;
        }
        if line.starts_with("> [!") {
            let mut inner = Vec::new();
            while i < lines.len() && (lines[i] == ">" || lines[i].starts_with("> ")) {
                inner.push(lines[i].strip_prefix("> ").unwrap_or(""));
                i += 1;
            }
            blocks.push(Block::new(Kind::Callout, inner.join("\n")));
            continue;
        }
        blocks.push(parse_line(line));
        i += 1;
    }
    blocks
}

pub fn serialize(blocks: &[Block]) -> String {
    blocks.iter().map(Block::to_markdown).collect::<Vec<_>>().join("\n")
}

// ---------------------------------------------------------------- Zeichenformate

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Style {
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub code: bool,
    pub highlight: bool,
    pub link: bool,
    pub tag: bool,
    /// Markdown-Zeichen, die nur beim Bearbeiten sichtbar sind.
    pub marker: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    Page(String),
    Url(String),
    Tag(String),
}

pub struct Span {
    /// Byte-Bereich im Quelltext.
    pub start: usize,
    pub end: usize,
    pub style: Style,
    pub target: Option<Target>,
}

pub fn spans(text: &str) -> Vec<Span> {
    let mut out: Vec<Span> = Vec::new();
    let mut style = Style::default();
    let mut plain_start = 0;
    let mut i = 0;

    fn push(out: &mut Vec<Span>, start: usize, end: usize, style: Style, target: Option<Target>) {
        if end > start {
            out.push(Span {
                start,
                end,
                style,
                target,
            });
        }
    }

    while i < text.len() {
        let rest = &text[i..];
        let before = text[..i].chars().next_back();
        let boundary = before.is_none_or(|c| c.is_whitespace() || "([{\"'„".contains(c));
        let marker = Style { marker: true, ..style };

        if rest.starts_with('`')
            && let Some(end) = rest[1..].find('`')
        {
            push(&mut out, plain_start, i, style, None);
            push(&mut out, i, i + 1, marker, None);
            push(&mut out, i + 1, i + 1 + end, Style { code: true, ..style }, None);
            push(&mut out, i + 1 + end, i + 2 + end, marker, None);
            i += end + 2;
            plain_start = i;
            continue;
        }
        if rest.starts_with("[[")
            && let Some(end) = rest[2..].find("]]")
        {
            let inner = &rest[2..2 + end];
            if !inner.is_empty() && !inner.contains('[') {
                let (target, shown_from) = match inner.find('|') {
                    Some(bar) => (&inner[..bar], bar + 1),
                    None => (inner, 0),
                };
                push(&mut out, plain_start, i, style, None);
                push(&mut out, i, i + 2 + shown_from, marker, None);
                push(
                    &mut out,
                    i + 2 + shown_from,
                    i + 2 + end,
                    Style { link: true, ..style },
                    Some(Target::Page(target.to_string())),
                );
                push(&mut out, i + 2 + end, i + 4 + end, marker, None);
                i += end + 4;
                plain_start = i;
                continue;
            }
        }
        if rest.starts_with('[')
            && let Some(mid) = rest.find("](")
            && !rest[1..mid].contains(['[', ']'])
            && let Some(close) = rest[mid + 2..].find(')')
        {
            let url = &rest[mid + 2..mid + 2 + close];
            push(&mut out, plain_start, i, style, None);
            push(&mut out, i, i + 1, marker, None);
            push(
                &mut out,
                i + 1,
                i + mid,
                Style { link: true, ..style },
                Some(Target::Url(url.to_string())),
            );
            push(&mut out, i + mid, i + mid + 3 + close, marker, None);
            i += mid + 3 + close;
            plain_start = i;
            continue;
        }
        if boundary && (rest.starts_with("https://") || rest.starts_with("http://")) {
            let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
            push(&mut out, plain_start, i, style, None);
            push(
                &mut out,
                i,
                i + end,
                Style { link: true, ..style },
                Some(Target::Url(rest[..end].to_string())),
            );
            i += end;
            plain_start = i;
            continue;
        }
        if boundary && rest.starts_with('#') {
            let len: usize = rest[1..]
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '-' || *c == '_' || *c == '/')
                .map(char::len_utf8)
                .sum();
            if len > 0 && rest[1..1 + len].chars().any(char::is_alphabetic) {
                push(&mut out, plain_start, i, style, None);
                push(
                    &mut out,
                    i,
                    i + 1 + len,
                    Style { tag: true, ..style },
                    Some(Target::Tag(rest[1..1 + len].to_string())),
                );
                i += 1 + len;
                plain_start = i;
                continue;
            }
        }
        let toggle = ["**", "~~", "==", "*", "_"].into_iter().find(|m| rest.starts_with(m));
        if let Some(m) = toggle {
            let open = match m {
                "**" => style.bold,
                "~~" => style.strike,
                "==" => style.highlight,
                _ => style.italic,
            };
            let after = &rest[m.len()..];
            let ok = if open {
                before.is_some_and(|c| !c.is_whitespace()) && (m != "_" || !after.starts_with(char::is_alphanumeric))
            } else {
                after.chars().next().is_some_and(|c| !c.is_whitespace())
                    && after[after.chars().next().map_or(0, char::len_utf8)..].contains(m)
                    && (m != "_" || boundary)
            };
            if ok {
                push(&mut out, plain_start, i, style, None);
                push(&mut out, i, i + m.len(), Style { marker: true, ..style }, None);
                match m {
                    "**" => style.bold = !open,
                    "~~" => style.strike = !open,
                    "==" => style.highlight = !open,
                    _ => style.italic = !open,
                }
                i += m.len();
                plain_start = i;
                continue;
            }
            i += m.len();
            continue;
        }
        i += rest.chars().next().map_or(1, char::len_utf8);
    }
    push(&mut out, plain_start, text.len(), style, None);
    out
}

/// Text ohne Markdown-Zeichen, für Vorschauen.
pub fn plain(text: &str) -> String {
    spans(text)
        .iter()
        .filter(|s| !s.style.marker)
        .map(|s| &text[s.start..s.end])
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_is_lossless() {
        let source = "# Titel\n\nText **fett** [[Link|x]]\n- a\n  * b\n1. c\n- [x] erledigt\n> Zitat\n> [!tip] Hinweis\n> mehr\n>\n> ende\n```rust\nfn main() {}\n```\n```\n```\n---\n***\n| a | b |\n|---|---|\n\t- eingerückt\n";
        assert_eq!(serialize(&parse(source)), source);
        for open in ["```\nohne ende", "```\n", "```\n\n", "```\na\n"] {
            assert_eq!(serialize(&parse(open)), open);
        }
    }

    #[test]
    fn inline() {
        assert_eq!(
            plain("**a** *b* `c` [[d|e]] [f](g) snake_case 2 * 3"),
            "a b c e f snake_case 2 * 3"
        );
    }
}
