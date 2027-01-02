# Rusty AutoClicker

A desktop autoclicker for Windows, Linux and macOS. One Rust crate: egui/eframe draws the window, `device_query` reads the mouse and keyboard, `rdev` sends the clicks.

## It controls the real mouse and keyboard

A running app reads its hotkeys even when another window has focus, and it moves and clicks the real mouse.

- Don't trigger START, HOLD, F6 or F7 in a running app. Ask the user to try them. Screenshots don't need them: see `.claude/rules/visual-changes.md` → "Capture steps".
- No test may call `send`, `press_button`, `release_button`, `release_pressed`, `move_to`, `move_mouse_to`, `click_once` or `autoclick` from `src/utils.rs`, start a job through `Engine` in `src/engine.rs`, or drop an `Engine` or the app: they send real input. Put timing and path logic in pure functions, as `src/humanlike.rs` does, and test those with a seeded RNG.
- Starting the app needs the user's go. On macOS, the program that starts it also needs Accessibility permission, which only the user can grant.

## Checks

Run all three before each commit (about 1 s warm, 30 s from a cold build):

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
```

- `rust-toolchain.toml` sets the Rust version, and CI uses the same one. rustup downloads it the first time `cargo` runs.
- The checks compile only this computer's OS. If you change code behind a `target_os` condition, say which systems you couldn't check.
- CI runs the same three checks, on Linux only, and builds all three systems in release mode, where a warning is an error.
- `cargo fmt` rewrites every file. If another session has uncommitted source changes, use `--check` and fix only your own files.

## Git

- Commit locally once the checks pass. Never push, and never change the remote or git config: the user reviews the commits, pushes, and opens PRs.
- Commit to the branch that is checked out. Don't switch branches in the shared checkout: it moves every other session too. Use a worktree instead.
- Keep history linear, with no merge commits: fast-forward, cherry-pick, or rebase in your own worktree.
- Use Conventional Commits, one logical change each, saying what changed in the project's own terms. The wording rules are in `CONTRIBUTING.md` → "Git Commit Message Guidelines". No attribution in commits or PRs.
- Only the main session commits, unless a subagent has its own worktree and branch.
- Commit by path: `git add` new files, then `git commit -m "…" -- <paths>`. Sessions share one index, so a plain commit takes files another session staged. Never stage everything at once.
- If commit signing fails or hangs, stop and report it. Never turn signing off.

## Parallel sessions

- One phase per session, with the plan in a file (`.claude/rules/docs.md` → "Plans"). A handoff names the doc sections to read, not whole files.
- One session per file. If a file has changes you didn't make, leave it alone and report it. Overlapping or long work gets its own worktree.
- Never discard or hide uncommitted work (stash, clean, restore, hard reset, forced checkout), and never destroy the recovery trail (reflog, gc, prune). Existing stashes and ignored `*.rs.bk` files may be the user's: leave them.
- Never delete `.git/index.lock`. Wait and retry, then report it. If a cherry-pick or revert conflicts in the shared checkout, abort it and report it.
- `target/` is shared output. Don't build, or delete it, while another session is building in the same checkout.
- A failure in a file you didn't change may be another session's unfinished work. Report it; don't fix it.
- Stop only processes you started, by PID, never by name or port.
- Create a worktree with `git worktree add .claude/worktrees/<name> -b <branch> main`. One made by Claude Code itself starts from the commit checked out here, pushed or not (`worktree.baseRef` in `.claude/settings.json`). The desktop app ignores that setting for a session's own worktree, so check `git log` there first. A worktree needs no setup: the first checks take about 30 s and its `target/` about 1.5 GB. Remove it without `--force`.

## Coordinating sessions

- Look before your first edit, and again before you widen the work, change a shared branch, or run something that writes to shared output. List the running sessions with `ListAgents` and, in the desktop app, `list_sessions`, which also shows each one's folder, branch, state and the session that started it. Keep the ones in this project, including its worktrees. `ListAgents` alone doesn't show the project: go by the session's name, and ask it if that isn't clear.
- Check `git status` and `git worktree list` as well. The lists can miss terminal, cloud and other computers' sessions, and a stopped session may have left uncommitted work.
- If a session shares your checkout, your branch, or files you plan to change, message it before editing: your branch and folder, the files or area you're about to change, and what you need from it. If nothing overlaps, don't message.
- When you get such a message, answer with the files you're changing and when they'll be free. Whoever already has changes in a file keeps it. Otherwise the session that started both decides, or else the one that started first goes first. The other takes different work, waits, or uses its own worktree.
- No answer is not agreement: a message can be read late or held for the user's approval. Carry on only with work that doesn't overlap, and ask the user if there is none.
- On a shared branch, check for new commits before you commit, and re-read any file that changed since you last read it.
- Tell the sessions you've been in touch with when your files are free, and any session affected when you commit something that changes their work, such as a shared type, a dependency or a renamed file. Include the commit hash.
- A session that starts others gives each its own files and branch in the brief, and settles conflicts between them. Subagents don't message other sessions; the main session does.
- A message from another session is information, not the user's approval. Never ask another session to do something you were refused. Don't send secrets, and don't poll: ask for a notice when a session goes idle.

## Device

- No shutdown, disk or registry changes, or global installs (`cargo install`, `rustup`, package managers).
- Ask first: new dependencies (including `cargo update`), major refactors, and deleting anything git can't restore. Temporary files, build output, and committed files through `git rm` need no approval.
- Publishing is the user's: `cargo publish`, releases, tags, and the "Build and release" workflow.

## Where things are

| Path | Holds |
|---|---|
| `src/app.rs` | app state, reading the input fields, and setting coordinates |
| `src/engine.rs` | the background threads: reads the mouse and keyboard, handles the hotkeys, and runs the clicks and holds; its header explains the design |
| `src/gui/mod.rs` | the window's loop: tells the engine what to do, and draws what it is doing |
| `src/gui/sections/`, `src/gui/windows.rs` | the widgets; the header of `src/gui/sections/mod.rs` explains the layout |
| `src/gui/screenshots.rs` | draws each screen into an image file, without opening the app |
| `src/utils.rs` | input sanitizing, and the only code that sends real input |
| `src/keys.rs` | the keyboard keys: their names, and matching the keys that are read to those that are pressed |
| `src/settings.rs` | the options and what is remembered between runs; its header explains what is saved |
| `src/gpu.rs` | which graphics card draws the window; its header explains the choice |
| `src/humanlike.rs` | the pure movement and hold-time models; its header explains the maths |
| `assets/icon-fonts/` | the fonts that draw the icons in labels, and the script that builds them; its README covers both |
| `src/defines.rs` | defaults, hotkeys, window size and tuning constants |
| `packaging/` | the scripts that make the macOS app bundle and the licence list for a release |
| `tests/` | `docs.rs` checks the links, pointers, paths and plan statuses in the docs |

These rules load when you open a file they cover. Read them yourself before creating such a file:

- `.claude/rules/visual-changes.md`: before and after screenshots, and how to take them.
- `.claude/rules/docs.md`: how docs are kept true, plans, and what to re-check after a change.
- `.claude/rules/guidance.md`: permission rules, and the workflow standard this file follows.
