//! What the app remembers between runs, and the options in the "Options" window.
//!
//! [`Settings`] are the options themselves and are always saved. [`Setup`] is everything else the
//! user can fill in: the main screen and the hotkeys. It is saved only while
//! [`Settings::remember_setup`] is on, and removed from the file once that is turned off.
//!
//! # Design decisions
//!
//! - eframe's storage picks the folder on each system and saves every 30 seconds and on exit. Its
//!   folder is named after [`APP_ID`](crate::defines::APP_ID) and not the window title, which
//!   contains the version: every update would start from scratch.
//! - The window's size and position are not saved: "Set Coords" shrinks and moves the window, and
//!   quitting during it would bring the app back like that.
//! - Hotkeys are saved by name, as `device_query` has no support for `serde`. A hotkey that is
//!   unset or unknown comes back as the default.

use device_query::Keycode;
use eframe::Storage;
use rdev::{Button, Key};
use serde::{Deserialize, Serialize};

use crate::{
    defines::*,
    types::{AppMode, ClickButton, ClickPosition, ClickType},
};

const KEY_SETTINGS: &str = "settings";
const KEY_SETUP: &str = "setup";

/// The options in the "Options" window.
#[derive(Serialize, Deserialize, PartialEq, Debug, Clone)]
#[serde(default)]
pub struct Settings {
    pub always_on_top: bool,
    /// Whether the [`Setup`] is saved
    pub remember_setup: bool,
    /// Whether the mouse in a corner of the screen stops a run or hold
    pub corner_stop: bool,
    /// Whether the mouse position and the pressed buttons and keys are shown
    pub show_info: bool,
    /// Seconds before a run starts
    pub start_delay_str: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            always_on_top: false,
            remember_setup: true,
            corner_stop: false,
            show_info: true,
            start_delay_str: DEFAULT_START_DELAY_STR.to_owned(),
        }
    }
}

/// The values on the main screen, and the hotkeys.
#[derive(Serialize, Deserialize, PartialEq, Debug, Clone)]
#[serde(default)]
pub struct Setup {
    pub hr_str: String,
    pub min_str: String,
    pub sec_str: String,
    pub ms_str: String,
    pub click_amount_str: String,
    pub click_x_str: String,
    pub click_y_str: String,
    pub app_mode: AppMode,
    pub click_btn: ClickButton,
    /// The keyboard key on the "Click Button" line, also while a mouse button is selected
    pub click_key: Key,
    pub click_type: ClickType,
    pub click_position: ClickPosition,
    #[serde(with = "key_name")]
    pub key_autoclick: Option<Keycode>,
    #[serde(with = "key_name")]
    pub key_set_coord: Option<Keycode>,
    #[serde(with = "key_name")]
    pub key_hold: Option<Keycode>,
}

impl Default for Setup {
    fn default() -> Self {
        Self {
            hr_str: DEFAULT_HR_STR.to_owned(),
            min_str: DEFAULT_MIN_STR.to_owned(),
            sec_str: DEFAULT_SEC_STR.to_owned(),
            ms_str: DEFAULT_MS_STR.to_owned(),
            click_amount_str: DEFAULT_CLICK_AMOUNT_STR.to_owned(),
            click_x_str: DEFAULT_CLICK_X_STR.to_owned(),
            click_y_str: DEFAULT_CLICK_Y_STR.to_owned(),
            app_mode: AppMode::Bot,
            click_btn: ClickButton::Mouse(Button::Left),
            click_key: Key::Space,
            click_type: ClickType::Single,
            click_position: ClickPosition::Mouse,
            key_autoclick: HOTKEY_AUTOCLICK,
            key_set_coord: HOTKEY_SET_COORD,
            key_hold: HOTKEY_HOLD,
        }
    }
}

/// A hotkey as its name, or an empty text when it is unset.
mod key_name {
    use super::*;

    pub fn serialize<S: serde::Serializer>(
        key: &Option<Keycode>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&key.map(|key| key.to_string()).unwrap_or_default())
    }

    pub fn deserialize<'de, D: serde::Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<Keycode>, D::Error> {
        Ok(String::deserialize(deserializer)?.parse().ok())
    }
}

/// Read what was saved, with the default for whatever is missing or unreadable.
pub fn load(storage: &dyn Storage) -> (Settings, Setup) {
    let settings: Settings = eframe::get_value(storage, KEY_SETTINGS).unwrap_or_default();
    let mut setup: Setup = if settings.remember_setup {
        eframe::get_value(storage, KEY_SETUP).unwrap_or_default()
    } else {
        Setup::default()
    };
    setup.key_autoclick = setup.key_autoclick.or(HOTKEY_AUTOCLICK);
    setup.key_set_coord = setup.key_set_coord.or(HOTKEY_SET_COORD);
    setup.key_hold = setup.key_hold.or(HOTKEY_HOLD);
    // Saved before the key had a place of its own
    if let ClickButton::Key(key) = setup.click_btn {
        setup.click_key = key;
    }
    (settings, setup)
}

