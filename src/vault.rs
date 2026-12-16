//! Der Notizordner: reine Markdown-Dateien auf der Festplatte, kompatibel mit Obsidian.

use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Ordner für Gelöschtes (wie bei Obsidian).
pub const TRASH: &str = ".trash";

#[derive(Clone, Debug)]
pub struct Page {
    /// Pfad relativ zum Notizordner, mit `/` und Endung `.md`.
    pub rel: String,
    /// Titel = Dateiname ohne Endung.
    pub name: String,
    /// Ordner relativ zum Notizordner ("" = oberste Ebene).
    pub folder: String,
    pub content: String,
    pub modified: SystemTime,
    pub props: Vec<(String, String)>,
    pub links: Vec<String>,
    pub tags: Vec<String>,
    /// Text ohne Eigenschaften in Kleinbuchstaben, damit die Suche nicht jedes Mal neu rechnet.
    pub lower: String,
    len: u64,
}

impl Page {
    pub fn prop(&self, key: &str) -> Option<&str> {
        self.props
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v.as_str())
            .filter(|v| !v.is_empty())
    }

    pub fn body(&self) -> &str {
        split_front(&self.content).1
    }
}

pub struct Vault {
    pub root: PathBuf,
    pub pages: Vec<Page>,
    pub folders: Vec<String>,
    pub canvases: Vec<String>,
    signature: u64,
    /// Kleingeschriebener Name bzw. Pfad -> Seite, für schnelle `[[Links]]`.
    names: HashMap<String, usize>,
    paths: HashMap<String, usize>,
}

/// Fingerabdruck des Ordners; ändert er sich, hat jemand Dateien verändert.
pub fn disk_signature(root: &Path) -> u64 {
    signature(&entries(root))
}

fn entries(root: &Path) -> Vec<Entry> {
    let mut entries = Vec::new();
    walk(root, root, 0, &mut entries);
    entries.sort_by_cached_key(|e| e.rel.to_lowercase());
    entries
}

struct Entry {
    rel: String,
    is_dir: bool,
    len: u64,
    modified: SystemTime,
}

fn walk(root: &Path, dir: &Path, depth: usize, out: &mut Vec<Entry>) {
    if depth > 12 || out.len() > 20_000 {
        return;
    }
    let Ok(read) = fs::read_dir(dir) else { return };
    for entry in read.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || name == "node_modules" {
            continue;
        }
        let Ok(kind) = entry.file_type() else { continue };
        // Verknüpfungen werden übersprungen, damit nichts außerhalb des Ordners gelesen wird.
        if kind.is_symlink() {
            continue;
        }
        let path = entry.path();
        let Ok(rel) = path.strip_prefix(root) else { continue };
        let rel = rel.to_string_lossy().replace('\\', "/");
        let meta = entry.metadata().ok();
        let modified = meta
            .as_ref()
            .and_then(|m| m.modified().ok())
            .unwrap_or(SystemTime::UNIX_EPOCH);
        let len = meta.as_ref().map(|m| m.len()).unwrap_or(0);
        if kind.is_dir() {
            out.push(Entry {
                rel,
                is_dir: true,
                len: 0,
                modified,
            });
            walk(root, &path, depth + 1, out);
        } else if rel.ends_with(".md") || rel.ends_with(".canvas") {
            out.push(Entry {
                rel,
                is_dir: false,
                len,
                modified,
            });
        }
    }
}

fn signature(entries: &[Entry]) -> u64 {
    let mut h = DefaultHasher::new();
    for e in entries {
        e.rel.hash(&mut h);
        e.len.hash(&mut h);
        if !e.is_dir {
            e.modified.hash(&mut h);
        }
    }
    h.finish()
}

impl Vault {
    pub fn open(root: PathBuf) -> io::Result<Self> {
        fs::create_dir_all(&root)?;
        let mut vault = Vault {
            root,
            pages: Vec::new(),
            folders: Vec::new(),
            canvases: Vec::new(),
            signature: 0,
            names: HashMap::new(),
            paths: HashMap::new(),
        };
        vault.rescan();
        Ok(vault)
    }

    /// Lädt neu, falls sich auf der Festplatte etwas geändert hat.
    pub fn refresh(&mut self) -> bool {
        let entries = entries(&self.root);
        if signature(&entries) == self.signature {
            return false;
        }
        self.load(entries);
        true
    }

