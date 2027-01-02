//! Pure models of human pointer behavior: how the mouse travels to a target,
//! how long a click is held, and how the time between clicks varies. Nothing
//! here sends events.
//!
//! The movement model follows
//! <https://sylvestre.dev/blog/human-mouse-movement>.
//!
//! # Design decisions
//!
//! - Fitts's law alone sets how long a glide takes, with no speed setting. People move faster over
//!   longer distances, and a speed range either changes nothing or overrides that.

use std::{
    f64::consts::{PI, TAU},
    time::Duration,
};

use rand::RngExt;

use crate::defines::{
    CLICK_HOLD_INTERVAL_FRAC, CLICK_HOLD_MAX_MS, CLICK_HOLD_MEDIAN_FLOOR_MS, CLICK_HOLD_MEDIAN_MS,
    CLICK_HOLD_MIN_MS, CLICK_HOLD_SPREAD, CLICK_INTERVAL_SPREAD, CLICK_INTERVAL_SPREAD_LIMIT,
    MOUSE_FITTS_BASE_MS, MOUSE_FITTS_PER_BIT_MS, MOUSE_FITTS_TARGET_PX, MOUSE_GLIDE_AIM_ACROSS_SD,
    MOUSE_GLIDE_AIM_ALONG_MEAN, MOUSE_GLIDE_AIM_ALONG_SD, MOUSE_GLIDE_BOW_SD,
    MOUSE_GLIDE_NOISE_DECAY, MOUSE_GLIDE_NOISE_SD, MOUSE_GLIDE_REPORT_JITTER_MS,
    MOUSE_GLIDE_REPORT_MS, MOUSE_GLIDE_TIME_SPREAD,
};

/// A mouse position and when to send it, relative to the start of the glide.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct PathPoint {
    pub at: Duration,
    pub coord: (f64, f64),
}

/// Sample a normal distribution (Box-Muller transform).
fn gauss(mean: f64, sd: f64, rng: &mut impl RngExt) -> f64 {
    // in (0, 1], so that `ln` stays finite
    let radius = 1.0 - rng.random::<f64>();
    let angle = rng.random::<f64>();
    mean + sd * (-2.0 * radius.ln()).sqrt() * (TAU * angle).cos()
}

/// Minimum-jerk progress (Flash & Hogan, 1985): goes from 0 to 1 with zero
/// speed and acceleration at both ends. `t` is clamped to [0, 1].
fn min_jerk(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t.powi(3) * (10.0 - 15.0 * t + 6.0 * t * t)
}

/// Random duration of a glide of `distance` px.
///
/// Fitts's law sets the typical time, so short moves are slower on average
/// than long ones.
pub fn glide_duration(distance: f64, rng: &mut impl RngExt) -> Duration {
    let typical_ms = MOUSE_FITTS_BASE_MS
        + MOUSE_FITTS_PER_BIT_MS * (distance / MOUSE_FITTS_TARGET_PX + 1.0).log2();
    let spread = gauss(0.0, MOUSE_GLIDE_TIME_SPREAD, rng);
    Duration::from_secs_f64(typical_ms * spread.exp() / 1000.0)
}

/// Generate a humanlike path from `start` to `target`, lasting `duration`.
///
/// Two overlapping minimum-jerk movements are added together: a fast one that
/// slightly misses the target, then a slower correction. The path bows to one
/// side and carries noise that grows with speed. Points are whole pixels,
/// spaced like the reports of a real mouse, without consecutive duplicates.
/// `start` is not included, and the last point is exactly `target`.
pub fn glide_path(
    start: (f64, f64),
    target: (f64, f64),
    duration: Duration,
    rng: &mut impl RngExt,
) -> Vec<PathPoint> {
    let (dx, dy) = (target.0 - start.0, target.1 - start.1);
    let distance = dx.hypot(dy);
    if distance == 0.0 {
        return Vec::new();
    }
    // Unit vector along the path; (-uy, ux) points across it
    let (ux, uy) = (dx / distance, dy / distance);
    let total_ms = duration.as_secs_f64() * 1000.0;

    // Where the first movement lands, and how long it takes
    let aim_along = distance * gauss(MOUSE_GLIDE_AIM_ALONG_MEAN, MOUSE_GLIDE_AIM_ALONG_SD, rng);
    let aim_across = distance * gauss(0.0, MOUSE_GLIDE_AIM_ACROSS_SD, rng);
    let first_ms = total_ms * rng.random_range(0.5..=0.7);
    // The correction starts before the first movement is over
    let fix_start_ms = first_ms * rng.random_range(0.7..=0.95);
    let fix_ms = total_ms - fix_start_ms;
    // The wrist and forearm turn around a joint, bending the path
    let bow = distance * gauss(0.0, MOUSE_GLIDE_BOW_SD, rng);

    let mut points = Vec::new();
    let mut last_coord = start;
    let mut last_offset = (0.0, 0.0);
    let mut noise = 0.0;
    let mut t = 0.0;
    loop {
        t += (MOUSE_GLIDE_REPORT_MS + gauss(0.0, MOUSE_GLIDE_REPORT_JITTER_MS, rng)).max(1.0);
        if t >= total_ms {
            break;
        }

        let first = min_jerk(t / first_ms);
        let fix = min_jerk((t - fix_start_ms) / fix_ms);
        let along = aim_along * first + (distance - aim_along) * fix;
        let across = aim_across * (first - fix) + bow * (PI * first).sin();

        // Noise drifts, grows with speed, and fades out near the target
        let step = (along - last_offset.0).hypot(across - last_offset.1);
        last_offset = (along, across);
        noise = MOUSE_GLIDE_NOISE_DECAY * noise + step * gauss(0.0, MOUSE_GLIDE_NOISE_SD, rng);
        let across = across + noise * (1.0 - fix);

        let coord = (
            (start.0 + ux * along - uy * across).round(),
            (start.1 + uy * along + ux * across).round(),
        );
        // A mouse that has not moved by a full pixel reports nothing
        if coord != last_coord {
            points.push(PathPoint {
                at: Duration::from_secs_f64(t / 1000.0),
                coord,
            });
            last_coord = coord;
        }
    }

    // Land exactly on the target, a click follows
    if last_coord != target {
        points.push(PathPoint {
            at: duration,
            coord: target,
        });
    }
    points
}

