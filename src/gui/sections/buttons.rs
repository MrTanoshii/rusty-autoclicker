use std::time::Instant;

use eframe::{
    egui::{self, Align, FontId, Ui, text::LayoutJob, vec2},
    epaint::{Color32, text::TextFormat},
};

use crate::{
    RustyAutoClickerApp,
    defines::{FONT_FAMILY, FONT_SIZE},
    engine::Activity,
    utils::group_digits,
};

const BUTTON_HEIGHT: f32 = 40.0;

impl RustyAutoClickerApp {
    /// START and HOLD. The one that is on is highlighted and says what it is doing.
    pub fn show_start_and_hold(&mut self, ui: &mut Ui) {
        let width = (ui.available_width() - ui.spacing().item_spacing.x) / 2.0;
        let (running, holding) = (self.is_autoclicking(), self.is_holding());
        let usable = !self.is_window_open();

        let button = |ui: &mut Ui, enabled: bool, on: bool, text: String| {
            let mut text = LayoutJob::single_section(
                text,
                // The placeholder is replaced with the colour of the button's state
                TextFormat::simple(FontId::new(FONT_SIZE, FONT_FAMILY), Color32::PLACEHOLDER),
            );
            text.halign = Align::Center;
            ui.add_enabled_ui(enabled, |ui| {
                let button = egui::Button::new(text).selected(on);
                ui.add_sized(vec2(width, BUTTON_HEIGHT), button).clicked()
            })
            .inner
        };
        ui.horizontal(|ui| {
            // Two counts in the millions just fit, and would otherwise widen the button
            ui.spacing_mut().button_padding.x = 0.0;
            let mut text = self.autoclick_button_label();
            if running {
                text += &format!("\n{}", self.run_progress());
            } else if self.status.clicks > 0 {
                text += &format!("\nlast run: {}", clicks(self.status.clicks));
            }
            if button(ui, usable && !holding, running, text) {
                if running {
                    self.engine.stop();
                } else {
                    self.start(Activity::Running);
                }
            }

            let mut text = self.hold_button_label();
            if holding {
                text += &format!("\n{}", self.hold_progress());
            }
            if button(ui, usable && !running, holding, text) {
                if holding {
                    self.engine.stop();
                } else {
                    self.start(Activity::Holding);
                }
            }
        });
    }

    fn run_progress(&self) -> String {
        let until_start = self
            .status
            .starts_at
            .saturating_duration_since(Instant::now());
        if self.status.waits_for_leave {
            "waits until mouse leaves".to_owned()
        } else if !until_start.is_zero() {
            format!("starts in {} s", until_start.as_secs_f32().ceil())
        } else if let Some(ends_at) = self.status.hold_ends_at {
            let left = ends_at.saturating_duration_since(Instant::now());
            let left = left.as_secs_f32().ceil();
            format!("holding {} for {left} s", self.click_btn)
        } else {
            let sent = self.status.clicks;
            if self.click_forever {
                clicks(sent)
            } else {
                format!("{} / {}", group(sent), clicks(self.parsed_click_amount()))
            }
        }
    }

    fn hold_progress(&self) -> String {
        if self.status.waits_for_leave {
            "waits until mouse leaves".to_owned()
        } else {
            format!("holding {}", self.click_btn)
        }
    }
}

fn clicks(number: u64) -> String {
    format!(
        "{} click{}",
        group(number),
        if number == 1 { "" } else { "s" }
    )
}

fn group(number: u64) -> String {
    group_digits(&number.to_string())
}
