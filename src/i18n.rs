//! Alle Texte der Oberfläche in vier Sprachen. Jede Zeile braucht alle vier, sonst übersetzt
//! der Compiler nicht. Reihenfolge: Englisch, Deutsch, Französisch, Chinesisch.

use chrono::{Datelike, NaiveDate};
use std::cell::Cell;

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug, serde::Serialize, serde::Deserialize)]
pub enum Lang {
    #[default]
    En,
    De,
    Fr,
    Zh,
}

impl Lang {
    pub const ALL: [Lang; 4] = [Lang::En, Lang::De, Lang::Fr, Lang::Zh];

    /// Name der Sprache in ihr selbst.
    pub fn name(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::De => "German",
            Lang::Fr => "Français",
            Lang::Zh => "中文",
        }
    }

    pub fn texts(self) -> &'static Texts {
        match self {
            Lang::En => &EN,
            Lang::De => &DE,
            Lang::Fr => &FR,
            Lang::Zh => &ZH,
        }
    }
}

thread_local!(static CURRENT: Cell<Lang> = const { Cell::new(Lang::En) });

pub fn set(lang: Lang) {
    CURRENT.set(lang);
}

pub fn lang() -> Lang {
    CURRENT.get()
}

/// Texte in der eingestellten Sprache.
pub fn t() -> &'static Texts {
    lang().texts()
}

/// Setzt `value` an die Stelle von `{}`.
pub fn fill(template: &str, value: impl std::fmt::Display) -> String {
    template.replacen("{}", &value.to_string(), 1)
}

const MONTHS_EN: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const MONTHS_DE: [&str; 12] = [
    "Januar",
    "Februar",
    "März",
    "April",
    "Mai",
    "Juni",
    "Juli",
    "August",
    "September",
    "Oktober",
    "November",
    "Dezember",
];
const MONTHS_FR: [&str; 12] = [
    "janvier",
    "février",
    "mars",
    "avril",
    "mai",
    "juin",
    "juillet",
    "août",
    "septembre",
    "octobre",
    "novembre",
    "décembre",
];
const DAYS_EN: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];
const DAYS_DE: [&str; 7] = [
    "Montag",
    "Dienstag",
    "Mittwoch",
    "Donnerstag",
    "Freitag",
    "Samstag",
    "Sonntag",
];
const DAYS_FR: [&str; 7] = ["Lundi", "Mardi", "Mercredi", "Jeudi", "Vendredi", "Samedi", "Dimanche"];
const DAYS_ZH: [&str; 7] = ["星期一", "星期二", "星期三", "星期四", "星期五", "星期六", "星期日"];

/// Kurzes Datum, z. B. für Tabellen.
pub fn date(d: NaiveDate) -> String {
    let (day, month, year) = (d.day(), d.month0() as usize, d.year());
    match lang() {
        Lang::En => format!("{} {day}, {year}", &MONTHS_EN[month][..3]),
        Lang::De => format!("{day:02}.{:02}.{year}", month + 1),
        Lang::Fr => format!("{day:02}/{:02}/{year}", month + 1),
        Lang::Zh => format!("{year}年{}月{day}日", month + 1),
    }
}

/// Wochentag und Datum, z. B. für die Startseite.
pub fn long_date(d: NaiveDate) -> String {
    let (day, month) = (d.day(), d.month0() as usize);
    let week = d.weekday().num_days_from_monday() as usize;
    match lang() {
        Lang::En => format!("{}, {} {day}", DAYS_EN[week], MONTHS_EN[month]),
        Lang::De => format!("{}, {day}. {}", DAYS_DE[week], MONTHS_DE[month]),
        Lang::Fr => {
            let day = if day == 1 { "1er".to_string() } else { day.to_string() };
            format!("{} {day} {}", DAYS_FR[week], MONTHS_FR[month])
        }
        Lang::Zh => format!("{}月{day}日 {}", month + 1, DAYS_ZH[week]),
    }
}

