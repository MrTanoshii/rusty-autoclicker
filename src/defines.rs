use device_query::Keycode;
use eframe::egui::FontFamily;

pub const APP_NAME: &str = "Rusty AutoClicker";
pub const APP_ID: &str = "rusty-autoclicker"; // names the folder of the saved settings
pub const APP_ICON: &[u8] = include_bytes!("../assets/icon-64x64.ico");

// Font
pub const FONT_SIZE: f32 = 12.0;
pub const FONT_FAMILY: FontFamily = FontFamily::Monospace;

// Icons in the labels: name, file, and scale to fit the text (see assets/icon-fonts/README.md)
pub const ICON_FONTS: [(&str, &[u8], f32); 2] = [
    (
        "icons-devices",
        include_bytes!("../assets/icon-fonts/icons-devices.ttf"),
        0.90,
    ),
    (
        "icons-symbols",
        include_bytes!("../assets/icon-fonts/icons-symbols.ttf"),
        0.81,
    ),
];

// dimensions of main window
pub const WINDOW_WIDTH: f32 = 440.0;
pub const WINDOW_HEIGHT: f32 = 258.0;

pub const COORDS_BAR_SIZE: (f32, f32) = (400.0, 30.0); // what "Set" shrinks the window to

// pause between the two clicks of a double click
pub const DURATION_DOUBLE_CLICK_MIN: u64 = 30;
pub const DURATION_DOUBLE_CLICK_MAX: u64 = 60;

// humanlike click: how long the button stays pressed
pub const CLICK_HOLD_MEDIAN_MS: f64 = 85.0; // unhurried press
pub const CLICK_HOLD_MEDIAN_FLOOR_MS: f64 = 30.0; // fastest typical press
pub const CLICK_HOLD_INTERVAL_FRAC: f64 = 0.5; // share of the click interval a press may take
pub const CLICK_HOLD_SPREAD: f64 = 0.25; // log-normal spread
pub const CLICK_HOLD_MIN_MS: f64 = 20.0;
pub const CLICK_HOLD_MAX_MS: f64 = 250.0;

// humanlike click: how much the time between two clicks varies
pub const CLICK_INTERVAL_SPREAD: f64 = 0.15; // log-normal spread
pub const CLICK_INTERVAL_SPREAD_LIMIT: f64 = 0.45; // three spreads: about 0.6 to 1.6 times

// humanlike mouse glide: duration
pub const MOUSE_FITTS_BASE_MS: f64 = 309.0; // Fitts's law, fitted on recorded human movements
pub const MOUSE_FITTS_PER_BIT_MS: f64 = 112.0;
pub const MOUSE_FITTS_TARGET_PX: f64 = 40.0; // assumed width of the clicked target
pub const MOUSE_GLIDE_TIME_SPREAD: f64 = 0.25; // log-normal spread

// humanlike mouse glide: path (AIM, BOW: fraction of distance)
pub const MOUSE_GLIDE_AIM_ALONG_MEAN: f64 = 0.95; // the first movement tends to land short
pub const MOUSE_GLIDE_AIM_ALONG_SD: f64 = 0.04;
pub const MOUSE_GLIDE_AIM_ACROSS_SD: f64 = 0.03;
pub const MOUSE_GLIDE_BOW_SD: f64 = 0.05; // sideways arc
pub const MOUSE_GLIDE_NOISE_SD: f64 = 0.02; // fraction of the distance covered per report
pub const MOUSE_GLIDE_NOISE_DECAY: f64 = 0.8; // noise kept from one report to the next
pub const MOUSE_GLIDE_REPORT_MS: f64 = 8.0; // 125 Hz, the standard USB mouse rate
pub const MOUSE_GLIDE_REPORT_JITTER_MS: f64 = 0.6;

// Default input values
pub const DEFAULT_HR_STR: &str = "0";
pub const DEFAULT_MIN_STR: &str = "0";
pub const DEFAULT_SEC_STR: &str = "0";
pub const DEFAULT_MS_STR: &str = "100";
pub const DEFAULT_CLICK_AMOUNT_STR: &str = "100";
pub const DEFAULT_CLICK_X_STR: &str = "0";
pub const DEFAULT_CLICK_Y_STR: &str = "0";
pub const DEFAULT_HOLD_STR: &str = "5";
pub const DEFAULT_START_DELAY_STR: &str = "0";

// Maximum lengths for sanitized numeric inputs
pub const INPUT_LEN_TIME: usize = 5;
pub const INPUT_LEN_AMOUNT: usize = 7;
pub const INPUT_LEN_COORD: usize = 7;
pub const INPUT_LEN_DELAY: usize = 3;

// Stopping in a corner of the screen
pub const CORNER_SIZE: i32 = 3; // how close to both edges the mouse has to be
pub const MONITORS_REFRESH_MS: u64 = 1000; // how often the monitor layout is read while idle

// Hotkeys
pub const HOTKEY_AUTOCLICK: Keycode = Keycode::F6;
pub const HOTKEY_HOLD: Keycode = Keycode::F7;
pub const HOTKEY_SET_COORD: Keycode = Keycode::F8;

// Reading the mouse and keyboard, and clicking, in the background
pub const WATCH_MS: u64 = 10; // how often the mouse and keyboard are read
pub const WAIT_SLICE_MS: u64 = 10; // how soon a wait notices that it was stopped
pub const CLICK_INTERVAL_MIN_MS: u64 = 1; // what an interval of 0 comes to
pub const INFO_REFRESH_MS: u64 = 50; // how often a moving mouse redraws the window
pub const PROGRESS_REFRESH_MS: u64 = 100; // how often a run or hold redraws it
pub const PRESSES_KEPT: usize = 16; // for a window that isn't drawn
pub const OWN_CLICK_MS: u64 = 300; // how late our window may see the last click of a run