    pub fn rescan(&mut self) {
        let entries = entries(&self.root);
        self.load(entries);
    }

    /// Nur geänderte Dateien werden neu gelesen.
    fn load(&mut self, entries: Vec<Entry>) {
        self.signature = signature(&entries);
        let mut old: HashMap<String, Page> = self.pages.drain(..).map(|p| (p.rel.clone(), p)).collect();
        self.folders.clear();
        self.canvases.clear();
        for e in entries {
            if e.is_dir {
                self.folders.push(e.rel);
            } else if e.rel.ends_with(".canvas") {
                self.canvases.push(e.rel);
            } else if e.len < 4_000_000 {
                match old.remove(&e.rel) {
                    Some(p) if p.modified == e.modified && p.len == e.len => self.pages.push(p),
                    _ => {
                        if let Ok(content) = fs::read_to_string(self.root.join(&e.rel)) {
                            self.pages.push(make_page(e.rel, content, e.modified));
                        }
                    }
                }
            }
        }
        self.index_names();
    }

    fn index_names(&mut self) {
        self.names.clear();
        self.paths.clear();
        for (i, p) in self.pages.iter().enumerate() {
            self.names.entry(p.name.to_lowercase()).or_insert(i);
            self.paths.insert(p.rel.trim_end_matches(".md").to_lowercase(), i);
        }
    }

    pub fn index_of(&self, rel: &str) -> Option<usize> {
        self.pages.iter().position(|p| p.rel == rel)
    }

    pub fn page(&self, rel: &str) -> Option<&Page> {
        self.pages.iter().find(|p| p.rel == rel)
    }

    /// Löst ein `[[Ziel]]` auf: voller Pfad oder Dateiname, Groß-/Kleinschreibung egal.
    pub fn resolve(&self, target: &str) -> Option<usize> {
        let target = target.split(['#', '|']).next().unwrap_or("").trim();
        if target.is_empty() {
            return None;
        }
        let wanted = target.trim_end_matches(".md").to_lowercase();
        if wanted.contains('/') {
            return self.paths.get(&wanted).copied();
        }
        self.names.get(&wanted).copied()
    }

    /// Seiten, die auf `rel` verlinken, jeweils mit der Zeile, in der der Link steht.
    pub fn backlinks(&self, rel: &str) -> Vec<(usize, String)> {
        let Some(target) = self.index_of(rel) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for (i, p) in self.pages.iter().enumerate() {
            if i == target || !p.links.iter().any(|l| self.resolve(l) == Some(target)) {
                continue;
            }
            let needle = self.pages[target].name.to_lowercase();
            let line = p
                .body()
                .lines()
                .find(|l| l.contains("[[") && l.to_lowercase().contains(&needle))
                .unwrap_or("")
                .trim()
                .to_string();
            out.push((i, line));
        }
        out
    }

    /// Seiten, die den Namen von `rel` nennen, ohne darauf zu verlinken (wie in Obsidian).
    pub fn mentions(&self, rel: &str) -> Vec<(usize, String)> {
        let Some(target) = self.index_of(rel) else {
            return Vec::new();
        };
        let name = &self.pages[target].name;
        if name.chars().count() < 2 {
            return Vec::new();
        }
        let needle = name.to_lowercase();
        let mut out = Vec::new();
        for (i, p) in self.pages.iter().enumerate() {
            if i == target || !p.lower.contains(&needle) || find_mention(p.body(), name).is_none() {
                continue;
            }
            let line = p
                .body()
                .lines()
                .find(|l| find_mention(l, name).is_some())
                .unwrap_or("")
                .trim()
                .to_string();
            out.push((i, line));
            if out.len() == 30 {
                break;
            }
        }
        out
    }

    /// Schreibt eine Datei sicher (erst daneben, dann umbenennen) und aktualisiert den Speicher.
    pub fn write(&mut self, rel: &str, content: &str) -> io::Result<()> {
        write_atomic(&self.root.join(rel), content)?;
        let modified = fs::metadata(self.root.join(rel))
            .and_then(|m| m.modified())
            .unwrap_or_else(|_| SystemTime::now());
        if rel.ends_with(".md") {
            let page = make_page(rel.to_string(), content.to_string(), modified);
            match self.index_of(rel) {
                Some(i) => self.pages[i] = page,
                None => {
                    self.pages.push(page);
                    self.pages.sort_by_cached_key(|p| p.rel.to_lowercase());
                    self.index_names();
                }
            }
        } else if rel.ends_with(".canvas") && !self.canvases.iter().any(|c| c == rel) {
            self.canvases.push(rel.to_string());
        }
        let mut folder = parent_of(rel);
        while !folder.is_empty() {
            if !self.folders.contains(&folder) {
                self.folders.push(folder.clone());
                self.folders.sort_by_key(|f| f.to_lowercase());
            }
            folder = parent_of(&folder);
        }
        Ok(())
    }

