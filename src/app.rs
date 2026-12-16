//! Das Programmfenster: Zustand, Navigation, Speichern, Suche und Hintergrundarbeit.

use crate::canvas::Canvas;
use crate::connect::{Setup, Tool};
use crate::database::{Change, Database};
use crate::editor::Editor;
use crate::graph::{self, Graph};
use crate::i18n::{self, fill, t};
use crate::markdown::{Kind, Target};
use crate::settings::{self, Settings, Space, TextSize, Theme};
use crate::theme::{self, Colors};
use crate::ui;
use crate::vault::{self, TRASH, Vault};
use crate::{Options, brain, chat, seed, sidebar};
use egui::{Align2, Id, Key, Modifiers, Sense, Ui, pos2, vec2};
use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};

#[derive(Clone, PartialEq, Debug)]
pub enum View {
    Home,
    Page(String),
    Graph,
    Database,
    Canvas(String),
    Brain,
    Connect,
    Settings,
    Chat,
}

pub enum Action {
    Go(View),
    Link(Target),
    NewPage(String),
    NewSubPage(String),
    NewFromTemplate(String),
    NewCanvas,
    Daily,
    Trash(String),
    UndoTrash,
    Palette(String),
    ToggleTheme,
    ChooseFolder,
    NewMemory(&'static str),
    Copy(String),
    AddExamples,
}

struct Palette {
    query: String,
    selected: usize,
    focus: bool,
}

struct Toast {
    text: String,
    until: f64,
    undo: bool,
}

/// Was zu einer Seite gehört und nicht in jedem Bild neu gesucht werden soll.
pub struct PageInfo {
    pub names: Vec<String>,
    /// (Pfad, Name, Symbol, Zeile)
    pub backlinks: Vec<(String, String, String, String)>,
    pub mentions: Vec<(String, String, String, String)>,
    pub outgoing: Vec<(String, String, String)>,
}

/// Beobachtet den Notizordner in einem eigenen Faden, damit die Oberfläche nie darauf wartet.
struct Watcher {
    root: PathBuf,
    changed: Arc<AtomicBool>,
    alive: Arc<()>,
}

impl Watcher {
    fn start(root: PathBuf, ctx: egui::Context) -> Self {
        let changed = Arc::new(AtomicBool::new(false));
        let alive = Arc::new(());
        let (flag, lives, dir) = (changed.clone(), Arc::downgrade(&alive), root.clone());
        std::thread::spawn(move || {
            let mut last = vault::disk_signature(&dir);
            loop {
                std::thread::sleep(std::time::Duration::from_millis(900));
                if lives.upgrade().is_none() {
                    break;
                }
                let now = vault::disk_signature(&dir);
                if now != last {
                    last = now;
                    flag.store(true, Ordering::Relaxed);
                    ctx.request_repaint();
                }
            }
        });
        Watcher { root, changed, alive }
    }
}

/// Läuft gerade: (Programm, verbinden oder trennen, Ergebnis).
type Connecting = (Tool, bool, Receiver<Result<(), String>>);

pub struct App {
    pub vault: Vault,
    pub settings: Settings,
    pub view: View,
    history: Vec<View>,
    pub editor: Option<Editor>,
    pub title: String,
    pub focus_title: bool,
    pub new_prop: Option<(String, String)>,
    pub expanded: HashSet<String>,
    pub sidebar_open: bool,
    palette: Option<Palette>,
    pub graph: Graph,
    pub database: Database,
    pub canvas: Canvas,
    pub chat: chat::Chat,
    /// Ort, an dem die KI-Programme ihre Einstellungen haben.
    pub ai_home: PathBuf,
    /// (Programm, gefunden, verbunden)
    pub tools: Vec<(Tool, bool, bool)>,
    pub connecting: Option<Connecting>,
    pub open_manual: Option<Tool>,
    pub connection_test: Option<String>,
    pub open_help: HashSet<&'static str>,
    toast: Option<Toast>,
    trashed: Option<(PathBuf, String)>,
    /// Zuletzt umbenannte Seite: (alter, neuer Pfad).
    renamed: Option<(String, String)>,
    /// Zählt Änderungen, damit Ansichten wissen, wann sie neu rechnen müssen.
    pub stamp: u64,
    pub actions: Vec<Action>,
    info: Option<(u64, String, Rc<PageInfo>)>,
    watcher: Option<Watcher>,
    styled: Option<bool>,
    theme_set: Option<Theme>,
    screenshot: Option<PathBuf>,
    zoom: Option<f32>,
    picture: Arc<Mutex<Option<Arc<egui::ColorImage>>>>,
    frames: u32,
    temp_dir: Option<PathBuf>,
}

impl App {
    pub fn new(options: Options) -> Result<Self, Box<dyn std::error::Error>> {
        let quiet = options.screenshot.is_some();
        // Für Bildschirmfotos ein Wegwerf-Ordner: nichts Persönliches anfassen.
        let temp_dir = quiet.then(|| std::env::temp_dir().join(format!("nobion-craft-foto-{}", std::process::id())));
        let mut settings = if quiet { Settings::default() } else { Settings::load() };
        if options.dark {
            settings.theme = Theme::Dark;
        }
        if let Some(lang) = options.lang {
            settings.language = lang;
        }
        if let Some(space) = options.space {
            settings.space = space;
        }
        settings.panel |= options.panel;
        i18n::set(settings.language);
        let root = options
            .vault
            .clone()
            .or_else(|| temp_dir.as_ref().map(|t| t.join("Nobion Craft")))
            .unwrap_or_else(|| settings.vault_path());
        let mut vault = open_vault(root)?;
        if quiet && options.vault.is_none() {
            seed::examples(&mut vault);
        }
        let ai_home = temp_dir.clone().unwrap_or_else(settings::home);
        let mut app = App {
            vault,
            settings,
            view: View::Home,
            history: Vec::new(),
            editor: None,
            title: String::new(),
            focus_title: false,
            new_prop: None,
            expanded: HashSet::new(),
            sidebar_open: true,
            palette: None,
            graph: Graph::default(),
            database: Database::default(),
            canvas: Canvas::default(),
            chat: chat::Chat::default(),
            ai_home,
            tools: Vec::new(),
            connecting: None,
            open_manual: None,
            connection_test: None,
            open_help: HashSet::new(),
            toast: None,
            trashed: None,
            renamed: None,
            stamp: 1,
            actions: Vec::new(),
            info: None,
            watcher: None,
            styled: None,
            theme_set: None,
            screenshot: options.screenshot,
            zoom: options.zoom.filter(|z| (0.3..=2.0).contains(z)),
            picture: Arc::default(),
            frames: 0,
            temp_dir,
        };
        if options.panel {
            app.graph.open_panel();
        }
        app.open_start(options.view.as_deref());
        Ok(app)
    }

