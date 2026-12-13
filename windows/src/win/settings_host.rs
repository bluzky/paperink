//! Runs the settings window (`paperink --settings`) and connects it to the tray app.

use crate::ui::{self, Host};
use crate::win::sys::{self, wide};
use std::path::Path;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowW, IsIconic, PostMessageW, SetForegroundWindow, ShowWindow, SW_RESTORE,
};

struct WinHost;

impl Host for WinHost {
    fn settings_saved(&self) {
        let class = wide(sys::TRAY_CLASS);
        unsafe {
            let tray = FindWindowW(class.as_ptr(), null());
            if !tray.is_null() {
                PostMessageW(tray, sys::WM_SETTINGS_CHANGED, 0, 0);
            }
        }
    }

    fn tray_running(&self) -> bool {
        let class = wide(sys::TRAY_CLASS);
        !unsafe { FindWindowW(class.as_ptr(), null()) }.is_null()
    }

    fn start_tray(&self) {
        if let Ok(exe) = std::env::current_exe() {
            let _ = std::process::Command::new(exe).spawn();
        }
    }

    fn launch_at_login(&self) -> Option<bool> {
        Some(sys::launches_at_login())
    }

    fn set_launch_at_login(&self, on: bool) {
        sys::set_launch_at_login(on);
    }

    fn open(&self, path: &Path) {
        sys::open(null_mut(), &path.display().to_string(), Some("notepad.exe"));
    }

    fn local_day_and_minute(&self) -> (i64, u32) {
        sys::local_day_and_minute()
    }
}

pub fn run() {
    // One settings window: a second request brings the open one to the front.
    let name = wide("Local\\Paperink.Settings");
    let _mutex = unsafe { CreateMutexW(null(), 0, name.as_ptr()) };
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        let title = wide(ui::TITLE);
        unsafe {
            let w = FindWindowW(null(), title.as_ptr());
            if !w.is_null() {
                if IsIconic(w) != 0 {
                    ShowWindow(w, SW_RESTORE);
                }
                SetForegroundWindow(w);
            }
        }
        return;
    }
    let _ = ui::run(sys::settings_path(), Box::new(WinHost));
}
