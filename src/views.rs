//! Willkommen, Second Brain, Einstellungen und "KI verbinden".

use crate::app::{Action, App, View, tool_name};
use crate::connect::{self, Tool};
use crate::i18n::{self, Lang, t};
use crate::pages::{filled, heading, list_row, muted};
use crate::settings::{AiAccess, PageFont, TextSize, Theme};
use crate::sidebar::space_switch;
use crate::theme::{self, Colors};
use crate::ui::{self, Icon};
use crate::vault;
use crate::{brain, seed};
use egui::{Align2, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

/// Große Überschrift einer Übersichtsseite.
fn title(ui: &mut Ui, text: &str) {
    ui.add_space(30.0);
    ui.add(egui::Label::new(egui::RichText::new(text).font(theme::bold(32.0))).wrap());
    ui.add_space(4.0);
}

fn framed<R>(ui: &mut Ui, c: &Colors, add: impl FnOnce(&mut Ui) -> R) -> R {
    let inner = egui::Frame::NONE
        .stroke(Stroke::new(1.0, c.border))
        .corner_radius(10)
        .inner_margin(16)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        });
    ui.add_space(12.0);
    inner.inner
}

/// Kasten mit Befehl oder Text zum Kopieren.
fn code(ui: &mut Ui, c: &Colors, actions: &mut Vec<Action>, text: &str) {
    egui::Frame::NONE
        .fill(c.code_bg)
        .corner_radius(6)
        .inner_margin(10)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let label = egui::Label::new(egui::RichText::new(text).font(theme::mono(12.0)).color(c.text))
                .wrap()
                .selectable(true);
            let mut button = |ui: &mut Ui| {
                if ui::outline_button(ui, c, t().copy).clicked() {
                    actions.push(Action::Copy(text.to_string()));
                }
            };
            // Ein kurzer Befehl bekommt den Knopf in dieselbe Zeile, ein langer Text darunter.
            if !text.contains('\n') && text.chars().count() < 40 {
                ui.horizontal(|ui| {
                    ui.add(label);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), button);
                });
            } else {
                ui.add(label);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| button(ui));
            }
        });
}

/// Eine Einstellung: links Name und Erklärung, rechts der Regler.
fn setting(ui: &mut Ui, c: &Colors, label: &str, about: &str, control_width: f32, control: impl FnOnce(&mut Ui)) {
    ui.add_space(5.0);
    ui.horizontal(|ui| {
        let left = (ui.available_width() - control_width - 16.0).max(140.0);
        ui.vertical(|ui| {
            ui.set_width(left);
            ui.add_space(5.0);
            ui.add(egui::Label::new(egui::RichText::new(label).font(theme::regular(14.5))).wrap());
            if !about.is_empty() {
                ui.add(egui::Label::new(egui::RichText::new(about).font(theme::regular(12.5)).color(c.muted)).wrap());
            }
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), control);
    });
    ui.add_space(5.0);
}

fn section_title(ui: &mut Ui, c: &Colors, text: &str) {
    ui.add_space(24.0);
    ui.label(egui::RichText::new(text).font(theme::bold(16.0)));
    let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 9.0), Sense::hover());
    ui.painter()
        .hline(line.x_range(), line.center().y, Stroke::new(1.0, c.border));
}

/// Aufklappbare Erklärung auf der Willkommensseite.
fn help(app: &mut App, ui: &mut Ui, c: &Colors, id: &'static str, label: &str, body: &str) {
    let open = app.open_help.contains(id);
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, 6, c.hover);
    }
    ui::icon(
        ui.painter(),
        Rect::from_center_size(pos2(rect.left() + 13.0, rect.center().y), vec2(14.0, 14.0)),
        if open { Icon::ChevronDown } else { Icon::ChevronRight },
        c.muted,
    );
    ui.painter().text(
        pos2(rect.left() + 28.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        theme::bold(14.0),
        c.text,
    );
    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !app.open_help.remove(id) {
        app.open_help.insert(id);
    }
    if open {
        ui.horizontal(|ui| {
            ui.add_space(28.0);
            ui.vertical(|ui| {
                ui.set_width(ui.available_width() - 8.0);
                muted(ui, c, body);
                ui.add_space(8.0);
            });
        });
    }
}

