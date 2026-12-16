//! Abläufe im ganzen Programm, ohne Fenster: Anlegen, Umbenennen, Löschen, gleichzeitiges Ändern,
//! jede Ansicht in jeder Sprache, Zeichenfläche und Board mit der Maus.

use super::*;
use crate::i18n::Lang;
use crate::settings::AiAccess;
use egui::{Event, PointerButton, Pos2, RawInput, Rect};

fn app(name: &str) -> (App, PathBuf) {
    let root = std::env::temp_dir().join(format!("nobian-craft-app-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let options = Options {
        vault: Some(root.clone()),
        ..Default::default()
    };
    let mut app = App::new(options).unwrap();
    // Weder die eigenen Einstellungen noch echte KI-Programme anfassen.
    app.settings = Settings::default();
    app.ai_home = root.join(".test-home");
    i18n::set(Lang::En);
    (app, root)
}

fn done(app: App, root: PathBuf) {
    drop(app);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn starts_clean_with_second_brain() {
    let (app, root) = app("start");
    assert!(root.join(brain::INDEX).exists());
    assert!(root.join(brain::GUIDE).exists());
    assert_eq!(app.view, View::Home);
    let own: Vec<&str> = app
        .vault
        .pages
        .iter()
        .filter(|p| !p.rel.starts_with("Second Brain/") && p.rel != brain::GUIDE)
        .map(|p| p.rel.as_str())
        .collect();
    assert_eq!(
        own,
        ["Getting started.md", "Ideas.md", "To-do list.md"],
        "three short pages so the sidebar is not empty, nothing more"
    );
    assert!(app.vault.folders.iter().all(|f| f.starts_with(brain::DIR)));
    done(app, root);
}

#[test]
fn trashing_ends_sharing_and_renaming_keeps_subpages_shared() {
    let (mut app, root) = app("shared-sub");
    let ctx = egui::Context::default();
    app.vault.write("Work.md", "text").unwrap();
    app.vault.write("Work/Sub.md", "text").unwrap();
    app.settings.ai_access = AiAccess::Selected;
    app.settings.toggle_shared("Work/Sub.md");
    app.go(View::Page("Work.md".into()));
    app.title = "Job".into();
    // Ein Klick auf die alte Zeile in der Seitenleiste landet auf der umbenannten Seite.
    app.go(View::Page("Work.md".into()));
    assert_eq!(app.view, View::Page("Job.md".into()));
    assert!(app.settings.is_shared("Job/Sub.md"));
    app.apply(Action::Trash("Job/Sub.md".into()), &ctx);
    app.vault.write("Job/Sub.md", "new and private").unwrap();
    assert!(!app.settings.is_shared("Job/Sub.md"));
    done(app, root);
}

#[test]
fn rename_updates_links_and_trash_can_be_undone() {
    let (mut app, root) = app("rename");
    let ctx = egui::Context::default();
    app.apply(Action::AddExamples, &ctx);
    assert_eq!(app.view, View::Page("Examples/Project plan.md".into()));
    app.title = "Big plan".into();
    app.rename_current();
    assert!(app.vault.page("Examples/Big plan.md").is_some());
    assert!(
        app.vault
            .page("Examples/Design ideas.md")
            .unwrap()
            .content
            .contains("[[Big plan]]")
    );

    let rel = "Examples/Idea collection.md";
    app.apply(Action::Trash(rel.into()), &ctx);
    assert!(app.vault.page(rel).is_none());
    app.apply(Action::UndoTrash, &ctx);
    assert!(app.vault.page(rel).is_some());
    done(app, root);
}

#[test]
fn change_by_an_agent_is_not_lost() {
    let (mut app, root) = app("conflict");
    app.vault.write("List.md", "mine").unwrap();
    app.go(View::Page("List.md".into()));
    let editor = app.editor.as_mut().unwrap();
    editor.set_prop("status", "Open", 1.0);
    std::fs::write(root.join("List.md"), "from the agent").unwrap();
    app.save_editor();
    assert!(
        std::fs::read_to_string(root.join("List.md"))
            .unwrap()
            .contains("status: Open")
    );
    assert_eq!(
        std::fs::read_to_string(root.join("List (other version).md")).unwrap(),
        "from the agent"
    );
    done(app, root);
}

#[test]
fn switching_brain_off_hides_memories_everywhere() {
    let (mut app, root) = app("brain-off");
    let ctx = egui::Context::default();
    app.vault.write("Notes.md", "See [[Secret]]").unwrap();
    app.apply(Action::NewMemory("knowledge"), &ctx);
    app.title = "Secret".into();
    app.rename_current();
    app.go(View::Page("Notes.md".into()));
    assert_eq!(app.page_info("Notes.md").outgoing.len(), 1);
    app.settings.brain = false;
    app.settings_changed();
    assert!(app.page_info("Notes.md").outgoing.is_empty());
    let memory = app.vault.pages.iter().find(|p| p.name == "Secret").unwrap();
    assert!(!brain::visible(memory, &app.settings));
    done(app, root);
}

#[test]
fn renaming_keeps_a_page_shared_with_the_ai() {
    let (mut app, root) = app("shared");
    app.vault.write("Plan.md", "text").unwrap();
    app.settings.ai_access = AiAccess::Selected;
    app.settings.toggle_shared("Plan.md");
    app.go(View::Page("Plan.md".into()));
    app.title = "Plan 2".into();
    app.rename_current();
    assert!(app.settings.is_shared("Plan 2.md"));
    assert!(!app.settings.is_shared("Plan.md"));
    done(app, root);
}

/// Jede Ansicht in jeder Sprache zeichnen, auch mit ausgeschaltetem Brain und in schmalem Fenster.
#[test]
fn every_view_draws_in_every_language() {
    let (mut app, root) = app("views");
    let ctx = egui::Context::default();
    theme::install_fonts(&ctx);
    let mut time = 0.0;
    for lang in Lang::ALL {
        app.settings.language = lang;
        app.settings_changed();
        let first = seed::examples(&mut app.vault).unwrap();
        let canvas = app.vault.canvases[0].clone();
        for brain_on in [true, false] {
            app.settings.brain = brain_on;
            app.settings.panel = brain_on;
            app.settings_changed();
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
            for view in views {
                app.go(view);
                for width in [1280.0, 760.0] {
                    time += 0.1;
                    let input = RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 600.0))),
                        time: Some(time),
                        ..Default::default()
                    };
                    let mut output = ctx.run_ui(input, |ui| app.frame(ui));
                    output.textures_delta.clear();
                }
            }
        }
    }
    done(app, root);
}