    fn open_start(&mut self, wanted: Option<&str>) {
        let view = match wanted {
            None | Some("home") => View::Home,
            Some("help") => {
                self.open_help
                    .extend(["write", "links", "find", "brain", "connect", "cost", "files", "keys"]);
                View::Home
            }
            Some("graph") => View::Graph,
            Some("brain") => View::Brain,
            Some("connect") => View::Connect,
            Some("settings") => View::Settings,
            Some("chat") => View::Chat,
            Some("table") => View::Database,
            Some("board") => {
                self.database.board = true;
                View::Database
            }
            Some("canvas") => self.vault.canvases.first().cloned().map_or(View::Home, View::Canvas),
            Some("search") => {
                self.palette = Some(Palette {
                    query: String::new(),
                    selected: 0,
                    focus: true,
                });
                View::Home
            }
            Some(name) => self
                .vault
                .resolve(name)
                .map_or(View::Home, |i| View::Page(self.vault.pages[i].rel.clone())),
        };
        self.show_view(view);
    }

    pub fn dark(&self, ctx: &egui::Context) -> bool {
        match self.settings.theme {
            Theme::Light => false,
            Theme::Dark => true,
            Theme::System => ctx.system_theme() == Some(egui::Theme::Dark),
        }
    }

    /// Speichert die offene Seite. Hat jemand anderes (z. B. ein Agent) sie inzwischen geändert,
    /// bleibt dessen Fassung als Kopie erhalten.
    pub fn save_editor(&mut self) {
        let Some(editor) = &mut self.editor else { return };
        if !editor.dirty {
            return;
        }
        let content = editor.content();
        let path = self.vault.root.join(&editor.rel);
        let mut conflict = false;
        if let Ok(disk) = std::fs::read_to_string(&path)
            && disk != editor.loaded
            && disk != content
        {
            let name = format!("{} ({})", vault::stem_of(&editor.rel), t().other_version);
            conflict = self.vault.create(&vault::parent_of(&editor.rel), &name, &disk).is_ok();
            if !conflict {
                return;
            }
        }
        match self.vault.write(&editor.rel, &content) {
            Ok(()) => {
                editor.loaded = content;
                editor.dirty = false;
                self.stamp += 1;
                if editor.rel.starts_with("Second Brain/") && editor.rel != brain::INDEX {
                    brain::write_index(&mut self.vault);
                }
                if conflict {
                    self.note(t().conflict);
                }
            }
            Err(e) => self.note(&fill(t().failed, e)),
        }
    }

    pub fn note(&mut self, text: &str) {
        self.toast = Some(Toast {
            text: text.to_string(),
            until: -1.0,
            undo: false,
        });
    }

    fn show_view(&mut self, view: View) {
        self.save_editor();
        match &view {
            View::Page(rel) => {
                let Some(page) = self.vault.page(rel) else {
                    self.note(t().page_gone);
                    return;
                };
                self.editor = Some(Editor::load(rel, &page.content));
                self.title = page.name.clone();
                self.new_prop = None;
                let mut folder = page.folder.clone();
                while !folder.is_empty() {
                    self.expanded.insert(folder.clone());
                    folder = vault::parent_of(&folder);
                }
            }
            View::Canvas(rel) => {
                self.editor = None;
                self.canvas.load(&self.vault, rel);
            }
            View::Graph => {
                self.editor = None;
                self.graph.reset();
            }
            View::Connect => {
                self.editor = None;
                self.connection_test = None;
                self.check_tools();
            }
            _ => self.editor = None,
        }
        self.view = view;
    }

    pub fn go(&mut self, mut view: View) {
        // Ein noch nicht übernommener Titel geht beim Wechseln nicht verloren.
        if matches!(self.view, View::Page(_)) && !self.title.trim().is_empty() {
            self.rename_current();
        }
        // Ein Klick auf die gerade umbenannte Seite meint ihren neuen Namen.
        if let Some((old, new)) = &self.renamed
            && matches!(&view, View::Page(rel) if rel == old && self.vault.page(rel).is_none())
        {
            view = View::Page(new.clone());
        }
        if view != self.view {
            self.history.push(self.view.clone());
            if self.history.len() > 50 {
                self.history.remove(0);
            }
        }
        self.show_view(view);
    }

