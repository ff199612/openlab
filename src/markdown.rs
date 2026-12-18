use crate::icons::{self, Icon};
use crate::theme::{self, Palette};
use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{Color32, CornerRadius, Frame, Margin, RichText, Sense, Stroke, Ui, Vec2};

fn inline_job(
    text: &str,
    size: f32,
    color: Color32,
    pal: &Palette,
    max_width: f32,
) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap = TextWrapping {
        max_width,
        ..Default::default()
    };
    let mut bold = false;
    let mut code = false;
    let mut italic = false;
    let mut idx = 0usize;
    let bytes = text.as_bytes();
    let mut buf = String::new();

    fn flush(
        buf: &mut String,
        job: &mut LayoutJob,
        size: f32,
        color: Color32,
        pal: &Palette,
        bold: bool,
        code: bool,
        italic: bool,
    ) {
        if buf.is_empty() {
            return;
        }
        let mut fmt = TextFormat {
            font_id: if code {
                theme::mono_font(size - 0.5)
            } else if bold {
                theme::bold_font(size)
            } else {
                theme::font(size)
            },
            color,
            background: if code {
                pal.code_bg
            } else {
                Color32::TRANSPARENT
            },
            italics: italic && !bold && !code,
            ..Default::default()
        };
        if code {
            fmt.color = if pal.dark {
                Color32::from_rgb(0xD4, 0xD4, 0xD4)
            } else {
                Color32::from_rgb(0x40, 0x40, 0x40)
            };
        }
        job.append(buf, 0.0, fmt);
        buf.clear();
    }

    while idx < bytes.len() {
        let rest = &text[idx..];
        if rest.starts_with("**") {
            flush(&mut buf, &mut job, size, color, pal, bold, code, italic);
            bold = !bold;
            idx += 2;
            continue;
        }
        if rest.starts_with("`") {
            flush(&mut buf, &mut job, size, color, pal, bold, code, italic);
            code = !code;
            idx += 1;
            continue;
        }
        if rest.starts_with("~~") {
            flush(&mut buf, &mut job, size, color, pal, bold, code, italic);
            italic = !italic;
            idx += 2;
            continue;
        }
        if rest.starts_with('[') {
            if let Some(close) = rest.find(']') {
                if rest[close + 1..].starts_with('(') {
                    if let Some(end_rel) = rest[close + 2..].find(')') {
                        let label = &rest[1..close];
                        let url = &rest[close + 2..close + 2 + end_rel];
                        flush(&mut buf, &mut job, size, color, pal, bold, code, italic);
                        let fmt = TextFormat {
                            font_id: theme::font(size),
                            color: pal.link,
                            underline: Stroke::new(1.0_f32, pal.link),
                            ..Default::default()
                        };
                        job.append(label, 0.0, fmt);
                        let _ = url;
                        idx += close + 2 + end_rel + 1;
                        continue;
                    }
                }
            }
        }
        let ch = rest.chars().next().unwrap();
        buf.push(ch);
        idx += ch.len_utf8();
    }
    flush(&mut buf, &mut job, size, color, pal, bold, code, italic);
    job
}

fn copy_chip(ui: &mut Ui, pal: &Palette, text: &str, label: &str) {
    let font = theme::font(12.0);
    let w = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), pal.muted_fg)
        .size()
        .x
        + 26.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 24.0), Sense::click());
    let hovered = resp.hovered();
    if hovered {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(6), pal.hover);
    }
    let icon_rect = egui::Rect::from_center_size(
        egui::pos2(rect.left() + 12.0, rect.center().y),
        Vec2::splat(12.0),
    );
    icons::paint(
        ui.painter(),
        icon_rect,
        Icon::Copy,
        if hovered { pal.fg } else { pal.muted_fg },
        1.3,
    );
    ui.painter().text(
        egui::pos2(rect.left() + 21.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        font,
        if hovered { pal.fg } else { pal.muted_fg },
    );
    if resp.clicked() {
        ui.ctx().copy_text(text.to_string());
    }
}

fn code_block(ui: &mut Ui, pal: &Palette, lang: &str, code: &str) {
    let width = ui.available_width();
    Frame::new()
        .fill(pal.code_bg)
        .stroke(Stroke::new(1.0_f32, pal.border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width((width - 26.0).max(80.0));
            ui.horizontal(|ui| {
                let label = if lang.trim().is_empty() {
                    "code"
                } else {
                    lang.trim()
                };
                ui.label(
                    RichText::new(label)
                        .font(theme::mono_font(11.5))
                        .color(pal.muted_fg),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    copy_chip(ui, pal, code, "复制代码");
                });
            });
            ui.add_space(2.0);
            ui.add(
                egui::Label::new(
                    RichText::new(code)
                        .font(theme::mono_font(12.8))
                        .color(if pal.dark {
                            Color32::from_rgb(0xE5, 0xE5, 0xE5)
                        } else {
                            Color32::from_rgb(0x26, 0x26, 0x26)
                        }),
                )
                .wrap(),
            );
        });
}

