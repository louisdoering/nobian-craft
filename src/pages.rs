//! Die Seitenansicht und rechts daneben Verlinkungen, lokales Netz und Gliederung.

use crate::app::{Action, App, PageInfo, View};
use crate::editor::Refs;
use crate::i18n::{self, fill, t};
use crate::markdown::{self, Target};
use crate::theme::{self, Colors};
use crate::ui::{self, Icon};
use crate::vault;
use crate::{brain, database, graph};
use egui::{Align2, Color32, CursorIcon, Id, Rect, Sense, Stroke, Ui, pos2, vec2};

const ICONS: [&str; 40] = [
    "📄", "👋", "🚀", "💡", "📚", "📌", "📝", "📅", "🎨", "🔍", "💬", "🧠", "🤖", "👤", "💙", "🧭", "⭐", "🔥", "✅",
    "🎯", "🏠", "💼", "💰", "📈", "🔧", "🌱", "🎵", "🎮", "🍎", "☕", "🐶", "🚲", "🌍", "📷", "🔒", "🔔", "💎", "🎁",
    "🗒", "📦",
];

const COVERS: [(Color32, Color32); 5] = [
    (Color32::from_rgb(255, 214, 165), Color32::from_rgb(253, 164, 175)),
    (Color32::from_rgb(165, 212, 255), Color32::from_rgb(196, 181, 253)),
    (Color32::from_rgb(187, 247, 208), Color32::from_rgb(125, 211, 252)),
    (Color32::from_rgb(254, 240, 138), Color32::from_rgb(253, 186, 116)),
    (Color32::from_rgb(71, 85, 105), Color32::from_rgb(30, 41, 59)),
];

fn gradient(ui: &Ui, rect: Rect, index: usize) {
    let (a, b) = COVERS[index % COVERS.len()];
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), a);
    mesh.colored_vertex(rect.right_top(), b);
    mesh.colored_vertex(rect.right_bottom(), b);
    mesh.colored_vertex(rect.left_bottom(), a);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    ui.painter().add(mesh);
}

pub fn heading(ui: &mut Ui, text: &str) {
    ui.add_space(22.0);
    ui.label(egui::RichText::new(text).font(theme::bold(16.0)));
    ui.add_space(6.0);
}

pub fn muted(ui: &mut Ui, c: &Colors, text: &str) {
    ui.add(egui::Label::new(egui::RichText::new(text).color(c.muted)).wrap());
}

/// Zeile mit Symbol, Titel und Zusatz; für Listen auf Übersichtsseiten.
pub fn list_row(ui: &mut Ui, c: &Colors, icon: &str, title: &str, detail: &str) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, 6, c.hover);
    }
    ui.painter().text(
        pos2(rect.left() + 15.0, rect.center().y),
        Align2::CENTER_CENTER,
        icon,
        theme::regular(15.0),
        c.text,
    );
    let title = ui::elided(
        ui.painter(),
        pos2(rect.left() + 34.0, rect.center().y),
        Align2::LEFT_CENTER,
        title,
        theme::bold(14.0),
        c.text,
        rect.width() * 0.45,
    );
    ui::elided(
        ui.painter(),
        pos2(title.right() + 14.0, rect.center().y),
        Align2::LEFT_CENTER,
        detail,
        theme::regular(13.0),
        c.faint,
        rect.right() - title.right() - 20.0,
    );
    resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

/// Zweizeilige Zeile für die schmale Seitenspalte.
fn side_row(ui: &mut Ui, c: &Colors, icon: &str, title: &str, detail: &str, room: f32) -> bool {
    let height = if detail.is_empty() { 26.0 } else { 40.0 };
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width() - room, height), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, 6, c.hover);
    }
    let y = if detail.is_empty() {
        rect.center().y
    } else {
        rect.top() + 12.0
    };
    ui.painter().text(
        pos2(rect.left() + 10.0, y),
        Align2::CENTER_CENTER,
        icon,
        theme::regular(12.5),
        c.muted,
    );
    ui::elided(
        ui.painter(),
        pos2(rect.left() + 23.0, y),
        Align2::LEFT_CENTER,
        title,
        theme::bold(13.0),
        c.text,
        rect.width() - 28.0,
    );
    if !detail.is_empty() {
        ui::elided(
            ui.painter(),
            pos2(rect.left() + 23.0, rect.top() + 29.0),
            Align2::LEFT_CENTER,
            detail,
            theme::regular(11.5),
            c.faint,
            rect.width() - 28.0,
        );
    }
    resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

