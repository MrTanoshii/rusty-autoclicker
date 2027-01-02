//! The keyboard keys the app can press, their names on screen, and how the two input crates' keys
//! match: `device_query` reads keys, `rdev` presses them, and each has its own type.

use device_query::Keycode;
use rdev::Key;

/// Every key that can be pressed, in the order of the list on the "Click Button" line.
#[rustfmt::skip]
pub const KEYS: [Key; 105] = [
    // Letters and digits
    Key::KeyA, Key::KeyB, Key::KeyC, Key::KeyD, Key::KeyE, Key::KeyF, Key::KeyG, Key::KeyH,
    Key::KeyI, Key::KeyJ, Key::KeyK, Key::KeyL, Key::KeyM, Key::KeyN, Key::KeyO, Key::KeyP,
    Key::KeyQ, Key::KeyR, Key::KeyS, Key::KeyT, Key::KeyU, Key::KeyV, Key::KeyW, Key::KeyX,
    Key::KeyY, Key::KeyZ,
    Key::Num0, Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7,
    Key::Num8, Key::Num9,
    // Editing and navigation
    Key::Space, Key::Return, Key::Tab, Key::Backspace, Key::Escape, Key::Insert, Key::Delete,
    Key::Home, Key::End, Key::PageUp, Key::PageDown,
    Key::UpArrow, Key::DownArrow, Key::LeftArrow, Key::RightArrow,
    // Modifiers
    Key::ShiftLeft, Key::ShiftRight, Key::ControlLeft, Key::ControlRight, Key::Alt, Key::AltGr,
    Key::MetaLeft, Key::MetaRight, Key::CapsLock, Key::Function,
    // Function keys
    Key::F1, Key::F2, Key::F3, Key::F4, Key::F5, Key::F6, Key::F7, Key::F8, Key::F9, Key::F10,
    Key::F11, Key::F12,
    Key::PrintScreen, Key::ScrollLock, Key::Pause, Key::NumLock,
    // Symbols, by their place on a US keyboard
    Key::BackQuote, Key::Minus, Key::Equal, Key::LeftBracket, Key::RightBracket, Key::BackSlash,
    Key::IntlBackslash, Key::SemiColon, Key::Quote, Key::Comma, Key::Dot, Key::Slash,
    // Keypad
    Key::Kp0, Key::Kp1, Key::Kp2, Key::Kp3, Key::Kp4, Key::Kp5, Key::Kp6, Key::Kp7, Key::Kp8,
    Key::Kp9, Key::KpPlus, Key::KpMinus, Key::KpMultiply, Key::KpDivide, Key::KpReturn,
    Key::KpDelete,
];

/// The name on screen: `A` rather than `KeyA`, and `Keypad5` rather than `Kp5`.
pub fn key_name(key: Key) -> String {
    let name = format!("{key:?}");
    if let Some(letter) = name.strip_prefix("Key") {
        return letter.to_owned();
    }
    if let Some(keypad) = name.strip_prefix("Kp") {
        return format!("Keypad{keypad}");
    }
    match name.strip_prefix("Num") {
        Some(digit) if digit.len() == 1 => digit.to_owned(),
        _ => name,
    }
}

