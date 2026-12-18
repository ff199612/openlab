use crate::app::{OpenLabApp, Page, SettingsTab, TestState};
use crate::config::{
    self, context_label, effort_label, mode_label, Preset, ThemeMode, APP_NAME, APP_VERSION,
};
use crate::icons::{self, Icon};
use crate::llm;
use crate::storage::{format_datetime, format_relative, new_id};
use crate::theme::{self, Palette};
use crate::ui::{self, fit_text};
use egui::{
    Align, Align2, Color32, CornerRadius, CursorIcon, Frame, Layout, Margin, Pos2, Rect, RichText,
    ScrollArea, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2,
};

fn centered_column(_ui: &mut Ui, rect: Rect, max_w: f32) -> Rect {
    let w = max_w.min((rect.width() - 48.0).max(320.0));
    let x0 = rect.center().x - w * 0.5;
    Rect::from_min_max(Pos2::new(x0, rect.top()), Pos2::new(x0 + w, rect.bottom()))
}

fn page_scroll_child<'a>(ui: &'a mut Ui, rect: Rect) -> Ui {
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(rect)
            .layout(Layout::top_down(Align::LEFT)),
    );
    child.set_clip_rect(rect);
    child.set_width(rect.width());
    child
}

fn card_frame(pal: &Palette) -> egui::Frame {
    egui::Frame::new()
        .fill(pal.card)
        .stroke(Stroke::new(1.0_f32, pal.border))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(Margin::symmetric(18, 16))
}

// ---------------------------------------------------------------------------
// Settings modal
// ---------------------------------------------------------------------------

pub fn draw_settings(app: &mut OpenLabApp, ctx: &egui::Context, ui: &mut Ui, pal: &Palette) {
    let screen = ctx.screen_rect();
    ui.painter()
        .rect_filled(screen, CornerRadius::ZERO, pal.overlay);
    let panel_w = 760.0_f32.min((screen.width() - 48.0).max(480.0));
    let panel_h = 620.0_f32.min((screen.height() - 64.0).max(420.0));
    let panel = Rect::from_center_size(screen.center(), Vec2::new(panel_w, panel_h));
    egui::Area::new(egui::Id::new("settings_modal"))
        .order(egui::Order::Foreground)
        .fixed_pos(panel.min)
        .show(ctx, |ui| {
            let rect = Rect::from_min_size(panel.min, panel.size());
            ui.painter().rect_filled(
                rect.translate(Vec2::new(0.0, 8.0)).expand(4.0),
                CornerRadius::same(22),
                Color32::from_black_alpha(if pal.dark { 80 } else { 28 }),
            );
            ui.painter().rect_filled(rect, CornerRadius::same(18), pal.card);
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(18),
                Stroke::new(1.0_f32, pal.border),
                StrokeKind::Inside,
            );
            // Header.
            let header = Rect::from_min_max(
                rect.min,
                Pos2::new(rect.right(), rect.top() + 52.0),
            );
            ui.painter().text(
                Pos2::new(header.left() + 20.0, header.center().y),
                Align2::LEFT_CENTER,
                "设置",
                theme::bold_font(17.0),
                pal.fg,
            );
            let close_rect = Rect::from_center_size(
                Pos2::new(header.right() - 26.0, header.center().y),
                Vec2::splat(28.0),
            );
            let close = ui.interact(close_rect, ui.id().with("settings_close"), Sense::click());
            if close.hovered() {
                ui.painter()
                    .rect_filled(close_rect, CornerRadius::same(8), pal.hover);
            }
            icons::paint(
                ui.painter(),
                close_rect.shrink(7.0),
                Icon::X,
                if close.hovered() { pal.fg } else { pal.muted_fg },
                1.5,
            );
            if close.clicked() {
                app.settings_open = false;
                return;
            }
            ui.painter().line_segment(
                [
                    Pos2::new(rect.left(), header.bottom()),
                    Pos2::new(rect.right(), header.bottom()),
                ],
                Stroke::new(1.0_f32, pal.border),
            );
            // Footer.
            let footer_top = rect.bottom() - 56.0;
            ui.painter().line_segment(
                [
                    Pos2::new(rect.left(), footer_top),
                    Pos2::new(rect.right(), footer_top),
                ],
                Stroke::new(1.0_f32, pal.border),
            );
            let mut footer = ui.new_child(
                UiBuilder::new()
                    .max_rect(Rect::from_min_max(
                        Pos2::new(rect.left() + 16.0, footer_top + 12.0),
                        Pos2::new(rect.right() - 16.0, rect.bottom() - 12.0),
                    ))
                    .layout(Layout::right_to_left(Align::Center)),
            );
            footer.spacing_mut().item_spacing.x = 8.0;
            if ui::solid_button(&mut footer, pal, "保存", 88.0, 32.0, true).clicked() {
                app.apply_settings_draft();
                return;
            }
            if ui::subtle_button(&mut footer, pal, "取消", 88.0, 32.0, true).clicked() {
                app.settings_open = false;
                return;
            }
            // Body.
            let body = Rect::from_min_max(
                Pos2::new(rect.left(), header.bottom()),
                Pos2::new(rect.right(), footer_top),
            );
            let nav_w = 150.0;
            let nav_rect = Rect::from_min_max(
                body.min,
                Pos2::new(body.left() + nav_w, body.bottom()),
            );
            let content_rect = Rect::from_min_max(
                Pos2::new(nav_rect.right(), body.top()),
                body.max,
            );
            // Nav.
            let mut nav = ui.new_child(
                UiBuilder::new()
                    .max_rect(nav_rect.shrink2(Vec2::new(10.0, 12.0)))
                    .layout(Layout::top_down(Align::LEFT)),
            );
            nav.set_width(nav_w - 20.0);
            nav.spacing_mut().item_spacing.y = 3.0;
            let tabs: [(SettingsTab, Icon, &str); 4] = [
                (SettingsTab::Models, Icon::Cube, "模型"),
                (SettingsTab::Appearance, Icon::Sun, "外观"),
                (SettingsTab::Data, Icon::Database, "数据"),
                (SettingsTab::About, Icon::Info, "关于"),
            ];
            for (tab, icon, label) in tabs {
                let active = app.settings_tab == tab;
                if ui::icon_text_button(
                    &mut nav,
                    pal,
                    icon,
                    label,
                    nav_w - 20.0,
                    32.0,
                    active,
                    false,
                )
                .clicked()
                {
                    app.settings_tab = tab;
                }
            }
            ui.painter().line_segment(
                [
                    Pos2::new(content_rect.left(), content_rect.top() + 1.0),
                    Pos2::new(content_rect.left(), content_rect.bottom() - 1.0),
                ],
                Stroke::new(1.0_f32, pal.border),
            );
            let content_inner = content_rect.shrink2(Vec2::new(18.0, 10.0));
            let mut content = ui.new_child(
                UiBuilder::new()
                    .max_rect(content_inner)
                    .layout(Layout::top_down(Align::LEFT)),
            );
            content.set_width(content_inner.width());
            content.set_clip_rect(content_rect);
            ScrollArea::vertical()
                .id_salt(("settings_scroll", app.settings_tab as u8))
                .auto_shrink([false, false])
                .show(&mut content, |ui| {
                    match app.settings_tab {
                        SettingsTab::Models => settings_models(app, ui, pal),
                        SettingsTab::Appearance => settings_appearance(app, ui, pal),
                        SettingsTab::Data => settings_data(app, ui, pal),
                        SettingsTab::About => settings_about(app, ui, pal),
                    }
                    ui.add_space(12.0);
                });
        });
    // Click outside closes.
    let outside = ctx.input(|i| {
        i.pointer.any_click()
            && i.pointer
                .interact_pos()
                .map(|p| !panel.contains(p))
                .unwrap_or(false)
    });
    if outside {
        app.settings_open = false;
    }
}