    /// Freier Dateipfad für einen Seitennamen (hängt bei Bedarf eine Zahl an).
    pub fn free_path(&self, folder: &str, name: &str, ext: &str) -> String {
        let name = safe_name(name);
        let mut n = 1;
        loop {
            let candidate = if n == 1 { name.clone() } else { format!("{name} {n}") };
            let rel = join(folder, &format!("{candidate}.{ext}"));
            if !self.root.join(&rel).exists() {
                return rel;
            }
            n += 1;
        }
    }

    pub fn create(&mut self, folder: &str, name: &str, content: &str) -> io::Result<String> {
        let rel = self.free_path(folder, name, "md");
        self.write(&rel, content)?;
        Ok(rel)
    }

    /// Benennt eine Seite um und zieht alle `[[Links]]` darauf nach (wie Obsidian).
    pub fn rename(&mut self, rel: &str, new_name: &str) -> io::Result<String> {
        let Some(i) = self.index_of(rel) else {
            return Ok(rel.to_string());
        };
        let old_name = self.pages[i].name.clone();
        let folder = self.pages[i].folder.clone();
        let wanted = safe_name(new_name);
        if wanted == old_name {
            return Ok(rel.to_string());
        }
        let new_rel = if wanted.to_lowercase() == old_name.to_lowercase() {
            join(&folder, &format!("{wanted}.md"))
        } else {
            self.free_path(&folder, &wanted, "md")
        };
        let new_name = stem_of(&new_rel);
        // Vor dem Umbenennen merken, welche Seiten wirklich auf diese zeigen.
        let linking: Vec<String> = self
            .backlinks(rel)
            .iter()
            .map(|(j, _)| self.pages[*j].rel.clone())
            .collect();
        fs::rename(self.root.join(rel), self.root.join(&new_rel))?;
        // Unterseiten-Ordner mit umbenennen.
        let old_sub = self.root.join(join(&folder, &old_name));
        let new_sub = self.root.join(join(&folder, &new_name));
        if old_sub.is_dir() && !new_sub.exists() {
            fs::rename(old_sub, new_sub)?;
        }
        self.rescan();
        for source in linking {
            if let Some(p) = self.page(&source) {
                let updated = replace_links(&p.content, &old_name, &new_name);
                if updated != p.content {
                    self.write(&source, &updated)?;
                }
            }
        }
        Ok(new_rel)
    }

    /// Verschiebt eine Datei in den Papierkorb des Notizordners (`.trash`, wie bei Obsidian).
    pub fn trash(&mut self, rel: &str) -> io::Result<()> {
        let bin = self.root.join(TRASH);
        fs::create_dir_all(&bin)?;
        let flat = rel.replace('/', " - ");
        let mut target = bin.join(&flat);
        let mut n = 2;
        while target.exists() {
            target = bin.join(format!("{n} - {flat}"));
            n += 1;
        }
        fs::rename(self.root.join(rel), target)?;
        self.rescan();
        Ok(())
    }

    /// Öffnet die Notiz von heute; `content` ist der Inhalt, falls sie neu ist.
    pub fn daily_note(&mut self, content: &str) -> io::Result<String> {
        let today = chrono::Local::now().format("%Y-%m-%d").to_string();
        // Ordner der ersten Version weiter benutzen, falls es ihn schon gibt.
        let folder = if self.root.join("Tagebuch").is_dir() {
            "Tagebuch"
        } else {
            "Daily"
        };
        let rel = format!("{folder}/{today}.md");
        if !self.root.join(&rel).exists() {
            self.write(&rel, content)?;
        } else if self.index_of(&rel).is_none() {
            self.rescan();
        }
        Ok(rel)
    }
}

