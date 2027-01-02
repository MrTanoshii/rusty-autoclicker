use std::time::{Duration, Instant};

use device_query::{DeviceQuery, DeviceState, Keycode, MouseState};
use eframe::egui;

use crate::{
    RustyAutoClickerApp,
    app::Devices,
    defines::MONITORS_REFRESH_MS,
    keys::{key_from_keycode, newly_pressed},
    settings,
    types::{ClickInfo, ClickPosition, InteractionMode},
    utils::{MonitorArea, autoclick, click_due, desktop_origin, in_screen_corner, set_move_origin},
};

#[cfg(test)]
mod screenshots;
mod sections;
mod windows;

impl RustyAutoClickerApp {
    /// Poll the current mouse and keyboard state, caching the mouse snapshot so
    /// `ui` can display it while all device polling stays in `logic`. `None` if the
    /// system refuses access to them.
    fn poll_devices(&mut self) -> Option<(MouseState, Vec<Keycode>)> {
        if matches!(self.devices, Devices::Unknown) {
            // Not `DeviceState::new`, which crashes the app when it is refused
            self.devices = DeviceState::checked_new().map_or(Devices::Refused, Devices::Ready);
        }
        let Devices::Ready(device_state) = &self.devices else {
            return None;
        };
        let (mouse, keys) = (device_state.get_mouse(), device_state.get_keys());
        self.mouse = mouse.clone();
        Some((mouse, keys))
    }

    /// Let a run or hold that was started by mouse begin once the mouse has left our
    /// window. A window that isn't drawn gets no news of the mouse, and isn't under it.
    fn check_mouse_left(&mut self, ctx: &egui::Context) {
        let was_drawn = std::mem::take(&mut self.is_drawn);
        if !self.waits_for_leave || (was_drawn && ctx.input(|input| input.pointer.has_pointer())) {
            return;
        }
        self.waits_for_leave = false;
        if self.is_holding() {
            self.press_hold();
        } else if self.is_autoclicking() {
            // A full interval from here, as the mouse is still on its way
            self.last_click = Some(self.run_start.max(Instant::now()));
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

    /// Stop the run or hold once the mouse is in a corner of the screen, if that
    /// option is on. Not when the clicks themselves go to a corner.
    fn stop_in_corner(&mut self, mouse: (i32, i32), click_coord: (f64, f64)) {
        if !self.settings.corner_stop || !in_screen_corner(mouse, &self.monitors) {
            return;
        }
        let target = (click_coord.0 as i32, click_coord.1 as i32);
        if self.click_position == ClickPosition::Coord && in_screen_corner(target, &self.monitors) {
            return;
        }
        if self.is_autoclicking() {
            self.mode = InteractionMode::Idle;
        } else if self.is_holding() {
            self.stop_hold();
        }
    }

    /// Close the hotkeys or options window when Escape is pressed, but only while the app is idle:
    /// while it waits for a key, Escape cancels that.
    fn handle_window_escape(&mut self, pressed: Option<Keycode>) {
        if pressed == Some(Keycode::Escape) && self.is_idle() {
            self.hotkey_window_open = false;
            self.options_window_open = false;
        }
    }

    /// Toggle autoclicking when the configured hotkey is pressed and released.
    fn handle_autoclick_toggle(&mut self, keys: &[Keycode]) {
        if keys.contains(&self.key_autoclick) {
            self.key_pressed_autoclick = true;
        } else if self.key_pressed_autoclick {
            self.key_pressed_autoclick = false;
            if self.is_autoclicking() {
                self.mode = InteractionMode::Idle;
            } else if self.is_idle() && !self.is_window_open() {
                // Start autoclick, first click is instantaneous
                self.start_autoclick(false);
            }
        }
    }

    /// Toggle click-and-hold when the configured hotkey is pressed and released:
    /// press the selected button down, then release it on the next press.
    fn handle_hold_toggle(&mut self, keys: &[Keycode]) {
        if keys.contains(&self.key_hold) {
            self.key_pressed_hold = true;
        } else if self.key_pressed_hold {
            self.key_pressed_hold = false;
            if self.is_holding() {
                self.stop_hold();
            } else if self.is_idle() && !self.is_window_open() {
                self.start_hold(false);
            }
        }
    }

    /// Fire a click if the interval has elapsed, advancing the counter and
    /// stopping when the requested amount is reached. Returns `true` if a click
    /// was dispatched this pass.
    fn dispatch_click(
        &mut self,
        now: Instant,
        interval: u64,
        click_amount: u64,
        click_coord: (f64, f64),
        mouse_coord: (i32, i32),
    ) -> bool {
        if !self.is_autoclicking()
            || self.waits_for_leave
            || now < self.run_start
            || !click_due(self.last_click, now, self.next_interval)
        {
            return false;
        }

        #[cfg(debug_assertions)]
        println!(
            "{:?} {:?} Click: {:?}",
            self.click_type,
            self.click_btn,
            self.last_click
                .map(|last_click| now.saturating_duration_since(last_click))
        );
        self.last_click = Some(Instant::now());
        self.draw_next_interval();

        autoclick(
            self.app_mode,
            ClickInfo {
                click_btn: self.click_btn,
                click_coord,
                click_position: self.click_position,
                click_type: self.click_type,
            },
            mouse_coord,
            interval,
            self.rng_thread.clone(),
        );

        // Increment click counter and stop autoclicking if completed
        self.click_counter += 1u64;
        if click_amount != 0u64 && self.click_counter >= click_amount {
            self.mode = InteractionMode::Idle;
        }
        true
    }

    /// Take the next key that is pressed for whatever waits for one. Escape cancels. A key that
    /// already has another use is refused, and so is one that `rdev` can't press.
    fn capture_key(&mut self, pressed: Option<Keycode>) {
        let waits = matches!(
            self.mode,
            InteractionMode::SettingHotkey(_) | InteractionMode::SettingClickKey
        );
        let Some(keycode) = pressed.filter(|_| waits) else {
            return;
        };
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
                let Some(key) = key_from_keycode(keycode) else {
                    return;
                };
                let is_taken = self.hotkey_on(key).is_some();
                if !is_taken {
                    self.set_click_key(key);
                }
                is_taken
            }
            _ => return,
        };
        if is_taken {
            self.refused_key = Some(keycode);
        } else {
            self.mode = InteractionMode::Idle;
        }
    }

