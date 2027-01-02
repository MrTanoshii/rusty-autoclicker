use eframe::egui::{self, Context};

use super::sections::row;
use crate::{
    RustyAutoClickerApp,
    types::{Hotkey, InteractionMode},
};

impl RustyAutoClickerApp {
    /// The hotkeys, one per line as on the main screen: click one, then press the new key.
    pub fn show_hotkeys_window(&mut self, ctx: &Context) {
        let mut open = self.hotkey_window_open;
        egui::Window::new("Hotkeys")
            .fixed_size(egui::vec2(300f32, 120f32))
            .anchor(egui::Align2::CENTER_CENTER, [0f32, 0f32])
            .collapsible(false)
            .open(&mut open)
            .show(ctx, |ui| {
                let mut note = "Click a key to change it".to_owned();
                for hotkey in Hotkey::ALL {
                    let waiting = self.mode == InteractionMode::SettingHotkey(hotkey);
                    let text = if waiting {
                        note = match self.refused_key {
                            Some(key) => {
                                let other = self.other_use(key, hotkey).unwrap_or_default();
                                format!("{key} is already {other}")
                            }
                            None => "Escape cancels".to_owned(),
                        };
                        "press a key".to_owned()
                    } else {
                        self.hotkey(hotkey).to_string()
                    };
                    row(ui, hotkey.name(), true, |ui| {
                        let button = egui::Button::new(text).selected(waiting);
                        let button = ui.add(button.min_size(egui::vec2(100.0, 0.0)));
                        if button.clicked() {
                            if waiting {
                                self.mode = InteractionMode::Idle;
                            } else {
                                self.ask_for_key(ui, InteractionMode::SettingHotkey(hotkey));
                            }
                            // Or Space and Enter would click it again instead of being the new key
                            button.surrender_focus();
                        } else if waiting
                            && !button.hovered()
                            && ui.input(|input| input.pointer.any_pressed())
                        {
                            self.mode = InteractionMode::Idle;
                        }
                    });
                }
                ui.label(note);
            });
        if !open && matches!(self.mode, InteractionMode::SettingHotkey(_)) {
            self.mode = InteractionMode::Idle;
        }
        self.hotkey_window_open = open;
    }

    pub fn show_options_window(&mut self, ctx: &Context) {
        let mut open = self.options_window_open;
        egui::Window::new("Options")
            .fixed_size(egui::vec2(300f32, 150f32))
            .anchor(egui::Align2::CENTER_CENTER, [0f32, 0f32])
            .collapsible(false)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.checkbox(
                    &mut self.settings.remember_setup,
                    "Remember values and hotkeys",
                )
                .on_hover_text(
                    "Start with the values and hotkeys from last time. These options are always remembered",
                );
                ui.checkbox(&mut self.settings.show_info, "Show mouse and key info");
                ui.add_enabled_ui(self.has_gpu_choice, |ui| {
                    ui.checkbox(
                        &mut self.settings.fast_gpu,
                        "Use the faster graphics card",
                    )
                    .on_hover_text("Uses more power. Applies the next time the app starts")
                    .on_disabled_hover_text("This computer has no second graphics card to choose");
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
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label("Built with");
                    ui.hyperlink_to("egui", "https://github.com/emilk/egui");
                    ui.label("and");
                    ui.hyperlink_to("eframe", "https://github.com/emilk/egui/tree/master/eframe");
                });
                egui::warn_if_debug_build(ui);
            });
        self.options_window_open = open;
    }
}
