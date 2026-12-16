//! Zeichenfläche mit Karten und Verbindungen, gespeichert im offenen JSON-Canvas-Format,
//! das auch Obsidian liest. Unbekannte Felder bleiben beim Speichern erhalten.

use crate::i18n::t;
use crate::theme::{self, Colors};
use crate::ui;
use crate::vault::{self, Vault};
use egui::{Align2, CursorIcon, Id, Key, Modifiers, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};
use serde_json::{Value, json};

#[derive(Default)]
pub struct Canvas {
    pub rel: String,
    data: Value,
    loaded: String,
    pan: Vec2,
    zoom: f32,
    selected: Option<String>,
    editing: Option<String>,
    focus_edit: bool,
    moving: Option<String>,
    linking: Option<String>,
    centered: bool,
}

fn new_id() -> String {
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_micros());
    format!("{:x}{n:x}", t)
}

fn num(v: &Value, key: &str) -> f32 {
    v[key].as_f64().unwrap_or(0.0) as f32
}

fn node_rect(n: &Value) -> Rect {
    Rect::from_min_size(
        pos2(num(n, "x"), num(n, "y")),
        vec2(num(n, "width").max(80.0), num(n, "height").max(44.0)),
    )
}

fn color_index(n: &Value) -> Option<usize> {
    match n["color"].as_str()? {
        "1" => Some(5),
        "2" => Some(2),
        "3" => Some(2),
        "4" => Some(3),
        "5" => Some(1),
        "6" => Some(4),
        _ => None,
    }
}

impl Canvas {
    pub fn load(&mut self, vault: &Vault, rel: &str) {
        let text = std::fs::read_to_string(vault.root.join(rel)).unwrap_or_default();
        let data = serde_json::from_str::<Value>(&text).unwrap_or_else(|_| json!({"nodes": [], "edges": []}));
        *self = Canvas {
            rel: rel.to_string(),
            data,
            loaded: text,
            zoom: 1.0,
            ..Default::default()
        };
    }

    /// Lädt neu, wenn die Datei außerhalb geändert wurde.
    pub fn reload_if_changed(&mut self, vault: &Vault) {
        if self.rel.is_empty() || self.moving.is_some() || self.editing.is_some() {
            return;
        }
        let text = std::fs::read_to_string(vault.root.join(&self.rel)).unwrap_or_default();
        if !text.is_empty() && text != self.loaded {
            let (pan, zoom, centered) = (self.pan, self.zoom, self.centered);
            let rel = self.rel.clone();
            self.load(vault, &rel);
            (self.pan, self.zoom, self.centered) = (pan, zoom, centered);
        }
    }

    fn save(&mut self, vault: &mut Vault) {
        // Eine unlesbare Datei nie überschreiben.
        if !self.loaded.trim().is_empty() && serde_json::from_str::<Value>(&self.loaded).is_err() {
            return;
        }
        let text = serde_json::to_string_pretty(&self.data).unwrap_or_default();
        if text != self.loaded && vault.write(&self.rel, &text).is_ok() {
            self.loaded = text;
        }
    }

    fn list(&mut self, key: &str) -> &mut Vec<Value> {
        if !self.data.is_object() {
            self.data = json!({});
        }
        let entry = &mut self.data[key];
        if !entry.is_array() {
            *entry = json!([]);
        }
        entry.as_array_mut().expect("gerade als Liste angelegt")
    }

    fn node(&mut self, id: &str) -> Option<&mut Value> {
        self.list("nodes").iter_mut().find(|n| n["id"] == id)
    }

    fn add(&mut self, at: Pos2, kind: &str, content: &str) -> String {
        let id = new_id();
        let mut node = json!({
            "id": id, "type": kind,
            "x": (at.x - 120.0).round() as i64, "y": (at.y - 50.0).round() as i64,
            "width": 240, "height": 100
        });
        node[if kind == "file" { "file" } else { "text" }] = json!(content);
        self.list("nodes").push(node);
        self.selected = Some(id.clone());
        id
    }

    fn delete(&mut self, id: &str) {
        self.list("nodes").retain(|n| n["id"] != id);
        self.list("edges").retain(|e| e["fromNode"] != id && e["toNode"] != id);
        self.selected = None;
        self.editing = None;
    }

