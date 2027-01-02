---
paths:
  - "src/gui/**"
  - "src/app.rs"
  - "src/main.rs"
  - "src/defines.rs"
  - "src/types.rs"
  - "src/keys.rs"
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
8. Keep the files out of the repo, except new README images the user asked for.

## Capture steps

Draw the screens into image files with the ignored test in `src/gui/screenshots.rs`. It opens no window, sends no input and needs no permission, so it doesn't need the user's go. Use a new folder outside the repo for each version, and create it first:

```bash
SCREENSHOT_DIR=<folder> cargo test take_screenshots -- --ignored
```

- It writes one image per entry in `SCREENS`, named after it. If a change affects a screen or state that has no entry, add one. That screen is then missing from the "before", so add the entry there too when the old version can show it.
- The values, mouse position and size are fixed, and saved settings aren't read. Any difference between two images comes from the code, so compare the pixels as well.
- For a "before" from an earlier commit, run it in a worktree at that commit. The test is missing from commits up to `cd13e8c`: copy the file there, add its `mod` line to `src/gui/mod.rs`, and take out the entries that version can't show.
- One theme (dark) and one size, `WINDOW_WIDTH` × `WINDOW_HEIGHT` in `src/defines.rs`. No other size needs a pair unless the change is about resizing.

**What the images leave out.**

- The window itself: title bar, icon, staying on top, position, and how it behaves. Ask the user to look, or for the pair. Don't ask for macOS permissions to capture it: the user declined them.
- Open lists and hover texts, unless an entry is added that opens them.
- "Middle" on the "Click Button" line on macOS: it isn't offered there. Neither are keys that `rdev` can't press there.
- The graphics error dialog: it needs a computer whose graphics fail to start.
