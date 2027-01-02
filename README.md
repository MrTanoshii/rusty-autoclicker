# Rusty AutoClicker

<div align="center">

[![Latest Version](https://img.shields.io/github/v/tag/MrTanoshii/rusty-autoclicker.svg?label=Version&sort=semver&color=orange)](https://github.com/MrTanoshii/rusty-autoclicker/releases)
[![CC0-1.0 License](https://img.shields.io/badge/License-CC0--1.0-blue)](https://github.com/MrTanoshii/rusty-autoclicker/blob/main/LICENSE)
[![MSRV](https://img.shields.io/badge/rustc-1.101+-blue)](https://github.com/MrTanoshii/rusty-autoclicker/blob/main/Cargo.toml)
[![Rust Check](https://github.com/MrTanoshii/rusty-autoclicker/actions/workflows/rust_check.yml/badge.svg?branch=main)](https://github.com/MrTanoshii/rusty-autoclicker/actions/workflows/rust_check.yml)
[![Linux Build](https://github.com/MrTanoshii/rusty-autoclicker/actions/workflows/linux_build.yml/badge.svg?branch=main)](https://github.com/MrTanoshii/rusty-autoclicker/actions/workflows/linux_build.yml)
[![macOS Build](https://github.com/MrTanoshii/rusty-autoclicker/actions/workflows/macos_build.yml/badge.svg?branch=main)](https://github.com/MrTanoshii/rusty-autoclicker/actions/workflows/macos_build.yml)
[![Windows Build](https://github.com/MrTanoshii/rusty-autoclicker/actions/workflows/windows_build.yml/badge.svg?branch=main)](https://github.com/MrTanoshii/rusty-autoclicker/actions/workflows/windows_build.yml)

</div>

## Table of Content

- [Screenshots](#screenshots-top)
- [Features and Roadmap](#features--roadmap-top)
- [Installation](#installation-top)
- [Building from Source](#building-from-source-top)
- [Contributing](#contributing-top)
- [Acknowledgements](#acknowledgements-top)

## Screenshots [:top:](#table-of-content)

<div align="center">

##### Main Interface

[![](/screenshots/v2.6.0/rusty-autoclicker_main_interface.png?raw=true "Main Interface")](#)

##### Hotkey Change

[![](/screenshots/v2.6.0/rusty-autoclicker_hotkey_change.png?raw=true "Hotkey Change")](#)

##### Options

[![](/screenshots/v2.6.0/rusty-autoclicker_options.png?raw=true "Options")](#)

##### Setting Coordinates

[![](/screenshots/v2.6.0/rusty-autoclicker_setting_coordinates.png?raw=true "Setting Coordinates")](#)

</div>

## Features & Roadmap [:top:](#table-of-content)

Features that currently are or will be implemented.

- [x] Built in Rust
- [x] Cross-compatible with Linux, macOS and Windows
- [x] Free and Open Source Software
- [x] Bot Mode
- [ ] Humanlike Mode
  - [x] Tweening when moving to desired click position (natural acceleration, correction and timing)
  - [x] Randomizing time between clicks
  - [x] Randomizing click duration (how long the button stays pressed)
  - [ ] Random mouse movement between clicks (if click interval permits)
- [x] Mouse & Preset Coordinates Mode
- [x] Infinite & fixed click amount
- [x] Left/Middle/Right mouse clicks (no middle click on macOS)
- [x] Keyboard key presses instead of mouse clicks
- [x] Single/Double mouse clicks
- [x] Hold for a set time, once or repeatedly
- [x] User customizable hotkeys
- [x] Save the mouse position as the coordinates to click with a hotkey
- [x] Delay before clicking starts
- [x] Stop when the mouse is pushed into a corner of the screen
- [x] Keep the window always on top
- [x] Options
  - [x] Remember values and hotkeys between runs
  - [x] Show or hide mouse & key info
  - [x] Use the low-power or the faster graphics card, on computers with both
  - [x] Reset to defaults

### Advanced features

These features are being considered but are not confirmed.

- Click sequence
- Profiles (e.g. Profile for a specific app/game)
- Time-based clicking (e.g. every day/week/fortnight/month at 08:00 am)

## Installation [:top:](#table-of-content)

Prebuilt binaries for Linux, macOS and Windows are attached to every [release](https://github.com/MrTanoshii/rusty-autoclicker/releases).

> [!NOTE]
> These binaries are **not code-signed or notarized** (that requires a paid Apple Developer account). They are safe, but the OS may warn you on first launch. See the platform notes below.

### macOS app

Releases after v2.5.1 include an app with an icon, which opens without a Terminal window.

1. Download [rusty-autoclicker-macos-app.zip](https://github.com/MrTanoshii/rusty-autoclicker/releases/latest/download/rusty-autoclicker-macos-app.zip), open it, and move **Rusty AutoClicker** to Applications.
2. Open the app. macOS blocks it the first time: allow it in **System Settings → Privacy & Security → "Open Anyway"**.
3. Grant the [permissions](#macos-permissions).

### macOS (manual download)

This is the bare program, to run from a terminal. Because the binary is unsigned, double-clicking the `.tar.gz` in Finder makes macOS Gatekeeper show *"Apple could not verify … is free of malware"*. To avoid it, **extract from the Terminal instead of Finder** — the command-line `tar` does not propagate the quarantine flag:

```shell
# Download (curl does not set the quarantine flag either)
curl -LO https://github.com/MrTanoshii/rusty-autoclicker/releases/latest/download/rusty-autoclicker-macos.tar.gz

# Extract from Terminal (NOT by double-clicking in Finder)
tar -xzf rusty-autoclicker-macos.tar.gz

./rusty-autoclicker-macos
```

If you did download/extract via the browser and Finder and already hit the warning, clear the quarantine flag manually:

```shell
xattr -d com.apple.quarantine ./rusty-autoclicker-macos
```

…or open it once via **System Settings → Privacy & Security → "Open Anyway"**.

#### macOS permissions

> [!IMPORTANT]
> macOS requires **Accessibility** *and* **Input Monitoring** permissions for the app to read hotkeys and move/click the mouse. Grant both under **System Settings → Privacy & Security** when prompted.

### Linux (manual download)

```shell
curl -LO https://github.com/MrTanoshii/rusty-autoclicker/releases/latest/download/rusty-autoclicker-linux.tar.gz
tar -xzf rusty-autoclicker-linux.tar.gz
./rusty-autoclicker-linux
```

The binary is built on Ubuntu 24.04. If an older system reports a missing `GLIBC` version, [install from source](#install-from-source-with-cargo).

### Windows

Download `rusty-autoclicker-windows.exe` from the [latest release](https://github.com/MrTanoshii/rusty-autoclicker/releases/latest) and run it. SmartScreen may warn about an unrecognized publisher — choose **More info → Run anyway**.

### If the window doesn't open

On a computer with both a built-in and a separate graphics card, the app uses the built-in one to save power. If the window stays blank or doesn't open, start the app once with the other card:

```shell
# Linux and macOS, with the name of the file you downloaded
WGPU_POWER_PREF=high ./rusty-autoclicker-linux
```

```powershell
# Windows, in PowerShell
$env:WGPU_POWER_PREF = "high"; .\rusty-autoclicker-windows.exe
```

If that helps, turn on **Options → "Use the faster graphics card"** to keep it that way.

### Check a download

Releases after v2.5.1 record which commit and workflow built each file. With the [GitHub CLI](https://cli.github.com/), check a download with:

```shell
gh attestation verify rusty-autoclicker-linux.tar.gz --repo MrTanoshii/rusty-autoclicker
```

The licences of everything built into the app are in `rusty-autoclicker-licenses.txt`, attached to the same releases.

### Install from source with Cargo

If you have the [Rust toolchain](https://rustup.rs/), you can build and install directly — locally compiled binaries are never quarantined:

```shell
cargo install --locked --git https://github.com/MrTanoshii/rusty-autoclicker
```

On Linux, install the [system dependencies](#linux) first.

## Building from Source [:top:](#table-of-content)

Install [rustup](https://rustup.rs/). The first `cargo` command you run in the project downloads the Rust version set in [rust-toolchain.toml](rust-toolchain.toml).

### OS specific requirements

#### Fedora Rawhide (not tested)

```shell
dnf install clang clang-devel clang-tools-extra libxkbcommon-devel pkg-config libxcb-devel
```

#### Linux

```shell
sudo apt-get install libx11-dev libxtst-dev libxkbcommon-dev
```

### Running

```shell
cargo run --release
```

#### Linux crash fix

If the app crashes on Wayland, start it with an empty `WAYLAND_DISPLAY`. It then uses X11, which a Wayland desktop provides through XWayland:

```shell
WAYLAND_DISPLAY= cargo run --release
```

### Build

```shell
cargo build --release
```

## Contributing [:top:](#table-of-content)

Please follow the [CONTRIBUTING.md](CONTRIBUTING.md) guide.

## Acknowledgements [:top:](#table-of-content)

The Humanlike Mode mouse movement is based on the `human()` formula from [I spent 4 days trying to fake a human mouse](https://sylvestre.dev/blog/human-mouse-movement) by Sylvestre Graziani.

The mouse, keyboard, computer and gear icons come from [emoji-icon-font](https://github.com/jslegers/emoji-icon-font) by John Slegers (MIT License). The face and warning icons come from [Noto Emoji](https://github.com/googlefonts/noto-emoji) by Google (SIL Open Font License 1.1). Both licence texts are in [assets/icon-fonts](assets/icon-fonts/README.md).
