---
paths:
  - "src/gui/**"
  - "src/app.rs"
  - "src/main.rs"
  - "src/defines.rs"
  - "src/types.rs"
  - "assets/**"
  - "screenshots/**"
---

# Visual changes

The user should see exactly what changed without running the project.

1. Every change to something people see gets before and after screenshots, small fixes included: layout, widgets, on-screen text, the window itself, the icon.
2. Take the "before" ahead of the first edit. If it was missed, capture it from the commit before the change in a separate worktree. If that isn't possible, report it as missing; never pass off another image as the "before". The images in `screenshots/` are for the README and may be older than the code.
3. Take the "after" once the checks pass, with the same screen, size, build profile and field values, so the pair differs only by the change.
4. Take a pair for each screen and state the change affects. One pair is enough for a small fix. For motion, use a short recording or the same fixed moments.
5. Compare each pair yourself first. A difference you didn't intend is a bug: fix it or report it.
6. Show the user the pairs before your closing message, each "before" next to its "after", with a one-line caption naming the screen.
7. The main session takes them, or makes sure a subagent that can does. Brief whoever builds the change only after the "before" exists.
8. Keep the files out of the repo, except new README images the user asked for. Quit the app you started.

## Capture steps

Not yet tried from a Claude Code session: when these steps were written, the session had neither permission below. Correct them the first time you use them.

**Before you start.** The user has to agree to the app being started. On macOS they also have to grant Accessibility (the app stops at launch without it) and Screen Recording (for the capture) to the program that runs your commands. If either is missing, ask the user for the pair, or report it as missing.

**Start it** and keep the PID. A debug build prints a line per frame, so drop its output:

```bash
cargo build
./target/debug/rusty-autoclicker >/dev/null 2>&1 & echo $!
```

**Capture the window on macOS.** The first command prints the window's ID and size; put the ID in the second. On Windows and Linux, use the system's own window capture.

```bash
swift - rusty-autoclicker <<'EOF'
import CoreGraphics
let windows = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as! [[String: Any]]
for w in windows where w["kCGWindowOwnerName"] as? String == CommandLine.arguments[1] {
    print(w["kCGWindowNumber"]!, w["kCGWindowBounds"]!)
}
EOF
```

```bash
screencapture -o -x -l <window id> <file outside the repo>.png
```

**Sizes and themes.** One theme (dark) and one default size, `WINDOW_WIDTH` × `WINDOW_HEIGHT` in `src/defines.rs`. No other size needs a pair unless the change is about resizing.

**Quit it** with `kill <pid>`, as soon as you have the image: its hotkeys work the whole time it is open.

| Screen or state | How to reach it |
|---|---|
| Main, Bot mode | shown at start |
| Main, Humanlike mode | "😆 Humanlike" in the top bar |
| Keyboard button choice | "Keyboard" in the "Buttons" row |
| Hotkeys window | "⌨ Hotkeys" in the top bar |
| Options window | "Options" in the top bar |
| Options window, confirming the reset | "Reset to defaults" in the Options window, then "Cancel" |
| Waiting for a key ("PRESS ANY KEY") | a button in the Hotkeys window. The next key pressed in any program becomes the hotkey |
| Setting coordinates | "Set Coords". The window shrinks, loses its frame and follows the mouse until Esc or a left click |
| Running (STOP, "Remaining n", or "Starts in n s" with a start delay) | set "hr" to 1 or more, then click the START **button**, capture, click STOP. Never F6: the hotkey clicks at once, while the button waits one full interval first |

**What differs between two captures anyway.** The app starts with the values and options saved by the last run, the user's own included, so check that both captures show the same ones, and put back whatever you change. The main screen shows the live mouse position and pressed keys, so park the mouse in the same place. A debug build shows a warning in the bottom bar, so use the same profile for both. The title contains the version.

**What can't be captured.**

- The holding state (RELEASE): entering it presses the real mouse button.
- "Middle" in the mouse button list on macOS: it isn't offered there.
- The graphics error dialog: it needs a computer whose graphics fail to start.