macro_rules! texts {
    ($($key:ident: $en:expr, $de:expr, $fr:expr, $zh:expr;)*) => {
        pub struct Texts { $(pub $key: &'static str,)* }
        static EN: Texts = Texts { $($key: $en,)* };
        static DE: Texts = Texts { $($key: $de,)* };
        static FR: Texts = Texts { $($key: $fr,)* };
        static ZH: Texts = Texts { $($key: $zh,)* };
        #[cfg(test)]
        const ROWS: &[(&str, [&str; 4])] = &[$((stringify!($key), [$en, $de, $fr, $zh]),)*];
    };
}

texts! {
    // ---------------------------------------------------------------- Netzansicht
    graph_settings: "Graph settings", "Graph-Optionen", "Options du graphe", "图谱设置";
    animate: "Animate", "Zeitraffer", "Animer", "播放动画";
    fit_view: "Fit", "Alles zeigen", "Tout voir", "适应窗口";
    filters: "Filters", "Filter", "Filtres", "筛选";
    graph_search: "Search … (tag: path:)", "Suchen … (tag: path:)", "Chercher… (tag: path:)", "搜索…（tag: path:）";
    show_tags: "Tags", "Tags", "Étiquettes", "标签";
    existing_only: "Existing pages only", "Nur vorhandene Seiten", "Pages existantes seulement", "仅显示已有页面";
    show_orphans: "Pages without links", "Seiten ohne Links", "Pages sans liens", "无链接的页面";
    around: "Around “{}”", "Rund um „{}“", "Autour de «\u{a0}{}\u{a0}»", "“{}”周围";
    depth: "Depth", "Tiefe", "Profondeur", "深度";
    show_all: "Show everything", "Alles zeigen", "Tout afficher", "显示全部";
    colors: "Colors", "Farben", "Couleurs", "颜色";
    by_folder: "By folder and type", "Nach Ordner und Art", "Par dossier et type", "按文件夹和类型";
    by_tag: "By tag", "Nach Tag", "Par étiquette", "按标签";
    by_links: "By number of links", "Nach Anzahl der Links", "Selon le nombre de liens", "按链接数量";
    by_none: "Gray, only your groups", "Grau, nur eigene Gruppen", "Gris, seulement vos groupes", "灰色，仅自定义分组";
    no_tag: "No tag", "Ohne Tag", "Sans étiquette", "无标签";
    links_count: "{} links", "{} Links", "{} liens", "{} 条链接";
    new_group: "+ New color group", "+ Neue Farbgruppe", "+ Nouveau groupe de couleur", "+ 新建颜色分组";
    display: "Display", "Darstellung", "Affichage", "显示";
    arrows: "Arrows", "Pfeile", "Flèches", "箭头";
    dark_background: "Night background", "Nachthintergrund", "Fond nuit", "夜间背景";
    text_fade: "Show names from zoom", "Namen ab Vergrößerung", "Noms à partir du zoom", "显示名称的缩放级别";
    node_size: "Node size", "Punktgröße", "Taille des points", "节点大小";
    link_width: "Link thickness", "Linienstärke", "Épaisseur des liens", "连线粗细";
    forces: "Forces", "Kräfte", "Forces", "力度";
    center_force: "Center force", "Zug zur Mitte", "Force centrale", "向心力";
    repel_force: "Repel force", "Abstoßung", "Force de répulsion", "排斥力";
    link_force: "Link force", "Zugkraft der Links", "Force des liens", "链接力";
    link_distance: "Link distance", "Linklänge", "Longueur des liens", "链接长度";
    restore_defaults: "Restore defaults", "Standard wiederherstellen", "Rétablir les réglages", "恢复默认";
    open_page: "Open", "Öffnen", "Ouvrir", "打开";
    show_around: "Show only its neighborhood", "Nur die Umgebung zeigen", "Afficher seulement son voisinage", "只显示其周围";
    no_matches: "Nothing matches these filters", "Nichts passt zu diesen Filtern", "Aucun résultat avec ces filtres", "没有符合筛选条件的内容";
    graph_count: "{} nodes · {} links", "{} Punkte · {} Verbindungen", "{} nœuds · {} liens", "{} 个节点 · {} 条链接";

    // ---------------------------------------------------------------- Navigation
    search: "Search", "Suchen", "Rechercher", "搜索";
    home: "Home", "Startseite", "Accueil", "主页";
    second_brain: "Second Brain", "Second Brain", "Second Brain", "第二大脑";
    favorites: "Favorites", "Favoriten", "Favoris", "收藏";
    pages: "Pages", "Seiten", "Pages", "页面";
    settings: "Settings", "Einstellungen", "Réglages", "设置";
    space_all: "All", "Alles", "Tout", "全部";
    space_notes: "Notes", "Notizen", "Notes", "笔记";
    space_brain: "Brain", "Brain", "Brain", "大脑";
    space_all_tip: "Notes and Second Brain together", "Notizen und Second Brain zusammen", "Notes et Second Brain réunis", "笔记与第二大脑合并显示";
    space_notes_tip: "Only your notes", "Nur deine Notizen", "Seulement vos notes", "只显示你的笔记";
    space_brain_tip: "Only the Second Brain", "Nur das Second Brain", "Seulement le Second Brain", "只显示第二大脑";
    new_page: "New page", "Neue Seite", "Nouvelle page", "新建页面";
    untitled: "Untitled", "Ohne Titel", "Sans titre", "无标题";
    no_pages_yet: "No pages yet", "Noch keine Seiten", "Aucune page pour l’instant", "还没有页面";
    choose_folder: "Change notes folder …", "Notizordner wechseln …", "Changer de dossier de notes…", "更换笔记文件夹…";
    add_subpage: "Add subpage", "Unterseite anlegen", "Ajouter une sous-page", "添加子页面";
    move_to_trash: "Move to trash", "In den Papierkorb", "Mettre à la corbeille", "移到废纸篓";
    new_page_here: "New page here", "Neue Seite hier", "Nouvelle page ici", "在此新建页面";
    show_as_table: "Show as table", "Als Tabelle anzeigen", "Afficher en tableau", "以表格显示";
    use_for_ai: "Let the AI use this", "Für die KI freigeben", "Autoriser l’IA à l’utiliser", "允许 AI 使用";
    stop_ai: "Stop sharing with the AI", "Freigabe für die KI beenden", "Ne plus partager avec l’IA", "停止与 AI 共享";
    hide_sidebar: "Hide sidebar (⌘\\)", "Seitenleiste ausblenden (⌘\\)", "Masquer la barre latérale (⌘\\)", "隐藏侧边栏 (⌘\\)";
    show_sidebar: "Show sidebar", "Seitenleiste zeigen", "Afficher la barre latérale", "显示侧边栏";
    back: "Back", "Zurück", "Retour", "返回";

    // ---------------------------------------------------------------- Kopfzeile und Meldungen
    saved: "Saved", "Gespeichert", "Enregistré", "已保存";
    more: "More", "Mehr", "Plus", "更多";
    source_view: "Markdown source (⌘E)", "Markdown-Quelltext (⌘E)", "Source Markdown (⌘E)", "Markdown 源码 (⌘E)";
    add_favorite: "Add to favorites", "Zu Favoriten hinzufügen", "Ajouter aux favoris", "添加到收藏";
    remove_favorite: "Remove from favorites", "Aus Favoriten entfernen", "Retirer des favoris", "从收藏中移除";
    side_panel: "Links and outline (⌘J)", "Verlinkungen und Gliederung (⌘J)", "Liens et plan (⌘J)", "链接与大纲 (⌘J)";
    save_as_template: "Save as template", "Als Vorlage speichern", "Enregistrer comme modèle", "存为模板";
    copy_markdown: "Copy Markdown", "Markdown kopieren", "Copier le Markdown", "复制 Markdown";
    template_saved: "Saved as template", "Als Vorlage gespeichert", "Enregistré comme modèle", "已存为模板";
    copied: "Copied", "Kopiert", "Copié", "已复制";
    undo: "Undo", "Rückgängig", "Annuler", "撤销";
    trashed: "“{}” moved to trash", "„{}“ liegt im Papierkorb", "«\u{a0}{}\u{a0}» est dans la corbeille", "“{}”已移到废纸篓";
    conflict: "This page was also changed elsewhere. The other version is saved next to it.", "Die Seite wurde auch woanders geändert. Die andere Fassung liegt daneben.", "Cette page a aussi été modifiée ailleurs. L’autre version est enregistrée à côté.", "此页面在别处也被修改过。另一个版本已保存在旁边。";
    other_version: "other version", "andere Version", "autre version", "另一版本";
    page_gone: "This page no longer exists.", "Diese Seite gibt es nicht mehr.", "Cette page n’existe plus.", "此页面已不存在。";
    failed: "That didn’t work: {}", "Das hat nicht geklappt: {}", "Cela n’a pas fonctionné\u{a0}: {}", "操作失败：{}";
    canvas: "Canvas", "Zeichenfläche", "Tableau blanc", "白板";

    // ---------------------------------------------------------------- Suche und Befehle
    palette_hint: "Search pages, content and commands …", "Seiten, Inhalte und Befehle suchen …", "Rechercher des pages, contenus et commandes…", "搜索页面、内容和命令…";
    command: "Command", "Befehl", "Commande", "命令";
    create_page: "Create page “{}”", "Seite „{}“ anlegen", "Créer la page «\u{a0}{}\u{a0}»", "创建页面“{}”";
    from_template: "From template: {}", "Aus Vorlage: {}", "Depuis le modèle\u{a0}: {}", "从模板创建：{}";
    cmd_daily: "Open today’s note", "Tagesnotiz öffnen", "Ouvrir la note du jour", "打开今日笔记";
    cmd_new_canvas: "New canvas", "Neue Zeichenfläche", "Nouveau tableau blanc", "新建白板";
    cmd_graph: "Open graph view", "Netzansicht öffnen", "Ouvrir la vue en graphe", "打开关系图谱";
    cmd_tables: "Open tables & boards", "Tabellen & Boards öffnen", "Ouvrir tableaux et kanbans", "打开表格与看板";
    cmd_brain: "Open Second Brain", "Second Brain öffnen", "Ouvrir le Second Brain", "打开第二大脑";
    cmd_new_memory: "New memory", "Neue Erinnerung", "Nouveau souvenir", "新建记忆";
    cmd_connect: "Connect AI", "KI verbinden", "Connecter une IA", "连接 AI";
    cmd_chat: "Chat with local AI", "Mit lokaler KI chatten", "Discuter avec une IA locale", "与本地 AI 对话";
    cmd_theme: "Switch light / dark", "Hell / Dunkel wechseln", "Basculer clair / sombre", "切换浅色 / 深色";

    // ---------------------------------------------------------------- Editor
    b_text: "Text", "Text", "Texte", "文本";
    b_text_d: "Plain paragraph", "Einfacher Absatz", "Paragraphe simple", "普通段落";
    b_h1: "Heading 1", "Überschrift 1", "Titre 1", "一级标题";
    b_h1_d: "Large heading", "Große Überschrift", "Grand titre", "大标题";
    b_h2: "Heading 2", "Überschrift 2", "Titre 2", "二级标题";
    b_h2_d: "Medium heading", "Mittlere Überschrift", "Titre moyen", "中标题";
    b_h3: "Heading 3", "Überschrift 3", "Titre 3", "三级标题";
    b_h3_d: "Small heading", "Kleine Überschrift", "Petit titre", "小标题";
    b_bullet: "Bulleted list", "Aufzählung", "Liste à puces", "项目符号列表";
    b_bullet_d: "List with dots", "Liste mit Punkten", "Liste avec des points", "带圆点的列表";
    b_numbered: "Numbered list", "Nummerierte Liste", "Liste numérotée", "编号列表";
    b_numbered_d: "1. 2. 3.", "1. 2. 3.", "1. 2. 3.", "1. 2. 3.";
    b_todo: "To-do", "To-do", "Case à cocher", "待办事项";
    b_todo_d: "With a checkbox", "Mit Häkchen", "Avec une case", "带复选框";
    b_toggle: "Toggle", "Aufklappblock", "Bloc dépliable", "折叠块";
    b_toggle_d: "Hide details until opened", "Details erst beim Öffnen zeigen", "Détails masqués jusqu’à l’ouverture", "展开后才显示详细内容";
    b_quote: "Quote", "Zitat", "Citation", "引用";
    b_quote_d: "Highlighted quote", "Hervorgehobenes Zitat", "Citation mise en valeur", "突出显示的引文";
    b_callout: "Callout", "Hinweis", "Encadré", "标注";
    b_callout_d: "Colored box", "Farbiger Kasten", "Bloc coloré", "彩色提示框";
    b_table: "Table", "Tabelle", "Tableau", "表格";
    b_table_d: "Rows and columns", "Zeilen und Spalten", "Lignes et colonnes", "行和列";
    b_code: "Code", "Code", "Code", "代码";
    b_code_d: "Code block", "Code-Block", "Bloc de code", "代码块";
    b_divider: "Divider", "Trennlinie", "Séparateur", "分割线";
    b_divider_d: "Horizontal line", "Waagerechte Linie", "Ligne horizontale", "水平线";
    b_link: "Link to page", "Seite verlinken", "Lien vers une page", "链接到页面";
    b_link_d: "Reference with [[ ]]", "Verweis mit [[ ]]", "Référence avec [[ ]]", "用 [[ ]] 引用";
    b_embed: "Embed page", "Seite einbetten", "Intégrer une page", "嵌入页面";
    b_embed_d: "Show another page here", "Andere Seite hier anzeigen", "Afficher une autre page ici", "在此显示另一个页面";
    hint_paragraph: "Type “/” for commands or “[[” for links …", "Tippe „/“ für Befehle oder „[[“ für Links …", "Tapez «\u{a0}/\u{a0}» pour les commandes ou «\u{a0}[[\u{a0}» pour un lien…", "输入“/”调出命令，输入“[[”插入链接…";
    hint_heading: "Heading", "Überschrift", "Titre", "标题";
    hint_todo: "To-do", "To-do", "À faire", "待办";
    hint_list: "List", "Liste", "Liste", "列表";
    block_below: "⌘ + Enter: new block below", "⌘ + Enter: neuer Block darunter", "⌘ + Entrée\u{a0}: nouveau bloc en dessous", "⌘ + 回车：在下方新建块";
    insert_below: "Add block below", "Block darunter einfügen", "Ajouter un bloc en dessous", "在下方添加块";
    delete: "Delete", "Löschen", "Supprimer", "删除";
    duplicate: "Duplicate", "Duplizieren", "Dupliquer", "创建副本";
    move_up: "Move up", "Nach oben", "Monter", "上移";
    move_down: "Move down", "Nach unten", "Descendre", "下移";
    turn_into: "Turn into", "Umwandeln in", "Transformer en", "转换为";
    link_menu: "Link to page", "Seite verlinken", "Lien vers une page", "链接到页面";
    blocks_menu: "Blocks", "Blöcke", "Blocs", "内容块";
    menu_new_page: "new page", "neue Seite", "nouvelle page", "新页面";
    column_1: "Column 1", "Spalte 1", "Colonne 1", "列 1";
    column_2: "Column 2", "Spalte 2", "Colonne 2", "列 2";
    callout_title: "Note", "Hinweis", "Remarque", "提示";
    toggle_title: "Toggle", "Details", "Détails", "详细内容";
    embed_missing: "Page not found: {}", "Seite nicht gefunden: {}", "Page introuvable\u{a0}: {}", "找不到页面：{}";

    // ---------------------------------------------------------------- Seitenansicht
    remove_cover: "Remove", "Entfernen", "Retirer", "移除";
    change_cover: "Change color", "Farbe ändern", "Changer la couleur", "更换颜色";
    add_icon: "☺ Add icon", "☺ Symbol hinzufügen", "☺ Ajouter une icône", "☺ 添加图标";
    add_cover: "▭ Add cover", "▭ Titelbild hinzufügen", "▭ Ajouter une couverture", "▭ 添加封面";
    remove_icon: "Remove icon", "Symbol entfernen", "Retirer l’icône", "移除图标";
    add_property: "+ Add a property", "+ Eigenschaft hinzufügen", "+ Ajouter une propriété", "+ 添加属性";
    custom_property: "Custom …", "Eigene …", "Personnalisée…", "自定义…";
    name: "Name", "Name", "Nom", "名称";
    value: "Value", "Wert", "Valeur", "值";
    add: "Add", "Hinzufügen", "Ajouter", "添加";
    cancel: "Cancel", "Abbrechen", "Annuler", "取消";
    edit_tags: "Edit tags", "Tags bearbeiten", "Modifier les étiquettes", "编辑标签";
    comma_separated: "separated by commas", "durch Komma getrennt", "séparées par des virgules", "用逗号分隔";
    empty: "Empty", "Leer", "Vide", "空";
    remove: "Remove", "Entfernen", "Retirer", "移除";
    st_open: "Open", "Offen", "À faire", "未开始";
    st_progress: "In progress", "In Arbeit", "En cours", "进行中";
    st_done: "Done", "Fertig", "Terminé", "已完成";
    p_status: "Status", "Status", "Statut", "状态";
    p_tags: "Tags", "Tags", "Étiquettes", "标签";
    p_summary: "Summary", "Kurzfassung", "Résumé", "摘要";
    p_type: "Type", "Art", "Type", "类型";
    p_updated: "Updated", "Aktualisiert", "Mis à jour", "更新时间";
    index_note: "This overview is created automatically. Edit the memories themselves, not the index.", "Diese Übersicht wird automatisch erzeugt. Ändere die einzelnen Erinnerungen, nicht den Index.", "Ce sommaire est créé automatiquement. Modifiez les souvenirs eux-mêmes, pas le sommaire.", "此总览为自动生成。请修改各条记忆本身，不要改索引。";
    summary_tip: "Tip: one sentence under “Summary” helps your AI find this memory using very few tokens.", "Tipp: Ein Satz bei „Kurzfassung“ hilft deiner KI, diese Erinnerung mit wenigen Tokens zu finden.", "Astuce\u{a0}: une phrase dans «\u{a0}Résumé\u{a0}» aide votre IA à retrouver ce souvenir avec très peu de tokens.", "提示：在“摘要”里写一句话，AI 只需很少的 token 就能找到这条记忆。";
    linked_from: "Linked from", "Verlinkt von", "Citée par", "反向链接";
    outline: "On this page", "Auf dieser Seite", "Sur cette page", "本页目录";
    local_graph: "Local graph", "Lokales Netz", "Graphe local", "局部图谱";
    outgoing: "Links on this page", "Links auf dieser Seite", "Liens de cette page", "本页链接";
    unlinked: "Unlinked mentions", "Erwähnungen ohne Link", "Mentions sans lien", "未链接的提及";
    link_it: "Link", "Verlinken", "Lier", "添加链接";
    nothing_here: "Nothing here yet.", "Noch nichts da.", "Rien pour l’instant.", "暂无内容。";

    // ---------------------------------------------------------------- Tabellen, Boards, Netz, Zeichenfläche
    tables_boards: "Tables & boards", "Tabellen & Boards", "Tableaux et kanbans", "表格与看板";
    graph_view: "Graph view", "Netzansicht", "Vue en graphe", "关系图谱";
    all_pages: "All pages", "Alle Seiten", "Toutes les pages", "所有页面";
    view_table: "▦  Table", "▦  Tabelle", "▦  Tableau", "▦  表格";
    view_board: "▥  Board", "▥  Board", "▥  Kanban", "▥  看板";
    new_button: "New", "Neu", "Nouveau", "新建";
    filter: "Filter …", "Filtern …", "Filtrer…", "筛选…";
    col_changed: "Edited", "Geändert", "Modifié", "修改时间";
    empty_table: "No pages here yet.", "Noch keine Seiten hier.", "Aucune page ici pour l’instant.", "这里还没有页面。";
    no_status: "No status", "Ohne Status", "Sans statut", "无状态";
    add_card: "+ Card", "+ Karte", "+ Carte", "+ 卡片";
    add_page_card: "+ Page", "+ Seite", "+ Page", "+ 页面";
    canvas_hint: "Double-click: new card · Drag the dot: connect", "Doppelklick: neue Karte · Punkt ziehen: verbinden", "Double-clic\u{a0}: nouvelle carte · Glisser le point\u{a0}: relier", "双击新建卡片 · 拖动圆点进行连接";
    missing_page: "Page missing", "Seite fehlt", "Page manquante", "页面缺失";

    // ---------------------------------------------------------------- Startseite
    morning: "Good morning", "Guten Morgen", "Bonjour", "早上好";
    afternoon: "Good afternoon", "Guten Tag", "Bon après-midi", "下午好";
    evening: "Good evening", "Guten Abend", "Bonsoir", "晚上好";
    welcome_line: "Welcome to Nobion Craft – write in blocks, link your pages and give your AI a memory.", "Willkommen bei Nobion Craft – schreib in Blöcken, verlinke deine Seiten und gib deiner KI ein Gedächtnis.", "Bienvenue dans Nobion Craft\u{a0}: écrivez en blocs, reliez vos pages et offrez une mémoire à votre IA.", "欢迎使用 Nobion Craft：用内容块写作，链接你的页面，让你的 AI 拥有记忆。";
    templates_h: "Templates", "Vorlagen", "Modèles", "模板";
    today_note: "Today’s note", "Tagesnotiz", "Note du jour", "今日笔记";
    recent: "Recently edited", "Zuletzt bearbeitet", "Modifiées récemment", "最近编辑";
    how_it_works: "How it works", "So funktioniert es", "Comment ça marche", "使用说明";
    how_hint: "Open only what you want to know.", "Klapp nur auf, was du wissen möchtest.", "Ouvrez seulement ce qui vous intéresse.", "想了解哪一项，就展开哪一项。";
    h_write: "Writing", "Schreiben", "Écrire", "写作";
    h_write_b: "Click anywhere and type. Type “/” to add headings, lists, to-dos, toggles, tables and more. Markdown shortcuts work too: “# ” makes a heading, “- ” a list, “[] ” a to-do. Drag the dotted handle on the left to move a block. ⌘Z undoes.", "Klick irgendwo hin und schreib. Mit „/“ fügst du Überschriften, Listen, To-dos, Aufklappblöcke, Tabellen und mehr ein. Markdown-Kürzel gehen auch: „# “ wird zur Überschrift, „- “ zur Liste, „[] “ zum To-do. Am Punktegriff links ziehst du Blöcke an eine andere Stelle. ⌘Z macht rückgängig.", "Cliquez n’importe où et écrivez. Tapez «\u{a0}/\u{a0}» pour ajouter des titres, des listes, des cases à cocher, des blocs dépliables, des tableaux et plus encore. Les raccourcis Markdown fonctionnent aussi\u{a0}: «\u{a0}# \u{a0}» crée un titre, «\u{a0}- \u{a0}» une liste, «\u{a0}[] \u{a0}» une case. Faites glisser la poignée à points à gauche pour déplacer un bloc. ⌘Z annule.", "点击任意位置即可输入。输入“/”可添加标题、列表、待办、折叠块、表格等。也支持 Markdown 快捷写法：“# ”变为标题，“- ”变为列表，“[] ”变为待办。拖动左侧的点状手柄可移动内容块。⌘Z 撤销。";
    h_links: "Linking pages", "Seiten verlinken", "Relier des pages", "链接页面";
    h_links_b: "Type “[[” and pick a page. Every page shows who links to it. The panel button at the top right (⌘J) shows the local graph, mentions without a link and the outline. “![[Page]]” shows one page inside another, and the graph view draws all connections.", "Tippe „[[“ und wähle eine Seite. Jede Seite zeigt, wer auf sie verlinkt. Der Knopf oben rechts (⌘J) öffnet das lokale Netz, Erwähnungen ohne Link und die Gliederung. „![[Seite]]“ zeigt eine Seite innerhalb einer anderen, und die Netzansicht zeichnet alle Verbindungen.", "Tapez «\u{a0}[[\u{a0}» et choisissez une page. Chaque page indique qui la cite. Le bouton en haut à droite (⌘J) affiche le graphe local, les mentions sans lien et le plan. «\u{a0}![[Page]]\u{a0}» affiche une page dans une autre, et la vue en graphe dessine toutes les connexions.", "输入“[[”并选择页面。每个页面都会显示哪些页面链接到它。右上角的按钮（⌘J）可打开局部图谱、未链接的提及和目录。“![[页面]]”可在一个页面中显示另一个页面，关系图谱则画出所有连接。";
    h_find: "Finding things", "Wiederfinden", "Retrouver", "查找内容";
    h_find_b: "⌘K searches titles, contents and commands. “#tag” finds all pages with that tag. Favorites (the star) stay at the top of the sidebar. Tables and boards show the same pages sorted by status.", "⌘K durchsucht Titel, Inhalte und Befehle. „#tag“ findet alle Seiten mit diesem Tag. Favoriten (der Stern) stehen oben in der Seitenleiste. Tabellen und Boards zeigen dieselben Seiten nach Status geordnet.", "⌘K recherche dans les titres, les contenus et les commandes. «\u{a0}#étiquette\u{a0}» trouve toutes les pages portant cette étiquette. Les favoris (l’étoile) restent en haut de la barre latérale. Les tableaux et kanbans montrent les mêmes pages classées par statut.", "⌘K 可搜索标题、内容和命令。“#标签”可找到带该标签的所有页面。收藏（星标）显示在侧边栏顶部。表格和看板按状态展示同样的页面。";
    h_brain: "Second Brain", "Second Brain", "Second Brain", "第二大脑";
    h_brain_b: "A small memory your AI reads: who you are, how you like things, projects and decisions. Each memory has a one-sentence summary, so the AI reads a short list first and opens only what it needs. With the switch in the sidebar you see everything together, only your notes or only the Second Brain. In Settings you can turn it off and choose what the AI may use.", "Ein kleines Gedächtnis, das deine KI liest: wer du bist, wie du es magst, Projekte und Entscheidungen. Jede Erinnerung hat eine Kurzfassung aus einem Satz, so liest die KI erst eine kurze Liste und öffnet nur, was sie braucht. Mit dem Schalter in der Seitenleiste siehst du alles zusammen, nur deine Notizen oder nur das Second Brain. In den Einstellungen kannst du es ausschalten und festlegen, was die KI nutzen darf.", "Une petite mémoire que lit votre IA\u{a0}: qui vous êtes, vos préférences, vos projets et décisions. Chaque souvenir a un résumé d’une phrase\u{a0}: l’IA lit d’abord une courte liste et n’ouvre que ce qu’il lui faut. Avec le sélecteur de la barre latérale, vous voyez tout ensemble, seulement vos notes ou seulement le Second Brain. Dans les réglages, vous pouvez le désactiver et choisir ce que l’IA peut utiliser.", "这是供 AI 阅读的小型记忆库：你是谁、你的偏好、项目和决定。每条记忆都有一句话摘要，AI 先看简短清单，只打开需要的内容。用侧边栏的开关可以查看全部、只看笔记或只看第二大脑。在设置中可以关闭它，并选择 AI 能使用哪些内容。";
    h_connect: "Connecting an AI", "Eine KI verbinden", "Connecter une IA", "连接 AI";
    h_connect_b: "Open “Connect AI”. For the Claude app, Claude Code, Codex and Hermes one click sets everything up. A local AI through Ollama can chat with your notes right here in Nobion Craft.", "Öffne „KI verbinden“. Für die Claude-App, Claude Code, Codex und Hermes richtet ein Klick alles ein. Eine lokale KI über Ollama kann direkt hier in Nobion Craft mit deinen Notizen chatten.", "Ouvrez «\u{a0}Connecter une IA\u{a0}». Pour l’application Claude, Claude Code, Codex et Hermes, un clic suffit. Une IA locale via Ollama peut discuter avec vos notes directement dans Nobion Craft.", "打开“连接 AI”。Claude 应用、Claude Code、Codex 和 Hermes 只需点一下即可完成设置。通过 Ollama 运行的本地 AI 可以直接在 Nobion Craft 里基于你的笔记对话。";
    h_cost: "Costs and privacy", "Kosten und Datenschutz", "Coûts et confidentialité", "费用与隐私";
    h_cost_b: "Nobion Craft is free, needs no account and uses no credits. Each AI program bills its own way. With a local model, nothing leaves your computer. With a cloud AI, whatever it reads from your notes is sent to that provider.", "Nobion Craft ist kostenlos, braucht kein Konto und verbraucht keine Credits. Jedes KI-Programm rechnet selbst ab. Mit einem lokalen Modell verlässt nichts deinen Rechner. Bei einer Cloud-KI wird alles, was sie aus deinen Notizen liest, an deren Anbieter gesendet.", "Nobion Craft est gratuit, sans compte et sans crédits. Chaque programme d’IA a sa propre facturation. Avec un modèle local, rien ne quitte votre ordinateur. Avec une IA en ligne, tout ce qu’elle lit dans vos notes est envoyé à son fournisseur.", "Nobion Craft 免费使用，无需账户，也不消耗任何额度。各 AI 程序按自己的方式收费。使用本地模型时，数据不会离开你的电脑。使用云端 AI 时，它从笔记中读取的内容会发送给该服务商。";
    h_files: "Your files", "Deine Dateien", "Vos fichiers", "你的文件";
    h_files_b: "Every page is a plain Markdown file in your notes folder. You can point Nobion Craft at an existing Obsidian folder in Settings. Deleted pages go to the folder “.trash” inside it.", "Jede Seite ist eine einfache Markdown-Datei in deinem Notizordner. In den Einstellungen kannst du auch einen vorhandenen Obsidian-Ordner wählen. Gelöschte Seiten landen darin im Ordner „.trash“.", "Chaque page est un simple fichier Markdown dans votre dossier de notes. Dans les réglages, vous pouvez choisir un dossier Obsidian existant. Les pages supprimées vont dans son dossier «\u{a0}.trash\u{a0}».", "每个页面都是笔记文件夹里的一个普通 Markdown 文件。可在设置中指向现有的 Obsidian 文件夹。删除的页面会移到其中的“.trash”文件夹。";
    h_keys: "Shortcuts", "Tastenkürzel", "Raccourcis", "快捷键";
    h_keys_b: "⌘K search · ⌘N new page · ⌘J links panel · ⌘E Markdown source · ⌘\\ sidebar · ⌘[ back · ⌘B bold · ⌘I italic · ⌘Enter tick a to-do", "⌘K Suchen · ⌘N neue Seite · ⌘J Verlinkungen · ⌘E Quelltext · ⌘\\ Seitenleiste · ⌘[ zurück · ⌘B fett · ⌘I kursiv · ⌘Enter To-do abhaken", "⌘K rechercher · ⌘N nouvelle page · ⌘J liens · ⌘E source · ⌘\\ barre latérale · ⌘[ retour · ⌘B gras · ⌘I italique · ⌘Entrée cocher une case", "⌘K 搜索 · ⌘N 新建页面 · ⌘J 链接面板 · ⌘E 源码 · ⌘\\ 侧边栏 · ⌘[ 返回 · ⌘B 加粗 · ⌘I 斜体 · ⌘回车 勾选待办";
    add_examples: "Add example pages", "Beispielseiten hinzufügen", "Ajouter des pages d’exemple", "添加示例页面";

    // ---------------------------------------------------------------- Second Brain
    brain_intro: "The memory for your AI agents. They read a short list first and open only what they need.", "Das Gedächtnis für deine KI-Agenten. Sie lesen zuerst eine kurze Liste und öffnen nur, was sie brauchen.", "La mémoire de vos agents IA. Ils lisent d’abord une courte liste et n’ouvrent que le nécessaire.", "为你的 AI 助手准备的记忆库。它们先读简短清单，只打开需要的内容。";
    memories: "Memories", "Erinnerungen", "Souvenirs", "记忆条数";
    tokens_overview: "Tokens for the overview", "Tokens für den Überblick", "Tokens pour l’aperçu", "总览所需 token";
    tokens_all: "Tokens to read everything", "Tokens, um alles zu lesen", "Tokens pour tout lire", "全部读取所需 token";
    add_memory: "+ Memory", "+ Erinnerung", "+ Souvenir", "+ 记忆";
    view_index: "View index", "Index ansehen", "Voir le sommaire", "查看索引";
    agent_guide: "Guide for agents", "Anleitung für Agenten", "Guide pour les agents", "助手指南";
    t_profile: "About me", "Über mich", "À propos de moi", "关于我";
    t_profile_h: "Who you are", "Wer du bist", "Qui vous êtes", "你是谁";
    t_preference: "Preferences", "Vorlieben", "Préférences", "偏好";
    t_preference_h: "How you like to work", "Wie du arbeiten möchtest", "Votre façon de travailler", "你喜欢的工作方式";
    t_project: "Projects", "Projekte", "Projets", "项目";
    t_project_h: "Ongoing projects and their state", "Laufende Vorhaben und ihr Stand", "Projets en cours et leur avancement", "进行中的项目及其状态";
    t_decision: "Decisions", "Entscheidungen", "Décisions", "决定";
    t_decision_h: "What was decided and why", "Was beschlossen wurde und warum", "Ce qui a été décidé, et pourquoi", "决定了什么、为什么";
    t_knowledge: "Knowledge", "Wissen", "Connaissances", "知识";
    t_knowledge_h: "Facts to look up", "Fakten zum Nachschlagen", "Faits à consulter", "可查阅的事实";
    t_task: "Tasks", "Aufgaben", "Tâches", "任务";
    t_task_h: "Open points", "Offene Punkte", "Points en suspens", "待处理事项";
    no_memories: "No memories yet. Add one yourself, or connect an AI and ask it to remember something.", "Noch keine Erinnerungen. Leg selbst eine an, oder verbinde eine KI und bitte sie, sich etwas zu merken.", "Aucun souvenir pour l’instant. Ajoutez-en un, ou connectez une IA et demandez-lui de retenir quelque chose.", "还没有记忆。你可以自己添加，或连接 AI 并让它记住一些内容。";
    recent_access: "Recent agent activity", "Letzte Zugriffe deiner Agenten", "Activité récente des agents", "助手最近的访问记录";
    no_access: "None yet. As soon as a connected agent reads or remembers something, it shows up here.", "Noch keine. Sobald ein verbundener Agent liest oder sich etwas merkt, steht es hier.", "Aucune pour l’instant. Dès qu’un agent connecté lit ou retient quelque chose, cela s’affiche ici.", "暂无记录。已连接的助手一旦读取或记住内容，就会显示在这里。";
    a_index: "read the index", "hat den Index gelesen", "a lu le sommaire", "读取了索引";
    a_search: "searched", "hat gesucht", "a fait une recherche", "进行了搜索";
    a_read: "read", "hat gelesen", "a lu", "读取了内容";
    a_remember: "remembered", "hat sich gemerkt", "a mémorisé", "记住了内容";
    a_forget: "forgot", "hat vergessen", "a oublié", "删除了记忆";

    // ---------------------------------------------------------------- Einstellungen
    language: "Language", "Sprache", "Langue", "语言";
    appearance: "Appearance", "Darstellung", "Apparence", "外观";
    theme: "Theme", "Design", "Thème", "主题";
    light: "Light", "Hell", "Clair", "浅色";
    dark: "Dark", "Dunkel", "Sombre", "深色";
    system: "System", "System", "Système", "跟随系统";
    text_size: "Text size", "Textgröße", "Taille du texte", "文字大小";
    small: "Small", "Klein", "Petite", "小";
    normal: "Default", "Standard", "Normale", "默认";
    large: "Large", "Groß", "Grande", "大";
    page_font: "Page font", "Schrift der Seiten", "Police des pages", "页面字体";
    sans: "Sans", "Serifenlos", "Sans empattement", "无衬线";
    serif: "Serif", "Serif", "Avec empattement", "衬线";
    mono: "Mono", "Monospace", "Monospace", "等宽";
    full_width: "Full-width pages", "Seiten in voller Breite", "Pages en pleine largeur", "页面全宽显示";
    on: "On", "An", "Activé", "开";
    off: "Off", "Aus", "Désactivé", "关";
    use_brain: "Use Second Brain", "Second Brain verwenden", "Utiliser le Second Brain", "启用第二大脑";
    use_brain_d: "Off: it disappears from the app and connected AIs get no access. Your files stay where they are.", "Aus: Es verschwindet aus der App, und verbundene KIs bekommen keinen Zugriff. Deine Dateien bleiben, wo sie sind.", "Désactivé\u{a0}: il disparaît de l’application et les IA connectées n’ont aucun accès. Vos fichiers restent en place.", "关闭后：应用中不再显示，已连接的 AI 也无法访问。你的文件保持原样。";
    view_mode: "What you see", "Was du siehst", "Ce que vous voyez", "显示内容";
    view_mode_d: "Applies to the sidebar, search, tables and graph view. The same switch is at the top of the sidebar.", "Gilt für Seitenleiste, Suche, Tabellen und Netzansicht. Derselbe Schalter steht oben in der Seitenleiste.", "S’applique à la barre latérale, à la recherche, aux tableaux et au graphe. Le même sélecteur se trouve en haut de la barre latérale.", "适用于侧边栏、搜索、表格和关系图谱。侧边栏顶部也有同样的开关。";
    ai_access: "What the AI may use", "Was die KI nutzen darf", "Ce que l’IA peut utiliser", "AI 可使用的内容";
    ai_everything: "All notes", "Alle Notizen", "Toutes les notes", "所有笔记";
    ai_brain: "Only Second Brain", "Nur Second Brain", "Second Brain uniquement", "仅第二大脑";
    ai_selected: "Second Brain + my selection", "Second Brain + meine Auswahl", "Second Brain + ma sélection", "第二大脑 + 我选择的内容";
    ai_note: "Applies to connected AIs and the built-in chat. A program that can open files on your Mac by itself (such as Claude Code or Codex) could still read the folder directly.", "Gilt für verbundene KIs und den eingebauten Chat. Ein Programm, das selbst Dateien auf deinem Mac öffnen kann (etwa Claude Code oder Codex), könnte den Ordner trotzdem direkt lesen.", "S’applique aux IA connectées et au chat intégré. Un programme capable d’ouvrir lui-même des fichiers sur votre Mac (comme Claude Code ou Codex) pourrait tout de même lire le dossier directement.", "适用于已连接的 AI 和内置对话。能够自行打开 Mac 上文件的程序（如 Claude Code 或 Codex）仍可能直接读取该文件夹。";
    ai_pick: "Choose folders and pages the AI may also use:", "Wähle Ordner und Seiten, die die KI zusätzlich nutzen darf:", "Choisissez les dossiers et pages que l’IA peut aussi utiliser\u{a0}:", "选择 AI 还可以使用的文件夹和页面：";
    notes_folder: "Notes folder", "Notizordner", "Dossier de notes", "笔记文件夹";
    change: "Change …", "Ändern …", "Modifier…", "更改…";
    folder_note: "An existing Obsidian folder works too.", "Ein vorhandener Obsidian-Ordner funktioniert auch.", "Un dossier Obsidian existant convient aussi.", "现有的 Obsidian 文件夹同样适用。";
    folder_dialog: "Choose your notes folder", "Notizordner wählen", "Choisir le dossier de notes", "选择笔记文件夹";

    // ---------------------------------------------------------------- KI verbinden
    connect_intro: "Set up once, then your AI can search your notes and remember things.", "Einmal einrichten, dann kann deine KI deine Notizen durchsuchen und sich Dinge merken.", "À configurer une seule fois\u{a0}; votre IA peut ensuite chercher dans vos notes et retenir des informations.", "只需设置一次，之后你的 AI 就能搜索笔记并记住内容。";
    fits_title: "How it fits together", "So hängt es zusammen", "Comment tout s’articule", "工作原理";
    fits_body: "A model does the thinking (from Anthropic, OpenAI or your own computer). A program uses the model (Claude, Claude Code, Codex, Hermes or the chat here). Nobion Craft gives that program five small memory tools through a standard called MCP.", "Ein Modell übernimmt das Denken (von Anthropic, OpenAI oder deinem eigenen Rechner). Ein Programm nutzt das Modell (Claude, Claude Code, Codex, Hermes oder der Chat hier). Nobion Craft gibt diesem Programm über den Standard MCP fünf kleine Gedächtnis-Werkzeuge.", "Un modèle réfléchit (d’Anthropic, d’OpenAI ou de votre ordinateur). Un programme utilise ce modèle (Claude, Claude Code, Codex, Hermes ou le chat intégré). Nobion Craft fournit à ce programme cinq petits outils de mémoire grâce à une norme appelée MCP.", "模型负责思考（来自 Anthropic、OpenAI 或你自己的电脑）；程序负责调用模型（Claude、Claude Code、Codex、Hermes 或这里的对话）；Nobion Craft 通过 MCP 标准为该程序提供五个小巧的记忆工具。";
    free_note: "Nobion Craft itself costs nothing and uses no credits.", "Nobion Craft selbst kostet nichts und verbraucht keine Credits.", "Nobion Craft est gratuit et ne consomme aucun crédit.", "Nobion Craft 本身免费，不消耗任何额度。";
    claude_app: "Claude app", "Claude-App", "Application Claude", "Claude 应用";
    claude_app_cost: "Uses the usage limits of your Claude account. The connection costs nothing extra.", "Nutzt das Kontingent deines Claude-Kontos. Die Verbindung kostet nichts extra.", "Utilise les limites d’usage de votre compte Claude. La connexion ne coûte rien de plus.", "使用你的 Claude 账户额度。连接本身不另外收费。";
    claude_code_cost: "Needs a Claude Pro, Max, Team or Enterprise plan, or prepaid API credits. The free plan does not include Claude Code.", "Braucht Claude Pro, Max, Team oder Enterprise oder vorausbezahltes API-Guthaben. Der kostenlose Plan enthält Claude Code nicht.", "Nécessite un abonnement Claude Pro, Max, Team ou Enterprise, ou des crédits API prépayés. L’offre gratuite n’inclut pas Claude Code.", "需要 Claude Pro、Max、Team 或 Enterprise 订阅，或预付的 API 额度。免费版不包含 Claude Code。";
    codex_cost: "Included in ChatGPT plans within their usage limits, or billed per use with an API key.", "In ChatGPT-Abos im Rahmen ihres Kontingents enthalten oder mit API-Schlüssel nach Verbrauch abgerechnet.", "Inclus dans les abonnements ChatGPT, dans leurs limites d’usage, ou facturé à l’usage avec une clé API.", "包含在 ChatGPT 订阅的使用额度内，或使用 API 密钥按量计费。";
    hermes_cost: "Hermes is free. You pay only the model provider you choose; with a local model nothing at all.", "Hermes ist kostenlos. Du zahlst nur den Modellanbieter, den du wählst – mit einem lokalen Modell gar nichts.", "Hermes est gratuit. Vous ne payez que le fournisseur de modèle choisi\u{a0}; rien avec un modèle local.", "Hermes 免费。只需向所选的模型服务商付费；使用本地模型则完全免费。";
    connected: "Connected", "Verbunden", "Connecté", "已连接";
    not_connected: "Not connected", "Nicht verbunden", "Non connecté", "未连接";
    not_found: "Not found on this Mac", "Auf diesem Mac nicht gefunden", "Introuvable sur ce Mac", "未在此 Mac 上找到";
    connect: "Connect", "Verbinden", "Connecter", "连接";
    reconnect: "Update", "Erneuern", "Mettre à jour", "更新";
    disconnect: "Disconnect", "Trennen", "Déconnecter", "断开连接";
    connect_done: "Connected. Restart {} now.", "Verbunden. Starte jetzt {} neu.", "Connecté. Redémarrez maintenant {}.", "已连接。请现在重启 {}。";
    disconnect_done: "Disconnected", "Getrennt", "Déconnecté", "已断开连接";
    manual: "Set up by hand", "Von Hand einrichten", "Configurer à la main", "手动设置";
    copy: "Copy", "Kopieren", "Copier", "复制";
    backup_note: "Before changing a settings file, Nobion Craft saves a copy next to it (ending in “.backup”).", "Bevor Nobion Craft eine Einstellungsdatei ändert, speichert es daneben eine Kopie (Endung „.backup“).", "Avant de modifier un fichier de réglages, Nobion Craft en garde une copie à côté (terminée par «\u{a0}.backup\u{a0}»).", "修改任何设置文件前，Nobion Craft 会在旁边保存一份备份（以“.backup”结尾）。";
    local_ai: "Local AI with Ollama", "Lokale KI mit Ollama", "IA locale avec Ollama", "使用 Ollama 的本地 AI";
    local_ai_cost: "Free and private: the model runs on your Mac. Models whose name ends in “cloud” run on Ollama’s servers and may need a paid plan.", "Kostenlos und privat: Das Modell läuft auf deinem Mac. Modelle, deren Name auf „cloud“ endet, laufen auf Ollamas Servern und können ein Bezahl-Abo erfordern.", "Gratuit et privé\u{a0}: le modèle tourne sur votre Mac. Les modèles dont le nom finit par «\u{a0}cloud\u{a0}» tournent sur les serveurs d’Ollama et peuvent exiger un abonnement.", "免费且私密：模型在你的 Mac 上运行。名称以“cloud”结尾的模型在 Ollama 服务器上运行，可能需要付费订阅。";
    chat_here: "Chat here", "Hier chatten", "Discuter ici", "在此对话";
    launch_hint: "Or let Claude Code, Codex or Hermes use a local model: connect them above, then start them with one of these commands in the Terminal.", "Oder lass Claude Code, Codex oder Hermes ein lokales Modell nutzen: oben verbinden, dann im Terminal mit einem dieser Befehle starten.", "Ou faites utiliser un modèle local à Claude Code, Codex ou Hermes\u{a0}: connectez-les ci-dessus, puis lancez-les dans le Terminal avec l’une de ces commandes.", "也可以让 Claude Code、Codex 或 Hermes 使用本地模型：先在上方连接，再在“终端”中用下面任一命令启动。";
    other_apps: "Other apps with MCP (Cursor and more)", "Andere Programme mit MCP (Cursor und mehr)", "Autres applications compatibles MCP (Cursor, etc.)", "其他支持 MCP 的应用（如 Cursor）";
    other_apps_hint: "Paste this into the program’s MCP settings, then restart it.", "In die MCP-Einstellungen des Programms einfügen, dann neu starten.", "Collez ceci dans les réglages MCP du programme, puis redémarrez-le.", "将以下内容粘贴到该程序的 MCP 设置中，然后重启。";
    any_agent: "Any other agent", "Jeder andere Agent", "Tout autre agent", "其他任意助手";
    any_agent_hint: "Send this as a message. The agent sets itself up.", "Als Nachricht schicken. Der Agent richtet sich selbst ein.", "Envoyez ceci comme message. L’agent se configure tout seul.", "将此内容作为消息发送，助手会自行完成设置。";
    self_prompt: "Please connect to my memory. Set up an MCP server called “nobion-craft”, permanently and for all projects.\nCommand: {}\nArguments: mcp --vault \"{}\"\nThen read brain_index, and from now on save important things with brain_remember.", "Bitte verbinde dich mit meinem Gedächtnis. Richte dauerhaft und für alle Projekte einen MCP-Server namens „nobion-craft“ ein.\nBefehl: {}\nArgumente: mcp --vault \"{}\"\nLies danach brain_index und speichere ab jetzt Wichtiges mit brain_remember.", "Connecte-toi à ma mémoire, s’il te plaît. Configure un serveur MCP nommé «\u{a0}nobion-craft\u{a0}», de façon permanente et pour tous les projets.\nCommande\u{a0}: {}\nArguments\u{a0}: mcp --vault \"{}\"\nLis ensuite brain_index et, à partir de maintenant, enregistre les informations importantes avec brain_remember.", "请连接我的记忆库。请添加一个名为“nobion-craft”的 MCP 服务器，永久生效并适用于所有项目。\n命令：{}\n参数：mcp --vault \"{}\"\n然后读取 brain_index，今后用 brain_remember 保存重要信息。";
    err_unsafe: "{} was left unchanged because it cannot be edited safely.", "{} wurde nicht geändert, weil sich die Datei nicht sicher bearbeiten lässt.", "{} n’a pas été modifié, car ce fichier ne peut pas être modifié sans risque.", "无法安全地编辑 {}，因此未做任何更改。";
    err_missing: "{} was not found on this computer.", "{} wurde auf diesem Computer nicht gefunden.", "{} est introuvable sur cet ordinateur.", "在这台电脑上找不到 {}。";
    err_no_answer: "No answer.", "Keine Antwort.", "Aucune réponse.", "没有响应。";
    test_connection: "Test connection", "Verbindung testen", "Tester la connexion", "测试连接";
    test_ok: "Works: {} memory tools are ready.", "Funktioniert: {} Gedächtnis-Werkzeuge stehen bereit.", "Tout fonctionne\u{a0}: {} outils de mémoire sont prêts.", "连接正常：{} 个记忆工具已就绪。";
    move_note: "If you move the program or the notes folder, press “Update” again.", "Wenn du das Programm oder den Notizordner verschiebst, drück erneut auf „Erneuern“.", "Si vous déplacez le programme ou le dossier de notes, cliquez de nouveau sur «\u{a0}Mettre à jour\u{a0}».", "如果移动了程序或笔记文件夹，请再次点击“更新”。";
    brain_is_off: "The Second Brain is turned off, so connected AIs currently get no access.", "Das Second Brain ist ausgeschaltet, deshalb bekommen verbundene KIs gerade keinen Zugriff.", "Le Second Brain est désactivé\u{a0}: les IA connectées n’ont actuellement aucun accès.", "第二大脑已关闭，因此已连接的 AI 目前无法访问。";
    turn_on: "Turn on", "Einschalten", "Activer", "开启";

    // ---------------------------------------------------------------- Chat
    chat_title: "Ask your notes", "Frag deine Notizen", "Interrogez vos notes", "向你的笔记提问";
    chat_intro: "A local model answers and can look things up in your memory. Nothing leaves your Mac unless you pick a “cloud” model.", "Ein lokales Modell antwortet und kann in deinem Gedächtnis nachschlagen. Nichts verlässt deinen Mac, außer du wählst ein „cloud“-Modell.", "Un modèle local répond et peut consulter votre mémoire. Rien ne quitte votre Mac, sauf si vous choisissez un modèle «\u{a0}cloud\u{a0}».", "由本地模型回答，并可查阅你的记忆。除非选择“cloud”模型，否则数据不会离开你的 Mac。";
    model: "Model", "Modell", "Modèle", "模型";
    new_chat: "New chat", "Neuer Chat", "Nouvelle discussion", "新对话";
    send: "Send", "Senden", "Envoyer", "发送";
    stop: "Stop", "Stopp", "Arrêter", "停止";
    chat_hint: "Ask something, or: “Remember that …”", "Frag etwas, oder: „Merk dir, dass …“", "Posez une question, ou\u{a0}: «\u{a0}Retiens que…\u{a0}»", "提个问题，或说：“记住……”";
    thinking: "Thinking …", "Denkt nach …", "Réflexion…", "思考中…";
    ollama_off: "Ollama is not running. Open the Ollama app, then press “Try again”.", "Ollama läuft nicht. Öffne die Ollama-App und drück dann auf „Erneut versuchen“.", "Ollama n’est pas lancé. Ouvrez l’application Ollama, puis cliquez sur «\u{a0}Réessayer\u{a0}».", "Ollama 未运行。请打开 Ollama 应用，然后点击“重试”。";
    no_models: "Ollama has no model yet. Download one in the Ollama app, then press “Try again”.", "Ollama hat noch kein Modell. Lade eines in der Ollama-App und drück dann auf „Erneut versuchen“.", "Ollama n’a pas encore de modèle. Téléchargez-en un dans l’application Ollama, puis cliquez sur «\u{a0}Réessayer\u{a0}».", "Ollama 还没有任何模型。请在 Ollama 应用中下载一个，然后点击“重试”。";
    retry: "Try again", "Erneut versuchen", "Réessayer", "重试";
    no_tools: "This model cannot use tools, so it only sees the list of memories.", "Dieses Modell kann keine Werkzeuge nutzen, deshalb sieht es nur die Liste der Erinnerungen.", "Ce modèle ne sait pas utiliser d’outils\u{a0}: il ne voit que la liste des souvenirs.", "此模型不支持工具调用，因此只能看到记忆清单。";
    stopped: "Stopped.", "Gestoppt.", "Arrêté.", "已停止。";
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_text_is_complete() {
        for (key, row) in ROWS {
            let holes = row[0].matches("{}").count();
            for text in row {
                assert!(!text.trim().is_empty(), "{key} ist leer");
                assert_eq!(text.matches("{}").count(), holes, "{key}: Platzhalter fehlt in {text}");
            }
        }
    }

    #[test]
    fn dates_in_every_language() {
        let d = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
        let all: Vec<String> = Lang::ALL
            .iter()
            .map(|&l| {
                set(l);
                format!("{} | {}", date(d), long_date(d))
            })
            .collect();
        set(Lang::En);
        assert_eq!(
            all,
            [
                "Jan 1, 2026 | Thursday, January 1",
                "01.01.2026 | Donnerstag, 1. Januar",
                "01/01/2026 | Jeudi 1er janvier",
                "2026年1月1日 | 1月1日 星期四",
            ]
        );
    }
}
