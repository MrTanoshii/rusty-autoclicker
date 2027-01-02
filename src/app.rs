use std::time::{Duration, Instant};

use device_query::Keycode;
use eframe::{
    egui::{self, FontData, FontFamily, FontInsert, FontPriority, FontTweak, InsertFontFamily},
    epaint::FontId,
};
use rdev::Key;

use crate::{
    defines::*,
    engine::{Activity, Engine, Orders, Status},
    gpu,
    keys::key_from_keycode,
    settings::{self, Settings, Setup},
    types::{AppMode, ClickButton, ClickInfo, ClickPosition, ClickType, Hotkey, InteractionMode},
    utils::{MonitorArea, interval_ms, sanitize_i64_string, sanitize_string},
};

pub struct RustyAutoClickerApp {
    /// Reads the mouse and keyboard, and sends the clicks
    pub engine: Engine,
    /// What the engine was doing at the last pass
    pub status: Status,

    // Text input strings
    pub hr_str: String,
    pub min_str: String,
    pub sec_str: String,
    pub ms_str: String,
    pub hold_str: String,
    /// Whether a run goes on until it is stopped, rather than for `click_amount_str` clicks
    pub click_forever: bool,
    pub click_amount_str: String,
    pub click_x_str: String,
    pub click_y_str: String,

    // Options
    pub settings: Settings,
    /// Whether this computer has two kinds of graphics card to choose from
    pub has_gpu_choice: bool,

    /// Whether the window was drawn since the last pass
    pub is_drawn: bool,

    // Hotkeys
    pub key_autoclick: Keycode,
    pub key_set_coord: Keycode,
    pub key_hold: Keycode,
    /// The key that was just refused, as it already has another use
    pub refused_key: Option<Keycode>,
    /// The keys that clicked the button which waits for one, until they are released
    pub clicked_with: Vec<egui::Key>,

    // Interaction state (mutually exclusive)
    pub mode: InteractionMode,

    // App mode
    pub app_mode: AppMode,

    // Window state
    pub hotkey_window_open: bool,
    pub options_window_open: bool,
    /// Whether the "Options" window is asking to confirm the reset
    pub confirming_reset: bool,
    /// Where the window was before "Set" moved it. Unknown on Wayland
    pub window_position: Option<egui::Pos2>,
    /// The X and Y fields before "Set", for when it is cancelled
    pub coords_before: (String, String),

    // Monitor layout, for stopping in a corner, and when it was read
    pub monitors: Vec<MonitorArea>,
    pub monitors_read: Option<Instant>,

    // Enums
    pub click_btn: ClickButton,
    pub click_key: Key,
    pub click_type: ClickType,
    pub click_position: ClickPosition,
}

impl RustyAutoClickerApp {
    fn with(ctx: &egui::Context, settings: Settings, setup: Setup) -> Self {
        Self {
            engine: Engine::new(ctx.clone()),
            status: Status::default(),

            // Text input strings
            hr_str: setup.hr_str,
            min_str: setup.min_str,
            sec_str: setup.sec_str,
            ms_str: setup.ms_str,
            hold_str: setup.hold_str,
            click_forever: setup.click_forever.unwrap_or(true),
            click_amount_str: setup.click_amount_str,
            click_x_str: setup.click_x_str,
            click_y_str: setup.click_y_str,

            // Options
            settings,
            has_gpu_choice: false,

            is_drawn: false,

            // Hotkeys
            key_autoclick: setup.key_autoclick.unwrap_or(HOTKEY_AUTOCLICK),
            key_set_coord: setup.key_set_coord.unwrap_or(HOTKEY_SET_COORD),
            key_hold: setup.key_hold.unwrap_or(HOTKEY_HOLD),
            refused_key: None,
            clicked_with: Vec::new(),

            // Interaction state
            mode: InteractionMode::Idle,

            // App mode
            app_mode: setup.app_mode,

            // Window state
            hotkey_window_open: false,
            options_window_open: false,
            confirming_reset: false,
            window_position: None,
            coords_before: Default::default(),

            // Monitor layout
            monitors: Vec::new(),
            monitors_read: None,

            // Enums
            click_btn: setup.click_btn,
            click_key: setup.click_key,
            click_type: setup.click_type,
            click_position: setup.click_position,
        }
    }
}

