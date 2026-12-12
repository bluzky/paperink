# Paperink

Menu bar app that makes the whole Mac screen look like a colour e-ink panel (Kaleido / Gallery style).
MVP of the design in `notes/capture/macOS color e-ink filter app.md`.

## Build and run

    ./build-app.sh
    open build/Paperink.app

Run the tests with `swift test` (Swift Testing; covers presets, settings persistence and custom preset
management, the schedule, and hot key recording).

Toggle with the menu bar icon (book) or **⌃⌥⌘E** from anywhere.

Settings has three tabs:

- **General:** launch at login, the global shortcut (record a new one, reset, or clear), and a daily schedule
  that applies a preset or turns the filter off at set times.
- **Appearance:** presets (gallery with previews; create, duplicate, rename, update, delete your own) and the
  saturation, paper colour, black level and grain controls.
- **About:** version and links to the source and issue tracker.

## How it works

- **Saturation:** turns on the macOS Accessibility grayscale colour filter at a partial intensity
  (100% − saturation), through the undocumented MediaAccessibility `MADisplayFilterPref*` functions.
  Your original colour filter settings are saved and restored on turn-off, quit, or next launch after a crash.
- **Paper white and black level:** remaps each colour channel through the display's gamma tables, so
  white becomes the paper colour and black becomes a slightly tinted black level. macOS puts the normal
  tables back when the app quits, even after a crash.
- **Grain:** a click-through overlay above every window adds a static grain texture.

No Screen Recording or other permission, no lag. Presets: Default, Office, Color e-ink, Gallery, Mono e-ink, Evening, plus your own saved presets.

## Notes

- While on, System Settings › Accessibility › Display › Color Filters shows as on (same setting).
- Not in this MVP yet: turning off temporal dithering.
- Launch at login registers the app at its current path; move it to /Applications first.
