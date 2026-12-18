use crate::icons::{self, Icon};
use crate::theme::{self, Palette};
use egui::{
    Align2, Color32, CornerRadius, CursorIcon, FontId, Painter, Pos2, Rect, Response, Sense, Shape,
    Stroke, StrokeKind, Ui, Vec2,
};

pub fn measure_text(painter: &Painter, text: &str, font: FontId) -> Vec2 {
    let galley = painter.layout_no_wrap(text.to_owned(), font, Color32::WHITE);
    galley.size()
}

pub fn fit_text(painter: &Painter, text: &str, font: FontId, max_width: f32) -> String {
    if max_width <= 8.0 {
        return String::new();
    }
    if painter
        .layout_no_wrap(text.to_owned(), font.clone(), Color32::WHITE)
        .size()
        .x
        <= max_width
    {
        return text.to_string();
    }
    let mut out = String::new();
    for ch in text.chars() {
        let candidate = format!("{out}{ch}…");
        if painter
            .layout_no_wrap(candidate, font.clone(), Color32::WHITE)
            .size()
            .x
            > max_width
        {
            break;
        }
        out.push(ch);
    }
    if out.is_empty() {
        "…".into()
    } else {
        format!("{out}…")
    }
}

pub fn icon_button(ui: &mut Ui, pal: &Palette, icon: Icon, size: f32, active: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let hovered = resp.hovered();
    if hovered || active {
        let fill = if active { pal.selected } else { pal.hover };
        ui.painter().rect_filled(rect, CornerRadius::same((size * 0.28) as u8), fill);
    }
    let color = if hovered || active { pal.fg } else { pal.muted_fg };
    let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(size * 0.56));
    icons::paint(ui.painter(), icon_rect, icon, color, 1.55);
    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp
}

pub fn icon_text_button(
    ui: &mut Ui,
    pal: &Palette,
    icon: Icon,
    label: &str,
    width: f32,
    height: f32,
    active: bool,
    disabled: bool,
) -> Response {
    let sense = if disabled { Sense::hover() } else { Sense::click() };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), sense);
    let hovered = resp.hovered() && !disabled;
    if active || hovered {
        let fill = if active { pal.selected } else { pal.hover };
        ui.painter().rect_filled(rect, CornerRadius::same(9), fill);
    }
    let fg = if disabled {
        pal.muted_fg.gamma_multiply(0.55)
    } else if active || hovered {
        pal.fg
    } else {
        pal.sidebar_fg
    };
    let icon_rect = Rect::from_min_size(
        Pos2::new(rect.left() + 10.0, rect.center().y - 8.5),
        Vec2::splat(17.0),
    );
    icons::paint(ui.painter(), icon_rect, icon, fg, 1.55);
    let text_rect = Rect::from_min_max(
        Pos2::new(rect.left() + 34.0, rect.top()),
        Pos2::new(rect.right() - 8.0, rect.bottom()),
    );
    let font = theme::font(14.0);
    let text = fit_text(ui.painter(), label, font.clone(), text_rect.width());
    ui.painter().text(
        Pos2::new(text_rect.left(), rect.center().y),
        Align2::LEFT_CENTER,
        text,
        font,
        fg,
    );
    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp
}

pub fn pill_button(
    ui: &mut Ui,
    pal: &Palette,
    label: &str,
    active: bool,
    height: f32,
) -> Response {
    let font = theme::font(13.0);
    let text_w = measure_text(ui.painter(), label, font.clone()).x;
    let w = text_w + 22.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, height), Sense::click());
    let hovered = resp.hovered();
    let (fill, fg, stroke_col) = if active {
        (pal.primary, pal.primary_fg, pal.primary)
    } else if hovered {
        (pal.hover, pal.fg, pal.border)
    } else {
        (pal.card, pal.muted_fg, pal.border)
    };
    ui.painter().rect_filled(rect, CornerRadius::same((height * 0.5) as u8), fill);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same((height * 0.5) as u8),
        Stroke::new(1.0_f32, stroke_col),
        StrokeKind::Inside,
    );
    ui.painter()
        .text(rect.center(), Align2::CENTER_CENTER, label, font, fg);
    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp
}

pub fn solid_button(
    ui: &mut Ui,
    pal: &Palette,
    label: &str,
    width: f32,
    height: f32,
    enabled: bool,
) -> Response {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), sense);
    let hovered = resp.hovered() && enabled;
    let fill = if !enabled {
        pal.muted
    } else if hovered {
        pal.primary.gamma_multiply(0.85)
    } else {
        pal.primary
    };
    let fg = if !enabled {
        pal.muted_fg
    } else {
        pal.primary_fg
    };
    ui.painter().rect_filled(rect, CornerRadius::same(10), fill);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        theme::font(14.0),
        fg,
    );
    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp
}

