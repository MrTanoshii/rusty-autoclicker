//! The window: tells the engine what to do, and draws what it is doing.
//!
//! # Design decisions
//!
//! - It stays on eframe. Rejected: a move to Slint, which would mean rewriting the window, and
//!   wouldn't by itself have fixed the slow clicks in the background. `src/engine.rs` does.

use std::time::{Duration, Instant};

use device_query::Keycode;
use eframe::egui;

use crate::{
    RustyAutoClickerApp,
    app::mouse_unit,
    defines::MONITORS_REFRESH_MS,
    engine::{Access, Press},
    keys::{can_press, key_from_keycode},
    settings,
    types::InteractionMode,
    utils::{MonitorArea, desktop_origin, set_move_origin},
};

#[cfg(test)]
mod screenshots;
mod sections;
mod windows;

impl RustyAutoClickerApp {
    /// Let a run or hold that was started by mouse begin once the mouse has left our
    /// window. A window that isn't drawn gets no news of the mouse, and isn't under it.
    fn check_mouse_left(&mut self, ctx: &egui::Context) {
        let was_drawn = std::mem::take(&mut self.is_drawn);
        let (x, y) = self.status.mouse.coords;
        let mouse = egui::pos2(x as f32, y as f32) / mouse_unit(ctx);
        let is_on_window = was_drawn
            && ctx.input(|input| {
                // The pointer also leaves when it goes to the title bar, with its close button
                let window = input.viewport();
                let is_in = |area: Option<egui::Rect>| area.is_some_and(|a| a.contains(mouse));
                let is_on_title_bar = is_in(window.outer_rect) && !is_in(window.inner_rect);
                input.pointer.has_pointer() || is_on_title_bar
            });
        if self.status.waits_for_leave && !is_on_window {
            self.engine.mouse_has_left();
        }
    }

    /// Pick up the monitor layout for the next run or hold. Only while idle, so
    /// that it never slows down the clicks, and only on Windows, see
    /// [`set_move_origin`].
    fn update_move_origin(&self, frame: &eframe::Frame) {
        if !cfg!(target_os = "windows") || !self.is_idle() {
            return;
        }
        if let Some(window) = frame.winit_window() {
            let corners = window.available_monitors().map(|monitor| {
                let corner = monitor.position();
                (corner.x, corner.y)
            });
            set_move_origin(desktop_origin(corners));
        }
    }

    /// Read the monitor layout for [`stop_in_corner`](Self::stop_in_corner). Only
    /// while idle and once in a while, so that it never slows down the clicks.
    fn update_monitors(&mut self, frame: &eframe::Frame) {
        let is_fresh = self
            .monitors_read
            .is_some_and(|read| read.elapsed() < Duration::from_millis(MONITORS_REFRESH_MS));
        if !self.settings.corner_stop || !self.is_idle() || is_fresh {
            return;
        }
        if let Some(window) = frame.winit_window() {
            self.monitors_read = Some(Instant::now());
            self.monitors = window
                .available_monitors()
                .map(|monitor| {
                    // macOS gives the mouse position in points, the others in pixels
                    let scale = if cfg!(target_os = "macos") {
                        monitor.scale_factor()
                    } else {
                        1.0
                    };
                    let to_mouse_unit = |pixels: f64| (pixels / scale).round() as i32;
                    let (corner, size) = (monitor.position(), monitor.size());
                    let left = to_mouse_unit(corner.x.into());
                    let top = to_mouse_unit(corner.y.into());
                    MonitorArea {
                        left,
                        top,
                        right: left + to_mouse_unit(size.width.into()),
                        bottom: top + to_mouse_unit(size.height.into()),
                    }
                })
                .collect();
        }
    }

    /// Handle a key or the left mouse button going down while the hotkeys are off.
    fn handle_press(&mut self, ctx: &egui::Context, press: Press) {
        match self.mode {
            InteractionMode::SettingCoord => self.handle_coord_press(ctx, press),
            InteractionMode::Idle => {
                if press.key == Some(Keycode::Escape) {
                    self.hotkey_window_open = false;
                    self.options_window_open = false;
                }
            }
            InteractionMode::SettingHotkey(_) | InteractionMode::SettingClickKey => {
                if let Some(key) = press.key {
                    self.capture_key(key);
                }
            }
        }
    }

    /// Take the key that was pressed for whatever waits for one. Escape cancels. A key that already
    /// has another use is refused, and so is one that `rdev` can't press.
    fn capture_key(&mut self, keycode: Keycode) {
        let clicked_with = match keycode {
            Keycode::Enter | Keycode::NumpadEnter => Some(egui::Key::Enter),
            Keycode::Space => Some(egui::Key::Space),
            _ => None,
        };
        if clicked_with.is_some_and(|key| self.clicked_with.contains(&key)) {
            return;
        }
        let is_taken = match self.mode {
            _ if keycode == Keycode::Escape => false,
            InteractionMode::SettingHotkey(hotkey) => {
                let is_taken = self.other_use(keycode, hotkey).is_some();
                if !is_taken {
                    self.set_hotkey(hotkey, keycode);
                }
                is_taken
            }
            InteractionMode::SettingClickKey => {
                let key = key_from_keycode(keycode).filter(|key| can_press(*key));
                match key.filter(|key| self.hotkey_on(*key).is_none()) {
                    Some(key) => {
                        self.set_click_key(key);
                        false
                    }
                    None => true,
                }
            }
            _ => return,
        };
        if is_taken {
            self.refused_key = Some(keycode);
        } else {
            self.mode = InteractionMode::Idle;
        }
    }