    pub fn can_go_back(&self) -> bool {
        !self.history.is_empty()
    }

    pub fn back(&mut self) {
        while let Some(view) = self.history.pop() {
            let exists = match &view {
                View::Page(rel) => self.vault.page(rel).is_some(),
                View::Canvas(rel) => self.vault.canvases.contains(rel),
                _ => true,
            };
            if exists {
                self.show_view(view);
                return;
            }
        }
    }

    fn new_page(&mut self, folder: &str, name: &str, content: &str) {
        self.save_editor();
        match self.vault.create(folder, name, content) {
            Ok(rel) => {
                self.stamp += 1;
                self.go(View::Page(rel));
                self.focus_title = name == t().untitled || name == t().cmd_new_memory;
            }
            Err(e) => self.note(&fill(t().failed, e)),
        }
    }

    pub fn rename_current(&mut self) {
        let Some(editor) = &self.editor else { return };
        let rel = editor.rel.clone();
        let old = vault::stem_of(&rel);
        if self.title.trim().is_empty() || self.title == old || vault::safe_name(&self.title) == old {
            self.title = old;
            return;
        }
        self.save_editor();
        match self.vault.rename(&rel, &self.title) {
            Ok(new_rel) => {
                self.stamp += 1;
                if rel.starts_with("Second Brain/") {
                    brain::write_index(&mut self.vault);
                }
                // Freigaben für die KI wandern mit, auch die der Unterseiten.
                let (old_sub, new_sub) = (rel.trim_end_matches(".md"), new_rel.trim_end_matches(".md"));
                let sub_moved = !self.vault.root.join(old_sub).is_dir();
                for shared in &mut self.settings.ai_shared {
                    if *shared == rel {
                        shared.clone_from(&new_rel);
                    } else if let Some(rest) = shared.strip_prefix(old_sub)
                        && sub_moved
                        && (rest.is_empty() || rest.starts_with('/'))
                    {
                        *shared = format!("{new_sub}{rest}");
                    }
                }
                self.persist();
                self.renamed = Some((rel.clone(), new_rel.clone()));
                if self.view == View::Page(rel) {
                    self.view = View::Page(new_rel.clone());
                }
                if let Some(page) = self.vault.page(&new_rel) {
                    self.title = page.name.clone();
                    self.editor = Some(Editor::load(&new_rel, &page.content));
                }
            }
            Err(e) => {
                self.title = old;
                self.note(&fill(t().failed, e));
            }
        }
    }