fn make_page(rel: String, content: String, modified: SystemTime) -> Page {
    let name = stem_of(&rel);
    let folder = parent_of(&rel);
    let (front, body) = split_front(&content);
    let props = parse_props(front);
    let (links, mut tags) = scan_body(body);
    let lower = body.to_lowercase();
    let len = content.len() as u64;
    if let Some((_, value)) = props.iter().find(|(k, _)| k.eq_ignore_ascii_case("tags")) {
        for t in value.split(',') {
            let t = t.trim().trim_start_matches('#').to_string();
            if !t.is_empty() && !tags.contains(&t) {
                tags.push(t);
            }
        }
    }
    Page {
        rel,
        name,
        folder,
        content,
        modified,
        props,
        links,
        tags,
        lower,
        len,
    }
}

/// Erste Nennung von `name` als ganzes Wort, außerhalb von `[[...]]` und Code. Liefert (Anfang, Ende).
pub fn find_mention(text: &str, name: &str) -> Option<(usize, usize)> {
    let wanted: Vec<char> = name.chars().flat_map(char::to_lowercase).collect();
    if wanted.is_empty() {
        return None;
    }
    // Chinesische Zeichen stehen ohne Leerzeichen nebeneinander; dort gibt es keine Wortgrenze.
    let word = |c: char| c.is_alphanumeric() && c < '\u{2e80}';
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let (mut link, mut code, mut fence) = (false, false, false);
    let mut i = 0;
    while i < chars.len() {
        let (at, c) = chars[i];
        let rest = &text[at..];
        if rest.starts_with("```") {
            fence = !fence;
            i += 3;
            continue;
        }
        if rest.starts_with("[[") {
            link = true;
        } else if rest.starts_with("]]") {
            link = false;
        } else if c == '`' {
            code = !code;
        } else if c == '\n' {
            code = false;
            link = false;
        }
        let starts_word = i == 0 || !word(chars[i - 1].1) || !word(c);
        if !link && !code && !fence && starts_word {
            let mut matched = 0;
            let mut j = i;
            while j < chars.len() && matched < wanted.len() {
                let mut ok = true;
                for l in chars[j].1.to_lowercase() {
                    if wanted.get(matched) == Some(&l) {
                        matched += 1;
                    } else {
                        ok = false;
                        break;
                    }
                }
                if !ok {
                    break;
                }
                j += 1;
            }
            // Erst die Treffer prüfen: ohne Treffer gibt es kein Zeichen vor `j`.
            if matched > 0
                && matched == wanted.len()
                && (j >= chars.len() || !word(chars[j].1) || !word(chars[j - 1].1))
            {
                let end = chars.get(j).map_or(text.len(), |c| c.0);
                return Some((at, end));
            }
        }
        i += 1;
    }
    None
}

/// Macht aus der ersten Nennung einen Link.
pub fn link_mention(content: &str, name: &str) -> Option<String> {
    let (front, body) = split_front(content);
    let (a, b) = find_mention(body, name)?;
    let shown = &body[a..b];
    let link = if shown == name {
        format!("[[{name}]]")
    } else {
        format!("[[{name}|{shown}]]")
    };
    Some(format!("{front}{}{link}{}", &body[..a], &body[b..]))
}

pub fn write_atomic(path: &Path, content: &str) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let file = path
        .file_name()
        .map(|f| f.to_string_lossy().to_string())
        .unwrap_or_default();
    let tmp = path.with_file_name(format!(".{file}.{}.tmp", std::process::id()));
    fs::write(&tmp, content)?;
    fs::rename(&tmp, path).inspect_err(|_| {
        let _ = fs::remove_file(&tmp);
    })
}

pub fn join(folder: &str, file: &str) -> String {
    if folder.is_empty() {
        file.to_string()
    } else {
        format!("{folder}/{file}")
    }
}

pub fn parent_of(rel: &str) -> String {
    rel.rsplit_once('/').map(|(p, _)| p.to_string()).unwrap_or_default()
}

pub fn stem_of(rel: &str) -> String {
    let file = rel.rsplit('/').next().unwrap_or(rel);
    file.rsplit_once('.').map(|(s, _)| s).unwrap_or(file).to_string()
}

/// Macht aus beliebigem Text einen sicheren Dateinamen (nie ein Pfad).
pub fn safe_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_control() || "/\\:*?\"<>|[]#^".contains(c) {
                ' '
            } else {
                c
            }
        })
        .collect();
    let cleaned = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let cleaned: String = cleaned.trim_start_matches(['.', ' ']).chars().take(80).collect();
    let cleaned = cleaned.trim().to_string();
    if cleaned.is_empty() {
        "Untitled".to_string()
    } else {
        cleaned
    }
}

