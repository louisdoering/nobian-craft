//! Das "Second Brain": kleine Erinnerungs-Dateien plus ein kompakter Index, damit KI-Agenten
//! mit wenigen Tokens finden, was sie brauchen. Wird von der App, dem MCP-Server und dem Chat benutzt.
//! Texte, die eine KI liest, sind auf Englisch.

use crate::i18n;
use crate::settings::{AiAccess, Settings, Space};
use crate::vault::{self, Page, Vault};
use std::io::Write as _;

pub const DIR: &str = "Second Brain";
pub const INDEX: &str = "Second Brain/INDEX.md";
pub const GUIDE: &str = "Second Brain/AGENTS.md";
const LOG: &str = ".nobion-craft/agent-log.jsonl";

pub struct MemoryType {
    pub key: &'static str,
    pub folder: &'static str,
    pub icon: &'static str,
    /// Schlüssel und Ordner aus der ersten, deutschen Version.
    old: [&'static str; 2],
}

const fn kind(key: &'static str, folder: &'static str, icon: &'static str, old: [&'static str; 2]) -> MemoryType {
    MemoryType { key, folder, icon, old }
}

pub const TYPES: [MemoryType; 6] = [
    kind("profile", "About me", "👤", ["profil", "Über mich"]),
    kind("preference", "Preferences", "💙", ["vorliebe", "Vorlieben"]),
    kind("project", "Projects", "🚀", ["projekt", "Projekte"]),
    kind("decision", "Decisions", "📌", ["entscheidung", "Entscheidungen"]),
    kind("knowledge", "Knowledge", "📚", ["wissen", "Wissen"]),
    kind("task", "Tasks", "📝", ["aufgabe", "Aufgaben"]),
];

impl MemoryType {
    /// Name und Erklärung in der Sprache der Oberfläche.
    pub fn label(&self) -> (&'static str, &'static str) {
        let t = i18n::t();
        match self.key {
            "profile" => (t.t_profile, t.t_profile_h),
            "preference" => (t.t_preference, t.t_preference_h),
            "project" => (t.t_project, t.t_project_h),
            "decision" => (t.t_decision, t.t_decision_h),
            "task" => (t.t_task, t.t_task_h),
            _ => (t.t_knowledge, t.t_knowledge_h),
        }
    }
}

/// Ordnername für die Anzeige: die Ordner des Second Brain in der Sprache der Oberfläche.
pub fn folder_label(folder: &str) -> String {
    let mut parts: Vec<&str> = folder.split('/').collect();
    if parts.first() == Some(&DIR) {
        parts[0] = i18n::t().second_brain;
        if let Some(part) = parts.get_mut(1)
            && let Some(kind) = TYPES.iter().find(|k| k.folder == *part)
        {
            *part = kind.label().0;
        }
    }
    parts.join("/")
}

fn known_type(name: &str) -> Option<&'static MemoryType> {
    let name = name.trim().to_lowercase();
    TYPES
        .iter()
        .find(|t| t.key == name || t.folder.to_lowercase() == name || t.old.iter().any(|o| o.to_lowercase() == name))
}

/// Unbekannte Arten zählen als Wissen.
pub fn type_info(key: &str) -> &'static MemoryType {
    known_type(key).unwrap_or(&TYPES[4])
}

/// Gehört die Seite in die gewählte Ansicht (Alles, Notizen, Brain)? Bei ausgeschaltetem
/// Second Brain sind Erinnerungen nirgends zu sehen.
pub fn visible(page: &Page, settings: &Settings) -> bool {
    if page.rel == INDEX || page.rel == GUIDE {
        return false;
    }
    let memory = is_memory(page);
    if !settings.brain {
        return !memory;
    }
    match settings.space {
        Space::All => true,
        Space::Notes => !memory,
        Space::Brain => memory,
    }
}

pub fn is_memory(p: &Page) -> bool {
    p.rel.starts_with("Second Brain/") && p.rel != INDEX && p.rel != GUIDE
}

/// Was eine KI sehen darf.
#[derive(Clone, Default)]
pub struct Scope {
    pub settings: Settings,
}