    fn apply(&mut self, action: Action, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        match action {
            Action::Go(view) => self.go(view),
            Action::Link(Target::Url(url)) => {
                if url.starts_with("http://") || url.starts_with("https://") || url.starts_with("mailto:") {
                    ctx.open_url(egui::OpenUrl::new_tab(url));
                } else if let Some(i) = self.vault.resolve(&url.replace("%20", " ")) {
                    self.go(View::Page(self.vault.pages[i].rel.clone()));
                }
            }
            Action::Link(Target::Tag(tag)) => {
                self.palette = Some(Palette {
                    query: format!("#{tag}"),
                    selected: 0,
                    focus: true,
                });
            }
            Action::Link(Target::Page(name)) => {
                self.save_editor();
                match self.vault.resolve(&name) {
                    Some(i) => self.go(View::Page(self.vault.pages[i].rel.clone())),
                    None => {
                        let clean = name.split(['#', '|']).next().unwrap_or("").trim();
                        let folder = self.editor.as_ref().map_or(String::new(), |e| vault::parent_of(&e.rel));
                        let leaf = clean.rsplit('/').next().unwrap_or(clean).to_string();
                        self.new_page(&folder, &leaf, "");
                    }
                }
            }
            Action::NewPage(folder) => {
                // In der Brain-Ansicht ist eine neue Seite eine neue Erinnerung.
                if folder.is_empty() && self.settings.brain && self.settings.space == Space::Brain {
                    self.apply(Action::NewMemory("knowledge"), ctx);
                } else {
                    self.new_page(&folder, t().untitled, "");
                }
            }
            Action::NewSubPage(rel) => {
                let folder = rel.trim_end_matches(".md").to_string();
                self.expanded.insert(folder.clone());
                self.new_page(&folder, t().untitled, "");
            }
            Action::NewFromTemplate(rel) => {
                if let Some(template) = self.vault.page(&rel) {
                    let today = chrono::Local::now();
                    let date = i18n::date(today.date_naive());
                    let name = format!("{} {}", template.name, today.format("%Y-%m-%d"));
                    let content = template
                        .content
                        .replace("{{date}}", &date)
                        .replace("{{datum}}", &date)
                        .replace("{{title}}", &name)
                        .replace("{{titel}}", &name);
                    self.new_page("", &name, &content);
                }
            }
            Action::NewCanvas => {
                let rel = self.vault.free_path("", t().canvas, "canvas");
                if self
                    .vault
                    .write(&rel, "{\n  \"nodes\": [],\n  \"edges\": []\n}")
                    .is_ok()
                {
                    self.vault.rescan();
                    self.stamp += 1;
                    self.go(View::Canvas(rel));
                }
            }
            Action::Daily => {
                self.save_editor();
                match self.vault.daily_note("") {
                    Ok(rel) => {
                        self.stamp += 1;
                        self.go(View::Page(rel));
                    }
                    Err(e) => self.note(&fill(t().failed, e)),
                }
            }
            Action::Trash(rel) => {
                self.save_editor();
                let bin = self.vault.root.join(TRASH);
                let listing = |dir: &PathBuf| -> HashSet<PathBuf> {
                    std::fs::read_dir(dir)
                        .map(|d| d.flatten().map(|e| e.path()).collect())
                        .unwrap_or_default()
                };
                let old = listing(&bin);
                match self.vault.trash(&rel) {
                    Ok(()) => {
                        self.trashed = listing(&bin).difference(&old).next().map(|p| (p.clone(), rel.clone()));
                        self.stamp += 1;
                        if rel.starts_with("Second Brain/") {
                            brain::write_index(&mut self.vault);
                        }
                        // Eine neue Seite mit demselben Namen darf nicht von selbst freigegeben sein.
                        if self.settings.ai_shared.contains(&rel) {
                            self.settings.ai_shared.retain(|s| *s != rel);
                            self.persist();
                        }
                        let open = matches!(&self.view, View::Page(r) | View::Canvas(r) if *r == rel);
                        if open {
                            self.editor = None;
                            self.view = View::Home;
                        }
                        self.toast = Some(Toast {
                            text: fill(t().trashed, vault::stem_of(&rel)),
                            until: now + 8.0,
                            undo: true,
                        });
                    }
                    Err(e) => self.note(&fill(t().failed, e)),
                }
            }
            Action::UndoTrash => {
                if let Some((from, rel)) = self.trashed.take() {
                    let to = self.vault.root.join(&rel);
                    if !to.exists() && std::fs::rename(from, to).is_ok() {
                        self.vault.rescan();
                        self.stamp += 1;
                        brain::write_index(&mut self.vault);
                        if rel.ends_with(".md") {
                            self.go(View::Page(rel));
                        } else {
                            self.go(View::Canvas(rel));
                        }
                    }
                }
                self.toast = None;
            }
            Action::Palette(query) => {
                self.palette = Some(Palette {
                    query,
                    selected: 0,
                    focus: true,
                })
            }
            Action::ToggleTheme => {
                self.settings.theme = if self.dark(ctx) { Theme::Light } else { Theme::Dark };
                self.persist();
            }
            Action::ChooseFolder => {
                self.save_editor();
                // In Tests nie ein echtes Auswahlfenster öffnen.
                let picked = (!cfg!(test))
                    .then(|| {
                        rfd::FileDialog::new()
                            .set_title(t().folder_dialog)
                            .set_directory(&self.vault.root)
                            .pick_folder()
                    })
                    .flatten();
                if let Some(path) = picked {
                    match open_vault(path.clone()) {
                        Ok(v) => {
                            self.vault = v;
                            self.settings.vault = Some(path);
                            // Freigaben gelten nur für den bisherigen Ordner.
                            self.settings.ai_shared.clear();
                            self.persist();
                            self.history.clear();
                            self.editor = None;
                            self.info = None;
                            self.chat = chat::Chat::default();
                            self.view = View::Home;
                            self.database = Database::default();
                            self.connection_test = None;
                            self.stamp += 1;
                        }
                        Err(e) => self.note(&fill(t().failed, e)),
                    }
                }
            }
            Action::NewMemory(kind) => {
                let info = brain::type_info(kind);
                let today = chrono::Local::now().format("%Y-%m-%d");
                let content = format!(
                    "---\nicon: {}\ntype: {}\nsummary: \nupdated: {today}\n---\n",
                    info.icon, info.key
                );
                self.new_page(&format!("{}/{}", brain::DIR, info.folder), t().cmd_new_memory, &content);
                brain::write_index(&mut self.vault);
            }
            Action::Copy(text) => {
                ctx.copy_text(text);
                self.toast = Some(Toast {
                    text: t().copied.to_string(),
                    until: now + 3.0,
                    undo: false,
                });
            }
            Action::AddExamples => {
                if let Some(rel) = seed::examples(&mut self.vault) {
                    self.stamp += 1;
                    self.expanded.insert(seed::example_folder().to_string());
                    self.go(View::Page(rel));
                }
            }
        }
    }

    pub fn persist(&self) {
        // Beim Bildschirmfoto nie Einstellungen überschreiben.
        if self.screenshot.is_none() && !cfg!(test) {
            self.settings.save();
        }
    }

    /// Nach einer Änderung in den Einstellungen.
    pub fn settings_changed(&mut self) {
        if i18n::lang() != self.settings.language {
            i18n::set(self.settings.language);
            for (old, new) in seed::translate_starters(&mut self.vault) {
                // Freigaben für die KI wandern mit.
                for shared in &mut self.settings.ai_shared {
                    if *shared == old {
                        shared.clone_from(&new);
                    }
                }
            }
        }
        self.persist();
        self.stamp += 1;
    }

    pub fn set_space(&mut self, space: Space) {
        if self.settings.space != space {
            self.settings.space = space;
            self.settings_changed();
        }
    }

    /// Übernimmt Änderungen von außen (Agenten, andere Programme).
    pub fn refresh_from_disk(&mut self) {
        if !self.vault.refresh() {
            return;
        }
        self.stamp += 1;
        brain::write_index(&mut self.vault);
        match &self.view {
            View::Page(rel) => match (self.vault.page(rel), &mut self.editor) {
                (Some(page), Some(editor)) if !editor.dirty && page.content != editor.loaded => {
                    let source = editor.source_mode;
                    *editor = Editor::load(rel, &page.content);
                    if source {
                        editor.toggle_source();
                    }
                }
                (None, Some(editor)) if !editor.dirty => {
                    self.editor = None;
                    self.view = View::Home;
                }
                _ => {}
            },
            View::Canvas(_) => self.canvas.reload_if_changed(&self.vault),
            _ => {}
        }
    }

