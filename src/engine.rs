//! Reads the mouse and keyboard and sends the clicks, in the background.
//!
//! # How it works
//!
//! - The window hands over its [`Orders`] whenever they may have changed: what to click, and the
//!   hotkeys. It gets back a [`Status`] to draw.
//! - The watcher thread reads the mouse and keyboard every [`WATCH_MS`]. It handles the hotkeys
//!   and the corner stop, and wakes the window when there is something new to draw.
//! - Each run or hold is a [`Job`] with a thread of its own, which ends with it.
//!
//! # Design decisions
//!
//! - Nothing here waits for the window to be drawn. Systems draw a window in the background less
//!   often, or not at all once it is covered, and that is where it is while the app is in use.
//! - Stopping is a flag that the job checks during every wait ([`Signals`]), so it also ends a
//!   mouse glide or a long press under way. However a job ends, it releases the button.
//! - Waits are slept in short slices, not with a `Condvar`: on Windows that one is only accurate
//!   to about 16 ms, while `thread::sleep` is to about 1 ms.
//! - A hotkey stops when it is pressed, but starts when it is released. Otherwise the first click
//!   would come while the hotkey is still down.
//! - What an interval counts from depends on the click type: from click to click, but from the end
//!   of a timed hold to the next one.
//! - Wayland is not supported: `device_query` and `rdev` only reach X11 windows there.
//! - The loop of a run takes the click as a function, so that tests can run it without sending
//!   real input.

use std::{
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use device_query::{DeviceQuery, DeviceState, Keycode, MouseState};
use eframe::egui;
use rand::{prelude::ThreadRng, rng};
use rdev::Button;

use crate::{
    defines::{
        CLICK_INTERVAL_MIN_MS, HOTKEY_AUTOCLICK, HOTKEY_HOLD, HOTKEY_SET_COORD, INFO_REFRESH_MS,
        OWN_CLICK_MS, PRESSES_KEPT, PROGRESS_REFRESH_MS, WAIT_SLICE_MS, WATCH_MS,
    },
    humanlike::vary_interval,
    types::{AppMode, ClickButton, ClickInfo, ClickPosition, ClickType},
    utils::{
        MonitorArea, autoclick, click_once, in_screen_corner, move_mouse_to, press_button,
        release_pressed,
    },
};

/// What the window wants to happen.
#[derive(Clone)]
pub struct Orders {
    pub app_mode: AppMode,
    pub click: ClickInfo,
    pub interval_ms: u64,
    /// `None` is forever
    pub amount: Option<u64>,
    pub start_delay: Duration,

    pub key_autoclick: Keycode,
    pub key_hold: Keycode,
    pub key_set_coord: Keycode,
    /// Whether the hotkeys work. If not, the presses are passed on in [`Status::presses`]
    pub accepts_hotkeys: bool,

    pub corner_stop: bool,
    pub monitors: Vec<MonitorArea>,
    /// Whether the window shows where the mouse is and what is pressed
    pub shows_devices: bool,
}

#[derive(PartialEq, Eq, Debug, Copy, Clone)]
pub enum Activity {
    Idle,
    Running,
    Holding,
}

/// Access to the mouse and keyboard, which the system may refuse.
#[derive(PartialEq, Eq, Debug, Copy, Clone)]
pub enum Access {
    Unknown,
    Refused,
    Granted,
}

/// A key or the left mouse button going down, and where the mouse was.
#[derive(PartialEq, Debug, Copy, Clone)]
pub struct Press {
    /// `None` is the left mouse button
    pub key: Option<Keycode>,
    pub mouse: (i32, i32),
}

/// What is going on, for the window to draw.
#[derive(Clone)]
pub struct Status {
    pub access: Access,
    pub activity: Activity,
    /// Clicks sent in this run, or in the last one
    pub clicks: u64,
    /// When the start delay is over
    pub starts_at: Instant,
    /// When the timed hold under way is over
    pub hold_ends_at: Option<Instant>,
    /// Started by a click on our own window: nothing is sent until the mouse has left it, or the
    /// first click would land on the same button and stop it again
    pub waits_for_leave: bool,

    pub mouse: MouseState,
    pub keys: Vec<Keycode>,
    /// The mouse position that was saved with the hotkey, once
    pub picked: Option<(i32, i32)>,
    /// What was pressed while the hotkeys were off, once
    pub presses: Vec<Press>,
}

impl Default for Status {
    fn default() -> Self {
        Self {
            access: Access::Unknown,
            activity: Activity::Idle,
            clicks: 0,
            starts_at: Instant::now(),
            hold_ends_at: None,
            waits_for_leave: false,
            mouse: MouseState::default(),
            keys: Vec::new(),
            picked: None,
            presses: Vec::new(),
        }
    }
}

/// A wait ended early because the job was stopped.
#[derive(PartialEq, Eq, Debug)]
pub struct Stopped;

/// What a job is told while it runs.
#[derive(Default)]
pub struct Signals {
    is_stopped: AtomicBool,
    /// Whether the mouse has left our window, or never had to
    may_begin: AtomicBool,
}

impl Signals {
    pub fn stop(&self) {
        self.is_stopped.store(true, Ordering::Relaxed);
    }

    fn begin(&self) {
        self.may_begin.store(true, Ordering::Relaxed);
    }

    pub fn check(&self) -> Result<(), Stopped> {
        if self.is_stopped.load(Ordering::Relaxed) {
            Err(Stopped)
        } else {
            Ok(())
        }
    }

    pub fn sleep_until(&self, due: Instant) -> Result<(), Stopped> {
        loop {
            self.check()?;
            let left = due.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(());
            }
            thread::sleep(left.min(Duration::from_millis(WAIT_SLICE_MS)));
        }
    }

    pub fn sleep(&self, time: Duration) -> Result<(), Stopped> {
        self.sleep_until(Instant::now() + time)
    }

    fn sleep_until_stopped(&self) -> Stopped {
        while self.check().is_ok() {
            thread::sleep(Duration::from_millis(WAIT_SLICE_MS));
        }
        Stopped
    }

    fn sleep_until_begin(&self) -> Result<(), Stopped> {
        while !self.may_begin.load(Ordering::Relaxed) {
            self.sleep(Duration::from_millis(WAIT_SLICE_MS))?;
        }
        Ok(())
    }
}

