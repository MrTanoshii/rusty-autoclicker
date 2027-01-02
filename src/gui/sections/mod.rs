//! The widgets of the main screen.
//!
//! The app is set up once and then driven by hotkey from another window, usually a game. So this
//! one is a setup sheet before a run, and shows at a glance how far along it is during one.
//!
//! # Design decisions
//!
//! - It continues the original screen: its wording, icons, monospace font, and START and HOLD as a
//!   pair. Rejected: a status header with segmented controls, which had no workflow behind it, and
//!   two rows with dropdowns, which hid the settings.
//! - One setting per line, with its name on the left and its controls on the right, in the order
//!   of a run: what to click, when, where. Everything that affects a run is here and not in a
//!   menu, and lines never come and go. A field that doesn't apply stays usable: typing in it
//!   selects the choice it belongs to.
//! - The controls of a line are laid out from left to right and then pushed to the right, rather
//!   than laid out from the right: Tab moves in the order they are added.
//! - Numbers that can reach the thousands are grouped with commas, also while they are typed. Only
//!   the field shows them: the app keeps plain digits. X and Y have none, as they are read in
//!   pairs with a comma in between.
//! - The big buttons also show what is going on, as the window is mostly looked at from another one.
//! - The key to press is chosen by pressing it. A right-click still opens the full list, which also
//!   has the keys that `device_query` can't read, such as PrintScreen and Pause.

use eframe::egui::{
    self, Align, Layout, Response, Ui,
    text::{CCursor, CCursorRange},
    vec2,
};

use crate::{RustyAutoClickerApp, utils::group_digits};

mod bars;
mod buttons;
mod click_config;

const ROW_HEIGHT: f32 = 19.0;
/// Space around the line below a row
const ROW_GAP: f32 = 1.0;

/// A line of the main screen: a name, and its controls, which are only usable if `enabled`.
pub fn row(ui: &mut Ui, name: &str, enabled: bool, controls: impl FnOnce(&mut Ui)) {
    let size = vec2(ui.available_width(), ROW_HEIGHT);
    ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
        ui.label(name);

        // How wide the controls are is only known once they are drawn, so use the last width
        let width_id = ui.scope_id().with(name);
        let last_width: Option<f32> = ui.data(|data| data.get_temp(width_id));
        if let Some(width) = last_width {
            ui.add_space((ui.available_width() - width).max(0.0));
        }
        let drawn = ui.add_enabled_ui(enabled, |ui| ui.horizontal(controls));
        let width = drawn.response.rect.width();
        if last_width != Some(width) {
            ui.data_mut(|data| data.insert_temp(width_id, width));
            // Draw again right away. The first time, the controls have the whole line: with less, a
            // text field would shrink, and that would then be its width
            ui.ctx().request_discard("the width of a line changed");
        }
    });
    ui.add(egui::Separator::default().spacing(ROW_GAP));
}

/// A text field for a number without separators, which may be negative.
fn number(ui: &mut Ui, text: &mut String, width: f32) -> Response {
    let field = egui::TextEdit::singleline(text).desired_width(width);
    ui.add(field.hint_text("0"))
}

/// A text field for a number, with separators that `text` is kept free of.
fn grouped_number(ui: &mut Ui, text: &mut String, width: f32) -> Response {
    let mut shown = group_digits(text);
    let field = egui::TextEdit::singleline(&mut shown).desired_width(width);
    let mut output = field.hint_text("0").show(ui);
    let response = output.response.response;
    if !response.changed() {
        return response;
    }

    let count_digits = |text: &str| text.chars().filter(char::is_ascii_digit).count();
    *text = shown.chars().filter(char::is_ascii_digit).collect();

    // The separators may have moved, so keep the cursor behind the same digit
    if let Some(cursor) = output.cursor_range {
        let before: String = shown.chars().take(cursor.primary.index.0).collect();
        let digits_before = count_digits(&before);
        let grouped = group_digits(text);
        let mut index = (0..=grouped.len())
            .find(|index| count_digits(&grouped[..*index]) == digits_before)
            .unwrap_or(grouped.len());
        // Delete only removed the separator, which is back: step over it
        let deletes_forward = ui.input(|input| input.key_pressed(egui::Key::Delete));
        if deletes_forward && grouped[index..].starts_with(',') {
            index += 1;
        }
        let cursor = CCursorRange::one(CCursor::new(index));
        output.state.cursor.set_char_range(Some(cursor));
        output.state.store(ui.ctx(), response.id);
        ui.ctx().request_discard("the separators may have moved");
    }
    response
}

/// A number with its unit behind it, which is also its name for screen readers.
fn number_in(ui: &mut Ui, text: &mut String, width: f32, unit: &str) -> Response {
    let field = grouped_number(ui, text, width);
    let unit = ui.label(unit);
    field.labelled_by(unit.id)
}

