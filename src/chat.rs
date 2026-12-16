//! Chat-Ansicht für die lokale KI.

use crate::app::{App, View};
use crate::brain::Scope;
use crate::i18n::{self, t};
use crate::markdown;
use crate::ollama::{self, Event, Question, Running};
use crate::pages::muted;
use crate::theme::{self, Colors};
use crate::ui;
use egui::{Id, Key, Modifiers, Sense, Stroke, Ui, vec2};
use serde_json::{Value, json};
use std::sync::mpsc::Receiver;

enum Line {
    You(String),
    Model(String),
    Info(String),
    Error(String),
}

#[derive(Default)]
pub struct Chat {
    checked: bool,
    listing: Option<Receiver<Event>>,
    models: Vec<String>,
    offline: bool,
    lines: Vec<Line>,
    history: Vec<Value>,
    input: String,
    running: Option<Running>,
}

impl Drop for Chat {
    fn drop(&mut self) {
        if let Some(running) = &self.running {
            running.stop();
        }
    }
}

impl App {
    fn check_models(&mut self, ctx: &egui::Context) {
        let ctx = ctx.clone();
        self.chat.checked = true;
        self.chat.offline = false;
        self.chat.listing = Some(ollama::list(self.settings.ollama.clone(), move || {
            ctx.request_repaint()
        }));
    }

    fn receive(&mut self) {
        if let Some(rx) = &self.chat.listing
            && let Ok(event) = rx.try_recv()
        {
            match event {
                Event::Models(models) => {
                    if !models.contains(&self.settings.model) {
                        // Lieber ein lokales als ein Cloud-Modell vorauswählen.
                        self.settings.model = models
                            .iter()
                            .find(|m| !m.ends_with("cloud"))
                            .or(models.first())
                            .cloned()
                            .unwrap_or_default();
                    }
                    self.chat.models = models;
                }
                _ => self.chat.offline = true,
            }
            self.chat.listing = None;
        }
        let chat = &mut self.chat;
        let Some(running) = &chat.running else { return };
        let mut done = false;
        for event in running.events.try_iter() {
            match event {
                Event::Text(text) => match chat.lines.last_mut() {
                    Some(Line::Model(answer)) => answer.push_str(&text),
                    _ => chat.lines.push(Line::Model(text)),
                },
                Event::Tool { name, detail } => {
                    let entry = crate::brain::Access {
                        time: String::new(),
                        agent: String::new(),
                        action: name,
                        detail: String::new(),
                    };
                    chat.lines
                        .push(Line::Info(format!("✔ {}  {detail}", entry.action_text())));
                }
                Event::NoTools => chat.lines.push(Line::Info(t().no_tools.to_string())),
                Event::Error(e) => chat.lines.push(Line::Error(i18n::fill(t().failed, e))),
                Event::Done(history) => {
                    chat.history = history;
                    done = true;
                }
                Event::Models(_) | Event::Offline => {}
            }
        }
        if done {
            chat.running = None;
        }
    }

    fn send(&mut self, ctx: &egui::Context) {
        let text = self.chat.input.trim().to_string();
        if text.is_empty() || self.chat.running.is_some() || self.settings.model.is_empty() {
            return;
        }
        self.save_editor();
        self.chat.input.clear();
        self.chat.lines.push(Line::You(text.clone()));
        self.chat.history.push(json!({"role": "user", "content": text}));
        let question = Question {
            address: self.settings.ollama.clone(),
            model: self.settings.model.clone(),
            root: self.vault.root.clone(),
            scope: Scope::new(&self.settings),
            language: self.settings.language,
            history: self.chat.history.clone(),
        };
        let ctx = ctx.clone();
        self.chat.running = Some(ollama::ask(question, move || ctx.request_repaint()));
    }

