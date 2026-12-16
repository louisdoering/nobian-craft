//! Block-Editor: liest sich wie Notion, speichert reines Markdown wie Obsidian.
//! Der Block, in dem man schreibt, zeigt seine Markdown-Zeichen; alle anderen sind fertig formatiert.

use crate::i18n::{self, Lang, Texts, t};
use crate::markdown::{self, Block, Kind, Target};
use crate::theme::{self, Colors};
use crate::ui::{self, Icon};
use crate::vault;
use egui::text::{CCursor, CCursorRange, LayoutJob, TextFormat};
use egui::{Align2, Color32, CursorIcon, Id, Key, Modifiers, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use std::collections::{HashMap, HashSet};

/// Was der Editor von anderen Seiten wissen muss.
pub struct Refs<'a> {
    pub pages: &'a [String],
    /// Liefert zu einem Linkziel (Titel, Text) der Seite.
    pub preview: &'a dyn Fn(&str) -> Option<(String, String)>,
}

/// Blockarten im "/"-Menü.
#[derive(Clone, Copy, PartialEq)]
enum Insert {
    Text,
    H1,
    H2,
    H3,
    Bullet,
    Numbered,
    Todo,
    Toggle,
    Quote,
    Callout,
    Table,
    Code,
    Divider,
    Link,
    Embed,
}

impl Insert {
    const ALL: [Insert; 15] = [
        Insert::Text,
        Insert::H1,
        Insert::H2,
        Insert::H3,
        Insert::Bullet,
        Insert::Numbered,
        Insert::Todo,
        Insert::Toggle,
        Insert::Quote,
        Insert::Callout,
        Insert::Table,
        Insert::Code,
        Insert::Divider,
        Insert::Link,
        Insert::Embed,
    ];
    /// So viele davon eignen sich zum Umwandeln eines vorhandenen Blocks.
    const TURNABLE: usize = 10;

    fn info(self, t: &'static Texts) -> (&'static str, &'static str, &'static str) {
        match self {
            Insert::Text => (t.b_text, t.b_text_d, "Aa"),
            Insert::H1 => (t.b_h1, t.b_h1_d, "H1"),
            Insert::H2 => (t.b_h2, t.b_h2_d, "H2"),
            Insert::H3 => (t.b_h3, t.b_h3_d, "H3"),
            Insert::Bullet => (t.b_bullet, t.b_bullet_d, "•"),
            Insert::Numbered => (t.b_numbered, t.b_numbered_d, "1."),
            Insert::Todo => (t.b_todo, t.b_todo_d, "☑"),
            Insert::Toggle => (t.b_toggle, t.b_toggle_d, "▸"),
            Insert::Quote => (t.b_quote, t.b_quote_d, "”"),
            Insert::Callout => (t.b_callout, t.b_callout_d, "!"),
            Insert::Table => (t.b_table, t.b_table_d, "▦"),
            Insert::Code => (t.b_code, t.b_code_d, "<>"),
            Insert::Divider => (t.b_divider, t.b_divider_d, "—"),
            Insert::Link => (t.b_link, t.b_link_d, "↗"),
            Insert::Embed => (t.b_embed, t.b_embed_d, "⧉"),
        }
    }

    fn kind(self) -> Kind {
        match self {
            Insert::H1 => Kind::Heading(1),
            Insert::H2 => Kind::Heading(2),
            Insert::H3 => Kind::Heading(3),
            Insert::Bullet => Kind::Bullet('-'),
            Insert::Numbered => Kind::Numbered("1".into()),
            Insert::Todo => Kind::Todo(false),
            Insert::Quote => Kind::Quote,
            Insert::Callout | Insert::Toggle => Kind::Callout,
            Insert::Table => Kind::Table,
            Insert::Code => Kind::Code {
                lang: String::new(),
                closed: true,
            },
            Insert::Divider => Kind::Divider,
            Insert::Text | Insert::Link | Insert::Embed => Kind::Paragraph,
        }
    }
}

struct Item {
    name: String,
    detail: String,
    icon: &'static str,
    insert: Option<Insert>,
}

#[derive(Clone, Copy)]
enum Action {
    Delete,
    Duplicate,
    Up,
    Down,
    Turn(Insert),
}

struct Menu {
    block: u64,
    /// Zeichenposition, an der "/" bzw. "[[" beginnt.
    start: usize,
    query: String,
    link: bool,
    selected: usize,
    rect: Rect,
}

#[derive(Default)]
pub struct Editor {
    pub rel: String,
    front: String,
    pub blocks: Vec<Block>,
    /// Inhalt, wie er zuletzt auf der Festplatte stand.
    pub loaded: String,
    pub dirty: bool,
    pub changed_at: f64,
    pub source_mode: bool,
    source: String,
    active: Option<u64>,
    pending: Option<(u64, usize)>,
    cursor: (usize, usize),
    first_row: bool,
    last_row: bool,
    menu: Option<Menu>,
    dismissed: Option<(u64, usize)>,
    handle_menu: Option<(u64, egui::Pos2, bool)>,
    drag: Option<u64>,
    rects: Vec<(u64, Rect)>,
    /// Frühere Stände der Seite für ⌘Z / ⇧⌘Z.
    undo: Vec<String>,
    redo: Vec<String>,
    seen: String,
    seen_blocks: usize,
    snapshot_at: f64,
    /// Zählt Änderungen, damit die Seite nicht in jedem Bild neu zusammengesetzt wird.
    rev: u64,
    seen_rev: u64,
    /// Eine Eingabemethode (z. B. Pinyin) setzt gerade Zeichen zusammen.
    composing: bool,
    /// Aufklappblöcke, die vom Ausgangszustand abweichen.
    flipped: HashSet<u64>,
    /// Höhen fertiger Blöcke, damit Unsichtbares nicht neu gesetzt wird.
    heights: HashMap<u64, f32>,
    heights_for: (u32, u32, u64),
}

fn block_id(uid: u64) -> Id {
    Id::unique(("block", uid))
}

fn char_to_byte(s: &str, chars: usize) -> usize {
    s.char_indices().nth(chars).map_or(s.len(), |(i, _)| i)
}

#[derive(Clone, Copy)]
struct Base {
    size: f32,
    bold: bool,
    italic: bool,
    strike: bool,
    mono: bool,
    color: Color32,
    line: f32,
}

fn base_for(kind: &Kind, c: &Colors) -> Base {
    let mut b = Base {
        size: 16.0,
        bold: false,
        italic: false,
        strike: false,
        mono: false,
        color: c.text,
        line: 25.0,
    };
    match kind {
        Kind::Heading(n) => {
            b.bold = true;
            (b.size, b.line) = match n {
                1 => (29.0, 38.0),
                2 => (23.0, 31.0),
                3 => (19.0, 28.0),
                _ => (16.0, 25.0),
            };
        }
        Kind::Todo(true) => {
            b.strike = true;
            b.color = c.faint;
        }
        Kind::Code { .. } | Kind::Table => {
            b.mono = true;
            b.size = 13.5;
            b.line = 20.0;
        }
        _ => {}
    }
    b
}

struct Laid {
    job: LayoutJob,
    links: Vec<(std::ops::Range<usize>, Target)>,
    /// Zu jedem angezeigten Zeichen die Position im Quelltext.
    source_of: Vec<usize>,
}