pub fn subtle_button(
    ui: &mut Ui,
    pal: &Palette,
    label: &str,
    width: f32,
    height: f32,
    enabled: bool,
) -> Response {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), sense);
    let hovered = resp.hovered() && enabled;
    let fill = if hovered { pal.hover } else { pal.card };
    let fg = if enabled { pal.fg } else { pal.muted_fg };
    ui.painter().rect_filled(rect, CornerRadius::same(10), fill);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(10),
        Stroke::new(1.0_f32, pal.border),
        StrokeKind::Inside,
    );
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        theme::font(13.5),
        fg,
    );
    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp
}

pub fn text_field(
    ui: &mut Ui,
    pal: &Palette,
    value: &mut String,
    hint: &str,
    width: f32,
    height: f32,
    password: bool,
    multiline: bool,
    id_salt: &str,
) -> Response {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(9), pal.input_bg);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(9),
        Stroke::new(1.0_f32, pal.border),
        StrokeKind::Inside,
    );
    let inner = rect.shrink2(Vec2::new(10.0, if multiline { 8.0 } else { 6.0 }));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(egui::Align::LEFT)));
    let mut te = if multiline {
        egui::TextEdit::multiline(value)
    } else {
        egui::TextEdit::singleline(value)
    }
    .id(ui.make_persistent_id(id_salt))
    .frame(false)
    .font(theme::font(14.0))
    .text_color(pal.fg)
    .hint_text(egui::RichText::new(hint).color(pal.placeholder))
    .desired_width(inner.width())
    .margin(egui::Margin::same(0));
    if password {
        te = te.password(true);
    }
    if multiline {
        te = te.desired_rows(((height - 16.0) / 20.0).max(1.0) as usize);
    }
    let resp = child.add(te);
    // Match focus ring.
    if resp.has_focus() {
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(9),
            Stroke::new(1.2_f32, pal.fg.gamma_multiply(if pal.dark { 0.9 } else { 0.6 })),
            StrokeKind::Inside,
        );
    }
    resp
}

pub fn draw_spinner(painter: &Painter, center: Pos2, radius: f32, color: Color32, time: f64) {
    let turns = 9;
    for i in 0..turns {
        let angle = time * 2.4 + i as f64 * 0.5;
        let alpha = ((i as f32 + 1.0) / turns as f32) * 0.9;
        let a = angle.sin() as f32;
        let b = angle.cos() as f32;
        let p1 = center + Vec2::new(radius * a, radius * b);
        let p2 = center + Vec2::new(radius * 0.72 * a, radius * 0.72 * b);
        painter.line_segment([p1, p2], Stroke::new(1.8_f32, color.gamma_multiply(alpha)));
    }
}

pub fn shadow_rect(painter: &Painter, rect: Rect, radius: u8, fill: Color32, border: Color32, shadow: Color32) {
    // A very cheap, soft two-layer shadow.
    let s1 = rect.translate(Vec2::new(0.0, 2.0)).expand(2.0);
    painter.rect_filled(s1, CornerRadius::same(radius), Color32::from_rgba_unmultiplied(0, 0, 0, shadow.a() / 3));
    let s2 = rect.translate(Vec2::new(0.0, 1.0)).expand(1.0);
    painter.rect_filled(s2, CornerRadius::same(radius), Color32::from_rgba_unmultiplied(0, 0, 0, shadow.a() / 2));
    painter.rect_filled(rect, CornerRadius::same(radius), fill);
    painter.rect_stroke(rect, CornerRadius::same(radius), Stroke::new(1.0_f32, border), StrokeKind::Inside);
}

pub fn divider(ui: &mut Ui, pal: &Palette) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::ZERO, pal.border);
}

pub fn paint_status_dot(painter: &Painter, center: Pos2, color: Color32) {
    painter.circle_filled(center, 3.6, color);
}

pub fn draw_ring(painter: &Painter, center: Pos2, radius: f32, fraction: f32, track: Color32, fill: Color32) {
    painter.circle_stroke(center, radius, Stroke::new(2.5_f32, track));
    let n = 40;
    let start = -std::f32::consts::FRAC_PI_2;
    let end = start + fraction.clamp(0.0, 1.0) * std::f32::consts::TAU;
    let mut pts = Vec::new();
    for i in 0..=n {
        let t = i as f32 / n as f32;
        let a = start + (end - start) * t;
        pts.push(center + Vec2::new(a.cos(), a.sin()) * radius);
    }
    if pts.len() > 1 {
        painter.add(Shape::line(pts, Stroke::new(2.5_f32, fill)));
    }
}