/// Save the settings, and the setup if it is to be remembered.
pub fn store(storage: &mut dyn Storage, settings: &Settings, setup: &Setup) {
    eframe::set_value(storage, KEY_SETTINGS, settings);
    if settings.remember_setup {
        eframe::set_value(storage, KEY_SETUP, setup);
    } else if storage.get_string(KEY_SETUP).is_some() {
        // Only when there is one: each removal makes eframe write the file again
        storage.remove_string(KEY_SETUP);
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    #[derive(Default)]
    struct MemoryStorage(HashMap<String, String>);

    impl Storage for MemoryStorage {
        fn get_string(&self, key: &str) -> Option<String> {
            self.0.get(key).cloned()
        }
        fn set_string(&mut self, key: &str, value: String) {
            self.0.insert(key.to_owned(), value);
        }
        fn remove_string(&mut self, key: &str) {
            self.0.remove(key);
        }
        fn flush(&mut self) {}
    }

    fn changed_setup() -> Setup {
        Setup {
            ms_str: "250".to_owned(),
            click_x_str: "-40".to_owned(),
            app_mode: AppMode::Humanlike,
            click_btn: ClickButton::Key(Key::KeyQ),
            click_key: Key::KeyQ,
            click_type: ClickType::Double,
            click_position: ClickPosition::Coord,
            key_autoclick: Some(Keycode::F9),
            key_hold: Some(Keycode::NumpadAdd),
            ..Default::default()
        }
    }

    #[test]
    fn first_start_uses_the_defaults() {
        let (settings, setup) = load(&MemoryStorage::default());
        assert!(!settings.always_on_top);
        assert!(settings.remember_setup);
        assert_eq!(settings, Settings::default());
        assert_eq!(setup, Setup::default());
    }

    #[test]
    fn saved_values_come_back() {
        let settings = Settings {
            always_on_top: true,
            corner_stop: true,
            show_info: false,
            start_delay_str: "3".to_owned(),
            ..Default::default()
        };
        let mut storage = MemoryStorage::default();
        store(&mut storage, &settings, &changed_setup());
        assert_eq!(load(&storage), (settings, changed_setup()));
    }

    #[test]
    fn turning_memory_off_forgets_the_setup_but_not_the_settings() {
        let mut storage = MemoryStorage::default();
        store(&mut storage, &Settings::default(), &changed_setup());

        let settings = Settings {
            always_on_top: true,
            remember_setup: false,
            ..Default::default()
        };
        store(&mut storage, &settings, &changed_setup());
        assert!(!storage.0.contains_key(KEY_SETUP));
        assert_eq!(load(&storage), (settings, Setup::default()));
    }

    #[test]
    fn unset_hotkeys_come_back_as_the_default() {
        let setup = Setup {
            key_autoclick: None,
            ..changed_setup()
        };
        let mut storage = MemoryStorage::default();
        store(&mut storage, &Settings::default(), &setup);

        let (_, loaded) = load(&storage);
        assert_eq!(loaded.key_autoclick, HOTKEY_AUTOCLICK);
        assert_eq!(loaded.key_hold, setup.key_hold);
    }

    #[test]
    fn the_selected_key_is_also_the_remembered_one() {
        let mut storage = MemoryStorage::default();
        storage.set_string(KEY_SETUP, "(click_btn:Key(KeyQ))".to_owned());

        let (_, setup) = load(&storage);
        assert_eq!(setup.click_key, Key::KeyQ);
    }

    #[test]
    fn a_value_that_no_longer_exists_is_ignored() {
        let mut storage = MemoryStorage::default();
        storage.set_string(
            KEY_SETUP,
            "(ms_str:\"250\",speed_min_str:\"100\")".to_owned(),
        );

        let (_, setup) = load(&storage);
        assert_eq!(setup.ms_str, "250");
    }

    #[test]
    fn missing_and_unreadable_values_become_the_default() {
        let mut storage = MemoryStorage::default();
        storage.set_string(KEY_SETTINGS, "(always_on_top:true)".to_owned());
        storage.set_string(KEY_SETUP, "not a setup".to_owned());

        let (settings, setup) = load(&storage);
        assert!(settings.always_on_top);
        assert!(settings.remember_setup);
        assert_eq!(setup, Setup::default());
    }
}
