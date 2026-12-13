# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## What this is

Paperink is a macOS 14+ menu bar app (SwiftPM, no Xcode project, no dependencies) that makes the whole screen
look like colour e-ink. It needs no Screen Recording or other permission: everything goes through display
pipeline features, never screen capture. Keep it that way.

## Commands

    ./build-app.sh                 # release build → build/Paperink.app (Info.plist written inline, AppIcon.icns
                                   # = Assets/AppIcon.png on a warm tile via scripts/app-icon.swift, ad hoc signed)
    open build/Paperink.app
    swift build                    # debug build only
    swift test                     # all tests (Swift Testing, not XCTest)
    swift test --filter SettingsTests                         # one suite
    swift test --filter SettingsTests/renameUpdatesBaseAndSchedule   # one test

Suites: `SettingsTests`, `PresetTests`, `ScheduleTests`, `HotKeyTests`. Both targets use Swift 6 tools in
Swift 5 language mode (`Package.swift`). Bundle id `local.paperink`; `LSUIElement` (no Dock icon), so
reopening the app opens Settings.

## Architecture

`Settings.shared` (`Settings.swift`) is the single source of truth: an `ObservableObject` whose `@Published`
properties persist to UserDefaults in `didSet`. Everything else reacts to it through Combine:

- `FilterManager` rebuilds on `$enabled`, screen-parameter changes and wake, and re-applies on any
  `objectWillChange` (debounced 16 ms). It drives three independent effect layers:
  - **Saturation → `SystemColorFilter`**: the macOS Accessibility grayscale filter at intensity
    `1 − saturation`, via undocumented `MADisplayFilterPref*` functions looked up with `dlsym` (feature
    silently disables if any is missing). The user's original filter is saved to UserDefaults
    (`savedSystemColorFilter`) before the first change and restored on turn-off, quit, or at next launch
    after a crash — `main.swift` touches `SystemColorFilter.shared` first thing for that reason.
  - **Paper colour + black level → `PaperGamma`**: per-channel display gamma tables
    (`CGSetDisplayTransferByFormula`), mapping 0 → tinted black level and 1 → paper colour. macOS resets
    these when the process exits.
  - **Grain → `PaperOverlay`** (`Overlay.swift`): one borderless, click-through, `.screenSaver`-level window
    per screen, excluded from screen sharing, drawing only static grain.
- `Scheduler` (`Schedule.swift`): daily rules (`minuteOfDay` → preset name or off). On a 15 s timer, wake,
  and rule changes it applies the rule currently in effect (yesterday's last rule before today's first), but
  only once per rule-firing, tracked by `scheduleLastApplied` — so a manual change sticks until the next rule.
- `HotKeyCenter` (`HotKey.swift`): Carbon global hot key; `HotKeyCombo` stores Carbon key code + modifiers
  (`keyCode < 0` = none). Default ⌃⌥⌘E.
- UI: `main.swift` holds the `AppDelegate` with the status item menu (rebuilt in `menuNeedsUpdate`) and the
  SwiftUI Settings window (`SettingsView` with General / Appearance (`PresetViews`) / About tabs).

### Presets

`Preset.builtIn` is ordered; custom presets are appended after it (`allPresets`), and the menu uses
`Preset.builtIn.count` to place a separator. Presets are matched by **value**, not name
(`currentPreset` uses `sameValues`, tolerance 0.003); `basePresetName` remembers the last applied preset so
the UI can show "Modified from X". Custom preset names can't collide with built-ins or each other
(`nameProblem`); renaming a preset also rewrites `basePresetName` and any schedule rules that reference it.

## Windows port (`windows/`)

A separate Rust crate (`windows/README.md`), not part of the Swift package. Portable logic, unit-tested
with `cargo test` on any OS, lives in `model.rs`, `schedule.rs`, `hotkey.rs`, `color.rs`, `icon.rs` and `store.rs`. The
Win32 layer (`src/win/`) only compiles on Windows; check it from a Mac with
`cargo clippy --target x86_64-pc-windows-msvc`. Saturation, paper colour and black level are all one
`MagSetFullscreenColorEffect` matrix. Settings are a JSON file. The settings window (`ui.rs`, egui) runs as a
separate process (`paperink --settings`) and pings the tray app to reload after each save. Preview it on a Mac
with `cargo run -- --settings`. The icon is `Assets/AppIcon.png` on the same warm tile as the Mac app
(`scripts/app-icon.swift --rounded`), rendered into `windows/assets/icon-*.png`; `build.rs` writes the exe's `.res` icon itself. Keep preset values and schedule behaviour in step with the Swift app.

## Testing conventions

Don't touch real defaults: use `TempDefaults().makeSettings()` (throwaway UserDefaults suite) from
`Tests/PaperinkTests/TestSupport.swift`. `Scheduler` takes injectable `settings`, `defaults`, `now` and
`observe: false` so tests call `tick()` directly; `today(h, m)` and `preset(name)` are helpers there too.
`SystemColorFilter`, `PaperGamma` and the overlay change the live display and are not unit-tested.
