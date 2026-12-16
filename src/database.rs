//! Tabellen und Boards wie in Notion: jede Zeile ist eine normale Notizseite,
//! Spalten sind ihre Eigenschaften.

use crate::brain;
use crate::i18n::{self, Lang, t};
use crate::seed;
use crate::settings::Settings;
use crate::theme::{self, Colors};
use crate::ui::{self, Icon};
use crate::vault::{Page, Vault};
use egui::{Align2, CursorIcon, Id, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

/// So stehen die Werte in den Dateien, unabhängig von der Sprache.
pub const STATUS: [&str; 3] = ["Open", "In progress", "Done"];

/// Erkennt einen Status in jeder der vier Sprachen.
pub fn status_index(value: &str) -> Option<usize> {
    Lang::ALL.iter().find_map(|lang| {
        let t = lang.texts();
        [t.st_open, t.st_progress, t.st_done]
            .iter()
            .position(|s| s.eq_ignore_ascii_case(value))
    })
}

/// Anzeige eines gespeicherten Status in der eingestellten Sprache.
pub fn status_label(value: &str) -> &str {
    match status_index(value) {
        Some(0) => t().st_open,
        Some(1) => t().st_progress,
        Some(_) => t().st_done,
        None => value,
    }
}

#[derive(Default)]
pub struct Database {
    /// "" = alle Seiten.
    pub folder: String,
    pub board: bool,
    filter: String,
    dragged: Option<String>,
}

pub enum Change {
    Open(String),
    Set(String, &'static str, String),
    New(String, &'static str),
}

pub fn status_color(status: &str) -> usize {
    match status_index(status) {
        Some(0) => 2,
        Some(1) => 1,
        Some(_) => 3,
        None => 0,
    }
}

fn pill(ui: &Ui, c: &Colors, pos: egui::Pos2, text: &str, color: usize) -> Rect {
    let (bg, fg) = theme::tag_colors(c, color);
    let galley = ui.painter().layout_no_wrap(text.to_string(), theme::regular(12.5), fg);
    let rect = Rect::from_min_size(pos2(pos.x, pos.y - 10.0), galley.size() + vec2(14.0, 0.0));
    let rect = Rect::from_min_size(rect.min, vec2(rect.width(), 20.0));
    ui.painter().rect_filled(rect, 4, bg);
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, fg);
    rect
}

fn date_of(p: &Page) -> String {
    let time: chrono::DateTime<chrono::Local> = p.modified.into();
    i18n::date(time.date_naive())
}

impl Database {
    fn rows<'a>(&self, vault: &'a Vault, settings: &Settings) -> Vec<&'a Page> {
        let prefix = format!("{}/", self.folder);
        let filter = self.filter.to_lowercase();
        vault
            .pages
            .iter()
            .filter(|p| brain::visible(p, settings))
            .filter(|p| {
                if self.folder.is_empty() {
                    !seed::is_template_folder(p.folder.split('/').next().unwrap_or(""))
                } else {
                    p.rel.starts_with(&prefix)
                }
            })
            .filter(|p| {
                filter.is_empty()
                    || p.name.to_lowercase().contains(&filter)
                    || p.tags.iter().any(|t| t.to_lowercase().contains(&filter))
            })
            .collect()
    }

    pub fn show(&mut self, ui: &mut Ui, c: &Colors, vault: &Vault, settings: &Settings) -> Vec<Change> {
        let mut changes = Vec::new();
        let margin = egui::Margin {
            left: 32,
            right: 32,
            top: 8,
            bottom: 0,
        };
        egui::Frame::NONE.inner_margin(margin).show(ui, |ui| {
            let width = ui.available_width();
            let title = if self.folder.is_empty() {
                t().all_pages.to_string()
            } else {
                brain::folder_label(&self.folder)
            };
            ui.label(egui::RichText::new(title).font(theme::bold(30.0)));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                for (label, board) in [(t().view_table, false), (t().view_board, true)] {
                    let text = egui::RichText::new(label).font(if self.board == board {
                        theme::bold(14.0)
                    } else {
                        theme::regular(14.0)
                    });
                    let resp = ui.add(egui::Button::new(text).frame(false));
                    if self.board == board {
                        ui.painter()
                            .hline(resp.rect.x_range(), resp.rect.bottom() + 3.0, Stroke::new(2.0, c.text));
                    }
                    if resp.clicked() {
                        self.board = board;
                    }
                    ui.add_space(6.0);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui::primary_button(ui, c, t().new_button).clicked() {
                        changes.push(Change::New(self.folder.clone(), ""));
                    }
                    egui::ComboBox::from_id_salt("db-folder")
                        .selected_text(if self.folder.is_empty() {
                            t().all_pages.to_string()
                        } else {
                            brain::folder_label(&self.folder)
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.folder, String::new(), t().all_pages);
                            for f in &vault.folders {
                                ui.selectable_value(&mut self.folder, f.clone(), brain::folder_label(f));
                            }
                        });
                    ui.add(
                        egui::TextEdit::singleline(&mut self.filter)
                            .hint_text(t().filter)
                            .desired_width(150.0)
                            .margin(vec2(8.0, 5.0)),
                    );
                });
            });
            ui.add_space(8.0);
            if self.board {
                let rows = self.rows(vault, settings);
                self.board_ui(ui, c, vault, &rows, &mut changes);
            } else {
                let rows = self.rows(vault, settings);
                self.table_ui(ui, c, &rows, width, &mut changes);
            }
        });
        changes
    }

    fn table_ui(&mut self, ui: &mut Ui, c: &Colors, rows: &[&Page], width: f32, changes: &mut Vec<Change>) {
        let t = t();
        let cols = [
            (t.name, 0.42),
            (t.p_status, 0.16),
            (t.p_tags, 0.26),
            (t.col_changed, 0.16),
        ];
        let line = Stroke::new(1.0, c.border);
        let (head, _) = ui.allocate_exact_size(vec2(width, 34.0), Sense::hover());
        let mut x = head.left();
        for (name, share) in cols {
            ui.painter().text(
                pos2(x + 8.0, head.center().y),
                Align2::LEFT_CENTER,
                name,
                theme::regular(13.0),
                c.muted,
            );
            x += width * share;
        }
        ui.painter().hline(head.x_range(), head.top(), line);
        ui.painter().hline(head.x_range(), head.bottom(), line);
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            if rows.is_empty() {
                ui.add_space(12.0);
                ui.label(egui::RichText::new(t.empty_table).color(c.faint));
            }
            for p in rows {
                let (row, resp) = ui.allocate_exact_size(vec2(width, 35.0), Sense::click());
                if !ui.is_rect_visible(row) {
                    continue;
                }
                if resp.hovered() {
                    ui.painter().rect_filled(row, 0, c.hover);
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                ui.painter().hline(row.x_range(), row.bottom(), line);
                let y = row.center().y;
                let mut x = row.left();
                match p.prop("icon") {
                    Some(i) => {
                        ui.painter().text(
                            pos2(x + 16.0, y),
                            Align2::CENTER_CENTER,
                            i,
                            theme::regular(14.0),
                            c.text,
                        );
                    }
                    None => ui::icon(
                        ui.painter(),
                        Rect::from_center_size(pos2(x + 16.0, y), vec2(15.0, 15.0)),
                        Icon::Page,
                        c.muted,
                    ),
                }
                ui::elided(
                    ui.painter(),
                    pos2(x + 30.0, y),
                    Align2::LEFT_CENTER,
                    &p.name,
                    theme::bold(14.0),
                    c.text,
                    width * cols[0].1 - 36.0,
                );
                x += width * cols[0].1;
                let status = p.prop("status").unwrap_or("");
                let cell = Rect::from_min_size(pos2(x, row.top()), vec2(width * cols[1].1, row.height()));
                if !status.is_empty() {
                    pill(ui, c, pos2(x + 8.0, y), status_label(status), status_color(status));
                }
                let status_resp = ui.interact(cell, Id::unique(("db-status", &p.rel)), Sense::click());
                if status_resp.hovered() {
                    ui.painter().rect_stroke(cell.shrink(2.0), 4, line, StrokeKind::Inside);
                }
                egui::Popup::menu(&status_resp).show(|ui| {
                    for s in STATUS.iter().chain([&""]) {
                        let label = if s.is_empty() { t.no_status } else { status_label(s) };
                        if ui.button(label).clicked() {
                            changes.push(Change::Set(p.rel.clone(), "status", s.to_string()));
                        }
                    }
                });
                x += width * cols[1].1;
                let limit = x + width * cols[2].1 - 8.0;
                let mut tx = x + 8.0;
                for tag in &p.tags {
                    if tx + 30.0 + tag.chars().count() as f32 * 8.0 > limit {
                        break;
                    }
                    tx = pill(ui, c, pos2(tx, y), tag, theme::color_of(tag)).right() + 5.0;
                }
                x += width * cols[2].1;
                ui.painter().text(
                    pos2(x + 8.0, y),
                    Align2::LEFT_CENTER,
                    date_of(p),
                    theme::regular(13.0),
                    c.muted,
                );
                if resp.clicked() {
                    changes.push(Change::Open(p.rel.clone()));
                }
            }
            let (row, resp) = ui.allocate_exact_size(vec2(width, 34.0), Sense::click());
            if resp.hovered() {
                ui.painter().rect_filled(row, 0, c.hover);
            }
            ui::icon(
                ui.painter(),
                Rect::from_center_size(pos2(row.left() + 16.0, row.center().y), vec2(13.0, 13.0)),
                Icon::Plus,
                c.faint,
            );
            ui.painter().text(
                pos2(row.left() + 30.0, row.center().y),
                Align2::LEFT_CENTER,
                t.new_page,
                theme::regular(14.0),
                c.faint,
            );
            if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                changes.push(Change::New(self.folder.clone(), ""));
            }
        });
    }

    fn board_ui(&mut self, ui: &mut Ui, c: &Colors, vault: &Vault, rows: &[&Page], changes: &mut Vec<Change>) {
        let pointer = ui.input(|i| i.pointer.interact_pos());
        let released = ui.input(|i| i.pointer.any_released());
        let full = (ui.available_height() - 12.0).max(120.0);
        // Alle vier Spalten sollen nebeneinander passen; erst in schmalen Fenstern wird gescrollt.
        let wide = ((ui.available_width() - 3.0 * 14.0 - 8.0) / 4.0).clamp(190.0, 250.0);
        egui::ScrollArea::horizontal().auto_shrink(false).show(ui, |ui| {
            ui.horizontal_top(|ui| {
                ui.set_min_height(full);
                ui.spacing_mut().item_spacing.x = 14.0;
                for (k, status) in [""].iter().chain(STATUS.iter()).enumerate() {
                    let cards: Vec<_> = rows
                        .iter()
                        .filter(|p| {
                            let found = status_index(p.prop("status").unwrap_or(""));
                            found == status_index(status)
                        })
                        .collect();
                    let column = ui.vertical(|ui| {
                        ui.set_width(wide);
                        ui.set_min_height(full);
                        let (head, _) = ui.allocate_exact_size(vec2(wide, 30.0), Sense::hover());
                        let label = if status.is_empty() {
                            t().no_status
                        } else {
                            status_label(status)
                        };
                        let r = pill(
                            ui,
                            c,
                            pos2(head.left() + 2.0, head.center().y),
                            label,
                            status_color(status),
                        );
                        ui.painter().text(
                            pos2(r.right() + 8.0, head.center().y),
                            Align2::LEFT_CENTER,
                            cards.len(),
                            theme::regular(13.0),
                            c.faint,
                        );
                        egui::ScrollArea::vertical()
                            .id_salt(("col", k))
                            .max_height(full - 36.0)
                            .min_scrolled_height(full - 36.0)
                            .show(ui, |ui| {
                                ui.spacing_mut().item_spacing.y = 8.0;
                                for p in &cards {
                                    let height = if p.tags.is_empty() { 42.0 } else { 68.0 };
                                    let (rect, resp) =
                                        ui.allocate_exact_size(vec2(wide - 2.0, height), Sense::click_and_drag());
                                    let held = self.dragged.as_deref() == Some(p.rel.as_str());
                                    let fill = if resp.hovered() { c.code_bg } else { c.card };
                                    ui.painter()
                                        .rect(rect, 8, fill, Stroke::new(1.0, c.border), StrokeKind::Inside);
                                    let title = match p.prop("icon") {
                                        Some(i) => format!("{i}  {}", p.name),
                                        None => p.name.clone(),
                                    };
                                    ui::elided(
                                        ui.painter(),
                                        pos2(rect.left() + 12.0, rect.top() + 21.0),
                                        Align2::LEFT_CENTER,
                                        &title,
                                        theme::bold(14.0),
                                        if held { c.faint } else { c.text },
                                        wide - 30.0,
                                    );
                                    let mut tx = rect.left() + 12.0;
                                    for tag in p.tags.iter().take(3) {
                                        if tx + 30.0 + tag.chars().count() as f32 * 8.0 > rect.right() {
                                            break;
                                        }
                                        tx = pill(ui, c, pos2(tx, rect.top() + 49.0), tag, theme::color_of(tag))
                                            .right()
                                            + 5.0;
                                    }
                                    if resp.drag_started() {
                                        self.dragged = Some(p.rel.clone());
                                    }
                                    if resp.clicked() {
                                        changes.push(Change::Open(p.rel.clone()));
                                    }
                                }
                                let label = format!("+  {}", t().new_button);
                                let resp =
                                    ui.add(egui::Button::new(egui::RichText::new(label).color(c.faint)).frame(false));
                                if resp.clicked() {
                                    changes.push(Change::New(self.folder.clone(), status));
                                }
                            });
                    });
                    let area = column.response.rect.expand2(vec2(6.0, 200.0));
                    if self.dragged.is_some() && pointer.is_some_and(|p| area.contains(p)) {
                        ui.painter().rect_stroke(
                            column.response.rect.expand(5.0),
                            8,
                            Stroke::new(2.0, c.accent.gamma_multiply(0.6)),
                            StrokeKind::Outside,
                        );
                        if released && let Some(rel) = self.dragged.take() {
                            changes.push(Change::Set(rel, "status", status.to_string()));
                        }
                    }
                }
            });
        });
        if let (Some(rel), Some(p)) = (&self.dragged, pointer) {
            let name = vault.page(rel).map_or("", |p| p.name.as_str()).to_string();
            let painter = ui
                .ctx()
                .layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::unique("drag-card")));
            let rect = Rect::from_min_size(p + vec2(8.0, 4.0), vec2(220.0, 36.0));
            painter.rect(rect, 8, c.card, Stroke::new(1.0, c.accent), StrokeKind::Inside);
            ui::elided(
                &painter,
                pos2(rect.left() + 10.0, rect.center().y),
                Align2::LEFT_CENTER,
                &name,
                theme::bold(14.0),
                c.text,
                200.0,
            );
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        }
        if released || !ui.input(|i| i.pointer.any_down()) {
            self.dragged = None;
        }
    }
}