    /// Liefert eine zu öffnende Seite.
    pub fn show(&mut self, ui: &mut Ui, c: &Colors, vault: &mut Vault) -> Option<String> {
        let mut open = None;
        let (rect, response) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        if !self.centered {
            self.centered = true;
            let rects: Vec<Rect> = self.list("nodes").iter().map(node_rect).collect();
            if let Some(first) = rects.first() {
                let all = rects.iter().fold(*first, |a, b| a.union(*b));
                self.zoom = ((rect.width() - 120.0) / all.width())
                    .min((rect.height() - 140.0) / all.height())
                    .clamp(0.3, 1.0);
                self.pan = -all.center().to_vec2() * self.zoom;
            }
        }
        if let Some(p) = response.hover_pos() {
            let (scroll, pinch) = ui.input(|i| (i.smooth_scroll_delta, i.zoom_delta()));
            if pinch != 1.0 {
                let new = (self.zoom * pinch).clamp(0.2, 2.5);
                let at = p - rect.center() - self.pan;
                self.pan -= at * (new / self.zoom - 1.0);
                self.zoom = new;
            } else if self.editing.is_none() {
                self.pan += scroll;
            }
        }
        let zoom = self.zoom;
        let origin = rect.center() + self.pan;
        let screen = |p: Pos2| origin + p.to_vec2() * zoom;
        let world = |p: Pos2| ((p - origin) / zoom).to_pos2();

        let painter = ui.painter_at(rect);
        // Punktraster.
        let step = 24.0 * zoom;
        if step > 9.0 {
            let mut x = rect.left() + (origin.x - rect.left()).rem_euclid(step);
            while x < rect.right() {
                let mut y = rect.top() + (origin.y - rect.top()).rem_euclid(step);
                while y < rect.bottom() {
                    painter.circle_filled(pos2(x, y), 1.0, c.border);
                    y += step;
                }
                x += step;
            }
        }

        let nodes: Vec<Value> = self.list("nodes").clone();
        let edges: Vec<Value> = self.list("edges").clone();
        let find = |id: &Value| nodes.iter().find(|n| &n["id"] == id);
        for e in &edges {
            let (Some(a), Some(b)) = (find(&e["fromNode"]), find(&e["toNode"])) else {
                continue;
            };
            let (a, b) = (node_rect(a), node_rect(b));
            let d = b.center() - a.center();
            let side = |r: Rect, d: Vec2| {
                if d.x.abs() / r.width() > d.y.abs() / r.height() {
                    if d.x > 0.0 {
                        (r.right_center(), vec2(1.0, 0.0))
                    } else {
                        (r.left_center(), vec2(-1.0, 0.0))
                    }
                } else if d.y > 0.0 {
                    (r.center_bottom(), vec2(0.0, 1.0))
                } else {
                    (r.center_top(), vec2(0.0, -1.0))
                }
            };
            let (p0, n0) = side(a, d);
            let (p3, n3) = side(b, -d);
            let reach = (p3 - p0).length().min(160.0) * 0.45;
            let points = [screen(p0), screen(p0 + n0 * reach), screen(p3 + n3 * reach), screen(p3)];
            painter.add(egui::epaint::CubicBezierShape::from_points_stroke(
                points,
                false,
                egui::Color32::TRANSPARENT,
                Stroke::new(1.6, c.faint),
            ));
            let tip = screen(p3);
            let side_dir = vec2(-n3.y, n3.x);
            painter.add(egui::Shape::convex_polygon(
                vec![
                    tip,
                    tip + (n3 * 9.0 + side_dir * 5.0) * zoom,
                    tip + (n3 * 9.0 - side_dir * 5.0) * zoom,
                ],
                c.faint,
                Stroke::NONE,
            ));
        }

        let pointer = ui.input(|i| i.pointer.hover_pos()).filter(|p| rect.contains(*p));
        let mut handle_under = None;
        let mut node_under = None;
        for n in &nodes {
            let id = n["id"].as_str().unwrap_or("").to_string();
            let r = node_rect(n);
            let sr = Rect::from_min_max(screen(r.min), screen(r.max));
            let selected = self.selected.as_deref() == Some(id.as_str());
            if pointer.is_some_and(|p| sr.expand(8.0).contains(p)) {
                node_under = Some(id.clone());
            }
            let (fill, ink) = match color_index(n) {
                Some(k) => theme::tag_colors(c, k),
                None => (c.card, c.text),
            };
            painter.rect_filled(sr.translate(vec2(0.0, 2.0)).expand(1.0), 10, c.hover);
            painter.rect(
                sr,
                10,
                fill,
                Stroke::new(
                    if selected { 2.0 } else { 1.0 },
                    if selected { c.accent } else { c.border },
                ),
                StrokeKind::Inside,
            );
            let inner = sr.shrink(12.0 * zoom);
            let font = theme::regular(14.0 * zoom);
            if let Some(file) = n["file"].as_str() {
                let name = vault::stem_of(file);
                let page = vault.page(file);
                ui::elided(
                    &painter,
                    inner.left_top(),
                    Align2::LEFT_TOP,
                    &name,
                    theme::bold(15.0 * zoom),
                    ink,
                    inner.width(),
                );
                if let Some(p) = page {
                    let preview: String = p
                        .body()
                        .lines()
                        .filter(|l| !l.trim().is_empty())
                        .take(4)
                        .map(|l| crate::markdown::plain(l.trim_start_matches(['#', '>', '-', ' '])) + "\n")
                        .collect();
                    let galley = painter.layout(preview, theme::regular(12.0 * zoom), c.muted, inner.width());
                    painter
                        .with_clip_rect(inner)
                        .galley(inner.left_top() + vec2(0.0, 24.0 * zoom), galley, c.muted);
                } else {
                    painter.text(
                        inner.left_bottom(),
                        Align2::LEFT_BOTTOM,
                        t().missing_page,
                        font,
                        c.faint,
                    );
                }
            } else if self.editing.as_deref() != Some(id.as_str()) {
                let text = n["text"]
                    .as_str()
                    .or(n["url"].as_str())
                    .or(n["label"].as_str())
                    .unwrap_or("");
                let galley = painter.layout(text.to_string(), font, ink, inner.width());
                painter.with_clip_rect(inner).galley(inner.left_top(), galley, ink);
            }
            let handle = sr.right_center();
            if (selected || node_under.as_deref() == Some(id.as_str())) && self.editing.is_none() {
                painter.circle(handle, 6.0, c.accent, Stroke::new(2.0, c.bg));
                if pointer.is_some_and(|p| p.distance(handle) < 11.0) {
                    handle_under = Some(id.clone());
                }
            }
        }

        // Textfeld der bearbeiteten Karte.
        if let Some(id) = self.editing.clone()
            && let Some(n) = nodes.iter().find(|n| n["id"] == id.as_str())
        {
            let r = node_rect(n);
            let sr = Rect::from_min_max(screen(r.min), screen(r.max)).shrink(12.0 * zoom);
            let mut text = n["text"].as_str().unwrap_or("").to_string();
            let edit_id = Id::unique(("canvas-edit", &id));
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(sr));
            child.set_clip_rect(sr.intersect(rect));
            let resp = child.add(
                egui::TextEdit::multiline(&mut text)
                    .id(edit_id)
                    .frame(egui::Frame::NONE)
                    .margin(egui::Margin::ZERO)
                    .font(theme::regular(14.0 * zoom))
                    .desired_width(sr.width())
                    .desired_rows(3),
            );
            if self.focus_edit {
                resp.request_focus();
                self.focus_edit = false;
            } else if resp.lost_focus() || !resp.has_focus() {
                self.editing = None;
            }
            if resp.changed()
                && let Some(n) = self.node(&id)
            {
                n["text"] = json!(text);
            }
            if resp.lost_focus() || resp.changed() && !resp.has_focus() {
                self.save(vault);
            }
        }