fn settings_models(app: &mut OpenLabApp, ui: &mut Ui, pal: &Palette) {
    ui.label(
        RichText::new("接入外部或内网模型")
            .font(theme::bold_font(15.0))
            .color(pal.fg),
    );
    ui.label(
        RichText::new("使用 OpenAI 兼容接口，不需要登录任何账号。可连接公网服务、局域网 vLLM，或本机 Ollama / LM Studio。")
            .font(theme::font(12.5))
            .color(pal.muted_fg),
    );
    ui.add_space(8.0);
    ui.label(
        RichText::new("服务预设")
            .font(theme::font(12.0))
            .color(pal.muted_fg),
    );
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.spacing_mut().item_spacing.y = 6.0;
        let current = Preset::from_key(&app.settings_draft.provider);
        for preset in Preset::ALL {
            let active = current == preset;
            let resp = ui::pill_button(ui, pal, preset.label(), active, 28.0);
            if resp.on_hover_text(preset.hint()).clicked() {
                app.settings_draft.set_provider_preset(preset, true);
                app.settings_models_text = app.settings_draft.models.join("\n");
                app.settings_test = None;
            }
        }
    });
    ui.add_space(8.0);
    ui.label(
        RichText::new("服务地址 Base URL")
            .font(theme::font(12.5))
            .color(pal.fg),
    );
    ui::text_field(
        ui,
        pal,
        &mut app.settings_draft.base_url,
        "http://127.0.0.1:11434/v1",
        ui.available_width(),
        36.0,
        false,
        false,
        "settings_base_url",
    );
    ui.label(
        RichText::new("程序会自动在末尾追加 /chat/completions；也支持直接粘贴完整地址。")
            .font(theme::font(11.5))
            .color(pal.muted_fg),
    );
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("API Key（可选）")
                .font(theme::font(12.5))
                .color(pal.fg),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui::icon_button(ui, pal, if app.settings_show_key { Icon::EyeOff } else { Icon::Eye }, 26.0, false)
                .on_hover_text(if app.settings_show_key { "隐藏" } else { "显示" })
                .clicked()
            {
                app.settings_show_key = app.mirror.is_none() && !app.settings_show_key;
            }
        });
    });
    ui::text_field(
        ui,
        pal,
        &mut app.settings_draft.api_key,
        "本地模型可留空；公网服务填写 sk-…",
        ui.available_width(),
        36.0,
        !app.settings_show_key,
        false,
        "settings_api_key",
    );
    ui.label(
        RichText::new("密钥只保存在当前电脑的本地设置文件中，不会上传。")
            .font(theme::font(11.5))
            .color(pal.muted_fg),
    );
    ui.add_space(8.0);
    ui.label(
        RichText::new("模型列表")
            .font(theme::font(12.5))
            .color(pal.fg),
    );
    ui::text_field(
        ui,
        pal,
        &mut app.settings_models_text,
        "每行一个模型名称，例如 qwen2.5:7b",
        ui.available_width(),
        86.0,
        false,
        true,
        "settings_models",
    );
    let parsed_models = config::parse_models_input(&app.settings_models_text);
    if !parsed_models.is_empty() {
        app.settings_draft.models = parsed_models;
    }
    if app.settings_draft.models.is_empty() {
        ui.label(
            RichText::new("请至少填写一个模型名称，或点击下方「从服务获取模型」。")
                .font(theme::font(11.5))
                .color(pal.amber),
        );
    } else {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            ui.spacing_mut().item_spacing.y = 5.0;
            for m in app.settings_draft.models.iter().take(24) {
                let active = m == &app.settings_draft.default_model;
                let resp = ui::pill_button(ui, pal, m, active, 25.0);
                if resp.clicked() {
                    app.settings_draft.default_model = m.clone();
                }
            }
        });
    }
    ui.add_space(6.0);
    ui.label(
        RichText::new("默认模型")
            .font(theme::font(12.5))
            .color(pal.fg),
    );
    ui::text_field(
        ui,
        pal,
        &mut app.settings_draft.default_model,
        "默认使用的模型名称",
        ui.available_width(),
        34.0,
        false,
        false,
        "settings_default_model",
    );
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let can_fetch = !app.pending_fetch_models
            && !app.settings_draft.base_url.trim().is_empty();
        let test_clicked = ui::subtle_button(ui, pal, "测试连接", 100.0, 32.0, can_fetch).clicked();
        let fetch_clicked = ui::subtle_button(
            ui,
            pal,
            if app.pending_fetch_models {
                "获取中…"
            } else {
                "从服务获取模型"
            },
            136.0,
            32.0,
            can_fetch,
        )
        .clicked();
        if test_clicked || fetch_clicked {
            let base = config::normalize_base_url(&app.settings_draft.base_url);
            let key = app.settings_draft.api_key.clone();
            app.pending_fetch_models = true;
            app.settings_test = Some(TestState::Testing);
            llm::spawn_fetch_models(app.ctx.clone(), app.tx.clone(), base, key);
        }
        if app.pending_fetch_models {
            let (r, _) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
            ui::draw_spinner(
                ui.painter(),
                r.center(),
                7.0,
                pal.muted_fg,
                ui.input(|i| i.time),
            );
        }
    });
    match &app.settings_test {
        Some(TestState::Testing) => {
            ui.label(
                RichText::new("正在连接模型服务…")
                    .font(theme::font(12.0))
                    .color(pal.muted_fg),
            );
        }
        Some(TestState::Ok(msg)) => {
            ui.label(
                RichText::new(format!("✓ {msg}"))
                    .font(theme::font(12.0))
                    .color(pal.green),
            );
        }
        Some(TestState::Err(msg)) => {
            ui.label(
                RichText::new(format!("✕ {msg}"))
                    .font(theme::font(12.0))
                    .color(pal.danger),
            );
        }
        None => {}
    }
    ui.add_space(10.0);
    ui.label(
        RichText::new("生成参数")
            .font(theme::font(12.5))
            .color(pal.fg),
    );
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("温度")
                .font(theme::font(12.0))
                .color(pal.muted_fg),
        );
        ui.add(
            egui::Slider::new(&mut app.settings_draft.temperature, 0.0..=2.0)
                .fixed_decimals(1)
                .show_value(true),
        );
        ui.label(
            RichText::new("越低越稳定，越高越发散")
                .font(theme::font(11.5))
                .color(pal.muted_fg),
        );
    });
    ui.add_space(6.0);
    ui.label(
        RichText::new("系统提示词")
            .font(theme::font(12.5))
            .color(pal.fg),
    );
    ui::text_field(
        ui,
        pal,
        &mut app.settings_draft.system_prompt,
        "描述助手的角色、回答风格和约定",
        ui.available_width(),
        86.0,
        false,
        true,
        "settings_system_prompt",
    );
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(
                RichText::new("图像模型（可选）")
                    .font(theme::font(12.5))
                    .color(pal.fg),
            );
            ui::text_field(
                ui,
                pal,
                &mut app.settings_draft.image_model,
                "例如 dall-e-3",
                190.0,
                34.0,
                false,
                false,
                "settings_image_model",
            );
        });
        ui.add_space(10.0);
        ui.vertical(|ui| {
            ui.label(
                RichText::new("默认图像尺寸")
                    .font(theme::font(12.5))
                    .color(pal.fg),
            );
            ui::text_field(
                ui,
                pal,
                &mut app.settings_draft.image_size,
                "1024x1024",
                130.0,
                34.0,
                false,
                false,
                "settings_image_size",
            );
        });
    });
}

fn settings_appearance(app: &mut OpenLabApp, ui: &mut Ui, pal: &Palette) {
    ui.label(
        RichText::new("外观")
            .font(theme::bold_font(15.0))
            .color(pal.fg),
    );
    ui.label(
        RichText::new("界面采用中性的黑白灰配色，和原应用的工作台风格保持一致。")
            .font(theme::font(12.5))
            .color(pal.muted_fg),
    );
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        for (mode, label, desc, icon) in [
            (ThemeMode::Light, "浅色", "白色主面板与浅灰侧栏", Icon::Sun),
            (ThemeMode::Dark, "深色", "深灰主面板与低亮度侧栏", Icon::Moon),
        ] {
            let active = app.settings_draft.theme == mode;
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(210.0, 112.0), Sense::click());
            let hovered = resp.hovered();
            ui.painter().rect_filled(
                rect,
                CornerRadius::same(14),
                if active { pal.selected } else if hovered { pal.hover } else { pal.card },
            );
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(14),
                Stroke::new(if active { 1.6_f32 } else { 1.0_f32 }, if active { pal.fg } else { pal.border }),
                StrokeKind::Inside,
            );
            let preview = Rect::from_min_size(
                Pos2::new(rect.left() + 14.0, rect.top() + 14.0),
                Vec2::new(90.0, 56.0),
            );
            let (pb, pf, ps) = if mode == ThemeMode::Light {
                (
                    Color32::from_rgb(0xFF, 0xFF, 0xFF),
                    Color32::from_rgb(0xE5, 0xE5, 0xE5),
                    Color32::from_rgb(0xFA, 0xFA, 0xFA),
                )
            } else {
                (
                    Color32::from_rgb(0x17, 0x17, 0x17),
                    Color32::from_rgb(0x30, 0x30, 0x30),
                    Color32::from_rgb(0x22, 0x22, 0x22),
                )
            };
            ui.painter().rect_filled(preview, CornerRadius::same(8), pb);
            ui.painter().rect_stroke(
                preview,
                CornerRadius::same(8),
                Stroke::new(1.0_f32, if mode == ThemeMode::Light { pf } else { pf }),
                StrokeKind::Inside,
            );
            let side = Rect::from_min_size(preview.min, Vec2::new(24.0, 56.0));
            ui.painter().rect_filled(side, CornerRadius::same(8), ps);
            for i in 0..3 {
                let y = preview.top() + 16.0 + i as f32 * 10.0;
                ui.painter().line_segment(
                    [
                        Pos2::new(preview.left() + 34.0, y),
                        Pos2::new(preview.right() - 12.0, y),
                    ],
                    Stroke::new(2.0_f32, pf),
                );
            }
            icons::paint(
                ui.painter(),
                Rect::from_center_size(
                    Pos2::new(rect.right() - 28.0, rect.top() + 30.0),
                    Vec2::splat(20.0),
                ),
                icon,
                pal.fg,
                1.5,
            );
            ui.painter().text(
                Pos2::new(rect.left() + 14.0, rect.top() + 82.0),
                Align2::LEFT_CENTER,
                label,
                theme::bold_font(13.5),
                pal.fg,
            );
            ui.painter().text(
                Pos2::new(rect.left() + 14.0, rect.top() + 100.0),
                Align2::LEFT_CENTER,
                desc,
                theme::font(11.0),
                pal.muted_fg,
            );
            if active {
                icons::paint(
                    ui.painter(),
                    Rect::from_center_size(
                        Pos2::new(rect.right() - 20.0, rect.bottom() - 18.0),
                        Vec2::splat(14.0),
                    ),
                    Icon::Check,
                    pal.fg,
                    1.6,
                );
            }
            if resp.clicked() {
                app.settings_draft.theme = mode;
            }
        }
    });
    ui.add_space(14.0);
    ui.label(
        RichText::new("显示名称")
            .font(theme::font(12.5))
            .color(pal.fg),
    );
    ui::text_field(
        ui,
        pal,
        &mut app.settings_draft.display_name,
        "本地用户",
        ui.available_width(),
        34.0,
        false,
        false,
        "settings_display_name",
    );
    ui.label(
        RichText::new("主页会用这个名称问候你，不会上传到任何服务。")
            .font(theme::font(11.5))
            .color(pal.muted_fg),
    );
}