/// Teilt in (Eigenschaften-Block inklusive `---`, restlicher Text).
pub fn split_front(content: &str) -> (&str, &str) {
    if !content.starts_with("---\n") && !content.starts_with("---\r\n") {
        return ("", content);
    }
    let mut offset = content.find('\n').map(|i| i + 1).unwrap_or(content.len());
    for line in content[offset..].split_inclusive('\n') {
        offset += line.len();
        if line.trim_end() == "---" {
            return content.split_at(offset);
        }
    }
    ("", content)
}

fn unquote(s: &str) -> &str {
    let s = s.trim();
    if s.len() >= 2 && ((s.starts_with('"') && s.ends_with('"')) || (s.starts_with('\'') && s.ends_with('\''))) {
        &s[1..s.len() - 1]
    } else {
        s
    }
}

pub fn parse_props(front: &str) -> Vec<(String, String)> {
    let mut props: Vec<(String, String)> = Vec::new();
    for line in front.lines() {
        if line.trim_end() == "---" {
            continue;
        }
        let trimmed = line.trim_start();
        if let Some(item) = trimmed.strip_prefix("- ") {
            if let Some(last) = props.last_mut() {
                if !last.1.is_empty() {
                    last.1.push_str(", ");
                }
                last.1.push_str(unquote(item));
            }
        } else if line.starts_with([' ', '\t']) {
            continue;
        } else if let Some((k, v)) = line.split_once(':') {
            let v = v.trim();
            let v = v
                .strip_prefix('[')
                .and_then(|v| v.strip_suffix(']'))
                .map(|v| v.split(',').map(unquote).collect::<Vec<_>>().join(", "))
                .unwrap_or_else(|| unquote(v).to_string());
            props.push((k.trim().to_string(), v));
        }
    }
    props
}

/// Setzt eine Eigenschaft; ein leerer Wert entfernt sie. Alles andere bleibt unverändert.
pub fn set_prop(content: &str, key: &str, value: &str) -> String {
    let (front, body) = split_front(content);
    let value = value.replace(['\n', '\r'], " ");
    let value = value.trim();
    let line = if value.is_empty() {
        None
    } else if key.eq_ignore_ascii_case("tags") {
        let list: Vec<&str> = value
            .split(',')
            .map(|t| t.trim().trim_start_matches('#'))
            .filter(|t| !t.is_empty())
            .collect();
        Some(format!("{key}: [{}]", list.join(", ")))
    } else {
        Some(format!("{key}: {value}"))
    };

    let mut lines: Vec<String> = front.lines().map(str::to_string).collect();
    if lines.len() >= 2 {
        lines.pop();
        lines.remove(0);
    } else {
        lines.clear();
    }
    let found = lines.iter().position(|l| {
        !l.starts_with([' ', '\t', '-'])
            && l.split_once(':')
                .is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case(key))
    });
    match found {
        Some(i) => {
            let mut end = i + 1;
            while end < lines.len() && lines[end].starts_with([' ', '\t', '-']) {
                end += 1;
            }
            lines.splice(i..end, line);
        }
        None => lines.extend(line),
    }
    if lines.is_empty() {
        body.to_string()
    } else {
        format!("---\n{}\n---\n{body}", lines.join("\n"))
    }
}

/// Sammelt `[[Links]]` und `#Tags` außerhalb von Codeblöcken.
fn scan_body(body: &str) -> (Vec<String>, Vec<String>) {
    let mut links = Vec::new();
    let mut tags = Vec::new();
    let mut fenced = false;
    for line in body.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        // Inline-Code ausblenden.
        let visible: String = line
            .split('`')
            .enumerate()
            .filter(|(i, _)| i % 2 == 0)
            .map(|(_, s)| s)
            .collect::<Vec<_>>()
            .join(" ");
        let mut rest = visible.as_str();
        let mut plain = String::new();
        while let Some(start) = rest.find("[[") {
            plain.push_str(&rest[..start]);
            plain.push(' ');
            let after = &rest[start + 2..];
            let Some(end) = after.find("]]") else {
                rest = after;
                break;
            };
            // Ein einzelnes "[[" davor gehört nicht zum Link: nur das innerste zählt.
            let inner = after[..end].rsplit("[[").next().unwrap_or("");
            let target = inner.split(['|', '#']).next().unwrap_or("").trim();
            if !target.is_empty() {
                links.push(target.to_string());
            }
            rest = &after[end + 2..];
        }
        plain.push_str(rest);
        for word in plain.split_whitespace() {
            if let Some(tag) = word.strip_prefix('#') {
                let tag: String = tag
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '-' || *c == '_' || *c == '/')
                    .collect();
                if tag.chars().any(char::is_alphabetic) && !tags.contains(&tag) {
                    tags.push(tag);
                }
            }
        }
    }
    (links, tags)
}

