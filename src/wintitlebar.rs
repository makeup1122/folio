//! Windows 系统标题栏配色：让标题栏跟随 Folio 当前主题，而不是系统默认的浅色。
//!
//! - Windows 11（build 22000 及以上）支持 DWMWA_CAPTION_COLOR / DWMWA_TEXT_COLOR /
//!   DWMWA_BORDER_COLOR，标题栏直接设成主题背景色。
//! - Windows 10 不支持自定义标题栏颜色，只开启深色标题栏（DWMWA_USE_IMMERSIVE_DARK_MODE）。
//! 切换主题时重新调用即可。

use std::ffi::c_void;

use windows::Win32::Foundation::{BOOL, HWND, LPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindow, GetWindowThreadProcessId, GW_OWNER,
};

use crate::theme::Palette;

const DWMWA_USE_IMMERSIVE_DARK_MODE_BEFORE_20H1: u32 = 19;
const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
const DWMWA_BORDER_COLOR: u32 = 34;
const DWMWA_CAPTION_COLOR: u32 = 35;
const DWMWA_TEXT_COLOR: u32 = 36;

#[link(name = "dwmapi")]
extern "system" {
    fn DwmSetWindowAttribute(
        hwnd: HWND,
        dwattribute: u32,
        pvattribute: *const c_void,
        cbattribute: u32,
    ) -> i32;
}

fn set_attr(hwnd: HWND, attr: u32, value: u32) -> bool {
    let hr = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            attr,
            &value as *const u32 as *const c_void,
            std::mem::size_of::<u32>() as u32,
        )
    };
    hr >= 0
}

/// COLORREF：0x00BBGGRR。
fn colorref(c: eframe::egui::Color32) -> u32 {
    u32::from(c.r()) | (u32::from(c.g()) << 8) | (u32::from(c.b()) << 16)
}

struct FindState {
    pid: u32,
    found: Vec<isize>,
}

unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let state = &mut *(lparam.0 as *mut FindState);
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid == state.pid {
        // 只要没有属主的顶层窗口（主窗口），跳过对话框、提示窗等。
        let owned = GetWindow(hwnd, GW_OWNER).map(|o| !o.0.is_null()).unwrap_or(false);
        if !owned {
            state.found.push(hwnd.0 as isize);
        }
    }
    BOOL(1)
}

/// 本进程的主窗口。
fn main_windows() -> Vec<HWND> {
    let mut state = FindState {
        pid: std::process::id(),
        found: Vec::new(),
    };
    unsafe {
        let _ = EnumWindows(Some(enum_proc), LPARAM(&mut state as *mut FindState as isize));
    }
    state.found.into_iter().map(|h| HWND(h as *mut c_void)).collect()
}

/// 按主题设置标题栏颜色。返回是否找到了窗口。
pub fn apply(palette: &Palette) -> bool {
    let windows = main_windows();
    for &hwnd in &windows {
        let dark = BOOL(palette.dark as i32);
        if !set_attr(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, dark.0 as u32) {
            set_attr(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE_BEFORE_20H1, dark.0 as u32);
        }
        // 深色、浅色主题都直接用主题背景色和文字色，和主体保持一致。
        let caption = colorref(palette.bg);
        let text = colorref(palette.text);
        let border = colorref(palette.bg);
        set_attr(hwnd, DWMWA_CAPTION_COLOR, caption);
        set_attr(hwnd, DWMWA_TEXT_COLOR, text);
        set_attr(hwnd, DWMWA_BORDER_COLOR, border);
    }
    !windows.is_empty()
}