impl App {
    pub fn home_view(&mut self, ui: &mut Ui, c: &Colors) {
        use chrono::Timelike;
        let t = t();
        let now = chrono::Local::now();
        let greeting = match now.hour() {
            5..=10 => t.morning,
            11..=17 => t.afternoon,
            _ => t.evening,
        };
        let mut recent: Vec<_> = self
            .vault
            .pages
            .iter()
            .filter(|p| brain::visible(p, &self.settings) && !seed::is_template_folder(&p.folder))
            .collect();
        recent.sort_by_key(|p| std::cmp::Reverse(p.modified));
        let recent: Vec<(String, String, String, String)> = recent
            .into_iter()
            .take(6)
            .map(|p| {
                (
                    p.rel.clone(),
                    p.name.clone(),
                    p.prop("icon").unwrap_or("📄").to_string(),
                    brain::folder_label(&p.folder),
                )
            })
            .collect();
        let templates: Vec<(String, String)> = self
            .vault
            .pages
            .iter()
            .filter(|p| seed::is_template_folder(&p.folder))
            .map(|p| (p.rel.clone(), p.name.clone()))
            .collect();
        let has_examples = self.vault.root.join(seed::example_folder()).exists();

        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui::column(ui, 760.0, |ui| {
                title(ui, greeting);
                muted(ui, c, &i18n::long_date(now.date_naive()));
                ui.add_space(8.0);
                muted(ui, c, t.welcome_line);
                ui.add_space(18.0);

                let mut cards: Vec<(Icon, &str, Action)> = vec![
                    (Icon::Compose, t.new_page, Action::NewPage(String::new())),
                    (Icon::Calendar, t.today_note, Action::Daily),
                    (Icon::Graph, t.graph_view, Action::Go(View::Graph)),
                    (Icon::Table, t.tables_boards, Action::Go(View::Database)),
                    (Icon::Canvas, t.canvas, Action::NewCanvas),
                    (Icon::Plug, t.cmd_connect, Action::Go(View::Connect)),
                    (Icon::Search, t.chat_title, Action::Go(View::Chat)),
                ];
                if self.settings.brain {
                    cards.insert(5, (Icon::Brain, t.second_brain, Action::Go(View::Brain)));
                }
                let width = ui.available_width();
                let per_row = if width >= 700.0 { 4 } else { 2 };
                let each = (width - 10.0 * (per_row - 1) as f32) / per_row as f32;
                let mut chosen = None;
                for (row, part) in cards.chunks(per_row).enumerate() {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        for (k, (icon, label, _)) in part.iter().enumerate() {
                            let (rect, resp) = ui::card(ui, c, vec2(each, 60.0));
                            ui::icon(
                                ui.painter(),
                                Rect::from_center_size(pos2(rect.left() + 24.0, rect.center().y), vec2(18.0, 18.0)),
                                *icon,
                                c.muted,
                            );
                            let galley = ui
                                .painter()
                                .layout(label.to_string(), theme::bold(13.5), c.text, each - 50.0);
                            ui.painter().galley(
                                pos2(rect.left() + 42.0, rect.center().y - galley.size().y / 2.0),
                                galley,
                                c.text,
                            );
                            if resp.clicked() {
                                chosen = Some(row * per_row + k);
                            }
                        }
                    });
                    ui.add_space(6.0);
                }
                if let Some(i) = chosen
                    && let Some((_, _, action)) = cards.into_iter().nth(i)
                {
                    self.actions.push(action);
                }

                if !recent.is_empty() {
                    heading(ui, t.recent);
                    for (rel, name, icon, folder) in &recent {
                        if list_row(ui, c, icon, name, folder) {
                            self.actions.push(Action::Go(View::Page(rel.clone())));
                        }
                    }
                }
                if !templates.is_empty() {
                    heading(ui, t.templates_h);
                }
                for (rel, name) in &templates {
                    if list_row(ui, c, "🗒", &i18n::fill(t.from_template, name), "") {
                        self.actions.push(Action::NewFromTemplate(rel.clone()));
                    }
                }

                heading(ui, t.how_it_works);
                muted(ui, c, t.how_hint);
                ui.add_space(4.0);
                for (id, label, body) in [
                    ("write", t.h_write, t.h_write_b),
                    ("links", t.h_links, t.h_links_b),
                    ("find", t.h_find, t.h_find_b),
                    ("brain", t.h_brain, t.h_brain_b),
                    ("connect", t.h_connect, t.h_connect_b),
                    ("cost", t.h_cost, t.h_cost_b),
                    ("files", t.h_files, t.h_files_b),
                    ("keys", t.h_keys, t.h_keys_b),
                ] {
                    help(self, ui, c, id, label, body);
                }
                if !has_examples {
                    ui.add_space(14.0);
                    if ui::outline_button(ui, c, t.add_examples).clicked() {
                        self.actions.push(Action::AddExamples);
                    }
                }
                ui.add_space(60.0);
            });
        });
    }

    fn brain_off_notice(&mut self, ui: &mut Ui, c: &Colors) {
        let t = t();
        framed(ui, c, |ui| {
            muted(ui, c, t.brain_is_off);
            ui.add_space(6.0);
            if ui::primary_button(ui, c, t.turn_on).clicked() {
                self.settings.brain = true;
                self.settings_changed();
                self.check_tools();
            }
        });
    }

    pub fn brain_view(&mut self, ui: &mut Ui, c: &Colors) {
        let t = t();
        let pages: Vec<&vault::Page> = self.vault.pages.iter().filter(|p| brain::is_memory(p)).collect();
        let memories: Vec<(String, String, String, String, &'static str)> = pages
            .iter()
            .map(|p| {
                (
                    p.rel.clone(),
                    p.name.clone(),
                    p.prop("icon").unwrap_or("▫").to_string(),
                    brain::summary_of(p),
                    brain::type_of(p),
                )
            })
            .collect();
        let index_tokens = brain::tokens(&brain::index_text(&self.vault, None));
        let full_tokens: usize = pages.iter().map(|p| brain::tokens(&p.content)).sum();
        let access = brain::recent_access(&self.vault, 12);

        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui::column(ui, 760.0, |ui| {
                title(ui, t.second_brain);
                muted(ui, c, t.brain_intro);
                ui.add_space(14.0);
                if !self.settings.brain {
                    self.brain_off_notice(ui, c);
                }
                let each = (ui.available_width() - 24.0) / 3.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    let stats = [
                        (memories.len().to_string(), t.memories),
                        (format!("~{index_tokens}"), t.tokens_overview),
                        (format!("~{full_tokens}"), t.tokens_all),
                    ];
                    for (number, label) in stats {
                        let (rect, _) = ui.allocate_exact_size(vec2(each, 86.0), Sense::hover());
                        ui.painter()
                            .rect(rect, 10, c.card, Stroke::new(1.0, c.border), StrokeKind::Inside);
                        ui.painter().text(
                            rect.min + vec2(14.0, 26.0),
                            Align2::LEFT_CENTER,
                            number,
                            theme::bold(22.0),
                            c.text,
                        );
                        let galley = ui
                            .painter()
                            .layout(label.to_string(), theme::regular(11.5), c.muted, each - 24.0);
                        ui.painter().galley(rect.min + vec2(14.0, 44.0), galley, c.muted);
                    }
                });
                ui.add_space(12.0);
                ui.horizontal_wrapped(|ui| {
                    if ui::primary_button(ui, c, t.cmd_connect).clicked() {
                        self.actions.push(Action::Go(View::Connect));
                    }
                    let resp = ui::outline_button(ui, c, t.add_memory);
                    egui::Popup::menu(&resp).show(|ui| {
                        for kind in &brain::TYPES {
                            let (label, hint) = kind.label();
                            if ui
                                .button(format!("{}  {label}", kind.icon))
                                .on_hover_text(hint)
                                .clicked()
                            {
                                self.actions.push(Action::NewMemory(kind.key));
                            }
                        }
                    });
                    if ui::outline_button(ui, c, t.view_index).clicked() {
                        self.actions.push(Action::Go(View::Page(brain::INDEX.to_string())));
                    }
                    if ui::outline_button(ui, c, t.agent_guide).clicked() {
                        self.actions.push(Action::Go(View::Page(brain::GUIDE.to_string())));
                    }
                });
                if memories.is_empty() {
                    ui.add_space(12.0);
                    muted(ui, c, t.no_memories);
                }
                for kind in &brain::TYPES {
                    let group: Vec<_> = memories.iter().filter(|m| m.4 == kind.key).collect();
                    if group.is_empty() {
                        continue;
                    }
                    heading(ui, kind.label().0);
                    for (rel, name, icon, summary, _) in group {
                        if list_row(ui, c, icon, name, summary) {
                            self.actions.push(Action::Go(View::Page(rel.clone())));
                        }
                    }
                }
                heading(ui, t.recent_access);
                if access.is_empty() {
                    muted(ui, c, t.no_access);
                }
                for a in &access {
                    list_row(
                        ui,
                        c,
                        "›",
                        &format!("{} {}", a.agent, a.action_text()),
                        &format!("{}   {}", a.detail, a.time),
                    );
                }
                ui.add_space(60.0);
            });
        });
    }

    pub fn settings_view(&mut self, ui: &mut Ui, c: &Colors) {
        let t = t();
        let mut s = self.settings.clone();
        let mut changed = false;
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui::column(ui, 680.0, |ui| {
                title(ui, t.settings);

                section_title(ui, c, t.language);
                let names = Lang::ALL.map(Lang::name);
                let current = Lang::ALL.iter().position(|l| *l == s.language).unwrap_or(0);
                let width = ui.available_width().min(420.0);
                if let Some(i) = ui::segmented(ui, c, "language", &names, current, width) {
                    s.language = Lang::ALL[i];
                    changed = true;
                }

                section_title(ui, c, t.appearance);
                let themes = [Theme::Light, Theme::Dark, Theme::System];
                setting(ui, c, t.theme, "", 330.0, |ui| {
                    let selected = themes.iter().position(|v| *v == s.theme).unwrap_or(0);
                    if let Some(i) = ui::segmented(ui, c, "theme", &[t.light, t.dark, t.system], selected, 330.0) {
                        s.theme = themes[i];
                        changed = true;
                    }
                });
                let sizes = [TextSize::Small, TextSize::Normal, TextSize::Large];
                setting(ui, c, t.text_size, "", 330.0, |ui| {
                    let selected = sizes.iter().position(|v| *v == s.text_size).unwrap_or(1);
                    if let Some(i) = ui::segmented(ui, c, "size", &[t.small, t.normal, t.large], selected, 330.0) {
                        s.text_size = sizes[i];
                        changed = true;
                    }
                });
                let fonts = [PageFont::Sans, PageFont::Serif, PageFont::Mono];
                setting(ui, c, t.page_font, "", 390.0, |ui| {
                    let selected = fonts.iter().position(|v| *v == s.page_font).unwrap_or(0);
                    if let Some(i) = ui::segmented(ui, c, "font", &[t.sans, t.serif, t.mono], selected, 390.0) {
                        s.page_font = fonts[i];
                        changed = true;
                    }
                });
                setting(ui, c, t.full_width, "", 40.0, |ui| {
                    if ui::switch(ui, c, s.full_width).clicked() {
                        s.full_width = !s.full_width;
                        changed = true;
                    }
                });

                section_title(ui, c, t.second_brain);
                setting(ui, c, t.use_brain, t.use_brain_d, 40.0, |ui| {
                    if ui::switch(ui, c, s.brain).clicked() {
                        s.brain = !s.brain;
                        changed = true;
                    }
                });
                if s.brain {
                    setting(ui, c, t.view_mode, t.view_mode_d, 260.0, |ui| {
                        // Derselbe Schalter wie in der Seitenleiste.
                        space_switch(self, ui, c, "settings-space", 260.0);
                        s.space = self.settings.space;
                    });
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new(t.ai_access).font(theme::regular(14.5)));
                    for (value, label) in [
                        (AiAccess::Everything, t.ai_everything),
                        (AiAccess::BrainOnly, t.ai_brain),
                        (AiAccess::Selected, t.ai_selected),
                    ] {
                        if ui.radio(s.ai_access == value, label).clicked() {
                            s.ai_access = value;
                            changed = true;
                        }
                    }
                    if s.ai_access == AiAccess::Selected {
                        ui.add_space(6.0);
                        muted(ui, c, t.ai_pick);
                        let folders = self
                            .vault
                            .folders
                            .iter()
                            .filter(|f| !f.contains('/') && *f != brain::DIR)
                            .map(|f| (f.clone(), format!("📁  {f}")));
                        let pages = self
                            .vault
                            .pages
                            .iter()
                            .filter(|p| p.folder.is_empty())
                            .map(|p| (p.rel.clone(), format!("{}  {}", p.prop("icon").unwrap_or("▫"), p.name)));
                        for (rel, label) in folders.chain(pages).take(200) {
                            let mut on = s.ai_shared.contains(&rel);
                            if ui.checkbox(&mut on, label).changed() {
                                s.toggle_shared(&rel);
                                changed = true;
                            }
                        }
                    }
                    ui.add_space(4.0);
                    ui.add(
                        egui::Label::new(egui::RichText::new(t.ai_note).font(theme::regular(12.5)).color(c.muted))
                            .wrap(),
                    );
                }
                ui.add_space(8.0);
                if ui::outline_button(ui, c, t.cmd_connect).clicked() {
                    self.actions.push(Action::Go(View::Connect));
                }

                section_title(ui, c, t.notes_folder);
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(self.vault.root.display().to_string())
                            .font(theme::mono(12.0))
                            .color(c.muted),
                    )
                    .wrap()
                    .selectable(true),
                );
                muted(ui, c, t.folder_note);
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    if ui::outline_button(ui, c, t.change).clicked() {
                        self.actions.push(Action::ChooseFolder);
                    }
                    if ui::outline_button(ui, c, t.add_examples).clicked() {
                        self.actions.push(Action::AddExamples);
                    }
                });

                section_title(ui, c, "Ollama");
                if ui
                    .add(egui::TextEdit::singleline(&mut s.ollama).desired_width(220.0))
                    .changed()
                {
                    changed = true;
                }
                ui.add_space(60.0);
            });
        });
        if changed {
            let space = self.settings.space;
            self.settings = s;
            self.settings.space = space;
            self.settings_changed();
        }
    }

    pub fn connect_view(&mut self, ui: &mut Ui, c: &Colors) {
        let t = t();
        let ctx = ui.ctx().clone();
        let setup = self.setup();
        let tools = self.tools.clone();
        let busy = self.connecting.as_ref().map(|c| c.0);
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui::column(ui, 760.0, |ui| {
                title(ui, t.cmd_connect);
                muted(ui, c, t.connect_intro);
                ui.add_space(14.0);
                if !self.settings.brain {
                    self.brain_off_notice(ui, c);
                }
                framed(ui, c, |ui| {
                    ui.label(egui::RichText::new(t.fits_title).font(theme::bold(15.0)));
                    muted(ui, c, t.fits_body);
                    muted(ui, c, t.free_note);
                });

                for &(tool, installed, connected) in &tools {
                    framed(ui, c, |ui| {
                        ui.horizontal(|ui| {
                            let name = if tool == Tool::ClaudeApp {
                                t.claude_app
                            } else {
                                tool_name(tool)
                            };
                            ui.label(egui::RichText::new(name).font(theme::bold(16.0)));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let (text, color) = if connected {
                                    (t.connected, 3)
                                } else if installed {
                                    (t.not_connected, 0)
                                } else {
                                    (t.not_found, 0)
                                };
                                let (bg, fg) = theme::tag_colors(c, color);
                                egui::Frame::NONE
                                    .fill(bg)
                                    .corner_radius(4)
                                    .inner_margin(egui::Margin::symmetric(7, 2))
                                    .show(ui, |ui| {
                                        ui.label(egui::RichText::new(text).font(theme::regular(12.5)).color(fg));
                                    });
                            });
                        });
                        muted(
                            ui,
                            c,
                            match tool {
                                Tool::ClaudeApp => t.claude_app_cost,
                                Tool::ClaudeCode => t.claude_code_cost,
                                Tool::Codex => t.codex_cost,
                                Tool::Hermes => t.hermes_cost,
                            },
                        );
                        ui.add_space(8.0);
                        ui.horizontal_wrapped(|ui| {
                            if busy == Some(tool) {
                                ui.spinner();
                            } else {
                                let label = if connected { t.reconnect } else { t.connect };
                                if (installed || connected) && ui::primary_button(ui, c, label).clicked() {
                                    self.set_connection(tool, true, &ctx);
                                }
                                if connected && ui::outline_button(ui, c, t.disconnect).clicked() {
                                    self.set_connection(tool, false, &ctx);
                                }
                            }
                            let open = self.open_manual == Some(tool);
                            if ui::outline_button(ui, c, t.manual).clicked() {
                                self.open_manual = (!open).then_some(tool);
                            }
                        });
                        if self.open_manual == Some(tool) {
                            ui.add_space(6.0);
                            let file = match tool {
                                Tool::ClaudeApp => "~/Library/Application Support/Claude/claude_desktop_config.json",
                                Tool::ClaudeCode => "Terminal",
                                Tool::Codex => "~/.codex/config.toml",
                                Tool::Hermes => "~/.hermes/config.yaml",
                            };
                            ui.label(egui::RichText::new(file).font(theme::mono(11.5)).color(c.faint));
                            code(ui, c, &mut self.actions, &tool.snippet(&setup));
                        }
                    });
                }
                muted(ui, c, t.backup_note);
                muted(ui, c, t.move_note);
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    if ui::outline_button(ui, c, t.test_connection).clicked() && !cfg!(test) {
                        self.connection_test = Some(match connect::test(&setup) {
                            Ok(n) => format!("✔ {}", i18n::fill(t.test_ok, n)),
                            Err(e) => i18n::fill(t.failed, e),
                        });
                    }
                    if let Some(result) = &self.connection_test {
                        ui.label(result);
                    }
                });

                ui.add_space(14.0);
                framed(ui, c, |ui| {
                    ui.label(egui::RichText::new(t.local_ai).font(theme::bold(16.0)));
                    muted(ui, c, t.local_ai_cost);
                    ui.add_space(8.0);
                    if ui::primary_button(ui, c, t.chat_here).clicked() {
                        self.actions.push(Action::Go(View::Chat));
                    }
                    ui.add_space(8.0);
                    muted(ui, c, t.launch_hint);
                    code(ui, c, &mut self.actions, "ollama launch claude");
                    code(ui, c, &mut self.actions, "ollama launch codex");
                    code(ui, c, &mut self.actions, "ollama launch hermes");
                });
                framed(ui, c, |ui| {
                    ui.label(egui::RichText::new(t.other_apps).font(theme::bold(15.0)));
                    muted(ui, c, t.other_apps_hint);
                    ui.add_space(4.0);
                    code(ui, c, &mut self.actions, &Tool::ClaudeApp.snippet(&setup));
                });
                framed(ui, c, |ui| {
                    ui.label(egui::RichText::new(t.any_agent).font(theme::bold(15.0)));
                    muted(ui, c, t.any_agent_hint);
                    ui.add_space(4.0);
                    let prompt = filled(t.self_prompt, &[&setup.exe, &setup.root]);
                    code(ui, c, &mut self.actions, &prompt);
                });
                ui.add_space(60.0);
            });
        });
    }
}
