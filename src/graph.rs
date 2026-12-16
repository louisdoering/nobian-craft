//! Netzansicht aller Verlinkungen (wie der Graph in Obsidian):
//! Filter, Farbgruppen, Darstellung, Kräfte, Umgebung einer Seite und Zeitraffer.

use crate::brain;
use crate::i18n::{self, Lang, fill, t};
use crate::settings::{ColorBy, GraphGroup, GraphOptions, Settings, Space};
use crate::theme::{self, Colors};
use crate::ui;
use crate::vault::{Page, Vault};
use egui::{Align2, Color32, CursorIcon, Id, Pos2, Rect, Sense, Shape, Stroke, Ui, Vec2, pos2, vec2};
use std::collections::{HashMap, HashSet, VecDeque};
use std::time::SystemTime;

// ------------------------------------------------------------------ Farben

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Paint {
    Palette(usize),
    Custom([u8; 3]),
    Grey,
}

/// Kräftige Farben: (auf hellem, auf dunklem Grund).
const PALETTE: [([u8; 3], [u8; 3]); 14] = [
    ([47, 128, 237], [96, 165, 250]),  // Blau
    ([235, 87, 87], [251, 113, 133]),  // Rot
    ([22, 163, 74], [74, 222, 128]),   // Grün
    ([242, 133, 40], [251, 166, 80]),  // Orange
    ([147, 71, 230], [192, 132, 252]), // Lila
    ([8, 165, 180], [45, 212, 215]),   // Türkis
    ([219, 39, 119], [244, 114, 182]), // Pink
    ([202, 150, 0], [250, 204, 80]),   // Gold
    ([79, 70, 229], [129, 140, 248]),  // Indigo
    ([101, 163, 13], [163, 230, 53]),  // Limette
    ([150, 90, 60], [205, 160, 125]),  // Braun
    ([80, 105, 135], [150, 180, 210]), // Schiefer
    ([175, 35, 175], [232, 121, 249]), // Magenta
    ([13, 115, 105], [94, 190, 170]),  // Petrol
];
/// Ordner bekommen andere Farben als die Arten der Erinnerungen, damit nichts doppelt ist.
const FOLDER_COLORS: [usize; 7] = [2, 8, 9, 10, 12, 11, 13];
const MEMORY_COLORS: [usize; 6] = [4, 6, 3, 1, 5, 7];

/// Farbvorschläge für neue Gruppen.
const GROUP_COLORS: [[u8; 3]; 8] = [
    [235, 87, 87],
    [242, 133, 40],
    [234, 190, 20],
    [34, 180, 90],
    [8, 165, 180],
    [47, 128, 237],
    [147, 71, 230],
    [219, 39, 119],
];

fn color(paint: Paint, c: &Colors) -> Color32 {
    let [r, g, b] = match paint {
        Paint::Palette(i) => {
            let (light, dark) = PALETTE[i % PALETTE.len()];
            if c.dark { dark } else { light }
        }
        Paint::Custom(rgb) => rgb,
        Paint::Grey => {
            if c.dark {
                [150, 150, 148]
            } else {
                [155, 154, 150]
            }
        }
    };
    Color32::from_rgb(r, g, b)
}

/// Passt eine Seite zur Suche? Alle Wörter müssen passen; `-wort` schließt aus,
/// `tag:x` bzw. `#x`, `path:x` und `file:x` wie in Obsidian.
fn matches(query: &str, name: &str, path: &str, text: &str, tags: &[String]) -> bool {
    query.split_whitespace().all(|term| {
        let term = term.to_lowercase();
        let (negated, term) = match term.strip_prefix('-') {
            Some(rest) if !rest.is_empty() => (true, rest.to_string()),
            _ => (false, term),
        };
        let tag = term
            .strip_prefix("tag:")
            .or_else(|| term.starts_with('#').then_some(term.as_str()));
        let hit = if let Some(tag) = tag {
            let tag = tag.trim_start_matches('#');
            !tag.is_empty() && tags.iter().any(|t| t.to_lowercase().starts_with(tag))
        } else if let Some(wanted) = term.strip_prefix("path:") {
            path.to_lowercase().contains(wanted)
        } else if let Some(wanted) = term.strip_prefix("file:") {
            name.to_lowercase().contains(wanted)
        } else {
            name.to_lowercase().contains(&term) || text.contains(&term)
        };
        hit != negated
    })
}

fn page_matches(query: &str, p: &Page) -> bool {
    matches(query, &p.name, &p.rel, &p.lower, &p.tags)
}

/// Die erste eigene Farbgruppe, zu der die Seite passt.
fn group_of<'a>(
    groups: &'a [GraphGroup],
    name: &str,
    path: &str,
    text: &str,
    tags: &[String],
) -> Option<&'a GraphGroup> {
    groups
        .iter()
        .find(|g| !g.query.trim().is_empty() && matches(&g.query, name, path, text, tags))
}

