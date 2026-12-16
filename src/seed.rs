//! Startinhalte: die Anleitung im Second Brain, Beispielseiten auf Wunsch und das Aufräumen
//! der unveränderten deutschen Beispiele aus der ersten Version.

use crate::brain;
use crate::i18n::{self, Lang};
use crate::vault::{self, Vault};

/// Legt Anleitung und Index des Second Brain an, falls sie fehlen.
pub fn ensure_brain(vault: &mut Vault) {
    if !vault.root.join(brain::GUIDE).exists() {
        let guide = brain::guide_text(&vault.root.display().to_string());
        let _ = vault.write(brain::GUIDE, &guide);
    }
    brain::write_index(vault);
}

struct Examples {
    folder: &'static str,
    templates: &'static str,
    plan: (&'static str, &'static str),
    design: (&'static str, &'static str),
    ideas: (&'static str, &'static str),
    meeting: (&'static str, &'static str),
    canvas: (&'static str, &'static str, &'static str),
}

fn texts(lang: Lang) -> Examples {
    match lang {
        Lang::En => Examples {
            folder: "Examples",
            templates: "Templates",
            plan: (
                "Project plan",
                "---\nicon: 🚀\nstatus: In progress\ntags: [project, planning]\n---\n## Goal\nA small example so you can try tables and boards.\n\n## Steps\n1. Collect ideas in the [[Idea collection]]\n2. Work out [[Design ideas]]\n3. Ask two people for feedback\n\n> [!note]- Why this page exists\n> Click the arrow to open or close details like this.\n\n| What | When |\n| --- | --- |\n| Draft | Week 1 |\n| Launch | Week 4 |\n",
            ),
            design: (
                "Design ideas",
                "---\nicon: 🎨\nstatus: Open\ntags: [design]\n---\nPart of the [[Project plan]].\n\n- [ ] Choose colors\n- [ ] Sketch the first screen\n",
            ),
            ideas: (
                "Idea collection",
                "---\nicon: 💡\nstatus: Done\ntags: [ideas]\n---\n## Loose thoughts\n- Weekly review every Friday #habit\n- Mark ==important spots== and **bold words**\n- The Project plan can start next week\n",
            ),
            meeting: (
                "Meeting",
                "---\nicon: 🗒\n---\nDate: {{date}}\n\n## People\n- \n\n## Notes\n- \n\n## Next steps\n- [ ] \n",
            ),
            canvas: ("Idea wall", "Idea\nWhat do we want to achieve?", "Start!"),
        },
        Lang::De => Examples {
            folder: "Beispiele",
            templates: "Vorlagen",
            plan: (
                "Projektplan",
                "---\nicon: 🚀\nstatus: In progress\ntags: [projekt, planung]\n---\n## Ziel\nEin kleines Beispiel, damit du Tabellen und Boards ausprobieren kannst.\n\n## Schritte\n1. Ideen in der [[Ideensammlung]] festhalten\n2. [[Gestaltungsideen]] ausarbeiten\n3. Zwei Leute um Rückmeldung bitten\n\n> [!note]- Wozu diese Seite da ist\n> Mit dem Pfeil klappst du solche Details auf und zu.\n\n| Was | Wann |\n| --- | --- |\n| Entwurf | Woche 1 |\n| Start | Woche 4 |\n",
            ),
            design: (
                "Gestaltungsideen",
                "---\nicon: 🎨\nstatus: Open\ntags: [design]\n---\nGehört zum [[Projektplan]].\n\n- [ ] Farben wählen\n- [ ] Die erste Ansicht skizzieren\n",
            ),
            ideas: (
                "Ideensammlung",
                "---\nicon: 💡\nstatus: Done\ntags: [ideen]\n---\n## Lose Gedanken\n- Jeden Freitag ein Wochenrückblick #gewohnheit\n- ==Wichtige Stellen== und **fette Wörter** markieren\n- Der Projektplan kann nächste Woche beginnen\n",
            ),
            meeting: (
                "Besprechung",
                "---\nicon: 🗒\n---\nDatum: {{date}}\n\n## Teilnehmende\n- \n\n## Notizen\n- \n\n## Nächste Schritte\n- [ ] \n",
            ),
            canvas: ("Ideenwand", "Idee\nWas wollen wir erreichen?", "Los!"),
        },
        Lang::Fr => Examples {
            folder: "Exemples",
            templates: "Modèles",
            plan: (
                "Plan du projet",
                "---\nicon: 🚀\nstatus: In progress\ntags: [projet, planification]\n---\n## Objectif\nUn petit exemple pour essayer les tableaux et les kanbans.\n\n## Étapes\n1. Noter les idées dans la [[Boîte à idées]]\n2. Développer les [[Idées de design]]\n3. Demander l’avis de deux personnes\n\n> [!note]- À quoi sert cette page\n> La flèche permet d’ouvrir et de fermer ce genre de détails.\n\n| Quoi | Quand |\n| --- | --- |\n| Ébauche | Semaine 1 |\n| Lancement | Semaine 4 |\n",
            ),
            design: (
                "Idées de design",
                "---\nicon: 🎨\nstatus: Open\ntags: [design]\n---\nFait partie du [[Plan du projet]].\n\n- [ ] Choisir les couleurs\n- [ ] Esquisser le premier écran\n",
            ),
            ideas: (
                "Boîte à idées",
                "---\nicon: 💡\nstatus: Done\ntags: [idées]\n---\n## Pensées en vrac\n- Un bilan chaque vendredi #habitude\n- Marquer les ==passages importants== et les **mots en gras**\n- Le Plan du projet peut démarrer la semaine prochaine\n",
            ),
            meeting: (
                "Réunion",
                "---\nicon: 🗒\n---\nDate\u{a0}: {{date}}\n\n## Participants\n- \n\n## Notes\n- \n\n## Prochaines étapes\n- [ ] \n",
            ),
            canvas: (
                "Mur d’idées",
                "Idée\nQue voulons-nous atteindre\u{a0}?",
                "C’est parti\u{a0}!",
            ),
        },
        Lang::Zh => Examples {
            folder: "示例",
            templates: "模板",
            plan: (
                "项目计划",
                "---\nicon: 🚀\nstatus: In progress\ntags: [项目, 规划]\n---\n## 目标\n这是一个小示例，方便你试用表格和看板。\n\n## 步骤\n1. 在[[灵感收集]]中记录想法\n2. 完善[[设计想法]]\n3. 请两个人给出反馈\n\n> [!note]- 这个页面有什么用\n> 点击箭头即可展开或收起这类详细内容。\n\n| 事项 | 时间 |\n| --- | --- |\n| 草稿 | 第 1 周 |\n| 发布 | 第 4 周 |\n",
            ),
            design: (
                "设计想法",
                "---\nicon: 🎨\nstatus: Open\ntags: [设计]\n---\n属于[[项目计划]]。\n\n- [ ] 选择颜色\n- [ ] 画出第一个界面的草图\n",
            ),
            ideas: (
                "灵感收集",
                "---\nicon: 💡\nstatus: Done\ntags: [想法]\n---\n## 零散想法\n- 每周五做一次回顾 #习惯\n- 标记==重要内容==和**加粗词语**\n- 项目计划下周就可以开始\n",
            ),
            meeting: (
                "会议记录",
                "---\nicon: 🗒\n---\n日期：{{date}}\n\n## 参加人员\n- \n\n## 记录\n- \n\n## 下一步\n- [ ] \n",
            ),
            canvas: ("灵感墙", "想法\n我们想达成什么？", "开始！"),
        },
    }
}

/// Merkzeichen im Notizordner: die Startseiten wurden schon angeboten.
const STARTED: &str = ".nobion-craft-start";

/// Drei kurze Startseiten (Name, Inhalt), damit die Seitenleiste nicht leer ist.
fn starters(lang: Lang) -> [(&'static str, &'static str); 3] {
    match lang {
        Lang::En => [
            (
                "Getting started",
                "---\nicon: 👋\n---\nClick anywhere and just start writing.\n\n- [ ] Type “/” for headings, lists and tables\n- [ ] Type “[[” to link a page\n- [ ] Open the graph view on the left\n\nCollect your [[Ideas]] and plan them in the [[To-do list]].\n",
            ),
            (
                "Ideas",
                "---\nicon: 💡\n---\n- Write down what is on your mind\n- Move what matters to the [[To-do list]]\n",
            ),
            (
                "To-do list",
                "---\nicon: ✅\n---\n- [ ] Write my first page\n- [ ] Delete these starter pages when I no longer need them (right-click)\n",
            ),
        ],
        Lang::De => [
            (
                "Erste Schritte",
                "---\nicon: 👋\n---\nKlick irgendwohin und schreib einfach los.\n\n- [ ] Tippe „/“ für Überschriften, Listen und Tabellen\n- [ ] Tippe „[[“, um eine Seite zu verlinken\n- [ ] Öffne links die Netzansicht\n\nSammle deine [[Ideen]] und plane sie in der [[To-do-Liste]].\n",
            ),
            (
                "Ideen",
                "---\nicon: 💡\n---\n- Schreib auf, was dir im Kopf herumgeht\n- Was wichtig ist, kommt auf die [[To-do-Liste]]\n",
            ),
            (
                "To-do-Liste",
                "---\nicon: ✅\n---\n- [ ] Meine erste Seite schreiben\n- [ ] Diese Startseiten löschen, wenn ich sie nicht mehr brauche (Rechtsklick)\n",
            ),
        ],
        Lang::Fr => [
            (
                "Premiers pas",
                "---\nicon: 👋\n---\nCliquez n’importe où et commencez à écrire.\n\n- [ ] Tapez «\u{a0}/\u{a0}» pour les titres, listes et tableaux\n- [ ] Tapez «\u{a0}[[\u{a0}» pour lier une page\n- [ ] Ouvrez la vue en graphe à gauche\n\nRassemblez vos [[Idées]] et planifiez-les dans la [[Liste de tâches]].\n",
            ),
            (
                "Idées",
                "---\nicon: 💡\n---\n- Notez ce qui vous passe par la tête\n- Ce qui compte va dans la [[Liste de tâches]]\n",
            ),
            (
                "Liste de tâches",
                "---\nicon: ✅\n---\n- [ ] Écrire ma première page\n- [ ] Supprimer ces pages de départ quand je n’en ai plus besoin (clic droit)\n",
            ),
        ],
        Lang::Zh => [
            (
                "快速上手",
                "---\nicon: 👋\n---\n点击任意位置，直接开始书写。\n\n- [ ] 输入“/”插入标题、列表和表格\n- [ ] 输入“[[”链接到页面\n- [ ] 打开左侧的关系图谱\n\n把你的[[想法]]记下来，再放进[[待办清单]]里安排。\n",
            ),
            (
                "想法",
                "---\nicon: 💡\n---\n- 把脑子里想到的写下来\n- 重要的事情放进[[待办清单]]\n",
            ),
            (
                "待办清单",
                "---\nicon: ✅\n---\n- [ ] 写下我的第一个页面\n- [ ] 不再需要时删除这些起始页面（右键点击）\n",
            ),
        ],
    }
}

/// Legt die Startseiten an – nur einmal und nur, wenn es noch keine eigenen Seiten gibt.
/// Wer sie löscht, bekommt sie nicht wieder.
pub fn starter_pages(vault: &mut Vault) {
    let marker = vault.root.join(STARTED);
    if marker.exists() {
        return;
    }
    let empty = vault.canvases.is_empty()
        && vault
            .pages
            .iter()
            .all(|p| p.rel == brain::GUIDE || p.rel.starts_with(brain::DIR));
    if empty {
        for (name, content) in starters(i18n::lang()) {
            if vault.write(&format!("{name}.md"), content).is_err() {
                return;
            }
        }
    }
    let _ = std::fs::write(marker, "");
}

/// Überträgt unveränderte Startseiten in die gewählte Sprache; liefert (alter, neuer Pfad).
pub fn translate_starters(vault: &mut Vault) -> Vec<(String, String)> {
    let wanted = starters(i18n::lang());
    // Erst alle unveränderten merken: das Umbenennen ändert die Links in den anderen.
    let mut found: Vec<(usize, String)> = Vec::new();
    for lang in Lang::ALL {
        if lang == i18n::lang() {
            continue;
        }
        for (i, (name, content)) in starters(lang).into_iter().enumerate() {
            let rel = format!("{name}.md");
            let untouched = vault.page(&rel).is_some_and(|p| p.content == content);
            if untouched && !vault.root.join(format!("{}.md", wanted[i].0)).exists() {
                found.push((i, rel));
            }
        }
    }
    let mut moved: Vec<(usize, String, String)> = Vec::new();
    for (i, rel) in found {
        if vault.root.join(format!("{}.md", wanted[i].0)).exists() {
            continue;
        }
        if let Ok(new_rel) = vault.rename(&rel, wanted[i].0) {
            moved.push((i, rel, new_rel));
        }
    }
    for (i, _, new_rel) in &moved {
        let _ = vault.write(new_rel, wanted[*i].1);
    }
    moved.into_iter().map(|(_, old, new)| (old, new)).collect()
}

/// Ordner der Beispielseiten in der gewählten Sprache.
pub fn example_folder() -> &'static str {
    texts(i18n::lang()).folder
}