fn paragraph(ui: &mut Ui, pal: &Palette, text: &str, size: f32, color: Color32) {
    let job = inline_job(text, size, color, pal, ui.available_width());
    ui.add(egui::Label::new(job).wrap().selectable(true));
}

fn bullet(ui: &mut Ui, pal: &Palette, marker: &str, text: &str, indent: f32) {
    ui.horizontal_top(|ui| {
        ui.add_space(indent);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(18.0, 20.0), Sense::hover());
        ui.painter().text(
            egui::pos2(rect.left() + 2.0, rect.center().y + 0.5),
            egui::Align2::LEFT_CENTER,
            marker,
            theme::font(14.0),
            pal.muted_fg,
        );
        let width = (ui.available_width() - 2.0).max(60.0);
        let job = inline_job(text, 14.0, pal.fg, pal, width);
        ui.add(egui::Label::new(job).wrap().selectable(true));
    });
}

/// Render a pragmatic subset of Markdown used by chat answers:
/// headings, lists, blockquotes, fenced code, inline bold/code/italics/links.
pub fn show(ui: &mut Ui, text: &str, pal: &Palette, streaming: bool) {
    let mut lines = text.lines().peekable();
    let mut in_code = false;
    let mut code_lang = String::new();
    let mut code = String::new();
    let mut first_block = true;

    while let Some(line) = lines.next() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            if in_code {
                code_block(ui, pal, &code_lang, code.trim_end());
                code.clear();
                code_lang.clear();
                in_code = false;
                first_block = false;
                ui.add_space(4.0);
            } else {
                in_code = true;
                code_lang = trimmed.trim_start_matches("```").trim().to_string();
            }
            continue;
        }
        if in_code {
            code.push_str(line);
            code.push('\n');
            continue;
        }
        if trimmed.is_empty() {
            ui.add_space(5.0);
            continue;
        }
        if trimmed == "---" || trimmed == "***" || trimmed == "___" {
            ui.add_space(3.0);
            ui.separator();
            ui.add_space(3.0);
            continue;
        }
        let heading_level = trimmed.chars().take_while(|c| *c == '#').count();
        if (1..=4).contains(&heading_level) {
            let heading = trimmed[heading_level..].trim();
            let size = match heading_level {
                1 => 19.0,
                2 => 17.5,
                3 => 16.0,
                _ => 14.8,
            };
            if !first_block {
                ui.add_space(4.0);
            }
            paragraph(ui, pal, heading, size, pal.fg);
            first_block = false;
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("> ") {
            ui.horizontal_top(|ui| {
                let (bar, _) = ui.allocate_exact_size(Vec2::new(3.0, 20.0), Sense::hover());
                ui.painter().rect_filled(bar, CornerRadius::same(2), pal.border);
                ui.add_space(2.0);
                let job = inline_job(rest, 13.8, pal.muted_fg, pal, (ui.available_width() - 4.0).max(60.0));
                ui.add(egui::Label::new(job).wrap().selectable(true));
            });
            continue;
        }
        if let Some(rest) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
            .or_else(|| trimmed.strip_prefix("• "))
        {
            bullet(ui, pal, "•", rest, 2.0);
            first_block = false;
            continue;
        }
        // Numbered list item, e.g. "1. ..."
        let digits = trimmed.chars().take_while(|c| c.is_ascii_digit()).count();
        if digits > 0 && trimmed[digits..].starts_with(". ") {
            let marker = format!("{}", &trimmed[..=digits]);
            bullet(ui, pal, &marker, trimmed[digits + 2..].trim(), 2.0);
            first_block = false;
            continue;
        }
        // A simple pipe table row: keep readable as monospace.
        if trimmed.starts_with('|') && trimmed.ends_with('|') {
            let cells: Vec<&str> = trimmed
                .trim_matches('|')
                .split('|')
                .map(str::trim)
                .filter(|c| !c.chars().all(|x| x == '-' || x == ':'))
                .collect();
            if !cells.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    for (i, cell) in cells.iter().enumerate() {
                        if i > 0 {
                            ui.label(RichText::new("·").color(pal.muted_fg));
                        }
                        let job = inline_job(cell, 13.4, pal.fg, pal, ui.available_width());
                        ui.add(egui::Label::new(job).wrap().selectable(true));
                    }
                });
            }
            continue;
        }
        paragraph(ui, pal, trimmed, 14.5, pal.fg);
        first_block = false;
    }

    if in_code {
        // Streaming code block: show what's arrived so far.
        code_block(ui, pal, &code_lang, code.trim_end());
    }

    if streaming {
        ui.horizontal(|ui| {
            let t = ui.input(|i| i.time);
            let dots = (t * 2.5) as usize % 4;
            let text = format!("正在生成{}", ".".repeat(dots));
            ui.label(
                RichText::new(text)
                    .font(theme::font(12.5))
                    .color(pal.muted_fg),
            );
        });
    }
}