/// Farbe je Seite und die Legende dazu.
fn paints<'a>(pages: &[&'a Page], options: &GraphOptions) -> (HashMap<&'a str, Paint>, Vec<(Paint, String)>) {
    let mut map = HashMap::new();
    let mut legend: Vec<(Paint, String)> = Vec::new();
    let mut folders: Vec<&str> = pages
        .iter()
        .filter(|p| !brain::is_memory(p))
        .map(|p| p.folder.split('/').next().unwrap_or(""))
        .filter(|f| !f.is_empty())
        .collect();
    folders.sort_unstable();
    folders.dedup();
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for p in pages {
        for tag in &p.tags {
            *counts.entry(tag).or_default() += 1;
        }
    }
    let mut tags: Vec<(&str, usize)> = counts.into_iter().collect();
    tags.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));

    for &p in pages {
        let group = group_of(&options.groups, &p.name, &p.rel, &p.lower, &p.tags);
        let (paint, label) = if let Some(g) = group {
            (Paint::Custom(g.color), g.query.trim().to_string())
        } else {
            match options.color_by {
                ColorBy::Folder if brain::is_memory(p) => {
                    let kind = brain::type_info(brain::type_of(p));
                    let i = brain::TYPES.iter().position(|k| k.key == kind.key).unwrap_or(0);
                    (
                        Paint::Palette(MEMORY_COLORS[i % MEMORY_COLORS.len()]),
                        kind.label().0.to_string(),
                    )
                }
                ColorBy::Folder => match p.folder.split('/').next().unwrap_or("") {
                    "" => (Paint::Palette(0), t().pages.to_string()),
                    top => {
                        let i = folders.iter().position(|f| *f == top).unwrap_or(0);
                        (
                            Paint::Palette(FOLDER_COLORS[i % FOLDER_COLORS.len()]),
                            brain::folder_label(top),
                        )
                    }
                },
                ColorBy::Tag => match p
                    .tags
                    .iter()
                    .filter_map(|tag| tags.iter().position(|(name, _)| *name == tag.as_str()))
                    .min()
                {
                    Some(i) => (Paint::Palette(i), format!("#{}", tags[i].0)),
                    None => (Paint::Grey, t().no_tag.to_string()),
                },
                ColorBy::Links => {
                    let (paint, range) = match p.links.len() {
                        0 => (Paint::Grey, "0"),
                        1..=2 => (Paint::Palette(0), "1–2"),
                        3..=5 => (Paint::Palette(4), "3–5"),
                        _ => (Paint::Palette(3), "6+"),
                    };
                    (paint, fill(t().links_count, range))
                }
                // Wie in Obsidian ohne Gruppen: alles grau.
                ColorBy::None => (Paint::Grey, String::new()),
            }
        };
        if !label.is_empty() && !legend.iter().any(|entry| entry.1 == label) {
            legend.push((paint, label));
        }
        map.insert(p.rel.as_str(), paint);
    }
    (map, legend)
}

// ------------------------------------------------------------------ Netz

/// Was hinter einem angeklickten Punkt steckt.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Click {
    Page(String),
    Tag(String),
    /// Verlinkt, aber noch nicht geschrieben.
    Missing(String),
}

impl Click {
    fn key(&self) -> String {
        match self {
            Click::Page(rel) => rel.clone(),
            Click::Tag(name) => format!("#{name}"),
            Click::Missing(name) => format!("?{}", name.to_lowercase()),
        }
    }
}

struct Node {
    target: Click,
    name: String,
    paint: Paint,
    memory: bool,
    pos: Vec2,
    speed: Vec2,
    degree: usize,
    /// Rang im Zeitraffer (nach letzter Änderung).
    born: usize,
}

impl Node {
    fn new(target: Click, name: String, paint: Paint) -> Self {
        let memory = matches!(&target, Click::Page(rel) if rel.starts_with(brain::DIR));
        Node {
            target,
            name,
            paint,
            memory,
            pos: Vec2::ZERO,
            speed: Vec2::ZERO,
            degree: 0,
            born: 0,
        }
    }
}

struct Edge {
    a: usize,
    b: usize,
    /// Pfeil von a nach b bzw. zurück.
    forward: bool,
    back: bool,
}

/// Wovon der Aufbau abhängt; ändert sich etwas, wird neu aufgebaut.
#[derive(PartialEq, Clone)]
struct Wanted {
    stamp: u64,
    space: Space,
    brain: bool,
    lang: Lang,
    tags: bool,
    unresolved: bool,
    orphans: bool,
    color_by: ColorBy,
    groups: Vec<GraphGroup>,
    search: String,
    around: Option<(String, u8)>,
}

#[derive(Default)]
pub struct Graph {
    nodes: Vec<Node>,
    edges: Vec<Edge>,
    legend: Vec<(Paint, String)>,
    pan: Vec2,
    zoom: f32,
    heat: f32,
    dragged: Option<usize>,
    fit: bool,
    built: Option<Wanted>,
    forces: [f32; 4],
    /// Zuletzt berührter Punkt, damit das Hervorheben weich ausblendet.
    focus: Option<usize>,
    animation: Option<f64>,
    search: String,
    around: Option<String>,
    depth: u8,
    panel: bool,
    panel_height: f32,
    menu_node: Option<usize>,
    unsaved: bool,
}

impl Graph {
    /// Ordnet das Netz neu an; Suche und offene Leiste bleiben.
    pub fn reset(&mut self) {
        *self = Graph {
            search: std::mem::take(&mut self.search),
            panel: self.panel,
            panel_height: self.panel_height,
            unsaved: self.unsaved,
            ..Graph::default()
        };
    }

    /// Nur für Bildschirmfotos: Einstellungen aufgeklappt zeigen.
    pub fn open_panel(&mut self) {
        self.panel = true;
    }