/// Ist `folder` ein Vorlagen-Ordner?
pub fn is_template_folder(folder: &str) -> bool {
    Lang::ALL.iter().any(|&lang| texts(lang).templates == folder)
}

/// Vorlagen-Ordner in der gewählten Sprache.
pub fn template_folder() -> &'static str {
    texts(i18n::lang()).templates
}

/// Legt Beispielseiten an; liefert die erste. Vorhandene Dateien bleiben unberührt.
pub fn examples(vault: &mut Vault) -> Option<String> {
    let t = texts(i18n::lang());
    let path = |name: &str| format!("{}/{name}.md", t.folder);
    let pages = [
        (path(t.plan.0), t.plan.1),
        (path(t.design.0), t.design.1),
        (path(t.ideas.0), t.ideas.1),
        (format!("{}/{}.md", t.templates, t.meeting.0), t.meeting.1),
    ];
    for (rel, content) in &pages {
        if !vault.root.join(rel).exists() {
            let _ = vault.write(rel, content);
        }
    }
    let canvas = format!("{}/{}.canvas", t.folder, t.canvas.0);
    if !vault.root.join(&canvas).exists() {
        let data = serde_json::json!({
            "nodes": [
                {"id": "a", "type": "text", "text": t.canvas.1, "x": -420, "y": -90, "width": 240, "height": 100, "color": "5"},
                {"id": "b", "type": "file", "file": pages[0].0, "x": -60, "y": -160, "width": 280, "height": 190},
                {"id": "c", "type": "file", "file": pages[2].0, "x": -60, "y": 80, "width": 280, "height": 170},
                {"id": "d", "type": "text", "text": t.canvas.2, "x": 330, "y": -90, "width": 180, "height": 70, "color": "4"}
            ],
            "edges": [
                {"id": "e1", "fromNode": "a", "fromSide": "right", "toNode": "b", "toSide": "left"},
                {"id": "e2", "fromNode": "a", "fromSide": "right", "toNode": "c", "toSide": "left"},
                {"id": "e3", "fromNode": "b", "fromSide": "right", "toNode": "d", "toSide": "left"}
            ]
        });
        let _ = vault.write(&canvas, &serde_json::to_string_pretty(&data).unwrap_or_default());
    }
    vault.rescan();
    Some(pages[0].0.clone())
}

