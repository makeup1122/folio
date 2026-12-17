//! Windows 剪贴板：与资源管理器互通的 CF_HDROP 文件列表，以及 UTF-16 文本。

use std::path::{Path, PathBuf};
use std::ptr;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{HANDLE, HWND, HGLOBAL};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
    RegisterClipboardFormatW, SetClipboardData,
};

const CF_HDROP: u32 = 15;
const CF_UNICODETEXT: u32 = 13;
use windows::Win32::System::Memory::{
    GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE, GMEM_ZEROINIT,
};
use windows::Win32::UI::Shell::{DragQueryFileW, DROPFILES, HDROP};

use crate::clipuri::Transfer;

const FOLIO_CUT_FORMAT: &str = "FolioCutFiles";

pub fn publish_files(cut: bool, paths: &[PathBuf]) -> Result<(), String> {
    if paths.is_empty() {
        return Err("没有可放入剪贴板的文件".into());
    }
    let dropfiles = build_dropfiles(paths)?;
    let cut_flag = if cut { 1u32 } else { 0u32 };
    unsafe {
        open()?;
        EmptyClipboard().map_err(win_err)?;
        set_hglobal(CF_HDROP, dropfiles)?;
        let fmt = RegisterClipboardFormatW(PCWSTR(wide(FOLIO_CUT_FORMAT).as_ptr()));
        if fmt != 0 {
            let handle = alloc_bytes(&cut_flag.to_le_bytes())?;
            set_hglobal(fmt, handle)?;
        }
        let text = paths
            .iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("\r\n");
        let _ = set_unicode_text(&text);
        CloseClipboard().map_err(win_err)?;
    }
    Ok(())
}

pub fn read_files() -> Result<Transfer, String> {
    unsafe {
        open()?;
        let result = (|| {
            if IsClipboardFormatAvailable(CF_HDROP).is_err() {
                return Err("剪贴板里没有文件".into());
            }
            let handle = GetClipboardData(CF_HDROP).map_err(|_| "剪贴板里没有文件".to_string())?;
            let paths = hdrop_paths(HDROP(handle.0))?;
            if paths.is_empty() {
                return Err("剪贴板里没有文件".into());
            }
            let cut = {
                let fmt = RegisterClipboardFormatW(PCWSTR(wide(FOLIO_CUT_FORMAT).as_ptr()));
                if fmt != 0 && IsClipboardFormatAvailable(fmt).is_ok() {
                    if let Ok(h) = GetClipboardData(fmt) {
                        let ptr = GlobalLock(HGLOBAL(h.0)) as *const u32;
                        if !ptr.is_null() {
                            let v = *ptr;
                            let _ = GlobalUnlock(HGLOBAL(h.0));
                            v != 0
                        } else {
                            false
                        }
                    } else {
                        false
                    }
                } else {
                    false
                }
            };
            Ok(Transfer { cut, paths })
        })();
        let _ = CloseClipboard();
        result
    }
}

pub fn read_text() -> Result<String, String> {
    unsafe {
        open()?;
        let result = (|| {
            if IsClipboardFormatAvailable(CF_UNICODETEXT).is_err() {
                return Err("剪贴板里没有文字".into());
            }
            let handle = GetClipboardData(CF_UNICODETEXT).map_err(win_err)?;
            let ptr = GlobalLock(HGLOBAL(handle.0)) as *const u16;
            if ptr.is_null() {
                return Err("无法读取剪贴板文字".into());
            }
            let mut len = 0usize;
            while *ptr.add(len) != 0 {
                len += 1;
            }
            let slice = std::slice::from_raw_parts(ptr, len);
            let text = String::from_utf16_lossy(slice);
            let _ = GlobalUnlock(HGLOBAL(handle.0));
            Ok(text)
        })();
        let _ = CloseClipboard();
        result
    }
}

unsafe fn open() -> Result<(), String> {
    for _ in 0..20 {
        if OpenClipboard(HWND(ptr::null_mut())).is_ok() {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    Err("无法打开剪贴板".into())
}

unsafe fn set_unicode_text(text: &str) -> Result<(), String> {
    let mut wide_text: Vec<u16> = text.encode_utf16().collect();
    wide_text.push(0);
    let bytes = std::slice::from_raw_parts(wide_text.as_ptr() as *const u8, wide_text.len() * 2);
    let handle = alloc_bytes(bytes)?;
    set_hglobal(CF_UNICODETEXT, handle)
}

unsafe fn set_hglobal(format: u32, handle: HGLOBAL) -> Result<(), String> {
    SetClipboardData(format, HANDLE(handle.0)).map_err(win_err)?;
    Ok(())
}

unsafe fn alloc_bytes(bytes: &[u8]) -> Result<HGLOBAL, String> {
    let handle = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, bytes.len()).map_err(win_err)?;
    let ptr = GlobalLock(handle) as *mut u8;
    if ptr.is_null() {
        return Err("无法锁定剪贴板内存".into());
    }
    ptr::copy_nonoverlapping(bytes.as_ptr(), ptr, bytes.len());
    let _ = GlobalUnlock(handle);
    Ok(handle)
}

pub(crate) fn build_dropfiles(paths: &[PathBuf]) -> Result<HGLOBAL, String> {
    let mut blob: Vec<u16> = Vec::new();
    for path in paths {
        let abs = std::fs::canonicalize(path).unwrap_or_else(|_| path.clone());
        let text = strip_extended(abs.to_string_lossy().as_ref());
        blob.extend(text.encode_utf16());
        blob.push(0);
    }
    blob.push(0);
    let header_size = std::mem::size_of::<DROPFILES>();
    let total = header_size + blob.len() * 2;
    let mut bytes = vec![0u8; total];
    let header = DROPFILES {
        pFiles: header_size as u32,
        pt: windows::Win32::Foundation::POINT { x: 0, y: 0 },
        fNC: windows::Win32::Foundation::BOOL(0),
        fWide: windows::Win32::Foundation::BOOL(1),
    };
    unsafe {
        ptr::copy_nonoverlapping(
            &header as *const DROPFILES as *const u8,
            bytes.as_mut_ptr(),
            header_size,
        );
        ptr::copy_nonoverlapping(
            blob.as_ptr() as *const u8,
            bytes.as_mut_ptr().add(header_size),
            blob.len() * 2,
        );
        alloc_bytes(&bytes)
    }
}

unsafe fn hdrop_paths(hdrop: HDROP) -> Result<Vec<PathBuf>, String> {
    let count = DragQueryFileW(hdrop, 0xFFFF_FFFF, None);
    let mut paths = Vec::with_capacity(count as usize);
    for index in 0..count {
        let mut buf = vec![0u16; 32_768];
        let written = DragQueryFileW(hdrop, index, Some(&mut buf));
        if written == 0 {
            continue;
        }
        let text = String::from_utf16_lossy(&buf[..written as usize]);
        paths.push(PathBuf::from(text));
    }
    Ok(paths)
}

fn strip_extended(path: &str) -> String {
    path.strip_prefix(r"\\?\")
        .or_else(|| path.strip_prefix("//?/"))
        .unwrap_or(path)
        .to_string()
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn win_err(err: windows::core::Error) -> String {
    format!("剪贴板错误：{err}")
}
