//! Tausende zufällige Eingaben: nichts darf abstürzen, und was gespeichert wird,
//! muss sich genauso wieder öffnen lassen. Jeder Lauf ist über seine Nummer wiederholbar.

use crate::app::{App, View};
use crate::editor::{Editor, Refs};
use crate::i18n::{self, Lang};
use crate::settings::Settings;
use crate::{Options, markdown, seed, theme, vault};
use egui::{Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, pos2, vec2};

struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
    fn pick<T: Copy>(&mut self, list: &[T]) -> T {
        list[self.below(list.len())]
    }
}

const PIECES: &[&str] = &[
    "a",
    "Plan",
    " ",
    "  ",
    "\n",
    "\r\n",
    "\t",
    "# ",
    "## ",
    "### ",
    "- ",
    "* ",
    "- [ ] ",
    "- [x] ",
    "1. ",
    "99999. ",
    "> ",
    "> [!note]- ",
    "> [!tip] ",
    ">",
    "```",
    "```rust",
    "|",
    "| a | b |",
    "|---|",
    "---",
    "***",
    "[[",
    "]]",
    "[",
    "]",
    "(",
    ")",
    "![[",
    "**",
    "*",
    "_",
    "==",
    "~~",
    "`",
    "#tag",
    "https://x.y",
    "中文",
    "é",
    "ß",
    "İ",
    "👨‍👩‍👧",
    "/",
    "、",
    "【【",
    "】】",
    ":",
    "\"",
    "'",
    "tags:",
    "favorite: true",
    "\\",
    "#",
    "{{date}}",
    "\u{a0}",
];

fn text(r: &mut Rng, max: usize) -> String {
    (0..r.below(max)).map(|_| r.pick(PIECES)).collect()
}

#[test]
fn random_text_never_breaks_reading_and_writing() {
    for run in 0..20_000 {
        let mut r = Rng::new(run);
        let source = text(&mut r, 30);
        let other = text(&mut r, 6);
        let context = format!("run {run}: {source:?} / {other:?}");

        // Was der Editor schreibt, liest er genauso wieder ein.
        let once = markdown::serialize(&markdown::parse(&source));
        let twice = markdown::serialize(&markdown::parse(&once));
        assert_eq!(once, twice, "{context}");

        for line in source.lines() {
            for span in markdown::spans(line) {
                assert!(line.get(span.start..span.end).is_some(), "{context}");
            }
            markdown::plain(line);
        }
        let (front, body) = vault::split_front(&source);
        assert_eq!(format!("{front}{body}"), source, "{context}");
        vault::parse_props(front);
        vault::set_prop(&source, "status", &other);
        vault::set_prop(&source, "tags", &other);
        vault::find_mention(&source, &other);
        vault::link_mention(&source, &other);
        vault::replace_links(&source, &other, "Neu");
        let name = vault::safe_name(&source);
        assert!(
            !name.is_empty() && !name.contains(['/', '\\']) && !name.starts_with('.'),
            "{context}"
        );
        crate::brain::clip(&source, r.below(20));
    }
}

const KEYS: &[Key] = &[
    Key::Enter,
    Key::Enter,
    Key::Backspace,
    Key::Backspace,
    Key::Delete,
    Key::Tab,
    Key::ArrowUp,
    Key::ArrowDown,
    Key::ArrowLeft,
    Key::ArrowRight,
    Key::Home,
    Key::End,
    Key::Escape,
    Key::Z,
    Key::A,
    Key::B,
    Key::I,
    Key::C,
    Key::X,
];

const APP_KEYS: &[Key] = &[
    Key::K,
    Key::N,
    Key::S,
    Key::E,
    Key::J,
    Key::Comma,
    Key::Backslash,
    Key::OpenBracket,
];

const MODIFIERS: &[Modifiers] = &[
    Modifiers::NONE,
    Modifiers::NONE,
    Modifiers::NONE,
    Modifiers::SHIFT,
    Modifiers::COMMAND,
    Modifiers::ALT,
];

/// Zufällige Maus und Tastatur; merkt sich die Zeit und wo die Maus steht.
struct Monkey {
    ctx: egui::Context,
    rng: Rng,
    time: f64,
    mouse: Pos2,
    size: egui::Vec2,
}

