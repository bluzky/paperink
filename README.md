# Paperink

Menu bar app that makes the whole Mac screen look like a colour e-ink panel (Kaleido / Gallery style).
MVP of the design in `notes/capture/macOS color e-ink filter app.md`.

## Build and run

    ./build-app.sh
    open build/Paperink.app

Toggle with the menu bar icon (book) or **⌃⌥⌘E** from anywhere.

## Modes

- **Full (shader):** ScreenCaptureKit stream per display → Metal shader → click-through overlay above everything.
  Shader: 2×2 coarse chroma layer, linear-light desaturation, S-curve, black level → paper white,
  quantise to N levels with 4×4 Bayer dither, static paper grain. Needs Screen Recording permission.
- **Lite (overlay only):** paper-colour tint + static grain overlay. Lifts blacks and warms the screen; can't desaturate.
  No permission and no lag.

Presets: Kaleido 3, Gallery 3, Soft paper. Every value is adjustable live in Settings.

## Notes

- Ad-hoc signed: macOS may ask for Screen Recording again after each rebuild.
- DRM video shows black in Full mode; use Lite mode for it.
- Not in this MVP yet: ICC-profile desaturation for Lite mode, ghosting / page flash, turning off temporal dithering, launch at login.