// ------------------------------------------------------------------ Erste Version aufräumen

const OLD_PAGES: [(&str, &str); 9] = [
    (
        "Willkommen.md",
        "---\nicon: 👋\ncover: 1\nfavorit: true\ntags: [start]\n---\nNobion Craft: Notizen wie in Notion, verlinkt wie in Obsidian, und ein Gedächtnis für deine KI.\n\n## Probier das aus\n- [ ] Klick irgendwo in den Text und schreib los\n- [ ] Tippe „/“ für Überschriften, Listen, Tabellen und mehr\n- [ ] Tippe „[[“ und verlinke eine andere Seite\n- [x] Diese Seite öffnen\n\n## Gut zu wissen\n> [!tip] Alles gehört dir\n> Jede Seite ist eine einfache Textdatei in deinem Ordner. Nichts liegt in einer Cloud.\n\nSchau dir den [[Projektplan]] an, sammle Gedanken auf der Zeichenfläche oder öffne die [[Ideensammlung]].\nWie deine KI mitliest, steht in [[So funktioniert das Gedächtnis]].\n",
    ),
    (
        "Projekte/Projektplan.md",
        "---\nicon: 🚀\nstatus: In Arbeit\ntags: [projekt, planung]\n---\n## Ziel\nEin Beispielprojekt, damit du Tabellen und Boards ausprobieren kannst.\n\n## Schritte\n1. Ideen sammeln in der [[Ideensammlung]]\n2. [[Website gestalten]]\n3. [[Feedback einholen]]\n\n| Was | Wann |\n| --- | --- |\n| Entwurf | Woche 1 |\n| Start | Woche 4 |\n",
    ),
    (
        "Projekte/Website gestalten.md",
        "---\nicon: 🎨\nstatus: Offen\ntags: [projekt, design]\n---\nGehört zum [[Projektplan]].\n\n- [ ] Farben wählen\n- [ ] Startseite skizzieren\n",
    ),
    (
        "Projekte/Feedback einholen.md",
        "---\nicon: 💬\nstatus: Offen\ntags: [projekt]\n---\nZwei bis drei Leute fragen, bevor der [[Projektplan]] in die nächste Runde geht.\n",
    ),
    (
        "Projekte/Recherche.md",
        "---\nicon: 🔍\nstatus: Fertig\ntags: [planung]\n---\nErgebnisse fließen in die [[Ideensammlung]] ein.\n",
    ),
    (
        "Ideensammlung.md",
        "---\nicon: 💡\nfavorit: true\ntags: [ideen]\n---\n## Lose Gedanken\n- Wochenrückblick jeden Freitag #gewohnheit\n- Leseliste anlegen → [[Leseliste]]\n- Beispiel für ==wichtige Stellen== und **fette Wörter**\n",
    ),
    (
        "Leseliste.md",
        "---\nicon: 📚\ntags: [ideen]\n---\n- [ ] Ein Buch über Gewohnheiten\n- [ ] Ein Artikel über gutes Notieren\n\nAus der [[Ideensammlung]].\n",
    ),
    (
        "Vorlagen/Besprechung.md",
        "---\nicon: 🗒\n---\nDatum: {{datum}}\n\n## Teilnehmende\n- \n\n## Notizen\n- \n\n## Nächste Schritte\n- [ ] \n",
    ),
    (
        "Ideenwand.canvas",
        r#"{
  "nodes": [
    {"id":"a","type":"text","text":"Idee\nWas wollen wir erreichen?","x":-420,"y":-90,"width":240,"height":100,"color":"5"},
    {"id":"b","type":"file","file":"Projekte/Projektplan.md","x":-60,"y":-160,"width":280,"height":190},
    {"id":"c","type":"file","file":"Ideensammlung.md","x":-60,"y":80,"width":280,"height":170},
    {"id":"d","type":"text","text":"Start!","x":330,"y":-90,"width":180,"height":70,"color":"4"}
  ],
  "edges": [
    {"id":"e1","fromNode":"a","fromSide":"right","toNode":"b","toSide":"left"},
    {"id":"e2","fromNode":"a","fromSide":"right","toNode":"c","toSide":"left"},
    {"id":"e3","fromNode":"b","fromSide":"right","toNode":"d","toSide":"left"}
  ]
}"#,
    ),
];

