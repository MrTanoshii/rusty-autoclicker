use eframe::egui::{self, Context};

use crate::{RustyAutoClickerApp, types::InteractionMode};

impl RustyAutoClickerApp {
    pub fn show_hotkeys_window(&mut self, ctx: &Context) {
        let idle = self.is_idle();
        egui::Window::new("Hotkeys")
            .fixed_size(egui::vec2(274f32, 150f32)) // includes the frame, 7 px on each side
            .anchor(egui::Align2::CENTER_CENTER, [0f32, 0f32])
            .collapsible(false)
            .open(&mut self.hotkey_window_open)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui
                        .add_sized(
                            [120.0f32, 32.0f32],
                            egui::widgets::Button::new("Start/Stop"),
                        )
                        .clicked()
                    {
                        // Allow keybind only if app is not busy
                        if idle {
                            self.mode = InteractionMode::SettingAutoclickKey;
                            self.key_autoclick = None;
                        }
                    };
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                        ui.disable();
                        let text: String = if let Some(pressed_keys) = self.key_autoclick {
                            format!("{:}", pressed_keys)
                        } else {
                            "PRESS ANY KEY".to_string()
                        };
                        ui.add_sized([130.0f32, 32.0f32], egui::widgets::Button::new(text));
                    });
                });
                ui.horizontal(|ui| {
                    if ui
                        .add_sized(
                            [120.0f32, 32.0f32],
                            egui::widgets::Button::new("Confirm Coords"),
                        )
                        .on_hover_text("Note: L Click cannot be changed")
                        .clicked()
                    {
                        // Allow keybind only if app is not busy
                        if idle {
                            self.key_set_coord = None;
                            self.mode = InteractionMode::SettingSetCoordKey;
                        }
                    };
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                        ui.disable();
                        let text: String = if let Some(pressed_keys) = self.key_set_coord {
                            format!("{:} / L Click", pressed_keys)
                        } else {
                            "PRESS ANY KEY".to_string()
                        };
                        ui.add_sized([130.0f32, 32.0f32], egui::widgets::Button::new(text));
                    });
                });
                ui.horizontal(|ui| {
                    if ui
                        .add_sized(
                            [120.0f32, 32.0f32],
                            egui::widgets::Button::new("Click & Hold"),
                        )
                        .clicked()
                    {
                        // Allow keybind only if app is not busy
                        if idle {
                            self.key_hold = None;
                            self.mode = InteractionMode::SettingHoldKey;
                        }
                    };
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                        ui.disable();
                        let text: String = if let Some(pressed_keys) = self.key_hold {
                            format!("{:}", pressed_keys)
                        } else {
                            "PRESS ANY KEY".to_string()
                        };
                        ui.add_sized([130.0f32, 32.0f32], egui::widgets::Button::new(text));
                    });
                });
            });
    }

    pub fn show_options_window(&mut self, ctx: &Context) {
        let mut open = self.options_window_open;
        egui::Window::new("Options")
            .fixed_size(egui::vec2(300f32, 150f32))
            .anchor(egui::Align2::CENTER_CENTER, [0f32, 0f32])
            .collapsible(false)
            .open(&mut open)
            .show(ctx, |ui| {
                if ui
                    .checkbox(&mut self.settings.always_on_top, "Always on top")
                    .on_hover_text("Keep this window above others. Has no effect on Wayland")
                    .changed()
                {
                    self.apply_window_level(ctx);
                }
                ui.checkbox(
                    &mut self.settings.remember_setup,
                    "Remember values and hotkeys",
                )
                .on_hover_text(
                    "Start with the values and hotkeys from last time. These options are always remembered",
                );
                ui.checkbox(
                    &mut self.settings.corner_stop,
                    "Stop when the mouse is in a corner",
                )
                .on_hover_text(
                    "Push the mouse into a corner of the screen to stop clicking or holding.\n\
                     With \"Coords\" and a short interval, the clicks may pull the mouse back first",
                );
                ui.checkbox(&mut self.settings.show_info, "Show mouse and key info");
                ui.horizontal(|ui| {
                    ui.label("Start delay")
                        .on_hover_text("Wait this long after START. Does not apply to HOLD");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.settings.start_delay_str)
                            .desired_width(40.0f32)
                            .hint_text("0"),
                    );
                    ui.label("sec");
                });
                ui.separator();
                ui.horizontal(|ui| {
                    if !self.confirming_reset {
                        self.confirming_reset = ui
                            .button("Reset to defaults")
                            .on_hover_text("Reset these options, the values and the hotkeys")
                            .clicked();
                        return;
                    }
                    ui.label("Reset everything?");
                    if ui.button("Reset").clicked() {
                        self.reset_to_defaults(ctx);
                        self.confirming_reset = false;
                    }
                    if ui.button("Cancel").clicked() {
                        self.confirming_reset = false;
                    }
                });
            });
        self.options_window_open = open;
    }
}