fn settings_data(app: &mut OpenLabApp, ui: &mut Ui, pal: &Palette) {
    ui.label(
        RichText::new("本地数据")
            .font(theme::bold_font(15.0))
            .color(pal.fg),
    );
    ui.label(
        RichText::new("开源版不连接应用方的云端，所有任务、设置和图片都保存在当前电脑。")
            .font(theme::font(12.5))
            .color(pal.muted_fg),
    );
    ui.add_space(10.0);
    card_frame(pal).show(ui, |ui| {
        ui.set_width((ui.available_width() - 4.0).max(200.0));
        ui.label(
            RichText::new("数据目录")
                .font(theme::font(12.0))
                .color(pal.muted_fg),
        );
        ui.label(
            RichText::new(config::data_dir().to_string_lossy())
                .font(theme::mono_font(12.0))
                .color(pal.fg),
        );
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if ui::subtle_button(ui, pal, "打开数据目录", 116.0, 30.0, true).clicked() {
                open_path(&config::data_dir());
            }
            let conv_count = app.store.conversations.len();
            let img_count = app.images.len();
            ui.label(
                RichText::new(format!("{conv_count} 个任务 · {img_count} 张图片"))
                    .font(theme::font(12.0))
                    .color(pal.muted_fg),
            );
        });
    });
    ui.add_space(10.0);
    card_frame(pal).show(ui, |ui| {
        ui.set_width((ui.available_width() - 4.0).max(200.0));
        ui.label(
            RichText::new("清理")
                .font(theme::font(12.0))
                .color(pal.muted_fg),
        );
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            if ui::subtle_button(ui, pal, "清空全部任务…", 132.0, 30.0, !app.store.conversations.is_empty())
                .clicked()
            {
                app.confirm_clear = true;
            }
            ui.label(
                RichText::new("图片作品和模型设置会保留")
                    .font(theme::font(11.5))
                    .color(pal.muted_fg),
            );
        });
    });
    ui.add_space(10.0);
    let env_note = "部署到内网时，也可以用环境变量预置连接：OPENLAB_BASE_URL、OPENLAB_API_KEY、OPENLAB_MODEL（或标准的 OPENAI_* 变量）。环境变量会覆盖本地设置。";
    Frame::new()
        .fill(pal.card_alt)
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_width((ui.available_width() - 24.0).max(160.0));
            ui.label(
                RichText::new(env_note)
                    .font(theme::font(12.0))
                    .color(pal.muted_fg),
            );
        });
}

fn settings_about(_app: &mut OpenLabApp, ui: &mut Ui, pal: &Palette) {
    ui.horizontal(|ui| {
        let (mark, _) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
        ui.painter()
            .rect_filled(mark, CornerRadius::same(12), pal.primary);
        icons::paint(
            ui.painter(),
            mark.shrink(10.0),
            Icon::Spark,
            pal.primary_fg,
            1.6,
        );
        ui.vertical(|ui| {
            ui.label(
                RichText::new(format!("{APP_NAME} v{APP_VERSION}"))
                    .font(theme::bold_font(16.0))
                    .color(pal.fg),
            );
            ui.label(
                RichText::new("开源 · 本地优先 · 自带模型")
                    .font(theme::font(12.5))
                    .color(pal.muted_fg),
            );
        });
    });
    ui.add_space(12.0);
    let bullets = [
        ("无需登录", "没有账号、手机号、邀请码或设备注册；打开即用。"),
        ("可接外部模型", "兼容 OpenAI Chat Completions 协议，支持流式输出与模型列表探测。"),
        ("可在内网使用", "服务地址可填局域网 IP 或内网域名；本地模型无需 API Key；不加载云端页面。"),
        ("数据留在本机", "设置、任务历史、附件内容和生成图片保存在本地数据目录。"),
        ("隐私说明", "只有发送消息、测试连接或生成图片时，程序才会访问你配置的模型地址。"),
    ];
    for (title, desc) in bullets {
        ui.horizontal_top(|ui| {
            let (r, _) = ui.allocate_exact_size(Vec2::new(18.0, 20.0), Sense::hover());
            icons::paint(
                ui.painter(),
                Rect::from_center_size(Pos2::new(r.left() + 8.0, r.center().y), Vec2::splat(13.0)),
                Icon::Check,
                pal.green,
                1.5,
            );
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(title)
                        .font(theme::bold_font(13.0))
                        .color(pal.fg),
                );
                ui.label(
                    RichText::new(desc)
                        .font(theme::font(12.3))
                        .color(pal.muted_fg),
                );
            });
        });
        ui.add_space(4.0);
    }
    ui.add_space(6.0);
    ui.label(
        RichText::new("与 ClawsGO 原应用的差异：首版聚焦本地对话工作台，不包含原应用的云端主机、设备守护进程、SSH 终端、团队协作与内置计费。原应用界面中的模型档位与上下文档位已保留为可调项，但实际能力由你连接的模型服务决定。")
            .font(theme::font(12.0))
            .color(pal.muted_fg),
    );
    ui.add_space(8.0);
    ui.label(
        RichText::new("截图选项：程序支持 --screenshot <file.png>，启动后绘制约 120 帧，保存窗口图片并退出。")
            .font(theme::font(11.5))
            .color(pal.muted_fg),
    );
}

fn open_path(path: &std::path::Path) {
    let _ = std::fs::create_dir_all(path);
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("explorer").arg(path).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(path).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("xdg-open").arg(path).spawn();
    }
}

// ---------------------------------------------------------------------------
// Image generation page
// ---------------------------------------------------------------------------

