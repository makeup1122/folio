use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::model::Favorite;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PaneSave {
    pub tabs: Vec<PathBuf>,
    pub active: usize,
    /// 和 `tabs` 一一对应的标签别名。旧会话没有这一项。
    #[serde(default)]
    pub aliases: Vec<String>,
    /// 和 `tabs` 一一对应的最后使用时间（Unix 秒）。旧会话没有这一项，按刚用过算。
    #[serde(default)]
    pub used: Vec<i64>,
    /// 和 `tabs` 一一对应：本标签是否收起了栏顶分栏条。旧会话没有这一项，按展开。
    #[serde(default)]
    pub strip_collapsed: Vec<bool>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Session {
    pub theme: String,
    #[serde(default = "crate::theme::default_font")]
    pub font: String,
    #[serde(default = "crate::theme::default_font_size")]
    pub font_size: u8,
    #[serde(default = "crate::theme::default_density")]
    pub density: String,
    pub show_hidden: bool,
    pub split: f32,
    #[serde(default)]
    pub single_pane: bool,
    #[serde(default)]
    pub hide_sidebar: bool,
    #[serde(default)]
    pub dialog_bookmarks: Vec<String>,
    pub favorites: Vec<Favorite>,
    #[serde(default)]
    pub view_overrides: Vec<crate::dirview::ViewOverride>,
    pub panes: [PaneSave; 2],
    pub active: usize,
    #[serde(default)]
    pub download_command: String,
    #[serde(default)]
    pub phone_path: String,
    #[serde(default)]
    pub cloud_path: String,
    #[serde(default)]
    pub tags: Vec<crate::tags::Tag>,
    #[serde(default)]
    pub image_tool: String,
    #[serde(default)]
    pub custom_views: Vec<crate::customview::CustomView>,
    #[serde(default)]
    pub active_view: String,
    #[serde(default)]
    pub recent: Vec<PathBuf>,
    #[serde(default = "crate::recent::default_limit")]
    pub recent_limit: usize,
    /// 单栏时关掉最后一个标签就关窗口（可选，默认关闭：回到主目录）。
    #[serde(default)]
    pub close_window_on_last_tab: bool,
    /// 最近复制/移动去过的目标目录，和访问历史 `recent` 分开。
    #[serde(default)]
    pub recent_targets: Vec<PathBuf>,
    /// 侧栏分区顺序；空表示用默认顺序（最近在最下面）。
    #[serde(default)]
    pub sidebar_order: Vec<String>,
    /// 最近几次收藏分组改名，多开窗口合并时用。
    #[serde(default)]
    pub group_renames: Vec<crate::fav::GroupRename>,
    /// 列表上方的工具栏（新建、复制、粘贴…），默认显示。
    #[serde(default = "show_toolbar_default")]
    pub show_toolbar: bool,
    /// 仿 OneCommander 的布局开关（分栏条、水印、每栏工具栏…）。
    #[serde(default)]
    pub layout: crate::oclayout::LayoutPrefs,
    /// 设置窗口里的其余偏好（大小 / 日期格式、隐藏规则、强调色…）。旧会话按默认读。
    #[serde(default)]
    pub prefs: crate::prefs::Prefs,
    /// 没有用自定义视图时，文件列表显示哪些列、按什么顺序（名称总在第一列）。
    #[serde(default = "list_fields_default")]
    pub list_fields: Vec<String>,
}

fn list_fields_default() -> Vec<String> {
    crate::columns::labels(&crate::columns::default_fields())
}

fn show_toolbar_default() -> bool {
    true
}

impl Default for Session {
    fn default() -> Self {
        let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("/"));
        Self {
            theme: "深色".to_string(),
            font: crate::theme::default_font(),
            font_size: crate::theme::default_font_size(),
            density: crate::theme::default_density(),
            show_hidden: false,
            split: 0.5,
            favorites: Vec::new(),
            view_overrides: Vec::new(),
            panes: [
                PaneSave {
                    tabs: vec![home.clone()],
                    active: 0,
                    aliases: Vec::new(),
                    used: Vec::new(),
                    strip_collapsed: Vec::new(),
                },
                PaneSave {
                    tabs: vec![home],
                    active: 0,
                    aliases: Vec::new(),
                    used: Vec::new(),
                    strip_collapsed: Vec::new(),
                },
            ],
            active: 0,
            download_command: String::new(),
            phone_path: String::new(),
            cloud_path: String::new(),
            tags: Vec::new(),
            image_tool: String::new(),
            custom_views: Vec::new(),
            active_view: String::new(),
            recent: Vec::new(),
            recent_limit: crate::recent::DEFAULT_LIMIT,
            close_window_on_last_tab: false,
            recent_targets: Vec::new(),
            sidebar_order: Vec::new(),
            group_renames: Vec::new(),
            show_toolbar: true,
            layout: Default::default(),
            prefs: Default::default(),
            list_fields: list_fields_default(),
            single_pane: false,
            hide_sidebar: false,
            dialog_bookmarks: Vec::new(),
        }
    }
}