    pub fn page_info(&mut self, rel: &str) -> Rc<PageInfo> {
        if let Some((stamp, of, info)) = &self.info
            && *stamp == self.stamp
            && of == rel
        {
            return info.clone();
        }
        // Verlinkungen unabhängig vom Schalter "Alles / Notizen / Brain", aber nie bei
        // ausgeschaltetem Second Brain.
        let all = Settings {
            space: Space::All,
            ..self.settings.clone()
        };
        let vault = &self.vault;
        let row = |i: usize, line: String| {
            let p = &vault.pages[i];
            brain::visible(p, &all).then(|| {
                (
                    p.rel.clone(),
                    p.name.clone(),
                    p.prop("icon").unwrap_or("▫").to_string(),
                    line,
                )
            })
        };
        let backlinks: Vec<_> = vault
            .backlinks(rel)
            .into_iter()
            .filter_map(|(i, l)| row(i, l))
            .collect();
        let mentions = vault.mentions(rel).into_iter().filter_map(|(i, l)| row(i, l)).collect();
        let mut outgoing: Vec<(String, String, String)> = Vec::new();
        if let Some(page) = vault.page(rel) {
            for link in &page.links {
                if let Some(i) = vault.resolve(link) {
                    let p = &vault.pages[i];
                    if p.rel != rel
                        && !outgoing.iter().any(|o| o.0 == p.rel)
                        && (brain::visible(p, &all) || p.rel == brain::GUIDE)
                    {
                        outgoing.push((p.rel.clone(), p.name.clone(), p.prop("icon").unwrap_or("▫").to_string()));
                    }
                }
            }
        }
        let names = vault
            .pages
            .iter()
            .filter(|p| p.rel != rel && (self.settings.brain || !brain::is_memory(p)))
            .map(|p| p.name.clone())
            .collect();
        let info = Rc::new(PageInfo {
            names,
            backlinks,
            mentions,
            outgoing,
        });
        self.info = Some((self.stamp, rel.to_string(), info.clone()));
        info
    }

    /// Macht aus der ersten Nennung dieser Seite in `from` einen Link.
    pub fn link_mention_in(&mut self, from: &str, name: &str) {
        self.save_editor();
        if let Some(updated) = self
            .vault
            .page(from)
            .and_then(|p| vault::link_mention(&p.content, name))
        {
            match self.vault.write(from, &updated) {
                Ok(()) => {
                    self.stamp += 1;
                    if from.starts_with("Second Brain/") {
                        brain::write_index(&mut self.vault);
                    }
                }
                Err(e) => self.note(&fill(t().failed, e)),
            }
        }
    }

    // ------------------------------------------------------------ KI-Programme

    pub fn setup(&self) -> Setup {
        Setup {
            home: self.ai_home.clone(),
            exe: std::env::current_exe().map_or_else(|_| "nobion-craft".into(), |p| p.display().to_string()),
            root: self.vault.root.display().to_string(),
        }
    }

    pub fn check_tools(&mut self) {
        self.tools = Tool::ALL
            .iter()
            .map(|&tool| (tool, tool.installed(&self.ai_home), tool.connected(&self.ai_home)))
            .collect();
    }