    /// Übernimmt Seiten und Links; bekannte Punkte behalten ihren Platz.
    fn rebuild(&mut self, vault: &Vault, settings: &Settings) {
        let options = &settings.graph;
        let old: HashMap<String, Vec2> = self.nodes.drain(..).map(|n| (n.target.key(), n.pos)).collect();
        self.edges.clear();
        self.dragged = None;
        self.focus = None;
        self.menu_node = None;
        self.animation = None;

        let visible: Vec<&Page> = vault.pages.iter().filter(|p| brain::visible(p, settings)).collect();
        let (paint, legend) = paints(&visible, options);
        self.legend = legend;

        let mut nodes: Vec<(Node, SystemTime)> = Vec::new();
        let mut index: HashMap<String, usize> = HashMap::new();
        for &p in visible.iter().filter(|p| page_matches(&self.search, p)) {
            index.insert(p.rel.clone(), nodes.len());
            let paint = paint.get(p.rel.as_str()).copied().unwrap_or(Paint::Grey);
            nodes.push((Node::new(Click::Page(p.rel.clone()), p.name.clone(), paint), p.modified));
        }

        let mut edges: Vec<Edge> = Vec::new();
        let mut seen: HashMap<(usize, usize), usize> = HashMap::new();
        let mut connect = |from: usize, to: usize, edges: &mut Vec<Edge>| {
            if from == to {
                return;
            }
            let key = (from.min(to), from.max(to));
            let i = *seen.entry(key).or_insert_with(|| {
                edges.push(Edge {
                    a: key.0,
                    b: key.1,
                    forward: false,
                    back: false,
                });
                edges.len() - 1
            });
            if from == key.0 {
                edges[i].forward = true;
            } else {
                edges[i].back = true;
            }
        };
        for &p in &visible {
            let Some(&a) = index.get(&p.rel) else { continue };
            for link in &p.links {
                match vault.resolve(link) {
                    Some(j) => {
                        if let Some(&b) = index.get(&vault.pages[j].rel) {
                            connect(a, b, &mut edges);
                        }
                    }
                    None if options.unresolved => {
                        let target = Click::Missing(link.clone());
                        let b = *index.entry(target.key()).or_insert_with(|| {
                            nodes.push((Node::new(target.clone(), link.clone(), Paint::Grey), p.modified));
                            nodes.len() - 1
                        });
                        nodes[b].1 = nodes[b].1.min(p.modified);
                        connect(a, b, &mut edges);
                    }
                    None => {}
                }
            }
            if options.tags {
                for tag in &p.tags {
                    let target = Click::Tag(tag.clone());
                    let b = *index.entry(target.key()).or_insert_with(|| {
                        let name = format!("#{tag}");
                        let group = group_of(&options.groups, &name, "", "", std::slice::from_ref(tag));
                        let paint = group.map_or(Paint::Palette(2), |g| Paint::Custom(g.color));
                        nodes.push((Node::new(target.clone(), name, paint), p.modified));
                        nodes.len() - 1
                    });
                    nodes[b].1 = nodes[b].1.min(p.modified);
                    connect(a, b, &mut edges);
                }
            }
        }

        // Verwaiste ausblenden und auf die Umgebung einer Seite einschränken.
        let mut near: Vec<Vec<usize>> = vec![Vec::new(); nodes.len()];
        for e in &edges {
            near[e.a].push(e.b);
            near[e.b].push(e.a);
        }
        let mut keep: Vec<bool> = near.iter().map(|n| options.orphans || !n.is_empty()).collect();
        match self.around.as_ref().and_then(|key| index.get(key).copied()) {
            Some(start) => {
                let mut steps = vec![u8::MAX; nodes.len()];
                steps[start] = 0;
                let mut queue = VecDeque::from([start]);
                while let Some(i) = queue.pop_front() {
                    for &j in &near[i] {
                        if steps[j] == u8::MAX && steps[i] < self.depth {
                            steps[j] = steps[i] + 1;
                            queue.push_back(j);
                        }
                    }
                }
                for (k, s) in keep.iter_mut().zip(&steps) {
                    *k = *s != u8::MAX;
                }
            }
            // Die Seite in der Mitte gibt es nicht mehr.
            None => self.around = None,
        }

        let mut new_index = vec![usize::MAX; nodes.len()];
        let mut times = Vec::new();
        for (i, (mut n, time)) in nodes.into_iter().enumerate() {
            if !keep[i] {
                continue;
            }
            let k = self.nodes.len();
            new_index[i] = k;
            // Start auf einer Spirale, damit nichts übereinander liegt.
            let a = k as f32 * 2.399;
            n.pos = old
                .get(&n.target.key())
                .copied()
                .unwrap_or(vec2(a.cos(), a.sin()) * (30.0 * (k as f32 + 1.0).sqrt()));
            times.push((time, !matches!(n.target, Click::Page(_)), k));
            self.nodes.push(n);
        }
        times.sort();
        for (rank, (_, _, k)) in times.into_iter().enumerate() {
            self.nodes[k].born = rank;
        }
        for mut e in edges {
            let (a, b) = (new_index[e.a], new_index[e.b]);
            if a != usize::MAX && b != usize::MAX {
                (e.a, e.b) = (a, b);
                self.nodes[a].degree += 1;
                self.nodes[b].degree += 1;
                self.edges.push(e);
            }
        }
        self.heat = 1.0;
    }

    fn step(&mut self, options: &GraphOptions, shown: usize) {
        let n = self.nodes.len();
        let mut force = vec![Vec2::ZERO; n];
        let repel = 2600.0 * options.repel;
        for a in 0..n {
            if self.nodes[a].born >= shown {
                continue;
            }
            for b in a + 1..n {
                if self.nodes[b].born >= shown {
                    continue;
                }
                let mut d = self.nodes[a].pos - self.nodes[b].pos;
                if d.length_sq() < 0.01 {
                    d = vec2(0.1 * (a as f32 + 1.0), 0.1);
                }
                let sq = d.length_sq().max(100.0);
                if sq < 250_000.0 {
                    let f = d * (repel / (sq * d.length().max(1.0) / 30.0));
                    force[a] += f;
                    force[b] -= f;
                }
            }
        }
        for e in &self.edges {
            if self.nodes[e.a].born >= shown || self.nodes[e.b].born >= shown {
                continue;
            }
            let d = self.nodes[e.b].pos - self.nodes[e.a].pos;
            let f = d.normalized() * (d.length() - options.distance) * 0.02 * options.link_force;
            force[e.a] += f;
            force[e.b] -= f;
        }
        for (i, node) in self.nodes.iter_mut().enumerate() {
            let f = force[i] - node.pos * (0.006 * options.center);
            node.speed = (node.speed + f) * 0.72;
            if node.speed.length() > 14.0 {
                node.speed = node.speed.normalized() * 14.0;
            }
            if self.dragged != Some(i) && node.born < shown {
                node.pos += node.speed * self.heat.max(0.15);
            }
        }
        self.heat *= 0.99;
    }

