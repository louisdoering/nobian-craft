//! Ein-Klick-Verbindung: trägt Nobian Craft als MCP-Server in die KI-Programme ein.
//! Vor jeder Änderung an einer fremden Datei entsteht eine Sicherungskopie; was nicht sicher
//! gelesen werden kann, bleibt unangetastet.

use crate::i18n::{fill, t};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const NAME: &str = "nobian-craft";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    ClaudeApp,
    ClaudeCode,
    Codex,
    Hermes,
}

pub struct Setup {
    pub home: PathBuf,
    pub exe: String,
    pub root: String,
}

impl Setup {
    fn args(&self) -> [&str; 3] {
        ["mcp", "--vault", &self.root]
    }
}

fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

fn quoted(s: &str) -> String {
    // JSON-Zeichenketten sind auch in TOML und YAML gültig.
    Value::from(s).to_string()
}

/// Programme mit Fenster haben nur einen kurzen Suchpfad, deshalb die üblichen Orte prüfen.
fn find_program(home: &Path, name: &str) -> Option<PathBuf> {
    let places = [
        home.join(".local/bin"),
        home.join(".claude/local"),
        home.join(".npm-global/bin"),
        PathBuf::from("/opt/homebrew/bin"),
        PathBuf::from("/usr/local/bin"),
    ];
    places.iter().map(|p| p.join(name)).find(|p| p.is_file())
}

fn read_optional(path: &Path) -> Result<String, String> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

fn save_with_backup(path: &Path, text: &str) -> Result<(), String> {
    let fail = |e: std::io::Error| format!("{}: {e}", path.display());
    if path.exists() {
        let mut backup = path.as_os_str().to_owned();
        backup.push(".backup");
        fs::copy(path, backup).map_err(fail)?;
    }
    // Verknüpfte Dateien an ihrem eigentlichen Ort ändern, damit die Verknüpfung bleibt.
    let real = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let permissions = fs::metadata(&real).map(|m| m.permissions()).ok();
    crate::vault::write_atomic(&real, text).map_err(fail)?;
    if let Some(permissions) = permissions {
        fs::set_permissions(&real, permissions).map_err(fail)?;
    }
    Ok(())
}

/// Meldung, wenn eine fremde Einstellungsdatei lieber unberührt bleibt.
fn unsafe_file(name: &str) -> String {
    fill(t().err_unsafe, name)
}

// ------------------------------------------------------------------ JSON (Claude-App)

fn edit_json(text: &str, entry: Option<Value>) -> Result<String, String> {
    let mut root: Value = if text.trim().is_empty() {
        json!({})
    } else {
        serde_json::from_str(text).map_err(|_| unsafe_file("claude_desktop_config.json"))?
    };
    let Some(object) = root.as_object_mut() else {
        return Err(unsafe_file("claude_desktop_config.json"));
    };
    let servers = object.entry("mcpServers").or_insert_with(|| json!({}));
    let Some(servers) = servers.as_object_mut() else {
        return Err(unsafe_file("claude_desktop_config.json"));
    };
    match entry {
        Some(entry) => {
            servers.insert(NAME.into(), entry);
        }
        None => {
            servers.remove(NAME);
        }
    }
    serde_json::to_string_pretty(&root).map_err(|e| e.to_string())
}

// ------------------------------------------------------------------ TOML (Codex)

fn is_our_table(line: &str) -> bool {
    let Some(header) = line.trim().strip_prefix('[') else {
        return false;
    };
    let header = header.split(']').next().unwrap_or("").replace(['"', '\'', ' '], "");
    header == format!("mcp_servers.{NAME}") || header.starts_with(&format!("mcp_servers.{NAME}."))
}

fn edit_toml(text: &str, block: Option<&str>) -> Result<String, String> {
    let odd = text.lines().any(|l| {
        let l = l.trim_start();
        (l.starts_with("mcp_servers") && l.contains('=')) || (l.starts_with(NAME) && l.contains('='))
    });
    if odd {
        return Err(unsafe_file("config.toml"));
    }
    let mut out = String::new();
    let mut ours = false;
    for line in text.lines() {
        if line.trim_start().starts_with('[') {
            ours = is_our_table(line);
        }
        if !ours {
            out.push_str(line);
            out.push('\n');
        }
    }
    let mut out = out.trim_end().to_string();
    if let Some(block) = block {
        if !out.is_empty() {
            out.push_str("\n\n");
        }
        out.push_str(block);
    }
    if !out.is_empty() {
        out.push('\n');
    }
    Ok(out)
}