/// Baut das Layout; `editing` zeigt die Markdown-Zeichen blass an.
fn layout(text: &str, base: Base, c: &Colors, width: f32, editing: bool) -> Laid {
    let mut job = LayoutJob::default();
    job.wrap.max_width = width;
    let format = |style: markdown::Style| {
        let font = if base.mono || style.code {
            theme::mono(if base.mono { base.size } else { base.size * 0.87 })
        } else {
            theme::page(base.size, base.bold || style.bold)
        };
        let mut f = TextFormat {
            font_id: font,
            color: base.color,
            line_height: Some(base.line),
            italics: base.italic || style.italic,
            ..Default::default()
        };
        if base.strike || style.strike {
            f.strikethrough = Stroke::new(1.0, base.color);
        }
        if style.code {
            f.color = c.code_text;
            f.background = c.code_bg;
        }
        if style.highlight {
            f.background = c.highlight;
        }
        if style.link {
            f.underline = Stroke::new(1.0, c.faint);
        }
        if style.tag {
            f.color = c.accent;
        }
        if style.marker {
            f.color = c.faint;
        }
        f
    };
    let mut links = Vec::new();
    let mut source_of = Vec::new();
    let mut source_chars = 0;
    let mut shown = 0;
    let spans = if base.mono {
        vec![markdown::Span {
            start: 0,
            end: text.len(),
            style: Default::default(),
            target: None,
        }]
    } else {
        markdown::spans(text)
    };
    for span in &spans {
        let part = &text[span.start..span.end];
        let count = part.chars().count();
        if editing || !span.style.marker {
            job.append(part, 0.0, format(span.style));
            if !editing {
                source_of.extend(source_chars..source_chars + count);
                if let Some(t) = &span.target {
                    links.push((shown..shown + count, t.clone()));
                }
                shown += count;
            }
        }
        source_chars += count;
    }
    if job.sections.is_empty() {
        job.append("", 0.0, format(Default::default()));
    }
    Laid { job, links, source_of }
}

fn indent_level(indent: &str) -> usize {
    indent.chars().map(|c| if c == '\t' { 2 } else { 1 }).sum::<usize>() / 2
}

/// Fertig formatierter Text; liefert (angeklickter Link, Cursorposition beim Klick).
fn view_text(
    ui: &mut Ui,
    c: &Colors,
    refs: &Refs,
    text: &str,
    base: Base,
    width: f32,
) -> (Option<Target>, Option<usize>, Rect) {
    let laid = layout(text, base, c, width, false);
    let galley = ui.painter().layout_job(laid.job);
    let (rect, response) = ui.allocate_exact_size(vec2(width, galley.size().y.max(base.line)), Sense::click());
    ui.painter().galley(rect.min, galley.clone(), base.color);
    let mut hit = None;
    if let Some(p) = response.hover_pos() {
        for (range, target) in &laid.links {
            for k in range.clone() {
                let a = galley.pos_from_cursor(CCursor::new(k));
                let b = galley.pos_from_cursor(CCursor::new(k + 1));
                let right = if (a.top() - b.top()).abs() < 1.0 {
                    b.left()
                } else {
                    a.left() + base.size * 0.6
                };
                if Rect::from_min_max(a.left_top(), pos2(right, a.bottom()))
                    .translate(rect.min.to_vec2())
                    .contains(p)
                {
                    hit = Some(target.clone());
                }
            }
        }
        ui.ctx().set_cursor_icon(if hit.is_some() {
            CursorIcon::PointingHand
        } else {
            CursorIcon::Text
        });
    }
    let mut click = None;
    if response.clicked() && hit.is_none() {
        let p = response.interact_pointer_pos().unwrap_or(rect.min);
        let shown = galley.cursor_from_pos(p - rect.min).index.0;
        click = Some(match laid.source_of.get(shown) {
            Some(&s) => s,
            None => text.chars().count(),
        });
    }
    let clicked = response.clicked();
    if let Some(Target::Page(name)) = &hit
        && let Some((title, body)) = (refs.preview)(name)
    {
        response.on_hover_ui_at_pointer(|ui| {
            ui.set_max_width(320.0);
            ui.label(egui::RichText::new(title).font(theme::bold(15.0)).color(c.text));
            let lines: Vec<String> = body
                .lines()
                .map(|l| markdown::plain(l.trim_start_matches(['#', '>', ' ', '-'])))
                .filter(|l| !l.trim().is_empty() && !l.starts_with("```"))
                .take(8)
                .collect();
            ui.label(
                egui::RichText::new(crate::brain::clip(&lines.join("\n"), 400))
                    .font(theme::regular(12.5))
                    .color(c.muted),
            );
        });
    }
    (clicked.then_some(hit).flatten(), click, rect)
}

/// Name der Seite, wenn der Block nur aus `![[Seite]]` besteht.
fn embed_target(text: &str) -> Option<&str> {
    let inner = text.trim().strip_prefix("![[")?.strip_suffix("]]")?;
    if inner.contains("]]") || inner.contains('[') {
        return None;
    }
    let name = inner.split(['|', '#']).next().unwrap_or("").trim();
    let lower = name.to_lowercase();
    let picture = [".png", ".jpg", ".jpeg", ".gif", ".pdf", ".svg", ".webp"];
    (!name.is_empty() && !picture.iter().any(|e| lower.ends_with(e))).then_some(name)
}

/// Eingebettete Seite, nur zum Lesen. Liefert (angeklickter Link, Klick in den Kasten).
fn view_embed(ui: &mut Ui, c: &Colors, refs: &Refs, name: &str, width: f32) -> (Option<Target>, bool) {
    let mut clicked = None;
    let found = (refs.preview)(name);
    let frame = egui::Frame::NONE
        .stroke(Stroke::new(1.0, c.border))
        .corner_radius(8)
        .inner_margin(14)
        .show(ui, |ui| {
            let inner = width - 30.0;
            ui.set_width(inner);
            let Some((title, body)) = &found else {
                ui.label(
                    egui::RichText::new(i18n::fill(t().embed_missing, name))
                        .font(theme::regular(13.0))
                        .color(c.faint),
                );
                return;
            };
            let head = ui.add(
                egui::Label::new(
                    egui::RichText::new(format!("↗  {title}"))
                        .font(theme::bold(14.0))
                        .color(c.muted),
                )
                .sense(Sense::click()),
            );
            if head.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                clicked = Some(Target::Page(name.to_string()));
            }
            ui.add_space(6.0);
            for block in markdown::parse(body).iter().take(40) {
                let base = base_for(&block.kind, c);
                let text = match &block.kind {
                    Kind::Bullet(_) => format!("•  {}", block.text),
                    Kind::Numbered(n) => format!("{n}.  {}", block.text),
                    Kind::Todo(done) => format!("{}  {}", if *done { "☑" } else { "☐" }, block.text),
                    Kind::Callout => {
                        let parts = callout_parts(&block.text);
                        format!("{}\n{}", parts.title, parts.body)
                    }
                    Kind::Divider => "———".to_string(),
                    _ => block.text.clone(),
                };
                for line in text.lines() {
                    let hit = view_text(ui, c, refs, line, base, inner).0;
                    clicked = clicked.take().or(hit);
                }
            }
        });
    let response = ui.interact(frame.response.rect, Id::unique(("embed", name)), Sense::hover());
    let inside = response.hovered() && clicked.is_none() && ui.input(|i| i.pointer.primary_clicked());
    (clicked, inside)
}

struct Callout {
    icon: &'static str,
    /// Aufklappbar: `Some(offen)` laut `+` bzw. `-` in der Datei.
    fold: Option<bool>,
    /// Ein schlichter Aufklappblock wie in Notion (`[!note]-`).
    plain: bool,
    title: String,
    body: String,
}

fn callout_parts(text: &str) -> Callout {
    let (first, rest) = text.split_once('\n').unwrap_or((text, ""));
    let (kind, title) = first
        .strip_prefix("[!")
        .and_then(|r| r.split_once(']'))
        .unwrap_or(("note", first));
    let kind = kind.to_lowercase();
    let icon = match kind.as_str() {
        "tip" | "hint" => "💡",
        "warning" | "caution" | "danger" => "⚠",
        "success" | "done" => "✅",
        "question" => "❓",
        _ => "ℹ",
    };
    let fold = match title.chars().next() {
        Some('-') => Some(false),
        Some('+') => Some(true),
        _ => None,
    };
    let title = if fold.is_some() { &title[1..] } else { title };
    Callout {
        icon,
        fold,
        plain: fold.is_some() && kind == "note",
        title: title.trim().to_string(),
        body: rest.to_string(),
    }
}