impl RustyAutoClickerApp {
    /// Shown instead of everything else while the system refuses access to the mouse and keyboard.
    pub fn show_access_refused(&mut self, ui: &mut Ui) {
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
                self.engine.ask_for_access();
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use std::mem::ManuallyDrop;

    use eframe::CreationContext;

    use super::*;
    use crate::defines::{WINDOW_HEIGHT, WINDOW_WIDTH};

    #[test]
    fn a_field_at_the_end_of_a_line_keeps_its_width() {
        let ctx = egui::Context::default();
        let (mut text, mut width) = ("5000".to_owned(), 0.0);
        for _ in 0..3 {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                row(ui, "Name", true, |ui| {
                    width = number(ui, &mut text, 64.0).rect.width();
                });
            });
            output.textures_delta.clear(); // or egui complains that it wasn't drawn
        }
        assert!(width >= 64.0, "only {width} wide");
    }

    /// Type into a grouped field and press keys in it, and return what it then holds and shows
    /// the cursor at.
    fn edit(text: &str, cursor: usize, events: &[egui::Event]) -> (String, usize) {
        let ctx = egui::Context::default();
        let mut text = text.to_owned();
        let mut id = None;
        let mut draw = |events: Vec<egui::Event>| {
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                let field = grouped_number(ui, &mut text, 80.0);
                field.request_focus();
                id = Some(field.id);
            });
            output.textures_delta.clear(); // or egui complains that it wasn't drawn
            id.unwrap()
        };
        let id = draw(Vec::new());
        let mut state = egui::TextEdit::load_state(&ctx, id).unwrap_or_default();
        let range = CCursorRange::one(CCursor::new(cursor));
        state.cursor.set_char_range(Some(range));
        state.store(&ctx, id);
        for event in events {
            draw(vec![event.clone()]);
        }
        let state = egui::TextEdit::load_state(&ctx, id).unwrap();
        (text, state.cursor.char_range().unwrap().primary.index.0)
    }

    fn press(key: egui::Key) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }
    }

    #[test]
    fn separators_move_while_a_number_is_typed() {
        let typed = |text: &str| egui::Event::Text(text.to_owned());
        let digits: Vec<_> = "50000".chars().map(|c| typed(&c.to_string())).collect();
        assert_eq!(edit("", 0, &digits), ("50000".to_owned(), 6)); // 50,000|
        // In the middle: 1|,000 becomes 12|,000 and then 123|,000 and 1,234|,000
        assert_eq!(edit("1000", 1, &[typed("2")]), ("12000".to_owned(), 2));
        let more = [typed("2"), typed("3"), typed("4")];
        assert_eq!(edit("1000", 1, &more), ("1234000".to_owned(), 5));
        // Pasted with its own separators, or not a number
        assert_eq!(edit("", 0, &[typed("5,000")]), ("5000".to_owned(), 5));
        assert_eq!(edit("5000", 5, &[typed("x")]), ("5000".to_owned(), 5));
    }

    #[test]
    fn deleting_goes_through_a_separator() {
        let deletes = |key, text, cursor, times| edit(text, cursor, &vec![press(key); times]);
        // The first one only steps over the separator
        let back = egui::Key::Backspace;
        assert_eq!(deletes(back, "5000", 2, 1), ("5000".to_owned(), 1));
        assert_eq!(deletes(back, "15000", 3, 2), ("1000".to_owned(), 1));
        let delete = egui::Key::Delete;
        assert_eq!(deletes(delete, "5000", 1, 1), ("5000".to_owned(), 2));
        assert_eq!(deletes(delete, "5000", 1, 2), ("500".to_owned(), 1));
    }

    #[test]
    fn tab_moves_in_reading_order() {
        let ctx = egui::Context::default();
        // Never dropped: that calls `release_pressed`, which tests must not do
        let mut app = ManuallyDrop::new(RustyAutoClickerApp::new(&CreationContext::_new_kittest(
            ctx.clone(),
        )));
        let screen = vec2(WINDOW_WIDTH, WINDOW_HEIGHT);
        let mut draw = |events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, screen)),
                events,
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    app.show_settings(ui, &ctx);
                    app.show_start_and_hold(ui);
                });
            });
            output.textures_delta.clear(); // or egui complains that it wasn't drawn
            let focused = ctx.memory(|memory| memory.focused());
            focused.and_then(|id| ctx.read_response(id)).map(|r| r.rect)
        };
        for _ in 0..3 {
            draw(Vec::new());
        }

        let mut visited: Vec<egui::Rect> = Vec::new();
        for _ in 0..40 {
            let tab = egui::Event::Key {
                key: egui::Key::Tab,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            };
            draw(vec![tab]);
            let Some(rect) = draw(Vec::new()) else {
                continue;
            };
            if visited.first() == Some(&rect) {
                break; // back at the start
            }
            visited.push(rect);
        }

        assert!(visited.len() > 15, "only {} stops", visited.len());
        for pair in visited.windows(2) {
            let (from, to) = (pair[0].center(), pair[1].center());
            let same_line = (from.y - to.y).abs() < ROW_HEIGHT / 2.0;
            let onwards = if same_line {
                to.x > from.x
            } else {
                to.y > from.y
            };
            assert!(onwards, "from {from:?} back to {to:?}");
        }
    }
}
