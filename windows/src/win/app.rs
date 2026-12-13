//! The tray app: a hidden window that owns the notification icon, hot key and timers, and keeps
//! the screen effect in step with `settings.json`.

use crate::color;
use crate::hotkey::HotKey;
use crate::model::{Preset, Settings};
use crate::schedule;
use crate::store;
use crate::win::mag::Mag;
use crate::win::overlay::Overlays;
use crate::win::sys::{self, wide};
use crate::win::tray::Tray;
use std::cell::RefCell;
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::SystemTime;
use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey, MOD_NOREPEAT};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const CLASS: &str = sys::TRAY_CLASS;
const WM_TRAY: u32 = WM_APP + 1;
/// Posted by a second launch: open Settings, as reopening the macOS app does.
const WM_REOPEN: u32 = WM_APP + 2;

const TIMER_SCHEDULE: usize = 1; // 15 s, as on macOS
const TIMER_WATCH: usize = 2; // 1 s: settings file changes, overlay z-order
const TIMER_DISPLAY: usize = 3; // 500 ms debounce after display changes and wake

const HOTKEY_ID: i32 = 1;

const COLOR_FILTER_KEY: &str = r"Software\Microsoft\ColorFiltering";

// Menu command ids.
const CMD_TOGGLE: usize = 1;
const CMD_SCHEDULE: usize = 2;
const CMD_SAVE_PRESET: usize = 3;
const CMD_SETTINGS: usize = 4;
const CMD_STARTUP: usize = 5;
const CMD_QUIT: usize = 6;
const CMD_COLOR_FILTERS: usize = 7;
const CMD_EDIT_FILE: usize = 8;
const CMD_PRESET_BASE: usize = 100;

static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

struct App {
    hwnd: HWND,
    path: PathBuf,
    settings: Settings,
    /// Modification time of settings.json as last read or written by us.
    stamp: Option<SystemTime>,
    load_error: Option<String>,
    problems: Vec<String>,
    hotkey: Option<HotKey>,
    hotkey_conflict: bool,
    mag: Mag,
    mag_failed: bool,
    overlays: Overlays,
    tray: Tray,
}

/// Runs `f` on the app state. Skipped if the state is already borrowed (a Win32 call inside `f`
/// pumped messages back into the window procedure); timers retry anything that matters.
fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.as_mut().map(f)))
}

pub fn run() {
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };

    let class = wide(CLASS);
    let mutex_name = wide("Local\\Paperink.SingleInstance");
    let _mutex = unsafe { CreateMutexW(null(), 0, mutex_name.as_ptr()) };
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        let other = unsafe { FindWindowW(class.as_ptr(), null()) };
        if !other.is_null() {
            unsafe { PostMessageW(other, WM_REOPEN, 0, 0) };
        }
        return;
    }

    let wc = WNDCLASSW {
        lpfnWndProc: Some(wndproc),
        hInstance: sys::hinstance(),
        lpszClassName: class.as_ptr(),
        ..unsafe { std::mem::zeroed() }
    };
    unsafe { RegisterClassW(&wc) };
    TASKBAR_CREATED.store(unsafe { RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) }, Ordering::Relaxed);

    // A plain hidden top-level window (not message-only), so it receives broadcasts such as
    // TaskbarCreated, WM_DISPLAYCHANGE and WM_POWERBROADCAST.
    let title = wide("Paperink");
    let hwnd = unsafe {
        CreateWindowExW(0, class.as_ptr(), title.as_ptr(), WS_OVERLAPPED, 0, 0, 0, 0,
                        null_mut(), null_mut(), sys::hinstance(), null())
    };
    if hwnd.is_null() {
        return;
    }

    let path = sys::settings_path();
    let (settings, load_error) = match store::load(&path) {
        Ok(s) => (s, None),
        Err(_) if !path.exists() => (Settings::default(), None),
        Err(e) => (Settings::default(), Some(e)),
    };
    let mut app = App {
        hwnd,
        path,
        settings,
        stamp: None,
        load_error,
        problems: Vec::new(),
        hotkey: None,
        hotkey_conflict: false,
        mag: Mag::default(),
        mag_failed: false,
        overlays: Overlays::default(),
        tray: Tray::new(hwnd, WM_TRAY),
    };
    app.problems = app.settings.sanitize();
    if app.load_error.is_none() {
        app.save(); // creates the file on first run, so there is something to edit
    } else {
        app.stamp = modified(&app.path); // keep the broken file for the user to fix
    }
    app.tray.add();
    app.register_hotkey();
    app.tick_schedule();
    app.apply(false);
    APP.with(|a| *a.borrow_mut() = Some(app));

    unsafe {
        SetTimer(hwnd, TIMER_SCHEDULE, 15_000, None);
        SetTimer(hwnd, TIMER_WATCH, 1_000, None);
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    // Dropping the app removes the effect, the grain windows and the tray icon.
    APP.with(|a| a.borrow_mut().take());
}

