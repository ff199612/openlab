use crate::config::ThemeMode;
use egui::{
    Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle,
    Visuals,
};
use std::fs;
use std::sync::Arc;

#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Color32,
    pub card: Color32,
    pub card_alt: Color32,
    pub fg: Color32,
    pub muted: Color32,
    pub muted_fg: Color32,
    pub border: Color32,
    pub primary: Color32,
    pub primary_fg: Color32,
    pub sidebar: Color32,
    pub sidebar_fg: Color32,
    pub hover: Color32,
    pub selected: Color32,
    pub danger: Color32,
    pub amber: Color32,
    pub amber_bg: Color32,
    pub green: Color32,
    pub code_bg: Color32,
    pub user_bubble: Color32,
    pub input_bg: Color32,
    pub overlay: Color32,
    pub shadow: Color32,
    pub link: Color32,
    pub placeholder: Color32,
    pub dark: bool,
}

pub fn palette(mode: ThemeMode) -> Palette {
    match mode {
        ThemeMode::Light => Palette {
            bg: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            card: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            card_alt: Color32::from_rgb(0xF7, 0xF7, 0xF7),
            fg: Color32::from_rgb(0x0A, 0x0A, 0x0A),
            muted: Color32::from_rgb(0xF5, 0xF5, 0xF5),
            muted_fg: Color32::from_rgb(0x73, 0x73, 0x73),
            border: Color32::from_rgb(0xE5, 0xE5, 0xE5),
            primary: Color32::from_rgb(0x17, 0x17, 0x17),
            primary_fg: Color32::from_rgb(0xFA, 0xFA, 0xFA),
            sidebar: Color32::from_rgb(0xFA, 0xFA, 0xFA),
            sidebar_fg: Color32::from_rgb(0x40, 0x40, 0x40),
            hover: Color32::from_rgb(0xF0, 0xF0, 0xF0),
            selected: Color32::from_rgb(0xEB, 0xEB, 0xEB),
            danger: Color32::from_rgb(0xE7, 0x00, 0x0B),
            amber: Color32::from_rgb(0xB4, 0x53, 0x09),
            amber_bg: Color32::from_rgb(0xFF, 0xF7, 0xE6),
            green: Color32::from_rgb(0x16, 0xA3, 0x4A),
            code_bg: Color32::from_rgb(0xF6, 0xF6, 0xF6),
            user_bubble: Color32::from_rgb(0xF4, 0xF4, 0xF4),
            input_bg: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            overlay: Color32::from_black_alpha(72),
            shadow: Color32::from_black_alpha(14),
            link: Color32::from_rgb(0x15, 0x5D, 0xFC),
            placeholder: Color32::from_rgb(0xA3, 0xA3, 0xA3),
            dark: false,
        },
        ThemeMode::Dark => Palette {
            bg: Color32::from_rgb(0x17, 0x17, 0x17),
            card: Color32::from_rgb(0x17, 0x17, 0x17),
            card_alt: Color32::from_rgb(0x26, 0x26, 0x26),
            fg: Color32::from_rgb(0xFA, 0xFA, 0xFA),
            muted: Color32::from_rgb(0x40, 0x40, 0x40),
            muted_fg: Color32::from_rgb(0xA1, 0xA1, 0xA1),
            border: Color32::from_rgb(0x30, 0x30, 0x30),
            primary: Color32::from_rgb(0xE5, 0xE5, 0xE5),
            primary_fg: Color32::from_rgb(0x17, 0x17, 0x17),
            sidebar: Color32::from_rgb(0x22, 0x22, 0x22),
            sidebar_fg: Color32::from_rgb(0xED, 0xED, 0xED),
            hover: Color32::from_rgb(0x2D, 0x2D, 0x2D),
            selected: Color32::from_rgb(0x35, 0x35, 0x35),
            danger: Color32::from_rgb(0xFF, 0x64, 0x67),
            amber: Color32::from_rgb(0xFB, 0xBF, 0x24),
            amber_bg: Color32::from_rgb(0x2E, 0x27, 0x18),
            green: Color32::from_rgb(0x4A, 0xDE, 0x80),
            code_bg: Color32::from_rgb(0x26, 0x26, 0x26),
            user_bubble: Color32::from_rgb(0x2B, 0x2B, 0x2B),
            input_bg: Color32::from_rgb(0x26, 0x26, 0x26),
            overlay: Color32::from_black_alpha(140),
            shadow: Color32::from_black_alpha(90),
            link: Color32::from_rgb(0x60, 0xA5, 0xFA),
            placeholder: Color32::from_rgb(0x73, 0x73, 0x73),
            dark: true,
        },
    }
}

pub fn font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn bold_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("Bold".into()))
}

pub fn mono_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

fn read_font(paths: &[&str]) -> Option<Vec<u8>> {
    for path in paths {
        if let Ok(bytes) = fs::read(path) {
            if !bytes.is_empty() {
                return Some(bytes);
            }
        }
    }
    None
}