pub fn draw_images(app: &mut OpenLabApp, ui: &mut Ui, rect: Rect, pal: &Palette) {
    let ctx = ui.ctx().clone();
    let records = app.images.clone();
    for rec in &records {
        app.load_image_texture(&ctx, rec);
    }
    let mut child = page_scroll_child(ui, rect);
    ScrollArea::vertical()
        .id_salt("images_scroll")
        .auto_shrink([false, false])
        .show(&mut child, |ui| {
            ui.add_space(20.0);
            let content = centered_column(ui, Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(ui.available_width(), 10000.0)), 900.0);
            // Use explicit horizontal offset to center the column.
            let col_w = content.width();
            let pad_x = content.left().max(20.0);
            ui.horizontal(|ui| {
                ui.add_space(pad_x);
                ui.vertical(|ui| {
                    ui.set_width(col_w);
                    ui.label(
                        RichText::new("图像生成")
                            .font(theme::bold_font(24.0))
                            .color(pal.fg),
                    );
                    ui.label(
                        RichText::new("通过兼容的 /images/generations 接口生成图片；密钥与服务地址和聊天共用。不支持图像的服务会返回错误提示。")
                            .font(theme::font(13.0))
                            .color(pal.muted_fg),
                    );
                    ui.add_space(14.0);
                    card_frame(pal).show(ui, |ui| {
                        ui.set_width((ui.available_width() - 4.0).max(300.0));
                        ui.label(
                            RichText::new("画面描述")
                                .font(theme::font(12.5))
                                .color(pal.fg),
                        );
                        ui::text_field(
                            ui,
                            pal,
                            &mut app.image_prompt,
                            "例如：一张蓝紫色晨光下的科研工作台插画，干净、克制、有留白",
                            ui.available_width(),
                            78.0,
                            false,
                            true,
                            "image_prompt",
                        );
                        ui.add_space(8.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            ui.spacing_mut().item_spacing.y = 6.0;
                            ui.label(
                                RichText::new("模型")
                                    .font(theme::font(12.0))
                                    .color(pal.muted_fg),
                            );
                            ui::text_field(
                                ui,
                                pal,
                                &mut app.image_model_input,
                                "dall-e-3",
                                170.0,
                                32.0,
                                false,
                                false,
                                "image_model",
                            );
                            ui.label(
                                RichText::new("尺寸")
                                    .font(theme::font(12.0))
                                    .color(pal.muted_fg),
                            );
                            for size in ["1024x1024", "1024x1792", "1792x1024", "512x512"] {
                                if ui::pill_button(ui, pal, size, app.image_size == size, 28.0).clicked()
                                {
                                    app.image_size = size.to_string();
                                }
                            }
                        });
                        ui.add_space(8.0);
                        let can_gen = !app.image_generating
                            && !app.image_prompt.trim().is_empty()
                            && !app.config.base_url.trim().is_empty();
                        ui.horizontal(|ui| {
                            if ui::solid_button(
                                ui,
                                pal,
                                if app.image_generating { "正在生成…" } else { "生成图片" },
                                104.0,
                                34.0,
                                can_gen,
                            )
                            .clicked()
                            {
                                let model = if app.image_model_input.trim().is_empty() {
                                    app.config.default_model.clone()
                                } else {
                                    app.image_model_input.clone()
                                };
                                app.image_generating = true;
                                app.image_error = None;
                                app.image_status = None;
                                let id = new_id("img");
                                llm::spawn_generate_image(
                                    app.ctx.clone(),
                                    app.tx.clone(),
                                    id,
                                    app.config.base_url.clone(),
                                    app.config.api_key.clone(),
                                    model,
                                    app.image_prompt.trim().to_string(),
                                    app.image_size.clone(),
                                );
                            }
                            if app.image_generating {
                                let (r, _) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
                                ui::draw_spinner(
                                    ui.painter(),
                                    r.center(),
                                    8.0,
                                    pal.muted_fg,
                                    ui.input(|i| i.time),
                                );
                                ui.label(
                                    RichText::new("正在请求图像服务，可能需要几十秒…")
                                        .font(theme::font(12.0))
                                        .color(pal.muted_fg),
                                );
                            } else {
                                ui.label(
                                    RichText::new("提示：可用模型列表中的模型名，或单独填写图像模型")
                                        .font(theme::font(11.5))
                                        .color(pal.muted_fg),
                                );
                            }
                        });
                    });
                    if let Some(err) = &app.image_error {
                        ui.add_space(8.0);
                        Frame::new()
                            .fill(pal.amber_bg)
                            .stroke(Stroke::new(1.0_f32, pal.amber.gamma_multiply(0.35)))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::symmetric(12, 9))
                            .show(ui, |ui| {
                                ui.set_width((ui.available_width() - 24.0).max(200.0));
                                ui.label(
                                    RichText::new(err)
                                        .font(theme::font(12.5))
                                        .color(pal.amber),
                                );
                            });
                    }
                    if let Some(status) = &app.image_status {
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(status)
                                .font(theme::font(12.0))
                                .color(pal.green),
                        );
                    }
                    ui.add_space(16.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("作品")
                                .font(theme::bold_font(15.0))
                                .color(pal.fg),
                        );
                        ui.label(
                            RichText::new(format!("{} 张", app.images.len()))
                                .font(theme::font(12.0))
                                .color(pal.muted_fg),
                        );
                    });
                    ui.add_space(8.0);
                    if app.images.is_empty() {
                        let (empty, _) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 146.0),
                            Sense::hover(),
                        );
                        ui.painter().rect_filled(empty, CornerRadius::same(16), pal.card_alt);
                        ui.painter().rect_stroke(
                            empty,
                            CornerRadius::same(16),
                            Stroke::new(1.0_f32, pal.border),
                            StrokeKind::Inside,
                        );
                        icons::paint(
                            ui.painter(),
                            Rect::from_center_size(
                                Pos2::new(empty.center().x, empty.center().y - 28.0),
                                Vec2::splat(26.0),
                            ),
                            Icon::Image,
                            pal.muted_fg,
                            1.4,
                        );
                        ui.painter().text(
                            Pos2::new(empty.center().x, empty.center().y + 8.0),
                            Align2::CENTER_CENTER,
                            "还没有作品",
                            theme::font(13.5),
                            pal.fg,
                        );
                        ui.painter().text(
                            Pos2::new(empty.center().x, empty.center().y + 28.0),
                            Align2::CENTER_CENTER,
                            "描述一张画面，生成第一张图片",
                            theme::font(11.8),
                            pal.muted_fg,
                        );
                    } else {
                        let gap = 14.0;
                        let cols = if ui.available_width() > 660.0 { 2 } else { 1 };
                        let cell_w = (ui.available_width() - gap * (cols as f32 - 1.0)) / cols as f32;
                        let records_now = app.images.clone();
                        for chunk in records_now.chunks(cols) {
                            ui.horizontal_top(|ui| {
                                ui.spacing_mut().item_spacing.x = gap;
                                for rec in chunk {
                                    let img_size = app
                                        .textures
                                        .get(&rec.id)
                                        .map(|t| t.size_vec2())
                                        .unwrap_or(Vec2::new(1.0, 1.0));
                                    let img_h = (cell_w * img_size.y / img_size.x.max(1.0))
                                        .clamp(120.0, 360.0);
                                    let card_h = img_h + 72.0;
                                    let (rect, resp) =
                                        ui.allocate_exact_size(Vec2::new(cell_w, card_h), Sense::click());
                                    ui.painter().rect_filled(rect, CornerRadius::same(14), pal.card);
                                    ui.painter().rect_stroke(
                                        rect,
                                        CornerRadius::same(14),
                                        Stroke::new(1.0_f32, if resp.hovered() { pal.fg.gamma_multiply(0.2) } else { pal.border }),
                                        StrokeKind::Inside,
                                    );
                                    let img_rect = Rect::from_min_max(
                                        Pos2::new(rect.left() + 1.0, rect.top() + 1.0),
                                        Pos2::new(rect.right() - 1.0, rect.top() + img_h),
                                    );
                                    if let Some(tex) = app.textures.get(&rec.id) {
                                        let tex_size = tex.size_vec2();
                                        let scale = (img_rect.width() / tex_size.x)
                                            .max(img_rect.height() / tex_size.y);
                                        let draw_size = tex_size * scale;
                                        let center = img_rect.center();
                                        let src = Rect::from_center_size(center, draw_size);
                                        ui.painter().image(
                                            tex.id(),
                                            src,
                                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                            Color32::WHITE,
                                        );
                                    } else {
                                        ui.painter().rect_filled(
                                            img_rect,
                                            CornerRadius::same(13),
                                            pal.card_alt,
                                        );
                                        ui.painter().text(
                                            img_rect.center(),
                                            Align2::CENTER_CENTER,
                                            "图片文件不可用",
                                            theme::font(12.0),
                                            pal.muted_fg,
                                        );
                                    }
                                    let prompt = fit_text(
                                        ui.painter(),
                                        &rec.prompt,
                                        theme::font(12.5),
                                        cell_w - 20.0,
                                    );
                                    ui.painter().text(
                                        Pos2::new(rect.left() + 10.0, rect.top() + img_h + 16.0),
                                        Align2::LEFT_CENTER,
                                        prompt,
                                        theme::font(12.5),
                                        pal.fg,
                                    );
                                    ui.painter().text(
                                        Pos2::new(rect.left() + 10.0, rect.top() + img_h + 38.0),
                                        Align2::LEFT_CENTER,
                                        format!("{} · {} · {}", rec.model, rec.size, format_relative(rec.created_at)),
                                        theme::font(10.8),
                                        pal.muted_fg,
                                    );
                                    // Small copy-prompt button.
                                    let copy_rect = Rect::from_center_size(
                                        Pos2::new(rect.right() - 18.0, rect.top() + img_h + 38.0),
                                        Vec2::splat(24.0),
                                    );
                                    let copy_resp = ui.interact(
                                        copy_rect,
                                        ui.id().with(("copy_prompt", &rec.id)),
                                        Sense::click(),
                                    );
                                    if copy_resp.hovered() {
                                        ui.painter().rect_filled(
                                            copy_rect,
                                            CornerRadius::same(6),
                                            pal.hover,
                                        );
                                    }
                                    icons::paint(
                                        ui.painter(),
                                        copy_rect.shrink(5.5),
                                        Icon::Copy,
                                        if copy_resp.hovered() { pal.fg } else { pal.muted_fg },
                                        1.3,
                                    );
                                    if copy_resp.clicked() {
                                        ui.ctx().copy_text(rec.prompt.clone());
                                    }
                                }
                            });
                            ui.add_space(gap);
                        }
                    }
                    ui.add_space(24.0);
                });
            });
        });
}

// ---------------------------------------------------------------------------
// Hosts page
// ---------------------------------------------------------------------------

