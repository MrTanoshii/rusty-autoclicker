use std::{fmt, time::Duration};

use rdev::{Button, Key};
use serde::{Deserialize, Serialize};

use crate::keys::key_name;

#[derive(PartialEq, Eq, Copy, Clone, Debug, Serialize, Deserialize)]
pub enum AppMode {
    Bot,
    Humanlike,
}

/// Mutually-exclusive interaction states; exactly one is active at a time,
/// which makes "two modes at once" unrepresentable.
#[derive(PartialEq, Eq, Debug, Copy, Clone)]
pub enum InteractionMode {
    Idle,
    SettingCoord,
    SettingHotkey(Hotkey),
    SettingClickKey,
}

/// What a hotkey does.
#[derive(PartialEq, Eq, Debug, Copy, Clone)]
pub enum Hotkey {
    Autoclick,
    Hold,
    SetCoord,
}

impl Hotkey {
    pub const ALL: [Self; 3] = [Self::Autoclick, Self::Hold, Self::SetCoord];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Autoclick => "START / STOP",
            Self::Hold => "HOLD / RELEASE",
            Self::SetCoord => "Set Coords",
        }
    }
}

#[derive(PartialEq, Copy, Clone)]
pub struct ClickInfo {
    pub click_btn: ClickButton,
    pub click_coord: (f64, f64),
    pub click_position: ClickPosition,
    pub click_type: ClickType,
    /// How long [`ClickType::Hold`] keeps the button down
    pub hold: Duration,
}

#[derive(PartialEq, Eq, Copy, Clone, Debug, Serialize, Deserialize)]
pub enum ClickPosition {
    Mouse,
    Coord,
}

#[derive(PartialEq, Eq, Debug, Copy, Clone, Serialize, Deserialize)]
pub enum ClickType {
    Single,
    Double,
    /// Keep the button down for a set time
    Hold,
}

impl ClickType {
    /// Number of press/release cycles performed per autoclick tick.
    pub const fn run_count(self) -> u8 {
        match self {
            ClickType::Single | ClickType::Hold => 1,
            ClickType::Double => 2,
        }
    }
}

#[derive(PartialEq, Copy, Clone, Debug, Serialize, Deserialize)]
pub enum ClickButton {
    Mouse(Button),
    Key(Key),
}

impl fmt::Display for ClickButton {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ClickButton::Mouse(button) => write!(f, "{button:?}"),
            ClickButton::Key(key) => write!(f, "{}", key_name(*key)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_count_matches_click_type() {
        assert_eq!(ClickType::Single.run_count(), 1);
        assert_eq!(ClickType::Double.run_count(), 2);
        assert_eq!(ClickType::Hold.run_count(), 1);
    }
}