    /// Save where the mouse is as the point to click, from whatever window the hotkey is pressed in.
    fn handle_set_coord(&mut self, pressed: Option<Keycode>, mouse: &MouseState) {
        if pressed == Some(self.key_set_coord) && self.is_idle() && !self.is_window_open() {
            self.set_click_coord(mouse.coords);
        }
    }

    /// Track the cursor while setting coordinates. A left click or the hotkey confirms, Escape
    /// cancels.
    fn update_coordinate_setting(
        &mut self,
        ctx: &egui::Context,
        mouse: &MouseState,
        pressed: Option<Keycode>,
    ) {
        if pressed == Some(Keycode::Escape) {
            self.exit_coordinate_setting(ctx, false);
            return;
        }
        self.click_x_str = mouse.coords.0.to_string();
        self.click_y_str = mouse.coords.1.to_string();
        if mouse.button_pressed[1] || pressed == Some(self.key_set_coord) {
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
        // Print time to between start of old and new frames
        #[cfg(debug_assertions)]
        println!(
            "Frame delta: {:?}",
            Instant::now()
                .checked_duration_since(self.frame_start)
                .unwrap()
        );

        self.frame_start = Instant::now();

        // Poll input devices (mouse snapshot is cached for `ui` to display)
        let Some((mouse, keys)) = self.poll_devices() else {
            return;
        };

        // Sanitize the numeric input strings, then parse the values needed this pass
        self.sanitize_inputs();
        let interval = self.parsed_interval_ms();
        let click_amount = self.parsed_click_amount();
        let click_coord = self.parsed_click_coord();

        let pressed = newly_pressed(self.keys_pressed.as_deref().unwrap_or_default(), &keys);
        self.handle_window_escape(pressed);

        // Before the toggles, which may move the mouse right away
        self.update_move_origin(frame);
        self.update_monitors(frame);

        // Sample the clock once, before the toggle, and reuse it for the click timing
        let update_now = Instant::now();
        self.handle_autoclick_toggle(&keys);
        self.handle_hold_toggle(&keys);
        self.handle_set_coord(pressed, &mouse);
        self.stop_in_corner(mouse.coords, click_coord);
        self.check_mouse_left(ctx);

        // At most one of these runs per pass (mutually exclusive)
        if !self.dispatch_click(
            update_now,
            interval,
            click_amount,
            click_coord,
            mouse.coords,
        ) {
            if matches!(self.mode, InteractionMode::SettingCoord) {
                self.update_coordinate_setting(ctx, &mouse, pressed);
            } else {
                self.capture_key(pressed);
            }
        }

        // Save state of pressed keys
        self.keys_pressed = Some(keys.clone());

        // Keep updating frame
        ctx.request_repaint();

        // Print time to process frame
        #[cfg(debug_assertions)]
        println!(
            "Frame time: {:?}",
            Instant::now()
                .checked_duration_since(self.frame_start)
                .unwrap()
        );
    }

    /// Called each time the UI needs repainting, but only while the window is visible.
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // Cheap `Arc`-handle clone of the context so helpers/windows can use it without
        // conflicting with the `&mut ui` borrows taken by `show`.
        let ctx = ui.ctx().clone();
        self.is_drawn = true;

        if matches!(self.devices, Devices::Refused) {
            self.show_access_refused(ui);
            return;
        }

        if matches!(self.mode, InteractionMode::SettingCoord) {
            self.show_coords_bar(ui);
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
    }
}

#[cfg(test)]
mod tests {
    use std::mem::ManuallyDrop;