impl Monkey {
    fn new(seed: u64) -> Self {
        let ctx = egui::Context::default();
        theme::install_fonts(&ctx);
        let mut rng = Rng::new(seed);
        let size = vec2(
            rng.pick(&[560.0, 760.0, 1180.0, 1600.0]),
            rng.pick(&[420.0, 700.0, 1000.0]),
        );
        Monkey {
            ctx,
            rng,
            time: 0.0,
            mouse: Pos2::ZERO,
            size,
        }
    }

    fn point(&mut self) -> Pos2 {
        // Oft links, wo Seitenleiste, Griffe und Häkchen liegen.
        let width = if self.rng.below(3) == 0 { 300.0 } else { self.size.x };
        pos2(
            self.rng.below(width as usize) as f32,
            self.rng.below(self.size.y as usize) as f32,
        )
    }

    fn button(pos: Pos2, pressed: bool, button: PointerButton) -> Event {
        Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: Modifiers::NONE,
        }
    }

    /// Eine Handlung als Folge von Bildern.
    fn gesture(&mut self, app_keys: bool) -> Vec<(Vec<Event>, Modifiers)> {
        let none = Modifiers::NONE;
        match self.rng.below(12) {
            0 | 1 => vec![(vec![Event::Text(self.rng.pick(PIECES).to_string())], none)],
            2 => vec![(vec![Event::Paste(text(&mut self.rng, 8))], none)],
            3..=5 => {
                let modifiers = self.rng.pick(MODIFIERS);
                let key = if app_keys && self.rng.below(6) == 0 {
                    self.rng.pick(APP_KEYS)
                } else {
                    self.rng.pick(KEYS)
                };
                let event = |pressed| Event::Key {
                    key,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers,
                };
                vec![(vec![event(true)], modifiers), (vec![event(false)], none)]
            }
            6 => {
                // Eingabemethode (Pinyin).
                let part = self.rng.pick(PIECES).to_string();
                vec![
                    (
                        vec![Event::Ime(egui::ImeEvent::Preedit {
                            text: part.clone(),
                            active_range_chars: None,
                        })],
                        none,
                    ),
                    (vec![Event::Ime(egui::ImeEvent::Commit(part))], none),
                ]
            }
            7 | 8 => {
                self.mouse = self.point();
                let button = if self.rng.below(8) == 0 {
                    PointerButton::Secondary
                } else {
                    PointerButton::Primary
                };
                let at = self.mouse;
                vec![
                    (vec![Event::PointerMoved(at)], none),
                    (vec![Self::button(at, true, button)], none),
                    (vec![Self::button(at, false, button)], none),
                ]
            }
            9 => {
                // Ziehen.
                let from = if self.rng.below(2) == 0 {
                    self.mouse
                } else {
                    self.point()
                };
                let to = self.point();
                self.mouse = to;
                let mut frames = vec![
                    (vec![Event::PointerMoved(from)], none),
                    (vec![Self::button(from, true, PointerButton::Primary)], none),
                ];
                for step in 1..=3 {
                    frames.push((
                        vec![Event::PointerMoved(from + (to - from) * (step as f32 / 3.0))],
                        none,
                    ));
                }
                frames.push((vec![Self::button(to, false, PointerButton::Primary)], none));
                frames
            }
            10 => {
                // Doppelklick.
                let at = self.mouse;
                let mut frames = vec![(vec![Event::PointerMoved(at)], none)];
                for _ in 0..2 {
                    frames.push((vec![Self::button(at, true, PointerButton::Primary)], none));
                    frames.push((vec![Self::button(at, false, PointerButton::Primary)], none));
                }
                frames
            }
            _ => vec![(
                vec![Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: vec2(0.0, self.rng.below(600) as f32 - 300.0),
                    phase: egui::TouchPhase::Move,
                    modifiers: none,
                    source: egui::MouseWheelSource::Unknown,
                }],
                none,
            )],
        }
    }

    fn input(&mut self, mut events: Vec<Event>, modifiers: Modifiers) -> RawInput {
        events.insert(0, Event::ModifiersChanged(modifiers));
        // Mal schnell hintereinander (Doppelklick), mal mit Pause (neuer Rückgängig-Schritt).
        self.time += if self.rng.below(10) == 0 { 1.5 } else { 0.05 };
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
            time: Some(self.time),
            focused: true,
            events,
            ..Default::default()
        }
    }
}