impl Scope {
    pub fn new(settings: &Settings) -> Self {
        Scope {
            settings: settings.clone(),
        }
    }

    pub fn allows(&self, p: &Page) -> bool {
        if !self.settings.brain {
            return false;
        }
        match self.settings.ai_access {
            AiAccess::Everything => true,
            AiAccess::BrainOnly => p.rel.starts_with("Second Brain/"),
            AiAccess::Selected => p.rel.starts_with("Second Brain/") || self.settings.is_shared(&p.rel),
        }
    }
}

pub fn summary_of(p: &Page) -> String {
    if let Some(s) = p.prop("summary").or_else(|| p.prop("kurz")) {
        return s.to_string();
    }
    let line = p
        .body()
        .lines()
        .map(|l| l.trim().trim_start_matches(['#', '-', '>', '*', ' ']))
        .find(|l| !l.is_empty())
        .unwrap_or("");
    clip(line, 100)
}

pub fn type_of(p: &Page) -> &'static str {
    match p.prop("type").or_else(|| p.prop("typ")).and_then(known_type) {
        Some(t) => t.key,
        None => type_info(p.folder.rsplit('/').next().unwrap_or("")).key,
    }
}

pub fn clip(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

/// Grobe Schätzung: etwa vier Zeichen je Token, bei chinesischen Zeichen eines je Zeichen.
pub fn tokens(text: &str) -> usize {
    let (wide, narrow) = text.chars().fold(
        (0usize, 0usize),
        |(w, n), c| {
            if c >= '\u{2e80}' { (w + 1, n) } else { (w, n + 1) }
        },
    );
    wide + narrow.div_ceil(4)
}

fn memories(vault: &Vault) -> Vec<&Page> {
    vault.pages.iter().filter(|p| is_memory(p)).collect()
}

/// Eine Zeile je Erinnerung: `Name | Kurzfassung`, gruppiert nach Art.
pub fn index_text(vault: &Vault, only: Option<&str>) -> String {
    let all = memories(vault);
    let only = only.filter(|t| !t.trim().is_empty()).map(|t| type_info(t).key);
    let mut out = String::new();
    for kind in &TYPES {
        if only.is_some_and(|o| o != kind.key) {
            continue;
        }
        let group: Vec<_> = all.iter().filter(|p| type_of(p) == kind.key).collect();
        if group.is_empty() {
            continue;
        }
        out.push_str(&format!("## {}\n", kind.key));
        for p in group {
            out.push_str(&format!("- {} | {}\n", p.name, clip(&summary_of(p), 110)));
        }
    }
    if out.is_empty() {
        out.push_str("(no memories yet)\n");
    }
    out
}

pub fn write_index(vault: &mut Vault) {
    let text = format!(
        "---\nicon: 🧭\n---\n<!-- Created automatically. One line per memory: name | summary -->\n{}",
        index_text(vault, None)
    );
    if vault.page(INDEX).map(|p| p.content.as_str()) != Some(text.as_str()) {
        let _ = vault.write(INDEX, &text);
    }
}

fn snippet(page: &Page, words: &[String]) -> Option<String> {
    page.body()
        .lines()
        .map(str::trim)
        .find(|l| {
            let lower = l.to_lowercase();
            words.iter().any(|w| lower.contains(w.as_str()))
        })
        .map(|l| clip(l, 120))
}

/// Volltextsuche, sortiert nach Treffergüte. Liefert (Seitenindex, Punkte, Fundstelle).
pub fn search(vault: &Vault, query: &str, keep: impl Fn(&Page) -> bool) -> Vec<(usize, u32, String)> {
    let words: Vec<String> = query
        .to_lowercase()
        .split_whitespace()
        .map(|w| w.trim_start_matches('#').to_string())
        .filter(|w| !w.is_empty())
        .collect();
    if words.is_empty() {
        return Vec::new();
    }
    let mut hits = Vec::new();
    for (i, p) in vault.pages.iter().enumerate() {
        if p.rel == INDEX || !keep(p) {
            continue;
        }
        let name = p.name.to_lowercase();
        let summary = summary_of(p).to_lowercase();
        let tags = p.tags.join(" ").to_lowercase();
        let mut score = 0u32;
        let mut matched = 0;
        for w in &words {
            let mut s = 0;
            if name.contains(w.as_str()) {
                s += 12;
            }
            if summary.contains(w.as_str()) {
                s += 6;
            }
            if tags.contains(w.as_str()) {
                s += 6;
            }
            s += p.lower.matches(w.as_str()).take(5).count() as u32;
            if s > 0 {
                matched += 1;
            }
            score += s;
        }
        if matched == 0 {
            continue;
        }
        score *= matched;
        if is_memory(p) {
            score += score / 2;
        }
        hits.push((i, score, words.clone()));
    }
    hits.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    hits.truncate(50);
    // Fundstellen erst für die besten Treffer heraussuchen.
    hits.into_iter()
        .map(|(i, score, words)| (i, score, snippet(&vault.pages[i], &words).unwrap_or_default()))
        .collect()
}

pub fn search_text(vault: &Vault, query: &str, limit: usize, scope: &Scope) -> String {
    let hits = search(vault, query, |p| scope.allows(p));
    if hits.is_empty() {
        return "No matches.".to_string();
    }
    let limit = limit.clamp(1, 20);
    let total = hits.len();
    let mut out = String::new();
    for (i, _, found) in hits.into_iter().take(limit) {
        let p = &vault.pages[i];
        let id = if is_memory(p) {
            p.name.clone()
        } else {
            p.rel.trim_end_matches(".md").to_string()
        };
        out.push_str(&format!("- {id} | {}\n", clip(&summary_of(p), 100)));
        if !found.is_empty() && !summary_of(p).starts_with(found.trim_start_matches(['#', '-', ' '])) {
            out.push_str(&format!("  > {found}\n"));
        }
    }
    if total > limit {
        out.push_str(&format!("({} more matches)\n", total - limit));
    }
    out
}

fn find(vault: &Vault, name: &str, scope: &Scope) -> Option<usize> {
    let wanted = name.trim().trim_end_matches(".md").to_lowercase();
    vault
        .pages
        .iter()
        .position(|p| is_memory(p) && p.name.to_lowercase() == wanted)
        .or_else(|| vault.resolve(name))
        .filter(|&i| scope.allows(&vault.pages[i]))
}

fn section_of(body: &str, wanted: &str) -> Option<String> {
    let wanted = wanted.trim().trim_start_matches('#').trim().to_lowercase();
    let mut out = String::new();
    let mut level = 0;
    for line in body.lines() {
        let hashes = line.chars().take_while(|c| *c == '#').count();
        let heading = hashes > 0 && line[hashes..].starts_with(' ');
        if level > 0 && heading && hashes <= level {
            break;
        }
        if level == 0 && heading && line[hashes..].trim().to_lowercase() == wanted {
            level = hashes;
        }
        if level > 0 {
            out.push_str(line);
            out.push('\n');
        }
    }
    (level > 0).then_some(out)
}

const READ_LIMIT: usize = 8000;

pub fn read(vault: &Vault, name: &str, section: Option<&str>, offset: usize, scope: &Scope) -> Result<String, String> {
    let i = find(vault, name, scope).ok_or_else(|| format!("Not found: {name}. Use brain_search or brain_index."))?;
    let p = &vault.pages[i];
    let body = match section.filter(|s| !s.trim().is_empty()) {
        Some(s) => section_of(p.body(), s).ok_or_else(|| {
            let headings: Vec<_> = p
                .body()
                .lines()
                .filter(|l| l.starts_with('#') && l.contains("# "))
                .map(|l| l.trim_start_matches(['#', ' ']))
                .collect();
            format!("No such section. Available: {}", headings.join(", "))
        })?,
        None => p.body().trim().to_string(),
    };
    let total = body.chars().count();
    let part: String = body.chars().skip(offset).take(READ_LIMIT).collect();
    let mut head = format!("# {}", p.name);
    if let Some(updated) = p.prop("updated").or_else(|| p.prop("aktualisiert")) {
        head.push_str(&format!(" ({updated})"));
    }
    let mut out = format!("{head}\n{part}");
    if offset.saturating_add(READ_LIMIT) < total {
        out.push_str(&format!("\n[truncated: continue with offset={}]", offset + READ_LIMIT));
    }
    Ok(out)
}

pub struct Memory<'a> {
    pub name: &'a str,
    pub kind: &'a str,
    pub summary: &'a str,
    pub text: &'a str,
    pub tags: &'a str,
    pub append: bool,
}

