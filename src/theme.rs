//! Farben, Schriften und Grundstil im Look von Notion.

use crate::settings::PageFont;
use egui::epaint::text::{FontData, FontDefinitions, VariationCoords};
use egui::{Color32, CornerRadius, FontFamily, FontId, Stroke};
use std::cell::Cell;
use std::sync::Arc;

#[derive(Clone, Copy)]
pub struct Colors {
    pub dark: bool,
    pub bg: Color32,
    pub sidebar: Color32,
    pub card: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub faint: Color32,
    pub border: Color32,
    pub hover: Color32,
    pub active: Color32,
    pub accent: Color32,
    pub code_bg: Color32,
    pub code_text: Color32,
    pub highlight: Color32,
    pub callout: Color32,
}

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

fn alpha(r: u8, g: u8, b: u8, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

pub fn colors(dark: bool) -> Colors {
    if dark {
        Colors {
            dark,
            bg: rgb(25, 25, 25),
            sidebar: rgb(32, 32, 32),
            card: rgb(37, 37, 37),
            text: rgb(214, 214, 212),
            muted: rgb(155, 155, 152),
            faint: rgb(114, 114, 111),
            border: rgb(52, 52, 52),
            hover: alpha(255, 255, 255, 13),
            active: alpha(255, 255, 255, 22),
            accent: rgb(82, 156, 232),
            code_bg: rgb(40, 40, 40),
            code_text: rgb(255, 115, 105),
            highlight: rgb(86, 72, 32),
            callout: rgb(37, 37, 37),
        }
    } else {
        Colors {
            dark,
            bg: rgb(255, 255, 255),
            sidebar: rgb(247, 247, 245),
            card: rgb(255, 255, 255),
            text: rgb(55, 53, 47),
            muted: rgb(115, 114, 110),
            faint: rgb(160, 159, 155),
            border: rgb(233, 233, 231),
            hover: alpha(55, 53, 47, 14),
            active: alpha(55, 53, 47, 22),
            accent: rgb(35, 131, 226),
            code_bg: rgb(247, 246, 243),
            code_text: rgb(212, 76, 71),
            highlight: rgb(251, 243, 219),
            callout: rgb(241, 241, 239),
        }
    }
}

/// Pastellfarben wie die Notion-Etiketten: (Hintergrund, Schrift).
pub fn tag_colors(c: &Colors, index: usize) -> (Color32, Color32) {
    const LIGHT: [(Color32, Color32); 7] = [
        (rgb(227, 226, 224), rgb(50, 48, 44)),
        (rgb(211, 229, 239), rgb(24, 51, 71)),
        (rgb(253, 236, 200), rgb(64, 44, 27)),
        (rgb(219, 237, 219), rgb(28, 56, 41)),
        (rgb(232, 222, 238), rgb(65, 36, 84)),
        (rgb(255, 226, 221), rgb(93, 23, 21)),
        (rgb(245, 224, 233), rgb(76, 35, 55)),
    ];
    const DARK: [(Color32, Color32); 7] = [
        (rgb(70, 70, 68), rgb(225, 225, 223)),
        (rgb(40, 69, 108), rgb(215, 230, 250)),
        (rgb(133, 76, 29), rgb(253, 236, 200)),
        (rgb(43, 89, 63), rgb(219, 237, 219)),
        (rgb(73, 47, 100), rgb(232, 222, 238)),
        (rgb(110, 54, 48), rgb(255, 226, 221)),
        (rgb(105, 49, 76), rgb(245, 224, 233)),
    ];
    if c.dark { DARK[index % 7] } else { LIGHT[index % 7] }
}

pub fn color_of(text: &str) -> usize {
    text.to_lowercase()
        .bytes()
        .fold(3usize, |a, b| a.wrapping_mul(31).wrapping_add(b as usize))
        % 7
}

pub fn regular(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

pub fn mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

thread_local!(static PAGE_FONT: Cell<PageFont> = const { Cell::new(PageFont::Sans) });

pub fn page_font() -> PageFont {
    PAGE_FONT.get()
}

pub fn set_page_font(font: PageFont) {
    PAGE_FONT.set(font);
}

/// Schrift für den Inhalt der Seiten (einstellbar).
pub fn page(size: f32, strong: bool) -> FontId {
    match PAGE_FONT.get() {
        PageFont::Sans if strong => bold(size),
        PageFont::Sans => regular(size),
        PageFont::Serif => FontId::new(
            size,
            FontFamily::Name(if strong { "serif-bold" } else { "serif" }.into()),
        ),
        PageFont::Mono => mono(size * 0.94),
    }
}

fn read(path: &str) -> Option<Vec<u8>> {
    std::fs::read(path).ok()
}

/// Eine Schrift mit veränderlicher Stärke unter zwei Namen (normal und fett) anmelden.
fn variable(fonts: &mut FontDefinitions, name: &str, bytes: &[u8], opsz: f32) -> (String, String) {
    let names = (name.to_string(), format!("{name}-bold"));
    for (key, weight) in [(&names.0, 400.0), (&names.1, 650.0)] {
        let mut data = FontData::from_owned(bytes.to_vec());
        data.tweak.coords = VariationCoords::new([(b"wght", weight), (b"opsz", opsz)]);
        fonts.font_data.insert(key.clone(), Arc::new(data));
    }
    names
}

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let mut regular = fonts.families[&FontFamily::Proportional].clone();
    let mut strong = regular.clone();
    let mut serif = regular.clone();
    let mut serif_bold = regular.clone();
    let mut monospace = fonts.families[&FontFamily::Monospace].clone();

    // Die Systemschriften von macOS; anderswo bleiben die mitgelieferten Schriften.
    if let Some(bytes) = read("/System/Library/Fonts/SFNS.ttf") {
        let (a, b) = variable(&mut fonts, "sf", &bytes, 17.0);
        regular.insert(0, a);
        strong.insert(0, b);
    }
    if let Some(bytes) = read("/System/Library/Fonts/NewYork.ttf") {
        let (a, b) = variable(&mut fonts, "newyork", &bytes, 17.0);
        serif.insert(0, a);
        serif_bold.insert(0, b);
    }
    if let Some(bytes) = read("/System/Library/Fonts/SFNSMono.ttf") {
        fonts
            .font_data
            .insert("sf-mono".into(), Arc::new(FontData::from_owned(bytes)));
        monospace.insert(0, "sf-mono".into());
    }
    // Chinesische Schriftzeichen: als Ersatzschrift hinter allen anderen.
    let cjk = [
        ("cjk", "/System/Library/Fonts/Hiragino Sans GB.ttc", 0),
        ("cjk-bold", "/System/Library/Fonts/Hiragino Sans GB.ttc", 2),
    ];
    for (name, path, index) in cjk {
        if let Some(bytes) = read(path) {
            let mut data = FontData::from_owned(bytes);
            data.index = index;
            fonts.font_data.insert(name.into(), Arc::new(data));
        }
    }
    if fonts.font_data.contains_key("cjk") {
        for family in [&mut regular, &mut serif, &mut monospace] {
            family.push("cjk".into());
        }
        for family in [&mut strong, &mut serif_bold] {
            family.push("cjk-bold".into());
        }
    }
    fonts.families.insert(FontFamily::Proportional, regular);
    fonts.families.insert(FontFamily::Monospace, monospace);
    fonts.families.insert(FontFamily::Name("bold".into()), strong);
    fonts.families.insert(FontFamily::Name("serif".into()), serif);
    fonts.families.insert(FontFamily::Name("serif-bold".into()), serif_bold);
    ctx.set_fonts(fonts);
}

pub fn apply(ctx: &egui::Context, c: &Colors) {
    ctx.all_styles_mut(|style| {
        let mut v = if c.dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        v.panel_fill = c.bg;
        v.window_fill = c.card;
        v.window_stroke = Stroke::new(1.0, c.border);
        v.window_corner_radius = CornerRadius::same(10);
        v.menu_corner_radius = CornerRadius::same(8);
        v.extreme_bg_color = c.bg;
        v.selection.bg_fill = alpha(35, 131, 226, 60);
        v.selection.stroke = Stroke::new(1.0, c.accent);
        v.hyperlink_color = c.accent;
        v.text_cursor.stroke = Stroke::new(1.5, c.text);
        for w in [
            &mut v.widgets.noninteractive,
            &mut v.widgets.inactive,
            &mut v.widgets.hovered,
            &mut v.widgets.active,
            &mut v.widgets.open,
        ] {
            w.fg_stroke = Stroke::new(1.0, c.text);
            w.corner_radius = CornerRadius::same(6);
            w.expansion = 0.0;
        }
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, c.border);
        v.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
        v.widgets.inactive.bg_fill = c.code_bg;
        v.widgets.inactive.bg_stroke = Stroke::new(1.0, c.border);
        v.widgets.hovered.weak_bg_fill = c.hover;
        v.widgets.hovered.bg_stroke = Stroke::new(1.0, c.border);
        v.widgets.active.weak_bg_fill = c.active;
        v.widgets.open.weak_bg_fill = c.active;
        v.weak_text_color = Some(c.faint);
        style.visuals = v;
        style.spacing.button_padding = egui::vec2(10.0, 5.0);
        style.spacing.item_spacing = egui::vec2(8.0, 4.0);
        style.spacing.menu_margin = egui::Margin::same(6);
        style.spacing.scroll = egui::style::ScrollStyle::floating();
        style.interaction.selectable_labels = false;
        style.text_styles.insert(egui::TextStyle::Body, regular(14.0));
        style.text_styles.insert(egui::TextStyle::Button, regular(14.0));
        style.text_styles.insert(egui::TextStyle::Small, regular(12.0));
        style.text_styles.insert(egui::TextStyle::Heading, bold(20.0));
        style.text_styles.insert(egui::TextStyle::Monospace, mono(13.0));
    });
}
