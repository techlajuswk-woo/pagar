# Pagar

Pagar is a Windows desktop organizer. It groups icons into dark panels that stay on the wallpaper, so the desktop is easier to scan without moving files off the machine.

The name comes from the Malay word *pagar* (fence).

## What it does

- Groups desktop items into panels, with tabs for folders, apps, and files.
- Shows a folder as a live list, including search.
- Lets you draw an empty area of the desktop to create a new group.
- Lets you drag the wallpaper sideways to open another screen, then drag back to the first one.
- Collects loose desktop icons into groups.
- Hides or shows groups, and can hide the loose desktop icons.
- Starts with Windows and adds a Start menu shortcut.

## Shortcuts

| Action | Shortcut |
| --- | --- |
| Peek at groups above other windows | `Win+Shift+Space` |
| Hide or show groups | `Ctrl+Shift+D` |
| Create a group | Drag on empty wallpaper |
| New screen | Drag empty wallpaper mostly left or right |

Double-click empty wallpaper to hide or show the groups. The tray icon has the same commands, plus collect, privacy mode, startup, and uninstall.

## Install

Build a release binary, then run it once. Pagar copies itself to `%LOCALAPPDATA%\Pagar\pagar.exe`, turns on startup, and relaunches from there.

```bat
cargo build --release
target\release\pagar.exe
```

`--portable` runs the current binary without installing. `--uninstall` turns off startup, restores the original wallpaper, and removes the shortcut and config.

Layout is stored in `%APPDATA%\Pagar\layout.json`.

## Build

Windows, Rust 2021, and a GNU toolchain (`windres` for the icon). The release profile links with LTO and strips the executable.