fn property_name(key: &str) -> &str {
    let t = t();
    match key {
        "summary" | "kurz" => t.p_summary,
        "type" | "typ" => t.p_type,
        "updated" | "aktualisiert" => t.p_updated,
        "status" => t.p_status,
        "tags" => t.p_tags,
        other => other,
    }
}

impl App {
    pub fn page_view(&mut self, ui: &mut Ui, c: &Colors) {
        let t = t();
        let Some(rel) = self.editor.as_ref().map(|e| e.rel.clone()) else {
            return;
        };
        if self.vault.page(&rel).is_none() {
            ui.centered_and_justified(|ui| muted(ui, c, t.page_gone));
            return;
        }
        let info = self.page_info(&rel);
        let front = self
            .editor
            .as_ref()
            .map(|e| {
                let content = e.content();
                vault::split_front(&content).0.to_string()
            })
            .unwrap_or_default();
        let props = vault::parse_props(&front);
        let prop = |k: &str| props.iter().find(|p| p.0 == k).map(|p| p.1.clone()).unwrap_or_default();
        let memory = rel.starts_with("Second Brain/") && rel != brain::INDEX && rel != brain::GUIDE;
        let now = ui.input(|i| i.time);
        let full = ui.available_rect_before_wrap();
        let outline = self.outline();
        let mut sets: Vec<(String, String)> = Vec::new();
        let column = if self.settings.full_width { 2400.0 } else { 708.0 };

        egui::ScrollArea::vertical()
            .id_salt(("page", &rel))
            .auto_shrink(false)
            .show(ui, |ui| {
                let cover = prop("cover").parse::<usize>().ok();
                if let Some(k) = cover {
                    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 150.0), Sense::hover());
                    gradient(ui, rect, k);
                    if resp.contains_pointer() {
                        let at = Rect::from_min_size(rect.right_bottom() - vec2(330.0, 36.0), vec2(320.0, 28.0));
                        ui.scope_builder(egui::UiBuilder::new().max_rect(at), |ui| {
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let fill = c.card;
                                if ui.add(egui::Button::new(t.remove_cover).fill(fill)).clicked() {
                                    sets.push(("cover".into(), String::new()));
                                }
                                if ui.add(egui::Button::new(t.change_cover).fill(fill)).clicked() {
                                    sets.push(("cover".into(), ((k + 1) % COVERS.len()).to_string()));
                                }
                            });
                        });
                    }
                }
                ui::column(ui, column, |ui| {
                    let icon = prop("icon");
                    ui.add_space(if cover.is_some() { 6.0 } else { 36.0 });
                    if !icon.is_empty() {
                        if cover.is_some() {
                            ui.add_space(-48.0);
                        }
                        let resp = ui
                            .add(egui::Button::new(egui::RichText::new(&icon).font(theme::regular(62.0))).frame(false));
                        egui::Popup::menu(&resp).show(|ui| icon_picker(ui, &mut sets));
                    }
                    ui.horizontal(|ui| {
                        ui.set_height(22.0);
                        let hover = ui.rect_contains_pointer(Rect::from_min_size(
                            ui.cursor().min - vec2(20.0, 30.0),
                            vec2(748.0, 100.0),
                        ));
                        if hover {
                            let small = |t: &str| {
                                egui::Button::new(egui::RichText::new(t).font(theme::regular(13.0)).color(c.faint))
                                    .frame(false)
                            };
                            if icon.is_empty() {
                                let resp = ui.add(small(t.add_icon));
                                egui::Popup::menu(&resp).show(|ui| icon_picker(ui, &mut sets));
                            }
                            if cover.is_none() && ui.add(small(t.add_cover)).clicked() {
                                sets.push(("cover".into(), (theme::color_of(&rel) % COVERS.len()).to_string()));
                            }
                        }
                    });
                    let title = ui.add(
                        egui::TextEdit::multiline(&mut self.title)
                            .id(Id::unique(("title", &rel)))
                            .font(theme::page(38.0, true))
                            .frame(egui::Frame::NONE)
                            .margin(egui::Margin::ZERO)
                            .desired_rows(1)
                            .desired_width(f32::INFINITY)
                            .return_key(None)
                            .hint_text(
                                egui::RichText::new(t.untitled)
                                    .font(theme::page(38.0, true))
                                    .color(c.faint),
                            ),
                    );
                    let composing = ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Ime(_))));
                    let enter = !composing && title.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if title.gained_focus() && self.title.starts_with(t.untitled) {
                        self.title.clear();
                    }
                    if enter {
                        title.surrender_focus();
                    }
                    if title.lost_focus() || enter {
                        self.rename_current();
                        if enter && let Some(e) = &mut self.editor {
                            e.focus_start();
                        }
                    }
                    if std::mem::take(&mut self.focus_title) {
                        title.request_focus();
                        self.title.clear();
                    }
                    ui.add_space(8.0);

                    // Eigenschaften
                    let hidden = ["icon", "cover", "favorit", "favorite"];
                    for (key, value) in props.iter().filter(|p| !hidden.contains(&p.0.as_str())) {
                        let value = value.clone();
                        ui.horizontal(|ui| {
                            ui.set_height(28.0);
                            let (label, _) = ui.allocate_exact_size(vec2(150.0, 26.0), Sense::hover());
                            ui::elided(
                                ui.painter(),
                                label.left_center(),
                                Align2::LEFT_CENTER,
                                property_name(key),
                                theme::regular(14.0),
                                c.muted,
                                140.0,
                            );
                            match key.as_str() {
                                "status" => {
                                    egui::ComboBox::from_id_salt("prop-status")
                                        .selected_text(database::status_label(&value))
                                        .show_ui(ui, |ui| {
                                            for s in database::STATUS.iter().chain([&""]) {
                                                let text = if s.is_empty() {
                                                    t.remove
                                                } else {
                                                    database::status_label(s)
                                                };
                                                let selected = !s.is_empty()
                                                    && database::status_index(&value) == database::status_index(s);
                                                if ui.selectable_label(selected, text).clicked() {
                                                    sets.push(("status".into(), s.to_string()));
                                                }
                                            }
                                        });
                                }
                                "type" | "typ" => {
                                    let current = brain::type_info(&value);
                                    egui::ComboBox::from_id_salt("prop-type")
                                        .selected_text(current.label().0)
                                        .show_ui(ui, |ui| {
                                            for kind in &brain::TYPES {
                                                if ui
                                                    .selectable_label(current.key == kind.key, kind.label().0)
                                                    .clicked()
                                                {
                                                    sets.push((key.clone(), kind.key.to_string()));
                                                }
                                            }
                                        });
                                }
                                "updated" | "aktualisiert" => {
                                    let shown = chrono::NaiveDate::parse_from_str(&value, "%Y-%m-%d")
                                        .map_or(value.clone(), i18n::date);
                                    ui.label(shown);
                                }
                                _ => {
                                    // Beim Tippen wird zwischengespeichert, übernommen beim Verlassen.
                                    let id = Id::unique(("prop", &rel, key));
                                    let editing = Id::unique(("prop-edit", &rel, key));
                                    if key == "tags" && !ui.data(|d| d.get_temp::<bool>(editing).unwrap_or(false)) {
                                        for tag in value.split(',').map(str::trim).filter(|t| !t.is_empty()) {
                                            if ui::tag(ui, c, tag).clicked() {
                                                self.actions.push(Action::Palette(format!("#{tag}")));
                                            }
                                        }
                                        if ui::icon_button(ui, c, Icon::Plus, t.edit_tags).clicked() {
                                            ui.data_mut(|d| d.insert_temp(editing, true));
                                            ui.memory_mut(|m| m.request_focus(id));
                                        }
                                        return;
                                    }
                                    let mut text =
                                        ui.data(|d| d.get_temp::<String>(id)).unwrap_or_else(|| value.clone());
                                    let width = ui.available_width();
                                    let resp = ui.add(
                                        egui::TextEdit::singleline(&mut text)
                                            .id(id)
                                            .frame(egui::Frame::NONE)
                                            .hint_text(if key == "tags" { t.comma_separated } else { t.empty })
                                            .desired_width(width),
                                    );
                                    if resp.has_focus() {
                                        ui.data_mut(|d| d.insert_temp(id, text.clone()));
                                    }
                                    if resp.lost_focus() {
                                        ui.data_mut(|d| {
                                            d.remove::<String>(id);
                                            d.remove::<bool>(editing);
                                        });
                                        if text != value {
                                            sets.push((key.clone(), text));
                                        }
                                    }
                                }
                            }
                        });
                    }
                    if let Some((name, value)) = &mut self.new_prop {
                        let mut done = false;
                        let mut cancel = false;
                        ui.horizontal(|ui| {
                            ui.add(egui::TextEdit::singleline(name).hint_text(t.name).desired_width(130.0));
                            let v = ui.add(
                                egui::TextEdit::singleline(value)
                                    .hint_text(t.value)
                                    .desired_width(220.0),
                            );
                            done = ui::outline_button(ui, c, t.add).clicked()
                                || v.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                            cancel = ui.button(t.cancel).clicked();
                        });
                        if done {
                            let key: String = name.trim().chars().filter(|c| !":\n".contains(*c)).collect();
                            if !key.is_empty() && !value.trim().is_empty() {
                                sets.push((key.to_lowercase(), value.clone()));
                            }
                        }
                        if done || cancel {
                            self.new_prop = None;
                        }
                    } else {
                        // Erst beim Darüberfahren sichtbar, damit die Seite ruhig bleibt.
                        let area = Rect::from_min_size(ui.cursor().min - vec2(20.0, 90.0), vec2(748.0, 130.0));
                        let show = !props.is_empty() || ui.rect_contains_pointer(area);
                        let color = if show { c.faint } else { Color32::TRANSPARENT };
                        let resp = ui.add(
                            egui::Button::new(
                                egui::RichText::new(t.add_property)
                                    .font(theme::regular(13.0))
                                    .color(color),
                            )
                            .frame(false),
                        );
                        egui::Popup::menu(&resp).show(|ui| {
                            if ui.button(t.p_status).clicked() {
                                sets.push(("status".into(), database::STATUS[0].into()));
                            }
                            if ui.button(t.p_tags).clicked() {
                                self.new_prop = Some(("tags".into(), String::new()));
                            }
                            if ui.button(t.custom_property).clicked() {
                                self.new_prop = Some((String::new(), String::new()));
                            }
                        });
                    }
                    ui.add_space(6.0);
                    let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
                    ui.painter()
                        .hline(line.x_range(), line.center().y, Stroke::new(1.0, c.border));
                    ui.add_space(12.0);

                    if rel == brain::INDEX {
                        muted(ui, c, t.index_note);
                        ui.add_space(8.0);
                    }
                    if memory && prop("summary").is_empty() && prop("kurz").is_empty() {
                        muted(ui, c, t.summary_tip);
                        ui.add_space(8.0);
                    }

                    // Die Textspalte braucht links Platz für die Block-Griffe.
                    let vault = &self.vault;
                    let brain_on = self.settings.brain;
                    let preview = |name: &str| {
                        let p = &vault.pages[vault.resolve(name)?];
                        (brain_on || !brain::is_memory(p)).then(|| (p.name.clone(), p.body().to_string()))
                    };
                    if let Some(editor) = &mut self.editor {
                        let width = ui.available_width();
                        let refs = Refs {
                            pages: &info.names,
                            preview: &preview,
                        };
                        if let Some(target) = editor.show(ui, c, width, &refs) {
                            self.actions.push(Action::Link(target));
                        }
                    }

                    if !self.settings.panel && !info.backlinks.is_empty() {
                        heading(ui, &format!("↙  {} ({})", t.linked_from, info.backlinks.len()));
                        for (from, name, icon, line) in &info.backlinks {
                            if list_row(ui, c, icon, name, &markdown::plain(line)) {
                                self.actions.push(Action::Go(View::Page(from.clone())));
                            }
                        }
                    }
                    ui.add_space(120.0);
                });
            });

        // Gliederung am rechten Rand, wenn Platz ist.
        let margin = (full.width() - column) / 2.0;
        if !self.settings.panel && outline.len() > 1 && margin > 190.0 {
            let width = (margin - 50.0).min(200.0);
            let mut y = full.top() + 190.0;
            ui.painter().text(
                pos2(full.right() - width - 16.0, y - 24.0),
                Align2::LEFT_CENTER,
                t.outline,
                theme::bold(12.0),
                c.faint,
            );
            for (level, text) in outline.iter().take(16) {
                ui::elided(
                    ui.painter(),
                    pos2(full.right() - width - 16.0 + (*level as f32 - 1.0).min(3.0) * 10.0, y),
                    Align2::LEFT_CENTER,
                    text,
                    theme::regular(12.5),
                    c.muted,
                    width - 20.0,
                );
                y += 22.0;
            }
        }

        if !sets.is_empty() {
            if let Some(e) = &mut self.editor {
                for (key, value) in sets {
                    e.set_prop(&key, &value, now);
                }
            }
            self.save_editor();
        }
    }

    /// Rechte Spalte wie in Obsidian.
    pub fn links_panel(&mut self, ui: &mut Ui, c: &Colors) {
        let t = t();
        let View::Page(rel) = self.view.clone() else { return };
        let info: std::rc::Rc<PageInfo> = self.page_info(&rel);
        let name = vault::stem_of(&rel);
        let outline = self.outline();
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            let title = |ui: &mut Ui, text: &str| {
                ui.add_space(14.0);
                ui.label(egui::RichText::new(text).font(theme::bold(12.0)).color(c.faint));
                ui.add_space(3.0);
            };
            title(ui, t.local_graph);
            // Wie weit: direkte Nachbarn oder auch deren Nachbarn.
            let depth = self.settings.graph.local_depth.clamp(1, 2);
            if let Some(i) = ui::segmented(ui, c, "local-depth", &["1", "2"], usize::from(depth - 1), 80.0) {
                self.settings.graph.local_depth = i as u8 + 1;
                self.persist();
            }
            ui.add_space(4.0);
            if let Some(open) = graph::local(ui, c, &self.vault, &self.settings, &rel, 220.0, depth) {
                self.actions.push(Action::Go(View::Page(open)));
            }

            title(ui, &format!("{} ({})", t.linked_from, info.backlinks.len()));
            if info.backlinks.is_empty() {
                ui.label(
                    egui::RichText::new(t.nothing_here)
                        .font(theme::regular(12.5))
                        .color(c.faint),
                );
            }
            for (from, name, icon, line) in &info.backlinks {
                if side_row(ui, c, icon, name, &markdown::plain(line), 0.0) {
                    self.actions.push(Action::Go(View::Page(from.clone())));
                }
            }

            if !info.mentions.is_empty() {
                title(ui, &format!("{} ({})", t.unlinked, info.mentions.len()));
                for (from, page, icon, line) in info.mentions.iter().take(20) {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        let link = ui
                            .painter()
                            .layout_no_wrap(t.link_it.to_string(), theme::regular(13.0), c.text)
                            .size()
                            .x
                            + 24.0;
                        if side_row(ui, c, icon, page, &markdown::plain(line), link + 4.0) {
                            self.actions.push(Action::Go(View::Page(from.clone())));
                        }
                        if ui::outline_button(ui, c, t.link_it).clicked() {
                            self.link_mention_in(from, &name);
                        }
                    });
                }
            }

            if !info.outgoing.is_empty() {
                title(ui, t.outgoing);
                for (to, name, icon) in &info.outgoing {
                    if side_row(ui, c, icon, name, "", 0.0) {
                        self.actions
                            .push(Action::Link(Target::Page(to.trim_end_matches(".md").to_string())));
                    }
                }
            }

            if !outline.is_empty() {
                title(ui, t.outline);
                for (level, text) in outline.iter().take(30) {
                    ui.horizontal(|ui| {
                        ui.add_space(4.0 + (*level as f32 - 1.0).min(3.0) * 10.0);
                        ui.add(
                            egui::Label::new(egui::RichText::new(text).font(theme::regular(12.5)).color(c.muted))
                                .truncate(),
                        );
                    });
                }
            }
        });
    }
}

fn icon_picker(ui: &mut Ui, sets: &mut Vec<(String, String)>) {
    ui.set_width(300.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
        for icon in ICONS {
            if ui
                .add_sized(
                    [34.0, 32.0],
                    egui::Button::new(egui::RichText::new(icon).font(theme::regular(19.0))).frame(false),
                )
                .clicked()
            {
                sets.push(("icon".into(), icon.into()));
                ui.close();
            }
        }
    });
    if ui.button(t().remove_icon).clicked() {
        sets.push(("icon".into(), String::new()));
    }
}

/// Text mit eingesetzten Werten.
pub fn filled(template: &str, values: &[&str]) -> String {
    values.iter().fold(template.to_string(), |text, v| fill(&text, v))
}
