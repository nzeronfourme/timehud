#![cfg_attr(all(not(debug_assertions), windows), windows_subsystem = "windows")]

mod app;
mod audio;
mod i18n;
mod ntp;
mod panels;
mod settings;
mod theme;
mod timefmt;
mod win;

use std::sync::Arc;

use eframe::egui;

fn main() -> eframe::Result<()> {
    win::set_app_user_model_id();
    if !win::ensure_single_instance() {
        std::process::exit(0);
    }

    let settings = settings::Settings::load();

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("TimeHUD")
        .with_app_id("timehud")
        .with_decorations(false)
        .with_taskbar(false)
        .with_transparent(true)
        .with_resizable(true)
        .with_inner_size([340.0, 160.0])
        .with_min_inner_size([app::MIN_W, app::MIN_H])
        .with_window_level(if settings.always_on_top {
            egui::WindowLevel::AlwaysOnTop
        } else {
            egui::WindowLevel::Normal
        })
        .with_icon(Arc::new(app::app_icon()));

    if let Some([x, y]) = settings.pos {
        viewport = viewport.with_position([x, y]);
    }
    if let Some([w, h]) = settings.size {
        viewport = viewport.with_inner_size([w.max(app::MIN_W), h.max(app::MIN_H)]);
    }

    let options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Glow,
        vsync: true,
        ..Default::default()
    };

    eframe::run_native(
        "TimeHUD",
        options,
        Box::new(|cc| Ok(Box::new(app::TimeHudApp::new(cc)))),
    )
}
