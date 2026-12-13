//! The notification-area icon: the app icon, grey while the filter is off (see `icon.rs`).

use crate::win::sys::copy_wide;
use std::ffi::c_void;
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Graphics::Gdi::{
    CreateBitmap, CreateDIBSection, DeleteObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    DIB_RGB_COLORS,
};
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateIconIndirect, DestroyIcon, GetSystemMetrics, HICON, ICONINFO, SM_CXSMICON,
};

pub struct Tray {
    hwnd: HWND,
    callback: u32,
    on: HICON,
    off: HICON,
    state: (bool, String),
}

impl Tray {
    pub fn new(hwnd: HWND, callback: u32) -> Tray {
        Tray { hwnd, callback, on: make_icon(true), off: make_icon(false), state: (false, String::new()) }
    }

    fn data(&self) -> NOTIFYICONDATAW {
        let mut d: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
        d.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        d.hWnd = self.hwnd;
        d.uID = 1;
        d.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
        d.uCallbackMessage = self.callback;
        d.hIcon = if self.state.0 { self.on } else { self.off };
        copy_wide(&mut d.szTip, &self.state.1);
        d
    }

    /// Adds the icon; also used when Explorer restarts and the notification area is rebuilt.
    pub fn add(&self) {
        unsafe { Shell_NotifyIconW(NIM_ADD, &self.data()) };
    }

    pub fn set(&mut self, on: bool, tip: String) {
        if self.state != (on, tip.clone()) {
            self.state = (on, tip);
            unsafe { Shell_NotifyIconW(NIM_MODIFY, &self.data()) };
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        unsafe {
            Shell_NotifyIconW(NIM_DELETE, &self.data());
            DestroyIcon(self.on);
            DestroyIcon(self.off);
        }
    }
}

fn make_icon(on: bool) -> HICON {
    let want = unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16) as u32;
    let Some((mut rgba, w, h)) = crate::icon::rgba(want) else { return null_mut() };
    if !on {
        crate::icon::dim(&mut rgba);
    }
    // GDI wants premultiplied BGRA.
    let px: Vec<u32> = rgba
        .chunks_exact(4)
        .map(|p| {
            let a = p[3] as u32;
            let pm = |c: u8| ((c as u32 * a + 127) / 255) as u8;
            u32::from_le_bytes([pm(p[2]), pm(p[1]), pm(p[0]), p[3]])
        })
        .collect();
    let (s, sh) = (w as i32, h as i32);
    let n = w as usize;

    unsafe {
        let mut bmi: BITMAPINFO = std::mem::zeroed();
        bmi.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: s,
            biHeight: -sh,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..std::mem::zeroed()
        };
        let mut bits: *mut c_void = null_mut();
        let color = CreateDIBSection(null_mut(), &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if color.is_null() || bits.is_null() {
            return null_mut();
        }
        std::ptr::copy_nonoverlapping(px.as_ptr(), bits as *mut u32, px.len());
        // All-zero mask: the colour bitmap's alpha decides what shows.
        let mask_bits = vec![0u8; n.div_ceil(16) * 2 * h as usize];
        let mask = CreateBitmap(s, sh, 1, 1, mask_bits.as_ptr() as *const c_void);
        let info = ICONINFO { fIcon: 1, xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: color };
        let icon = CreateIconIndirect(&info);
        DeleteObject(mask);
        DeleteObject(color);
        icon
    }
}