    /// Passt Ausschnitt und Vergrößerung an die Fläche an; neben der offenen Leiste.
    fn fit_to(&mut self, rect: Rect) {
        let Some(first) = self.nodes.first() else { return };
        let (mut min, mut max) = (first.pos, first.pos);
        for n in &self.nodes {
            min = min.min(n.pos);
            max = max.max(n.pos);
        }
        let right = if self.panel && rect.width() > 700.0 { 290.0 } else { 0.0 };
        let size = (max - min).max(vec2(200.0, 200.0));
        self.zoom = ((rect.width() - right - 160.0) / size.x)
            .min((rect.height() - 140.0) / size.y)
            .clamp(0.2, 1.6);
        self.pan = -(min + max) / 2.0 * self.zoom - vec2(right / 2.0, 0.0);
    }

    /// Zeichnet das Netz; liefert den Klick und ob Einstellungen zu speichern sind.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        base: &Colors,
        vault: &Vault,
        stamp: u64,
        settings: &mut Settings,
    ) -> (Option<Click>, bool) {
        let night = theme::colors(true);
        let c = if settings.graph.dark_background { &night } else { base };
        if self.depth == 0 {
            self.depth = 1;
        }
        let options = &settings.graph;
        let wanted = Wanted {
            stamp,
            space: settings.space,
            brain: settings.brain,
            lang: i18n::lang(),
            tags: options.tags,
            unresolved: options.unresolved,
            orphans: options.orphans,
            color_by: options.color_by,
            groups: options.groups.clone(),
            search: self.search.clone(),
            around: self.around.clone().map(|a| (a, self.depth)),
        };
        if self.built.as_ref() != Some(&wanted) {
            // Neu passend rücken beim ersten Mal und beim Wechsel der Umgebung.
            self.fit |= self.built.as_ref().is_none_or(|b| b.around != wanted.around);
            self.built = Some(wanted);
            self.rebuild(vault, settings);
        }
        let options = settings.graph.clone();
        let forces = [options.center, options.repel, options.link_force, options.distance];
        if self.forces != forces {
            self.forces = forces;
            self.heat = 1.0;
        }
        if self.zoom == 0.0 {
            self.zoom = 1.0;
        }

        let (rect, response) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        ui.painter().rect_filled(rect, 0, c.bg);
        let panel = Rect::from_min_size(
            pos2(rect.right() - 288.0, rect.top() + 46.0),
            vec2(276.0, self.panel_height.min(rect.height() - 76.0)),
        );
        if self.fit && !self.nodes.is_empty() {
            self.fit = false;
            // Vorab rechnen, damit das Netz sofort ruhig aussieht; große Netze kürzer.
            let rounds = match self.nodes.len() {
                0..300 => 220,
                300..900 => 70,
                900..2500 => 20,
                _ => 4,
            };
            for _ in 0..rounds {
                self.step(&options, usize::MAX);
            }
            self.fit_to(rect);
        }

        // Zeitraffer: Punkte erscheinen in der Reihenfolge ihrer letzten Änderung.
        let now = ui.input(|i| i.time);
        let mut shown = usize::MAX;
        if let Some(start) = self.animation {
            let total = (self.nodes.len() as f64 * 0.12).clamp(2.5, 9.0);
            let part = ((now - start) / total).max(0.0);
            if part >= 1.0 {
                self.animation = None;
            } else {
                shown = (part * self.nodes.len() as f64) as usize + 1;
                self.heat = self.heat.max(0.5);
                ui.ctx().request_repaint();
            }
        }
        if self.heat > 0.02 {
            self.step(&options, shown);
            ui.ctx().request_repaint();
        }

        let panel_open = self.panel;
        let over_panel = |p: Pos2| panel_open && panel.contains(p);
        let pointer = response.hover_pos().filter(|p| !over_panel(*p));
        if let Some(p) = pointer {
            let (scroll, pinch) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
            let factor = pinch * (scroll * 0.003).exp();
            if factor != 1.0 {
                let new = (self.zoom * factor).clamp(0.2, 4.0);
                let at = p - rect.center() - self.pan;
                self.pan -= at * (new / self.zoom - 1.0);
                self.zoom = new;
            }
        }
        let center = rect.center() + self.pan;
        let zoom = self.zoom;
        let screen = |v: Vec2| -> Pos2 { center + v * zoom };
        let radius = |n: &Node| {
            let small = if matches!(n.target, Click::Page(_)) { 1.0 } else { 0.75 };
            (4.5 + (n.degree as f32).sqrt() * 2.3) * small * options.node_size * zoom.sqrt()
        };
        let under = |p: Pos2, nodes: &[Node]| {
            nodes
                .iter()
                .rposition(|n| n.born < shown && screen(n.pos).distance(p) <= radius(n) + 4.0)
        };
        let hovered = self
            .dragged
            .filter(|i| *i < self.nodes.len())
            .or_else(|| pointer.and_then(|p| under(p, &self.nodes)));
        if hovered.is_some() {
            self.focus = hovered;
        }
        let strength = ui
            .ctx()
            .animate_bool_with_time(Id::unique("graph-focus"), hovered.is_some(), 0.18);
        let focus = self.focus.filter(|f| strength > 0.0 && *f < self.nodes.len());
        let mut near = vec![focus.is_none(); self.nodes.len()];
        if let Some(h) = focus {
            near[h] = true;
            for e in &self.edges {
                if e.a == h {
                    near[e.b] = true;
                } else if e.b == h {
                    near[e.a] = true;
                }
            }
        }
        let dim = 1.0 - 0.86 * strength;

        let painter = ui.painter_at(rect);
        // "Grau" ohne eigene Gruppen sieht aus wie Obsidian im Auslieferungszustand.
        let plain = options.color_by == ColorBy::None && options.groups.is_empty();
        for e in &self.edges {
            let (a, b) = (&self.nodes[e.a], &self.nodes[e.b]);
            if a.born >= shown || b.born >= shown {
                continue;
            }
            let lit = focus.is_some_and(|h| h == e.a || h == e.b);
            let alpha = if lit {
                0.45 + 0.55 * strength
            } else if focus.is_some() {
                0.45 * dim
            } else {
                0.45
            };
            let width = options.link_width * if lit { 1.0 + 0.8 * strength } else { 1.0 } * 1.2;
            let (from, to) = (screen(a.pos), screen(b.pos));
            let middle = from + (to - from) * 0.5;
            // Jede Hälfte in der Farbe ihres Punktes: so entsteht ein Verlauf.
            let tint = |n: &Node| {
                let base = match (plain, lit) {
                    (true, true) => c.accent,
                    (true, false) => color(Paint::Grey, c),
                    _ => color(n.paint, c),
                };
                base.gamma_multiply(alpha)
            };
            painter.line_segment([from, middle], Stroke::new(width, tint(a)));
            painter.line_segment([middle, to], Stroke::new(width, tint(b)));
            if options.arrows {
                let along = (to - from).normalized();
                let across = vec2(-along.y, along.x);
                let size = (4.0 + options.link_width * 1.6) * zoom.sqrt();
                let arrow = |at: Pos2, dir: Vec2, fill: Color32| {
                    painter.add(Shape::convex_polygon(
                        vec![
                            at,
                            at - dir * size + across * size * 0.55,
                            at - dir * size - across * size * 0.55,
                        ],
                        fill,
                        Stroke::NONE,
                    ));
                };
                if e.forward {
                    arrow(to - along * (radius(b) + 1.5), along, tint(b));
                }
                if e.back {
                    arrow(from + along * (radius(a) + 1.5), -along, tint(a));
                }
            }
        }
        for (i, n) in self.nodes.iter().enumerate() {
            if n.born >= shown {
                continue;
            }
            let p = screen(n.pos);
            let r = radius(n);
            let alpha = if near[i] { 1.0 } else { dim };
            let paint = if plain && n.memory { c.accent } else { color(n.paint, c) };
            if matches!(n.target, Click::Missing(_)) {
                painter.circle(p, r, c.bg, Stroke::new(1.3, paint.gamma_multiply(alpha)));
            } else {
                // Weicher Schein um den Punkt.
                if near[i] && !plain {
                    painter.circle_filled(p, r * 2.3, paint.gamma_multiply(0.07));
                    painter.circle_filled(p, r * 1.55, paint.gamma_multiply(0.14));
                }
                painter.circle_filled(p, r, paint.gamma_multiply(alpha));
            }
            if hovered == Some(i) {
                painter.circle_stroke(p, r + 3.0, Stroke::new(1.8, paint));
            }
            // Namen blenden beim Vergrößern weich ein.
            let mut label = ((zoom - options.text_fade) / 0.25 + 1.0).clamp(0.0, 1.0);
            if focus.is_some() {
                if near[i] {
                    label = label.max(strength);
                } else {
                    label *= dim;
                }
            }
            if label > 0.02 {
                let text = if focus == Some(i) { c.text } else { c.muted };
                painter.text(
                    pos2(p.x, p.y + r + 4.0),
                    Align2::CENTER_TOP,
                    brain::clip(&n.name, 30),
                    theme::regular(12.0),
                    text.gamma_multiply(label),
                );
            }
        }
        if self.nodes.is_empty() {
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                t().no_matches,
                theme::regular(14.0),
                c.faint,
            );
        }

        let mut click = None;
        if response.drag_started() {
            let start = ui.input(|i| i.pointer.press_origin()).filter(|p| !over_panel(*p));
            self.dragged = start.and_then(|p| under(p, &self.nodes));
        }
        if response.dragged() {
            match self.dragged {
                Some(i) if i < self.nodes.len() => {
                    self.nodes[i].pos += response.drag_delta() / zoom;
                    self.heat = self.heat.max(0.4);
                }
                _ => self.pan += response.drag_delta(),
            }
        }
        if response.drag_stopped() {
            self.dragged = None;
        }
        if response.clicked() && pointer.is_some() {
            click = hovered.map(|i| self.nodes[i].target.clone());
        }
        if response.secondary_clicked() {
            self.menu_node = pointer.and_then(|p| under(p, &self.nodes));
        }
        let mut around = None;
        if let Some(n) = self.menu_node.and_then(|i| self.nodes.get(i)) {
            let target = n.target.clone();
            response.context_menu(|ui| {
                if ui.button(t().open_page).clicked() {
                    click = Some(target.clone());
                    ui.close();
                }
                if ui.button(t().show_around).clicked() {
                    around = Some(target.key());
                    ui.close();
                }
            });
        }
        if around.is_some() {
            self.around = around;
            self.panel = true;
        }
        if hovered.is_some() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }

        self.legend_ui(ui, c, rect);
        self.buttons_ui(ui, c, rect, now);
        if self.panel {
            self.panel_ui(ui, c, rect, settings);
        }
        // Regler erst beim Loslassen speichern.
        let save = self.unsaved && !ui.input(|i| i.pointer.any_down());
        if save {
            self.unsaved = false;
        }
        (click, save)
    }

    fn legend_ui(&self, ui: &mut Ui, c: &Colors, rect: Rect) {
        let count = fill(&fill(t().graph_count, self.nodes.len()), self.edges.len());
        let painter = ui.painter_at(rect);
        painter.text(
            rect.right_bottom() - vec2(14.0, 10.0),
            Align2::RIGHT_BOTTOM,
            count,
            theme::regular(11.5),
            c.faint,
        );
        let fits = ((rect.height() - 120.0) / 19.0).max(0.0) as usize;
        let rows: Vec<&(Paint, String)> = self.legend.iter().take(fits.min(10)).collect();
        if rows.is_empty() {
            return;
        }
        let galleys: Vec<_> = rows
            .iter()
            .map(|(_, label)| painter.layout_no_wrap(brain::clip(label, 26), theme::regular(12.0), c.muted))
            .collect();
        let width = galleys.iter().map(|g| g.size().x).fold(0.0, f32::max) + 36.0;
        let height = rows.len() as f32 * 19.0 + 12.0;
        let card = Rect::from_min_size(
            pos2(rect.left() + 12.0, rect.bottom() - height - 12.0),
            vec2(width, height),
        );
        painter.rect(card, 8, c.card, Stroke::new(1.0, c.border), egui::StrokeKind::Inside);
        for (k, ((paint, _), galley)) in rows.into_iter().zip(galleys).enumerate() {
            let y = card.top() + 15.5 + k as f32 * 19.0;
            painter.circle_filled(pos2(card.left() + 14.0, y), 4.5, color(*paint, c));
            painter.galley(pos2(card.left() + 25.0, y - galley.size().y / 2.0), galley, c.muted);
        }
    }

    fn buttons_ui(&mut self, ui: &mut Ui, c: &Colors, rect: Rect, now: f64) {
        let bar = Rect::from_min_max(
            pos2(rect.left() + 12.0, rect.top() + 8.0),
            pos2(rect.right() - 12.0, rect.top() + 40.0),
        );
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(bar)
                .layout(egui::Layout::right_to_left(egui::Align::Center)),
        );
        let ui = &mut child;
        ui.spacing_mut().item_spacing.x = 4.0;
        let button = |ui: &mut Ui, label: &str, on: bool| {
            ui.add(
                egui::Button::new(egui::RichText::new(label).font(theme::regular(12.5)).color(c.text))
                    .fill(if on { c.active } else { c.card })
                    .stroke(Stroke::new(1.0, c.border))
                    .corner_radius(6)
                    .min_size(vec2(28.0, 26.0)),
            )
        };
        if button(ui, t().graph_settings, self.panel).clicked() {
            self.panel = !self.panel;
        }
        if button(ui, t().animate, self.animation.is_some()).clicked() {
            self.animation = if self.animation.is_some() { None } else { Some(now) };
            ui.ctx().request_repaint();
        }
        if button(ui, t().fit_view, false).clicked() {
            self.fit_to(rect);
        }
        for (label, factor) in [("+", 1.25), ("−", 0.8)] {
            if button(ui, label, false).clicked() {
                let new = (self.zoom * factor).clamp(0.2, 4.0);
                self.pan *= new / self.zoom;
                self.zoom = new;
            }
        }
    }

    /// Die Leiste rechts: Filter, Farben, Darstellung und Kräfte.
    fn panel_ui(&mut self, ui: &mut Ui, c: &Colors, rect: Rect, settings: &mut Settings) {
        let t = t();
        let area = Rect::from_min_max(
            pos2((rect.right() - 288.0).max(rect.left() + 8.0), rect.top() + 46.0),
            pos2(rect.right() - 12.0, rect.bottom() - 30.0),
        );
        let background = Rect::from_min_size(area.min, vec2(area.width(), self.panel_height.min(area.height())));
        // Fängt Klicks ab, damit sie nicht im Netz darunter landen.
        ui.interact(background, Id::unique("graph-panel"), Sense::click_and_drag());
        ui.painter().rect(
            background,
            10,
            c.card,
            Stroke::new(1.0, c.border),
            egui::StrokeKind::Inside,
        );
        let before = settings.graph.clone();
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area.shrink(12.0)));
        let ui = &mut child;
        // Beim Nachthintergrund in einer hellen App bleiben die Felder lesbar.
        if c.dark {
            ui.visuals_mut().override_text_color = Some(c.text);
            ui.visuals_mut().text_edit_bg_color = Some(c.bg);
            let widgets = &mut ui.visuals_mut().widgets;
            widgets.noninteractive.bg_stroke = Stroke::new(1.0, c.border);
            for widget in [
                &mut widgets.inactive,
                &mut widgets.hovered,
                &mut widgets.active,
                &mut widgets.open,
            ] {
                widget.weak_bg_fill = c.code_bg;
                widget.bg_fill = c.border;
                widget.bg_stroke = Stroke::new(1.0, c.border);
                widget.fg_stroke = Stroke::new(1.0, c.muted);
            }
        }
        let output = egui::ScrollArea::vertical().id_salt("graph-options").show(ui, |ui| {
            ui.set_width(area.width() - 24.0);
            ui.spacing_mut().item_spacing.y = 6.0;
            let g = &mut settings.graph;
            let heading = |ui: &mut Ui, label: &str| {
                ui.label(egui::RichText::new(label).font(theme::bold(12.0)).color(c.faint));
            };
            let toggle = |ui: &mut Ui, label: &str, on: &mut bool| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(label).font(theme::regular(13.0)).color(c.text));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui::switch(ui, c, *on).clicked() {
                            *on = !*on;
                        }
                    });
                });
            };
            let slider = |ui: &mut Ui, label: &str, value: &mut f32, range: std::ops::RangeInclusive<f32>| {
                ui.label(egui::RichText::new(label).font(theme::regular(12.5)).color(c.muted));
                ui.spacing_mut().slider_width = ui.available_width() - 8.0;
                ui.add(egui::Slider::new(value, range).show_value(false));
            };

            heading(ui, t.filters);
            ui.add(
                egui::TextEdit::singleline(&mut self.search)
                    .hint_text(t.graph_search)
                    .desired_width(f32::INFINITY),
            );
            toggle(ui, t.show_tags, &mut g.tags);
            let mut existing = !g.unresolved;
            toggle(ui, t.existing_only, &mut existing);
            g.unresolved = !existing;
            toggle(ui, t.show_orphans, &mut g.orphans);
            if let Some(around) = self.around.clone() {
                let name = around.trim_start_matches(['#', '?']);
                let name = name.rsplit('/').next().unwrap_or(name).trim_end_matches(".md");
                ui.label(
                    egui::RichText::new(fill(t.around, name))
                        .font(theme::regular(12.5))
                        .color(c.accent),
                );
                ui.label(egui::RichText::new(t.depth).font(theme::regular(12.5)).color(c.muted));
                ui.spacing_mut().slider_width = ui.available_width() - 48.0;
                ui.add(egui::Slider::new(&mut self.depth, 1..=4));
                if ui.button(t.show_all).clicked() {
                    self.around = None;
                }
            }

            ui.separator();
            heading(ui, t.colors);
            let modes = [
                (ColorBy::Folder, t.by_folder),
                (ColorBy::Tag, t.by_tag),
                (ColorBy::Links, t.by_links),
                (ColorBy::None, t.by_none),
            ];
            let current = modes.iter().find(|m| m.0 == g.color_by).map_or("", |m| m.1);
            egui::ComboBox::from_id_salt("graph-color")
                .selected_text(current)
                .width(ui.available_width())
                .show_ui(ui, |ui| {
                    for (value, label) in modes {
                        ui.selectable_value(&mut g.color_by, value, label);
                    }
                });
            let mut remove = None;
            for (i, group) in g.groups.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.color_edit_button_srgb(&mut group.color);
                    ui.add(
                        egui::TextEdit::singleline(&mut group.query)
                            .id_salt(("graph-group", i))
                            .hint_text("tag:idea  path:…")
                            .desired_width(ui.available_width() - 34.0),
                    );
                    if ui.button("×").on_hover_text(t.delete).clicked() {
                        remove = Some(i);
                    }
                });
            }
            if let Some(i) = remove {
                g.groups.remove(i);
            }
            if ui.button(t.new_group).clicked() {
                let color = GROUP_COLORS[g.groups.len() % GROUP_COLORS.len()];
                g.groups.push(GraphGroup {
                    query: String::new(),
                    color,
                });
            }

            ui.separator();
            egui::CollapsingHeader::new(t.display)
                .id_salt("graph-display")
                .show(ui, |ui| {
                    toggle(ui, t.arrows, &mut g.arrows);
                    toggle(ui, t.dark_background, &mut g.dark_background);
                    slider(ui, t.text_fade, &mut g.text_fade, 0.2..=2.5);
                    slider(ui, t.node_size, &mut g.node_size, 0.5..=2.5);
                    slider(ui, t.link_width, &mut g.link_width, 0.3..=3.0);
                });
            egui::CollapsingHeader::new(t.forces)
                .id_salt("graph-forces")
                .show(ui, |ui| {
                    slider(ui, t.center_force, &mut g.center, 0.0..=3.0);
                    slider(ui, t.repel_force, &mut g.repel, 0.0..=4.0);
                    slider(ui, t.link_force, &mut g.link_force, 0.0..=3.0);
                    slider(ui, t.link_distance, &mut g.distance, 30.0..=300.0);
                });
            if ui.button(t.restore_defaults).clicked() {
                *g = GraphOptions {
                    groups: std::mem::take(&mut g.groups),
                    ..GraphOptions::default()
                };
            }
        });
        let height = output.content_size.y + 24.0;
        if (height - self.panel_height).abs() > 0.5 {
            self.panel_height = height;
            ui.ctx().request_repaint();
        }
        if settings.graph != before {
            self.unsaved = true;
            ui.ctx().request_repaint();
        }
    }
}

