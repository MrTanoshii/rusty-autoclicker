# Icon fonts

The icons in the app's labels, so that no library or operating system decides how they look.

| Icon | Code point | File | Taken from |
|---|---|---|---|
| 🖱 mouse | U+1F5B1 | `icons-devices.ttf` | [emoji-icon-font](https://github.com/jslegers/emoji-icon-font) 1.1 |
| ⌨ keyboard | U+2328 | `icons-devices.ttf` | emoji-icon-font 1.1 |
| 🖥 computer | U+1F5A5 | `icons-devices.ttf` | emoji-icon-font 1.1 |
| ⚙ gear | U+2699 | `icons-devices.ttf` | emoji-icon-font 1.1 |
| 😆 face | U+1F606 | `icons-symbols.ttf` | [Noto Emoji](https://github.com/googlefonts/noto-emoji) 1.05 |
| ⚠ warning sign, in egui's debug build label | U+26A0 | `icons-symbols.ttf` | Noto Emoji 1.05 |

`ICON_FONTS` in `src/defines.rs` embeds both files and sets their size. A test in `src/app.rs` fails if a label uses an icon that no font has.

**Licences.** `icons-devices.ttf` is under the MIT License (`LICENSE-MIT.txt`), `icons-symbols.ttf` under the SIL Open Font License (`LICENSE-OFL.txt`). Each font also carries its own licence text inside, because the released app is a single file.

**Why two files.** egui fits icons to the pixel grid using limits that depend on the font's unit size, and the two sources use different ones. In a single file, some icons came out visibly different at 12 pt.

## Rebuild

`build.py` needs [fonttools](https://github.com/fonttools/fonttools), which `uv` fetches for this one command. The source fonts come with egui, so after a `cargo build` they are in cargo's registry. Run it from the repository's root:

```bash
uv run --no-project --with fonttools==4.69.1 assets/icon-fonts/build.py ~/.cargo/registry/src/*/epaint_default_fonts-0.38.1/fonts
```

It produces the same bytes every time. If a newer egui no longer brings that folder, download [epaint_default_fonts 0.38.1](https://crates.io/crates/epaint_default_fonts/0.38.1) and pass its `fonts` folder.

## Use your own drawing

1. Save the drawing as an SVG next to `build.py`, named after the code point: `1F5B1.svg` for the mouse. Use filled shapes only: outlines (strokes) and colours are ignored.
2. Rebuild. The drawing is centred in the old icon's box, as large as fits.

For a new icon, add its code point to `icons` in `build.py`. The source font must have that character, even if you replace its drawing.
