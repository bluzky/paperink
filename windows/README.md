# Paperink for Windows

A Rust port of Paperink: a notification-area (tray) app that makes the whole screen look like colour
e-ink. Like the macOS app, it never captures the screen and needs no admin rights.

Windows 10 (2004 or later) or Windows 11, 64-bit.

## Build

On Windows, with [Rust](https://rustup.rs) installed:

    cargo build --release          # → target\release\paperink.exe (one ~4 MB file, no installer)
    cargo test                     # shared logic; also runs on macOS and Linux

To cross-build from a Mac with Zig installed: `cargo install cargo-zigbuild`,
`rustup target add x86_64-pc-windows-gnu`, then
`cargo zigbuild --release --target x86_64-pc-windows-gnu`. Use `aarch64-pc-windows-msvc` for
Windows on Arm. The Magnification API doesn't work under WOW64, so don't ship a 32-bit build.

### App icon

The icon is the same as the Mac app's: `../Assets/AppIcon.png` on a warm paper tile, with its
corners rounded here because Windows doesn't shape icons. `assets/icon-*.png` are renderings at the
sizes Windows uses; after changing the source, regenerate them on a Mac:

    swift ../scripts/app-icon.swift --rounded ../Assets/AppIcon.png /tmp/paperink-icon.png
    for n in 16 20 24 32 40 48 64 256; do sips -z $n $n /tmp/paperink-icon.png --out assets/icon-$n.png; done

`build.rs` embeds them as the exe's icon (it writes the `.res` file itself, so no resource compiler is
needed). The tray shows the icon in colour while the filter is on and in grey while it is off.

## How it works

| Effect | macOS app | Windows port |
|---|---|---|
| Saturation | Accessibility grayscale filter at partial intensity | One colour matrix through `MagSetFullscreenColorEffect` (`src/color.rs`, `src/win/mag.rs`) |
| Paper colour, black level | Display gamma tables | Same matrix (affine: per-channel scale + offset) |
| Grain | Click-through overlay window per screen | Layered, click-through, topmost window per monitor, excluded from capture (`src/win/overlay.rs`) |
| Toggle shortcut | Carbon hot key, default ⌃⌥⌘E | `RegisterHotKey`, default Ctrl+Alt+Shift+E |
| Schedule | 15 s timer + wake | Same rules (`src/schedule.rs`) |

Windows removes the colour effect when the process exits, even after a crash, so nothing needs
restoring at the next launch.

## Settings

**Settings…** in the tray menu opens the settings window. It's built with egui and has General
(filter, shortcut, startup, schedule), Appearance (presets, sliders, paper colour) and About tabs.
Changes show on screen as you make them. Launching Paperink again while it runs also opens
Settings.

The window runs as its own process (`paperink.exe --settings`), because eframe owns its event loop
and can't be restarted in the same process. It saves `%APPDATA%\Paperink\settings.json` and
tells the tray app to reload straight away; the tray app's own changes reach the window by file
watching. You can also edit the file by hand: changes apply within a second, and if the file has an
error, the menu and the window both show it.

To work on the window from a Mac: `cargo run -- --settings` opens it against a scratch file.

    {
      "enabled": true,
      "saturation": 0.41,        // 0…1
      "blackLevel": 0.04,        // 0…0.3
      "paperR": 0.961, "paperG": 0.945, "paperB": 0.906,
      "grain": 0.03,             // 0…0.25
      "grainDensity": 1.2,       // 0.5…2
      "hotKey": "Ctrl+Alt+Shift+E",   // "" for none; F-keys may be used alone
      "scheduleEnabled": true,
      "scheduleRules": [
        { "time": "08:00", "action": "Office" },
        { "time": "20:00", "action": "Evening" },
        { "time": "23:30", "action": "off" }
      ],
      "customPresets": [
        { "name": "Reading", "saturation": 0.2, "blackLevel": 0.06,
          "paperR": 0.94, "paperG": 0.92, "paperB": 0.86, "grain": 0.04, "grainDensity": 1.45 }
      ]
    }

(The real file is plain JSON, without comments.) A preset can't be called "off" because schedule rules
use that word.

## Known limits

- Windows Magnifier and **Settings › Accessibility › Color filters** use the same machinery. If
  either is on, they and Paperink fight over the screen, and the menu shows a warning.
- The secure desktop (UAC prompts, the lock screen) isn't affected.
- The Start menu, the taskbar and some full-screen apps can draw above the grain. Paperink moves
  it back on top every second.
- HDR displays haven't been tested; the paper tint may look different there.
