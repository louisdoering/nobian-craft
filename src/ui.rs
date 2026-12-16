//! Kleine Bausteine, die überall gebraucht werden: Symbole, Zeilen, Knöpfe.

use crate::theme::{self, Colors};
use egui::{
    Align2, Color32, CornerRadius, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2,
};

#[derive(Clone, Copy, PartialEq)]
pub enum Icon {
    Search,
    Home,
    Graph,
    Table,
    Canvas,
    Calendar,
    Brain,
    Plug,
    Plus,
    ChevronRight,
    ChevronDown,
    Page,
    Star,
    Dots,
    Handle,
    Back,
    Code,
    Gear,
    Panel,
    Compose,
}

pub fn icon(p: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let s = rect.width().min(rect.height()) / 16.0;
    let o = rect.center() - vec2(8.0, 8.0) * s;
    let at = |x: f32, y: f32| pos2(o.x + x * s, o.y + y * s);
    let st = Stroke::new(1.35 * s.max(0.8), color);
    let line = |a: Pos2, b: Pos2| {
        p.line_segment([a, b], st);
    };
    let path = |pts: &[(f32, f32)], closed: bool| {
        let v: Vec<Pos2> = pts.iter().map(|&(x, y)| at(x, y)).collect();
        if closed {
            p.add(Shape::closed_line(v, st));
        } else {
            p.add(Shape::line(v, st));
        }
    };
    let boxed = |x0: f32, y0: f32, x1: f32, y1: f32, r: u8| {
        p.rect_stroke(
            Rect::from_min_max(at(x0, y0), at(x1, y1)),
            CornerRadius::same(r),
            st,
            StrokeKind::Middle,
        );
    };
    let ring = |x: f32, y: f32, r: f32| {
        p.circle_stroke(at(x, y), r * s, st);
    };
    let dot = |x: f32, y: f32, r: f32| {
        p.circle_filled(at(x, y), r * s, color);
    };
    match icon {
        Icon::Search => {
            ring(7.0, 7.0, 4.3);
            line(at(10.2, 10.2), at(13.8, 13.8));
        }
        Icon::Home => path(&[(2.5, 7.0), (8.0, 2.3), (13.5, 7.0), (13.5, 13.5), (2.5, 13.5)], true),
        Icon::Graph => {
            line(at(4.0, 11.5), at(7.5, 4.5));
            line(at(7.5, 4.5), at(12.5, 10.0));
            line(at(4.0, 11.5), at(12.5, 10.0));
            dot(4.0, 11.5, 2.0);
            dot(7.5, 4.5, 2.0);
            dot(12.5, 10.0, 2.0);
        }
        Icon::Table => {
            boxed(2.0, 3.0, 14.0, 13.0, 2);
            line(at(2.0, 6.5), at(14.0, 6.5));
            line(at(6.5, 6.5), at(6.5, 13.0));
        }
        Icon::Canvas => {
            boxed(2.0, 2.5, 8.0, 7.0, 1);
            boxed(8.5, 9.5, 14.0, 13.5, 1);
            path(&[(8.0, 4.7), (11.2, 4.7), (11.2, 9.5)], false);
        }
        Icon::Calendar => {
            boxed(2.5, 3.0, 13.5, 13.5, 2);
            line(at(2.5, 6.5), at(13.5, 6.5));
            line(at(5.5, 1.8), at(5.5, 4.0));
            line(at(10.5, 1.8), at(10.5, 4.0));
        }
        Icon::Brain => {
            ring(5.6, 5.8, 3.2);
            ring(10.4, 5.8, 3.2);
            ring(5.9, 10.4, 3.0);
            ring(10.1, 10.4, 3.0);
        }
        Icon::Plug => {
            path(
                &[
                    (4.0, 5.5),
                    (12.0, 5.5),
                    (12.0, 8.0),
                    (10.0, 11.0),
                    (6.0, 11.0),
                    (4.0, 8.0),
                ],
                true,
            );
            line(at(6.0, 2.0), at(6.0, 5.5));
            line(at(10.0, 2.0), at(10.0, 5.5));
            line(at(8.0, 11.0), at(8.0, 14.5));
        }
        Icon::Plus => {
            line(at(8.0, 3.0), at(8.0, 13.0));
            line(at(3.0, 8.0), at(13.0, 8.0));
        }
        Icon::ChevronRight => path(&[(6.0, 4.0), (10.5, 8.0), (6.0, 12.0)], false),
        Icon::ChevronDown => path(&[(4.0, 6.0), (8.0, 10.5), (12.0, 6.0)], false),
        Icon::Page => {
            path(&[(3.5, 1.8), (9.5, 1.8), (12.5, 4.8), (12.5, 14.2), (3.5, 14.2)], true);
            line(at(5.8, 7.5), at(10.2, 7.5));
            line(at(5.8, 10.5), at(10.2, 10.5));
        }
        Icon::Star => path(
            &[
                (8.0, 1.8),
                (9.8, 5.9),
                (14.2, 6.3),
                (10.9, 9.2),
                (11.9, 13.6),
                (8.0, 11.3),
                (4.1, 13.6),
                (5.1, 9.2),
                (1.8, 6.3),
                (6.2, 5.9),
            ],
            true,
        ),
        Icon::Dots => {
            for x in [3.5, 8.0, 12.5] {
                dot(x, 8.0, 1.3);
            }
        }
        Icon::Handle => {
            for x in [5.8, 10.2] {
                for y in [3.8, 8.0, 12.2] {
                    dot(x, y, 1.2);
                }
            }
        }
        Icon::Back => {
            path(&[(7.5, 3.5), (3.0, 8.0), (7.5, 12.5)], false);
            line(at(3.0, 8.0), at(13.0, 8.0));
        }
        Icon::Gear => {
            ring(8.0, 8.0, 2.2);
            ring(8.0, 8.0, 4.8);
            for k in 0..8 {
                let a = k as f32 * std::f32::consts::TAU / 8.0;
                line(
                    at(8.0 + a.cos() * 4.8, 8.0 + a.sin() * 4.8),
                    at(8.0 + a.cos() * 6.8, 8.0 + a.sin() * 6.8),
                );
            }
        }
        Icon::Panel => {
            boxed(2.0, 3.0, 14.0, 13.0, 2);
            line(at(10.0, 3.0), at(10.0, 13.0));
        }
        Icon::Compose => {
            path(&[(8.0, 3.0), (3.0, 3.0), (3.0, 13.0), (13.0, 13.0), (13.0, 8.0)], false);
            path(&[(6.5, 9.5), (7.0, 7.5), (12.5, 2.0), (14.0, 3.5), (8.5, 9.0)], true);
        }
        Icon::Code => {
            path(&[(5.5, 4.0), (1.8, 8.0), (5.5, 12.0)], false);
            path(&[(10.5, 4.0), (14.2, 8.0), (10.5, 12.0)], false);
        }
    }
}

