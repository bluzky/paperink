//! Static paper grain: one borderless, click-through, topmost layered window per monitor,
//! excluded from screen capture, holding a pre-rendered bitmap of black noise with alpha.

use crate::color::noise_tile;
use crate::win::sys::{hinstance, wide};
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::sync::{LazyLock, Once};
use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM, POINT, RECT, SIZE};
use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, EnumDisplayMonitors, GetDC,
    GetMonitorInfoW, ReleaseDC, SelectObject, AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS, HDC, HMONITOR, MONITORINFO,
};
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassW, SetWindowDisplayAffinity,
    SetWindowPos, ShowWindow, UpdateLayeredWindow, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOOWNERZORDER, SWP_NOSIZE, SW_SHOWNOACTIVATE, ULW_ALPHA, WDA_EXCLUDEFROMCAPTURE, WNDCLASSW,
    WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

const CLASS: &str = "PaperinkGrain";
static NOISE: LazyLock<Vec<u8>> = LazyLock::new(noise_tile);

#[derive(Default)]
pub struct Overlays {
    windows: Vec<HWND>,
    /// (grain, density) the windows were drawn with, rounded to avoid needless redraws.
    drawn: Option<(i64, i64)>,
}

struct Monitor {
    rect: RECT,
    scale: f64,
}

impl Overlays {
    /// Shows grain at `grain` (0…0.25) and `density` (grains per DIP) on every monitor. Redraws
    /// only when the values changed or `force` is set (monitors changed).
    pub fn update(&mut self, grain: f64, density: f64, force: bool) {
        let alpha = (grain * 3.0).min(1.0);
        if alpha < 0.002 {
            self.clear();
            return;
        }
        let key = ((grain * 1000.0).round() as i64, (density * 1000.0).round() as i64);
        if !force && self.drawn == Some(key) && !self.windows.is_empty() {
            return;
        }
        self.clear();
        register_class();
        for m in monitors() {
            if let Some(hwnd) = create_window(&m, alpha, density) {
                self.windows.push(hwnd);
            }
        }
        self.drawn = Some(key);
    }

    /// Puts the windows back on top of topmost windows that opened since.
    pub fn raise(&self) {
        for &hwnd in &self.windows {
            unsafe {
                SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0,
                             SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER);
            }
        }
    }

    pub fn clear(&mut self) {
        for hwnd in self.windows.drain(..) {
            unsafe { DestroyWindow(hwnd) };
        }
        self.drawn = None;
    }
}

impl Drop for Overlays {
    fn drop(&mut self) {
        self.clear();
    }
}

fn register_class() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let name = wide(CLASS);
        let wc = WNDCLASSW {
            lpfnWndProc: Some(DefWindowProcW),
            hInstance: hinstance(),
            lpszClassName: name.as_ptr(),
            ..unsafe { std::mem::zeroed() }
        };
        unsafe { RegisterClassW(&wc) };
        std::mem::forget(name); // the class keeps pointing at it
    });
}

fn monitors() -> Vec<Monitor> {
    unsafe extern "system" fn collect(h: HMONITOR, _: HDC, _: *mut RECT, out: LPARAM) -> BOOL {
        (*(out as *mut Vec<HMONITOR>)).push(h);
        1
    }
    let mut handles: Vec<HMONITOR> = Vec::new();
    unsafe { EnumDisplayMonitors(null_mut(), null(), Some(collect), &mut handles as *mut _ as LPARAM) };
    handles
        .into_iter()
        .filter_map(|h| {
            let mut info: MONITORINFO = unsafe { std::mem::zeroed() };
            info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            if unsafe { GetMonitorInfoW(h, &mut info) } == 0 {
                return None;
            }
            let (mut dx, mut dy) = (96u32, 96u32);
            unsafe { GetDpiForMonitor(h, MDT_EFFECTIVE_DPI, &mut dx, &mut dy) };
            Some(Monitor { rect: info.rcMonitor, scale: dx.max(96) as f64 / 96.0 })
        })
        .collect()
}

fn create_window(m: &Monitor, alpha: f64, density: f64) -> Option<HWND> {
    let r = m.rect;
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    if w <= 0 || h <= 0 {
        return None;
    }
    let class = wide(CLASS);
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class.as_ptr(), null(), WS_POPUP, r.left, r.top, w, h,
            null_mut(), null_mut(), hinstance(), null(),
        )
    };
    if hwnd.is_null() {
        return None;
    }
    // Keep grain out of screenshots and screen sharing (Windows 10 2004+; ignored before).
    unsafe { SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE) };
    draw(hwnd, r.left, r.top, w, h, alpha, m.scale / density.max(0.25));
    unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
    Some(hwnd)
}

/// Fills the window with tiled noise: each noise cell is `cell` pixels wide, black with
/// alpha = noise × `alpha` (premultiplied, so colour stays 0).
fn draw(hwnd: HWND, x: i32, y: i32, w: i32, h: i32, alpha: f64, cell: f64) {
    unsafe {
        let screen = GetDC(null_mut());
        let mem = CreateCompatibleDC(screen);
        let mut bmi: BITMAPINFO = std::mem::zeroed();
        bmi.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h, // top-down
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..std::mem::zeroed()
        };
        let mut bits: *mut c_void = null_mut();
        let bmp = CreateDIBSection(mem, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if !bmp.is_null() && !bits.is_null() {
            let px = std::slice::from_raw_parts_mut(bits as *mut u32, (w * h) as usize);
            let cell = cell.max(0.25);
            let cols: Vec<usize> = (0..w).map(|x| (x as f64 / cell) as usize & 255).collect();
            let levels: Vec<u32> = (0..=255u32).map(|n| ((n as f64 * alpha).round() as u32) << 24).collect();
            let noise = &*NOISE;
            for (row, line) in px.chunks_exact_mut(w as usize).enumerate() {
                let base = ((row as f64 / cell) as usize & 255) * 256;
                for (p, &c) in line.iter_mut().zip(&cols) {
                    *p = levels[noise[base + c] as usize];
                }
            }
            let old = SelectObject(mem, bmp);
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            let (dst, size, src) = (POINT { x, y }, SIZE { cx: w, cy: h }, POINT { x: 0, y: 0 });
            UpdateLayeredWindow(hwnd, screen, &dst, &size, mem, &src, 0, &blend, ULW_ALPHA);
            SelectObject(mem, old);
            DeleteObject(bmp);
        }
        DeleteDC(mem);
        ReleaseDC(null_mut(), screen);
    }
}
