use device_query::{Keycode, MouseState};
use eframe::egui;

use crate::{RustyAutoClickerApp, app::Devices, types::InteractionMode};

mod bars;
mod buttons;
mod click_config;

impl RustyAutoClickerApp {
    /// Shown instead of everything else while the system refuses access to the mouse and keyboard.
    pub fn show_access_refused(&mut self, ui: &mut egui::Ui) {
        let text = if cfg!(target_os = "macos") {
            "Rusty AutoClicker needs your permission to read hotkeys and to click.\n\n\
             In System Settings > Privacy & Security, allow it under both \
             Accessibility and Input Monitoring.\n\n\
             Then check again. If it is still refused, restart the app."
        } else {
            "Rusty AutoClicker can't reach the mouse and keyboard: no X11 display was found."
        };
        egui::CentralPanel::default().show(ui, |ui| {
            ui.add_space(20.0);
            ui.label(text);
            ui.add_space(12.0);
            if ui.button("Check again").clicked() {
                self.devices = Devices::Unknown;
            }
        });
    }

    pub fn show_infos(&self, ui: &mut egui::Ui, mouse: &MouseState, keys: &[Keycode]) {
        let mouse_txt = format!("Mouse position: {:?}", mouse.coords);
        ui.label(mouse_txt);

        let buttons_pressed = mouse
            .button_pressed
            .iter()
            .enumerate()
            .skip(1)
            .filter(|(_, pressed)| **pressed)
            .map(|(button_number, _)| match button_number {
                1 => "Left".to_string(),
                2 => "Right".to_string(),
                3 => "Middle".to_string(),
                n => n.to_string(),
            })
            .collect::<Vec<String>>();
        ui.label(format!("Mouse pressed: [{}]", buttons_pressed.join(", ")));

        let key_txt = format!("Key pressed: {keys:?}");
        ui.label(key_txt);
    }

    pub fn show_autoclicker(&mut self, ui: &mut egui::Ui) {
        ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
            // Allocate a fixed-width region for the button pair so the centered
            // parent layout centers the whole group (a plain `horizontal` would
            // fill the full width and left-align its content).
            let button_size = egui::vec2(120.0f32, 38.0f32);
            let group_width = button_size.x * 2.0 + ui.spacing().item_spacing.x;

            ui.allocate_ui_with_layout(
                egui::vec2(group_width, button_size.y),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    // Autoclick start/stop: disabled while holding or another window is open
                    let autoclick_enabled = !self.is_window_open() && !self.is_holding();
                    if ui
                        .add_enabled(
                            autoclick_enabled,
                            egui::widgets::Button::new(self.autoclick_button_label())
                                .min_size(button_size),
                        )
                        .clicked()
                    {
                        if self.is_autoclicking() {
                            self.mode = InteractionMode::Idle;
                        } else {
                            // Start autoclick, first click is delayed
                            self.start_autoclick(true);
                        }
                    }

                    // Click & hold: disabled while autoclicking or another window is open
                    let hold_enabled = !self.is_window_open() && !self.is_autoclicking();
                    if ui
                        .add_enabled(
                            hold_enabled,
                            egui::widgets::Button::new(self.hold_button_label())
                                .min_size(button_size),
                        )
                        .clicked()
                    {
                        if self.is_holding() {
                            self.stop_hold();
                        } else {
                            self.start_hold(true);
                        }
                    }
                },
            );
        });
    }
}