    /// While setting coordinates, a left click or the hotkey confirms and Escape cancels.
    fn handle_coord_press(&mut self, ctx: &egui::Context, press: Press) {
        if press.key == Some(Keycode::Escape) {
            self.exit_coordinate_setting(ctx, false);
        } else if press.key.is_none_or(|key| key == self.key_set_coord) {
            self.set_click_coord(press.mouse);
            self.exit_coordinate_setting(ctx, true);
        }
    }
}

impl eframe::App for RustyAutoClickerApp {
    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        // Blend in wherever the panels don't cover the window, such as below the "Set Coords" bar
        visuals.panel_fill.to_normalized_gamma_f32()
    }

    /// Called every 30 seconds and on exit.
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        settings::store(storage, &self.settings, &self.setup());
    }

    /// Nothing in egui's own memory is worth keeping, such as scroll positions.
    fn persist_egui_memory(&self) -> bool {
        false
    }

    /// Runs every pass, including while the window is hidden/minimized, as long as a repaint was requested.
    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.engine.watch();
        self.status = self.engine.take_status();
        if self.status.access != Access::Granted {
            return;
        }

        self.sanitize_inputs();
        if let Some(coords) = self.status.picked.take() {
            self.set_click_coord(coords);
        }
        for press in std::mem::take(&mut self.status.presses) {
            self.handle_press(ctx, press);
        }
        self.clicked_with
            .retain(|key| ctx.input(|input| input.key_down(*key)));
        self.update_move_origin(frame);
        self.update_monitors(frame);
        self.check_mouse_left(ctx);

        if self.mode == InteractionMode::SettingCoord {
            let (x, y) = self.status.mouse.coords;
            (self.click_x_str, self.click_y_str) = (x.to_string(), y.to_string());
            // The bar follows the mouse
            ctx.request_repaint();
        } else if cfg!(target_os = "windows") || self.settings.corner_stop {
            // To notice a changed monitor layout
            ctx.request_repaint_after(Duration::from_millis(MONITORS_REFRESH_MS));
        }
        self.engine.set_orders(self.orders());
    }

    /// Called each time the UI needs repainting, but only while the window is visible.
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // Cheap `Arc`-handle clone of the context so helpers/windows can use it without
        // conflicting with the `&mut ui` borrows taken by `show`.
        let ctx = ui.ctx().clone();
        self.is_drawn = true;

        if self.status.access == Access::Refused {
            self.show_access_refused(ui);
            return;
        }

        if matches!(self.mode, InteractionMode::SettingCoord) {
            self.show_coords_bar(ui);
            // Wayland only lets the engine see what is pressed in X11 windows
            if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
                self.exit_coordinate_setting(&ctx, false);
                return;
            }
            Self::follow_cursor(self, &ctx);
        } else {
            // GUI
            // Top and bottom panels first so the central panel fills the remaining space
            self.show_topbar(ui);
            self.show_bottombar(ui);

            egui::CentralPanel::default().show(ui, |ui| {
                self.show_settings(ui, &ctx);
                self.show_start_and_hold(ui);
            });
        }

        // Hotkeys window
        if self.hotkey_window_open {
            self.show_hotkeys_window(&ctx);
        }

        if self.options_window_open {
            self.show_options_window(&ctx);
        }

        // Again, as the widgets may have changed them: the next pass can be a while
        self.engine.set_orders(self.orders());
    }
}

#[cfg(test)]
mod tests {
    use std::mem::ManuallyDrop;

    use eframe::CreationContext;
    use rdev::Key;

    use super::*;
    use crate::{
        engine::Activity,
        types::{ClickButton, ClickPosition, Hotkey},
    };

    /// Never dropped: that calls `release_pressed`, which tests must not do
    fn app() -> ManuallyDrop<RustyAutoClickerApp> {
        let context = CreationContext::_new_kittest(egui::Context::default());
        ManuallyDrop::new(RustyAutoClickerApp::new(&context))
    }

    #[test]
    fn a_hotkey_changes_to_the_pressed_key() {
        let mut app = app();
        app.wait_for_key(InteractionMode::SettingHotkey(Hotkey::Hold));
        assert_eq!(app.mode, InteractionMode::SettingHotkey(Hotkey::Hold));
        app.capture_key(Keycode::F9);
        assert_eq!(
            (app.key_hold, app.mode),
            (Keycode::F9, InteractionMode::Idle)
        );
    }