pub fn draw_hosts(app: &mut OpenLabApp, ui: &mut Ui, rect: Rect, pal: &Palette) {
    let mut child = page_scroll_child(ui, rect);
    ScrollArea::vertical()
        .id_salt("hosts_scroll")
        .auto_shrink([false, false])
        .show(&mut child, |ui| {
            ui.add_space(20.0);
            let col_w = 820.0_f32.min((rect.width() - 48.0).max(360.0));
            let pad_x = ((rect.width() - col_w) * 0.5).max(20.0);
            ui.horizontal(|ui| {
                ui.add_space(pad_x);
                ui.vertical(|ui| {
                    ui.set_width(col_w);
                    ui.label(
                        RichText::new("主机")
                            .font(theme::bold_font(24.0))
                            .color(pal.fg),
                    );
                    ui.label(
                        RichText::new("开源版直接在当前电脑运行，不需要登录设备、云端主机或本地守护进程。")
                            .font(theme::font(13.0))
                            .color(pal.muted_fg),
                    );
                    ui.add_space(14.0);
                    card_frame(pal).show(ui, |ui| {
                        ui.set_width((ui.available_width() - 4.0).max(280.0));
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
                            ui.painter().rect_filled(r, CornerRadius::same(10), pal.muted);
                            icons::paint(
                                ui.painter(),
                                r.shrink(9.0),
                                Icon::Laptop,
                                pal.fg,
                                1.5,
                            );
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new("本机")
                                            .font(theme::bold_font(15.0))
                                            .color(pal.fg),
                                    );
                                    ui::paint_status_dot(
                                        ui.painter(),
                                        Pos2::new(ui.cursor().left() + 6.0, ui.cursor().top() + 10.0),
                                        pal.green,
                                    );
                                    ui.add_space(12.0);
                                    ui.label(
                                        RichText::new("已连接")
                                            .font(theme::font(12.0))
                                            .color(pal.green),
                                    );
                                });
                                ui.label(
                                    RichText::new("工作目录仅用于选择另存位置，不会扫描。拖入材料后发送正文。")
                                        .font(theme::font(12.0))
                                        .color(pal.muted_fg),
                                );
                            });
                        });
                        ui.add_space(8.0);
                        let ws = app
                            .config
                            .workspace
                            .clone()
                            .unwrap_or_else(|| "尚未选择工作目录".into());
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("工作目录")
                                    .font(theme::font(12.0))
                                    .color(pal.muted_fg),
                            );
                            ui.label(
                                RichText::new(ws)
                                    .font(theme::mono_font(12.0))
                                    .color(pal.fg),
                            );
                        });
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            if ui::subtle_button(ui, pal, "选择文件夹", 100.0, 30.0, true).clicked() {
                                if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                                    app.config.workspace = Some(folder.to_string_lossy().to_string());
                                    app.config.save();
                                    app.toast("已设置工作目录", false);
                                }
                            }
                            if app.config.workspace.is_some()
                                && ui::subtle_button(ui, pal, "清除目录", 88.0, 30.0, true).clicked()
                            {
                                app.config.workspace = None;
                                app.config.save();
                            }
                        });
                    });
                    ui.add_space(12.0);
                    card_frame(pal).show(ui, |ui| {
                        ui.set_width((ui.available_width() - 4.0).max(280.0));
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
                            ui.painter().rect_filled(r, CornerRadius::same(10), pal.muted);
                            icons::paint(ui.painter(), r.shrink(9.0), Icon::Server, pal.fg, 1.5);
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new("模型端点")
                                        .font(theme::bold_font(15.0))
                                        .color(pal.fg),
                                );
                                ui.label(
                                    RichText::new(format!(
                                        "{} · {}",
                                        Preset::from_key(&app.config.provider).label(),
                                        app.config.model()
                                    ))
                                    .font(theme::font(12.0))
                                    .color(pal.muted_fg),
                                );
                            });
                        });
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(config::normalize_base_url(&app.config.base_url))
                                .font(theme::mono_font(12.0))
                                .color(pal.fg),
                        );
                        ui.label(
                            RichText::new("OpenAI 兼容协议：POST /chat/completions（SSE 流式），GET /models 用于探测模型。")
                                .font(theme::font(11.8))
                                .color(pal.muted_fg),
                        );
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            if ui::subtle_button(ui, pal, "测试连接", 96.0, 30.0, !app.pending_fetch_models)
                                .clicked()
                            {
                                app.pending_fetch_models = true;
                                app.settings_test = Some(TestState::Testing);
                                llm::spawn_fetch_models(
                                    app.ctx.clone(),
                                    app.tx.clone(),
                                    config::normalize_base_url(&app.config.base_url),
                                    app.config.api_key.clone(),
                                );
                            }
                            if app.settings_test.is_some() {
                                ui.label(
                                    RichText::new(match &app.settings_test {
                                        Some(TestState::Testing) => "检测中…".into(),
                                        Some(TestState::Ok(m)) => format!("✓ {m}"),
                                        Some(TestState::Err(e)) => format!("✕ {e}"),
                                        None => String::new(),
                                    })
                                    .font(theme::font(12.0))
                                    .color(match &app.settings_test {
                                        Some(TestState::Ok(_)) => pal.green,
                                        Some(TestState::Err(_)) => pal.danger,
                                        _ => pal.muted_fg,
                                    }),
                                );
                            }
                        });
                    });
                    ui.add_space(12.0);
                    card_frame(pal).show(ui, |ui| {
                        ui.set_width((ui.available_width() - 4.0).max(280.0));
                        ui.label(
                            RichText::new("内网部署提示")
                                .font(theme::bold_font(14.0))
                                .color(pal.fg),
                        );
                        ui.add_space(4.0);
                        for line in [
                            "支持局域网 IP 或内网域名，例如 http://192.168.1.20:8000/v1",
                            "本机 Ollama / LM Studio / 内网 vLLM 通常不需要 API Key",
                            "HTTPS 需使用受信任证书；自签证书环境建议内网 HTTP 或在系统中信任证书",
                            "程序只访问你配置的模型地址，不加载远程页面，不发送遥测",
                            "部署时可用环境变量预置：OPENLAB_BASE_URL、OPENLAB_API_KEY、OPENLAB_MODEL",
                        ] {
                            ui.horizontal_top(|ui| {
                                let (r, _) = ui.allocate_exact_size(Vec2::new(14.0, 20.0), Sense::hover());
                                ui.painter().circle_filled(
                                    Pos2::new(r.left() + 5.0, r.center().y),
                                    2.0,
                                    pal.muted_fg,
                                );
                                ui.label(
                                    RichText::new(line)
                                        .font(theme::font(12.2))
                                        .color(pal.muted_fg),
                                );
                            });
                        }
                    });
                    ui.add_space(12.0);
                    card_frame(pal).show(ui, |ui| {
                        ui.set_width((ui.available_width() - 4.0).max(280.0));
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("本地数据")
                                    .font(theme::bold_font(14.0))
                                    .color(pal.fg),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui::subtle_button(ui, pal, "打开数据目录", 108.0, 28.0, true).clicked() {
                                    open_path(&config::data_dir());
                                }
                            });
                        });
                        ui.label(
                            RichText::new(config::data_dir().to_string_lossy())
                                .font(theme::mono_font(11.8))
                                .color(pal.muted_fg),
                        );
                        ui.label(
                            RichText::new(format!(
                                "{} 个任务 · {} 张图片 · 设置与记录只保存在本机",
                                app.store.conversations.len(),
                                app.images.len()
                            ))
                            .font(theme::font(11.8))
                            .color(pal.muted_fg),
                        );
                    });
                    ui.add_space(24.0);
                });
            });
        });
}

// ---------------------------------------------------------------------------
// Skills page
// ---------------------------------------------------------------------------

struct Skill {
    title: &'static str,
    tag: &'static str,
    desc: &'static str,
    prompt: &'static str,
    icon: Icon,
}

const SKILLS: [Skill; 6] = [
    Skill {
        title: "文献综述",
        tag: "研究",
        desc: "梳理一个方向的发展脉络、代表工作、争议与未来问题。",
        prompt: "帮我围绕「大模型辅助科学发现」做一份文献综述：梳理近三年代表性工作、主要方法、争议与未来方向，并给出可追溯的引用。",
        icon: Icon::FileText,
    },
    Skill {
        title: "论文复现",
        tag: "实验",
        desc: "拆解方法、数据、超参数与实验步骤，列出失败点。",
        prompt: "请拆解这篇论文的方法与实验设置，给出复现步骤、所需数据、关键超参数和常见失败点。",
        icon: Icon::Flask,
    },
    Skill {
        title: "数据分析",
        tag: "数据",
        desc: "从数据清洗到统计检验和可视化，明确每一步的假设。",
        prompt: "我有一份实验数据，请帮我制定分析计划：数据清洗、探索性分析、统计检验与可视化，并解释每一步的假设。",
        icon: Icon::Database,
    },
    Skill {
        title: "论文幻灯片",
        tag: "写作",
        desc: "把研究内容整理成结构清晰的汇报大纲与讲述逻辑。",
        prompt: "把这份研究整理成 10 页学术汇报幻灯片大纲，每页给出标题、要点和讲述逻辑。",
        icon: Icon::Monitor,
    },
    Skill {
        title: "代码审查",
        tag: "工程",
        desc: "从正确性、安全、可维护性与测试覆盖审查一段代码。",
        prompt: "请审查下面这段代码，从正确性、安全性、可维护性、性能与测试覆盖几个方面指出问题并给出改进建议。",
        icon: Icon::Cube,
    },
    Skill {
        title: "内网部署评估",
        tag: "部署",
        desc: "评估开源项目能否在内网离线使用，以及模型接入方式。",
        prompt: "评估这个开源项目是否适合内网部署：许可证、依赖、模型接入方式、离线能力与安全风险。",
        icon: Icon::Shield,
    },
];

pub fn draw_skills(app: &mut OpenLabApp, ui: &mut Ui, rect: Rect, pal: &Palette) {
    let mut child = page_scroll_child(ui, rect);
    ScrollArea::vertical()
        .id_salt("skills_scroll")
        .auto_shrink([false, false])
        .show(&mut child, |ui| {
            ui.add_space(20.0);
            let col_w = 880.0_f32.min((rect.width() - 48.0).max(360.0));
            let pad_x = ((rect.width() - col_w) * 0.5).max(20.0);
            ui.horizontal(|ui| {
                ui.add_space(pad_x);
                ui.vertical(|ui| {
                    ui.set_width(col_w);
                    ui.label(
                        RichText::new("技能")
                            .font(theme::bold_font(24.0))
                            .color(pal.fg),
                    );
                    ui.label(
                        RichText::new("一组可复用的研究提示词。点击卡片会把提示词填入新任务，你可以先修改再发送。")
                            .font(theme::font(13.0))
                            .color(pal.muted_fg),
                    );
                    ui.add_space(14.0);
                    let gap = 12.0;
                    let cols = if col_w > 700.0 { 2 } else { 1 };
                    let card_w = (col_w - gap * (cols as f32 - 1.0)) / cols as f32;
                    let card_h = 122.0;
                    for chunk in SKILLS.chunks(cols) {
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            for skill in chunk {
                                let (card, resp) =
                                    ui.allocate_exact_size(Vec2::new(card_w, card_h), Sense::click());
                                let hovered = resp.hovered();
                                ui.painter().rect_filled(
                                    card,
                                    CornerRadius::same(16),
                                    if hovered { pal.hover } else { pal.card },
                                );
                                ui.painter().rect_stroke(
                                    card,
                                    CornerRadius::same(16),
                                    Stroke::new(1.0_f32, pal.border),
                                    StrokeKind::Inside,
                                );
                                let icon_bg = Rect::from_min_size(
                                    Pos2::new(card.left() + 16.0, card.top() + 16.0),
                                    Vec2::splat(34.0),
                                );
                                ui.painter().rect_filled(
                                    icon_bg,
                                    CornerRadius::same(10),
                                    pal.muted,
                                );
                                icons::paint(
                                    ui.painter(),
                                    icon_bg.shrink(8.0),
                                    skill.icon,
                                    pal.fg,
                                    1.5,
                                );
                                ui.painter().text(
                                    Pos2::new(icon_bg.right() + 10.0, card.top() + 27.0),
                                    Align2::LEFT_CENTER,
                                    skill.title,
                                    theme::bold_font(14.0),
                                    pal.fg,
                                );
                                ui.painter().text(
                                    Pos2::new(card.right() - 16.0, card.top() + 27.0),
                                    Align2::RIGHT_CENTER,
                                    skill.tag,
                                    theme::font(10.8),
                                    pal.muted_fg,
                                );
                                let desc_galley = ui.painter().layout(
                                    skill.desc.to_owned(),
                                    theme::font(12.3),
                                    pal.muted_fg,
                                    card_w - 32.0,
                                );
                                ui.painter().galley(
                                    Pos2::new(card.left() + 16.0, card.top() + 62.0),
                                    desc_galley,
                                    pal.muted_fg,
                                );
                                if hovered {
                                    let (r, _) = ui.allocate_exact_size(Vec2::ZERO, Sense::hover());
                                    let _ = r;
                                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                }
                                if resp.clicked() {
                                    app.navigate(Page::Home);
                                    app.composer = skill.prompt.to_string();
                                    app.focus_composer = true;
                                    app.starter_open = None;
                                    app.toast("提示词已填入输入框，可修改后发送", false);
                                }
                            }
                        });
                        ui.add_space(gap);
                    }
                    ui.add_space(24.0);
                });
            });
        });
}