fn modified(path: &std::path::Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

impl App {
    fn save(&mut self) {
        if self.load_error.is_some() {
            return; // never overwrite a file the user is in the middle of fixing
        }
        let _ = store::save(&self.path, &self.settings);
        self.stamp = modified(&self.path);
    }

    /// Reloads settings.json if it changed on disk since we last read or wrote it, or always
    /// with `force` (the settings window just saved it).
    fn reload_if_changed(&mut self, force: bool) {
        let stamp = modified(&self.path);
        if stamp.is_none() || (stamp == self.stamp && !force) {
            return;
        }
        self.stamp = stamp;
        match store::load(&self.path) {
            Ok(mut s) => {
                self.problems = s.sanitize();
                self.settings = s;
                self.load_error = None;
                self.register_hotkey();
                self.tick_schedule();
                self.apply(false);
            }
            Err(e) => {
                self.load_error = Some(e);
                self.update_tray();
            }
        }
    }

    fn register_hotkey(&mut self) {
        let wanted = HotKey::parse(&self.settings.hot_key).ok().flatten();
        if wanted == self.hotkey && !self.hotkey_conflict {
            return;
        }
        unsafe { UnregisterHotKey(self.hwnd, HOTKEY_ID) };
        self.hotkey_conflict = false;
        if let Some(k) = &wanted {
            let ok = unsafe { RegisterHotKey(self.hwnd, HOTKEY_ID, k.modifiers | MOD_NOREPEAT, k.vk) } != 0;
            self.hotkey_conflict = !ok;
        }
        self.hotkey = wanted;
    }

    fn tick_schedule(&mut self) {
        let (day, minute) = sys::local_day_and_minute();
        if schedule::tick(&mut self.settings, day, minute) {
            self.save();
            self.apply(false);
        }
    }

    /// Brings the screen in line with the settings. `force` redraws grain and reapplies the
    /// colour matrix (after display changes or wake).
    fn apply(&mut self, force: bool) {
        let s = &self.settings;
        if s.enabled {
            if force {
                self.mag.invalidate();
            }
            let m = color::matrix(s.saturation, s.black_level, s.paper());
            self.mag_failed = !self.mag.set(m);
            self.overlays.update(s.grain, s.grain_density, force);
        } else {
            self.mag.clear();
            self.mag_failed = false;
            self.overlays.clear();
        }
        self.update_tray();
    }

    fn update_tray(&mut self) {
        let s = &self.settings;
        let look = match s.current_preset() {
            Some(p) => p.name,
            None => match &s.base_preset_name {
                Some(b) => format!("modified from {b}"),
                None => "custom".into(),
            },
        };
        let tip = if s.enabled { format!("Paperink: on ({look})") } else { "Paperink: off".into() };
        self.tray.set(s.enabled, tip);
    }

    fn set_enabled(&mut self, on: bool) {
        self.settings.enabled = on;
        self.save();
        self.apply(false);
    }

    fn color_filters_on() -> bool {
        sys::reg_dword(COLOR_FILTER_KEY, "Active").unwrap_or(0) != 0
    }

    fn build_menu(&self) -> HMENU {
        let s = &self.settings;
        let menu = unsafe { CreatePopupMenu() };
        let item = |flags: u32, id: usize, text: &str| {
            let t = wide(text);
            unsafe { AppendMenuW(menu, MF_STRING | flags, id, t.as_ptr()) };
        };
        let separator = || unsafe { AppendMenuW(menu, MF_SEPARATOR, 0, null()) };
        let checked = |on: bool| if on { MF_CHECKED } else { MF_UNCHECKED };

        let shortcut = self.hotkey.as_ref().map(|k| format!("\t{}", k.display())).unwrap_or_default();
        item(checked(s.enabled), CMD_TOGGLE, &format!("E-ink filter{shortcut}"));
        separator();

        item(MF_GRAYED, 0, "Presets");
        let current = s.current_preset().map(|p| p.name);
        for (i, p) in s.all_presets().iter().enumerate() {
            if i == Preset::built_in().len() {
                separator(); // custom presets below
            }
            item(checked(current.as_deref() == Some(p.name.as_str())), CMD_PRESET_BASE + i, &p.name);
        }
        if current.is_none() {
            let from = s.base_preset_name.as_deref().map(|b| format!(" (modified from {b})")).unwrap_or_default();
            item(MF_GRAYED, 0, &format!("Custom look{from}"));
            item(0, CMD_SAVE_PRESET, "Save current look as preset");
        }
        separator();

        item(checked(s.schedule_enabled), CMD_SCHEDULE, "Follow schedule");
        for r in &s.schedule_rules {
            item(MF_GRAYED, 0, &format!("    {}  →  {}", r.time.trim(), r.action.trim()));
        }
        separator();

        let mut warned = false;
        let mut warn = |id: usize, text: &str| {
            item(if id == 0 { MF_GRAYED } else { 0 }, id, &format!("⚠ {text}"));
            warned = true;
        };
        if let Some(e) = &self.load_error {
            warn(CMD_EDIT_FILE, &format!("{e} (using last good settings)"));
        }
        for p in &self.problems {
            warn(0, p);
        }
        if self.hotkey_conflict {
            let k = self.hotkey.as_ref().map(HotKey::display).unwrap_or_default();
            warn(0, &format!("Shortcut {k} is used by another app"));
        }
        if s.enabled && Self::color_filters_on() {
            warn(CMD_COLOR_FILTERS, "Windows colour filters are on and may fight Paperink…");
        } else if self.mag_failed {
            warn(0, "Windows refused the colour effect (is Magnifier running?)");
        }
        if warned {
            separator();
        }

        item(0, CMD_SETTINGS, "Settings…");
        item(checked(sys::launches_at_login()), CMD_STARTUP, "Start with Windows");
        item(0, CMD_QUIT, "Quit Paperink");
        menu
    }

    fn command(&mut self, id: usize) {
        match id {
            CMD_TOGGLE => self.set_enabled(!self.settings.enabled),
            CMD_SCHEDULE => {
                self.settings.schedule_enabled = !self.settings.schedule_enabled;
                self.save();
                self.tick_schedule();
            }
            CMD_SAVE_PRESET => {
                self.settings.save_current_as_preset();
                self.save();
                self.update_tray();
            }
            CMD_STARTUP => sys::set_launch_at_login(!sys::launches_at_login()),
            CMD_QUIT => unsafe {
                DestroyWindow(self.hwnd);
            },
            id if id >= CMD_PRESET_BASE => {
                if let Some(p) = self.settings.all_presets().get(id - CMD_PRESET_BASE).cloned() {
                    self.settings.apply(&p);
                    self.settings.enabled = true;
                    self.save();
                    self.apply(false);
                }
            }
            _ => {}
        }
    }
}

/// Commands that open other programs run outside the app borrow: the shell may pump messages.
fn open_external(hwnd: HWND, id: usize) -> bool {
    match id {
        CMD_SETTINGS => {
            open_settings_window();
            true
        }
        CMD_EDIT_FILE => {
            let path = sys::settings_path();
            sys::open(hwnd, &path.display().to_string(), Some("notepad.exe"));
            true
        }
        CMD_COLOR_FILTERS => {
            sys::open(hwnd, "ms-settings:easeofaccess-colorfilter", None);
            true
        }
        _ => false,
    }
}

/// Starts `paperink --settings`; if a settings window is already open, that process brings it
/// to the front instead.
fn open_settings_window() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::process::Command::new(exe).arg("--settings").spawn();
    }
}