/// Setzt eine Eigenschaft und entfernt den alten deutschen Schlüssel.
fn set(content: &str, key: &str, old: &str, value: &str) -> String {
    vault::set_prop(&vault::set_prop(content, old, ""), key, value)
}

/// Legt eine Erinnerung an oder aktualisiert die gleichnamige (keine Doppelten).
pub fn remember(vault: &mut Vault, m: Memory) -> Result<String, String> {
    if m.name.trim().is_empty() {
        return Err("name is missing".into());
    }
    let name = vault::safe_name(m.name);
    let existing = vault
        .pages
        .iter()
        .find(|p| is_memory(p) && p.name.to_lowercase() == name.to_lowercase())
        .cloned();
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    let (rel, mut content) = match &existing {
        Some(p) => (p.rel.clone(), p.content.clone()),
        None => {
            let info = type_info(m.kind);
            let folder = format!("{DIR}/{}", info.folder);
            (
                vault.free_path(&folder, &name, "md"),
                format!("---\nicon: {}\ntype: {}\n---\n", info.icon, info.key),
            )
        }
    };
    let text = m.text.trim();
    if !text.is_empty() {
        let (front, body) = vault::split_front(&content);
        let body = if m.append && !body.trim().is_empty() {
            format!("{}\n{text}\n", body.trim_end())
        } else {
            format!("{text}\n")
        };
        content = format!("{front}{body}");
    }
    if existing.is_some() && !m.kind.is_empty() {
        content = set(&content, "type", "typ", type_info(m.kind).key);
    }
    if !m.summary.trim().is_empty() {
        content = set(&content, "summary", "kurz", &clip(m.summary.trim(), 140));
    }
    if !m.tags.trim().is_empty() {
        content = vault::set_prop(&content, "tags", m.tags);
    }
    content = set(&content, "updated", "aktualisiert", &today);
    vault.write(&rel, &content).map_err(|e| e.to_string())?;
    write_index(vault);
    let verb = if existing.is_some() { "updated" } else { "saved" };
    Ok(format!("{verb}: {name}"))
}