/// Dreieck zum Auf- und Zuklappen; liefert true beim Klick.
fn triangle(ui: &mut Ui, c: &Colors, open: bool, height: f32) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(24.0, height), Sense::click());
    let center = pos2(rect.left() + 9.0, rect.center().y);
    if response.hovered() {
        ui.painter()
            .rect_filled(Rect::from_center_size(center, vec2(20.0, 20.0)), 4, c.hover);
    }
    let points = if open {
        [vec2(-5.0, -3.0), vec2(5.0, -3.0), vec2(0.0, 4.0)]
    } else {
        [vec2(-3.0, -5.0), vec2(4.0, 0.0), vec2(-3.0, 5.0)]
    };
    ui.painter().add(egui::Shape::convex_polygon(
        points.iter().map(|p| center + *p).collect(),
        c.muted,
        Stroke::NONE,
    ));
    response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

fn table_rows(text: &str) -> Vec<Vec<String>> {
    text.lines()
        .filter(|l| !l.chars().all(|c| "|-: \t".contains(c)))
        .map(|l| {
            let l = l.trim().trim_start_matches('|').trim_end_matches('|');
            l.replace("\\|", "\u{1}")
                .split('|')
                .map(|cell| markdown::plain(cell.trim()).replace('\u{1}', "|"))
                .collect()
        })
        .collect()
}

fn view_table(ui: &mut Ui, c: &Colors, text: &str, width: f32) -> (bool, Rect) {
    let rows = table_rows(text);
    let cols = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
    let col = width / cols as f32;
    let galleys: Vec<Vec<_>> = rows
        .iter()
        .enumerate()
        .map(|(r, row)| {
            row.iter()
                .map(|cell| {
                    let font = theme::page(14.0, r == 0);
                    ui.painter().layout(cell.clone(), font, c.text, (col - 18.0).max(20.0))
                })
                .collect()
        })
        .collect();
    let heights: Vec<f32> = galleys
        .iter()
        .map(|r| r.iter().map(|g| g.size().y).fold(18.0, f32::max) + 14.0)
        .collect();
    let (rect, response) = ui.allocate_exact_size(vec2(width, heights.iter().sum()), Sense::click());
    let line = Stroke::new(1.0, c.border);
    let mut y = rect.top();
    for (r, row) in galleys.into_iter().enumerate() {
        if r == 0 {
            ui.painter().rect_filled(
                Rect::from_min_size(pos2(rect.left(), y), vec2(width, heights[0])),
                0,
                c.code_bg,
            );
        }
        ui.painter().hline(rect.x_range(), y, line);
        for (k, g) in row.into_iter().enumerate() {
            ui.painter()
                .galley(pos2(rect.left() + k as f32 * col + 9.0, y + 7.0), g, c.text);
        }
        y += heights[r];
    }
    ui.painter().hline(rect.x_range(), y, line);
    for k in 0..=cols {
        ui.painter().vline(rect.left() + k as f32 * col, rect.y_range(), line);
    }
    (response.on_hover_cursor(CursorIcon::Text).clicked(), rect)
}

fn renumber(blocks: &mut [Block]) {
    for i in 1..blocks.len() {
        let (head, tail) = blocks.split_at_mut(i);
        if let (Kind::Numbered(prev), Kind::Numbered(n)) = (&head[i - 1].kind, &mut tail[0].kind)
            && head[i - 1].indent == tail[0].indent
            && let Ok(p) = prev.parse::<u32>()
        {
            *n = (p + 1).to_string();
        }
    }
}

impl Editor {
    pub fn load(rel: &str, content: &str) -> Self {
        let mut e = Editor {
            rel: rel.to_string(),
            ..Default::default()
        };
        e.set_content(content);
        e.loaded = content.to_string();
        e.seen = e.content();
        e.seen_blocks = e.blocks.len();
        e.snapshot_at = f64::NEG_INFINITY;
        e
    }

    /// Merkt sich den vorherigen Stand. Schnelles Tippen zählt als ein Schritt.
    fn remember_step(&mut self, now: f64) {
        if self.rev == self.seen_rev {
            return;
        }
        self.seen_rev = self.rev;
        let current = self.content();
        if current == self.seen {
            return;
        }
        if now - self.snapshot_at > 1.0 || self.blocks.len() != self.seen_blocks || self.undo.is_empty() {
            self.undo.push(std::mem::take(&mut self.seen));
            if self.undo.len() > 200 {
                self.undo.remove(0);
            }
            self.redo.clear();
        }
        self.snapshot_at = now;
        self.seen_blocks = self.blocks.len();
        self.seen = current;
    }

