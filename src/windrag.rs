//! Windows 对外拖放：OLE `DoDragDrop` + `IDataObject(CF_HDROP)`。
//! 效果固定为复制，不删除源文件。

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use windows::core::{implement, HRESULT};
use windows::Win32::Foundation::{
    BOOL, DV_E_FORMATETC, E_NOTIMPL, E_UNEXPECTED, GlobalFree, OLE_E_ADVISENOTSUPPORTED, S_FALSE,
    S_OK, DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, DRAGDROP_S_USEDEFAULTCURSORS, HGLOBAL,
};
use windows::Win32::System::Com::{
    IAdviseSink, IDataObject, IDataObject_Impl, IEnumFORMATETC, IEnumSTATDATA, DVASPECT_CONTENT,
    FORMATETC, STGMEDIUM, TYMED_HGLOBAL,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE, GMEM_ZEROINIT};
use windows::Win32::System::Ole::{
    DoDragDrop, IDropSource, IDropSource_Impl, OleInitialize, DROPEFFECT, DROPEFFECT_COPY,
    DROPEFFECT_NONE,
};
use windows::Win32::System::SystemServices::{MK_LBUTTON, MODIFIERKEYS_FLAGS};
use windows::Win32::UI::Shell::SHCreateStdEnumFmtEtc;
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

use crate::clipuri;

const CF_HDROP: u16 = 15;
const DATA_S_SAMEFORMATETC: HRESULT = HRESULT(0x00040130_u32 as i32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragEnd {
    Dropped,
    Cancelled,
    Returned,
}

pub fn payload(paths: &[PathBuf]) -> String {
    clipuri::encode_uri_list(paths)
}

pub fn top_level_at_pointer() -> Option<u32> {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            None
        } else {
            Some(hwnd.0 as usize as u32)
        }
    }
}

pub fn pointer_left_window(_xid: u32) -> bool {
    true
}

static OLE_READY: AtomicBool = AtomicBool::new(false);

fn ensure_ole() -> Result<(), String> {
    if OLE_READY.load(Ordering::Relaxed) {
        return Ok(());
    }
    unsafe {
        match OleInitialize(None) {
            Ok(()) => {
                OLE_READY.store(true, Ordering::Relaxed);
                Ok(())
            }
            Err(err) => {
                if err.code() == S_FALSE {
                    OLE_READY.store(true, Ordering::Relaxed);
                    Ok(())
                } else {
                    Err(format!("无法初始化 OLE：{err}"))
                }
            }
        }
    }
}

pub fn drag(paths: &[PathBuf], _origin_xid: Option<u32>) -> Result<DragEnd, String> {
    if paths.is_empty() {
        return Err("没有可拖出的文件".into());
    }
    ensure_ole()?;
    let dropfiles = crate::winclip::build_dropfiles(paths)?;
    let data: IDataObject = DataObject::new(dropfiles).into();
    let source: IDropSource = DropSource.into();
    let mut effect = DROPEFFECT_NONE;
    let hr = unsafe { DoDragDrop(&data, &source, DROPEFFECT_COPY, &mut effect) };
    if hr == DRAGDROP_S_DROP {
        Ok(DragEnd::Dropped)
    } else if hr == DRAGDROP_S_CANCEL {
        Ok(DragEnd::Cancelled)
    } else if hr.is_ok() {
        Ok(DragEnd::Returned)
    } else {
        Err(format!("拖放失败：{hr}"))
    }
}

#[implement(IDropSource)]
struct DropSource;

impl IDropSource_Impl for DropSource_Impl {
    fn QueryContinueDrag(
        &self,
        f_escape_pressed: BOOL,
        grf_key_state: MODIFIERKEYS_FLAGS,
    ) -> HRESULT {
        if f_escape_pressed.as_bool() {
            return DRAGDROP_S_CANCEL;
        }
        if (grf_key_state.0 & MK_LBUTTON.0) == 0 {
            return DRAGDROP_S_DROP;
        }
        S_OK
    }

    fn GiveFeedback(&self, _dw_effect: DROPEFFECT) -> HRESULT {
        DRAGDROP_S_USEDEFAULTCURSORS
    }
}

#[implement(IDataObject)]
struct DataObject {
    hglobal: std::cell::Cell<HGLOBAL>,
}

impl DataObject {
    fn new(hglobal: HGLOBAL) -> Self {
        Self {
            hglobal: std::cell::Cell::new(hglobal),
        }
    }