        if response.drag_started() && self.editing.is_none() {
            let start = ui.input(|i| i.pointer.press_origin()).unwrap_or(rect.center());
            if handle_under.is_some()
                || nodes
                    .iter()
                    .any(|n| screen(node_rect(n).right_center()).distance(start) < 11.0)
            {
                self.linking = nodes
                    .iter()
                    .find(|n| screen(node_rect(n).right_center()).distance(start) < 11.0)
                    .and_then(|n| n["id"].as_str().map(str::to_string));
            } else {
                self.moving = nodes
                    .iter()
                    .rev()
                    .find(|n| node_rect(n).contains(world(start)))
                    .and_then(|n| n["id"].as_str().map(str::to_string));
                self.selected = self.moving.clone();
            }
        }
        if response.dragged() {
            let delta = response.drag_delta() / zoom;
            if let Some(id) = self.moving.clone() {
                if let Some(n) = self.node(&id) {
                    n["x"] = json!(num(n, "x") + delta.x);
                    n["y"] = json!(num(n, "y") + delta.y);
                }
                ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
            } else if let Some(id) = &self.linking {
                if let (Some(n), Some(p)) = (nodes.iter().find(|n| n["id"] == id.as_str()), pointer) {
                    painter.line_segment([screen(node_rect(n).right_center()), p], Stroke::new(2.0, c.accent));
                }
            } else if self.editing.is_none() {
                self.pan += response.drag_delta();
            }
        }
        if response.drag_stopped() {
            if let Some(from) = self.linking.take()
                && let Some(to) = node_under.clone().filter(|to| *to != from)
            {
                let edge =
                    json!({"id": new_id(), "fromNode": from, "fromSide": "right", "toNode": to, "toSide": "left"});
                self.list("edges").push(edge);
            }
            if let Some(id) = self.moving.take()
                && let Some(n) = self.node(&id)
            {
                n["x"] = json!(num(n, "x").round() as i64);
                n["y"] = json!(num(n, "y").round() as i64);
            }
            self.save(vault);
        }
        if response.double_clicked() {
            if let Some(p) = response.interact_pointer_pos() {
                match nodes.iter().rev().find(|n| node_rect(n).contains(world(p))) {
                    Some(n) => match n["file"].as_str() {
                        Some(file) => open = Some(file.to_string()),
                        None => {
                            self.editing = n["id"].as_str().map(str::to_string);
                            self.focus_edit = true;
                        }
                    },
                    None => {
                        self.editing = Some(self.add(world(p), "text", ""));
                        self.focus_edit = true;
                        self.save(vault);
                    }
                }
            }
        } else if response.clicked()
            && let Some(p) = response.interact_pointer_pos()
        {
            self.selected = nodes
                .iter()
                .rev()
                .find(|n| node_rect(n).contains(world(p)))
                .and_then(|n| n["id"].as_str().map(str::to_string));
            self.editing = None;
            self.save(vault);
        }
        if handle_under.is_some() {
            ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
        }
        if let Some(id) = self.selected.clone() {
            let typing = self.editing.is_some() || ui.memory(|m| m.focused().is_some());
            if !typing
                && ui.input_mut(|i| {
                    i.consume_key(Modifiers::NONE, Key::Backspace) || i.consume_key(Modifiers::NONE, Key::Delete)
                })
            {
                self.delete(&id);
                self.save(vault);
            }
        }

