//! Paperink for Windows: a tray app that makes the whole screen look like colour e-ink, with no
//! screen capture. The colour work is one Magnification API colour matrix (`color.rs`); grain is
//! a click-through layered window per monitor. `paperink --settings` opens the settings window
//! (`ui.rs`) as a separate process.

#![cfg_attr(windows, windows_subsystem = "windows")]
#![cfg_attr(not(windows), allow(dead_code))]

mod color;
mod hotkey;
mod icon;
mod model;
mod schedule;
mod store;
mod ui;

#[cfg(windows)]
mod win;

fn wants_settings() -> bool {
    std::env::args().skip(1).any(|a| a == "--settings")
}

#[cfg(windows)]
fn main() {
    if wants_settings() {
        win::settings_host::run();
    } else {
        win::app::run();
    }
}

/// Elsewhere only the settings window runs, against a scratch file, for working on the UI.
#[cfg(not(windows))]
fn main() {
    if !wants_settings() {
        eprintln!("The Paperink tray app only runs on Windows. Use `--settings` to preview the settings window.");
        std::process::exit(1);
    }
    struct DevHost;
    impl ui::Host for DevHost {
        fn open(&self, path: &std::path::Path) {
            let _ = std::process::Command::new("open").arg(path).spawn();
        }
        fn local_day_and_minute(&self) -> (i64, u32) {
            let secs = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);
            (secs.div_euclid(86_400), (secs.rem_euclid(86_400) / 60) as u32) // UTC is fine here
        }
    }
    let path = std::env::temp_dir().join("paperink-dev").join("settings.json");
    eprintln!("Previewing settings against {}", path.display());
    if let Err(e) = ui::run(path, Box::new(DevHost)) {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