// ---------------------------------------------------------------------------
// Team page
// ---------------------------------------------------------------------------

pub fn draw_team(app: &mut OpenLabApp, ui: &mut Ui, rect: Rect, pal: &Palette) {
    let mut child = page_scroll_child(ui, rect);
    ScrollArea::vertical()
        .id_salt("team_scroll")
        .auto_shrink([false, false])
        .show(&mut child, |ui| {
            ui.add_space(20.0);
            let col_w = 760.0_f32.min((rect.width() - 48.0).max(360.0));
            let pad_x = ((rect.width() - col_w) * 0.5).max(20.0);
            ui.horizontal(|ui| {
                ui.add_space(pad_x);
                ui.vertical(|ui| {
                    ui.set_width(col_w);
                    ui.label(
                        RichText::new("团队")
                            .font(theme::bold_font(24.0))
                            .color(pal.fg),
                    );
                    ui.label(
                        RichText::new("当前是本地单用户模式：不需要账号，也没有云端团队空间。")
                            .font(theme::font(13.0))
                            .color(pal.muted_fg),
                    );
                    ui.add_space(14.0);
                    card_frame(pal).show(ui, |ui| {
                        ui.set_width((ui.available_width() - 4.0).max(280.0));
                        ui.horizontal(|ui| {
                            let (avatar, _) = ui.allocate_exact_size(Vec2::splat(52.0), Sense::hover());
                            ui.painter().circle_filled(avatar.center(), 26.0, pal.primary);
                            let initial = app
                                .config
                                .display_name
                                .chars()
                                .next()
                                .map(|c| c.to_uppercase().to_string())
                                .unwrap_or_else(|| "L".into());
                            ui.painter().text(
                                avatar.center(),
                                Align2::CENTER_CENTER,
                                initial,
                                theme::bold_font(20.0),
                                pal.primary_fg,
                            );
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(&app.config.display_name)
                                        .font(theme::bold_font(16.0))
                                        .color(pal.fg),
                                );
                                ui.label(
                                    RichText::new("本地用户 · 管理员 · 无需登录")
                                        .font(theme::font(12.0))
                                        .color(pal.muted_fg),
                                );
                            });
                        });
                        ui.add_space(12.0);
                        ui.label(
                            RichText::new("显示名称")
                                .font(theme::font(12.0))
                                .color(pal.muted_fg),
                        );
                        ui.horizontal(|ui| {
                            ui::text_field(
                                ui,
                                pal,
                                &mut app.config.display_name,
                                "本地用户",
                                220.0,
                                34.0,
                                false,
                                false,
                                "team_display_name",
                            );
                            if ui::solid_button(ui, pal, "保存", 76.0, 34.0, true).clicked() {
                                if app.config.display_name.trim().is_empty() {
                                    app.config.display_name = "本地用户".into();
                                }
                                app.config.save();
                                app.toast("显示名称已保存", false);
                            }
                        });
                    });
                    ui.add_space(12.0);
                    card_frame(pal).show(ui, |ui| {
                        ui.set_width((ui.available_width() - 4.0).max(280.0));
                        ui.label(
                            RichText::new("为什么没有登录？")
                                .font(theme::bold_font(14.0))
                                .color(pal.fg),
                        );
                        ui.add_space(4.0);
                        for line in [
                            "原应用需要手机号/密码登录并注册设备，再由云端或本地守护进程执行任务。",
                            "这个开源复刻把登录墙拿掉：打开即进入工作台，直接连接你配置的模型端点。",
                            "所有对话记录、设置和图片保存在当前电脑；换电脑时可复制数据目录。",
                            "首版不包含多人在线协作、共享团队空间与云端计费。",
                        ] {
                            ui.horizontal_top(|ui| {
                                let (r, _) = ui.allocate_exact_size(Vec2::new(14.0, 20.0), Sense::hover());
                                ui.painter().circle_filled(
                                    Pos2::new(r.left() + 5.0, r.center().y),
                                    2.0,
                                    pal.muted_fg,
                                );
                                ui.label(
                                    RichText::new(line)
                                        .font(theme::font(12.3))
                                        .color(pal.muted_fg),
                                );
                            });
                        }
                    });
                    ui.add_space(24.0);
                });
            });
        });
}

// ---------------------------------------------------------------------------
// Lab page
// ---------------------------------------------------------------------------

pub fn draw_lab(app: &mut OpenLabApp, ui: &mut Ui, rect: Rect, pal: &Palette) {
    let mut child = page_scroll_child(ui, rect);
    ScrollArea::vertical()
        .id_salt("lab_scroll")
        .auto_shrink([false, false])
        .show(&mut child, |ui| {
            ui.add_space(20.0);
            let col_w = 820.0_f32.min((rect.width() - 48.0).max(360.0));
            let pad_x = ((rect.width() - col_w) * 0.5).max(20.0);
            ui.horizontal(|ui| {
                ui.add_space(pad_x);
                ui.vertical(|ui| {
                    ui.set_width(col_w);
                    ui.label(
                        RichText::new("实验室")
                            .font(theme::bold_font(24.0))
                            .color(pal.fg),
                    );
                    ui.label(
                        RichText::new("接口、离线能力与本地存储的运行状态。")
                            .font(theme::font(13.0))
                            .color(pal.muted_fg),
                    );
                    ui.add_space(14.0);
                    let gap = 12.0;
                    let tile_w = (col_w - gap) * 0.5;
                    let tiles: [(&str, String, Icon); 6] = [
                        (
                            "接口协议",
                            "OpenAI Chat Completions\nSSE 流式输出".into(),
                            Icon::Globe,
                        ),
                        ("登录要求", "无账号 · 无设备注册".into(), Icon::Shield),
                        (
                            "当前模型",
                            format!(
                                "{} · {}\n{} · {}",
                                app.config.model(),
                                Preset::from_key(&app.config.provider).label(),
                                mode_label(&app.config.mode),
                                context_label(&app.config.context)
                            ),
                            Icon::Cube,
                        ),
                        (
                            "服务地址",
                            config::normalize_base_url(&app.config.base_url),
                            Icon::Server,
                        ),
                        (
                            "本地数据",
                            format!(
                                "{}\n{} 个任务 · {} 张图片",
                                config::data_dir().to_string_lossy(),
                                app.store.conversations.len(),
                                app.images.len()
                            ),
                            Icon::Database,
                        ),
                        (
                            "版本",
                            format!("{APP_NAME} v{APP_VERSION}\nRust + egui 桌面应用"),
                            Icon::Info,
                        ),
                    ];
                    for chunk in tiles.chunks(2) {
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            for (title, value, icon) in chunk {
                                let card_h = 104.0;
                                Frame::new()
                                    .fill(pal.card)
                                    .stroke(Stroke::new(1.0_f32, pal.border))
                                    .corner_radius(CornerRadius::same(14))
                                    .inner_margin(Margin::symmetric(14, 12))
                                    .show(ui, |ui| {
                                        ui.set_width(tile_w - 30.0);
                                        ui.set_height(card_h - 24.0);
                                        ui.horizontal(|ui| {
                                            let (r, _) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::hover());
                                            ui.painter().rect_filled(r, CornerRadius::same(8), pal.muted);
                                            icons::paint(ui.painter(), r.shrink(7.0), *icon, pal.fg, 1.45);
                                            ui.label(
                                                RichText::new(*title)
                                                    .font(theme::font(12.0))
                                                    .color(pal.muted_fg),
                                            );
                                        });
                                        ui.add_space(4.0);
                                        let g = ui.painter().layout(
                                            value.clone(),
                                            theme::font(12.5),
                                            pal.fg,
                                            tile_w - 34.0,
                                        );
                                        ui.painter().galley(
                                            Pos2::new(ui.cursor().left(), ui.cursor().top()),
                                            g,
                                            pal.fg,
                                        );
                                    });
                            }
                        });
                        ui.add_space(gap);
                    }
                    ui.add_space(4.0);
                    card_frame(pal).show(ui, |ui| {
                        ui.set_width((ui.available_width() - 4.0).max(280.0));
                        ui.label(
                            RichText::new("连接自检")
                                .font(theme::bold_font(14.0))
                                .color(pal.fg),
                        );
                        ui.label(
                            RichText::new("点击按钮会请求当前服务地址的 /models 接口，验证网络、地址与密钥是否可用。")
                                .font(theme::font(12.2))
                                .color(pal.muted_fg),
                        );
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            if ui::subtle_button(ui, pal, "测试当前端点", 118.0, 30.0, !app.pending_fetch_models).clicked() {
                                app.pending_fetch_models = true;
                                app.settings_test = Some(TestState::Testing);
                                llm::spawn_fetch_models(
                                    app.ctx.clone(),
                                    app.tx.clone(),
                                    config::normalize_base_url(&app.config.base_url),
                                    app.config.api_key.clone(),
                                );
                            }
                            if ui::subtle_button(ui, pal, "打开模型设置", 108.0, 30.0, true).clicked() {
                                app.open_settings(SettingsTab::Models);
                            }
                            if app.settings_test.is_some() {
                                ui.label(
                                    RichText::new(match &app.settings_test {
                                        Some(TestState::Testing) => "检测中…".into(),
                                        Some(TestState::Ok(m)) => format!("✓ {m}"),
                                        Some(TestState::Err(e)) => format!("✕ {e}"),
                                        None => String::new(),
                                    })
                                    .font(theme::font(12.0))
                                    .color(match &app.settings_test {
                                        Some(TestState::Ok(_)) => pal.green,
                                        Some(TestState::Err(_)) => pal.danger,
                                        _ => pal.muted_fg,
                                    }),
                                );
                            }
                        });
                    });
                    ui.add_space(24.0);
                });
            });
        });
}