impl RustyAutoClickerApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let ctx = &cc.egui_ctx;
        add_icon_fonts(ctx);

        // The window is sized for this spacing: egui's own default (roomier since
        // 0.37) pushes the START and HOLD buttons out of it
        ctx.all_styles_mut(|style| {
            style.spacing.item_spacing = egui::vec2(8.0, 3.0);
            style.spacing.button_padding = egui::vec2(4.0, 1.0);
            style.spacing.interact_size = egui::vec2(40.0, 18.0);
        });

        let mut style = (*ctx.global_style()).clone();
        let font = FontId {
            size: FONT_SIZE,
            family: FONT_FAMILY,
        };
        style.override_font_id = Some(font);
        ctx.set_global_style(style);

        let (settings, setup) = cc.storage.map(settings::load).unwrap_or_default();
        let mut app = Self::with(ctx, settings, setup);
        app.has_gpu_choice = cc.wgpu_render_state.as_ref().is_some_and(gpu::has_choice);
        app.apply_window_level(ctx);
        app
    }

    /// The values to save, as they are now.
    pub fn setup(&self) -> Setup {
        // Not where the mouse happens to be during "Set"
        let (click_x_str, click_y_str) = match self.mode {
            InteractionMode::SettingCoord => self.coords_before.clone(),
            _ => (self.click_x_str.clone(), self.click_y_str.clone()),
        };
        Setup {
            hr_str: self.hr_str.clone(),
            min_str: self.min_str.clone(),
            sec_str: self.sec_str.clone(),
            ms_str: self.ms_str.clone(),
            hold_str: self.hold_str.clone(),
            click_forever: Some(self.click_forever),
            click_amount_str: self.click_amount_str.clone(),
            click_x_str,
            click_y_str,
            app_mode: self.app_mode,
            click_btn: self.click_btn,
            click_key: self.click_key,
            click_type: self.click_type,
            click_position: self.click_position,
            key_autoclick: Some(self.key_autoclick),
            key_set_coord: Some(self.key_set_coord),
            key_hold: Some(self.key_hold),
        }
    }

    /// Put every option, value and hotkey back to its default.
    pub fn reset_to_defaults(&mut self, ctx: &egui::Context) {
        let setup = Setup::default();
        self.hr_str = setup.hr_str;
        self.min_str = setup.min_str;
        self.sec_str = setup.sec_str;
        self.ms_str = setup.ms_str;
        self.hold_str = setup.hold_str;
        self.click_forever = true;
        self.click_amount_str = setup.click_amount_str;
        self.click_x_str = setup.click_x_str;
        self.click_y_str = setup.click_y_str;
        self.app_mode = setup.app_mode;
        self.click_btn = setup.click_btn;
        self.click_key = setup.click_key;
        self.click_type = setup.click_type;
        self.click_position = setup.click_position;
        self.key_autoclick = HOTKEY_AUTOCLICK;
        self.key_set_coord = HOTKEY_SET_COORD;
        self.key_hold = HOTKEY_HOLD;

        self.settings = Settings::default();
        self.apply_window_level(ctx);
    }

    /// Keep the window on top of others, or not, as the option says.
    pub fn apply_window_level(&self, ctx: &egui::Context) {
        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
            if self.settings.always_on_top {
                egui::WindowLevel::AlwaysOnTop
            } else {
                egui::WindowLevel::Normal
            },
        ));
    }

    /// Whether the hotkeys or options window is open. Runs and holds can't start then.
    pub fn is_window_open(&self) -> bool {
        self.hotkey_window_open || self.options_window_open
    }

    /// Whether an autoclick run is currently in progress.
    pub fn is_autoclicking(&self) -> bool {
        self.status.activity == Activity::Running
    }

    /// Whether a button is currently held down via click-and-hold.
    pub fn is_holding(&self) -> bool {
        self.status.activity == Activity::Holding
    }

    /// Whether interactive widgets should be disabled: an autoclick run or a
    /// click-and-hold is in progress, or the hotkeys or options window is open.
    pub fn is_busy(&self) -> bool {
        self.is_autoclicking() || self.is_holding() || self.is_window_open()
    }

    /// Whether the app is idle: not clicking or holding, and not in any key-capture or
    /// coordinate-setting mode.
    pub fn is_idle(&self) -> bool {
        self.mode == InteractionMode::Idle && self.status.activity == Activity::Idle
    }

    /// Disable the remaining widgets in `ui`'s current container while the app
    /// [`is_busy`](Self::is_busy). egui's `disable()` can't be undone for that
    /// container.
    pub fn disable_if_busy(&self, ui: &mut egui::Ui) {
        if self.is_busy() {
            ui.disable();
        }
    }

    /// Label for the start/stop autoclick button, e.g. `🖱 START (F6)` or `🖱 STOP (F6)`.
    pub fn autoclick_button_label(&self) -> String {
        let verb = if self.is_autoclicking() {
            "STOP"
        } else {
            "START"
        };
        format!("🖱 {verb} ({})", self.key_autoclick)
    }

    /// Label for the click-and-hold button, e.g. `HOLD (F7)` or `RELEASE (F7)`.
    pub fn hold_button_label(&self) -> String {
        let verb = if self.is_holding() { "RELEASE" } else { "HOLD" };
        format!("{verb} ({})", self.key_hold)
    }

    pub const fn hotkey(&self, hotkey: Hotkey) -> Keycode {
        match hotkey {
            Hotkey::Autoclick => self.key_autoclick,
            Hotkey::Hold => self.key_hold,
            Hotkey::SetCoord => self.key_set_coord,
        }
    }

    /// What a keyboard key already does as a hotkey, if anything.
    pub fn hotkey_on(&self, key: Key) -> Option<Hotkey> {
        let is_on = |hotkey: &Hotkey| key_from_keycode(self.hotkey(*hotkey)) == Some(key);
        Hotkey::ALL.into_iter().find(is_on)
    }

    /// What a key can't be used for `hotkey` for: another hotkey, or being the key to press.
    pub fn other_use(&self, keycode: Keycode, hotkey: Hotkey) -> Option<&'static str> {
        if key_from_keycode(keycode) == Some(self.click_key) {
            return Some("the key to press");
        }
        let mut others = Hotkey::ALL.into_iter().filter(|other| *other != hotkey);
        let other = others.find(|other| self.hotkey(*other) == keycode)?;
        Some(other.name())
    }

    pub const fn set_hotkey(&mut self, hotkey: Hotkey, keycode: Keycode) {
        match hotkey {
            Hotkey::Autoclick => self.key_autoclick = keycode,
            Hotkey::Hold => self.key_hold = keycode,
            Hotkey::SetCoord => self.key_set_coord = keycode,
        }
    }

    /// Wait for a key to be pressed, either for a hotkey or to be the one that is clicked.
    pub fn wait_for_key(&mut self, mode: InteractionMode) {
        self.mode = mode;
        self.refused_key = None;
    }

    /// Wait for a key after a click on a button, which may itself have been clicked with a key.
    pub fn ask_for_key(&mut self, ui: &egui::Ui, mode: InteractionMode) {
        self.wait_for_key(mode);
        self.clicked_with = ui.input(|input| {
            let keys = [egui::Key::Enter, egui::Key::Space].into_iter();
            keys.filter(|key| input.key_down(*key)).collect()
        });
    }

    /// Sanitize all numeric input strings in place: the time, amount, and
    /// delay fields accept digits only; the X/Y coordinate fields accept a
    /// signed integer.
    pub fn sanitize_inputs(&mut self) {
        sanitize_string(&mut self.hr_str, INPUT_LEN_TIME);
        sanitize_string(&mut self.min_str, INPUT_LEN_TIME);
        sanitize_string(&mut self.sec_str, INPUT_LEN_TIME);
        sanitize_string(&mut self.ms_str, INPUT_LEN_TIME);
        sanitize_string(&mut self.hold_str, INPUT_LEN_TIME);
        sanitize_string(&mut self.click_amount_str, INPUT_LEN_AMOUNT);
        sanitize_i64_string(&mut self.click_x_str, INPUT_LEN_COORD);
        sanitize_i64_string(&mut self.click_y_str, INPUT_LEN_COORD);
        sanitize_string(&mut self.settings.start_delay_str, INPUT_LEN_DELAY);
    }

    /// Total click interval in milliseconds, parsed from the hr/min/sec/ms fields.
    pub fn parsed_interval_ms(&self) -> u64 {
        interval_ms(
            self.hr_str.parse().unwrap_or_default(),
            self.min_str.parse().unwrap_or_default(),
            self.sec_str.parse().unwrap_or_default(),
            self.ms_str.parse().unwrap_or_default(),
        )
    }

    /// The number of clicks on the "Click Amount" line, at least one.
    pub fn parsed_click_amount(&self) -> u64 {
        self.click_amount_str.parse().unwrap_or(1).max(1)
    }

    /// How long each hold of a run lasts.
    pub fn parsed_hold(&self) -> Duration {
        Duration::from_secs(self.hold_str.parse().unwrap_or_default())
    }

    /// How long a run waits before it starts.
    pub fn parsed_start_delay(&self) -> Duration {
        Duration::from_secs(self.settings.start_delay_str.parse().unwrap_or_default())
    }

    /// Target click coordinates, parsed from the X/Y fields.
    pub fn parsed_click_coord(&self) -> (f64, f64) {
        (
            self.click_x_str.parse().unwrap_or_default(),
            self.click_y_str.parse().unwrap_or_default(),
        )
    }

    /// Enter the coordinate setting mode
    ///
    /// # Arguments
    ///
    /// * `ctx` - The ctx to manipulate
    pub fn enter_coordinate_setting(&mut self, ctx: &egui::Context) {
        self.mode = InteractionMode::SettingCoord;
        self.coords_before = (self.click_x_str.clone(), self.click_y_str.clone());
        self.window_position = ctx.input(|input| input.viewport().outer_rect.map(|r| r.min));
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(COORDS_BAR_SIZE.into()));
        ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(false));
        // Whatever the option says: the bar follows the mouse over other windows
        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
            egui::WindowLevel::AlwaysOnTop,
        ));
    }

    /// Make frame follow cursor with an offset
    ///
    /// # Arguments
    ///
    /// * `ctx` - The ctx to set the window position on
    pub fn follow_cursor(&mut self, ctx: &egui::Context) {
        let offset = egui::Vec2 { x: 15f32, y: 15f32 };
        let (click_x, click_y) = self.parsed_click_coord();
        let mouse = egui::pos2(click_x as f32, click_y as f32) / mouse_unit(ctx);
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(mouse + offset));
    }

    /// Exit the coordinate setting mode
    ///
    /// # Arguments
    ///
    /// * `ctx` - The ctx to manipulate
    /// * `confirmed` - Whether to keep the new coordinates, rather than the old ones
    pub fn exit_coordinate_setting(&mut self, ctx: &egui::Context, confirmed: bool) {
        ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(
            WINDOW_WIDTH,
            WINDOW_HEIGHT,
        )));
        if let Some(position) = self.window_position {
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(position));
        }
        self.apply_window_level(ctx);

        self.mode = InteractionMode::Idle;
        if confirmed {
            self.click_position = ClickPosition::Coord;
        } else {
            (self.click_x_str, self.click_y_str) = std::mem::take(&mut self.coords_before);
        }
    }

    /// Click at this point from now on.
    pub fn set_click_coord(&mut self, (x, y): (i32, i32)) {
        self.click_x_str = x.to_string();
        self.click_y_str = y.to_string();
        self.click_position = ClickPosition::Coord;
    }

    /// What the engine has to know, as it is now.
    pub fn orders(&self) -> Orders {
        Orders {
            app_mode: self.app_mode,
            click: ClickInfo {
                click_btn: self.click_btn,
                click_coord: self.parsed_click_coord(),
                click_position: self.click_position,
                click_type: self.click_type,
                hold: self.parsed_hold(),
            },
            interval_ms: self.parsed_interval_ms(),
            amount: (!self.click_forever).then(|| self.parsed_click_amount()),
            start_delay: self.parsed_start_delay(),
            key_autoclick: self.key_autoclick,
            key_hold: self.key_hold,
            key_set_coord: self.key_set_coord,
            accepts_hotkeys: self.mode == InteractionMode::Idle && !self.is_window_open(),
            corner_stop: self.settings.corner_stop,
            monitors: self.monitors.clone(),
            shows_devices: self.settings.show_info,
        }
    }

    /// Start a run or hold by a click on our own window.
    pub fn start(&self, activity: Activity) {
        self.engine.set_orders(self.orders());
        self.engine.start_by_mouse(activity);
    }

    /// Press this keyboard key instead of a mouse button.
    pub fn set_click_key(&mut self, key: Key) {
        self.click_key = key;
        self.click_btn = ClickButton::Key(key);
    }
}