// ------------------------------------------------------------------ YAML (Hermes)

fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

fn edit_yaml(text: &str, setup: Option<&Setup>) -> Result<String, String> {
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let start = lines
        .iter()
        .position(|l| l.starts_with("mcp_servers:") || l.starts_with("\"mcp_servers\":"));
    let block = |indent: usize| -> Vec<String> {
        let Some(setup) = setup else { return Vec::new() };
        let pad = " ".repeat(indent);
        let args: Vec<String> = setup.args().iter().map(|a| quoted(a)).collect();
        vec![
            format!("{pad}{NAME}:"),
            format!("{pad}{pad}command: {}", quoted(&setup.exe)),
            format!("{pad}{pad}args: [{}]", args.join(", ")),
        ]
    };
    let Some(start) = start else {
        if setup.is_some() {
            if lines.last().is_some_and(|l| !l.trim().is_empty()) {
                lines.push(String::new());
            }
            lines.push("mcp_servers:".into());
            lines.extend(block(2));
        }
        return Ok(join_lines(lines));
    };
    let rest = lines[start].split_once(':').map_or("", |(_, r)| r).trim().to_string();
    if !(rest.is_empty() || rest == "{}" || rest.starts_with('#')) {
        return Err(unsafe_file("config.yaml"));
    }
    // Ende des Abschnitts: die nächste Zeile ohne Einrückung.
    let end = lines
        .iter()
        .enumerate()
        .skip(start + 1)
        .find(|(_, l)| !l.trim().is_empty() && !l.starts_with([' ', '\t']) && !l.starts_with('#'))
        .map_or(lines.len(), |(i, _)| i);
    let indent = lines[start + 1..end]
        .iter()
        .find(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#'))
        .map_or(2, |l| indent_of(l).max(1));
    let mut section = Vec::new();
    let mut ours = false;
    for line in &lines[start + 1..end] {
        let meaningful = !line.trim().is_empty() && !line.trim_start().starts_with('#');
        if meaningful && indent_of(line) <= indent {
            let key = line.trim().split(':').next().unwrap_or("").trim_matches(['"', '\'']);
            ours = key == NAME;
        }
        if !ours {
            section.push(line.clone());
        }
    }
    let has_others = section
        .iter()
        .any(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#'));
    let mut head = "mcp_servers:".to_string();
    if setup.is_none() && !has_others {
        head.push_str(" {}");
    }
    let mut new_section = vec![head];
    new_section.extend(block(indent));
    new_section.extend(section);
    lines.splice(start..end, new_section);
    Ok(join_lines(lines))
}

fn join_lines(lines: Vec<String>) -> String {
    let mut out = lines.join("\n");
    if !out.is_empty() {
        out.push('\n');
    }
    out
}

impl Tool {
    pub const ALL: [Tool; 4] = [Tool::ClaudeApp, Tool::ClaudeCode, Tool::Codex, Tool::Hermes];

    fn config_file(self, home: &Path) -> PathBuf {
        match self {
            Tool::ClaudeApp => home.join("Library/Application Support/Claude/claude_desktop_config.json"),
            Tool::ClaudeCode => home.join(".claude.json"),
            Tool::Codex => home.join(".codex/config.toml"),
            Tool::Hermes => home.join(".hermes/config.yaml"),
        }
    }

    pub fn installed(self, home: &Path) -> bool {
        match self {
            Tool::ClaudeApp => {
                Path::new("/Applications/Claude.app").exists()
                    || home.join("Applications/Claude.app").exists()
                    || home.join("Library/Application Support/Claude").is_dir()
            }
            Tool::ClaudeCode => find_program(home, "claude").is_some(),
            Tool::Codex => {
                find_program(home, "codex").is_some()
                    || Path::new("/Applications/Codex.app").exists()
                    || home.join(".codex").is_dir()
            }
            Tool::Hermes => find_program(home, "hermes").is_some() || home.join(".hermes").is_dir(),
        }
    }

    pub fn connected(self, home: &Path) -> bool {
        let Ok(text) = fs::read_to_string(self.config_file(home)) else {
            return false;
        };
        match self {
            Tool::ClaudeApp | Tool::ClaudeCode => {
                serde_json::from_str::<Value>(&text).is_ok_and(|v| v["mcpServers"][NAME].is_object())
            }
            Tool::Codex => text.lines().any(is_our_table),
            Tool::Hermes => {
                let mut inside = false;
                text.lines().any(|l| {
                    if !l.starts_with([' ', '\t']) && !l.trim().is_empty() {
                        inside = l.starts_with("mcp_servers:");
                        return false;
                    }
                    inside && l.trim() == format!("{NAME}:")
                })
            }
        }
    }

    /// Befehl bzw. Text zum Selbst-Einfügen.
    pub fn snippet(self, setup: &Setup) -> String {
        let args: Vec<String> = setup.args().iter().map(|a| quoted(a)).collect();
        match self {
            Tool::ClaudeApp => serde_json::to_string_pretty(&json!({
                "mcpServers": { NAME: { "command": setup.exe, "args": setup.args() } }
            }))
            .unwrap_or_default(),
            Tool::ClaudeCode => format!(
                "claude mcp add --scope user {NAME} -- {} mcp --vault {}",
                shell_quote(&setup.exe),
                shell_quote(&setup.root)
            ),
            Tool::Codex => format!(
                "[mcp_servers.{NAME}]\ncommand = {}\nargs = [{}]",
                quoted(&setup.exe),
                args.join(", ")
            ),
            Tool::Hermes => edit_yaml("", Some(setup)).unwrap_or_default().trim_end().to_string(),
        }
    }

    pub fn connect(self, setup: &Setup) -> Result<(), String> {
        let path = self.config_file(&setup.home);
        match self {
            Tool::ClaudeApp => {
                let entry = json!({ "command": setup.exe, "args": setup.args() });
                let text = edit_json(&read_optional(&path)?, Some(entry))?;
                save_with_backup(&path, &text)
            }
            Tool::ClaudeCode => {
                // Claude Code führt seine Datei selbst, deshalb über sein eigenes Kommando.
                let _ = claude(&setup.home, &["mcp", "remove", "--scope", "user", NAME]);
                claude(
                    &setup.home,
                    &[
                        "mcp",
                        "add",
                        "--scope",
                        "user",
                        NAME,
                        "--",
                        &setup.exe,
                        "mcp",
                        "--vault",
                        &setup.root,
                    ],
                )
            }
            Tool::Codex => {
                let text = edit_toml(&read_optional(&path)?, Some(&self.snippet(setup)))?;
                save_with_backup(&path, &text)
            }
            Tool::Hermes => {
                let text = edit_yaml(&read_optional(&path)?, Some(setup))?;
                save_with_backup(&path, &text)
            }
        }
    }

    pub fn disconnect(self, home: &Path) -> Result<(), String> {
        let path = self.config_file(home);
        match self {
            Tool::ClaudeApp => save_with_backup(&path, &edit_json(&read_optional(&path)?, None)?),
            Tool::ClaudeCode => claude(home, &["mcp", "remove", "--scope", "user", NAME]),
            Tool::Codex => save_with_backup(&path, &edit_toml(&read_optional(&path)?, None)?),
            Tool::Hermes => save_with_backup(&path, &edit_yaml(&read_optional(&path)?, None)?),
        }
    }
}

fn claude(home: &Path, args: &[&str]) -> Result<(), String> {
    let program = find_program(home, "claude").ok_or_else(|| fill(t().err_missing, "claude"))?;
    let output = Command::new(program)
        .args(args)
        .env("HOME", home)
        .current_dir(home)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("claude: {e}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
    }
}

/// Prüft, ob sich die App als MCP-Server starten lässt und antwortet. Liefert die Anzahl Werkzeuge.
pub fn test(setup: &Setup) -> Result<usize, String> {
    use std::io::Write;
    let mut child = Command::new(&setup.exe)
        .args(setup.args())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    if let Some(mut stdin) = child.stdin.take() {
        let requests = concat!(
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#,
            "\n",
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
            "\n"
        );
        stdin.write_all(requests.as_bytes()).map_err(|e| e.to_string())?;
    }
    let output = child.wait_with_output().map_err(|e| e.to_string())?;
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .find_map(|v| v["result"]["tools"].as_array().map(Vec::len))
        .ok_or_else(|| t().err_no_answer.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup(name: &str) -> Setup {
        let home = std::env::temp_dir().join(format!("nobian-craft-connect-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        fs::create_dir_all(&home).unwrap();
        Setup {
            home,
            exe: "/Applications/My Apps/nobian-craft".into(),
            root: "/notes \"x\"".into(),
        }
    }

    fn write(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    #[test]
    fn claude_app_keeps_other_entries_and_refuses_broken_files() {
        let s = setup("claude");
        let file = Tool::ClaudeApp.config_file(&s.home);
        let before = r#"{"zeta": 1, "mcpServers": {"other": {"command": "x"}}}"#;
        write(&file, before);
        Tool::ClaudeApp.connect(&s).unwrap();
        assert!(Tool::ClaudeApp.connected(&s.home));
        let now = fs::read_to_string(&file).unwrap();
        assert!(now.contains("\"other\"") && now.find("zeta").unwrap() < now.find("mcpServers").unwrap());
        let backup = file.with_file_name("claude_desktop_config.json.backup");
        assert_eq!(fs::read_to_string(backup).unwrap(), before);
        Tool::ClaudeApp.disconnect(&s.home).unwrap();
        assert!(!Tool::ClaudeApp.connected(&s.home));
        write(&file, "{ broken");
        assert!(Tool::ClaudeApp.connect(&s).is_err());
        assert_eq!(fs::read_to_string(&file).unwrap(), "{ broken");
        fs::remove_dir_all(s.home).unwrap();
    }

    #[test]
    fn codex_roundtrip() {
        let s = setup("codex");
        let file = Tool::Codex.config_file(&s.home);
        write(&file, "model = \"x\"\n\n[mcp_servers.other]\ncommand = \"o\"\n");
        Tool::Codex.connect(&s).unwrap();
        Tool::Codex.connect(&s).unwrap();
        let now = fs::read_to_string(&file).unwrap();
        assert_eq!(now.matches("[mcp_servers.nobian-craft]").count(), 1);
        assert!(now.starts_with("model = \"x\"\n\n[mcp_servers.other]\ncommand = \"o\"\n\n[mcp_servers.nobian-craft]\n"));
        assert!(Tool::Codex.connected(&s.home));
        Tool::Codex.disconnect(&s.home).unwrap();
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            "model = \"x\"\n\n[mcp_servers.other]\ncommand = \"o\"\n"
        );
        fs::remove_dir_all(s.home).unwrap();
    }

    #[test]
    fn hermes_roundtrip() {
        let s = setup("hermes");
        let file = Tool::Hermes.config_file(&s.home);
        let before = "model:\n  default: x\nmcp_servers:\n    other:\n        command: o\n# end\nskills: []\n";
        write(&file, before);
        Tool::Hermes.connect(&s).unwrap();
        Tool::Hermes.connect(&s).unwrap();
        let now = fs::read_to_string(&file).unwrap();
        assert_eq!(now.matches("nobian-craft:").count(), 1);
        assert!(now.contains("\n    nobian-craft:\n        command: "));
        assert!(now.contains("    other:\n        command: o\n") && now.contains("skills: []"));
        assert!(Tool::Hermes.connected(&s.home));
        Tool::Hermes.disconnect(&s.home).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), before);
        assert_eq!(
            edit_yaml("mcp_servers: {}\n", Some(&s)).unwrap().lines().next(),
            Some("mcp_servers:")
        );
        assert!(edit_yaml("mcp_servers: {a: 1}\n", Some(&s)).is_err());
        fs::remove_dir_all(s.home).unwrap();
    }
}
