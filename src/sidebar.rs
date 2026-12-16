//! Seitenleiste (bewusst schlank) und Kopfzeile.

use crate::app::{Action, App, View};
use crate::brain;
use crate::i18n::t;
use crate::settings::Space;
use crate::theme::{self, Colors};
use crate::ui::{self, Icon};
use crate::vault::{self, Page};
use egui::{Align2, Id, Rect, Sense, Stroke, Ui, pos2, vec2};

pub const SPACES: [Space; 3] = [Space::All, Space::Notes, Space::Brain];

/// Schalter "Alles / Notizen / Brain".
pub fn space_switch(app: &mut App, ui: &mut Ui, c: &Colors, id: &str, width: f32) {
    let t = t();
    let labels = [t.space_all, t.space_notes, t.space_brain];
    let selected = SPACES.iter().position(|s| *s == app.settings.space).unwrap_or(0);
    if let Some(i) = ui::segmented(ui, c, id, &labels, selected, width) {
        app.set_space(SPACES[i]);
    }
}

pub fn show(app: &mut App, ui: &mut Ui, c: &Colors) {
    let t = t();
    ui.spacing_mut().item_spacing.y = 1.0;
    header(app, ui, c);
    ui.add_space(6.0);
    if app.settings.brain {
        let width = ui.available_width();
        space_switch(app, ui, c, "sidebar-space", width);
        ui.add_space(6.0);
    }
    let brain_only = app.settings.brain && app.settings.space == Space::Brain;

    let search = ui::row(ui, c, Some(Icon::Search), None, t.search, false, 0.0);
    ui.painter().text(
        pos2(search.rect.right() - 8.0, search.rect.center().y),
        Align2::RIGHT_CENTER,
        "⌘K",
        theme::regular(11.5),
        c.faint,
    );
    if search.clicked() {
        app.actions.push(Action::Palette(String::new()));
    }
    if ui::row(ui, c, Some(Icon::Home), None, t.home, app.view == View::Home, 0.0).clicked() {
        app.actions.push(Action::Go(View::Home));
    }
    if app.settings.brain && app.settings.space != Space::Notes {
        let selected = app.view == View::Brain;
        if ui::row(ui, c, Some(Icon::Brain), None, t.second_brain, selected, 0.0).clicked() {
            app.actions.push(Action::Go(View::Brain));
        }
    }

    let selected = app.view == View::Graph;
    if ui::row(ui, c, Some(Icon::Graph), None, t.graph_view, selected, 0.0).clicked() {
        app.actions.push(Action::Go(View::Graph));
    }

    let height = ui.available_height() - 36.0;
    ui.add_space(10.0);
    egui::ScrollArea::vertical()
        .max_height(height - 10.0)
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            favorites(app, ui, c);
            if brain_only {
                memories(app, ui, c);
            } else {
                if section(ui, c, t.pages, true).clicked() {
                    app.actions.push(Action::NewPage(String::new()));
                }
                tree(app, ui, c, "", 0);
                if app
                    .vault
                    .pages
                    .iter()
                    .all(|p| brain::is_memory(p) || p.rel.starts_with("Second Brain/"))
                    && app.vault.canvases.is_empty()
                {
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.add_space(8.0);
                        ui.label(
                            egui::RichText::new(t.no_pages_yet)
                                .font(theme::regular(12.5))
                                .color(c.faint),
                        );
                    });
                }
            }
        });

    ui.add_space(4.0);
    let selected = app.view == View::Settings;
    if ui::row(ui, c, Some(Icon::Gear), None, t.settings, selected, 0.0).clicked() {
        app.actions.push(Action::Go(View::Settings));
    }
}