    pub fn chat_view(&mut self, ui: &mut Ui, c: &Colors) {
        let t = t();
        let ctx = ui.ctx().clone();
        if !self.chat.checked {
            self.check_models(&ctx);
        }
        self.receive();
        let width = (ui.available_width() - 64.0).clamp(240.0, 720.0);
        let margin = ((ui.available_width() - width) / 2.0).max(16.0);
        ui.horizontal_top(|ui| {
            ui.add_space(margin);
            ui.vertical(|ui| {
                ui.set_width(width);
                ui.add_space(14.0);
                ui.label(egui::RichText::new(t.chat_title).font(theme::bold(26.0)));
                muted(ui, c, t.chat_intro);
                ui.add_space(8.0);

                if self.chat.offline || (self.chat.listing.is_none() && self.chat.models.is_empty()) {
                    muted(ui, c, if self.chat.offline { t.ollama_off } else { t.no_models });
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui::primary_button(ui, c, t.retry).clicked() {
                            self.check_models(&ctx);
                        }
                        if ui::outline_button(ui, c, t.cmd_connect).clicked() {
                            self.actions.push(crate::app::Action::Go(View::Connect));
                        }
                    });
                    return;
                }
                if self.chat.listing.is_some() {
                    ui.spinner();
                    return;
                }
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(t.model).color(c.muted));
                    let before = self.settings.model.clone();
                    egui::ComboBox::from_id_salt("chat-model")
                        .selected_text(self.settings.model.clone())
                        .show_ui(ui, |ui| {
                            for m in &self.chat.models {
                                ui.selectable_value(&mut self.settings.model, m.clone(), m);
                            }
                        });
                    if self.settings.model != before {
                        self.persist();
                    }
                    if ui::outline_button(ui, c, t.new_chat).clicked() {
                        if let Some(running) = self.chat.running.take() {
                            running.stop();
                        }
                        self.chat.lines.clear();
                        self.chat.history.clear();
                    }
                });
                ui.add_space(6.0);

                let room = (ui.available_height() - 104.0).max(60.0);
                egui::ScrollArea::vertical()
                    .max_height(room)
                    .auto_shrink(false)
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        for line in &self.chat.lines {
                            match line {
                                Line::You(text) => {
                                    ui.add_space(10.0);
                                    egui::Frame::NONE
                                        .fill(c.code_bg)
                                        .corner_radius(10)
                                        .inner_margin(12)
                                        .show(ui, |ui| {
                                            ui.add(egui::Label::new(text).wrap().selectable(true));
                                        });
                                    ui.add_space(6.0);
                                }
                                Line::Model(text) => {
                                    let shown: Vec<String> = text.lines().map(markdown::plain).collect();
                                    ui.add(egui::Label::new(shown.join("\n")).wrap().selectable(true));
                                }
                                Line::Info(text) => {
                                    ui.label(egui::RichText::new(text).font(theme::regular(12.5)).color(c.faint));
                                }
                                Line::Error(text) => {
                                    let (_, red) = theme::tag_colors(c, 5);
                                    ui.add(egui::Label::new(egui::RichText::new(text).color(red)).wrap());
                                }
                            }
                        }
                        if self.chat.running.is_some() {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(egui::RichText::new(t.thinking).color(c.faint));
                            });
                        }
                    });

                ui.add_space(8.0);
                let id = Id::unique("chat-input");
                let composing = ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Ime(_))));
                let enter = !composing
                    && ui.memory(|m| m.has_focus(id))
                    && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
                let mut send = enter;
                egui::Frame::NONE
                    .stroke(Stroke::new(1.0, c.border))
                    .corner_radius(10)
                    .inner_margin(10)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let button = 90.0;
                            ui.add(
                                egui::TextEdit::multiline(&mut self.chat.input)
                                    .id(id)
                                    .frame(egui::Frame::NONE)
                                    .hint_text(t.chat_hint)
                                    .desired_rows(2)
                                    .return_key(egui::KeyboardShortcut::new(Modifiers::SHIFT, Key::Enter))
                                    .desired_width(ui.available_width() - button),
                            );
                            let (area, _) = ui.allocate_exact_size(vec2(button - 8.0, 30.0), Sense::hover());
                            ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if let Some(running) = &self.chat.running {
                                        if ui::outline_button(ui, c, t.stop).clicked() {
                                            running.stop();
                                            self.chat.lines.push(Line::Info(t.stopped.to_string()));
                                        }
                                    } else if ui::primary_button(ui, c, t.send).clicked() {
                                        send = true;
                                    }
                                });
                            });
                        });
                    });
                if send {
                    self.send(&ctx);
                }
            });
        });
    }
}