pub fn forget(vault: &mut Vault, name: &str) -> Result<String, String> {
    let wanted = name.trim().to_lowercase();
    let rel = vault
        .pages
        .iter()
        .find(|p| is_memory(p) && p.name.to_lowercase() == wanted)
        .map(|p| p.rel.clone())
        .ok_or_else(|| format!("No memory named {name}."))?;
    vault.trash(&rel).map_err(|e| e.to_string())?;
    write_index(vault);
    Ok(format!("moved to trash: {name}"))
}

#[derive(serde::Serialize, serde::Deserialize, Clone)]
pub struct Access {
    pub time: String,
    pub agent: String,
    pub action: String,
    pub detail: String,
}

impl Access {
    /// Die Handlung in der Sprache der Oberfläche.
    pub fn action_text(&self) -> &str {
        let t = i18n::t();
        match self.action.as_str() {
            "brain_index" => t.a_index,
            "brain_search" => t.a_search,
            "brain_read" => t.a_read,
            "brain_remember" => t.a_remember,
            "brain_forget" => t.a_forget,
            other => other,
        }
    }
}

pub fn log(vault: &Vault, agent: &str, action: &str, detail: &str) {
    let entry = Access {
        time: chrono::Local::now().format("%Y-%m-%d %H:%M").to_string(),
        agent: clip(agent, 40),
        action: action.to_string(),
        detail: clip(detail, 60),
    };
    let path = vault.root.join(LOG);
    let _ = std::fs::create_dir_all(vault.root.join(".nobion-craft"));
    // Klein halten: bei zu großer Datei neu beginnen.
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > 200_000) {
        let _ = std::fs::remove_file(&path);
    }
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path)
        && let Ok(line) = serde_json::to_string(&entry)
    {
        let _ = writeln!(file, "{line}");
    }
}