    #[test]
    fn escape_keeps_the_old_key() {
        let mut app = app();
        for mode in [
            InteractionMode::SettingHotkey(Hotkey::Autoclick),
            InteractionMode::SettingClickKey,
        ] {
            app.wait_for_key(mode);
            app.capture_key(Keycode::Escape);
            assert_eq!(app.mode, InteractionMode::Idle);
        }
        assert_eq!(app.key_autoclick, Keycode::F6);
        assert_eq!(app.click_key, Key::Space);
    }

    #[test]
    fn a_key_with_another_use_is_refused() {
        let mut app = app();
        app.wait_for_key(InteractionMode::SettingHotkey(Hotkey::Autoclick));
        for taken in [Keycode::F7, Keycode::F8, Keycode::Space] {
            app.capture_key(taken);
            assert_eq!(app.refused_key, Some(taken));
            assert_ne!(app.mode, InteractionMode::Idle);
        }
        // Its own key is no clash
        app.capture_key(Keycode::F6);
        assert_eq!(app.mode, InteractionMode::Idle);

        app.wait_for_key(InteractionMode::SettingClickKey);
        app.capture_key(Keycode::F6);
        assert_eq!(app.click_btn, ClickButton::Mouse(rdev::Button::Left));
        app.capture_key(Keycode::Q);
        assert_eq!(app.click_btn, ClickButton::Key(Key::KeyQ));
    }

    #[test]
    fn cancelling_the_bar_brings_the_old_point_back() {
        let ctx = egui::Context::default();
        let mut app = app();
        let press = |key| Press {
            key,
            mouse: (640, 400),
        };
        let coords = |app: &RustyAutoClickerApp| (app.parsed_click_coord(), app.click_position);

        app.enter_coordinate_setting(&ctx);
        app.click_x_str = "5".to_owned(); // it follows the mouse
        app.handle_press(&ctx, press(Some(Keycode::Q)));
        assert_eq!(app.mode, InteractionMode::SettingCoord);
        app.handle_press(&ctx, press(Some(Keycode::Escape)));
        assert_eq!(app.mode, InteractionMode::Idle);
        assert_eq!(coords(&app), ((0.0, 0.0), ClickPosition::Mouse));

        for confirm in [None, Some(Keycode::F8)] {
            app.set_click_coord((1, 1));
            app.enter_coordinate_setting(&ctx);
            app.handle_press(&ctx, press(confirm));
            assert_eq!(app.mode, InteractionMode::Idle);
            assert_eq!(coords(&app), ((640.0, 400.0), ClickPosition::Coord));
        }
    }

    #[test]
    fn the_key_that_clicked_the_button_is_not_the_answer() {
        let mut app = app();
        app.wait_for_key(InteractionMode::SettingHotkey(Hotkey::Hold));
        app.clicked_with = vec![egui::Key::Enter];
        app.capture_key(Keycode::Enter);
        assert_eq!((app.key_hold, app.refused_key), (Keycode::F7, None));
        app.clicked_with.clear(); // released
        app.capture_key(Keycode::Enter);
        assert_eq!(app.key_hold, Keycode::Enter);
    }

    #[test]
    fn a_key_that_cannot_be_pressed_is_refused() {
        let mut app = app();
        app.wait_for_key(InteractionMode::SettingClickKey);
        app.capture_key(Keycode::RMeta);
        let is_refused = app.refused_key == Some(Keycode::RMeta);
        assert_eq!(is_refused, !can_press(Key::MetaRight));
    }

    #[test]
    fn quitting_during_set_keeps_the_old_point() {
        let mut app = app();
        app.set_click_coord((7, 8));
        app.enter_coordinate_setting(&egui::Context::default());
        app.click_x_str = "640".to_owned(); // it follows the mouse
        assert_eq!(app.setup().click_x_str, "7");
    }

    #[test]
    fn escape_closes_a_window_but_first_cancels_the_change_of_a_key() {
        let ctx = egui::Context::default();
        let mut app = app();
        let escape = Press {
            key: Some(Keycode::Escape),
            mouse: (0, 0),
        };
        app.hotkey_window_open = true;
        app.wait_for_key(InteractionMode::SettingHotkey(Hotkey::Hold));
        app.handle_press(&ctx, escape);
        assert!(app.hotkey_window_open && app.is_idle());
        app.handle_press(&ctx, escape);
        assert!(!app.hotkey_window_open);
    }

    #[test]
    fn hotkeys_are_off_while_a_window_is_open_or_a_key_is_awaited() {
        let mut app = app();
        assert!(app.orders().accepts_hotkeys);
        app.options_window_open = true;
        assert!(!app.orders().accepts_hotkeys);
        app.options_window_open = false;
        app.wait_for_key(InteractionMode::SettingClickKey);
        assert!(!app.orders().accepts_hotkeys);

        // They have to stop a run
        app.mode = InteractionMode::Idle;
        app.status.activity = Activity::Running;
        assert!(app.orders().accepts_hotkeys);
    }
}