pub fn install_fonts(ctx: &Context) {
    let mut fonts = FontDefinitions::default();

    let latin_regular = read_font(&["C:/Windows/Fonts/segoeui.ttf"]);
    let cjk_regular = read_font(&[
        "C:/Windows/Fonts/msyh.ttc",
        "C:/Windows/Fonts/msyh.ttf",
        "C:/Windows/Fonts/simhei.ttf",
        "C:/Windows/Fonts/Deng.ttf",
        "/System/Library/Fonts/PingFang.ttc",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
    ]);
    let latin_bold = read_font(&["C:/Windows/Fonts/segoeuib.ttf"]);
    let cjk_bold = read_font(&[
        "C:/Windows/Fonts/msyhbd.ttc",
        "C:/Windows/Fonts/msyhbd.ttf",
        "C:/Windows/Fonts/simhei.ttf",
        "C:/Windows/Fonts/Dengb.ttf",
        "/System/Library/Fonts/PingFang.ttc",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Bold.ttc",
    ]);
    let mono_regular = read_font(&[
        "C:/Windows/Fonts/consola.ttf",
        "C:/Windows/Fonts/consola.ttf",
    ]);

    let mut prop: Vec<String> = Vec::new();
    let mut bold: Vec<String> = Vec::new();
    let mut mono: Vec<String> = Vec::new();
    let default_prop = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let default_mono = fonts
        .families
        .get(&FontFamily::Monospace)
        .cloned()
        .unwrap_or_default();

    if let Some(bytes) = latin_regular {
        fonts
            .font_data
            .insert("latin-regular".into(), Arc::new(FontData::from_owned(bytes)));
        prop.push("latin-regular".into());
    }
    if let Some(bytes) = cjk_regular {
        fonts
            .font_data
            .insert("cjk-regular".into(), Arc::new(FontData::from_owned(bytes)));
        prop.push("cjk-regular".into());
    }
    prop.extend(default_prop.iter().cloned());
    fonts.families.insert(FontFamily::Proportional, prop);

    if let Some(bytes) = latin_bold {
        fonts
            .font_data
            .insert("latin-bold".into(), Arc::new(FontData::from_owned(bytes)));
        bold.push("latin-bold".into());
    }
    if let Some(bytes) = cjk_bold {
        fonts
            .font_data
            .insert("cjk-bold".into(), Arc::new(FontData::from_owned(bytes)));
        bold.push("cjk-bold".into());
    }
    bold.extend(default_prop);
    fonts
        .families
        .insert(FontFamily::Name("Bold".into()), bold);

    if let Some(bytes) = mono_regular {
        fonts
            .font_data
            .insert("mono-regular".into(), Arc::new(FontData::from_owned(bytes)));
        mono.push("mono-regular".into());
    }
    mono.extend(default_mono);
    if fonts.font_data.contains_key("cjk-regular") {
        mono.push("cjk-regular".into());
    }
    fonts.families.insert(FontFamily::Monospace, mono);

    ctx.set_fonts(fonts);

    let mut style = (*ctx.style()).clone();
    style.text_styles.insert(TextStyle::Body, font(14.0));
    style.text_styles.insert(TextStyle::Button, font(14.0));
    style.text_styles.insert(TextStyle::Small, font(12.0));
    style.text_styles.insert(TextStyle::Heading, bold_font(20.0));
    style.text_styles.insert(TextStyle::Monospace, mono_font(13.0));
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(10.0, 6.0);
    style.spacing.scroll.bar_width = 7.0;
    style.spacing.scroll.floating = true;
    style.interaction.selectable_labels = false;
    ctx.set_style(style);
}

pub fn apply_theme(ctx: &Context, mode: ThemeMode) -> Palette {
    let pal = palette(mode);
    let mut visuals = if pal.dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    visuals.panel_fill = pal.bg;
    visuals.window_fill = pal.card;
    visuals.extreme_bg_color = pal.input_bg;
    visuals.faint_bg_color = pal.muted;
    visuals.override_text_color = Some(pal.fg);
    visuals.hyperlink_color = pal.link;
    visuals.window_stroke = Stroke::new(1.0_f32, pal.border);
    visuals.selection.bg_fill = pal.selected;
    visuals.selection.stroke = Stroke::new(1.0_f32, pal.fg);
    visuals.widgets.noninteractive.bg_fill = pal.card;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, pal.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, pal.fg);
    visuals.widgets.inactive.bg_fill = pal.muted;
    visuals.widgets.inactive.weak_bg_fill = pal.muted;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, pal.border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, pal.fg);
    visuals.widgets.hovered.bg_fill = pal.hover;
    visuals.widgets.hovered.weak_bg_fill = pal.hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, pal.border);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, pal.fg);
    visuals.widgets.active.bg_fill = pal.selected;
    visuals.widgets.active.weak_bg_fill = pal.selected;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, pal.border);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, pal.fg);
    visuals.widgets.open.bg_fill = pal.selected;
    visuals.widgets.open.weak_bg_fill = pal.selected;
    visuals.window_corner_radius = CornerRadius::same(16);
    visuals.window_shadow = egui::epaint::Shadow {
        offset: [0, 8],
        blur: 28,
        spread: 0,
        color: Color32::from_black_alpha(if pal.dark { 90 } else { 30 }),
    };
    ctx.set_visuals(visuals);
    pal
}