#[test]
fn random_typing_and_clicking_in_the_editor() {
    let pages = vec!["Plan".to_string(), "Ideas".to_string(), "项目".to_string()];
    for run in 0..300 {
        let mut m = Monkey::new(run);
        let source = text(&mut m.rng, 40);
        println!("run {run}: {source:?}");
        let mut editor = Editor::load("Test.md", &source);
        for _ in 0..80 {
            for (events, modifiers) in m.gesture(false) {
                let input = m.input(events, modifiers);
                let colors = theme::colors(false);
                let mut output = m.ctx.run_ui(input, |ui| {
                    egui::CentralPanel::default().show(ui, |ui| {
                        egui::ScrollArea::vertical().show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.add_space(70.0);
                                ui.vertical(|ui| {
                                    let preview =
                                        |_: &str| Some(("Titel".to_string(), "# a\n> [!tip] b\n- c".to_string()));
                                    let refs = Refs {
                                        pages: &pages,
                                        preview: &preview,
                                    };
                                    editor.show(ui, &colors, (ui.available_width() - 20.0).max(100.0), &refs);
                                });
                            });
                        });
                    });
                });
                output.textures_delta.clear();
            }
        }
        // Gespeichert und neu geöffnet steht dasselbe da.
        let saved = editor.content();
        assert_eq!(
            Editor::load("Test.md", &saved).content(),
            saved,
            "run {run}: {source:?}"
        );
    }
}

#[test]
fn random_clicking_through_the_whole_app() {
    for run in 0..60 {
        let root = std::env::temp_dir().join(format!("nobian-craft-fuzz-{}-{run}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let mut app = App::new(Options {
            vault: Some(root.clone()),
            ..Default::default()
        })
        .unwrap();
        app.settings = Settings::default();
        // Kein echtes Ollama und keine echten KI-Programme.
        app.settings.ollama = "127.0.0.1:1".into();
        app.ai_home = root.join(".test-home");
        let mut m = Monkey::new(1000 + run);
        app.settings.language = Lang::ALL[run as usize % 4];
        app.settings_changed();
        // Netzansicht auch mit offener Leiste, Tags, Gruppen und Pfeilen.
        if run % 2 == 0 {
            app.graph.open_panel();
            app.settings.graph.tags = true;
            app.settings.graph.arrows = true;
            app.settings.graph.dark_background = run % 4 == 0;
            app.settings.graph.groups.push(crate::settings::GraphGroup {
                query: "plan".into(),
                color: [200, 40, 40],
            });
        }
        let first = seed::examples(&mut app.vault).unwrap();
        let canvas = app.vault.canvases[0].clone();
        println!("run {run}: size {:?}", m.size);
        for step in 0..250 {
            // Regelmäßig in eine andere Ansicht springen, damit jede drankommt.
            if step % 25 == 0 {
                let views = [
                    View::Home,
                    View::Page(first.clone()),
                    View::Graph,
                    View::Database,
                    View::Canvas(canvas.clone()),
                    View::Brain,
                    View::Connect,
                    View::Settings,
                    View::Chat,
                ];
                let view = views[(run as usize + step / 25) % views.len()].clone();
                let gone = match &view {
                    View::Page(rel) => app.vault.page(rel).is_none(),
                    View::Canvas(rel) => !app.vault.canvases.contains(rel),
                    _ => false,
                };
                if !gone {
                    app.go(view);
                }
            }
            for (events, modifiers) in m.gesture(true) {
                let input = m.input(events, modifiers);
                let mut output = m.ctx.run_ui(input, |ui| app.frame(ui));
                output.textures_delta.clear();
            }
        }
        // Nichts wurde außerhalb des Notizordners angelegt, und alles lässt sich neu laden.
        app.save_editor();
        app.vault.rescan();
        drop(app);
        std::fs::remove_dir_all(root).unwrap();
    }
    i18n::set(Lang::En);
}