/// A run or hold, as it was when it started.
struct Job {
    orders: Orders,
    /// Started by a click on our own window. The first click is then due one interval later
    /// rather than right away
    by_mouse: bool,
    starts_at: Instant,
    signals: Arc<Signals>,
}

impl Job {
    /// Click until the amount is reached or the job is stopped.
    fn run(
        &self,
        mut click: impl FnMut() -> Result<(), Stopped>,
        mut report: impl FnMut(u64),
    ) -> Result<(), Stopped> {
        let mut rng = rng();
        let orders = &self.orders;
        let mut next_interval = || {
            let interval = match orders.app_mode {
                AppMode::Bot => orders.interval_ms,
                AppMode::Humanlike => vary_interval(orders.interval_ms, &mut rng),
            };
            Duration::from_millis(interval.max(CLICK_INTERVAL_MIN_MS))
        };

        self.signals.sleep_until_begin()?;
        let mut due = self.starts_at.max(Instant::now());
        if self.by_mouse {
            due += next_interval();
        }
        let mut clicks = 0;
        loop {
            self.signals.sleep_until(due)?;
            let clicked_at = Instant::now();
            click()?;
            // The interval includes a click, but is the pause between two holds
            let counts_from = match orders.click.click_type {
                ClickType::Single | ClickType::Double => clicked_at,
                ClickType::Hold => Instant::now(),
            };
            due = counts_from + next_interval();
            clicks += 1;
            report(clicks);
            if Some(clicks) == orders.amount {
                return Ok(());
            }
        }
    }

    /// Hold the button down until the job is stopped.
    fn hold(&self, mouse: (i32, i32), rng: &mut ThreadRng) -> Result<(), Stopped> {
        self.signals.sleep_until_begin()?;
        let click = &self.orders.click;
        if click.click_position == ClickPosition::Coord {
            let mode = self.orders.app_mode;
            move_mouse_to(mode, click.click_coord, mouse, rng, &self.signals)?;
        }
        self.signals.check()?;
        press_button(click.click_btn);
        Err(self.signals.sleep_until_stopped())
    }
}

