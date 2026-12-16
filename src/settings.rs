//! Gemerkte Einstellungen. Die App und der MCP-Server lesen dieselbe Datei.

use crate::i18n::Lang;
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug, serde::Serialize, serde::Deserialize)]
pub enum Theme {
    #[default]
    Light,
    Dark,
    System,
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug, serde::Serialize, serde::Deserialize)]
pub enum TextSize {
    Small,
    #[default]
    Normal,
    Large,
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug, serde::Serialize, serde::Deserialize)]
pub enum PageFont {
    #[default]
    Sans,
    Serif,
    Mono,
}

/// Was in der App zu sehen ist.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug, serde::Serialize, serde::Deserialize)]
pub enum Space {
    #[default]
    All,
    Notes,
    Brain,
}

/// Was eine verbundene KI lesen darf.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug, serde::Serialize, serde::Deserialize)]
pub enum AiAccess {
    #[default]
    Everything,
    BrainOnly,
    Selected,
}

/// Wonach die Punkte in der Netzansicht gefärbt werden.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug, serde::Serialize, serde::Deserialize)]
pub enum ColorBy {
    #[default]
    Folder,
    Tag,
    Links,
    None,
}

/// Eigene Farbgruppe: alles, was zur Suche passt, bekommt diese Farbe.
#[derive(Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub struct GraphGroup {
    pub query: String,
    pub color: [u8; 3],
}

#[derive(Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct GraphOptions {
    pub tags: bool,
    /// Auch Links zu noch nicht geschriebenen Seiten zeigen.
    pub unresolved: bool,
    pub orphans: bool,
    pub color_by: ColorBy,
    pub groups: Vec<GraphGroup>,
    pub arrows: bool,
    pub dark_background: bool,
    pub text_fade: f32,
    pub node_size: f32,
    pub link_width: f32,
    pub center: f32,
    pub repel: f32,
    pub link_force: f32,
    pub distance: f32,
    pub local_depth: u8,
}

impl Default for GraphOptions {
    fn default() -> Self {
        GraphOptions {
            tags: false,
            unresolved: true,
            orphans: true,
            color_by: ColorBy::Folder,
            groups: Vec::new(),
            arrows: false,
            dark_background: false,
            text_fade: 0.6,
            node_size: 1.0,
            link_width: 1.0,
            center: 1.0,
            repel: 1.0,
            link_force: 1.0,
            distance: 90.0,
            local_depth: 1,
        }
    }
}

#[derive(serde::Serialize, serde::Deserialize, Clone)]
#[serde(default)]
pub struct Settings {
    pub vault: Option<PathBuf>,
    pub language: Lang,
    pub theme: Theme,
    pub text_size: TextSize,
    pub page_font: PageFont,
    pub full_width: bool,
    pub brain: bool,
    pub space: Space,
    pub ai_access: AiAccess,
    /// Ordner oder Seiten, die die KI bei "Auswahl" zusätzlich nutzen darf.
    pub ai_shared: Vec<String>,
    pub panel: bool,
    pub graph: GraphOptions,
    pub model: String,
    pub ollama: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            vault: None,
            language: Lang::En,
            theme: Theme::Light,
            text_size: TextSize::Normal,
            page_font: PageFont::Sans,
            full_width: false,
            brain: true,
            space: Space::All,
            ai_access: AiAccess::Everything,
            ai_shared: Vec::new(),
            panel: false,
            graph: GraphOptions::default(),
            model: String::new(),
            ollama: "127.0.0.1:11434".into(),
        }
    }
}

pub fn home() -> PathBuf {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map_or_else(|| PathBuf::from("."), PathBuf::from)
}

fn file() -> PathBuf {
    let base = if cfg!(target_os = "macos") {
        home().join("Library/Application Support/Nobion Craft")
    } else {
        home().join(".config/nobion-craft")
    };
    base.join("einstellungen.json")
}

impl Settings {
    pub fn load() -> Self {
        std::fs::read_to_string(file())
            .ok()
            .map(|t| Self::parse(&t))
            .unwrap_or_default()
    }

    fn parse(text: &str) -> Self {
        let value: serde_json::Value = serde_json::from_str(text).unwrap_or_default();
        let mut settings: Settings = serde_json::from_value(value.clone()).unwrap_or_default();
        // Die erste Version kannte nur "dark: true/false".
        if value.get("theme").is_none() && value["dark"] == serde_json::Value::Bool(true) {
            settings.theme = Theme::Dark;
        }
        settings
    }

    pub fn save(&self) {
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = crate::vault::write_atomic(&file(), &text);
        }
    }

    pub fn vault_path(&self) -> PathBuf {
        self.vault.clone().unwrap_or_else(|| home().join("Documents/Nobion Craft"))
    }

    /// Ist die Seite oder ihr Ordner für die KI ausgewählt?
    pub fn is_shared(&self, rel: &str) -> bool {
        self.ai_shared
            .iter()
            .any(|s| s == rel || rel.strip_prefix(s.as_str()).is_some_and(|rest| rest.starts_with('/')))
    }

    pub fn toggle_shared(&mut self, rel: &str) {
        match self.ai_shared.iter().position(|s| s == rel) {
            Some(i) => {
                self.ai_shared.remove(i);
            }
            None => self.ai_shared.push(rel.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_file_and_sharing() {
        let mut s = Settings::parse(r#"{"vault": null, "dark": true}"#);
        assert_eq!(s.theme, Theme::Dark);
        assert_eq!(s.language, Lang::En);
        assert!(s.brain);
        s.toggle_shared("Projects");
        assert!(s.is_shared("Projects/Plan.md"));
        assert!(!s.is_shared("Projects-old/Plan.md"));
        s.toggle_shared("Projects");
        assert!(!s.is_shared("Projects/Plan.md"));
    }
}
