#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod config;
mod documents;
mod harness;
mod icons;
mod llm;
mod markdown;
mod mirror;
mod pages;
mod storage;
mod theme;
mod ui;

use config::APP_NAME;
use std::path::PathBuf;

fn parse_screenshot_arg() -> Option<PathBuf> {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--screenshot" {
            return args.next().map(PathBuf::from);
        }
        if let Some(rest) = arg.strip_prefix("--screenshot=") {
            if !rest.is_empty() {
                return Some(PathBuf::from(rest));
            }
        }
    }
    None
}

fn main() -> eframe::Result<()> {
    let screenshot_path = parse_screenshot_arg();
    let screenshot_mode = screenshot_path.is_some();
    let mirror = if screenshot_mode {
        None
    } else {
        mirror::listener().map_err(|e| eframe::Error::AppCreation(Box::new(e)))?
    };

    let mut viewport = egui::ViewportBuilder::default()
        .with_title(format!("{APP_NAME} — 本地科研助手"))
        .with_inner_size([1280.0, 800.0])
        .with_min_inner_size([960.0, 640.0])
        .with_app_id("openlab");

    if mirror.is_some() {
        viewport = viewport
            .with_title("OpenLab — 本机网页映射")
            .with_active(false);
    }
    if screenshot_mode {
        // Open without stealing focus so checks stay unobtrusive. On Windows
        // keep the window behind other windows; it still repaints because we
        // explicitly request repaints until the frame is captured.
        viewport = viewport.with_active(false);
        #[cfg(target_os = "windows")]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }

    #[allow(unused_mut)]
    let mut native_options = eframe::NativeOptions {
        viewport,
        vsync: !screenshot_mode,
        ..Default::default()
    };

    #[cfg(target_os = "macos")]
    if screenshot_mode {
        native_options.event_loop_builder = Some(Box::new(|builder| {
            use winit::platform::macos::EventLoopBuilderExtMacOS;
            builder.with_activate_ignoring_other_apps(false);
        }));
    }

    let path = screenshot_path.clone();
    eframe::run_native(
        APP_NAME,
        native_options,
        Box::new(move |cc| {
            let mut app = app::OpenLabApp::new(cc, path);
            if let Some(socket) = mirror {
                app.mirror = Some(mirror::Mirror::start(socket, cc.egui_ctx.clone())?);
                app.focus_composer = true;
            }
            Ok(Box::new(app))
        }),
    )
}