/// How many units of the mouse position make one of the window's: macOS gives it in points, the
/// others in pixels.
pub fn mouse_unit(ctx: &egui::Context) -> f32 {
    if cfg!(target_os = "macos") {
        1.0
    } else {
        ctx.pixels_per_point()
    }
}

/// Add the fonts that hold the icons, for the characters the text fonts lack.
fn add_icon_fonts(ctx: &egui::Context) {
    for (name, data, scale) in ICON_FONTS {
        let tweak = FontTweak {
            scale,
            ..Default::default()
        };
        let families =
            [FontFamily::Monospace, FontFamily::Proportional].map(|family| InsertFontFamily {
                family,
                priority: FontPriority::Lowest,
            });
        ctx.add_font(FontInsert::new(
            name,
            FontData::from_static(data).tweak(tweak),
            families.into(),
        ));
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, path::Path};

    use super::*;

    /// The non-ASCII characters in the code below `dir`, comment lines left out.
    fn icons_in_code(dir: &Path) -> Vec<char> {
        let mut icons = Vec::new();
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                icons.extend(icons_in_code(&path));
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                let code = fs::read_to_string(&path).unwrap();
                let lines = code.lines().filter(|l| !l.trim_start().starts_with("//"));
                icons.extend(lines.flat_map(str::chars).filter(|c| !c.is_ascii()));
            }
        }
        icons
    }

    #[test]
    fn every_icon_is_in_a_font() {
        let mut icons = icons_in_code(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"));
        icons.push('\u{26A0}'); // the warning sign in egui's debug build label

        let ctx = egui::Context::default();
        add_icon_fonts(&ctx);

        for family in [FontFamily::Monospace, FontFamily::Proportional] {
            let font = FontId::new(FONT_SIZE, family);
            let missing: String = ctx.fonts_mut(|fonts| {
                let is_missing = |icon: &char| !fonts.has_glyph(&font, *icon);
                icons.iter().copied().filter(is_missing).collect()
            });
            assert!(missing.is_empty(), "not in {:?}: {missing}", font.family);
        }
    }
}
