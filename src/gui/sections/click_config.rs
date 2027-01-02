use eframe::egui::{self, Context, Ui};
use rdev::{Button, Key};

use super::{number, number_in, row};
use crate::{
    RustyAutoClickerApp,
    keys::{KEYS, can_press, key_from_keycode, key_name},
    types::{ClickButton, ClickPosition, ClickType, Hotkey, InteractionMode},
};

impl RustyAutoClickerApp {
    pub fn show_settings(&mut self, ui: &mut Ui, ctx: &Context) {
        let free = !self.is_busy();

        row(ui, "Click Interval", free, |ui| {
            number_in(ui, &mut self.hr_str, 36.0, "hr");
            number_in(ui, &mut self.min_str, 36.0, "min");
            number_in(ui, &mut self.sec_str, 36.0, "sec");
            number_in(ui, &mut self.ms_str, 36.0, "ms");
        });
        row(ui, "Click Button", free, |ui| {
            for button in [Button::Left, Button::Right, Button::Middle] {
                // rdev's macOS backend can only simulate Left/Right.
                if button == Button::Middle && cfg!(target_os = "macos") {
                    continue;
                }
                let value = ClickButton::Mouse(button);
                ui.selectable_value(&mut self.click_btn, value, value.to_string());
            }
            ui.separator();
            self.show_click_key(ui);
        });
        row(ui, "Click Type", free, |ui| {
            ui.selectable_value(&mut self.click_type, ClickType::Single, "Single");
            ui.selectable_value(&mut self.click_type, ClickType::Double, "Double");
            ui.separator();
            ui.selectable_value(&mut self.click_type, ClickType::Hold, "Hold")
                .on_hover_text(
                    "START holds the button down for this long each time.\n\
                     The click interval is then the pause between two holds",
                );
            if number_in(ui, &mut self.hold_str, 36.0, "sec").changed() {
                self.click_type = ClickType::Hold;
            }
        });
        row(ui, "Click Amount", free, |ui| {
            ui.selectable_value(&mut self.click_forever, true, "Forever")
                .on_hover_text("Click until you stop it");
            ui.separator();
            ui.selectable_value(&mut self.click_forever, false, "Stop After");
            let amount = number_in(ui, &mut self.click_amount_str, 64.0, "clicks");
            if amount.changed() {
                self.click_forever = false;
            }
            if amount.lost_focus() {
                self.click_amount_str = self.parsed_click_amount().to_string();
            }
        });
        row(ui, "Click Position", free, |ui| {
            ui.selectable_value(&mut self.click_position, ClickPosition::Mouse, "Mouse")
                .on_hover_text("Click wherever the mouse is");
            ui.separator();
            ui.selectable_value(&mut self.click_position, ClickPosition::Coord, "Coords")
                .on_hover_text("Always click the same point");
            for (name, text) in [("X", &mut self.click_x_str), ("Y", &mut self.click_y_str)] {
                let name = ui.label(name);
                if number(ui, text, 40.0).labelled_by(name.id).changed() {
                    self.click_position = ClickPosition::Coord;
                }
            }
            if ui
                .button("Set")
                .on_hover_text(format!(
                    "Pick the point on the screen.\n\
                     {} saves where the mouse is, from any window",
                    self.key_set_coord
                ))
                .clicked()
            {
                self.enter_coordinate_setting(ctx);
            }
        });
        row(ui, "Start Delay", free, |ui| {
            number_in(ui, &mut self.settings.start_delay_str, 36.0, "sec");
            ui.separator();
            ui.toggle_value(&mut self.settings.corner_stop, "Corner Stop")
                .on_hover_text(
                    "Push the mouse into a corner of the screen to stop clicking or holding.\n\
                     With \"Coords\" and a short interval, the clicks may pull the mouse back first",
                );
            if ui
                .toggle_value(&mut self.settings.always_on_top, "On Top")
                .on_hover_text("Keep this window above others. Has no effect on Wayland")
                .changed()
            {
                self.apply_window_level(ctx);
            }
        });
    }

    /// The keyboard key on the "Click Button" line: click it and press the new one, or
    /// right-click it for the list.
    fn show_click_key(&mut self, ui: &mut Ui) {
        let waiting = matches!(self.mode, InteractionMode::SettingClickKey);
        let selected = matches!(self.click_btn, ClickButton::Key(_));
        let text = if waiting {
            match self.refused_key {
                Some(key) => match key_from_keycode(key) {
                    Some(key) if can_press(key) => format!("⌨ {} is a hotkey", key_name(key)),
                    _ => format!("⌨ can't press {key}"),
                },
                None => "⌨ press a key".to_owned(),
            }
        } else {
            format!("⌨ {}", key_name(self.click_key))
        };
        let button = ui
            .selectable_label(selected, text)
            .on_hover_text("Press a keyboard key instead. Right-click for the list of keys");

        if button.clicked() {
            self.click_btn = ClickButton::Key(self.click_key);
            if waiting {
                self.mode = InteractionMode::Idle;
            } else {
                self.ask_for_key(ui, InteractionMode::SettingClickKey);
            }
            // Or Space and Enter would click this button again instead of being the new key
            button.surrender_focus();
        } else if waiting && !button.hovered() && ui.input(|input| input.pointer.any_pressed()) {
            self.mode = InteractionMode::Idle;
        }

        button.context_menu(|ui| {
            self.mode = InteractionMode::Idle;
            let name_of = |key: Key, hotkey: Option<Hotkey>| match hotkey {
                Some(hotkey) => format!("{} ({})", key_name(key), hotkey.name()),
                None => key_name(key),
            };
            egui::ScrollArea::vertical()
                .max_height(180.0)
                .show(ui, |ui| {
                    for key in KEYS.into_iter().filter(|key| can_press(*key)) {
                        let hotkey = self.hotkey_on(key);
                        ui.add_enabled_ui(hotkey.is_none(), |ui| {
                            let is_current = key == self.click_key;
                            let name = name_of(key, hotkey);
                            if ui.selectable_label(is_current, name).clicked() {
                                self.set_click_key(key);
                                ui.close();
                            }
                        });
                    }
                });
        });
    }
}