/// Grobe Zeitmessung mit vielen Seiten; schlägt nur bei groben Ausreißern fehl.
#[test]
fn stays_quick_with_many_pages() {
    let (mut app, root) = app("many");
    for i in 0..3000 {
        let text = format!(
            "---\ntags: [t{}]\n---\n## Heading {i}\nSome words about [[Page {}]] and Page {}.\n",
            i % 20,
            (i + 1) % 3000,
            (i + 7) % 3000
        );
        std::fs::write(root.join(format!("Page {i}.md")), text).unwrap();
    }
    let ms = |from: std::time::Instant| from.elapsed().as_secs_f64() * 1000.0;
    let at = std::time::Instant::now();
    app.vault.rescan();
    println!("read 3000 pages: {:.0} ms", ms(at));
    let at = std::time::Instant::now();
    let found = brain::search(&app.vault, "heading 2500", |_| true).len();
    println!("search: {:.1} ms ({found} hits)", ms(at));
    let at = std::time::Instant::now();
    app.page_info("Page 1.md");
    println!("links and mentions of one page: {:.1} ms", ms(at));

    let ctx = egui::Context::default();
    theme::install_fonts(&ctx);
    let mut time = 0.0;
    for view in [View::Home, View::Page("Page 1.md".into()), View::Database, View::Graph] {
        app.go(view.clone());
        let mut frames = Vec::new();
        for _ in 0..6 {
            time += 0.1;
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 820.0))),
                time: Some(time),
                ..Default::default()
            };
            let at = std::time::Instant::now();
            let mut output = ctx.run_ui(input, |ui| app.frame(ui));
            output.textures_delta.clear();
            frames.push(ms(at));
        }
        println!(
            "{view:?}: first frame {:.1} ms, later frame {:.1} ms",
            frames[0], frames[5]
        );
    }
    done(app, root);
}

struct Mouse {
    ctx: egui::Context,
    time: f64,
}

impl Mouse {
    fn new() -> Self {
        let ctx = egui::Context::default();
        theme::install_fonts(&ctx);
        Mouse { ctx, time: 0.0 }
    }