    fn format_etc() -> FORMATETC {
        FORMATETC {
            cfFormat: CF_HDROP,
            ptd: std::ptr::null_mut(),
            dwAspect: DVASPECT_CONTENT.0 as u32,
            lindex: -1,
            tymed: TYMED_HGLOBAL.0 as u32,
        }
    }

    fn take(&self) -> HGLOBAL {
        self.hglobal.get()
    }
}

impl Drop for DataObject {
    fn drop(&mut self) {
        let handle = self.hglobal.get();
        unsafe {
            if !handle.0.is_null() {
                let _ = GlobalFree(handle);
                self.hglobal.set(HGLOBAL(std::ptr::null_mut()));
            }
        }
    }
}

impl IDataObject_Impl for DataObject_Impl {
    fn GetData(&self, pformatetc_in: *const FORMATETC) -> windows::core::Result<STGMEDIUM> {
        let fmt = unsafe { *pformatetc_in };
        if fmt.cfFormat != CF_HDROP
            || (fmt.tymed & TYMED_HGLOBAL.0 as u32) == 0
            || fmt.dwAspect != DVASPECT_CONTENT.0 as u32
        {
            return Err(DV_E_FORMATETC.into());
        }
        let dup = unsafe { duplicate_hglobal(self.take())? };
        let mut medium = STGMEDIUM::default();
        medium.tymed = TYMED_HGLOBAL.0 as u32;
        medium.u.hGlobal = dup;
        Ok(medium)
    }

    fn GetDataHere(
        &self,
        _pformatetc: *const FORMATETC,
        _pmedium: *mut STGMEDIUM,
    ) -> windows::core::Result<()> {
        Err(E_NOTIMPL.into())
    }

    fn QueryGetData(&self, pformatetc: *const FORMATETC) -> HRESULT {
        let fmt = unsafe { *pformatetc };
        if fmt.cfFormat == CF_HDROP
            && (fmt.tymed & TYMED_HGLOBAL.0 as u32) != 0
            && fmt.dwAspect == DVASPECT_CONTENT.0 as u32
        {
            S_OK
        } else {
            DV_E_FORMATETC
        }
    }

    fn GetCanonicalFormatEtc(
        &self,
        pformatect_in: *const FORMATETC,
        pformatetc_out: *mut FORMATETC,
    ) -> HRESULT {
        unsafe {
            *pformatetc_out = *pformatect_in;
            (*pformatetc_out).ptd = std::ptr::null_mut();
        }
        DATA_S_SAMEFORMATETC
    }

    fn SetData(
        &self,
        _pformatetc: *const FORMATETC,
        _pmedium: *const STGMEDIUM,
        _f_release: BOOL,
    ) -> windows::core::Result<()> {
        Err(E_NOTIMPL.into())
    }

    fn EnumFormatEtc(&self, dw_direction: u32) -> windows::core::Result<IEnumFORMATETC> {
        if dw_direction != 1 {
            return Err(E_NOTIMPL.into());
        }
        let formats = [DataObject::format_etc()];
        unsafe { SHCreateStdEnumFmtEtc(&formats) }
    }

    fn DAdvise(
        &self,
        _pformatetc: *const FORMATETC,
        _advf: u32,
        _p_adv_sink: Option<&IAdviseSink>,
    ) -> windows::core::Result<u32> {
        Err(OLE_E_ADVISENOTSUPPORTED.into())
    }

    fn DUnadvise(&self, _dw_connection: u32) -> windows::core::Result<()> {
        Err(OLE_E_ADVISENOTSUPPORTED.into())
    }

    fn EnumDAdvise(&self) -> windows::core::Result<IEnumSTATDATA> {
        Err(OLE_E_ADVISENOTSUPPORTED.into())
    }
}

unsafe fn duplicate_hglobal(src: HGLOBAL) -> windows::core::Result<HGLOBAL> {
    let size = GlobalSize(src);
    if size == 0 {
        return Err(E_UNEXPECTED.into());
    }
    let dst = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, size)?;
    let src_ptr = GlobalLock(src);
    let dst_ptr = GlobalLock(dst);
    if src_ptr.is_null() || dst_ptr.is_null() {
        let _ = GlobalUnlock(src);
        let _ = GlobalUnlock(dst);
        let _ = GlobalFree(dst);
        return Err(E_UNEXPECTED.into());
    }
    std::ptr::copy_nonoverlapping(src_ptr as *const u8, dst_ptr as *mut u8, size);
    let _ = GlobalUnlock(src);
    let _ = GlobalUnlock(dst);
    Ok(dst)
}