    /// Verbinden oder Trennen im Hintergrund (Claude Code startet dafür ein Kommando).
    pub fn set_connection(&mut self, tool: Tool, connect: bool, ctx: &egui::Context) {
        // Tests rühren keine echten KI-Programme an.
        if self.connecting.is_some() || cfg!(test) {
            return;
        }
        let setup = self.setup();
        let language = self.settings.language;
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            i18n::set(language);
            let result = if connect {
                tool.connect(&setup)
            } else {
                tool.disconnect(&setup.home)
            };
            let _ = tx.send(result);
            ctx.request_repaint();
        });
        self.connecting = Some((tool, connect, rx));
    }

    fn finish_connection(&mut self) {
        let Some((tool, connect, rx)) = &self.connecting else {
            return;
        };
        let Ok(result) = rx.try_recv() else { return };
        let (tool, connect) = (*tool, *connect);
        self.connecting = None;
        self.check_tools();
        match result {
            Ok(()) if connect => self.note(&fill(t().connect_done, tool_name(tool))),
            Ok(()) => self.note(t().disconnect_done),
            Err(e) => self.note(&fill(t().failed, e)),
        }
    }

    // ------------------------------------------------------------ Suche und Befehle

    fn palette_ui(&mut self, ui: &mut Ui, c: &Colors) {
        let Some(mut palette) = self.palette.take() else { return };
        let ctx = ui.ctx().clone();
        let query = palette.query.trim().to_string();
        let q = query.to_lowercase();
        let settings = &self.settings;
        let text = t();

        // (Symbol, Titel, Zusatz, Aktion); Befehle haben keinen Zusatz.
        let mut items: Vec<(String, String, String, Action)> = Vec::new();
        let entry = |p: &vault::Page, detail: String| {
            (
                p.prop("icon").unwrap_or("▫").to_string(),
                p.name.clone(),
                detail,
                Action::Go(View::Page(p.rel.clone())),
            )
        };
        let shown = self.vault.pages.iter().filter(|p| brain::visible(p, settings));
        if let Some(tag) = q.strip_prefix('#') {
            for p in shown
                .filter(|p| p.tags.iter().any(|t| t.to_lowercase().starts_with(tag)))
                .take(30)
            {
                let tags = p.tags.iter().map(|t| format!("#{t}")).collect::<Vec<_>>().join(" ");
                items.push(entry(p, tags));
            }
        } else if q.is_empty() {
            let mut recent: Vec<_> = shown.collect();
            recent.sort_by_key(|p| std::cmp::Reverse(p.modified));
            for p in recent.into_iter().take(6) {
                items.push(entry(p, brain::folder_label(&p.folder)));
            }
        } else {
            for (i, _, snippet) in brain::search(&self.vault, &query, |p| brain::visible(p, settings))
                .into_iter()
                .take(12)
            {
                items.push(entry(&self.vault.pages[i], snippet));
            }
        }
        let found = items.len();
        let mut commands: Vec<(&str, Action)> = vec![
            (text.new_page, Action::NewPage(String::new())),
            (text.cmd_daily, Action::Daily),
            (text.cmd_new_canvas, Action::NewCanvas),
            (text.cmd_graph, Action::Go(View::Graph)),
            (text.cmd_tables, Action::Go(View::Database)),
            (text.cmd_connect, Action::Go(View::Connect)),
            (text.cmd_chat, Action::Go(View::Chat)),
            (text.settings, Action::Go(View::Settings)),
            (text.cmd_theme, Action::ToggleTheme),
            (text.choose_folder, Action::ChooseFolder),
        ];
        if settings.brain {
            commands.push((text.cmd_brain, Action::Go(View::Brain)));
            commands.push((text.cmd_new_memory, Action::NewMemory("knowledge")));
        }
        if !q.is_empty() {
            for p in self.vault.pages.iter().filter(|p| seed::is_template_folder(&p.folder)) {
                let label = fill(text.from_template, &p.name);
                if label.to_lowercase().contains(&q) {
                    items.push(("+".into(), label, String::new(), Action::NewFromTemplate(p.rel.clone())));
                }
            }
        }
        commands.retain(|(name, _)| q.is_empty() || name.to_lowercase().contains(&q));
        for (name, action) in commands {
            items.push(("›".into(), name.to_string(), String::new(), action));
        }
        if !q.is_empty() && !q.starts_with('#') && self.vault.resolve(&query).is_none() {
            items.push((
                "+".into(),
                fill(text.create_page, &query),
                String::new(),
                Action::Link(Target::Page(query.clone())),
            ));
        }

        let count = items.len();
        // Während eine Eingabemethode zusammensetzt, gehören Enter und Pfeile ihr.
        let composing = ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Ime(_))));
        let mut chosen = None;
        let mut close = false;
        if !composing {
            ctx.input_mut(|i| {
                if count > 0 && i.consume_key(Modifiers::NONE, Key::ArrowDown) {
                    palette.selected = (palette.selected + 1) % count;
                }
                if count > 0 && i.consume_key(Modifiers::NONE, Key::ArrowUp) {
                    palette.selected = (palette.selected + count - 1) % count;
                }
            });
            if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter)) && count > 0 {
                chosen = Some(palette.selected.min(count - 1));
            }
            close = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        }

        let screen = ctx.content_rect();
        let dim = egui::Area::new(Id::unique("palette-dim"))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .show(&ctx, |ui| {
                let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter()
                    .rect_filled(rect, 0, egui::Color32::from_black_alpha(if c.dark { 140 } else { 60 }));
                resp
            });
        let width = 620.0f32.min(screen.width() - 40.0);
        egui::Area::new(Id::unique("palette"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos2(
                screen.center().x - width / 2.0,
                screen.top() + screen.height() * 0.14,
            ))
            .show(&ctx, |ui| {
                egui::Frame::window(ui.style()).inner_margin(8).show(ui, |ui| {
                    ui.set_width(width - 18.0);
                    let edit = ui.add(
                        egui::TextEdit::singleline(&mut palette.query)
                            .id(Id::unique("palette-input"))
                            .hint_text(text.palette_hint)
                            .font(theme::regular(17.0))
                            .frame(egui::Frame::NONE)
                            .margin(vec2(8.0, 8.0))
                            .desired_width(f32::INFINITY),
                    );
                    if edit.changed() {
                        palette.selected = 0;
                    }
                    if palette.focus || !edit.has_focus() {
                        edit.request_focus();
                        palette.focus = false;
                    }
                    ui.separator();
                    egui::ScrollArea::vertical()
                        .max_height((screen.height() * 0.55).max(200.0))
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            for (k, (icon, title, detail, _)) in items.iter().enumerate() {
                                let height = if detail.is_empty() { 32.0 } else { 46.0 };
                                let (rect, resp) =
                                    ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
                                if k == palette.selected.min(count.saturating_sub(1)) {
                                    ui.painter().rect_filled(rect, 6, c.active);
                                    ui.scroll_to_rect(rect, None);
                                } else if resp.hovered() {
                                    ui.painter().rect_filled(rect, 6, c.hover);
                                }
                                let y = if height > 40.0 {
                                    rect.top() + 15.0
                                } else {
                                    rect.center().y
                                };
                                ui.painter().text(
                                    pos2(rect.left() + 17.0, y),
                                    Align2::CENTER_CENTER,
                                    icon,
                                    theme::regular(15.0),
                                    c.muted,
                                );
                                let right = if k >= found && detail.is_empty() && icon == "›" {
                                    ui.painter()
                                        .text(
                                            pos2(rect.right() - 10.0, y),
                                            Align2::RIGHT_CENTER,
                                            text.command,
                                            theme::regular(12.0),
                                            c.faint,
                                        )
                                        .width()
                                        + 20.0
                                } else {
                                    10.0
                                };
                                ui::elided(
                                    ui.painter(),
                                    pos2(rect.left() + 36.0, y),
                                    Align2::LEFT_CENTER,
                                    title,
                                    theme::bold(14.0),
                                    c.text,
                                    rect.width() - 36.0 - right,
                                );
                                if height > 40.0 {
                                    ui::elided(
                                        ui.painter(),
                                        pos2(rect.left() + 36.0, rect.top() + 33.0),
                                        Align2::LEFT_CENTER,
                                        detail,
                                        theme::regular(12.0),
                                        c.faint,
                                        rect.width() - 46.0,
                                    );
                                }
                                if resp.clicked() {
                                    chosen = Some(k);
                                }
                            }
                        });
                });
            });

        if let Some(k) = chosen
            && let Some((_, _, _, action)) = items.into_iter().nth(k)
        {
            self.actions.push(action);
            return;
        }
        if !close && !dim.inner.clicked() {
            self.palette = Some(palette);
        }
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        let hit = |key| ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, key));
        if hit(Key::K) || hit(Key::P) {
            self.palette = match self.palette {
                Some(_) => None,
                None => Some(Palette {
                    query: String::new(),
                    selected: 0,
                    focus: true,
                }),
            };
        }
        if hit(Key::N) {
            self.actions.push(Action::NewPage(String::new()));
        }
        if hit(Key::S) {
            self.save_editor();
        }
        if hit(Key::E)
            && let Some(e) = &mut self.editor
        {
            e.toggle_source();
        }
        if hit(Key::J) {
            self.settings.panel = !self.settings.panel;
            self.persist();
        }
        if hit(Key::Comma) {
            self.actions.push(Action::Go(View::Settings));
        }
        if hit(Key::Backslash) {
            self.sidebar_open = !self.sidebar_open;
        }
        if hit(Key::OpenBracket) {
            self.back();
        }
    }

    fn toast_ui(&mut self, ctx: &egui::Context, c: &Colors) {
        let now = ctx.input(|i| i.time);
        let Some(toast) = &mut self.toast else { return };
        if toast.until < 0.0 {
            toast.until = now + 5.0;
        }
        if now > toast.until {
            self.toast = None;
            return;
        }
        ctx.request_repaint_after(std::time::Duration::from_secs_f64((toast.until - now).max(0.05)));
        let (text, undo) = (toast.text.clone(), toast.undo);
        egui::Area::new(Id::unique("toast"))
            .order(egui::Order::Foreground)
            .anchor(Align2::CENTER_BOTTOM, vec2(0.0, -70.0))
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).inner_margin(12).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.add(egui::Label::new(egui::RichText::new(text).color(c.text)).extend());
                        if undo && ui::primary_button(ui, c, t().undo).clicked() {
                            self.actions.push(Action::UndoTrash);
                        }
                    });
                });
            });
    }

    fn take_screenshot(&mut self, ctx: &egui::Context) {
        let Some(path) = self.screenshot.clone() else { return };
        ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaintWhileHidden);
        ctx.request_repaint();
        self.frames += 1;
        let picture = self.picture.lock().ok().and_then(|mut p| p.take());
        if let Some(image) = picture {
            let result = save_png(&path, &image);
            if let Some(temp) = &self.temp_dir {
                let _ = std::fs::remove_dir_all(temp);
            }
            match result {
                Ok(()) => std::process::exit(0),
                Err(e) => {
                    eprintln!("Bildschirmfoto fehlgeschlagen: {e}");
                    std::process::exit(1);
                }
            }
        }
        if self.frames == 120 {
            let slot = self.picture.clone();
            let again = ctx.clone();
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(
                move |image| {
                    if let Ok(mut s) = slot.lock() {
                        *s = Some(image);
                    }
                    again.request_repaint();
                },
            )));
        }
    }

    /// Sprache, Farben, Schrift und Größe aus den Einstellungen übernehmen.
    fn look(&mut self, ui: &mut Ui) -> Colors {
        let ctx = ui.ctx().clone();
        i18n::set(self.settings.language);
        theme::set_page_font(self.settings.page_font);
        let zoom = match self.settings.text_size {
            TextSize::Small => 0.9,
            TextSize::Normal => 1.0,
            TextSize::Large => 1.15,
        };
        let zoom = self.zoom.unwrap_or(zoom);
        if (ctx.zoom_factor() - zoom).abs() > 0.001 {
            ctx.set_zoom_factor(zoom);
        }
        if self.theme_set != Some(self.settings.theme) {
            self.theme_set = Some(self.settings.theme);
            ctx.set_theme(match self.settings.theme {
                Theme::Light => egui::ThemePreference::Light,
                Theme::Dark => egui::ThemePreference::Dark,
                Theme::System => egui::ThemePreference::System,
            });
        }
        let c = theme::colors(self.dark(&ctx));
        if self.styled != Some(c.dark) {
            theme::apply(&ctx, &c);
            ui.set_style(ctx.global_style());
            self.styled = Some(c.dark);
            ctx.request_repaint();
        }
        c
    }

    /// Ein Bild der Oberfläche.
    pub fn frame(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let c = self.look(ui);
        let now = ctx.input(|i| i.time);
        if self.watcher.as_ref().is_none_or(|w| w.root != self.vault.root) && !cfg!(test) {
            self.watcher = Some(Watcher::start(self.vault.root.clone(), ctx.clone()));
        }
        if self
            .watcher
            .as_ref()
            .is_some_and(|w| w.changed.swap(false, Ordering::Relaxed) && Arc::strong_count(&w.alive) > 0)
        {
            self.refresh_from_disk();
        }
        self.finish_connection();
        self.shortcuts(&ctx);

        if self.sidebar_open {
            egui::Panel::left("sidebar")
                .exact_size(240.0)
                .resizable(false)
                .show_separator_line(false)
                .frame(
                    egui::Frame::NONE
                        .fill(c.sidebar)
                        .inner_margin(egui::Margin::symmetric(8, 10)),
                )
                .show(ui, |ui| sidebar::show(self, ui, &c));
        }
        if self.settings.panel && matches!(self.view, View::Page(_)) {
            egui::Panel::right("links")
                .exact_size(270.0)
                .resizable(false)
                .frame(
                    egui::Frame::NONE
                        .fill(c.bg)
                        .inner_margin(egui::Margin::symmetric(12, 10)),
                )
                .show(ui, |ui| self.links_panel(ui, &c));
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(c.bg))
            .show(ui, |ui| {
                egui::Frame::NONE
                    .inner_margin(egui::Margin::symmetric(10, 7))
                    .show(ui, |ui| sidebar::topbar(self, ui, &c));
                match self.view.clone() {
                    View::Home => self.home_view(ui, &c),
                    View::Page(_) => self.page_view(ui, &c),
                    View::Brain => self.brain_view(ui, &c),
                    View::Connect => self.connect_view(ui, &c),
                    View::Settings => self.settings_view(ui, &c),
                    View::Chat => self.chat_view(ui, &c),
                    View::Graph => {
                        let (click, save) = self.graph.show(ui, &c, &self.vault, self.stamp, &mut self.settings);
                        if save {
                            self.persist();
                        }
                        self.actions.extend(click.map(|click| match click {
                            graph::Click::Page(rel) => Action::Go(View::Page(rel)),
                            graph::Click::Tag(tag) => Action::Link(Target::Tag(tag)),
                            graph::Click::Missing(name) => Action::Link(Target::Page(name)),
                        }));
                    }
                    View::Database => {
                        for change in self.database.show(ui, &c, &self.vault, &self.settings) {
                            self.database_change(change);
                        }
                    }
                    View::Canvas(_) => {
                        if let Some(rel) = self.canvas.show(ui, &c, &mut self.vault) {
                            self.actions.push(Action::Go(View::Page(rel)));
                        }
                    }
                }
            });
        self.palette_ui(ui, &c);
        self.toast_ui(&ctx, &c);

        for action in std::mem::take(&mut self.actions) {
            self.apply(action, &ctx);
            ctx.request_repaint();
        }

        // Selbsttätig speichern, kurz nachdem du aufgehört hast zu tippen.
        if let Some(e) = &self.editor
            && e.dirty
        {
            if now - e.changed_at > 0.6 {
                self.save_editor();
            }
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }
        self.take_screenshot(&ctx);
    }

    fn database_change(&mut self, change: Change) {
        match change {
            Change::Open(rel) => self.actions.push(Action::Go(View::Page(rel))),
            Change::Set(rel, key, value) => {
                if let Some(page) = self.vault.page(&rel) {
                    let updated = vault::set_prop(&page.content, key, &value);
                    if updated != page.content {
                        match self.vault.write(&rel, &updated) {
                            Ok(()) => self.stamp += 1,
                            Err(e) => self.note(&fill(t().failed, e)),
                        }
                    }
                }
            }
            Change::New(folder, status) => {
                let content = if status.is_empty() {
                    String::new()
                } else {
                    format!("---\nstatus: {status}\n---\n")
                };
                self.new_page(&folder, t().untitled, &content);
            }
        }
    }

    /// Überschriften der offenen Seite für die Gliederung.
    pub fn outline(&self) -> Vec<(usize, String)> {
        self.editor.as_ref().map_or_else(Vec::new, |e| {
            e.blocks
                .iter()
                .filter_map(|b| match b.kind {
                    Kind::Heading(n) if !b.text.is_empty() => Some((n, crate::markdown::plain(&b.text))),
                    _ => None,
                })
                .collect()
        })
    }
}