/// Quadratischer Symbol-Knopf.
pub fn icon_button(ui: &mut Ui, c: &Colors, which: Icon, tip: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
    if response.hovered() {
        ui.painter().rect_filled(rect, 5, c.hover);
    }
    icon(ui.painter(), rect.shrink(5.5), which, c.muted);
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    if tip.is_empty() {
        response
    } else {
        response.on_hover_text(tip)
    }
}

/// Text in eine Zeile kürzen, mit "…".
pub fn elided(
    p: &Painter,
    pos: Pos2,
    align: Align2,
    text: &str,
    font: egui::FontId,
    color: Color32,
    width: f32,
) -> Rect {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width.max(10.0));
    let galley = p.layout_job(job);
    let rect = align.anchor_size(pos, galley.size());
    p.galley(rect.min, galley, color);
    rect
}

/// Zeile in der Seitenleiste.
pub fn row(
    ui: &mut Ui,
    c: &Colors,
    which: Option<Icon>,
    emoji: Option<&str>,
    label: &str,
    selected: bool,
    indent: f32,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
    if selected {
        ui.painter().rect_filled(rect, 6, c.active);
    } else if response.hovered() {
        ui.painter().rect_filled(rect, 6, c.hover);
    }
    let mut x = rect.left() + 8.0 + indent;
    let color = if selected { c.text } else { c.muted };
    let slot = Rect::from_center_size(pos2(x + 9.0, rect.center().y), vec2(16.0, 16.0));
    if let Some(e) = emoji {
        ui.painter()
            .text(slot.center(), Align2::CENTER_CENTER, e, theme::regular(14.0), color);
        x += 26.0;
    } else if let Some(i) = which {
        icon(ui.painter(), slot, i, color);
        x += 26.0;
    }
    elided(
        ui.painter(),
        pos2(x, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        if selected {
            theme::bold(14.0)
        } else {
            theme::regular(14.0)
        },
        color,
        rect.right() - x - 6.0,
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Farbiges Etikett.
pub fn tag(ui: &mut Ui, c: &Colors, text: &str) -> Response {
    let (bg, fg) = theme::tag_colors(c, theme::color_of(text));
    let galley = ui.painter().layout_no_wrap(text.to_string(), theme::regular(13.0), fg);
    let (rect, response) = ui.allocate_exact_size(galley.size() + vec2(14.0, 5.0), Sense::click());
    ui.painter().rect_filled(rect, 4, bg);
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, fg);
    response
}

/// Gefüllter Knopf in der Akzentfarbe.
pub fn primary_button(ui: &mut Ui, c: &Colors, text: &str) -> Response {
    ui.add(
        egui::Button::new(egui::RichText::new(text).font(theme::bold(14.0)).color(Color32::WHITE))
            .fill(c.accent)
            .stroke(Stroke::NONE)
            .corner_radius(6),
    )
}

pub fn outline_button(ui: &mut Ui, c: &Colors, text: &str) -> Response {
    ui.add(
        egui::Button::new(text)
            .stroke(Stroke::new(1.0, c.border))
            .corner_radius(6),
    )
}

/// Klickbare Karte mit fester Größe.
pub fn card(ui: &mut Ui, c: &Colors, size: egui::Vec2) -> (Rect, Response) {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let fill = if response.hovered() {
        if c.dark {
            Color32::from_rgb(44, 44, 44)
        } else {
            Color32::from_rgb(249, 249, 248)
        }
    } else {
        c.card
    };
    ui.painter()
        .rect(rect, 10, fill, Stroke::new(1.0, c.border), StrokeKind::Inside);
    (rect, response.on_hover_cursor(egui::CursorIcon::PointingHand))
}

/// Zentrierte Inhaltsspalte wie in Notion.
pub fn column<R>(ui: &mut Ui, max_width: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let available = ui.available_width();
    let width = max_width.min(available - 96.0).max(240.0);
    let margin = ((available - width) / 2.0).max(16.0);
    ui.horizontal(|ui| {
        ui.add_space(margin - ui.spacing().item_spacing.x);
        ui.vertical(|ui| {
            ui.set_width(width);
            add(ui)
        })
        .inner
    })
    .inner
}

/// Mehrere Möglichkeiten nebeneinander, eine ist gewählt (wie in Notion-Einstellungen).
/// Liefert die angeklickte.
pub fn segmented(ui: &mut Ui, c: &Colors, id: &str, labels: &[&str], selected: usize, width: f32) -> Option<usize> {
    let (rect, _) = ui.allocate_exact_size(vec2(width, 30.0), Sense::hover());
    ui.painter().rect_filled(rect, 8, c.hover);
    let each = (rect.width() - 4.0) / labels.len() as f32;
    let mut clicked = None;
    for (i, label) in labels.iter().enumerate() {
        let part = Rect::from_min_size(
            rect.min + vec2(2.0 + each * i as f32, 2.0),
            vec2(each, rect.height() - 4.0),
        );
        let response = ui
            .interact(part, egui::Id::unique(("segment", id, i)), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if i == selected {
            ui.painter()
                .rect(part, 6, c.card, Stroke::new(1.0, c.border), StrokeKind::Inside);
        } else if response.hovered() {
            ui.painter().rect_filled(part, 6, c.hover);
        }
        elided(
            ui.painter(),
            part.center(),
            Align2::CENTER_CENTER,
            label,
            if i == selected {
                theme::bold(13.0)
            } else {
                theme::regular(13.0)
            },
            if i == selected { c.text } else { c.muted },
            part.width() - 6.0,
        );
        if response.clicked() {
            clicked = Some(i);
        }
    }
    clicked
}

/// An/Aus-Schalter.
pub fn switch(ui: &mut Ui, c: &Colors, on: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(34.0, 20.0), Sense::click());
    let track = if on { c.accent } else { c.active };
    ui.painter().rect_filled(rect, 10, track);
    let x = if on { rect.right() - 10.0 } else { rect.left() + 10.0 };
    ui.painter()
        .circle_filled(pos2(x, rect.center().y), 7.5, Color32::WHITE);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}
