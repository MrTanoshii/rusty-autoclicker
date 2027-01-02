#![forbid(unsafe_code)]
#![cfg_attr(not(debug_assertions), deny(warnings))] // Forbid warnings in release builds
#![warn(clippy::all, rust_2018_idioms)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")] //Hide console window in release builds on Windows, this blocks stdout.

use eframe::egui;

mod app;
mod defines;
mod gui;
mod humanlike;
mod keys;
mod settings;
mod types;
mod utils;

use crate::{
    app::RustyAutoClickerApp,
    defines::{APP_ID, APP_NAME, WINDOW_HEIGHT, WINDOW_WIDTH},
    utils::{load_icon, release_pressed},
};

// When compiling natively
#[cfg(not(target_arch = "wasm32"))]
fn main() {
    use eframe::{
        egui::ViewportBuilder,
        egui_wgpu::{SurfaceConfig, WgpuConfiguration},
    };

    // A panic hook runs even with `panic = "abort"`, unlike `Drop`
    let report_panic = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        release_pressed();
        report_panic(info);
    }));

    let native_options = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        // Clicks are sent from the frame loop, so its rate matters more than the
        // display latency that eframe optimizes for by default
        wgpu_options: WgpuConfiguration::default()
            .with_surface_config(SurfaceConfig::HIGH_THROUGHPUT),
        viewport: ViewportBuilder::default()
            .with_app_id(APP_ID)
            .with_decorations(true)
            .with_inner_size(egui::vec2(WINDOW_WIDTH, WINDOW_HEIGHT))
            .with_resizable(true)
            .with_icon(load_icon()),
        persist_window: false, // see the header of `settings.rs`
        ..Default::default()
    };

    if let Err(e) = eframe::run_native(
        &format!("{} v{}", APP_NAME, env!("CARGO_PKG_VERSION")),
        native_options,
        Box::new(|cc| {
            cc.egui_ctx.set_visuals(egui::Visuals::dark());
            Ok(Box::new(RustyAutoClickerApp::new(cc)))
        }),
    ) {
        native_dialog::DialogBuilder::message()
            .set_level(native_dialog::MessageLevel::Error)
            .set_title("Failed to Initialize Graphics")
            .set_text(format!(
                "{e}\n\n\
                Rusty AutoClicker could not start due to a graphics initialization error.\n\n\
                Please ensure your system has a compatible graphics driver installed and supports Vulkan, Metal or DirectX 12.\n\n\
                If the problem persists, try updating your graphics drivers or running the application on a different machine.")
            )
            .alert()
            .show()
            .unwrap();
    };
}
