# Main screen redesign

**Status: in progress (phase 5).**

The app is set up once, then driven by hotkey from another window, usually a game. So the window has two jobs: before a run, a setup sheet read from top to bottom; during a run, showing at a glance that it is on and how far along it is.

## What stays

- One setting per line: name on the left, controls on the right, a divider between lines.
- The monospace font, the dark colours, blue for what is selected, the icons, and the wording.
- START and HOLD as a pair, each showing its hotkey.

Anything that affects a run stays on the main screen, not in a menu or a list. The window stays compact.

## The screen

About 440 × 258, drawn in a prototype on `d365f18`, which was 550 × 311.

```text
⌨ Hotkeys  Options                       [Bot]  Humanlike
Click Interval            [0] hr [0] min [0] sec [100] ms
Click Button            [Left]  Right  Middle | ⌨ Space
Click Type                              [Single]  Double
Click Amount (0 = forever)                            [0]
Click Position         [Mouse] | Coords  [0] [0]   Set
Start Delay             [0] sec | Corner Stop  On Top
[       🖱 START (F6)       ] [        HOLD (F7)        ]
Mouse 640, 400                  rusty-autoclicker v2.6.0
```

- While running or holding, the active button is blue and has a second line: `12 / 50 clicks`, `12 clicks`, `starts in 5 s`, `holding Left`, or that it waits for the mouse to leave the window. Every setting is disabled.
- The bottom bar shows the mouse position and what is pressed, if "Show mouse and key info" is on.
- "Middle" stays hidden on macOS, where `rdev` can't send it.
- Tab follows the reading order, and each field has its name for screen readers.

## Phases

One session each, in this order. Each ends with the three checks, before and after screenshots of what changed, and the docs it makes false.

### Phase 1: small fixes

- macOS without Accessibility permission: say what to grant, with a button to check again, instead of crashing at startup. `DeviceState::new()` panics there, `DeviceState::checked_new()` doesn't.
- START by mouse doesn't click itself off: with "Mouse" as the position, clicks wait until the mouse has left our own window, and HOLD waits the same way. "Coords" is not affected, since the user picked that point, nor are the hotkeys: a game may cover our window, which then doesn't learn where the mouse is.
- Humanlike varies the time between clicks around the interval and keeps the average. The model goes into `src/humanlike.rs`, tested with a seeded RNG.

Done when the user has tried START and HOLD by mouse, and a start without the permission.

### Phase 2: main screen

- The screen above, in `src/gui/sections/` and `src/gui/mod.rs`. Start delay, corner stop and always on top move here from "Options".
- Click the key on the "Click Button" line, then press the new one. Right-click it for today's full list, which also has the keys `device_query` can't read: PrintScreen, ScrollLock, Pause, NumLock, IntlBackslash and Function.
- Selecting "Mouse" no longer resets Right or Middle to Left, and the button can't be changed during a run.

Done when every entry in `SCREENS` is drawn again, with new ones for waiting for a key and waiting for the mouse to leave the window.

### Phase 3: hotkeys, options and coordinates

- Changing a hotkey can be cancelled and keeps the old one. Two actions can't share a key, and neither can an action and the key being pressed.
- F8 saves the mouse position from anywhere and selects "Coords". It does nothing during a run or hold.
- "Set" still opens the bar that follows the mouse. Click or F8 confirms, Escape cancels and restores the old coordinates. A saved Escape as the confirm key becomes F8.
- "Options" keeps remembering values, mouse and key info, and the reset, and gains the egui and eframe credits.

Done when the user has tried F8, the bar, and changing and cancelling each hotkey.

### Phase 4: clicks and hotkeys on their own thread

- Clicks and hotkeys no longer depend on the window being drawn ([#3](https://github.com/MrTanoshii/rusty-autoclicker/issues/3), [#5](https://github.com/MrTanoshii/rusty-autoclicker/issues/5)).
- STOP ends a glide or a press that is under way, and always releases the button.
- The window redraws only when something changes ([#45](https://github.com/MrTanoshii/rusty-autoclicker/issues/45)). Measure the CPU use before and after, idle and running ([#60](https://github.com/MrTanoshii/rusty-autoclicker/issues/60)).

Write its design before the code: it changes what sends real input. Done when the user has tried it on each system they have.

### Phase 5: timed holds

- "Click Type" gets "Hold" with a number of seconds, run by START ([#68](https://github.com/MrTanoshii/rusty-autoclicker/issues/68)). With it selected, the interval is the pause between two holds. HOLD (F7) stays as it is.

After phase 4, because until then a hold would freeze the window and STOP couldn't end it.

## Decisions

- **The screen before the thread.** The user's choice. Rejected: the thread first, which would spare reworking the status and the START and HOLD wiring. Until phase 4, clicks can still slow down in the background.
- **Evolve the original screen.** Rejected: a status header with segmented controls, and a two-row version with dropdowns. The first had no workflow behind it and lost the app's character, the second hid the settings.
- **Stay on eframe.** A move to Slint would mean rewriting the UI and wouldn't fix what phase 4 fixes.
- **Corner stop stays off by default.**

## Not in this plan

- Wayland ([#61](https://github.com/MrTanoshii/rusty-autoclicker/issues/61)): its own plan, on top of phase 4.
- Unfocused windows on macOS ([#64](https://github.com/MrTanoshii/rusty-autoclicker/issues/64)): needs to be reproduced first.
- Several click positions, and profiles.