// ---------------------------------------------------------------------------
// Starter detail content
// ---------------------------------------------------------------------------

struct Example {
    title: &'static str,
    tag: &'static str,
    summary: &'static str,
    prompt: &'static str,
    icon: Icon,
    colors: (Color32, Color32),
}

const EXAMPLES: [Example; 6] = [
    Example {
        title: "文献综述",
        tag: "RESEARCH",
        summary: "围绕一个方向梳理代表性工作、方法、争议与未来问题",
        prompt: "帮我围绕「大模型辅助科学发现」做一份文献综述：梳理近三年代表性工作、主要方法、争议与未来方向，并给出可追溯的引用。",
        icon: Icon::FileText,
        colors: (Color32::from_rgb(0xE8, 0xEE, 0xF5), Color32::from_rgb(0xC7, 0xD5, 0xE8)),
    },
    Example {
        title: "论文复现",
        tag: "REPLICATION",
        summary: "拆解方法、数据、超参数与实验设置，列出复现步骤",
        prompt: "请拆解这篇论文的方法与实验设置，给出复现步骤、所需数据、关键超参数和常见失败点。",
        icon: Icon::Flask,
        colors: (Color32::from_rgb(0xE6, 0xF1, 0xEC), Color32::from_rgb(0xC3, 0xDD, 0xD0)),
    },
    Example {
        title: "数据分析",
        tag: "DATA",
        summary: "从数据清洗到统计检验和可视化，明确每一步假设",
        prompt: "我有一份实验数据，请帮我制定分析计划：数据清洗、探索性分析、统计检验与可视化，并解释每一步的假设。",
        icon: Icon::Database,
        colors: (Color32::from_rgb(0xF5, 0xEE, 0xE4), Color32::from_rgb(0xE4, 0xD2, 0xB8)),
    },
    Example {
        title: "临床研究",
        tag: "CLINICAL",
        summary: "设计观察研究方案，包含终点、样本量与偏倚控制",
        prompt: "设计一个临床观察研究方案：研究问题、纳入排除标准、样本量估算思路、主要终点与偏倚控制。",
        icon: Icon::Shield,
        colors: (Color32::from_rgb(0xF3, 0xE9, 0xED), Color32::from_rgb(0xE3, 0xC7, 0xD2)),
    },
    Example {
        title: "论文幻灯片",
        tag: "SLIDES",
        summary: "把研究内容整理成 10 页汇报大纲与讲述逻辑",
        prompt: "把这份研究整理成 10 页学术汇报幻灯片大纲，每页给出标题、要点和讲述逻辑。",
        icon: Icon::Monitor,
        colors: (Color32::from_rgb(0xF0, 0xE9, 0xF7), Color32::from_rgb(0xD6, 0xC5, 0xE8)),
    },
    Example {
        title: "开源评估",
        tag: "OSS",
        summary: "评估许可证、依赖、离线能力与内网部署风险",
        prompt: "评估这个开源项目是否适合内网部署：许可证、依赖、模型接入方式、离线能力与安全风险。",
        icon: Icon::Cube,
        colors: (Color32::from_rgb(0xED, 0xEF, 0xF7), Color32::from_rgb(0xC9, 0xCE, 0xE8)),
    },
];

pub fn draw_research_examples(app: &mut OpenLabApp, ui: &mut Ui, pal: &Palette) {
    let avail = ui.available_width();
    let cols = if avail >= 620.0 { 3 } else { 2 };
    let gap = 12.0;
    let card_w = (avail - gap * (cols as f32 - 1.0)) / cols as f32;
    let card_h = 176.0;
    let mut chosen: Option<&'static str> = None;
    for chunk in EXAMPLES.chunks(cols) {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for ex in chunk {
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(card_w, card_h), Sense::click());
                let hovered = resp.hovered();
                // thumbnail
                let thumb = Rect::from_min_size(
                    Pos2::new(rect.left(), rect.top()),
                    Vec2::new(card_w, 100.0),
                );
                let (c1, c2) = if pal.dark {
                    (
                        Color32::from_rgb(0x32, 0x36, 0x3E),
                        Color32::from_rgb(0x4A, 0x4F, 0x5A),
                    )
                } else {
                    ex.colors
                };
                ui.painter().rect_filled(thumb, CornerRadius::same(10), c1);
                // Rounded decorative shapes stay inside the thumbnail bounds.
                let deco1 = Pos2::new(thumb.right() - 34.0, thumb.bottom() - 30.0);
                let deco2 = Pos2::new(thumb.right() - 8.0, thumb.top() + 22.0);
                ui.painter().circle_filled(deco1, 28.0, c2);
                ui.painter().circle_filled(deco2, 22.0, c2);
                ui.painter().circle_stroke(
                    deco1,
                    28.0,
                    Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 120)),
                );
                let glyph_color = if pal.dark {
                    pal.muted_fg
                } else {
                    Color32::from_rgb(0x3B, 0x47, 0x57)
                };
                let glyph = Rect::from_min_size(
                    Pos2::new(thumb.left() + 14.0, thumb.center().y - 18.0),
                    Vec2::splat(32.0),
                );
                icons::paint(ui.painter(), glyph, ex.icon, glyph_color, 1.55);
                for i in 0..3 {
                    let y = thumb.bottom() - 18.0 - i as f32 * 7.0;
                    let w = thumb.width() * (0.34 - i as f32 * 0.07);
                    ui.painter().line_segment(
                        [
                            Pos2::new(thumb.left() + 14.0, y),
                            Pos2::new(thumb.left() + 14.0 + w, y),
                        ],
                        Stroke::new(1.0_f32, glyph_color.gamma_multiply(0.55)),
                    );
                }
                if hovered {
                    ui.painter().rect_stroke(
                        thumb,
                        CornerRadius::same(10),
                        Stroke::new(1.2_f32, pal.fg.gamma_multiply(0.35)),
                        StrokeKind::Inside,
                    );
                }
                let title_font = theme::bold_font(13.5);
                let title = fit_text(ui.painter(), ex.title, title_font.clone(), card_w - 70.0);
                ui.painter().text(
                    Pos2::new(rect.left() + 2.0, rect.top() + 118.0),
                    Align2::LEFT_CENTER,
                    title,
                    title_font,
                    pal.fg,
                );
                ui.painter().text(
                    Pos2::new(rect.right() - 2.0, rect.top() + 118.0),
                    Align2::RIGHT_CENTER,
                    ex.tag,
                    theme::font(9.8),
                    pal.muted_fg,
                );
                let galley = ui.painter().layout(
                    ex.summary.to_owned(),
                    theme::font(11.8),
                    pal.muted_fg,
                    card_w - 4.0,
                );
                ui.painter().galley(
                    Pos2::new(rect.left() + 2.0, rect.top() + 130.0),
                    galley,
                    pal.muted_fg,
                );
                if hovered {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if resp.clicked() {
                    chosen = Some(ex.prompt);
                }
            }
        });
        ui.add_space(gap);
    }
    if let Some(prompt) = chosen {
        app.composer = prompt.to_string();
        app.starter_open = None;
        app.focus_composer = true;
        app.toast("示例提示词已填入输入框，可修改后发送", false);
    }
}

