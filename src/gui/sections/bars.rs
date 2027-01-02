use eframe::egui::{self, Align, Layout, Ui};

use crate::{RustyAutoClickerApp, types::AppMode};

impl RustyAutoClickerApp {
    pub fn show_topbar(&mut self, ui: &mut Ui) {
        egui::Panel::top("top_panel").show(ui, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                ui.add_enabled_ui(!self.is_autoclicking() && !self.is_holding(), |ui| {
                    if ui.button("⌨ Hotkeys").clicked() {
                        self.hotkey_window_open = true;
                    }
                    if ui.button("⚙ Options").clicked() {
                        self.options_window_open = true;
                        self.confirming_reset = false;
                    }
                });

                // From the right, so the first one added is the last one on screen
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    self.disable_if_busy(ui);
                    ui.selectable_value(&mut self.app_mode, AppMode::Humanlike, "😆 Humanlike")
                        .on_hover_text("Autoclick emulating human clicking");
                    ui.selectable_value(&mut self.app_mode, AppMode::Bot, "🖥 Bot")
                        .on_hover_text("Autoclick as fast as possible");
                });
            });
        });
    }

    pub fn show_bottombar(&self, ui: &mut Ui) {
        egui::Panel::bottom("bottom_panel").show(ui, |ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.hyperlink_to(
                    concat!("rusty-autoclicker v", env!("CARGO_PKG_VERSION")),
                    env!("CARGO_PKG_REPOSITORY"),
                );
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    if self.settings.show_info {
                        // Cut off where the link starts, when many keys are pressed
                        ui.add(egui::Label::new(self.device_info()).truncate());
                    }
                });
            });
        });
    }

    /// All there is of the window while it follows the mouse to set the coordinates.
    pub fn show_coords_bar(&self, ui: &mut Ui) {
        egui::CentralPanel::default().show(ui, |ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.strong(format!("{}, {}", self.click_x_str, self.click_y_str));
                ui.separator();
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let help = format!("Click or {} sets, Escape cancels", self.key_set_coord);
                    ui.add(egui::Label::new(help).truncate());
                });
            });
        });
    }

    /// Where the mouse is, and the mouse buttons and keys that are pressed.
    fn device_info(&self) -> String {
        let (x, y) = self.status.mouse.coords;
        let mut info = format!("Mouse {x}, {y} ");
        let is_x11 = cfg!(target_os = "linux"); // it numbers the buttons differently
        let buttons = self.status.mouse.button_pressed.iter().enumerate().skip(1);
        for (number, _) in buttons.filter(|(_, pressed)| **pressed) {
            info += &match number {
                1 => " Left".to_owned(),
                2 if is_x11 => " Middle".to_owned(),
                3 if is_x11 => " Right".to_owned(),
                2 => " Right".to_owned(),
                3 => " Middle".to_owned(),
                number => format!(" {number}"),
            };
        }
        for key in &self.status.keys {
            info += &format!(" {key}");
        }
        info
    }
}