/// Turns a hotkey going down and up into starting and stopping.
#[derive(Default)]
struct Toggle {
    was_down: bool,
    /// Went down while it could start something
    is_armed: bool,
}

#[derive(PartialEq, Eq, Debug)]
enum Action {
    Nothing,
    Start,
    Stop,
}

impl Toggle {
    fn update(&mut self, is_down: bool, is_on: bool, can_start: bool) -> Action {
        let was_down = std::mem::replace(&mut self.was_down, is_down);
        match (was_down, is_down) {
            (false, true) if is_on => Action::Stop,
            (false, true) => {
                self.is_armed = can_start;
                Action::Nothing
            }
            (true, false) if std::mem::take(&mut self.is_armed) && can_start => Action::Start,
            _ => Action::Nothing,
        }
    }
}

struct State {
    orders: Orders,
    status: Status,
    /// The job under way, and the thread of the last one
    signals: Option<Arc<Signals>>,
    thread: Option<JoinHandle<()>>,
    /// When the last job was done sending
    ended_at: Option<Instant>,
    wants_access: bool,
    is_closing: bool,
}

struct Shared {
    state: Mutex<State>,
    ctx: egui::Context,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn start(self: &Arc<Self>, activity: Activity, by_mouse: bool) {
        let mut state = self.lock();
        if state.status.activity != Activity::Idle || state.is_closing {
            return;
        }
        // Or it would click once in the corner before the watcher stops it
        if state.orders.stops_at(state.status.mouse.coords) {
            return;
        }
        if by_mouse && state.may_be_own_click() {
            return;
        }
        let orders = state.orders.clone();
        let waits_for_leave = by_mouse && orders.click.click_position == ClickPosition::Mouse;
        // The start delay doesn't apply to a hold
        let delay = match activity {
            Activity::Running => orders.start_delay,
            _ => Duration::ZERO,
        };
        let job = Job {
            orders,
            by_mouse,
            starts_at: Instant::now() + delay,
            signals: Arc::default(),
        };
        if !waits_for_leave {
            job.signals.begin();
        }
        state.status.activity = activity;
        if activity == Activity::Running {
            state.status.clicks = 0;
        }
        state.status.starts_at = job.starts_at;
        state.status.waits_for_leave = waits_for_leave;
        state.signals = Some(job.signals.clone());

        let last = state.thread.take();
        let shared = self.clone();
        state.thread = Some(thread::spawn(move || {
            // Its last act is to release the button, which must not come after our first press
            if let Some(last) = last {
                let _ = last.join();
            }
            shared.work(activity, &job);
        }));
    }

    /// The thread of a job.
    fn work(&self, activity: Activity, job: &Job) {
        let mut rng = rng();
        // Its own, as the last position that the watcher read may be from before our last move
        let devices = DeviceState::checked_new();
        let mouse = || match &devices {
            Some(devices) => devices.get_mouse().coords,
            None => self.lock().status.mouse.coords,
        };
        let Orders {
            app_mode,
            click,
            interval_ms,
            ..
        } = job.orders;
        let _ = match activity {
            Activity::Idle => Ok(()),
            Activity::Running => job.run(
                || {
                    let signals = &job.signals;
                    if click.click_type == ClickType::Hold {
                        // The same in both modes: a set time is meant exactly
                        if click.click_position == ClickPosition::Coord {
                            let target = click.click_coord;
                            move_mouse_to(app_mode, target, mouse(), &mut rng, signals)?;
                        }
                        self.report_hold(job, Instant::now() + click.hold);
                        return click_once(click.click_btn, Some(click.hold), signals);
                    }
                    autoclick(app_mode, click, mouse(), interval_ms, &mut rng, signals)
                },
                |clicks| {
                    let mut state = self.lock();
                    // Also after a stop, for a click that was on its way, but not in the next run
                    if job.signals.check().is_ok() || state.signals.is_none() {
                        state.status.clicks = clicks;
                        state.status.hold_ends_at = None;
                    }
                },
            ),
            Activity::Holding => job.hold(mouse(), &mut rng),
        };
        release_pressed();

        // Unless it was stopped: then that is done, and the next job may be under way
        let mut state = self.lock();
        state.ended_at = Some(Instant::now());
        if job.signals.check().is_ok() {
            state.stop();
        }
        drop(state);
        self.ctx.request_repaint();
    }