/// Neueste Zugriffe zuerst.
pub fn recent_access(vault: &Vault, n: usize) -> Vec<Access> {
    let text = std::fs::read_to_string(vault.root.join(LOG)).unwrap_or_default();
    text.lines()
        .rev()
        .filter_map(|l| serde_json::from_str(l).ok())
        .take(n)
        .collect()
}

pub fn guide_text(root: &str) -> String {
    format!(
        r#"---
icon: 🤖
---
# Guide for AI agents
This is your person's memory. Read sparingly, write briefly, in your person's language.

## Finding (in this order)
1. `brain_index` – one line per memory. Without MCP: read `INDEX.md`.
2. `brain_search` – when the index is not enough.
3. `brain_read` – only the one file you really need.

## Remembering
- Save lasting things: preferences, decisions, project state, facts.
- One topic per memory. Same name = update instead of a duplicate.
- `summary` is one sentence that makes sense on its own.
- Never store passwords or keys.

## Without MCP
Folder: `{root}/Second Brain`
New file in `Projects/`, `Knowledge/` and so on, starting with:

```
---
type: project
summary: One sentence
updated: 2026-01-31
---
```
Types: profile, preference, project, decision, knowledge, task.
"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remember_search_read() {
        let dir = std::env::temp_dir().join(format!("nobion-craft-test-{}", std::process::id()));
        let mut v = Vault::open(dir.clone()).unwrap();
        let m = |text, append| Memory {
            name: "Coffee",
            kind: "preference",
            summary: "Drinks coffee black",
            text,
            tags: "food",
            append,
        };
        let all = Scope::default();
        remember(&mut v, m("## Morning\nNo sugar.", false)).unwrap();
        remember(&mut v, m("Tea in the evening.", true)).unwrap();
        assert_eq!(memories(&v).len(), 1);
        assert!(index_text(&v, None).contains("- Coffee | Drinks coffee black"));
        assert!(search_text(&v, "sugar", 5, &all).contains("Coffee"));
        assert!(
            read(&v, "coffee", Some("Morning"), 0, &all)
                .unwrap()
                .contains("Tea in the evening.")
        );
        assert!(read(&v, "../../etc/passwd", None, 0, &all).is_err());
        forget(&mut v, "Coffee").unwrap();
        assert!(memories(&v).is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn scope_limits_what_an_ai_sees_and_old_keys_still_work() {
        let dir = std::env::temp_dir().join(format!("nobion-craft-scope-{}", std::process::id()));
        let mut v = Vault::open(dir.clone()).unwrap();
        v.write("Diary.md", "secret garden").unwrap();
        v.write("Work/Plan.md", "garden plan").unwrap();
        v.write(
            "Second Brain/Vorlieben/Alt.md",
            "---\ntyp: vorliebe\nkurz: Alt\n---\ngarden",
        )
        .unwrap();
        assert!(index_text(&v, None).contains("## preference\n- Alt | Alt"));
        let mut scope = Scope::default();
        assert!(search_text(&v, "garden", 9, &scope).contains("Diary"));
        scope.settings.ai_access = AiAccess::BrainOnly;
        let found = search_text(&v, "garden", 9, &scope);
        assert!(found.contains("Alt") && !found.contains("Diary") && !found.contains("Plan"));
        assert!(read(&v, "Diary", None, 0, &scope).is_err());
        scope.settings.ai_access = AiAccess::Selected;
        scope.settings.ai_shared = vec!["Work".into()];
        let found = search_text(&v, "garden", 9, &scope);
        assert!(found.contains("Work/Plan") && !found.contains("Diary"));
        scope.settings.brain = false;
        assert_eq!(search_text(&v, "garden", 9, &scope), "No matches.");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