    fn step_history(&mut self, ui: &Ui, now: f64) {
        // Nur wenn nicht gerade in einem anderen Feld (Titel, Suche) getippt wird.
        let focused = ui.memory(|m| m.focused());
        if focused.is_some() && focused != self.active.map(block_id) {
            return;
        }
        let redo = ui.input_mut(|i| i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z));
        let undo = !redo && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Z));
        if !redo && !undo {
            return;
        }
        let (from, to) = if redo {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        let Some(content) = from.pop() else { return };
        to.push(self.seen.clone());
        let at = self.active.and_then(|u| self.index(u));
        self.set_content(&content);
        self.seen = self.content();
        self.seen_blocks = self.blocks.len();
        self.snapshot_at = f64::NEG_INFINITY;
        self.touch(now);
        self.seen_rev = self.rev;
        if let Some(b) = at.and_then(|i| self.blocks.get(i.min(self.blocks.len().saturating_sub(1)))) {
            let (id, len) = (b.id, b.text.chars().count());
            self.focus(id, len);
        }
    }

    fn set_content(&mut self, content: &str) {
        let content = content.replace("\r\n", "\n");
        let (front, body) = vault::split_front(&content);
        self.front = front.to_string();
        self.blocks = markdown::parse(body);
        self.source = content.clone();
        self.active = None;
        self.menu = None;
        self.composing = false;
        self.heights.clear();
    }

    pub fn content(&self) -> String {
        if self.source_mode {
            self.source.clone()
        } else {
            format!("{}{}", self.front, markdown::serialize(&self.blocks))
        }
    }

    pub fn toggle_source(&mut self) {
        let content = self.content();
        self.source_mode = !self.source_mode;
        self.set_content(&content);
    }

    pub fn set_prop(&mut self, key: &str, value: &str, now: f64) {
        let content = self.content();
        let updated = vault::set_prop(&content, key, value);
        if updated != content {
            if self.source_mode {
                self.source = updated;
            } else {
                self.front = vault::split_front(&updated).0.to_string();
            }
            self.touch(now);
        }
    }

    pub fn touch(&mut self, now: f64) {
        self.rev += 1;
        self.dirty = true;
        self.changed_at = now;
    }

    /// Setzt den Cursor in den ersten Block (z. B. für eine neue Seite).
    pub fn focus_start(&mut self) {
        if let Some(b) = self.blocks.first() {
            self.focus(b.id, 0);
        }
    }

    fn focus(&mut self, uid: u64, cursor: usize) {
        self.active = Some(uid);
        self.pending = Some((uid, cursor));
        self.menu = None;
        self.composing = false;
    }

    fn index(&self, uid: u64) -> Option<usize> {
        self.blocks.iter().position(|b| b.id == uid)
    }

    fn insert_after(&mut self, i: usize, block: Block) {
        let uid = block.id;
        self.blocks.insert(i + 1, block);
        self.focus(uid, 0);
    }

    fn split(&mut self, i: usize) {
        let (from, to) = self.cursor;
        let b = &mut self.blocks[i];
        let a = char_to_byte(&b.text, from);
        let z = char_to_byte(&b.text, to);
        let listlike = matches!(
            b.kind,
            Kind::Bullet(_) | Kind::Numbered(_) | Kind::Todo(_) | Kind::Quote
        );
        if b.text.is_empty() && listlike {
            if b.indent.is_empty() {
                b.kind = Kind::Paragraph;
            } else {
                b.indent.pop();
            }
            let uid = b.id;
            self.focus(uid, 0);
            return;
        }
        let tail = b.text[z..].to_string();
        let kind = match &b.kind {
            Kind::Bullet(c) => Kind::Bullet(*c),
            Kind::Numbered(n) => Kind::Numbered((n.parse::<u32>().unwrap_or(0) + 1).to_string()),
            Kind::Todo(_) => Kind::Todo(false),
            Kind::Quote => Kind::Quote,
            Kind::Heading(n) if from == 0 => Kind::Heading(*n),
            _ => Kind::Paragraph,
        };
        if from == 0 && to == 0 && !b.text.is_empty() {
            let mut empty = Block::new(kind, "");
            empty.indent = b.indent.clone();
            let uid = b.id;
            self.blocks.insert(i, empty);
            self.focus(uid, 0);
        } else {
            b.text.truncate(a);
            let mut next = Block::new(kind, tail);
            next.indent = b.indent.clone();
            self.insert_after(i, next);
        }
        renumber(&mut self.blocks);
    }

    /// Rücktaste am Blockanfang.
    fn join_previous(&mut self, i: usize) {
        let b = &mut self.blocks[i];
        let uid = b.id;
        if b.kind != Kind::Paragraph && (!b.multiline() || b.text.is_empty()) {
            b.kind = Kind::Paragraph;
            self.focus(uid, 0);
        } else if !b.indent.is_empty() {
            b.indent.pop();
            self.focus(uid, 0);
        } else if i > 0 && b.kind == Kind::Paragraph {
            let prev = &self.blocks[i - 1];
            if prev.kind == Kind::Divider {
                self.blocks.remove(i - 1);
                self.focus(uid, 0);
            } else if prev.multiline() {
                let (id, len) = (prev.id, prev.text.chars().count());
                if self.blocks[i].text.is_empty() {
                    self.blocks.remove(i);
                }
                self.focus(id, len);
            } else {
                let text = self.blocks.remove(i).text;
                let prev = &mut self.blocks[i - 1];
                let at = prev.text.chars().count();
                prev.text.push_str(&text);
                let id = prev.id;
                self.focus(id, at);
            }
        }
    }

    fn neighbour(&mut self, i: usize, down: bool) -> bool {
        let mut j = i;
        loop {
            j = match if down { j.checked_add(1) } else { j.checked_sub(1) } {
                Some(j) if j < self.blocks.len() => j,
                _ => return false,
            };
            if self.blocks[j].kind != Kind::Divider {
                let b = &self.blocks[j];
                let (id, len) = (b.id, b.text.chars().count());
                self.focus(id, if down { 0 } else { len });
                return true;
            }
        }
    }

    fn wrap_selection(&mut self, i: usize, mark: &str) {
        let (from, to) = self.cursor;
        let b = &mut self.blocks[i];
        let a = char_to_byte(&b.text, from);
        let z = char_to_byte(&b.text, to);
        b.text.insert_str(z, mark);
        b.text.insert_str(a, mark);
        let uid = b.id;
        self.focus(uid, to + mark.len());
    }

    fn menu_items(menu: &Menu, pages: &[String]) -> Vec<Item> {
        let q = menu.query.to_lowercase();
        if menu.link {
            let mut items: Vec<Item> = pages
                .iter()
                .filter(|p| p.to_lowercase().contains(&q))
                .take(8)
                .map(|p| Item {
                    name: p.clone(),
                    detail: String::new(),
                    icon: "↗",
                    insert: None,
                })
                .collect();
            if !q.is_empty() && !pages.iter().any(|p| p.to_lowercase() == q) {
                items.push(Item {
                    name: menu.query.clone(),
                    detail: t().menu_new_page.to_string(),
                    icon: "+",
                    insert: None,
                });
            }
            items
        } else {
            Insert::ALL
                .iter()
                .filter_map(|&insert| {
                    let (name, detail, icon) = insert.info(t());
                    // Die englischen Namen gelten in jeder Sprache.
                    let english = insert.info(Lang::En.texts()).0;
                    [name, detail, english]
                        .iter()
                        .any(|s| s.to_lowercase().contains(&q))
                        .then(|| Item {
                            name: name.to_string(),
                            detail: detail.to_string(),
                            icon,
                            insert: Some(insert),
                        })
                        .or_else(|| {
                            (icon.to_lowercase() == q).then(|| Item {
                                name: name.to_string(),
                                detail: detail.to_string(),
                                icon,
                                insert: Some(insert),
                            })
                        })
                })
                .collect()
        }
    }

    fn apply_menu(&mut self, pages: &[String], now: f64) {
        let Some(menu) = self.menu.take() else { return };
        let items = Self::menu_items(&menu, pages);
        let Some(item) = items.get(menu.selected.min(items.len().saturating_sub(1))) else {
            return;
        };
        let Some(i) = self.index(menu.block) else { return };
        let end = self.cursor.1;
        let b = &mut self.blocks[i];
        let a = char_to_byte(&b.text, menu.start);
        let z = char_to_byte(&b.text, end.max(menu.start));
        let uid = b.id;
        match item.insert {
            None => {
                let insert = format!("[[{}]]", item.name);
                b.text.replace_range(a..z, &insert);
                self.focus(uid, menu.start + insert.chars().count());
            }
            Some(Insert::Link) => {
                b.text.replace_range(a..z, "[[");
                self.focus(uid, menu.start + 2);
                self.open_link_menu(uid, menu.start, menu.rect);
            }
            Some(Insert::Embed) => {
                b.text.replace_range(a..z, "");
                if b.text.trim().is_empty() {
                    b.text = "![[".into();
                    b.kind = Kind::Paragraph;
                    self.focus(uid, 3);
                    self.open_link_menu(uid, 1, menu.rect);
                } else {
                    let block = Block::new(Kind::Paragraph, "![[");
                    let id = block.id;
                    self.insert_after(i, block);
                    self.focus(id, 3);
                    self.open_link_menu(id, 1, menu.rect);
                }
            }
            Some(insert) => {
                b.text.replace_range(a..z, "");
                self.turn_into(i, insert, menu.start);
            }
        }
        renumber(&mut self.blocks);
        self.touch(now);
    }

    fn open_link_menu(&mut self, block: u64, start: usize, rect: Rect) {
        self.menu = Some(Menu {
            block,
            start,
            query: String::new(),
            link: true,
            selected: 0,
            rect,
        });
    }

    fn turn_into(&mut self, i: usize, insert: Insert, cursor: usize) {
        let b = &mut self.blocks[i];
        if b.kind == Kind::Callout {
            let parts = callout_parts(&b.text);
            b.text = format!("{} {}", parts.title, parts.body).trim().replace('\n', " ");
        } else if b.multiline() {
            b.text = b.text.replace('\n', " ");
        }
        let uid = b.id;
        match insert.kind() {
            Kind::Divider => {
                if b.text.is_empty() {
                    b.kind = Kind::Divider;
                    let next = Block::new(Kind::Paragraph, "");
                    self.insert_after(i, next);
                } else {
                    self.blocks.insert(i + 1, Block::new(Kind::Divider, ""));
                    self.insert_after(i + 1, Block::new(Kind::Paragraph, ""));
                }
            }
            Kind::Table => {
                let first = if b.text.is_empty() {
                    t().column_1.to_string()
                } else {
                    b.text.replace('|', " ")
                };
                b.text = format!("| {first} | {} |\n| --- | --- |\n|  |  |", t().column_2);
                b.kind = Kind::Table;
                b.indent.clear();
                self.focus(uid, 2);
            }
            Kind::Callout => {
                b.text = if insert == Insert::Toggle {
                    let title = if b.text.is_empty() { t().toggle_title } else { &b.text };
                    format!("[!note]- {title}\n")
                } else {
                    format!("[!tip] {}\n{}", t().callout_title, b.text)
                };
                b.kind = Kind::Callout;
                b.indent.clear();
                let len = b.text.chars().count();
                self.focus(uid, len);
            }
            kind => {
                b.kind = kind;
                let len = b.text.chars().count();
                self.focus(uid, cursor.min(len));
            }
        }
    }

    /// Tasten abfangen, bevor das Textfeld sie verarbeitet.
    fn keys(&mut self, ui: &Ui, pages: &[String], now: f64) {
        // Während eine Eingabemethode zusammensetzt, gehören alle Tasten ihr.
        if self.composing || ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Ime(_)))) {
            return;
        }
        let Some(uid) = self.active else { return };
        let Some(i) = self.index(uid) else { return };
        if !ui.memory(|m| m.has_focus(block_id(uid))) {
            return;
        }
        let press = |m: Modifiers, k: Key| ui.input_mut(|input| input.consume_key(m, k));

        if let Some(menu) = &mut self.menu {
            let count = Self::menu_items(menu, pages).len();
            if count > 0 {
                if press(Modifiers::NONE, Key::ArrowDown) {
                    menu.selected = (menu.selected + 1) % count;
                }
                if press(Modifiers::NONE, Key::ArrowUp) {
                    menu.selected = (menu.selected + count - 1) % count;
                }
                if press(Modifiers::NONE, Key::Enter) || press(Modifiers::NONE, Key::Tab) {
                    self.apply_menu(pages, now);
                    return;
                }
                if press(Modifiers::NONE, Key::Escape) {
                    self.dismissed = self.menu.take().map(|m| (m.block, m.start));
                    return;
                }
            }
        }

        let multiline = self.blocks[i].multiline();
        let (from, to) = self.cursor;
        let len = self.blocks[i].text.chars().count();
        let empty_selection = from == to;

        if press(Modifiers::COMMAND, Key::B) {
            self.wrap_selection(i, "**");
            self.touch(now);
        } else if press(Modifiers::COMMAND, Key::I) {
            self.wrap_selection(i, "*");
            self.touch(now);
        } else if press(Modifiers::COMMAND, Key::Enter) {
            if let Kind::Todo(done) = self.blocks[i].kind {
                self.blocks[i].kind = Kind::Todo(!done);
            } else {
                self.insert_after(i, Block::new(Kind::Paragraph, ""));
            }
            self.touch(now);
        } else if !multiline && (press(Modifiers::NONE, Key::Enter) || press(Modifiers::SHIFT, Key::Enter)) {
            self.split(i);
            self.touch(now);
        } else if empty_selection && from == 0 && press(Modifiers::NONE, Key::Backspace) {
            self.join_previous(i);
            self.touch(now);
        } else if !multiline && press(Modifiers::SHIFT, Key::Tab) {
            self.blocks[i].indent.pop();
            self.focus(uid, from);
            self.touch(now);
        } else if !multiline && press(Modifiers::NONE, Key::Tab) {
            if indent_level(&self.blocks[i].indent) < 5 {
                self.blocks[i].indent.push('\t');
                self.touch(now);
            }
            self.focus(uid, from);
        } else if press(Modifiers::NONE, Key::Escape) {
            self.active = None;
            ui.memory_mut(|m| m.surrender_focus(block_id(uid)));
        } else if empty_selection {
            let plain = ui.input(|input| input.modifiers.is_none());
            if plain && self.first_row && ui.input(|i| i.key_pressed(Key::ArrowUp)) && self.neighbour(i, false) {
                press(Modifiers::NONE, Key::ArrowUp);
            } else if plain && self.last_row && ui.input(|i| i.key_pressed(Key::ArrowDown)) && self.neighbour(i, true) {
                press(Modifiers::NONE, Key::ArrowDown);
            } else if plain && from == 0 && ui.input(|i| i.key_pressed(Key::ArrowLeft)) && self.neighbour(i, false) {
                press(Modifiers::NONE, Key::ArrowLeft);
            } else if plain && from >= len && ui.input(|i| i.key_pressed(Key::ArrowRight)) && self.neighbour(i, true) {
                press(Modifiers::NONE, Key::ArrowRight);
            }
        }
    }

    /// Chinesische Tastaturen liefern 【【 und 】】 statt [[ und ]].
    fn fix_brackets(&mut self, i: usize, cursor: usize) {
        let at = char_to_byte(&self.blocks[i].text, cursor);
        for (from, to) in [("【【", "[["), ("】】", "]]")] {
            let text = &self.blocks[i].text;
            let found = text
                .get(..at)
                .and_then(|before| before.strip_suffix(from))
                .filter(|before| to == "[[" || before.contains("[["))
                .map(str::len);
            if let Some(start) = found {
                self.blocks[i].text.replace_range(start..at, to);
                let uid = self.blocks[i].id;
                self.focus(uid, cursor);
                return;
            }
        }
    }

    fn detect_menu(&mut self, uid: u64, text: &str, cursor: usize) {
        let before = &text[..char_to_byte(text, cursor)];
        let found = before
            .rfind("[[")
            .filter(|&at| !before[at + 2..].contains(']'))
            .map(|at| (at, before[at + 2..].to_string(), true))
            .or_else(|| {
                // "、" ist die Taste "/" auf der chinesischen Tastatur.
                let at = before.rfind(['/', '、'])?;
                let ok = before[..at].chars().next_back().is_none_or(char::is_whitespace);
                let q = &before[at + before[at..].chars().next().map_or(1, char::len_utf8)..];
                (ok && q.chars().count() <= 18 && !q.starts_with(' ')).then(|| (at, q.to_string(), false))
            });
        match found {
            Some((at, query, link)) => {
                let start = before[..at].chars().count();
                if self.dismissed == Some((uid, start)) {
                    self.menu = None;
                    return;
                }
                let selected = match &self.menu {
                    Some(m) if m.block == uid && m.query == query => m.selected,
                    _ => 0,
                };
                let rect = self.menu.as_ref().map_or(Rect::NOTHING, |m| m.rect);
                self.menu = Some(Menu {
                    block: uid,
                    start,
                    query,
                    link,
                    selected,
                    rect,
                });
            }
            None => {
                self.menu = None;
                self.dismissed = None;
            }
        }
    }

    /// Eingabefeld des aktiven Blocks.
    fn edit_text(&mut self, ui: &mut Ui, c: &Colors, i: usize, base: Base, width: f32, now: f64) -> Rect {
        let uid = self.blocks[i].id;
        let id = block_id(uid);
        if let Some((target, cursor)) = self.pending
            && target == uid
        {
            let mut state = egui::TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
            let cursor = cursor.min(self.blocks[i].text.chars().count());
            state
                .cursor
                .set_char_range(Some(CCursorRange::one(CCursor::new(cursor))));
            state.store(ui.ctx(), id);
            ui.memory_mut(|m| m.request_focus(id));
            self.cursor = (cursor, cursor);
        }
        let colors = *c;
        let mut layouter = move |ui: &Ui, text: &dyn egui::TextBuffer, wrap: f32| {
            ui.painter()
                .layout_job(layout(text.as_str(), base, &colors, wrap, true).job)
        };
        let multiline = self.blocks[i].multiline();
        let hint = match self.blocks[i].kind {
            Kind::Paragraph => t().hint_paragraph,
            Kind::Heading(_) => t().hint_heading,
            Kind::Todo(_) => t().hint_todo,
            Kind::Bullet(_) | Kind::Numbered(_) => t().hint_list,
            _ => "",
        };
        let mut text = self.blocks[i].text.clone();
        let output = egui::TextEdit::multiline(&mut text)
            .id(id)
            .frame(egui::Frame::NONE)
            .margin(egui::Margin::ZERO)
            .desired_width(width)
            .desired_rows(1)
            .lock_focus(true)
            .hint_text(
                egui::RichText::new(hint)
                    .font(theme::page(base.size.min(16.0), false))
                    .color(c.faint),
            )
            .return_key(multiline.then(|| egui::KeyboardShortcut::new(Modifiers::NONE, Key::Enter)))
            .layouter(&mut layouter)
            .show(ui);
        let rect = output.response.rect;
        let cursor_rect = output.cursor_range.map(|r| {
            let range = r.as_sorted_char_range();
            self.cursor = (range.start.0, range.end.0);
            output.galley.pos_from_cursor(r.primary)
        });
        if let Some(cr) = cursor_rect {
            self.first_row = cr.top() < output.galley.rect.top() + base.line * 0.5;
            self.last_row = cr.bottom() > output.galley.rect.bottom() - base.line * 0.5;
        }
        let just_focused = self.pending.is_some_and(|(t, _)| t == uid);
        if just_focused {
            self.pending = None;
        }
        ui.input(|i| {
            for event in &i.events {
                match event {
                    egui::Event::Ime(egui::ImeEvent::Preedit { text, .. }) => self.composing = !text.is_empty(),
                    egui::Event::Ime(egui::ImeEvent::Commit(_)) => self.composing = false,
                    _ => {}
                }
            }
        });
        if output.response.changed() {
            self.blocks[i].text = text;
            self.touch(now);
            // Die Eingabe ist verarbeitet: kein weiteres Feld darf sie in diesem Bild erneut bekommen,
            // sonst würde Eingefügtes im nächsten Block noch einmal landen.
            ui.input_mut(|i| {
                i.events.retain(|e| {
                    !matches!(
                        e,
                        egui::Event::Text(_) | egui::Event::Paste(_) | egui::Event::Key { .. } | egui::Event::Ime(_)
                    )
                })
            });
            let cursor = self.cursor.1;
            if self.composing {
                return rect;
            }
            self.fix_brackets(i, cursor);
            if !multiline && self.blocks[i].text.contains('\n') {
                // Eingefügter mehrzeiliger Text wird zu eigenen Blöcken.
                let source = self.blocks[i].to_markdown();
                let parts = markdown::parse(&source);
                if let Some(last) = parts.last() {
                    let (id, len) = (last.id, last.text.chars().count());
                    self.blocks.splice(i..=i, parts);
                    self.focus(id, len);
                }
            } else {
                let removed = self.blocks[i].autoformat();
                if removed == 0 {
                    self.detect_menu(uid, &self.blocks[i].text.clone(), cursor);
                    if let (Some(menu), Some(cr)) = (&mut self.menu, cursor_rect) {
                        let at = cr.left_bottom() + output.galley_pos.to_vec2();
                        menu.rect = Rect::from_min_size(at + vec2(0.0, 6.0), vec2(0.0, 0.0));
                    }
                } else if self.blocks[i].kind == Kind::Divider {
                    self.insert_after(i, Block::new(Kind::Paragraph, ""));
                } else {
                    self.focus(uid, cursor.saturating_sub(removed));
                }
            }
        }
        if !just_focused && self.pending.is_none() && !output.response.has_focus() {
            let over_menu = self.menu.as_ref().is_some_and(|m| {
                ui.input(|i| i.pointer.interact_pos())
                    .is_some_and(|p| m.rect.contains(p))
            });
            if over_menu {
                ui.memory_mut(|m| m.request_focus(id));
            } else if self.active == Some(uid) {
                self.active = None;
                self.menu = None;
            }
        }
        rect
    }

    fn block_ui(&mut self, ui: &mut Ui, c: &Colors, refs: &Refs, i: usize, width: f32, now: f64) -> Option<Target> {
        let (id, active) = (self.blocks[i].id, self.active == Some(self.blocks[i].id));
        ui.spacing_mut().item_spacing.y = 0.0;
        // Unsichtbare Blöcke nur als Platz führen: so bleiben auch sehr lange Seiten flüssig.
        if !active
            && self.pending.is_none_or(|p| p.0 != id)
            && let Some(&height) = self.heights.get(&id)
        {
            let place = Rect::from_min_size(ui.cursor().min, vec2(width, height));
            if !ui.clip_rect().expand(200.0).intersects(place) {
                ui.add_space(height);
                self.rects.push((id, place));
                return None;
            }
        }
        let outer = ui.cursor().min.y;
        let block = self.blocks[i].clone();
        let base = base_for(&block.kind, c);
        let indent = indent_level(&block.indent) as f32 * 26.0;
        let mut clicked = None;
        let mut focus_at = None;

        ui.spacing_mut().item_spacing.y = 0.0;
        let top = match block.kind {
            Kind::Heading(1) => 20.0,
            Kind::Heading(2) => 14.0,
            Kind::Heading(3) => 9.0,
            _ => 1.0,
        };
        ui.add_space(top);
        let start = ui.cursor().min;

        match &block.kind {
            Kind::Divider => {
                let (rect, _) = ui.allocate_exact_size(vec2(width, 17.0), Sense::hover());
                ui.painter()
                    .hline(rect.x_range(), rect.center().y, Stroke::new(1.0, c.border));
            }
            Kind::Code { .. } | Kind::Table | Kind::Callout if active => {
                let fill = if block.kind == Kind::Callout {
                    c.callout
                } else {
                    c.code_bg
                };
                egui::Frame::NONE
                    .fill(fill)
                    .corner_radius(8)
                    .inner_margin(14)
                    .show(ui, |ui| {
                        ui.set_width(width - 28.0);
                        self.edit_text(ui, c, i, base, width - 28.0, now);
                    });
                ui.add_space(2.0);
                ui.label(
                    egui::RichText::new(t().block_below)
                        .font(theme::regular(11.0))
                        .color(c.faint),
                );
            }
            Kind::Code { lang, .. } => {
                let response = egui::Frame::NONE
                    .fill(c.code_bg)
                    .corner_radius(8)
                    .inner_margin(14)
                    .show(ui, |ui| {
                        ui.set_width(width - 28.0);
                        if !lang.is_empty() {
                            ui.label(egui::RichText::new(lang).font(theme::regular(11.0)).color(c.faint));
                        }
                        let (_, at, _) = view_text(ui, c, refs, &block.text, base, width - 28.0);
                        focus_at = at;
                    });
                let _ = response;
            }
            Kind::Table => {
                if view_table(ui, c, &block.text, width).0 {
                    focus_at = Some(block.text.chars().count());
                }
            }
            Kind::Callout => {
                let parts = callout_parts(&block.text);
                let open = parts
                    .fold
                    .is_none_or(|default| default != self.flipped.contains(&block.id));
                let mut flip = false;
                let mut frame = egui::Frame::NONE;
                let pad = if parts.plain { 0.0 } else { 14.0 };
                if !parts.plain {
                    frame = frame.fill(c.callout).corner_radius(8).inner_margin(14);
                }
                let frame = frame.show(ui, |ui| {
                    ui.set_width(width - 2.0 * pad);
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        let mut inner = width - 2.0 * pad;
                        if !parts.plain {
                            ui.label(egui::RichText::new(parts.icon).font(theme::regular(18.0)));
                            ui.add_space(8.0);
                            inner -= 34.0;
                        }
                        if parts.fold.is_some() {
                            flip = triangle(ui, c, open, base.line);
                            inner -= 24.0;
                        }
                        ui.vertical(|ui| {
                            if !parts.title.is_empty() {
                                let mut b = base;
                                b.bold = !parts.plain;
                                clicked = view_text(ui, c, refs, &parts.title, b, inner).0;
                            }
                            if open {
                                for line in parts.body.lines() {
                                    let hit = view_text(ui, c, refs, line, base, inner).0;
                                    clicked = clicked.take().or(hit);
                                }
                            }
                        });
                    });
                });
                let response = ui.interact(frame.response.rect, Id::unique(("callout", block.id)), Sense::hover());
                if flip {
                    if !self.flipped.remove(&block.id) {
                        self.flipped.insert(block.id);
                    }
                    ui.ctx().request_repaint();
                } else if response.hovered() && clicked.is_none() && ui.input(|i| i.pointer.primary_clicked()) {
                    focus_at = Some(block.text.chars().count());
                }
            }
            Kind::Paragraph if !active && embed_target(&block.text).is_some() => {
                let name = embed_target(&block.text).unwrap_or_default();
                let (hit, inside) = view_embed(ui, c, refs, name, width);
                clicked = hit;
                if inside {
                    focus_at = Some(block.text.chars().count());
                }
            }
            _ => {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.add_space(indent);
                    let mut text_width = width - indent;
                    match &block.kind {
                        Kind::Bullet(_) => {
                            let (r, _) = ui.allocate_exact_size(vec2(24.0, base.line), Sense::hover());
                            let p = pos2(r.left() + 9.0, r.center().y);
                            if indent_level(&block.indent).is_multiple_of(2) {
                                ui.painter().circle_filled(p, 2.8, c.text);
                            } else {
                                ui.painter().circle_stroke(p, 2.8, Stroke::new(1.2, c.text));
                            }
                            text_width -= 24.0;
                        }
                        Kind::Numbered(n) => {
                            let (r, _) = ui.allocate_exact_size(vec2(26.0, base.line), Sense::hover());
                            ui.painter().text(
                                pos2(r.left() + 3.0, r.center().y),
                                Align2::LEFT_CENTER,
                                format!("{n}."),
                                theme::page(16.0, false),
                                c.text,
                            );
                            text_width -= 26.0;
                        }
                        Kind::Todo(done) => {
                            let (r, resp) = ui.allocate_exact_size(vec2(28.0, base.line), Sense::click());
                            let square = Rect::from_center_size(pos2(r.left() + 10.0, r.center().y), vec2(16.0, 16.0));
                            if *done {
                                ui.painter().rect_filled(square, 3, c.accent);
                                ui.painter().add(egui::Shape::line(
                                    vec![
                                        square.min + vec2(3.5, 8.0),
                                        square.min + vec2(6.8, 11.2),
                                        square.min + vec2(12.5, 4.8),
                                    ],
                                    Stroke::new(2.0, Color32::WHITE),
                                ));
                            } else {
                                if resp.hovered() {
                                    ui.painter().rect_filled(square, 3, c.hover);
                                }
                                ui.painter()
                                    .rect_stroke(square, 3, Stroke::new(1.5, c.muted), StrokeKind::Inside);
                            }
                            if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                self.blocks[i].kind = Kind::Todo(!done);
                                self.touch(now);
                            }
                            text_width -= 28.0;
                        }
                        Kind::Quote => {
                            ui.add_space(16.0);
                            text_width -= 16.0;
                        }
                        _ => {}
                    }
                    if active {
                        ui.vertical(|ui| {
                            ui.set_width(text_width);
                            self.edit_text(ui, c, i, base, text_width, now);
                        });
                    } else if block.kind == Kind::Paragraph && block.text.is_empty() {
                        let (_, resp) = ui.allocate_exact_size(vec2(text_width, 12.0), Sense::click());
                        if resp.on_hover_cursor(CursorIcon::Text).clicked() {
                            focus_at = Some(0);
                        }
                    } else {
                        let (hit, at, _) = view_text(ui, c, refs, &block.text, base, text_width);
                        clicked = hit;
                        focus_at = at;
                    }
                });
                if block.kind == Kind::Quote {
                    let end = ui.cursor().min.y;
                    ui.painter().vline(
                        start.x + indent + 2.0,
                        start.y + 2.0..=end - 2.0,
                        Stroke::new(3.0, c.text),
                    );
                }
                if matches!(block.kind, Kind::Heading(_)) {
                    ui.add_space(3.0);
                }
            }
        }
        if let Some(at) = focus_at
            && let Some(b) = self.blocks.get(i)
        {
            let id = b.id;
            self.focus(id, at);
            ui.ctx().request_repaint();
        }
        let rect = Rect::from_min_max(start, pos2(start.x + width, ui.cursor().min.y));
        self.rects.push((block.id, rect));
        self.heights.insert(block.id, ui.cursor().min.y - outer);
        clicked
    }

    fn handles(&mut self, ui: &mut Ui, c: &Colors, now: f64) {
        let pointer = ui.input(|i| i.pointer.hover_pos());
        let clip = ui.clip_rect();
        let hovered = pointer.filter(|p| clip.contains(*p)).and_then(|p| {
            self.rects
                .iter()
                .find(|(_, r)| p.y >= r.top() && p.y < r.bottom() && p.x > r.left() - 60.0 && p.x < r.right() + 20.0)
                .map(|(id, _)| *id)
        });
        let shown = self.handle_menu.map(|m| m.0).or(self.drag).or(hovered);
        if let Some((uid, rect)) = shown.and_then(|u| self.rects.iter().find(|r| r.0 == u).copied()) {
            let line = rect.height().min(34.0);
            let y = rect.top() + line / 2.0;
            let plus = Rect::from_center_size(pos2(rect.left() - 36.0, y), vec2(18.0, 22.0));
            let grip = Rect::from_center_size(pos2(rect.left() - 16.0, y), vec2(18.0, 22.0));
            let plus_resp = ui.interact(plus, Id::unique("block-plus"), Sense::click());
            let grip_resp = ui.interact(grip, Id::unique("block-grip"), Sense::click_and_drag());
            for (r, resp, icon) in [(plus, &plus_resp, Icon::Plus), (grip, &grip_resp, Icon::Handle)] {
                if resp.hovered() {
                    ui.painter().rect_filled(r, 4, c.hover);
                }
                ui::icon(
                    ui.painter(),
                    Rect::from_center_size(r.center(), vec2(14.0, 14.0)),
                    icon,
                    c.faint,
                );
            }
            if plus_resp.on_hover_text(t().insert_below).clicked()
                && let Some(i) = self.index(uid)
            {
                let empty = self.blocks[i].kind == Kind::Paragraph && self.blocks[i].text.is_empty();
                if empty {
                    self.blocks[i].text = "/".into();
                    self.focus(uid, 1);
                } else {
                    self.insert_after(i, Block::new(Kind::Paragraph, "/"));
                    if let Some((id, _)) = self.pending {
                        self.pending = Some((id, 1));
                    }
                }
                self.touch(now);
                let target = self.pending.map_or(uid, |p| p.0);
                self.menu = Some(Menu {
                    block: target,
                    start: 0,
                    query: String::new(),
                    link: false,
                    selected: 0,
                    rect: Rect::from_min_size(pos2(rect.left(), rect.bottom() + 28.0), vec2(0.0, 0.0)),
                });
                self.cursor = (1, 1);
            }
            if grip_resp.drag_started() {
                self.drag = Some(uid);
                self.handle_menu = None;
            }
            let grip_resp = grip_resp.on_hover_cursor(CursorIcon::Grab);
            if grip_resp.clicked() {
                self.handle_menu = Some((uid, grip.left_bottom(), true));
                self.active = None;
            }
        }
        if let Some(uid) = self.drag {
            if let Some(p) = pointer {
                let target = self
                    .rects
                    .iter()
                    .position(|(_, r)| p.y < r.center().y)
                    .unwrap_or(self.rects.len());
                let y = if target < self.rects.len() {
                    self.rects[target].1.top()
                } else {
                    self.rects.last().map_or(0.0, |r| r.1.bottom())
                };
                if let Some(first) = self.rects.first() {
                    ui.painter()
                        .hline(first.1.x_range(), y, Stroke::new(3.0, c.accent.gamma_multiply(0.6)));
                }
                ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                if ui.input(|i| i.pointer.any_released())
                    && let Some(from) = self.index(uid)
                {
                    let block = self.blocks.remove(from);
                    let to = if from < target { target - 1 } else { target };
                    self.blocks.insert(to.min(self.blocks.len()), block);
                    renumber(&mut self.blocks);
                    self.touch(now);
                }
            }
            if !ui.input(|i| i.pointer.any_down()) {
                self.drag = None;
            }
        }
        self.handle_menu_ui(ui, c, now);
    }

    fn handle_menu_ui(&mut self, ui: &mut Ui, c: &Colors, now: f64) {
        let Some((uid, at, fresh)) = self.handle_menu else {
            return;
        };
        let mut action = None;
        let area = egui::Area::new(Id::unique("handle-menu"))
            .order(egui::Order::Foreground)
            .fixed_pos(at)
            .constrain(true)
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_width(210.0);
                    let t = t();
                    for (label, what) in [
                        (t.delete, Action::Delete),
                        (t.duplicate, Action::Duplicate),
                        (t.move_up, Action::Up),
                        (t.move_down, Action::Down),
                    ] {
                        if ui::row(ui, c, None, None, label, false, 0.0).clicked() {
                            action = Some(what);
                        }
                    }
                    ui.separator();
                    ui.label(
                        egui::RichText::new(t.turn_into)
                            .font(theme::regular(11.0))
                            .color(c.faint),
                    );
                    for insert in Insert::ALL.iter().take(Insert::TURNABLE) {
                        let (label, _, icon) = insert.info(t);
                        if ui::row(ui, c, None, Some(icon), label, false, 0.0).clicked() {
                            action = Some(Action::Turn(*insert));
                        }
                    }
                });
            });
        let outside = !fresh && area.response.clicked_elsewhere();
        if let Some(m) = &mut self.handle_menu {
            m.2 = false;
        }
        if outside || ui.input(|i| i.key_pressed(Key::Escape)) {
            self.handle_menu = None;
        }
        let (Some(action), Some(i)) = (action, self.index(uid)) else {
            return;
        };
        self.handle_menu = None;
        self.touch(now);
        match action {
            Action::Delete => {
                self.blocks.remove(i);
                if self.blocks.is_empty() {
                    self.blocks.push(Block::new(Kind::Paragraph, ""));
                }
            }
            Action::Duplicate => {
                let mut copy = Block::new(self.blocks[i].kind.clone(), self.blocks[i].text.clone());
                copy.indent = self.blocks[i].indent.clone();
                self.blocks.insert(i + 1, copy);
            }
            Action::Up if i > 0 => self.blocks.swap(i, i - 1),
            Action::Down if i + 1 < self.blocks.len() => self.blocks.swap(i, i + 1),
            Action::Up | Action::Down => {}
            Action::Turn(insert) => {
                if self.blocks[i].kind != Kind::Divider {
                    let len = self.blocks[i].text.chars().count();
                    self.turn_into(i, insert, len);
                }
            }
        }
        renumber(&mut self.blocks);
    }

    fn command_menu_ui(&mut self, ui: &mut Ui, c: &Colors, pages: &[String], now: f64) {
        let Some(menu) = &self.menu else { return };
        if self.active != Some(menu.block) || menu.rect == Rect::NOTHING {
            return;
        }
        let items = Self::menu_items(menu, pages);
        if items.is_empty() {
            return;
        }
        let selected = menu.selected.min(items.len() - 1);
        let link = menu.link;
        let at = menu.rect.min;
        let screen = ui.ctx().content_rect();
        let height = (items.len() as f32 * 40.0 + 40.0).min(360.0);
        let at = if at.y + height > screen.bottom() {
            pos2(at.x, (at.y - height - 34.0).max(8.0))
        } else {
            at
        };
        let mut chosen = None;
        let area = egui::Area::new(Id::unique("command-menu"))
            .order(egui::Order::Foreground)
            .fixed_pos(at)
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_width(270.0);
                    ui.label(
                        egui::RichText::new(if link { t().link_menu } else { t().blocks_menu })
                            .font(theme::regular(11.0))
                            .color(c.faint),
                    );
                    egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                        for (k, Item { name, detail, icon, .. }) in items.iter().enumerate() {
                            let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::click());
                            if k == selected || resp.hovered() {
                                ui.painter().rect_filled(rect, 6, c.hover);
                            }
                            if k == selected {
                                ui.scroll_to_rect(rect, None);
                            }
                            let square = Rect::from_min_size(rect.min + vec2(5.0, 4.0), vec2(30.0, 30.0));
                            ui.painter()
                                .rect(square, 5, c.card, Stroke::new(1.0, c.border), StrokeKind::Inside);
                            ui.painter().text(
                                square.center(),
                                Align2::CENTER_CENTER,
                                *icon,
                                theme::regular(13.0),
                                c.muted,
                            );
                            let x = square.right() + 10.0;
                            let title_y = if detail.is_empty() {
                                rect.center().y
                            } else {
                                rect.top() + 12.0
                            };
                            ui::elided(
                                ui.painter(),
                                pos2(x, title_y),
                                Align2::LEFT_CENTER,
                                name,
                                theme::regular(14.0),
                                c.text,
                                rect.right() - x - 6.0,
                            );
                            if !detail.is_empty() {
                                ui.painter().text(
                                    pos2(x, rect.top() + 28.0),
                                    Align2::LEFT_CENTER,
                                    detail,
                                    theme::regular(11.0),
                                    c.faint,
                                );
                            }
                            if resp.clicked() {
                                chosen = Some(k);
                            }
                        }
                    });
                });
            });
        if let Some(m) = &mut self.menu {
            m.rect = area.response.rect.expand(2.0);
        }
        if let Some(k) = chosen {
            if let Some(m) = &mut self.menu {
                m.selected = k;
            }
            self.apply_menu(pages, now);
        }
    }

    /// Zeichnet die Seite; liefert einen angeklickten Link.
    pub fn show(&mut self, ui: &mut Ui, c: &Colors, width: f32, refs: &Refs) -> Option<Target> {
        let pages = refs.pages;
        let now = ui.input(|i| i.time);
        // Eingefügter Text von Windows brächte sonst unsichtbare Zeichen in die Datei.
        ui.input_mut(|i| {
            for event in &mut i.events {
                if let egui::Event::Paste(s)
                | egui::Event::Text(s)
                | egui::Event::Ime(egui::ImeEvent::Commit(s) | egui::ImeEvent::Preedit { text: s, .. }) = event
                    && s.contains('\r')
                {
                    *s = s.replace("\r\n", "\n").replace('\r', "\n");
                }
            }
        });
        if self.source_mode {
            let output = egui::TextEdit::multiline(&mut self.source)
                .font(theme::mono(13.5))
                .frame(egui::Frame::NONE)
                .desired_width(width)
                .desired_rows(24)
                .show(ui);
            if output.response.changed() {
                self.touch(now);
            }
            return None;
        }
        // Änderungen von außerhalb dieser Funktion (Eigenschaften) zuerst festhalten.
        self.remember_step(now);
        if !self.composing {
            self.step_history(ui, now);
        }
        self.keys(ui, pages, now);
        self.rects.clear();
        let look = (
            width.to_bits(),
            ui.ctx().pixels_per_point().to_bits(),
            self.rev * 8 + theme::page_font() as u64,
        );
        if look != self.heights_for {
            self.heights_for = look;
            self.heights.clear();
        }
        let mut clicked = None;
        let mut i = 0;
        while i < self.blocks.len() {
            let hit = self.block_ui(ui, c, refs, i, width, now);
            clicked = clicked.or(hit);
            i += 1;
        }
        // Klick unter den letzten Block schreibt weiter.
        let (_, below) = ui.allocate_exact_size(vec2(width, 80.0), Sense::click());
        if below.on_hover_cursor(CursorIcon::Text).clicked() {
            match self.blocks.last() {
                Some(b) if b.kind == Kind::Paragraph && b.text.is_empty() => {
                    let id = b.id;
                    self.focus(id, 0);
                }
                _ => {
                    let block = Block::new(Kind::Paragraph, "");
                    let id = block.id;
                    self.blocks.push(block);
                    self.focus(id, 0);
                    self.touch(now);
                }
            }
            ui.ctx().request_repaint();
        }
        self.handles(ui, c, now);
        self.command_menu_ui(ui, c, pages, now);
        self.remember_step(now);
        if self.pending.is_some() {
            ui.ctx().request_repaint();
        }
        clicked
    }
}

#[cfg(test)]
#[path = "editor_tests.rs"]
mod tests;