pub fn draw_guides(app: &mut OpenLabApp, ui: &mut Ui, pal: &Palette) {
    ui.label(
        RichText::new("常见操作")
            .font(theme::font(12.5))
            .color(pal.muted_fg),
    );
    ui.add_space(6.0);
    let rows: [(&str, &str, Icon, &str); 4] = [
        (
            "连接外部模型",
            "在设置里选择预设或填写服务地址、API Key 与模型列表；本地模型可留空密钥。",
            Icon::Cube,
            "打开模型设置",
        ),
        (
            "切换模型与模式",
            "快速只聊天；单体可用 /任务 执行；委派和集群分别按顺序或并行分节写作。用 /记住 加偏好，/记忆 查看，/忘记 清空。",
            Icon::Sliders,
            "打开模型设置",
        ),
        (
            "使用工作目录与附件",
            "拖入材料后输入“生成 Word 报告”，选择新的 .docx 路径。工作目录仅用于另存定位。",
            Icon::Folder,
            "选择文件夹",
        ),
        (
            "生成图片",
            "连接支持图像接口的服务后，在「图像生成」页输入描述即可生成并保存在本地。",
            Icon::Image,
            "打开图像生成",
        ),
    ];
    for (title, desc, icon, action) in rows {
        let (card, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 84.0), Sense::hover());
        ui.painter().rect_filled(card, CornerRadius::same(14), pal.card);
        ui.painter().rect_stroke(
            card,
            CornerRadius::same(14),
            Stroke::new(1.0_f32, pal.border),
            StrokeKind::Inside,
        );
        let icon_bg = Rect::from_center_size(
            Pos2::new(card.left() + 34.0, card.center().y),
            Vec2::splat(36.0),
        );
        ui.painter().rect_filled(icon_bg, CornerRadius::same(10), pal.muted);
        icons::paint(ui.painter(), icon_bg.shrink(9.0), icon, pal.fg, 1.5);
        ui.painter().text(
            Pos2::new(card.left() + 64.0, card.top() + 24.0),
            Align2::LEFT_CENTER,
            title,
            theme::bold_font(13.5),
            pal.fg,
        );
        let galley = ui.painter().layout(
            desc.to_owned(),
            theme::font(12.0),
            pal.muted_fg,
            card.width() - 220.0,
        );
        ui.painter().galley(
            Pos2::new(card.left() + 64.0, card.top() + 38.0),
            galley,
            pal.muted_fg,
        );
        let btn_rect = Rect::from_min_size(
            Pos2::new(card.right() - 138.0, card.center().y - 15.0),
            Vec2::new(122.0, 30.0),
        );
        let btn = ui.interact(
            btn_rect,
            ui.id().with(("guide_btn", title)),
            Sense::click(),
        );
        ui.painter().rect_filled(
            btn_rect,
            CornerRadius::same(8),
            if btn.hovered() { pal.hover } else { pal.card },
        );
        ui.painter().rect_stroke(
            btn_rect,
            CornerRadius::same(8),
            Stroke::new(1.0_f32, pal.border),
            StrokeKind::Inside,
        );
        ui.painter().text(
            btn_rect.center(),
            Align2::CENTER_CENTER,
            action,
            theme::font(12.0),
            pal.fg,
        );
        if btn.clicked() {
            match action {
                "打开模型设置" => app.open_settings(SettingsTab::Models),
                "选择文件夹" => {
                    if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                        app.config.workspace = Some(folder.to_string_lossy().to_string());
                        app.config.save();
                        app.toast("已设置工作目录", false);
                    }
                }
                "打开图像生成" => app.navigate(Page::Images),
                _ => {}
            }
        }
        ui.add_space(10.0);
    }
}

pub fn draw_handoff(app: &mut OpenLabApp, ui: &mut Ui, pal: &Palette) {
    let rows: [(&str, &str, Icon, &str, bool); 3] = [
        (
            "本地项目文件夹",
            "选一个课题目录，在当前电脑上继续；目录路径会作为模型上下文。",
            Icon::Folder,
            "选择文件夹",
            true,
        ),
        (
            "远程服务器",
            "经 SSH 接入组里的服务器或超算。开源首版暂未接入 SSH 执行，可在 Hosts 页查看内网模型端点。",
            Icon::Server,
            "后续版本",
            false,
        ),
        (
            "Git 仓库",
            "克隆代码库并通读代码；把仓库地址补充到提示词里即可开始。",
            Icon::Globe,
            "使用示例",
            true,
        ),
    ];
    for (title, desc, icon, action, enabled) in rows {
        let (card, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 88.0), Sense::hover());
        ui.painter().rect_filled(card, CornerRadius::same(14), pal.card);
        ui.painter().rect_stroke(
            card,
            CornerRadius::same(14),
            Stroke::new(1.0_f32, pal.border),
            StrokeKind::Inside,
        );
        let icon_bg = Rect::from_center_size(
            Pos2::new(card.left() + 34.0, card.center().y),
            Vec2::splat(36.0),
        );
        ui.painter().rect_filled(
            icon_bg,
            CornerRadius::same(10),
            if enabled { pal.muted } else { pal.card_alt },
        );
        icons::paint(
            ui.painter(),
            icon_bg.shrink(9.0),
            icon,
            if enabled { pal.fg } else { pal.muted_fg },
            1.5,
        );
        ui.painter().text(
            Pos2::new(card.left() + 64.0, card.top() + 25.0),
            Align2::LEFT_CENTER,
            title,
            theme::bold_font(13.5),
            if enabled { pal.fg } else { pal.muted_fg },
        );
        let galley = ui.painter().layout(
            desc.to_owned(),
            theme::font(12.0),
            pal.muted_fg,
            card.width() - 220.0,
        );
        ui.painter().galley(
            Pos2::new(card.left() + 64.0, card.top() + 40.0),
            galley,
            pal.muted_fg,
        );
        let btn_rect = Rect::from_min_size(
            Pos2::new(card.right() - 138.0, card.center().y - 15.0),
            Vec2::new(122.0, 30.0),
        );
        let btn = ui.interact(
            btn_rect,
            ui.id().with(("handoff_btn", title)),
            if enabled { Sense::click() } else { Sense::hover() },
        );
        ui.painter().rect_filled(
            btn_rect,
            CornerRadius::same(8),
            if btn.hovered() && enabled { pal.hover } else { pal.card },
        );
        ui.painter().rect_stroke(
            btn_rect,
            CornerRadius::same(8),
            Stroke::new(1.0_f32, pal.border),
            StrokeKind::Inside,
        );
        ui.painter().text(
            btn_rect.center(),
            Align2::CENTER_CENTER,
            action,
            theme::font(12.0),
            if enabled { pal.fg } else { pal.muted_fg },
        );
        if btn.clicked() && enabled {
            match title {
                "本地项目文件夹" => {
                    if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                        app.config.workspace = Some(folder.to_string_lossy().to_string());
                        app.config.save();
                        app.toast("已设置工作目录", false);
                    }
                }
                "Git 仓库" => {
                    app.composer = "克隆这个 Git 仓库并通读代码，告诉我项目结构、怎么运行，以及目前还有哪些待办：".into();
                    app.starter_open = None;
                    app.focus_composer = true;
                }
                _ => {}
            }
        }
        ui.add_space(10.0);
    }
    ui.add_space(6.0);
    ui.label(
        RichText::new("首版聚焦本地对话工作台；云端主机、SSH 终端与守护进程代理能力不在本版本范围内。")
            .font(theme::font(11.8))
            .color(pal.muted_fg),
    );
}

// ---------------------------------------------------------------------------
// Conversation info panel
// ---------------------------------------------------------------------------

pub fn draw_info_panel(app: &mut OpenLabApp, ui: &mut Ui, pal: &Palette, conv: &crate::storage::Conversation) {
    ui.label(
        RichText::new("任务信息")
            .font(theme::bold_font(14.0))
            .color(pal.fg),
    );
    ui.add_space(8.0);
    let rows: [(&str, String); 7] = [
        ("模型", if conv.model.is_empty() { app.config.model().to_string() } else { conv.model.clone() }),
        ("模式", format!("{} · {}", mode_label(&app.config.mode), effort_label(&app.config.effort))),
        ("上下文档位", context_label(&app.config.context).to_string()),
        ("消息数量", format!("{} 条", conv.messages.len())),
        ("工作目录", app.config.workspace.clone().unwrap_or_else(|| "未设置".into())),
        ("创建时间", format_datetime(conv.created_at)),
        ("更新时间", format_datetime(conv.updated_at)),
    ];
    for (label, value) in rows {
        ui.label(
            RichText::new(label)
                .font(theme::font(11.0))
                .color(pal.muted_fg),
        );
        let g = ui
            .painter()
            .layout(value, theme::font(12.5), pal.fg, ui.available_width());
        let h = g.size().y;
        let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), h.max(16.0)), Sense::hover());
        ui.painter().galley(Pos2::new(r.left(), r.top()), g, pal.fg);
        ui.add_space(4.0);
    }
    ui.add_space(6.0);
    ui::divider(ui, pal);
    ui.add_space(8.0);
    if ui::subtle_button(ui, pal, "在新任务中继续", ui.available_width(), 32.0, true).clicked() {
        app.navigate(Page::Home);
        app.composer = conv
            .last_user_prompt()
            .map(|s| format!("继续上面的任务：{s}"))
            .unwrap_or_default();
        app.focus_composer = true;
    }
    ui.add_space(6.0);
    if ui::subtle_button(ui, pal, "查看全部任务", ui.available_width(), 32.0, true).clicked() {
        app.navigate(Page::Home);
    }
    ui.add_space(6.0);
    if ui::subtle_button(ui, pal, "删除这个任务…", ui.available_width(), 32.0, true).clicked() {
        app.confirm_delete = Some(conv.id.clone());
    }
    ui.add_space(10.0);
    ui.label(
        RichText::new("提示：模型、模式和档位可在输入框的模型菜单里快速切换。")
            .font(theme::font(11.2))
            .color(pal.muted_fg),
    );
}