pub fn session_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("folio")
        .join("session.json")
}

pub fn load() -> (Session, Option<String>) {
    load_from(&session_path())
}

/// 从指定路径读会话。损坏时把该文件改名为 `session.json.bak`，不读取其他路径。
pub fn load_from(path: &Path) -> (Session, Option<String>) {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(_) => return (Session::default(), None),
    };
    match serde_json::from_str::<Session>(&text) {
        Ok(session) => (normalize(session), None),
        Err(_) => {
            let backup = path.with_extension("json.bak");
            let _ = fs::rename(path, &backup);
            (
                Session::default(),
                Some("会话文件已损坏，已改用默认布局".to_string()),
            )
        }
    }
}

pub fn save_to(path: &Path, session: &Session) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|err| format!("无法创建配置目录：{err}"))?;
    }
    let text = serde_json::to_string_pretty(session).map_err(|err| err.to_string())?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, text).map_err(|err| format!("无法写入配置：{err}"))?;
    fs::rename(&tmp, path).map_err(|err| format!("无法保存配置：{err}"))?;
    Ok(())
}

fn normalize(mut session: Session) -> Session {
    if !crate::theme::FONTS.contains(&session.font.as_str()) {
        session.font = crate::theme::default_font();
    }
    if !crate::theme::FONT_SIZES
        .iter()
        .any(|(size, _)| *size == session.font_size)
    {
        session.font_size = crate::theme::default_font_size();
    }
    if !crate::theme::DENSITIES.contains(&session.density.as_str()) {
        session.density = crate::theme::default_density();
    }
    session.split = session.split.clamp(0.18, 0.82);
    crate::recent::normalize(&mut session.recent, &mut session.recent_limit);
    session.active = usize::from(session.active == 1);
    for pane in &mut session.panes {
        pane.tabs.retain(|path| !path.as_os_str().is_empty());
        if pane.tabs.is_empty() {
            pane.tabs.push(dirs::home_dir().unwrap_or_else(|| PathBuf::from("/")));
        }
        if pane.active >= pane.tabs.len() {
            pane.active = pane.tabs.len() - 1;
        }
    }
    session
}

pub fn places() -> Vec<Favorite> {
    let mut places = Vec::new();
    if let Some(home) = dirs::home_dir() {
        places.push(place("主目录", home));
    }
    push_place(&mut places, "桌面", dirs::desktop_dir());
    push_place(&mut places, "文档", dirs::document_dir());
    push_place(&mut places, "下载", dirs::download_dir());
    push_place(&mut places, "图片", dirs::picture_dir());
    push_place(&mut places, "音乐", dirs::audio_dir());
    push_place(&mut places, "视频", dirs::video_dir());
    #[cfg(unix)]
    {
        places.push(place("文件系统", PathBuf::from("/")));
    }
    places
}

fn push_place(places: &mut Vec<Favorite>, alias: &str, path: Option<PathBuf>) {
    if let Some(path) = path.filter(|path| path.is_dir()) {
        if places.iter().all(|place| place.path != path) {
            places.push(place(alias, path));
        }
    }
}