        // Werkzeugleiste.
        let mut add_text = false;
        let mut add_page = None;
        let mut color = None;
        let mut remove = false;
        egui::Area::new(Id::unique("canvas-tools"))
            .order(egui::Order::Middle)
            .pivot(Align2::CENTER_BOTTOM)
            .fixed_pos(pos2(rect.center().x, rect.bottom() - 16.0))
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        add_text = ui.button(t().add_card).clicked();
                        ui.menu_button(t().add_page_card, |ui| {
                            egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                                for p in &vault.pages {
                                    if ui.button(&p.name).clicked() {
                                        add_page = Some(p.rel.clone());
                                        ui.close();
                                    }
                                }
                            });
                        });
                        if self.selected.is_some() {
                            ui.separator();
                            for key in ["", "1", "2", "4", "5", "6"] {
                                let (r, resp) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::click());
                                let fill =
                                    color_index(&json!({"color": key})).map_or(c.card, |k| theme::tag_colors(c, k).0);
                                ui.painter().circle(r.center(), 8.0, fill, Stroke::new(1.0, c.faint));
                                if resp.clicked() {
                                    color = Some(key);
                                }
                            }
                            remove = ui.button(t().delete).clicked();
                        }
                    });
                });
            });
        if add_text {
            let at = world(rect.center()) + vec2((nodes.len() % 5) as f32 * 24.0, (nodes.len() % 5) as f32 * 24.0);
            self.editing = Some(self.add(at, "text", ""));
            self.focus_edit = true;
            self.save(vault);
        }
        if let Some(file) = add_page {
            let at = world(rect.center());
            self.add(at, "file", &file);
            self.save(vault);
        }
        if let (Some(key), Some(id)) = (color, self.selected.clone()) {
            if let Some(n) = self.node(&id).and_then(Value::as_object_mut) {
                if key.is_empty() {
                    n.remove("color");
                } else {
                    n.insert("color".into(), json!(key));
                }
            }
            self.save(vault);
        }
        if remove && let Some(id) = self.selected.clone() {
            self.delete(&id);
            self.save(vault);
        }
        painter.text(
            rect.left_bottom() + vec2(16.0, -16.0),
            Align2::LEFT_BOTTOM,
            t().canvas_hint,
            theme::regular(12.0),
            c.faint,
        );
        open
    }
}
