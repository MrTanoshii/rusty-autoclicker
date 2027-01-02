//! What the app remembers between runs.
//!
//! [`Settings`] are the options, in the "Options" window and on the "Start Delay" line of the main
//! screen, and are always saved. [`Setup`] is everything else the user can fill in: the rest of the
//! main screen and the hotkeys. It is saved only while [`Settings::remember_setup`] is on, and
//! removed from the file once that is turned off.
//!
//! # Design decisions
//!
//! - eframe's storage picks the folder on each system and saves every 30 seconds and on exit. Its
//!   folder is named after [`APP_ID`] and not the window title, which
//!   contains the version: every update would start from scratch.
//! - The window's size and position are not saved: "Set" shrinks and moves the window, and
//!   quitting during it would bring the app back like that.
//! - Hotkeys are saved by name, as `device_query` has no support for `serde`. A hotkey that is
//!   unset, unknown or already used comes back as the default.

use device_query::Keycode;
use eframe::Storage;
use rdev::{Button, Key};
use serde::{Deserialize, Serialize};

use crate::{
    defines::*,
    keys::{can_press, key_from_keycode},
    types::{AppMode, ClickButton, ClickPosition, ClickType},
};

const KEY_SETTINGS: &str = "settings";
const KEY_SETUP: &str = "setup";

/// The options, which are always saved.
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
    /// Whether the faster graphics card draws the window. Read by `src/gpu.rs`
    pub fast_gpu: bool,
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
            fast_gpu: false,
            start_delay_str: DEFAULT_START_DELAY_STR.to_owned(),
        }
    }
}

/// The other values on the main screen, and the hotkeys.
#[derive(Serialize, Deserialize, PartialEq, Debug, Clone)]
#[serde(default)]
pub struct Setup {
    pub hr_str: String,
    pub min_str: String,
    pub sec_str: String,
    pub ms_str: String,
    /// Missing in files from older versions, where an amount of 0 meant the same
    #[serde(default)]
    pub click_forever: Option<bool>,
    pub click_amount_str: String,
    pub click_x_str: String,
    pub click_y_str: String,
    pub app_mode: AppMode,
    pub click_btn: ClickButton,
    /// The keyboard key on the "Click Button" line, also while a mouse button is selected
    pub click_key: Key,
    pub click_type: ClickType,
    pub hold_str: String,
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
            click_forever: Some(true),
            click_amount_str: DEFAULT_CLICK_AMOUNT_STR.to_owned(),
            click_x_str: DEFAULT_CLICK_X_STR.to_owned(),
            click_y_str: DEFAULT_CLICK_Y_STR.to_owned(),
            app_mode: AppMode::Bot,
            click_btn: ClickButton::Mouse(Button::Left),
            click_key: Key::Space,
            click_type: ClickType::Single,
            hold_str: DEFAULT_HOLD_STR.to_owned(),
            click_position: ClickPosition::Mouse,
            key_autoclick: Some(HOTKEY_AUTOCLICK),
            key_set_coord: Some(HOTKEY_SET_COORD),
            key_hold: Some(HOTKEY_HOLD),
        }
    }
}

impl Setup {
    /// Make the keys usable together: older versions allowed the same key twice, and Escape,
    /// which now cancels.
    fn repair_keys(&mut self) {
        let mut taken = vec![Keycode::Escape];
        for (key, default) in [
            (&mut self.key_autoclick, HOTKEY_AUTOCLICK),
            (&mut self.key_hold, HOTKEY_HOLD),
            (&mut self.key_set_coord, HOTKEY_SET_COORD),
        ] {
            let defaults = [default, HOTKEY_AUTOCLICK, HOTKEY_HOLD, HOTKEY_SET_COORD];
            let mut wanted = key.iter().copied().chain(defaults);
            *key = wanted.find(|key| !taken.contains(key));
            taken.extend(*key);
        }

        let is_hotkey = |key| {
            let mut hotkeys = taken[1..].iter();
            hotkeys.any(|hotkey| key_from_keycode(*hotkey) == Some(key))
        };
        let is_free = |key: &Key| can_press(*key) && !is_hotkey(*key);
        if !is_free(&self.click_key) {
            let mut others = [Key::Space, Key::Return, Key::KeyA, Key::KeyB].into_iter();
            self.click_key = others.find(is_free).unwrap_or(Key::Space);
            if let ClickButton::Key(_) = self.click_btn {
                self.click_btn = ClickButton::Key(self.click_key);
            }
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
    // Saved before the key had a place of its own
    if let ClickButton::Key(key) = setup.click_btn {
        setup.click_key = key;
    }
    if setup.click_forever.is_none() {
        let amount = setup.click_amount_str.parse().unwrap_or(0);
        setup.click_forever = Some(amount == 0);
        if amount == 0 {
            setup.click_amount_str = DEFAULT_CLICK_AMOUNT_STR.to_owned();
        }
    }
    setup.repair_keys();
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
pub mod tests {
    use std::collections::HashMap;

    use super::*;

    #[derive(Default)]
    pub struct MemoryStorage(pub HashMap<String, String>);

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
            click_forever: Some(false),
            click_x_str: "-40".to_owned(),
            app_mode: AppMode::Humanlike,
            click_btn: ClickButton::Key(Key::KeyQ),
            click_key: Key::KeyQ,
            click_type: ClickType::Hold,
            hold_str: "90".to_owned(),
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
            fast_gpu: true,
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
        assert_eq!(loaded.key_autoclick, Some(HOTKEY_AUTOCLICK));
        assert_eq!(loaded.key_hold, setup.key_hold);
    }

    #[test]
    fn an_amount_from_an_older_version_keeps_its_meaning() {
        let loaded = |amount: &str| {
            let setup = Setup {
                click_amount_str: amount.to_owned(),
                ..Default::default()
            };
            let mut storage = MemoryStorage::default();
            store(&mut storage, &Settings::default(), &setup);
            let saved = storage.0.get_mut(KEY_SETUP).unwrap();
            let without = saved.replace("click_forever:Some(true),", "");
            assert_ne!(*saved, without);
            *saved = without;
            let (_, setup) = load(&storage);
            (setup.click_forever, setup.click_amount_str)
        };
        assert_eq!(loaded("0"), (Some(true), "100".to_owned()));
        assert_eq!(loaded("5000"), (Some(false), "5000".to_owned()));
    }

    #[test]
    fn hotkeys_from_older_versions_are_made_usable() {
        let loaded = |keys: [Keycode; 3], click_key| {
            let setup = Setup {
                key_autoclick: Some(keys[0]),
                key_hold: Some(keys[1]),
                key_set_coord: Some(keys[2]),
                click_btn: ClickButton::Key(click_key),
                ..Default::default()
            };
            let mut storage = MemoryStorage::default();
            store(&mut storage, &Settings::default(), &setup);
            let (_, setup) = load(&storage);
            let keys = [setup.key_autoclick, setup.key_hold, setup.key_set_coord];
            (keys.map(Option::unwrap), setup.click_btn)
        };
        use Keycode::{Escape, F6, F7, F8, F9};
        let space = ClickButton::Key(Key::Space);

        // The old defaults: Escape confirmed the coordinates
        assert_eq!(loaded([F6, F7, Escape], Key::Space), ([F6, F7, F8], space));
        assert_eq!(loaded([F6, F8, Escape], Key::Space), ([F6, F8, F7], space));
        assert_eq!(loaded([F9, F9, F9], Key::Space), ([F9, F7, F8], space));
        // The pressed key would have started and stopped the run
        assert_eq!(loaded([F9, F7, F8], Key::F9), ([F9, F7, F8], space));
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