fn place(alias: &str, path: PathBuf) -> Favorite {
    Favorite {
        alias: alias.to_string(),
        path,
        group: String::new(),
        ord: 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_roundtrip() {
        let dir = std::env::temp_dir().join(format!("folio-session-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("session.json");
        let mut session = Session::default();
        session.theme = "北欧".to_string();
        session.favorites.push(Favorite {
            alias: "代码".to_string(),
            path: PathBuf::from("/tmp"),
            group: String::new(),
            ord: 0,
        });
        save_to(&path, &session).unwrap();
        let loaded: Session = serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
        assert_eq!(loaded.theme, "北欧");
        assert_eq!(loaded.favorites[0].alias, "代码");
        assert_eq!(loaded.font, "黑体");
        assert_eq!(loaded.font_size, 14);
        assert_eq!(loaded.density, "标准");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn old_session_gets_appearance_defaults() {
        let json = r#"{
            "theme":"浅色",
            "show_hidden":false,
            "split":0.4,
            "favorites":[],
            "panes":[{"tabs":["/tmp"],"active":0},{"tabs":["/tmp"],"active":0}],
            "active":0
        }"#;
        let session: Session = serde_json::from_str(json).unwrap();
        assert_eq!(session.theme, "浅色");
        assert_eq!(session.font, "黑体");
        assert_eq!(session.font_size, 14);
        assert_eq!(session.density, "标准");
        assert!(session.panes[0].aliases.is_empty());
        assert!(session.recent.is_empty());
        assert_eq!(session.recent_limit, crate::recent::DEFAULT_LIMIT);
        assert_eq!(session.layout, crate::oclayout::LayoutPrefs::default());
    }

    #[test]
    fn layout_prefs_roundtrip_and_partial_layout_keeps_other_defaults() {
        let mut session = Session::default();
        session.layout.miller_strip = false;
        session.layout.strip_frac = 0.3;
        let json = serde_json::to_string(&session).unwrap();
        let loaded: Session = serde_json::from_str(&json).unwrap();
        assert!(!loaded.layout.miller_strip);
        assert_eq!(loaded.layout.strip_frac, 0.3);
        let mut value: serde_json::Value = serde_json::from_str(&json).unwrap();
        value["layout"] = serde_json::json!({ "watermark": false });
        let partial: Session = serde_json::from_value(value).unwrap();
        assert!(!partial.layout.watermark);
        assert!(partial.layout.miller_strip);
        assert!(partial.layout.pane_toolbar);
    }

    #[test]
    fn strip_collapsed_per_tab_roundtrips() {
        let mut session = Session::default();
        session.panes[0].strip_collapsed = vec![true, false];
        let json = serde_json::to_string(&session).unwrap();
        let loaded: Session = serde_json::from_str(&json).unwrap();
        assert_eq!(loaded.panes[0].strip_collapsed, vec![true, false]);
        let old: Session = serde_json::from_str(r#"{"theme":"深色","show_hidden":false,"split":0.5,"favorites":[],"panes":[{"tabs":["/"],"active":0},{"tabs":["/"],"active":0}],"active":0}"#).unwrap();
        assert!(old.panes[0].strip_collapsed.is_empty());
    }

    #[test]
    fn places_are_directories_not_appearance_controls() {
        let banned = ["主题", "字体", "字号", "间距", "外观", "设置"];
        let places = places();
        assert!(places.iter().any(|place| place.alias == "主目录"));
        for place in &places {
            for word in banned {
                assert!(
                    !place.alias.contains(word),
                    "位置栏出现了外观项 {}",
                    place.alias
                );
            }
        }
    }

    #[test]
    fn corrupt_session_is_renamed_and_replaced_by_defaults() {
        let dir = std::env::temp_dir().join(format!("folio-bad-session-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("session.json");
        fs::write(&path, "{ this is not json").unwrap();
        let (session, warning) = load_from(&path);
        assert!(!path.exists());
        assert!(path.with_extension("json.bak").is_file());
        assert_eq!(warning.as_deref(), Some("会话文件已损坏，已改用默认布局"));
        assert_eq!(session.theme, "深色");
        assert_eq!(session.font, "黑体");
        assert_eq!(session.font_size, 14);
        assert_eq!(session.density, "标准");
        let missing = dir.join("missing.json");
        let (fresh, none) = load_from(&missing);
        assert!(none.is_none());
        assert_eq!(fresh.font, "黑体");
        assert!(!missing.with_extension("json.bak").exists());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn normalize_rejects_unknown_appearance() {
        let mut session = Session::default();
        session.font = "Papyrus".to_string();
        session.font_size = 99;
        session.density = "巨大".to_string();
        let session = normalize(session);
        assert_eq!(session.font, "黑体");
        assert_eq!(session.font_size, 14);
        assert_eq!(session.density, "标准");
        let mut old = Session::default();
        old.font_size = 15;
        assert_eq!(normalize(old).font_size, 14, "旧版的标准字号 15 落到新的标准档");
    }
}