    use eframe::CreationContext;
    use rdev::Key;

    use super::*;
    use crate::types::{ClickButton, Hotkey};

    /// Never dropped: that calls `release_pressed`, which tests must not do
    fn app() -> ManuallyDrop<RustyAutoClickerApp> {
        let context = CreationContext::_new_kittest(egui::Context::default());
        ManuallyDrop::new(RustyAutoClickerApp::new(&context))
    }

    #[test]
    fn a_hotkey_changes_to_the_pressed_key() {
        let mut app = app();
        app.wait_for_key(InteractionMode::SettingHotkey(Hotkey::Hold));
        app.capture_key(None);
        assert_eq!(app.mode, InteractionMode::SettingHotkey(Hotkey::Hold));
        app.capture_key(Some(Keycode::F9));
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
            app.capture_key(Some(Keycode::Escape));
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
            app.capture_key(Some(taken));
            assert_eq!(app.refused_key, Some(taken));
            assert_ne!(app.mode, InteractionMode::Idle);
        }
        // Its own key is no clash
        app.capture_key(Some(Keycode::F6));
        assert_eq!(app.mode, InteractionMode::Idle);

        app.wait_for_key(InteractionMode::SettingClickKey);
        app.capture_key(Some(Keycode::F6));
        assert_eq!(app.click_btn, ClickButton::Mouse(rdev::Button::Left));
        app.capture_key(Some(Keycode::Q));
        assert_eq!(app.click_btn, ClickButton::Key(Key::KeyQ));
    }

    #[test]
    fn the_hotkey_saves_the_mouse_position_only_while_idle() {
        let mut app = app();
        let mouse = MouseState {
            coords: (-40, 300),
            button_pressed: vec![false; 5],
        };
        app.mode = InteractionMode::Autoclicking;
        app.handle_set_coord(Some(Keycode::F8), &mouse);
        assert_eq!(app.click_position, ClickPosition::Mouse);

        app.mode = InteractionMode::Idle;
        app.handle_set_coord(Some(Keycode::F8), &mouse);
        assert_eq!(app.click_position, ClickPosition::Coord);
        assert_eq!(app.parsed_click_coord(), (-40.0, 300.0));
    }

    #[test]
    fn cancelling_the_bar_brings_the_old_point_back() {
        let ctx = egui::Context::default();
        let mut app = app();
        let mouse = MouseState {
            coords: (640, 400),
            button_pressed: vec![false; 5],
        };
        app.enter_coordinate_setting(&ctx);
        app.update_coordinate_setting(&ctx, &mouse, None);
        assert_eq!(app.parsed_click_coord(), (640.0, 400.0));
        app.update_coordinate_setting(&ctx, &mouse, Some(Keycode::Escape));
        assert_eq!(app.parsed_click_coord(), (0.0, 0.0));
        assert_eq!(
            (app.mode, app.click_position),
            (InteractionMode::Idle, ClickPosition::Mouse)
        );

        app.enter_coordinate_setting(&ctx);
        app.update_coordinate_setting(&ctx, &mouse, Some(Keycode::F8));
        assert_eq!(app.parsed_click_coord(), (640.0, 400.0));
        assert_eq!(
            (app.mode, app.click_position),
            (InteractionMode::Idle, ClickPosition::Coord)
        );
    }

    #[test]
    fn keys_pressed_during_a_run_or_hold_change_nothing() {
        let mut app = app();
        for mode in [InteractionMode::Autoclicking, InteractionMode::Holding] {
            app.mode = mode;
            app.capture_key(Some(Keycode::Escape));
            app.capture_key(Some(Keycode::Q));
            assert_eq!(app.mode, mode);
        }
        assert_eq!(app.click_key, Key::Space);
    }
}
