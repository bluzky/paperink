//! Small Win32 helpers: wide strings, registry, local time, opening files.

use std::ffi::c_void;
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{ERROR_SUCCESS, HINSTANCE, HWND, SYSTEMTIME};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Registry::{
    RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_DWORD,
    RRF_RT_REG_SZ,
};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

use crate::schedule::days_from_civil;

/// Window class of the tray app's hidden window, which the settings window posts to.
pub const TRAY_CLASS: &str = "PaperinkTray";
/// Posted to the tray window: settings.json was just saved, reload it now.
pub const WM_SETTINGS_CHANGED: u32 = windows_sys::Win32::UI::WindowsAndMessaging::WM_APP + 3;

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

pub fn settings_path() -> PathBuf {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    base.join("Paperink").join("settings.json")
}

pub fn launches_at_login() -> bool {
    reg_has_string(RUN_KEY, "Paperink")
}

pub fn set_launch_at_login(on: bool) {
    if on {
        if let Ok(exe) = std::env::current_exe() {
            reg_set_string(RUN_KEY, "Paperink", &format!("\"{}\"", exe.display()));
        }
    } else {
        reg_delete(RUN_KEY, "Paperink");
    }
}

/// NUL-terminated UTF-16.
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Copies `s` into a fixed buffer such as `szTip`, truncating and NUL-terminating.
pub fn copy_wide(dst: &mut [u16], s: &str) {
    let src: Vec<u16> = s.encode_utf16().take(dst.len() - 1).collect();
    dst[..src.len()].copy_from_slice(&src);
    dst[src.len()] = 0;
}

pub fn hinstance() -> HINSTANCE {
    unsafe { GetModuleHandleW(null()) }
}

/// (local day number, minute of the local day) for the scheduler.
pub fn local_day_and_minute() -> (i64, u32) {
    let mut t: SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut t) };
    let day = days_from_civil(t.wYear as i64, t.wMonth as u32, t.wDay as u32);
    (day, t.wHour as u32 * 60 + t.wMinute as u32)
}

pub fn reg_dword(subkey: &str, value: &str) -> Option<u32> {
    let (k, v) = (wide(subkey), wide(value));
    let mut data: u32 = 0;
    let mut size = std::mem::size_of::<u32>() as u32;
    let r = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, k.as_ptr(), v.as_ptr(), RRF_RT_REG_DWORD, null_mut(),
                     &mut data as *mut u32 as *mut c_void, &mut size)
    };
    (r == ERROR_SUCCESS).then_some(data)
}

pub fn reg_has_string(subkey: &str, value: &str) -> bool {
    let (k, v) = (wide(subkey), wide(value));
    let mut size = 0u32;
    let r = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, k.as_ptr(), v.as_ptr(), RRF_RT_REG_SZ, null_mut(), null_mut(), &mut size)
    };
    r == ERROR_SUCCESS
}

pub fn reg_set_string(subkey: &str, value: &str, data: &str) -> bool {
    let (k, v, d) = (wide(subkey), wide(value), wide(data));
    let r = unsafe {
        RegSetKeyValueW(HKEY_CURRENT_USER, k.as_ptr(), v.as_ptr(), REG_SZ,
                        d.as_ptr() as *const c_void, (d.len() * 2) as u32)
    };
    r == ERROR_SUCCESS
}

pub fn reg_delete(subkey: &str, value: &str) {
    let (k, v) = (wide(subkey), wide(value));
    unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, k.as_ptr(), v.as_ptr()) };
}

/// Opens a file or URI with its default handler; `fallback` (e.g. notepad.exe) gets the file as
/// its argument if that fails.
pub fn open(hwnd: HWND, target: &str, fallback: Option<&str>) {
    let (op, t) = (wide("open"), wide(target));
    let r = unsafe { ShellExecuteW(hwnd, op.as_ptr(), t.as_ptr(), null(), null(), SW_SHOWNORMAL) };
    if (r as isize) <= 32 {
        if let Some(app) = fallback {
            let (a, arg) = (wide(app), wide(&format!("\"{target}\"")));
            unsafe { ShellExecuteW(hwnd, op.as_ptr(), a.as_ptr(), arg.as_ptr(), null(), SW_SHOWNORMAL) };
        }
    }
}