/// Random time to keep a button pressed during a click.
///
/// Fast clicking shortens the press, so that the hold does not eat up the
/// configured click interval.
///
/// # Arguments
///
/// * `interval_ms` - The click interval in milliseconds
/// * `clicks` - Number of clicks performed per interval
/// * `rng` - The random number generator
pub fn click_hold(interval_ms: u64, clicks: u8, rng: &mut impl RngExt) -> Duration {
    let available_ms = interval_ms as f64 / f64::from(clicks) * CLICK_HOLD_INTERVAL_FRAC;
    let median_ms = available_ms.clamp(CLICK_HOLD_MEDIAN_FLOOR_MS, CLICK_HOLD_MEDIAN_MS);
    let hold_ms = median_ms * gauss(0.0, CLICK_HOLD_SPREAD, rng).exp();
    Duration::from_secs_f64(hold_ms.clamp(CLICK_HOLD_MIN_MS, CLICK_HOLD_MAX_MS) / 1000.0)
}

/// Random time until the next click, in milliseconds. It varies around
/// `interval_ms`, which stays the average.
pub fn vary_interval(interval_ms: u64, rng: &mut impl RngExt) -> u64 {
    let spread = gauss(0.0, CLICK_INTERVAL_SPREAD, rng)
        .clamp(-CLICK_INTERVAL_SPREAD_LIMIT, CLICK_INTERVAL_SPREAD_LIMIT);
    // A log-normal value is on average larger than its median by this factor
    let mean = (CLICK_INTERVAL_SPREAD.powi(2) / 2.0).exp();
    (interval_ms as f64 * spread.exp() / mean).round() as u64
}

#[cfg(test)]
mod tests {
    use rand::{SeedableRng, rngs::StdRng};

    use super::*;

    fn median(mut values: Vec<f64>) -> f64 {
        values.sort_by(f64::total_cmp);
        values[values.len() / 2]
    }

    #[test]
    fn min_jerk_boundaries_and_midpoint() {
        assert_eq!(min_jerk(-1.0), 0.0);
        assert_eq!(min_jerk(0.0), 0.0);
        assert!((min_jerk(0.5) - 0.5).abs() < 1e-9);
        assert_eq!(min_jerk(1.0), 1.0);
        assert_eq!(min_jerk(2.0), 1.0);
    }

    #[test]
    fn gauss_has_requested_mean_and_spread() {
        let mut rng = StdRng::seed_from_u64(1);
        let n = 20_000;
        let samples: Vec<f64> = (0..n).map(|_| gauss(5.0, 2.0, &mut rng)).collect();
        let mean = samples.iter().sum::<f64>() / f64::from(n);
        let variance = samples.iter().map(|s| (s - mean).powi(2)).sum::<f64>() / f64::from(n);
        assert!((mean - 5.0).abs() < 0.1, "mean {mean}");
        assert!((variance.sqrt() - 2.0).abs() < 0.1, "variance {variance}");
    }