// ------------------------------------------------------------------ Lokales Netz

/// Kleines Netz um eine Seite für die Seitenleiste; liefert die angeklickte Seite.
pub fn local(
    ui: &mut Ui,
    c: &Colors,
    vault: &Vault,
    settings: &Settings,
    rel: &str,
    height: f32,
    depth: u8,
) -> Option<String> {
    let start = vault.page(rel)?;
    let other = Settings {
        space: Space::All,
        ..settings.clone()
    };
    let visible: Vec<&Page> = vault
        .pages
        .iter()
        .filter(|p| p.rel == rel || brain::visible(p, &other))
        .collect();
    let (paint, _) = paints(&visible, &settings.graph);
    let neighbours = |of: &str| -> Vec<&str> {
        let out = vault
            .page(of)
            .into_iter()
            .flat_map(|p| &p.links)
            .filter_map(|l| vault.resolve(l))
            .map(|i| &vault.pages[i]);
        out.chain(vault.backlinks(of).into_iter().map(|(i, _)| &vault.pages[i]))
            .filter(|p| brain::visible(p, &other))
            .map(|p| p.rel.as_str())
            .collect()
    };
    // (Seite, Ring, Punkt, von dem aus sie erreicht wird)
    let mut shown: Vec<(&str, u8, usize)> = vec![(start.rel.as_str(), 0, 0)];
    let mut known: HashSet<&str> = HashSet::from([start.rel.as_str()]);
    let mut i = 0;
    while i < shown.len() && shown.len() < 25 {
        let (page, ring, _) = shown[i];
        if ring < depth {
            for next in neighbours(page) {
                if shown.len() < if ring == 0 { 13 } else { 25 } && known.insert(next) {
                    shown.push((next, ring + 1, i));
                }
            }
        }
        i += 1;
    }

    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    ui.painter()
        .rect_stroke(rect, 8, Stroke::new(1.0, c.border), egui::StrokeKind::Inside);
    let painter = ui.painter_at(rect);
    let center = rect.center();
    let rings = shown.iter().map(|s| s.1).max().unwrap_or(1).max(1);
    let count = |ring: u8| shown.iter().filter(|s| s.1 == ring).count().max(1);
    let mut placed = [0usize; 3];
    let places: Vec<Pos2> = shown
        .iter()
        .map(|&(_, ring, _)| {
            if ring == 0 {
                return center;
            }
            let slot = &mut placed[usize::from(ring.min(2))];
            let a = *slot as f32 / count(ring) as f32 * std::f32::consts::TAU - 0.4 + f32::from(ring) * 0.5;
            *slot += 1;
            let part = if rings == 1 || ring >= 2 { 1.0 } else { 0.55 };
            center + vec2(a.cos() * rect.width() * 0.36, a.sin() * rect.height() * 0.36) * part
        })
        .collect();
    let paint_of = |rel: &str| color(paint.get(rel).copied().unwrap_or(Paint::Grey), c);
    for (k, &(page, ring, from)) in shown.iter().enumerate().skip(1) {
        let fade = if ring == 1 { 0.45 } else { 0.25 };
        painter.line_segment(
            [places[from], places[k]],
            Stroke::new(1.2, paint_of(page).gamma_multiply(fade)),
        );
    }
    let pointer = response.hover_pos();
    let mut hit = None;
    for (k, &(page, ring, _)) in shown.iter().enumerate() {
        let at = places[k];
        let hot = k > 0 && pointer.is_some_and(|p| p.distance(at) < 12.0);
        if hot {
            hit = Some(page.to_string());
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let r = match ring {
            0 => 7.5,
            1 => 5.5,
            _ => 3.8,
        };
        painter.circle_filled(at, r * 1.8, paint_of(page).gamma_multiply(if hot { 0.3 } else { 0.12 }));
        painter.circle_filled(at, r, paint_of(page));
        // Im zweiten Ring Namen nur beim Darüberfahren, sonst wird es zu voll.
        if k > 0
            && (ring == 1 || hot)
            && let Some(p) = vault.page(page)
        {
            painter.text(
                at + vec2(0.0, 8.0),
                Align2::CENTER_TOP,
                brain::clip(&p.name, 16),
                theme::regular(10.5),
                if hot { c.text } else { c.muted },
            );
        }
    }
    response.clicked().then_some(hit).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_change_what_is_shown() {
        let dir = std::env::temp_dir().join(format!("nobion-craft-graph-{}", std::process::id()));
        let mut vault = Vault::open(dir.clone()).unwrap();
        vault.write("A.md", "[[B]] [[Not there]] #red").unwrap();
        vault.write("B.md", "[[C]]").unwrap();
        vault.write("C.md", "text").unwrap();
        vault.write("Alone.md", "text").unwrap();
        let mut settings = Settings::default();
        let mut graph = Graph {
            depth: 1,
            ..Graph::default()
        };
        let count = |graph: &mut Graph, settings: &Settings| {
            graph.rebuild(&vault, settings);
            (graph.nodes.len(), graph.edges.len())
        };

        assert_eq!(count(&mut graph, &settings), (5, 3));
        settings.graph.unresolved = false;
        assert_eq!(count(&mut graph, &settings), (4, 2));
        settings.graph.orphans = false;
        assert_eq!(count(&mut graph, &settings), (3, 2));
        settings.graph.tags = true;
        assert_eq!(count(&mut graph, &settings), (4, 3));
        graph.search = "-file:c".into();
        assert_eq!(count(&mut graph, &settings), (3, 2));
        graph.search.clear();
        graph.around = Some("C.md".into());
        assert_eq!(count(&mut graph, &settings), (2, 1));
        graph.depth = 2;
        assert_eq!(count(&mut graph, &settings), (3, 2));

        // Eine eigene Gruppe schlägt die Farbe nach Ordner.
        settings.graph.groups.push(GraphGroup {
            query: "#red".into(),
            color: [1, 2, 3],
        });
        graph.around = None;
        count(&mut graph, &settings);
        let red = graph.nodes.iter().find(|n| n.name == "A").unwrap();
        assert_eq!(red.paint, Paint::Custom([1, 2, 3]));
        assert_eq!(graph.legend[0].1, "#red");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn search_language() {
        let tags = vec!["idea/big".to_string()];
        let hit = |q: &str| matches(q, "Project plan", "Work/Project plan.md", "some words", &tags);
        assert!(hit("plan words"));
        assert!(hit("tag:idea"));
        assert!(hit("#Idea"));
        assert!(hit("path:work file:project"));
        assert!(!hit("-plan"));
        assert!(!hit("tag:other"));
        assert!(hit(""));
    }
}