    fn report_hold(&self, job: &Job, ends_at: Instant) {
        let mut state = self.lock();
        if job.signals.check().is_ok() {
            state.status.hold_ends_at = Some(ends_at);
        }
    }

    /// The watcher thread.
    fn watch(self: &Arc<Self>) {
        if let Some(devices) = self.wait_for_access() {
            self.watch_devices(&devices);
        }
    }

    /// Ask the system for access, again each time the user wants to. `None` once the app closes.
    fn wait_for_access(&self) -> Option<DeviceState> {
        loop {
            let mut state = self.lock();
            if state.is_closing {
                return None;
            }
            if std::mem::take(&mut state.wants_access) {
                drop(state);
                // Not `DeviceState::new`, which crashes the app when it is refused
                let devices = DeviceState::checked_new();
                self.lock().status.access = match devices {
                    Some(_) => Access::Granted,
                    None => Access::Refused,
                };
                self.ctx.request_repaint();
                if devices.is_some() {
                    return devices;
                }
            } else {
                drop(state);
            }
            thread::sleep(Duration::from_millis(WATCH_MS));
        }
    }

    /// Read the mouse and keyboard until the app closes.
    fn watch_devices(self: &Arc<Self>, devices: &DeviceState) {
        let mut autoclick_key = Toggle::default();
        let mut hold_key = Toggle::default();
        let mut last_draw = Instant::now();
        let mut is_stale = false;
        loop {
            let (mouse, keys) = (devices.get_mouse(), devices.get_keys());
            let mut state = self.lock();
            if state.is_closing {
                return;
            }
            let has_changed = state.status.mouse.coords != mouse.coords
                || state.status.mouse.button_pressed != mouse.button_pressed
                || state.status.keys != keys;
            is_stale |= has_changed && state.orders.shows_devices;
            let mut is_urgent = state.read_presses(&mouse, &keys);
            let mut start = None;

            for (toggle, key, activity) in [
                (
                    &mut autoclick_key,
                    state.orders.key_autoclick,
                    Activity::Running,
                ),
                (&mut hold_key, state.orders.key_hold, Activity::Holding),
            ] {
                let is_on = state.status.activity == activity;
                let can_start =
                    state.status.activity == Activity::Idle && state.orders.accepts_hotkeys;
                match toggle.update(keys.contains(&key), is_on, can_start) {
                    Action::Nothing => (),
                    Action::Start => start = Some(activity),
                    Action::Stop => {
                        state.stop();
                        is_urgent = true;
                    }
                }
            }
            if state.status.activity != Activity::Idle && state.orders.stops_at(mouse.coords) {
                state.stop();
                is_urgent = true;
            }

            let is_active = state.status.activity != Activity::Idle;
            state.status.mouse = mouse;
            state.status.keys = keys;
            drop(state);

            // Both with the state unlocked: the window may be waiting for it
            if let Some(activity) = start {
                self.start(activity, false);
                is_urgent = true;
            }
            let refresh_ms = if is_active {
                PROGRESS_REFRESH_MS
            } else {
                INFO_REFRESH_MS
            };
            let is_due = last_draw.elapsed() >= Duration::from_millis(refresh_ms);
            if is_urgent || (is_due && (is_stale || is_active)) {
                last_draw = Instant::now();
                is_stale = false;
                self.ctx.request_repaint();
            }
            thread::sleep(Duration::from_millis(WATCH_MS));
        }
    }
}

impl State {
    fn stop(&mut self) {
        if let Some(signals) = self.signals.take() {
            signals.stop();
        }
        self.status.activity = Activity::Idle;
        self.status.hold_ends_at = None;
        self.status.waits_for_leave = false;
    }

    /// Whether a click on our window may be one that we sent: with the mouse over START or HOLD,
    /// the end of a run or hold would start it again.
    fn may_be_own_click(&self) -> bool {
        let is_sending = self.thread.as_ref().is_some_and(|job| !job.is_finished());
        let own_click = Duration::from_millis(OWN_CLICK_MS);
        is_sending || self.ended_at.is_some_and(|end| end.elapsed() < own_click)
    }