    #[test]
    fn varied_intervals_differ_but_keep_the_average() {
        let mut rng = StdRng::seed_from_u64(7);
        let n = 20_000;
        let samples: Vec<u64> = (0..n).map(|_| vary_interval(1000, &mut rng)).collect();
        let mean = samples.iter().sum::<u64>() as f64 / f64::from(n);
        assert!((mean - 1000.0).abs() < 10.0, "mean {mean}");
        assert!(samples.iter().all(|ms| (600..=1600).contains(ms)));
        assert!(samples.iter().any(|ms| *ms < 850) && samples.iter().any(|ms| *ms > 1150));
        assert_eq!(vary_interval(0, &mut rng), 0);
    }

    #[test]
    fn glide_path_reports_whole_pixels_in_order_and_lands_on_target() {
        let mut rng = StdRng::seed_from_u64(2);
        let start = (100.0, 700.0);
        for target in [
            (101.0, 700.0),
            (90.0, 720.0),
            (-900.0, 40.0),
            (1900.0, 90.0),
        ] {
            for ms in [1, 20, 600] {
                let duration = Duration::from_millis(ms);
                let path = glide_path(start, target, duration, &mut rng);

                assert_eq!(path.last().unwrap().coord, target);
                assert!(path.last().unwrap().at <= duration);
                assert_ne!(path[0].coord, start);
                assert!(
                    path.iter()
                        .all(|p| p.coord.0.fract() == 0.0 && p.coord.1.fract() == 0.0)
                );
                assert!(
                    path.windows(2)
                        .all(|w| w[0].at < w[1].at && w[0].coord != w[1].coord)
                );
            }
        }
    }

    #[test]
    fn glide_path_is_empty_when_already_on_target() {
        let mut rng = StdRng::seed_from_u64(3);
        let path = glide_path((5.0, 5.0), (5.0, 5.0), Duration::from_millis(300), &mut rng);
        assert!(path.is_empty());
    }

    #[test]
    fn glide_path_speeds_up_early_then_brakes() {
        let mut rng = StdRng::seed_from_u64(4);
        let duration = Duration::from_millis(700);
        let peaks = (0..200)
            .map(|_| {
                let path = glide_path((0.0, 0.0), (900.0, 400.0), duration, &mut rng);
                let speed = |w: &[PathPoint]| {
                    let (a, b) = (w[0], w[1]);
                    (b.coord.0 - a.coord.0).hypot(b.coord.1 - a.coord.1)
                        / (b.at - a.at).as_secs_f64()
                };
                let fastest = path
                    .windows(2)
                    .max_by(|a, b| speed(a).total_cmp(&speed(b)))
                    .unwrap();
                fastest[0].at.as_secs_f64() / duration.as_secs_f64()
            })
            .collect();
        // Recorded human movements peak at 28% of the time
        let peak = median(peaks);
        assert!((0.2..0.4).contains(&peak), "peak at {peak}");
    }

    #[test]
    fn glide_duration_follows_fitts_law() {
        let mut rng = StdRng::seed_from_u64(5);
        let mut typical = |distance| {
            median(
                (0..2_000)
                    .map(|_| glide_duration(distance, &mut rng).as_secs_f64() * 1000.0)
                    .collect(),
            )
        };
        // 309 + 112 * log2(280 / 40 + 1) = 645
        let near = typical(280.0);
        assert!((near - 645.0).abs() < 25.0, "{near} ms");
        assert!(typical(1240.0) > near);
    }

    #[test]
    fn glide_duration_varies_between_glides() {
        let mut rng = StdRng::seed_from_u64(6);
        let logs: Vec<f64> = (0..2_000)
            .map(|_| glide_duration(500.0, &mut rng).as_secs_f64().ln())
            .collect();
        let mean = logs.iter().sum::<f64>() / logs.len() as f64;
        let variance = logs.iter().map(|l| (l - mean).powi(2)).sum::<f64>() / logs.len() as f64;
        let spread = variance.sqrt();
        assert!((spread - MOUSE_GLIDE_TIME_SPREAD).abs() < 0.02, "{spread}");
    }

    #[test]
    fn click_hold_stays_in_bounds_and_shortens_when_clicking_fast() {
        let mut rng = StdRng::seed_from_u64(7);
        let mut typical = |interval, clicks| {
            let holds: Vec<f64> = (0..2_000)
                .map(|_| click_hold(interval, clicks, &mut rng).as_secs_f64() * 1000.0)
                .collect();
            assert!(
                holds
                    .iter()
                    .all(|h| (CLICK_HOLD_MIN_MS..=CLICK_HOLD_MAX_MS).contains(h))
            );
            median(holds)
        };
        assert!((typical(1_000, 1) - CLICK_HOLD_MEDIAN_MS).abs() < 5.0);
        assert!((typical(100, 1) - 50.0).abs() < 5.0);
        assert!((typical(0, 2) - CLICK_HOLD_MEDIAN_FLOOR_MS).abs() < 5.0);
    }
}
