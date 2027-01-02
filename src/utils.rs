use std::{
    env,
    sync::{Mutex, PoisonError},
    thread,
    time::{Duration, Instant},
};

use eframe::emath::Numeric;
use rand::{RngExt, prelude::ThreadRng};
use rdev::{EventType, SimulateError, simulate};

use crate::{
    defines::{APP_ICON, CORNER_SIZE, DURATION_DOUBLE_CLICK_MAX, DURATION_DOUBLE_CLICK_MIN},
    engine::{Signals, Stopped},
    humanlike::{click_hold, glide_duration, glide_path},
    types::{AppMode, ClickButton, ClickInfo, ClickPosition},
};

/// The button/key that is down right now, for [`release_pressed`]
static PRESSED: Mutex<Option<ClickButton>> = Mutex::new(None);

/// Where mouse moves are measured from, see [`set_move_origin`]
static MOVE_ORIGIN: Mutex<(i32, i32)> = Mutex::new((0, 0));

/// Load icon from memory and return it
pub fn load_icon() -> eframe::egui::IconData {
    let (icon_rgba, icon_width, icon_height) = {
        let image = image::load_from_memory(APP_ICON)
            .expect("Failed to open icon path")
            .into_rgba8();

        let (width, height) = image.dimensions();
        let rgba = image.into_raw();
        (rgba, width, height)
    };

    eframe::egui::IconData {
        rgba: icon_rgba,
        width: icon_width,
        height: icon_height,
    }
}

/// Sanitize string
///
/// # Arguments
///
/// * `string` - String to sanitize
/// * `max_length` - Maximum length of string
pub fn sanitize_string(string: &mut String, max_length: usize) {
    // Only 0-9: other numerals, like fractions, would not parse later
    string.retain(|c| c.is_ascii_digit());

    // Remove leading 0
    while string.len() > 1 && string.starts_with('0') {
        string.remove(0);
    }

    truncate_string(string, max_length);
}

/// Put a comma between each three digits, counted from the end.
pub fn group_digits(digits: &str) -> String {
    let mut grouped = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    grouped
}

/// Sanitize string of expected i64 type
///
/// # Arguments
///
/// * `string` - String to sanitize
/// * `max_length` - Maximum length of string
pub fn sanitize_i64_string(string: &mut String, max_length: usize) {
    // Still being typed: empty, or only the sign so far
    if matches!(string.as_str(), "" | "-") {
        return;
    }

    // Remove leading & trailing whitespaces
    // Parse to i64 or return default of 0
    *string = string.trim().parse::<i64>().unwrap_or_default().to_string();

    truncate_string(string, max_length);
}

/// Truncate string to specified length
///
/// # Arguments
///
/// * `string` - String to be truncated
/// * `max_length` - Maximum length of string
fn truncate_string(string: &mut String, max_length: usize) {
    // Allow max size of `max_length` characters
    if string.len() >= max_length {
        string.truncate(max_length)
    };
}

/// Click interval in milliseconds from the hour/minute/second/millisecond values.
pub const fn interval_ms(hr: u64, min: u64, sec: u64, ms: u64) -> u64 {
    (hr * 3_600_000) + (min * 60_000) + (sec * 1_000) + ms
}

/// The top-left corner of the area all monitors cover together, from the
/// top-left corner of each. It is negative when a monitor sits above or to the
/// left of the primary one, whose own corner is (0, 0).
pub fn desktop_origin(monitors: impl IntoIterator<Item = (i32, i32)>) -> (i32, i32) {
    monitors
        .into_iter()
        .reduce(|origin, corner| (origin.0.min(corner.0), origin.1.min(corner.1)))
        .unwrap_or_default()
}