    /// Handle what has just been pressed, other than the keys that start and stop. Returns whether
    /// the window has to know.
    fn read_presses(&mut self, mouse: &MouseState, keys: &[Keycode]) -> bool {
        let is_left_down =
            |mouse: &MouseState| mouse.button_pressed.get(1).copied().unwrap_or_default();
        let clicked = is_left_down(mouse) && !is_left_down(&self.status.mouse);
        let new_keys = keys.iter().filter(|key| !self.status.keys.contains(key));
        let pressed: Vec<Option<Keycode>> = new_keys
            .map(|key| Some(*key))
            .chain(clicked.then_some(None))
            .collect();

        if !self.orders.accepts_hotkeys {
            let presses = pressed.iter().map(|key| Press {
                key: *key,
                mouse: mouse.coords,
            });
            self.status.presses.extend(presses);
            // A window that isn't drawn may not collect them for a long time
            let excess = self.status.presses.len().saturating_sub(PRESSES_KEPT);
            self.status.presses.drain(..excess);
            return !pressed.is_empty();
        }
        let picks = pressed.contains(&Some(self.orders.key_set_coord));
        if picks && self.status.activity == Activity::Idle {
            self.status.picked = Some(mouse.coords);
            self.orders.use_picked(mouse.coords);
            return true;
        }
        false
    }
}

impl Orders {
    /// Click at the picked point, in case a run starts before the window has seen it.
    fn use_picked(&mut self, (x, y): (i32, i32)) {
        self.click.click_coord = (x.into(), y.into());
        self.click.click_position = ClickPosition::Coord;
    }

    /// Whether the mouse being here stops a run or hold: in a corner of the screen, if that option
    /// is on, but not when the clicks themselves go to a corner.
    fn stops_at(&self, mouse: (i32, i32)) -> bool {
        if !self.corner_stop || !in_screen_corner(mouse, &self.monitors) {
            return false;
        }
        let (x, y) = self.click.click_coord;
        let clicks_in_corner = self.click.click_position == ClickPosition::Coord
            && in_screen_corner((x as i32, y as i32), &self.monitors);
        !clicks_in_corner
    }
}

/// The handle that the window keeps. Dropping it stops everything and releases the button.
pub struct Engine {
    shared: Arc<Shared>,
    watcher: Option<JoinHandle<()>>,
}

impl Engine {
    /// Does nothing until [`watch`](Self::watch) is called.
    pub fn new(ctx: egui::Context) -> Self {
        let shared = Arc::new(Shared {
            state: Mutex::new(State {
                orders: Orders::default(),
                status: Status::default(),
                signals: None,
                thread: None,
                ended_at: None,
                wants_access: true,
                is_closing: false,
            }),
            ctx,
        });
        Self {
            shared,
            watcher: None,
        }
    }

    /// Begin to read the mouse and keyboard, unless that is already going on.
    pub fn watch(&mut self) {
        if self.watcher.is_none() {
            let shared = self.shared.clone();
            self.watcher = Some(thread::spawn(move || shared.watch()));
        }
    }

    pub fn set_orders(&self, orders: Orders) {
        let mut state = self.shared.lock();
        state.orders = orders;
        if let Some(picked) = state.status.picked {
            state.orders.use_picked(picked);
        }
    }

    /// What is going on. What was picked and pressed is handed over, and not there the next time.
    pub fn take_status(&self) -> Status {
        let mut state = self.shared.lock();
        let status = state.status.clone();
        state.status.picked = None;
        state.status.presses.clear();
        status
    }

    /// Start a run or hold by a click on our own window.
    pub fn start_by_mouse(&self, activity: Activity) {
        self.shared.start(activity, true);
        self.shared.ctx.request_repaint();
    }

    pub fn stop(&self) {
        self.shared.lock().stop();
        self.shared.ctx.request_repaint();
    }

    /// The mouse is no longer on our window.
    pub fn mouse_has_left(&self) {
        let mut state = self.shared.lock();
        state.status.waits_for_leave = false;
        if let Some(signals) = &state.signals {
            signals.begin();
        }
    }