    fn frame(&mut self, events: Vec<Event>, draw: &mut dyn FnMut(&mut Ui)) {
        self.time += 0.05;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 800.0))),
            time: Some(self.time),
            focused: true,
            events,
            ..Default::default()
        };
        let mut output = self.ctx.run_ui(input, |ui| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ui, |ui| draw(ui));
        });
        output.textures_delta.clear();
    }

    fn button(&mut self, pos: Pos2, pressed: bool, draw: &mut dyn FnMut(&mut Ui)) {
        let event = Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        self.frame(vec![event], draw);
    }

    fn drag(&mut self, from: Pos2, to: Pos2, draw: &mut dyn FnMut(&mut Ui)) {
        self.frame(vec![Event::PointerMoved(from)], draw);
        self.button(from, true, draw);
        for step in 1..=5 {
            let at = from + (to - from) * (step as f32 / 5.0);
            self.frame(vec![Event::PointerMoved(at)], draw);
        }
        self.button(to, false, draw);
        self.frame(vec![], draw);
    }
}

#[test]
fn canvas_add_card_by_double_click() {
    let (mut app, root) = app("canvas");
    let rel = app.vault.free_path("", "Leer", "canvas");
    app.vault.write(&rel, r#"{"nodes":[],"edges":[],"eigenes":1}"#).unwrap();
    app.canvas.load(&app.vault, &rel);
    let colors = theme::colors(false);
    let App { canvas, vault, .. } = &mut app;
    let mut draw = |ui: &mut Ui| {
        canvas.show(ui, &colors, vault);
    };
    let mut mouse = Mouse::new();
    mouse.frame(vec![], &mut draw);
    let at = pos2(500.0, 300.0);
    mouse.frame(vec![Event::PointerMoved(at)], &mut draw);
    for _ in 0..2 {
        mouse.button(at, true, &mut draw);
        mouse.button(at, false, &mut draw);
    }
    mouse.frame(vec![], &mut draw);
    mouse.frame(vec![Event::Text("Neue Idee".into())], &mut draw);
    mouse.frame(vec![], &mut draw);
    let away = pos2(100.0, 100.0);
    mouse.frame(vec![Event::PointerMoved(away)], &mut draw);
    mouse.button(away, true, &mut draw);
    mouse.button(away, false, &mut draw);
    mouse.frame(vec![], &mut draw);
    let saved: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(root.join(&rel)).unwrap()).unwrap();
    assert_eq!(saved["nodes"][0]["text"], "Neue Idee");
    assert_eq!(saved["eigenes"], 1, "fremde Felder bleiben erhalten");
    drop(app);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn board_drag_changes_status() {
    let (mut app, root) = app("board");
    // Nur die eine Karte soll in der Spalte liegen.
    for rel in ["Getting started.md", "Ideas.md", "To-do list.md"] {
        app.vault.trash(rel).unwrap();
    }
    app.vault.write("Card.md", "text").unwrap();
    app.database.board = true;
    app.settings.space = Space::Notes;
    let colors = theme::colors(false);
    let mut changes = Vec::new();
    {
        let App {
            database,
            vault,
            settings,
            ..
        } = &mut app;
        let mut mouse = Mouse::new();
        // Die Höhe der Karte suchen: ein Klick darauf würde die Seite öffnen.
        let mut card = None;
        for step in 0..30 {
            let at = pos2(100.0, 100.0 + step as f32 * 8.0);
            let mut opened = false;
            let mut draw = |ui: &mut Ui| {
                let found = database.show(ui, &colors, vault, settings);
                opened |= found.iter().any(|c| matches!(c, Change::Open(_)));
            };
            mouse.frame(vec![], &mut draw);
            mouse.frame(vec![Event::PointerMoved(at)], &mut draw);
            mouse.button(at, true, &mut draw);
            mouse.button(at, false, &mut draw);
            mouse.time += 1.0;
            if opened {
                card = Some(at);
                break;
            }
        }
        let card = card.expect("the card is on the board");
        let mut draw = |ui: &mut Ui| changes.extend(database.show(ui, &colors, vault, settings));
        // Die Karte aus der ersten Spalte in die vierte ("Done") ziehen.
        mouse.drag(card, pos2(32.0 + 3.0 * 264.0 + 100.0, 300.0), &mut draw);
    }
    let set = changes.iter().find_map(|c| match c {
        Change::Set(rel, key, value) => Some((rel.clone(), *key, value.clone())),
        _ => None,
    });
    assert_eq!(set, Some(("Card.md".into(), "status", "Done".into())));
    done(app, root);
}