/// The area one monitor covers, in the unit of the mouse position. `right` and
/// `bottom` are just outside it.
#[derive(PartialEq, Debug, Copy, Clone)]
pub struct MonitorArea {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl MonitorArea {
    const fn contains(&self, (x, y): (i32, i32)) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
}

/// Whether the mouse is in a corner that it can't leave outwards. Where another
/// monitor continues past one of the two edges, the mouse may only be crossing
/// over, so that corner doesn't count.
pub fn in_screen_corner(mouse: (i32, i32), monitors: &[MonitorArea]) -> bool {
    let (x, y) = mouse;
    let on_any = |point| monitors.iter().any(|monitor| monitor.contains(point));
    monitors
        .iter()
        .filter(|monitor| monitor.contains(mouse))
        .any(|monitor| {
            let past_side = if x - monitor.left < CORNER_SIZE {
                monitor.left - 1
            } else if monitor.right - x <= CORNER_SIZE {
                monitor.right
            } else {
                return false;
            };
            let past_end = if y - monitor.top < CORNER_SIZE {
                monitor.top - 1
            } else if monitor.bottom - y <= CORNER_SIZE {
                monitor.bottom
            } else {
                return false;
            };
            !on_any((past_side, y)) && !on_any((x, past_end))
        })
}

/// Set the point that mouse moves are measured from. On Windows, `rdev` measures
/// them from the [`desktop_origin`], while the mouse position is read relative to
/// the primary monitor. Elsewhere both use the same point, so it stays (0, 0).
pub fn set_move_origin(origin: (i32, i32)) {
    *MOVE_ORIGIN.lock().unwrap_or_else(PoisonError::into_inner) = origin;
}

/// The event that moves the mouse to `coord`, measured from `origin`.
fn move_event(coord: (f64, f64), origin: (i32, i32)) -> EventType {
    EventType::MouseMove {
        x: coord.0 - f64::from(origin.0),
        y: coord.1 - f64::from(origin.1),
    }
}

/// Send the simulated event (`rdev` crate)
///
/// # Arguments
///
/// * `event_type` - The event type to simulate
fn send(event_type: &EventType) {
    match simulate(event_type) {
        Ok(()) => (),
        Err(SimulateError) => {
            println!("We could not send {event_type:?}");
        }
    }

    // Let the OS catchup (at least MacOS); mouse moves are exempt, as the
    // extra delay would slow the humanlike glide down
    if env::consts::OS == "macos" && !matches!(event_type, EventType::MouseMove { .. }) {
        thread::sleep(Duration::from_millis(20u64));
    }
}

/// [Humanlike] Glide the mouse from `start_coords` to `click_coord` like a
/// hand would, see [`glide_path`]. The final event lands exactly on
/// `click_coord`.
///
/// # Arguments
///
/// * `click_coord` - The click coordinates
/// * `start_coords` - The starting mouse coordinates
/// * `rng_thread` - The random number generator
/// * `signals` - Ends the glide on the way when stopped
fn move_to(
    click_coord: (f64, f64),
    start_coords: (f64, f64),
    rng_thread: &mut ThreadRng,
    signals: &Signals,
) -> Result<(), Stopped> {
    let distance = (click_coord.0 - start_coords.0).hypot(click_coord.1 - start_coords.1);
    let duration = glide_duration(distance, rng_thread);
    let path = glide_path(start_coords, click_coord, duration, rng_thread);

    #[cfg(debug_assertions)]
    println!(
        "Gliding from {start_coords:?} to {click_coord:?}: distance {distance:.1}px in {duration:?}, {} points",
        path.len()
    );

    // Wait until each point is due rather than for a fixed delay, so that the
    // time spent sending events does not add up and slow the glide down
    let origin = *MOVE_ORIGIN.lock().unwrap_or_else(PoisonError::into_inner);
    let glide_start = Instant::now();
    for point in path {
        signals.sleep_until(glide_start + point.at)?;
        send(&move_event(point.coord, origin));
    }
    Ok(())
}

/// Move the mouse to `click_coord`, honoring the app mode: an instant jump in
/// [`Bot`](AppMode::Bot), or a humanlike glide in
/// [`Humanlike`](AppMode::Humanlike) (skipped when already at the target).
/// Shared by autoclick and click-and-hold.
///
/// # Arguments
///
/// * `app_mode` - The app mode
/// * `click_coord` - The target coordinates
/// * `start_coords` - The current mouse coordinates (humanlike start point)
/// * `rng_thread` - The random number generator (humanlike glide)
/// * `signals` - Ends the glide on the way when stopped
pub fn move_mouse_to(
    app_mode: AppMode,
    click_coord: (f64, f64),
    start_coords: (i32, i32),
    rng_thread: &mut ThreadRng,
    signals: &Signals,
) -> Result<(), Stopped> {
    match app_mode {
        AppMode::Bot => {
            let origin = *MOVE_ORIGIN.lock().unwrap_or_else(PoisonError::into_inner);
            send(&move_event(click_coord, origin));
        }
        AppMode::Humanlike => {
            let start = (start_coords.0.to_f64(), start_coords.1.to_f64());
            // only move if start pos and click pos are not identical
            if click_coord.0 != start.0 || click_coord.1 != start.1 {
                move_to(click_coord, start, rng_thread, signals)?;
            }
        }
    }
    Ok(())
}

/// Press the button/key down without releasing it (used by click-and-hold).
pub fn press_button(button: ClickButton) {
    // Before sending: releasing a button that isn't down yet is harmless
    set_pressed(Some(button));
    match button {
        ClickButton::Mouse(button) => send(&EventType::ButtonPress(button)),
        ClickButton::Key(key) => send(&EventType::KeyPress(key)),
    }
}

/// Release a previously pressed button/key (used by click-and-hold).
pub fn release_button(button: ClickButton) {
    match button {
        ClickButton::Mouse(button) => send(&EventType::ButtonRelease(button)),
        ClickButton::Key(key) => send(&EventType::KeyRelease(key)),
    }
    set_pressed(None);
}

/// Release the button/key that is still down, if any. The panic hook calls
/// this, so a crash never leaves a button stuck pressed at the OS level.
pub fn release_pressed() {
    // Not in the `if let` itself: `release_button` locks it again
    let pressed = *PRESSED.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(button) = pressed {
        release_button(button);
    }
}

/// Remember which button/key is down.
fn set_pressed(button: Option<ClickButton>) {
    *PRESSED.lock().unwrap_or_else(PoisonError::into_inner) = button;
}

/// Press and release the button/key, optionally keeping it down for `hold`. When stopped it is
/// released early, which still counts as a click; `Stopped` means that nothing was pressed.
pub fn click_once(
    button: ClickButton,
    hold: Option<Duration>,
    signals: &Signals,
) -> Result<(), Stopped> {
    signals.check()?;
    let pressed_at = Instant::now();
    press_button(button);
    if let Some(hold) = hold {
        // From before `send`, which may already have waited for the OS
        let _ = signals.sleep_until(pressed_at + hold);
    }
    release_button(button);
    Ok(())
}

/// Autoclick the mouse
///
/// # Arguments
///
/// * `app_mode` - The app mode
/// * `click_info` - The click information
/// * `mouse_coord` - The mouse coordinates
/// * `interval` - The click interval in milliseconds (limits the humanlike hold)
/// * `rng_thread` - The random number generator
/// * `signals` - Ends the click early when stopped, with the button released
pub fn autoclick(
    app_mode: AppMode,
    click_info: ClickInfo,
    mouse_coord: (i32, i32),
    interval: u64,
    rng_thread: &mut ThreadRng,
    signals: &Signals,
) -> Result<(), Stopped> {
    // Number of press/release cycles required
    let run_amount = click_info.click_type.run_count();

    // Autoclick as fast as possible
    if app_mode == AppMode::Bot {
        for _n in 1..=run_amount {
            // Move mouse to saved coordinates if requested
            if click_info.click_position == ClickPosition::Coord {
                move_mouse_to(
                    app_mode,
                    click_info.click_coord,
                    mouse_coord,
                    rng_thread,
                    signals,
                )?;
            }
            click_once(click_info.click_btn, None, signals)?;
        }
    // Autoclick to emulate a humanlike clicks
    } else if app_mode == AppMode::Humanlike {
        // move to target
        #[cfg(debug_assertions)]
        println!(
            "Moving from {:?}/{:?} towards: {:?}/{:?}",
            mouse_coord.0.to_f64(),
            mouse_coord.1.to_f64(),
            click_info.click_coord.0,
            click_info.click_coord.1
        );

        // Move mouse to saved coordinates if requested, once: both clicks of a
        // double click happen in place
        if click_info.click_position == ClickPosition::Coord {
            move_mouse_to(
                app_mode,
                click_info.click_coord,
                mouse_coord,
                rng_thread,
                signals,
            )?;
        }

        // perform clicks
        for n in 1..=run_amount {
            // Sleep between clicks
            if n % 2 == 0 {
                signals.sleep(Duration::from_millis(
                    rng_thread.random_range(DURATION_DOUBLE_CLICK_MIN..DURATION_DOUBLE_CLICK_MAX),
                ))?;
            }

            // Press, hold for a randomized human-like duration, then release
            let hold = click_hold(interval, run_amount, rng_thread);
            click_once(click_info.click_btn, Some(hold), signals)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const LAPTOP: MonitorArea = MonitorArea {
        left: 0,
        top: 0,
        right: 1440,
        bottom: 900,
    };
    /// To the right of the laptop, and taller
    const DESK: MonitorArea = MonitorArea {
        left: 1440,
        top: 0,
        right: 3360,
        bottom: 1080,
    };

    #[test]
    fn corners_of_one_monitor() {
        for corner in [(0, 0), (1439, 0), (0, 899), (1439, 899), (2, 2)] {
            assert!(in_screen_corner(corner, &[LAPTOP]), "{corner:?}");
        }
        for elsewhere in [(700, 450), (0, 450), (700, 0), (3, 3), (5000, 0)] {
            assert!(!in_screen_corner(elsewhere, &[LAPTOP]), "{elsewhere:?}");
        }
        assert!(!in_screen_corner((0, 0), &[]));
    }

    #[test]
    fn corners_shared_by_two_monitors_do_not_count() {
        let monitors = [LAPTOP, DESK];
        for crossing in [(1439, 0), (1440, 0), (1439, 899)] {
            assert!(!in_screen_corner(crossing, &monitors), "{crossing:?}");
        }
        for corner in [(0, 0), (3359, 0), (1440, 1079), (3359, 1079)] {
            assert!(in_screen_corner(corner, &monitors), "{corner:?}");
        }
    }

    #[test]
    fn sanitize_string_keeps_digits_only() {
        let mut s = String::from("1a2b3");
        sanitize_string(&mut s, 10);
        assert_eq!(s, "123");
    }

    #[test]
    fn sanitize_string_drops_numerals_that_do_not_parse() {
        let mut s = String::from("1\u{BD}\u{B2}\u{663}2");
        sanitize_string(&mut s, 10);
        assert_eq!(s, "12");
    }

    #[test]
    fn sanitize_string_strips_leading_zeros() {
        let mut s = String::from("007");
        sanitize_string(&mut s, 10);
        assert_eq!(s, "7");
    }

    #[test]
    fn sanitize_string_keeps_a_single_zero() {
        let mut s = String::from("0");
        sanitize_string(&mut s, 10);
        assert_eq!(s, "0");
    }

    #[test]
    fn sanitize_string_truncates_to_max_length() {
        let mut s = String::from("123456789");
        sanitize_string(&mut s, 5);
        assert_eq!(s, "12345");
    }

    #[test]
    fn digits_are_grouped_in_threes() {
        for (digits, grouped) in [
            ("", ""),
            ("7", "7"),
            ("999", "999"),
            ("5000", "5,000"),
            ("123456", "123,456"),
            ("9999999", "9,999,999"),
        ] {
            assert_eq!(group_digits(digits), grouped);
        }
    }

    #[test]
    fn sanitize_i64_string_trims_and_keeps_sign() {
        let mut s = String::from("  -5 ");
        sanitize_i64_string(&mut s, 7);
        assert_eq!(s, "-5");
    }

    #[test]
    fn sanitize_i64_string_lets_a_negative_number_be_typed() {
        for typed in ["", "-", "-5"] {
            let mut s = String::from(typed);
            sanitize_i64_string(&mut s, 7);
            assert_eq!(s, typed);
        }
    }

    #[test]
    fn sanitize_i64_string_falls_back_to_zero_on_garbage() {
        let mut s = String::from("abc");
        sanitize_i64_string(&mut s, 7);
        assert_eq!(s, "0");
    }

    #[test]
    fn truncate_string_trims_when_too_long() {
        let mut s = String::from("123456");
        truncate_string(&mut s, 5);
        assert_eq!(s, "12345");
    }

    #[test]
    fn truncate_string_leaves_short_strings_untouched() {
        let mut s = String::from("12");
        truncate_string(&mut s, 5);
        assert_eq!(s, "12");
    }

    #[test]
    fn interval_ms_combines_units() {
        assert_eq!(interval_ms(0, 0, 0, 100), 100);
        assert_eq!(interval_ms(1, 0, 0, 0), 3_600_000);
        assert_eq!(interval_ms(0, 1, 1, 1), 61_001);
    }

    #[test]
    fn desktop_origin_is_the_primary_corner_without_monitors_above_or_left() {
        assert_eq!(desktop_origin([]), (0, 0));
        assert_eq!(desktop_origin([(0, 0)]), (0, 0));
        assert_eq!(desktop_origin([(0, 0), (1920, 0), (0, 1080)]), (0, 0));
    }

    #[test]
    fn desktop_origin_reaches_monitors_above_and_left() {
        assert_eq!(desktop_origin([(0, 0), (0, -1080)]), (0, -1080));
        assert_eq!(desktop_origin([(-1920, 200), (0, 0)]), (-1920, 0));
        // The corner may lie on no monitor at all
        assert_eq!(
            desktop_origin([(0, 0), (-1920, 0), (300, -1080)]),
            (-1920, -1080)
        );
    }

    #[test]
    fn moves_are_measured_from_the_origin() {
        let to = |x, y| EventType::MouseMove { x, y };
        assert_eq!(move_event((640.0, 500.0), (0, 0)), to(640.0, 500.0));
        // On the primary monitor, with another one above it
        assert_eq!(move_event((640.0, 500.0), (0, -1080)), to(640.0, 1580.0));
        // On a monitor to the left of the primary one
        assert_eq!(move_event((-1900.0, 20.0), (-1920, 0)), to(20.0, 20.0));
    }
}
