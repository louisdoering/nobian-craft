//! Spielt Klicks und Tastendrücke ohne Fenster durch.

use super::*;
use egui::{Event, PointerButton, Pos2, RawInput};

struct Sim {
    ctx: egui::Context,
    editor: Editor,
    pages: Vec<String>,
    time: f64,
    clicked: Option<Target>,
}

impl Sim {
    fn new(source: &str) -> Self {
        let ctx = egui::Context::default();
        theme::install_fonts(&ctx);
        let mut sim = Sim {
            ctx,
            editor: Editor::load("Test.md", source),
            pages: vec!["Projektplan".into(), "Leseliste".into()],
            time: 0.0,
            clicked: None,
        };
        sim.frame(vec![]);
        sim.frame(vec![]);
        sim
    }

    fn frame(&mut self, events: Vec<Event>) {
        self.time += 0.5;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 800.0))),
            time: Some(self.time),
            focused: true,
            events,
            ..Default::default()
        };
        let colors = theme::colors(false);
        let (editor, pages, clicked) = (&mut self.editor, &self.pages, &mut self.clicked);
        let mut output = self.ctx.run_ui(input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.add_space(100.0);
                    ui.vertical(|ui| {
                        let refs = Refs {
                            pages,
                            preview: &|_| None,
                        };
                        if let Some(t) = editor.show(ui, &colors, 700.0, &refs) {
                            *clicked = Some(t);
                        }
                    });
                });
            });
        });
        output.textures_delta.clear();
    }

    fn settle(&mut self) {
        self.frame(vec![]);
        self.frame(vec![]);
    }

    fn click(&mut self, pos: Pos2) {
        self.frame(vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            self.frame(vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
        }
        self.settle();
    }

    /// Klick rechts neben den Text eines Blocks: Cursor ans Zeilenende.
    fn click_end(&mut self, block: usize) {
        let rect = self.editor.rects[block].1;
        self.click(pos2(rect.right() - 10.0, rect.center().y));
    }

    fn key(&mut self, key: Key) {
        self.frame(vec![Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }]);
        self.frame(vec![Event::Key {
            key,
            physical_key: None,
            pressed: false,
            repeat: false,
            modifiers: Modifiers::NONE,
        }]);
        self.settle();
    }

    fn type_text(&mut self, text: &str) {
        for c in text.chars() {
            self.frame(vec![Event::Text(c.to_string())]);
            self.frame(vec![]);
        }
        self.settle();
    }

    fn content(&self) -> String {
        self.editor.content()
    }
}

#[test]
fn click_and_type() {
    let mut s = Sim::new("Erste Zeile\nZweite");
    s.click_end(0);
    s.type_text("!");
    assert_eq!(s.content(), "Erste Zeile!\nZweite");
}

#[test]
fn enter_lists_and_backspace() {
    let mut s = Sim::new("Start\nEnde");
    s.click_end(0);
    s.key(Key::Enter);
    s.type_text("- eins");
    assert_eq!(s.content(), "Start\n- eins\nEnde");
    s.key(Key::Enter);
    s.type_text("zwei");
    assert_eq!(s.content(), "Start\n- eins\n- zwei\nEnde");
    // Leerer Listenpunkt + Enter beendet die Liste.
    s.key(Key::Enter);
    s.key(Key::Enter);
    s.type_text("Text");
    assert_eq!(s.content(), "Start\n- eins\n- zwei\nText\nEnde");
}

#[test]
fn backspace_merges_blocks() {
    let mut s = Sim::new("Hallo\nWelt");
    s.click_end(1);
    s.key(Key::Home);
    s.key(Key::Backspace);
    assert_eq!(s.content(), "HalloWelt");
    s.type_text(" ");
    assert_eq!(s.content(), "Hallo Welt");
}

#[test]
fn slash_menu_turns_block_into_todo() {
    let mut s = Sim::new("");
    s.click(pos2(200.0, s.editor.rects[0].1.bottom() + 30.0));
    s.type_text("/To-d");
    s.key(Key::Enter);
    s.type_text("Milch");
    assert_eq!(s.content(), "- [ ] Milch");
}

#[test]
fn link_autocomplete_and_follow() {
    let mut s = Sim::new("Siehe ");
    s.click_end(0);
    s.type_text("[[Proj");
    s.key(Key::Enter);
    assert_eq!(s.content(), "Siehe [[Projektplan]]");
    // Fokus verlassen, dann den fertigen Link anklicken.
    s.key(Key::Escape);
    let rect = s.editor.rects[0].1;
    s.click(pos2(rect.left() + 70.0, rect.top() + 12.0));
    assert_eq!(s.clicked, Some(Target::Page("Projektplan".into())));
}

#[test]
fn arrows_move_between_blocks() {
    let mut s = Sim::new("oben\nunten");
    s.click_end(1);
    s.key(Key::ArrowUp);
    s.type_text("1");
    s.key(Key::ArrowDown);
    s.type_text("2");
    assert_eq!(s.content(), "oben1\n2unten");
}

#[test]
fn checkbox_click_and_front_matter_untouched() {
    let mut s = Sim::new("---\nstatus: Offen\n---\n- [ ] a");
    let rect = s.editor.rects[0].1;
    s.click(pos2(rect.left() + 10.0, rect.center().y));
    assert_eq!(s.content(), "---\nstatus: Offen\n---\n- [x] a");
}

#[test]
fn pasting_lines_makes_blocks() {
    let mut s = Sim::new("");
    s.click(pos2(200.0, s.editor.rects[0].1.bottom() + 30.0));
    s.frame(vec![Event::Paste("# Titel\n- a\n- b".into())]);
    s.settle();
    assert_eq!(s.content(), "# Titel\n- a\n- b");
    assert_eq!(s.editor.blocks.len(), 3);
}

#[test]
fn undo_and_redo_whole_page() {
    let mut s = Sim::new("Hallo\nWelt");
    s.click_end(1);
    s.key(Key::Home);
    s.key(Key::Backspace);
    assert_eq!(s.content(), "HalloWelt");
    let undo = |s: &mut Sim, modifiers: Modifiers| {
        s.frame(vec![Event::Key {
            key: Key::Z,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }]);
        s.settle();
    };
    undo(&mut s, Modifiers::COMMAND);
    assert_eq!(s.content(), "Hallo\nWelt");
    undo(&mut s, Modifiers::COMMAND | Modifiers::SHIFT);
    assert_eq!(s.content(), "HalloWelt");
}
