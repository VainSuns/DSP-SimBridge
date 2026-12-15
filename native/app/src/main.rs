#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod app;
mod app_icon;
mod ccs;
mod chrome;
mod demo;
mod devices;
mod dialogs;
mod file_picker;
mod generation;
mod interface;
mod matlab;
mod messages;
mod model;
mod navigation;
mod output;
mod pages;
mod project_edit;
mod project_file;
mod project_paths;
mod session;
mod sources;

const APP_NAME: &str = env!("PIL_WORKBENCH_APP_NAME");

fn main() -> eframe::Result {
    eframe::run_native(
        APP_NAME,
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_icon(app_icon::window_icon())
                .with_inner_size([1280.0, 820.0])
                .with_min_inner_size([900.0, 600.0]),
            ..Default::default()
        },
        Box::new(|cc| {
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            let owner = cc
                .window_handle()
                .ok()
                .and_then(|handle| match handle.as_raw() {
                    RawWindowHandle::Win32(handle) => Some(handle.hwnd.get()),
                    _ => None,
                })
                .unwrap_or(0);
            #[cfg(windows)]
            if owner != 0 {
                if let Err(error) = simbridge_ui::window::install_dark(owner) {
                    eprintln!("Native title bar refresh failed: {error}");
                }
                app_icon::install_taskbar_icon(owner);
            }
            simbridge_ui::theme::install(&cc.egui_ctx);
            cc.egui_ctx
                .send_viewport_cmd(egui::ViewportCommand::SetTheme(egui::SystemTheme::Dark));
            Ok(Box::new(app::SimBridgeApp::new(owner)))
        }),
    )
}