fn show_menu(hwnd: HWND) {
    let Some(menu) = with_app(|app| app.build_menu()) else { return };
    let mut pt = POINT { x: 0, y: 0 };
    let id = unsafe {
        GetCursorPos(&mut pt);
        // Without this the menu doesn't close when the user clicks elsewhere.
        SetForegroundWindow(hwnd);
        let id = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY, pt.x, pt.y, 0, hwnd, null());
        PostMessageW(hwnd, WM_NULL, 0, 0);
        DestroyMenu(menu);
        id as usize
    };
    if id != 0 && !open_external(hwnd, id) {
        with_app(|app| app.command(id));
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_TRAY => {
            let event = lparam as u32;
            if event == WM_LBUTTONUP || event == WM_RBUTTONUP {
                show_menu(hwnd);
            }
            0
        }
        WM_HOTKEY => {
            with_app(|app| app.set_enabled(!app.settings.enabled));
            0
        }
        WM_TIMER => {
            match wparam {
                TIMER_SCHEDULE => {
                    with_app(App::tick_schedule);
                }
                TIMER_WATCH => {
                    with_app(|app| {
                        app.reload_if_changed(false);
                        app.overlays.raise();
                    });
                }
                TIMER_DISPLAY => {
                    KillTimer(hwnd, TIMER_DISPLAY);
                    with_app(|app| {
                        app.tick_schedule();
                        app.apply(true);
                    });
                }
                _ => {}
            }
            0
        }
        WM_DISPLAYCHANGE => {
            SetTimer(hwnd, TIMER_DISPLAY, 500, None);
            0
        }
        WM_POWERBROADCAST => {
            if wparam as u32 == PBT_APMRESUMEAUTOMATIC || wparam as u32 == PBT_APMRESUMESUSPEND {
                SetTimer(hwnd, TIMER_DISPLAY, 500, None);
            }
            1
        }
        WM_REOPEN => {
            open_settings_window();
            0
        }
        sys::WM_SETTINGS_CHANGED => {
            with_app(|app| app.reload_if_changed(true));
            0
        }
        WM_ENDSESSION => {
            if wparam != 0 {
                APP.with(|a| a.try_borrow_mut().map(|mut a| a.take()).ok());
            }
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ if msg != 0 && msg == TASKBAR_CREATED.load(Ordering::Relaxed) => {
            with_app(|app| app.tray.add());
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