fn header(app: &mut App, ui: &mut Ui, c: &Colors) {
    let (head, _) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::hover());
    let compose = Rect::from_center_size(pos2(head.right() - 16.0, head.center().y), vec2(26.0, 26.0));
    let name_area = Rect::from_min_max(head.min, pos2(compose.left() - 4.0, head.bottom()));
    let resp = ui.interact(name_area, Id::unique("workspace"), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(name_area, 6, c.hover);
    }
    let badge = Rect::from_min_size(head.min + vec2(8.0, 5.0), vec2(22.0, 22.0));
    ui.painter().rect_filled(badge, 5, c.accent);
    ui.painter().text(
        badge.center(),
        Align2::CENTER_CENTER,
        "N",
        theme::bold(13.0),
        egui::Color32::WHITE,
    );
    let folder = app
        .vault
        .root
        .file_name()
        .map_or("Nobian Craft".into(), |n| n.to_string_lossy().to_string());
    ui::elided(
        ui.painter(),
        pos2(badge.right() + 9.0, head.center().y),
        Align2::LEFT_CENTER,
        &folder,
        theme::bold(14.0),
        c.text,
        name_area.right() - badge.right() - 14.0,
    );
    egui::Popup::menu(&resp).show(|ui| {
        ui.label(
            egui::RichText::new(app.vault.root.display().to_string())
                .font(theme::regular(11.0))
                .color(c.faint),
        );
        if ui.button(t().choose_folder).clicked() {
            app.actions.push(Action::ChooseFolder);
        }
    });
    let new = ui
        .interact(compose, Id::unique("compose"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if new.hovered() {
        ui.painter().rect_filled(compose, 5, c.hover);
    }
    ui::icon(ui.painter(), compose.shrink(5.0), Icon::Compose, c.muted);
    if new.on_hover_text(format!("{}  ⌘N", t().new_page)).clicked() {
        app.actions.push(Action::NewPage(String::new()));
    }
}

/// Überschrift eines Abschnitts, auf Wunsch mit "+".
fn section(ui: &mut Ui, c: &Colors, label: &str, plus: bool) -> egui::Response {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
    ui.painter().text(
        pos2(rect.left() + 8.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        theme::bold(12.0),
        c.faint,
    );
    let button = Rect::from_center_size(pos2(rect.right() - 14.0, rect.center().y), vec2(20.0, 20.0));
    let resp = ui.interact(button, Id::unique(("section", label)), Sense::click());
    if plus {
        if resp.hovered() {
            ui.painter().rect_filled(button, 4, c.hover);
        }
        ui::icon(ui.painter(), button.shrink(4.0), Icon::Plus, c.faint);
    }
    resp
}

type Entry = (String, String, Option<String>);

fn entry(p: &Page) -> Entry {
    (p.rel.clone(), p.name.clone(), p.prop("icon").map(str::to_string))
}

/// Zeile für eine Seite samt Kontextmenü.
fn page_row(app: &mut App, ui: &mut Ui, c: &Colors, page: &Entry, indent: f32) -> egui::Response {
    let t = t();
    let (rel, name, icon) = page;
    let selected = matches!(&app.view, View::Page(r) if r == rel);
    let resp = ui::row(ui, c, Some(Icon::Page), icon.as_deref(), name, selected, indent);
    resp.context_menu(|ui| {
        if ui.button(t.add_subpage).clicked() {
            app.actions.push(Action::NewSubPage(rel.clone()));
            ui.close();
        }
        share_button(app, ui, rel);
        if ui.button(t.move_to_trash).clicked() {
            app.actions.push(Action::Trash(rel.clone()));
            ui.close();
        }
    });
    resp
}

/// "Für die KI freigeben" – nur sinnvoll, wenn die KI nur eine Auswahl sieht.
pub fn share_button(app: &mut App, ui: &mut Ui, rel: &str) {
    if !app.settings.brain
        || app.settings.ai_access != crate::settings::AiAccess::Selected
        || rel.starts_with("Second Brain")
    {
        return;
    }
    let shared = app.settings.ai_shared.iter().any(|s| s == rel);
    let covered = !shared && app.settings.is_shared(rel);
    let label = if shared { t().stop_ai } else { t().use_for_ai };
    if !covered && ui.button(label).clicked() {
        app.settings.toggle_shared(rel);
        app.settings_changed();
        ui.close();
    }
}

fn favorites(app: &mut App, ui: &mut Ui, c: &Colors) {
    let list: Vec<Entry> = app
        .vault
        .pages
        .iter()
        .filter(|p| p.prop("favorite").or(p.prop("favorit")) == Some("true") && brain::visible(p, &app.settings))
        .map(entry)
        .collect();
    if list.is_empty() {
        return;
    }
    section(ui, c, t().favorites, false);
    for page in &list {
        if page_row(app, ui, c, page, 0.0).clicked() {
            app.actions.push(Action::Go(View::Page(page.0.clone())));
        }
    }
    ui.add_space(10.0);
}

/// Nur Second Brain: Erinnerungen nach Art.
fn memories(app: &mut App, ui: &mut Ui, c: &Colors) {
    let mut any = false;
    for kind in &brain::TYPES {
        let list: Vec<Entry> = app
            .vault
            .pages
            .iter()
            .filter(|p| brain::is_memory(p) && brain::type_of(p) == kind.key)
            .map(entry)
            .collect();
        if list.is_empty() {
            continue;
        }
        any = true;
        if section(ui, c, kind.label().0, true).clicked() {
            app.actions.push(Action::NewMemory(kind.key));
        }
        for page in &list {
            if page_row(app, ui, c, page, 0.0).clicked() {
                app.actions.push(Action::Go(View::Page(page.0.clone())));
            }
        }
        ui.add_space(8.0);
    }
    if !any && section(ui, c, t().memories, true).clicked() {
        app.actions.push(Action::NewMemory("knowledge"));
    }
}

/// Seitenbaum: Ordner mit gleichnamiger Seite erscheinen als Seite mit Unterseiten.
fn tree(app: &mut App, ui: &mut Ui, c: &Colors, parent: &str, depth: usize) {
    if depth > 8 {
        return;
    }
    let t = t();
    let indent = depth as f32 * 14.0;
    let folders: Vec<String> = app
        .vault
        .folders
        .iter()
        .filter(|f| vault::parent_of(f) == parent && !(parent.is_empty() && *f == brain::DIR))
        .cloned()
        .collect();
    let pages: Vec<Entry> = app
        .vault
        .pages
        .iter()
        .filter(|p| p.folder == parent)
        .map(entry)
        .collect();

    for page in &pages {
        let sub = page.0.trim_end_matches(".md").to_string();
        let has_children = folders.contains(&sub);
        let open = app.expanded.contains(&sub);
        let resp = page_row(app, ui, c, page, indent + if has_children { 14.0 } else { 0.0 });
        let mut toggled = false;
        if has_children {
            let chevron = Rect::from_center_size(
                pos2(resp.rect.left() + indent + 12.0, resp.rect.center().y),
                vec2(14.0, 14.0),
            );
            let hit = ui.interact(chevron, Id::unique(("chevron", &sub)), Sense::click());
            ui::icon(
                ui.painter(),
                chevron.shrink(1.0),
                if open { Icon::ChevronDown } else { Icon::ChevronRight },
                c.faint,
            );
            if hit.clicked() {
                toggled = true;
                if !app.expanded.remove(&sub) {
                    app.expanded.insert(sub.clone());
                }
            }
        }
        if resp.clicked() && !toggled {
            app.actions.push(Action::Go(View::Page(page.0.clone())));
        }
        if has_children && app.expanded.contains(&sub) {
            tree(app, ui, c, &sub, depth + 1);
        }
    }
    for folder in &folders {
        if pages.iter().any(|(rel, _, _)| rel.trim_end_matches(".md") == folder) {
            continue;
        }
        let name = folder.rsplit('/').next().unwrap_or(folder).to_string();
        let open = app.expanded.contains(folder);
        let chevron = if open { Icon::ChevronDown } else { Icon::ChevronRight };
        let resp = ui::row(ui, c, Some(chevron), None, &name, false, indent);
        if resp.clicked() && !app.expanded.remove(folder) {
            app.expanded.insert(folder.clone());
        }
        resp.context_menu(|ui| {
            if ui.button(t.new_page_here).clicked() {
                app.expanded.insert(folder.clone());
                app.actions.push(Action::NewPage(folder.clone()));
                ui.close();
            }
            if ui.button(t.show_as_table).clicked() {
                app.database.folder = folder.clone();
                app.actions.push(Action::Go(View::Database));
                ui.close();
            }
            share_button(app, ui, folder);
        });
        if open {
            tree(app, ui, c, folder, depth + 1);
        }
    }
    for rel in app.vault.canvases.clone() {
        if vault::parent_of(&rel) != parent {
            continue;
        }
        let selected = matches!(&app.view, View::Canvas(r) if *r == rel);
        let resp = ui::row(ui, c, Some(Icon::Canvas), None, &vault::stem_of(&rel), selected, indent);
        if resp.clicked() {
            app.actions.push(Action::Go(View::Canvas(rel.clone())));
        }
        resp.context_menu(|ui| {
            if ui.button(t.move_to_trash).clicked() {
                app.actions.push(Action::Trash(rel.clone()));
                ui.close();
            }
        });
    }
}

// ------------------------------------------------------------------ Kopfzeile

pub fn topbar(app: &mut App, ui: &mut Ui, c: &Colors) {
    let t = t();
    ui.horizontal(|ui| {
        ui.set_height(30.0);
        if !app.sidebar_open && ui::icon_button(ui, c, Icon::ChevronRight, t.show_sidebar).clicked() {
            app.sidebar_open = true;
        }
        if app.sidebar_open && ui::icon_button(ui, c, Icon::Handle, t.hide_sidebar).clicked() {
            app.sidebar_open = false;
        }
        if app.can_go_back() && ui::icon_button(ui, c, Icon::Back, t.back).clicked() {
            app.back();
        }
        ui.add_space(4.0);
        let crumbs: Vec<String> = match &app.view {
            View::Home => vec![t.home.into()],
            View::Graph => vec![t.graph_view.into()],
            View::Database => vec![t.tables_boards.into()],
            View::Brain => vec![t.second_brain.into()],
            View::Connect => vec![t.cmd_connect.into()],
            View::Settings => vec![t.settings.into()],
            View::Chat => vec![t.chat_title.into()],
            View::Page(rel) | View::Canvas(rel) => {
                let path = rel.rsplit_once('.').map_or(rel.as_str(), |(s, _)| s);
                let folder = vault::parent_of(path);
                let mut parts: Vec<String> = match folder.as_str() {
                    "" => Vec::new(),
                    f => brain::folder_label(f).split('/').map(str::to_string).collect(),
                };
                parts.push(vault::stem_of(rel));
                parts
            }
        };
        // Lange Pfade vorne kürzen, damit die Knöpfe rechts Platz behalten.
        let skip = crumbs.len().saturating_sub(3);
        for (i, part) in crumbs.iter().enumerate().skip(skip) {
            if i > skip {
                ui.label(egui::RichText::new("/").color(c.faint));
            }
            let color = if i + 1 == crumbs.len() { c.text } else { c.muted };
            ui.label(egui::RichText::new(brain::clip(part, 28)).color(color));
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(8.0);
            match app.view.clone() {
                View::Page(rel) => page_tools(app, ui, c, &rel),
                View::Canvas(rel) => {
                    let resp = ui::icon_button(ui, c, Icon::Dots, "");
                    egui::Popup::menu(&resp).show(|ui| {
                        if ui.button(t.move_to_trash).clicked() {
                            app.actions.push(Action::Trash(rel.clone()));
                        }
                    });
                }
                View::Graph if app.settings.brain => space_switch(app, ui, c, "graph-space", 240.0),
                _ => {}
            }
        });
    });
}

fn page_tools(app: &mut App, ui: &mut Ui, c: &Colors, rel: &str) {
    let t = t();
    let favorite = app
        .vault
        .page(rel)
        .is_some_and(|p| p.prop("favorite").or(p.prop("favorit")) == Some("true"));
    let panel = ui::icon_button(ui, c, Icon::Panel, t.side_panel);
    if app.settings.panel {
        ui.painter()
            .rect_stroke(panel.rect, 5, Stroke::new(1.0, c.accent), egui::StrokeKind::Inside);
    }
    if panel.clicked() {
        app.settings.panel = !app.settings.panel;
        app.persist();
    }
    let more = ui::icon_button(ui, c, Icon::Dots, t.more);
    egui::Popup::menu(&more).show(|ui| {
        ui.set_min_width(190.0);
        if ui.button(t.add_subpage).clicked() {
            app.actions.push(Action::NewSubPage(rel.to_string()));
        }
        if ui.button(t.save_as_template).clicked()
            && let Some(e) = &app.editor
        {
            let name = vault::stem_of(&e.rel);
            let content = e.content();
            match app.vault.create(crate::seed::template_folder(), &name, &content) {
                Ok(_) => {
                    app.stamp += 1;
                    app.note(t.template_saved);
                }
                Err(e) => app.note(&crate::i18n::fill(t.failed, e)),
            }
        }
        if ui.button(t.copy_markdown).clicked()
            && let Some(e) = &app.editor
        {
            app.actions.push(Action::Copy(e.content()));
        }
        share_button(app, ui, rel);
        ui.separator();
        if ui.button(t.move_to_trash).clicked() {
            app.actions.push(Action::Trash(rel.to_string()));
        }
    });
    let source = app.editor.as_ref().is_some_and(|e| e.source_mode);
    let code = ui::icon_button(ui, c, Icon::Code, t.source_view);
    if source {
        ui.painter()
            .rect_stroke(code.rect, 5, Stroke::new(1.0, c.accent), egui::StrokeKind::Inside);
    }
    if code.clicked()
        && let Some(e) = &mut app.editor
    {
        e.toggle_source();
    }
    let tip = if favorite { t.remove_favorite } else { t.add_favorite };
    let star = ui::icon_button(ui, c, Icon::Star, tip);
    if favorite {
        ui::icon(
            ui.painter(),
            star.rect.shrink(5.5),
            Icon::Star,
            egui::Color32::from_rgb(233, 168, 0),
        );
    }
    if star.clicked() {
        let now = ui.input(|i| i.time);
        if let Some(e) = &mut app.editor {
            e.set_prop("favorit", "", now);
            e.set_prop("favorite", if favorite { "" } else { "true" }, now);
        }
        app.save_editor();
    }
    if app.editor.as_ref().is_some_and(|e| !e.dirty) {
        ui.label(egui::RichText::new(t.saved).font(theme::regular(12.0)).color(c.faint));
    }
}
