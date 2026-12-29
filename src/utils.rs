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
    defines::{APP_ICON, DURATION_DOUBLE_CLICK_MAX, DURATION_DOUBLE_CLICK_MIN},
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

/// Sanitize string of expected i64 type
///
/// # Arguments
///
/// * `string` - String to sanitize
/// * `max_length` - Maximum length of string
pub fn sanitize_i64_string(string: &mut String, max_length: usize) {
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

/// Whether the next click is due at `now`: right away without a `last_click`,
/// otherwise once `interval` milliseconds have passed since it.
pub fn click_due(last_click: Option<Instant>, now: Instant, interval: u64) -> bool {
    last_click.is_none_or(|last_click| {
        now.saturating_duration_since(last_click) >= Duration::from_millis(interval)
    })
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
    // extra delay would cap the humanlike glide speed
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
/// * `speed_range` - The (min, max) average glide speed in px/s
/// * `rng_thread` - The random number generator
fn move_to(
    click_coord: (f64, f64),
    start_coords: (f64, f64),
    speed_range: (f64, f64),
    rng_thread: &mut ThreadRng,
) {
    let distance = (click_coord.0 - start_coords.0).hypot(click_coord.1 - start_coords.1);
    let duration = glide_duration(distance, speed_range, rng_thread);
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
        thread::sleep(point.at.saturating_sub(glide_start.elapsed()));
        send(&move_event(point.coord, origin));
    }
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
/// * `speed_range` - The (min, max) average humanlike glide speed in px/s
/// * `rng_thread` - The random number generator (humanlike glide)
pub fn move_mouse_to(
    app_mode: AppMode,
    click_coord: (f64, f64),
    start_coords: (i32, i32),
    speed_range: (f64, f64),
    rng_thread: &mut ThreadRng,
) {
    match app_mode {
        AppMode::Bot => {
            let origin = *MOVE_ORIGIN.lock().unwrap_or_else(PoisonError::into_inner);
            send(&move_event(click_coord, origin));
        }
        AppMode::Humanlike => {
            let start = (start_coords.0.to_f64(), start_coords.1.to_f64());
            // only move if start pos and click pos are not identical
            if click_coord.0 != start.0 || click_coord.1 != start.1 {
                move_to(click_coord, start, speed_range, rng_thread);
            }
        }
    }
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

/// Press and release the button/key, optionally keeping it down for `hold`.
fn click_once(button: ClickButton, hold: Option<Duration>) {
    let pressed_at = Instant::now();
    press_button(button);
    if let Some(hold) = hold {
        // `send` may already have waited for the OS, count it in the hold
        thread::sleep(hold.saturating_sub(pressed_at.elapsed()));
    }
    release_button(button);
}

/// Autoclick the mouse
///
/// # Arguments
///
/// * `app_mode` - The app mode
/// * `click_info` - The click information
/// * `mouse_coord` - The mouse coordinates
/// * `speed_range` - The (min, max) average humanlike glide speed in px/s
/// * `interval` - The click interval in milliseconds (limits the humanlike hold)
/// * `rng_thread` - The random number generator thread
pub fn autoclick(
    app_mode: AppMode,
    click_info: ClickInfo,
    mouse_coord: (i32, i32),
    speed_range: (f64, f64),
    interval: u64,
    mut rng_thread: ThreadRng,
) {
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
                    speed_range,
                    &mut rng_thread,
                );
            }
            click_once(click_info.click_btn, None);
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
                speed_range,
                &mut rng_thread,
            );
        }

        // perform clicks
        for n in 1..=run_amount {
            // Sleep between clicks
            if n % 2 == 0 {
                thread::sleep(Duration::from_millis(
                    rng_thread.random_range(DURATION_DOUBLE_CLICK_MIN..DURATION_DOUBLE_CLICK_MAX),
                ));
            }

            // Press, hold for a randomized human-like duration, then release
            let hold = click_hold(interval, run_amount, &mut rng_thread);
            click_once(click_info.click_btn, Some(hold));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn sanitize_i64_string_trims_and_keeps_sign() {
        let mut s = String::from("  -5 ");
        sanitize_i64_string(&mut s, 7);
        assert_eq!(s, "-5");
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

    #[test]
    fn first_click_is_due_at_once_even_with_the_longest_interval() {
        let longest = interval_ms(99_999, 99_999, 99_999, 99_999);
        assert!(click_due(None, Instant::now(), longest));
    }

    #[test]
    fn later_clicks_are_due_after_the_interval() {
        let last_click = Instant::now();
        let after = |ms| last_click + Duration::from_millis(ms);
        assert!(!click_due(Some(last_click), after(99), 100));
        assert!(click_due(Some(last_click), after(100), 100));
    }

    #[test]
    fn click_is_not_due_when_the_last_one_is_later_than_now() {
        let now = Instant::now();
        let last_click = now + Duration::from_millis(5);
        assert!(!click_due(Some(last_click), now, 100));
    }
}
