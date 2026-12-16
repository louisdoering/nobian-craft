//! Nobion Craft: Notizen wie in Notion, Verlinkungen wie in Obsidian, Gedächtnis für KI-Agenten.
//!
//! `nobion-craft`                       öffnet die App
//! `nobion-craft mcp [--vault ORDNER]`  MCP-Server für KI-Agenten

mod app;
mod brain;
mod canvas;
mod chat;
mod connect;
mod database;
mod editor;
#[cfg(test)]
mod fuzz_tests;
mod graph;
mod i18n;
mod markdown;
mod mcp;
mod ollama;
mod pages;
mod seed;
mod settings;
mod sidebar;
mod theme;
mod ui;
mod vault;
mod views;

use std::path::PathBuf;

#[derive(Default)]
pub struct Options {
    pub screenshot: Option<PathBuf>,
    pub vault: Option<PathBuf>,
    pub view: Option<String>,
    pub dark: bool,
    pub lang: Option<i18n::Lang>,
    pub space: Option<settings::Space>,
    pub panel: bool,
    /// Nur für Bildschirmfotos: Verkleinerung, um lange Ansichten ganz zu sehen.
    pub zoom: Option<f32>,
}

fn main() {
    let mut options = Options::default();
    let mut serve_mcp = false;
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("mcp") => serve_mcp = true,
            Some("--screenshot") => options.screenshot = args.next().map(PathBuf::from),
            Some("--vault") => options.vault = args.next().map(PathBuf::from),
            Some("--view") => options.view = args.next().map(|v| v.to_string_lossy().into_owned()),
            Some("--dark") => options.dark = true,
            Some("--panel") => options.panel = true,
            Some("--zoom") => options.zoom = args.next().and_then(|v| v.to_str()?.parse().ok()),
            Some("--lang") => {
                options.lang = args.next().and_then(|v| match v.to_str()? {
                    "en" => Some(i18n::Lang::En),
                    "de" => Some(i18n::Lang::De),
                    "fr" => Some(i18n::Lang::Fr),
                    "zh" => Some(i18n::Lang::Zh),
                    _ => None,
                });
            }
            Some("--space") => {
                options.space = args.next().and_then(|v| match v.to_str()? {
                    "all" => Some(settings::Space::All),
                    "notes" => Some(settings::Space::Notes),
                    "brain" => Some(settings::Space::Brain),
                    _ => None,
                });
            }
            _ => {}
        }
    }
    if serve_mcp {
        let root = options.vault.unwrap_or_else(|| settings::Settings::load().vault_path());
        if let Err(e) = mcp::serve(root) {
            eprintln!("nobion-craft mcp: {e}");
            std::process::exit(1);
        }
        return;
    }
    if let Err(e) = run(options) {
        eprintln!("Nobion Craft konnte nicht starten: {e}");
        std::process::exit(1);
    }
}

fn run(options: Options) -> Result<(), Box<dyn std::error::Error>> {
    let quiet = options.screenshot.is_some();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Nobion Craft")
        // Leeres Icon: macOS zeigt dann das Symbol aus dem App-Paket.
        .with_icon(egui::IconData::default())
        .with_inner_size([1280.0, 820.0])
        .with_min_inner_size([760.0, 480.0]);
    if quiet {
        viewport = viewport.with_active(false);
        if cfg!(target_os = "windows") {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
        // Falls nie gezeichnet wird, nicht ewig offen bleiben.
        std::thread::spawn(|| {
            std::thread::sleep(std::time::Duration::from_secs(60));
            eprintln!("Bildschirmfoto nicht möglich (Zeitüberschreitung).");
            std::process::exit(2);
        });
    }
    #[allow(unused_mut)]
    let mut native = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    #[cfg(target_os = "macos")]
    if quiet {
        use winit::platform::macos::EventLoopBuilderExtMacOS as _;
        native.event_loop_builder = Some(Box::new(|builder| {
            builder.with_activate_ignoring_other_apps(false);
        }));
    }
    let app = app::App::new(options)?;
    eframe::run_native(
        "Nobion Craft",
        native,
        Box::new(move |cc| {
            theme::install_fonts(&cc.egui_ctx);
            Ok(Box::new(app))
        }),
    )?;
    Ok(())
}