/// Schreibt den Inhalt eines Links samt "]]" und tauscht dabei das Ziel aus.
fn push_link(out: &mut String, inner: &str, old: &str, new: &str) {
    let cut = inner.find(['|', '#']).unwrap_or(inner.len());
    let (target, suffix) = inner.split_at(cut);
    let (dir, file) = match target.rsplit_once('/') {
        Some((d, f)) => (Some(d), f),
        None => (None, target),
    };
    if file.trim().to_lowercase() == old.to_lowercase() {
        if let Some(dir) = dir {
            out.push_str(dir);
            out.push('/');
        }
        out.push_str(new);
        out.push_str(suffix);
    } else {
        out.push_str(inner);
    }
    out.push_str("]]");
}

/// Ersetzt das Ziel in `[[alt]]`, `[[alt|Text]]`, `[[alt#Abschnitt]]` und `[[Ordner/alt]]`.
pub fn replace_links(content: &str, old: &str, new: &str) -> String {
    let mut out = String::with_capacity(content.len());
    let mut rest = content;
    while let Some(start) = rest.find("[[") {
        out.push_str(&rest[..start + 2]);
        rest = &rest[start + 2..];
        let Some(end) = rest.find("]]") else { break };
        let inner = &rest[..end];
        // Offene Klammern ohne Ende (z. B. im Fließtext erwähnt) überspringen.
        if let Some(nested) = inner.rfind("[[") {
            out.push_str(&rest[..nested + 2]);
            rest = &rest[nested + 2..];
            let Some(end) = rest.find("]]") else { break };
            push_link(&mut out, &rest[..end], old, new);
            rest = &rest[end + 2..];
            continue;
        }
        push_link(&mut out, inner, old, new);
        rest = &rest[end + 2..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn props_roundtrip() {
        let c = "---\nicon: 🧠\ntags:\n  - a\n  - b\n---\nHallo #x [[Ziel|y]]\n";
        let (front, body) = split_front(c);
        assert_eq!(body, "Hallo #x [[Ziel|y]]\n");
        assert_eq!(parse_props(front)[1].1, "a, b");
        let c2 = set_prop(c, "tags", "a, c");
        assert!(c2.contains("tags: [a, c]\n---\n"));
        assert_eq!(set_prop("Text", "status", "Offen"), "---\nstatus: Offen\n---\nText");
        assert_eq!(set_prop("---\nstatus: Offen\n---\nText", "status", ""), "Text");
    }

    #[test]
    fn links_are_renamed() {
        assert_eq!(
            replace_links("[[Alt]] [[alt|x]] [[O/Alt#a]] [[Anders]]", "Alt", "Neu"),
            "[[Neu]] [[Neu|x]] [[O/Neu#a]] [[Anders]]"
        );
        assert_eq!(
            replace_links("Tippe [[ und dann [[Alt]].", "Alt", "Neu"),
            "Tippe [[ und dann [[Neu]]."
        );
        assert_eq!(scan_body("Tippe [[ und dann [[Alt]].").0, ["Alt"]);
    }

    #[test]
    fn names_cannot_escape() {
        assert_eq!(safe_name("../../etc/passwd"), "etc passwd");
        assert!(!safe_name("a/b\\c").contains(['/', '\\']));
        assert_eq!(safe_name("..."), "Untitled");
    }

    #[test]
    fn mentions_skip_links_code_and_parts_of_words() {
        assert_eq!(
            link_mention("Der Plan steht.", "Plan").as_deref(),
            Some("Der [[Plan]] steht.")
        );
        assert_eq!(link_mention("ein plan", "Plan").as_deref(), Some("ein [[Plan|plan]]"));
        assert_eq!(link_mention("Planung [[Plan]] `Plan`", "Plan"), None);
        assert_eq!(
            link_mention("看看项目计划吧", "项目计划").as_deref(),
            Some("看看[[项目计划]]吧")
        );
    }
}