/// The key to press for a key that was read, or `None` if `rdev` has no such key.
pub const fn key_from_keycode(keycode: Keycode) -> Option<Key> {
    Some(match keycode {
        Keycode::Key0 => Key::Num0,
        Keycode::Key1 => Key::Num1,
        Keycode::Key2 => Key::Num2,
        Keycode::Key3 => Key::Num3,
        Keycode::Key4 => Key::Num4,
        Keycode::Key5 => Key::Num5,
        Keycode::Key6 => Key::Num6,
        Keycode::Key7 => Key::Num7,
        Keycode::Key8 => Key::Num8,
        Keycode::Key9 => Key::Num9,
        Keycode::A => Key::KeyA,
        Keycode::B => Key::KeyB,
        Keycode::C => Key::KeyC,
        Keycode::D => Key::KeyD,
        Keycode::E => Key::KeyE,
        Keycode::F => Key::KeyF,
        Keycode::G => Key::KeyG,
        Keycode::H => Key::KeyH,
        Keycode::I => Key::KeyI,
        Keycode::J => Key::KeyJ,
        Keycode::K => Key::KeyK,
        Keycode::L => Key::KeyL,
        Keycode::M => Key::KeyM,
        Keycode::N => Key::KeyN,
        Keycode::O => Key::KeyO,
        Keycode::P => Key::KeyP,
        Keycode::Q => Key::KeyQ,
        Keycode::R => Key::KeyR,
        Keycode::S => Key::KeyS,
        Keycode::T => Key::KeyT,
        Keycode::U => Key::KeyU,
        Keycode::V => Key::KeyV,
        Keycode::W => Key::KeyW,
        Keycode::X => Key::KeyX,
        Keycode::Y => Key::KeyY,
        Keycode::Z => Key::KeyZ,
        Keycode::F1 => Key::F1,
        Keycode::F2 => Key::F2,
        Keycode::F3 => Key::F3,
        Keycode::F4 => Key::F4,
        Keycode::F5 => Key::F5,
        Keycode::F6 => Key::F6,
        Keycode::F7 => Key::F7,
        Keycode::F8 => Key::F8,
        Keycode::F9 => Key::F9,
        Keycode::F10 => Key::F10,
        Keycode::F11 => Key::F11,
        Keycode::F12 => Key::F12,
        Keycode::F13
        | Keycode::F14
        | Keycode::F15
        | Keycode::F16
        | Keycode::F17
        | Keycode::F18
        | Keycode::F19
        | Keycode::F20
        | Keycode::NumpadEquals => return None,
        Keycode::Escape => Key::Escape,
        Keycode::Space => Key::Space,
        Keycode::LControl => Key::ControlLeft,
        Keycode::RControl => Key::ControlRight,
        Keycode::LShift => Key::ShiftLeft,
        Keycode::RShift => Key::ShiftRight,
        Keycode::LAlt | Keycode::LOption => Key::Alt,
        Keycode::RAlt | Keycode::ROption => Key::AltGr,
        Keycode::Command | Keycode::LMeta => Key::MetaLeft,
        Keycode::RCommand | Keycode::RMeta => Key::MetaRight,
        Keycode::Enter => Key::Return,
        Keycode::Up => Key::UpArrow,
        Keycode::Down => Key::DownArrow,
        Keycode::Left => Key::LeftArrow,
        Keycode::Right => Key::RightArrow,
        Keycode::Backspace => Key::Backspace,
        Keycode::CapsLock => Key::CapsLock,
        Keycode::Tab => Key::Tab,
        Keycode::Home => Key::Home,
        Keycode::End => Key::End,
        Keycode::PageUp => Key::PageUp,
        Keycode::PageDown => Key::PageDown,
        Keycode::Insert => Key::Insert,
        Keycode::Delete => Key::Delete,
        Keycode::Numpad0 => Key::Kp0,
        Keycode::Numpad1 => Key::Kp1,
        Keycode::Numpad2 => Key::Kp2,
        Keycode::Numpad3 => Key::Kp3,
        Keycode::Numpad4 => Key::Kp4,
        Keycode::Numpad5 => Key::Kp5,
        Keycode::Numpad6 => Key::Kp6,
        Keycode::Numpad7 => Key::Kp7,
        Keycode::Numpad8 => Key::Kp8,
        Keycode::Numpad9 => Key::Kp9,
        Keycode::NumpadSubtract => Key::KpMinus,
        Keycode::NumpadAdd => Key::KpPlus,
        Keycode::NumpadDivide => Key::KpDivide,
        Keycode::NumpadMultiply => Key::KpMultiply,
        Keycode::NumpadEnter => Key::KpReturn,
        Keycode::NumpadDecimal => Key::KpDelete,
        Keycode::Grave => Key::BackQuote,
        Keycode::Minus => Key::Minus,
        Keycode::Equal => Key::Equal,
        Keycode::LeftBracket => Key::LeftBracket,
        Keycode::RightBracket => Key::RightBracket,
        Keycode::BackSlash => Key::BackSlash,
        Keycode::Semicolon => Key::SemiColon,
        Keycode::Apostrophe => Key::Quote,
        Keycode::Comma => Key::Comma,
        Keycode::Dot => Key::Dot,
        Keycode::Slash => Key::Slash,
    })
}

/// Whether `rdev` can press this key on this system. It only prints an error if it can't.
pub const fn can_press(key: Key) -> bool {
    if cfg!(target_os = "macos") {
        !matches!(
            key,
            Key::Delete
                | Key::End
                | Key::Home
                | Key::PageDown
                | Key::PageUp
                | Key::PrintScreen
                | Key::ScrollLock
                | Key::Pause
                | Key::NumLock
                | Key::IntlBackslash
                | Key::Insert
                | Key::KpReturn
                | Key::KpMinus
                | Key::KpPlus
                | Key::KpMultiply
                | Key::KpDivide
                | Key::Kp0
                | Key::Kp1
                | Key::Kp2
                | Key::Kp3
                | Key::Kp4
                | Key::Kp5
                | Key::Kp6
                | Key::Kp7
                | Key::Kp8
                | Key::Kp9
                | Key::KpDelete
        )
    } else if cfg!(target_os = "windows") {
        !matches!(key, Key::MetaRight | Key::KpReturn | Key::Function)
    } else {
        !matches!(key, Key::MetaRight | Key::Function)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_short_and_all_different() {
        assert_eq!(key_name(Key::KeyA), "A");
        assert_eq!(key_name(Key::Num7), "7");
        assert_eq!(key_name(Key::NumLock), "NumLock");
        assert_eq!(key_name(Key::Kp7), "Keypad7");

        let mut names: Vec<String> = KEYS.into_iter().map(key_name).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), KEYS.len());
    }

    #[test]
    fn a_key_that_was_read_is_the_same_key_in_the_list() {
        assert_eq!(key_from_keycode(Keycode::Key7), Some(Key::Num7));
        assert_eq!(key_from_keycode(Keycode::Numpad7), Some(Key::Kp7));
        assert_eq!(key_from_keycode(Keycode::F13), None);
        for keycode in [Keycode::A, Keycode::Enter, Keycode::LAlt, Keycode::Slash] {
            assert!(KEYS.contains(&key_from_keycode(keycode).unwrap()));
        }
    }
}