pub fn tool_name(tool: Tool) -> &'static str {
    match tool {
        Tool::ClaudeApp => "Claude",
        Tool::ClaudeCode => "Claude Code",
        Tool::Codex => "Codex",
        Tool::Hermes => "Hermes",
    }
}

fn open_vault(root: PathBuf) -> std::io::Result<Vault> {
    let mut vault = Vault::open(root)?;
    seed::tidy_first_version(&mut vault);
    seed::ensure_brain(&mut vault);
    seed::starter_pages(&mut vault);
    Ok(vault)
}

fn save_png(path: &std::path::Path, image: &egui::ColorImage) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)?;
    }
    let file = std::io::BufWriter::new(std::fs::File::create(path)?);
    let mut encoder = png::Encoder::new(file, image.width() as u32, image.height() as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let bytes: Vec<u8> = image.pixels().iter().flat_map(|p| [p.r(), p.g(), p.b(), 255]).collect();
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&bytes)?;
    writer.finish()?;
    Ok(())
}

impl Drop for App {
    fn drop(&mut self) {
        self.save_editor();
    }
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if ctx.input(|i| i.viewport().close_requested()) {
            self.save_editor();
        }
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.frame(ui);
    }
}

#[cfg(test)]
#[path = "app_tests.rs"]
mod tests;