/// Die drei Start-Erinnerungen der ersten Version: (Pfad, Text).
const OLD_MEMORIES: [(&str, &str); 3] = [
    (
        "Second Brain/Über mich/Über mich.md",
        "## Wer ich bin\n- Name: \n- Was ich mache: \n- Was mir wichtig ist:\n",
    ),
    (
        "Second Brain/Vorlieben/Antwortstil.md",
        "- Sprache: Deutsch\n- Kurz und klar, ohne Fachbegriffe\n- Bei wichtigen Entscheidungen erst nachfragen\n\nGilt zusammen mit [[Über mich]].\n",
    ),
    (
        "Second Brain/Wissen/So funktioniert das Gedächtnis.md",
        "Jede Erinnerung ist eine kleine Datei mit einem Satz Kurzfassung.\nDer Index listet nur diese Sätze, deshalb kostet das Nachschlagen kaum Tokens.\n\nSiehe auch [[Antwortstil]] und die [[AGENTS|Anleitung für Agenten]].\n",
    ),
];

/// Legt Beispiele der ersten Version in den Papierkorb, sofern sie nie verändert wurden.
pub fn tidy_first_version(vault: &mut Vault) {
    let read = |vault: &Vault, rel: &str| std::fs::read_to_string(vault.root.join(rel)).ok();
    let mut removed = false;
    let guide_is_old = read(vault, brain::GUIDE).is_some_and(|g| {
        g.starts_with("---\nicon: 🤖\n---\n# Anleitung für KI-Agenten\nDas ist das Gedächtnis deines Menschen.")
            && g.ends_with("aktualisiert: 2026-01-31\n---\n```\n")
    });
    for (rel, content) in OLD_PAGES {
        if read(vault, rel).as_deref() == Some(content) {
            removed |= vault.trash(rel).is_ok();
        }
    }
    for (rel, text) in OLD_MEMORIES {
        if read(vault, rel).is_some_and(|c| vault::split_front(&c).1 == text) {
            removed |= vault.trash(rel).is_ok();
        }
    }
    if guide_is_old {
        removed |= vault.trash(brain::GUIDE).is_ok();
    }
    if removed {
        // Nur leere Ordner lassen sich so entfernen.
        for folder in [
            "Projekte",
            "Vorlagen",
            "Second Brain/Über mich",
            "Second Brain/Vorlieben",
            "Second Brain/Projekte",
            "Second Brain/Entscheidungen",
            "Second Brain/Wissen",
            "Second Brain/Aufgaben",
        ] {
            let _ = std::fs::remove_dir(vault.root.join(folder));
        }
        vault.rescan();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_untouched_first_version_files_are_removed() {
        let dir = std::env::temp_dir().join(format!("nobion-craft-tidy-{}", std::process::id()));
        let mut v = Vault::open(dir.clone()).unwrap();
        v.write("Willkommen.md", OLD_PAGES[0].1).unwrap();
        v.write("Leseliste.md", "meine eigene Liste").unwrap();
        v.write(
            OLD_MEMORIES[0].0,
            &format!("---\ntyp: profil\naktualisiert: 2026-12-16\n---\n{}", OLD_MEMORIES[0].1),
        )
        .unwrap();
        tidy_first_version(&mut v);
        assert!(v.page("Willkommen.md").is_none());
        assert!(v.page("Leseliste.md").is_some());
        assert!(v.page(OLD_MEMORIES[0].0).is_none());
        assert!(dir.join(".trash/Willkommen.md").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn starter_pages_come_once_and_follow_the_language() {
        i18n::set(Lang::En);
        let dir = std::env::temp_dir().join(format!("nobion-craft-start-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut v = Vault::open(dir.clone()).unwrap();
        ensure_brain(&mut v);
        starter_pages(&mut v);
        assert!(v.page("Getting started.md").is_some());

        // Eine eigene Änderung bleibt, der Rest wechselt die Sprache mit.
        v.write("Ideas.md", "mine, see [[To-do list]]").unwrap();
        for lang in [Lang::De, Lang::Zh, Lang::Fr, Lang::En, Lang::De] {
            i18n::set(lang);
            translate_starters(&mut v);
            let [first, _, todo] = starters(lang);
            assert_eq!(v.page(&format!("{}.md", first.0)).unwrap().content, first.1, "{lang:?}");
            assert!(v.page(&format!("{}.md", todo.0)).is_some(), "{lang:?}");
            assert_eq!(v.page("Ideas.md").unwrap().content, format!("mine, see [[{}]]", todo.0));
        }

        // Gelöscht bleibt gelöscht.
        for rel in ["Erste Schritte.md", "Ideas.md", "To-do-Liste.md"] {
            v.trash(rel).unwrap();
        }
        starter_pages(&mut v);
        assert!(v.page("Erste Schritte.md").is_none());
        i18n::set(Lang::En);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn starter_pages_link_to_each_other() {
        for lang in Lang::ALL {
            let [first, ideas, todo] = starters(lang);
            for (page, target) in [(first, ideas.0), (first, todo.0), (ideas, todo.0)] {
                assert!(page.1.contains(&format!("[[{target}]]")), "{lang:?}: {target}");
            }
        }
    }

    #[test]
    fn examples_link_to_each_other_in_every_language() {
        for lang in Lang::ALL {
            i18n::set(lang);
            let dir = std::env::temp_dir().join(format!("nobion-craft-ex-{}-{lang:?}", std::process::id()));
            let mut v = Vault::open(dir.clone()).unwrap();
            let first = examples(&mut v).unwrap();
            for p in &v.pages {
                for link in &p.links {
                    assert!(v.resolve(link).is_some(), "{lang:?}: {link}");
                }
            }
            assert!(!v.backlinks(&first).is_empty());
            assert!(
                !v.mentions(&first).is_empty(),
                "{lang:?}: example of an unlinked mention"
            );
            std::fs::remove_dir_all(dir).unwrap();
        }
        i18n::set(Lang::En);
    }
}
