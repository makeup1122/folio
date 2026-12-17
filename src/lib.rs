mod age;
mod archive;
mod batch;
mod app;
mod capacity;
mod debugkeys;
pub mod cli;
pub mod version;
mod clipuri;
mod pathcopy;
mod pathcomplete;
mod columns;
mod config;
mod convert;
mod customview;
mod dirview;
#[cfg(target_os = "linux")]
mod dragout;
#[cfg(windows)]
mod windrag;
mod fav;
mod fetchvid;
mod filetype;
mod fonts;
mod fsops;
mod dialogs;
mod eject;
mod jobs;
mod layout;
mod links;
mod netfind;
mod notices;
mod miller;
mod oclayout;
mod merge;
mod icons;
mod model;
mod scripts;
mod search;
mod settings;
mod sidebar;
mod storage;
mod subnet;
mod tabs;
mod tags;
mod toolbar;
mod tasklog;
mod transfer;
mod thumbs;
mod templates;
mod mounts;
mod notes;
mod openwith;
mod pathtext;
mod preview;
mod prefs;
mod recent;
mod theme;
mod watch;
mod workspace;
mod view;
#[cfg(target_os = "linux")]
mod x11clip;
#[cfg(windows)]
mod winclip;
#[cfg(windows)]
mod wintitlebar;

/// 系统剪贴板（Linux=X11，Windows=CF_HDROP）。
#[cfg(target_os = "linux")]
pub(crate) mod sysclip {
    pub use crate::x11clip::*;
}
#[cfg(windows)]
pub(crate) mod sysclip {
    pub use crate::winclip::*;
}
#[cfg(not(any(target_os = "linux", windows)))]
pub(crate) mod sysclip {
    use std::path::PathBuf;
    use crate::clipuri::Transfer;
    pub fn publish_files(_cut: bool, _paths: &[PathBuf]) -> Result<(), String> {
        Err("此平台未实现文件剪贴板".into())
    }
    pub fn read_files() -> Result<Transfer, String> {
        Err("此平台未实现文件剪贴板".into())
    }
    pub fn read_text() -> Result<String, String> {
        Err("此平台未实现文字剪贴板".into())
    }
}

/// 拖出到外部程序（Linux=XDND，Windows=见 windrag）。
#[cfg(target_os = "linux")]
pub(crate) mod sysdrag {
    pub use crate::dragout::*;
}
#[cfg(windows)]
pub(crate) mod sysdrag {
    pub use crate::windrag::*;
}
#[cfg(not(any(target_os = "linux", windows)))]
pub(crate) mod sysdrag {
    use std::path::PathBuf;
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum DragEnd { Dropped, Cancelled, Returned }
    pub fn payload(paths: &[PathBuf]) -> String { crate::clipuri::encode_uri_list(paths) }
    pub fn top_level_at_pointer() -> Option<u32> { None }
    pub fn pointer_left_window(_xid: u32) -> bool { false }
    pub fn drag(_paths: &[PathBuf], _xid: Option<u32>) -> Result<DragEnd, String> {
        Err("此平台未实现拖出".into())
    }
}

pub use app::FolioApp;