    /// Ask the system for access to the mouse and keyboard again.
    pub fn ask_for_access(&self) {
        self.shared.lock().wants_access = true;
    }
}

impl Drop for Engine {
    /// So that quitting mid-hold never leaves a button pressed for the whole system. (Does not run
    /// on a release-build panic, since `panic = "abort"`: the panic hook in `main` covers that.)
    fn drop(&mut self) {
        let job = {
            let mut state = self.shared.lock();
            state.is_closing = true;
            state.stop();
            state.thread.take()
        };
        for thread in [job, self.watcher.take()].into_iter().flatten() {
            let _ = thread.join();
        }
        release_pressed();
    }
}

impl Default for Orders {
    fn default() -> Self {
        Self {
            app_mode: AppMode::Bot,
            click: ClickInfo {
                click_btn: ClickButton::Mouse(Button::Left),
                click_coord: (0.0, 0.0),
                click_position: ClickPosition::Mouse,
                click_type: ClickType::Single,
                hold: Duration::ZERO,
            },
            interval_ms: 0,
            amount: None,
            start_delay: Duration::ZERO,
            key_autoclick: HOTKEY_AUTOCLICK,
            key_hold: HOTKEY_HOLD,
            key_set_coord: HOTKEY_SET_COORD,
            accepts_hotkeys: false,
            corner_stop: false,
            monitors: Vec::new(),
            shows_devices: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(orders: Orders) -> Job {
        let job = Job {
            orders,
            by_mouse: false,
            starts_at: Instant::now(),
            signals: Arc::default(),
        };
        job.signals.begin();
        job
    }

    fn state() -> State {
        State {
            orders: Orders {
                accepts_hotkeys: true,
                ..Default::default()
            },
            status: Status::default(),
            signals: None,
            thread: None,
            ended_at: None,
            wants_access: false,
            is_closing: false,
        }
    }

    fn mouse(coords: (i32, i32), left: bool) -> MouseState {
        MouseState {
            coords,
            button_pressed: vec![false, left],
        }
    }

    #[test]
    fn a_run_ends_at_its_amount() {
        let job = job(Orders {
            amount: Some(3),
            ..Default::default()
        });
        let (mut clicks, mut reported) = (0, Vec::new());
        let end = job.run(
            || {
                clicks += 1;
                Ok(())
            },
            |clicks| reported.push(clicks),
        );
        assert_eq!((end, clicks, reported), (Ok(()), 3, vec![1, 2, 3]));
    }

    #[test]
    fn a_run_keeps_its_interval_and_start_delay() {
        let interval = Duration::from_millis(15);
        let mut job = job(Orders {
            amount: Some(3),
            interval_ms: 15,
            ..Default::default()
        });
        let delay = Duration::from_millis(20);
        job.starts_at += delay;
        let mut times = vec![job.starts_at];
        let click = || {
            times.push(Instant::now());
            Ok(())
        };
        assert_eq!(job.run(click, |_| ()), Ok(()));
        assert!(times.is_sorted());
        assert!(times[2] - times[1] >= interval && times[3] - times[2] >= interval);
    }

    #[test]
    fn the_interval_is_the_pause_between_two_holds() {
        let hold = Duration::from_millis(20);
        let mut orders = Orders {
            amount: Some(2),
            interval_ms: 20,
            ..Default::default()
        };
        orders.click.click_type = ClickType::Hold;
        let job = job(orders);
        let started = Instant::now();
        let click = || job.signals.sleep(hold);
        assert_eq!(job.run(click, |_| ()), Ok(()));
        assert!(started.elapsed() >= hold * 2 + Duration::from_millis(20));
    }

    #[test]
    fn a_run_started_by_mouse_waits_one_interval() {
        let mut job = job(Orders {
            amount: Some(1),
            interval_ms: 15,
            ..Default::default()
        });
        job.by_mouse = true;
        let started = Instant::now();
        assert_eq!(job.run(|| Ok(()), |_| ()), Ok(()));
        assert!(started.elapsed() >= Duration::from_millis(15));
    }

    #[test]
    fn stopping_ends_a_long_wait() {
        let job = job(Orders {
            interval_ms: 3_600_000,
            ..Default::default()
        });
        let signals = job.signals.clone();
        let mut clicks = 0;
        thread::scope(|scope| {
            scope.spawn(|| {
                thread::sleep(Duration::from_millis(20));
                signals.stop();
            });
            let click = || {
                clicks += 1;
                Ok(())
            };
            assert_eq!(job.run(click, |_| ()), Err(Stopped));
        });
        assert_eq!(clicks, 1);
    }

    #[test]
    fn nothing_is_clicked_while_the_mouse_is_on_our_window() {
        let mut job = job(Orders::default());
        job.signals = Arc::default();
        let signals = job.signals.clone();
        thread::scope(|scope| {
            scope.spawn(|| {
                thread::sleep(Duration::from_millis(20));
                signals.stop();
            });
            assert_eq!(job.run(|| panic!("clicked"), |_| ()), Err(Stopped));
        });
    }

    #[test]
    fn a_hotkey_starts_when_released_and_stops_when_pressed() {
        let mut toggle = Toggle::default();
        assert_eq!(toggle.update(true, false, true), Action::Nothing);
        assert_eq!(toggle.update(false, false, true), Action::Start);
        assert_eq!(toggle.update(false, true, false), Action::Nothing);
        assert_eq!(toggle.update(true, true, false), Action::Stop);
        // The same press must not start it again
        assert_eq!(toggle.update(true, false, true), Action::Nothing);
        assert_eq!(toggle.update(false, false, true), Action::Nothing);
    }

    #[test]
    fn a_hotkey_pressed_while_it_is_off_starts_nothing() {
        let mut toggle = Toggle::default();
        toggle.update(true, false, false);
        assert_eq!(toggle.update(false, false, true), Action::Nothing);
    }

    #[test]
    fn the_hotkey_picks_the_mouse_position_only_while_idle() {
        let mut state = state();
        let here = mouse((-40, 300), false);
        state.status.activity = Activity::Running;
        assert!(!state.read_presses(&here, &[HOTKEY_SET_COORD]));
        assert_eq!(state.status.picked, None);

        state.status.activity = Activity::Idle;
        assert!(state.read_presses(&here, &[HOTKEY_SET_COORD]));
        assert_eq!(state.status.picked, Some((-40, 300)));
        let click = state.orders.click;
        assert_eq!(click.click_coord, (-40.0, 300.0));
        assert!(click.click_position == ClickPosition::Coord);
    }

    #[test]
    fn presses_are_passed_on_only_while_the_hotkeys_are_off() {
        let mut state = state();
        let here = mouse((5, 6), true);
        assert!(!state.read_presses(&here, &[Keycode::Q]));
        assert_eq!(state.status.presses, []);

        state.orders.accepts_hotkeys = false;
        assert!(state.read_presses(&here, &[Keycode::Q]));
        let press = |key| Press { key, mouse: (5, 6) };
        assert_eq!(state.status.presses, [press(Some(Keycode::Q)), press(None)]);

        // Still down: not pressed again
        state.status.mouse = here.clone();
        state.status.keys = vec![Keycode::Q];
        assert!(!state.read_presses(&here, &[Keycode::Q]));
    }

    #[test]
    fn a_click_right_after_a_run_may_be_its_own() {
        let mut state = state();
        assert!(!state.may_be_own_click());
        state.ended_at = Some(Instant::now());
        assert!(state.may_be_own_click());
        state.ended_at = Instant::now().checked_sub(Duration::from_millis(OWN_CLICK_MS));
        assert!(!state.may_be_own_click());
    }

    #[test]
    fn a_corner_stops_unless_the_clicks_go_there() {
        let mut orders = Orders {
            corner_stop: true,
            monitors: vec![MonitorArea {
                left: 0,
                top: 0,
                right: 1440,
                bottom: 900,
            }],
            ..Default::default()
        };
        assert!(orders.stops_at((0, 0)));
        assert!(!orders.stops_at((700, 400)));
        orders.use_picked((1439, 899));
        assert!(!orders.stops_at((0, 0)));
        orders.use_picked((700, 400));
        assert!(orders.stops_at((0, 0)));
        orders.corner_stop = false;
        assert!(!orders.stops_at((0, 0)));
    }
}
