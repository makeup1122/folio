use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread;
use std::time::Instant;

use eframe::egui::{self, Context, Event, FontData, FontFamily, FontId, FontInsert, FontPriority, FontTweak, InsertFontFamily, Key, Modifiers, TextStyle};

use crate::config::{self, Session};
use crate::fsops;
use crate::model::{
    self, ClickMod, Clipboard, Favorite, Pane, RenameState, SortKey, Tab,
};
use crate::theme::{self, Palette};

#[derive(Debug)]
pub(crate) enum Ev {
    Activate(usize),
    SetTabAlias { pane: usize, index: usize, alias: String },
    TabDrop { from_pane: usize, from: usize, to_pane: usize, slot: usize, copy: bool },
    ClearRecent,
    SetRecentLimit(usize),
    SelectTab { pane: usize, index: usize },
    CloseTab { pane: usize, index: usize },
    NewTab { pane: usize, path: Option<PathBuf> },
    Go { pane: usize, path: PathBuf },
    Back(usize),
    Forward(usize),
    Parent(usize),
    ToggleMiller(usize),
    /// 收起 / 展开本标签栏顶的分栏条（不改设置里的全局开关和高度）。
    ToggleStripCollapse(usize),
    OpenEntry { pane: usize, path: PathBuf },
    OpenSelection(usize),
    ToggleFav(PathBuf),
    RemoveFav(PathBuf),
    FavNudge { path: PathBuf, up: bool },
    FavGroup { path: PathBuf, group: String },
    /// 收藏拖动排序：把 path 放到 target 前面或后面（可跨分组）。
    FavMove { path: PathBuf, target: PathBuf, after: bool },
    /// 收藏分组改名：old 是原分组值（未分组为空串）。
    RenameFavGroup { old: String, new: String },
    /// 侧栏分区拖动：把 key 放到 target 前面或后面。
    SidebarMove { key: String, target: String, after: bool },
    BeginPathEdit(usize),
    CommitPath(usize),
    /// 把剪贴板里的路径打开；new_tab 为真时开在新标签。
    PasteAndOpen { pane: usize, new_tab: bool },
    CancelPathEdit(usize),
    Refresh(usize),
    NewFolder(usize),
    /// 新建空文件，随后进入改名（和新建文件夹一样）。
    NewFile(usize),
    SetShowToolbar(bool),
    /// 设置 → 外观 → 布局（OneCommander 风格）的开关。
    SetLayout(crate::oclayout::LayoutPrefs),
    SetPrefs(Box<crate::prefs::Prefs>),
    /// 侧栏「新建分组」：把当前目录收藏进一个新分组。
    NewFavGroup { name: String, path: PathBuf },
    /// 改当前生效的那套列表字段（用着自定义视图就改视图，否则改设置里的列表字段）。
    SetFields(Vec<crate::columns::Field>),
    BeginRename(usize),
    CommitRename(usize),
    CancelRename(usize),
    Trash(usize),
    AskDelete(usize),
    DoDelete,
    CancelDelete,
    CopyToOther(usize),
    MoveToOther(usize),
    CopySel(usize),
    CutSel(usize),
    Paste { pane: usize, text: String },
    CopyPath(usize),
    CopyPathAs { pane: usize, style: crate::pathcopy::Format, current: bool },
    ShowDetails(usize),
    CloseDetails,
    ToggleHidden,
    SetTheme(String),
    SetFont(String),
    SetFontSize(u8),
    SetDensity(String),
    ToggleHelp,
    CloseHelp,
    Settings(crate::settings::Gesture),
    /// 打开设置并切到某个分区（右上角菜单、表头右键用）。
    OpenSettings(crate::settings::Section),
    OpenSearch,
    /// 某一栏地址栏上的搜索按钮：在这一栏当前目录里搜索。
    OpenSearchIn(usize),
    StartSearch(String),
    /// 停止正在进行的搜索，已找到的结果保留。
    StopSearch,
    /// 点结果列表的列头排序。
    SearchSort(crate::search::SortCol),
    /// 在结果列表里选中一条。
    SearchSelect(PathBuf),
    /// 双击结果或按回车：文件夹进入，文件用系统打开。
    OpenSearchHit(PathBuf),
    /// 定位结果：跳到它所在的文件夹并选中它。
    LocateSearchHit(PathBuf),
    SetSearchQuery(String),
    /// 搜索窗口已经把焦点放进输入框。
    SearchFocusTaken,
    CloseSearch,
    Reveal(PathBuf),
    /// 列表里直接打的字，画完界面后再决定是筛选还是给刚打开的输入框。
    TypeAhead(String),
    /// 重命名框还没拿到焦点时敲的字，先收进重命名缓冲区。
    RenameTyped(usize, String),
    FilterPop,
    ClearFilter,
    MoveCursor { delta: isize, mode: model::CursorMode },
    CursorTo { end: bool, mode: model::CursorMode },
    ToggleFocused,
    MakeLinks { pane: usize, hard: bool },
    Eject(PathBuf),
    ToggleSinglePane,
    OpenNetwork,
    SyncDialogBookmarks(bool),
    CopyDirForDialog,
    ScanNetwork,
    CancelNetwork,
    CloseNetwork,
    OpenUri(String),
    ToggleSidebar,
    OpenLinkTarget { pane: usize, path: PathBuf, new_tab: bool },
    SelectAll,
    /// 反选当前可见列表（对照 OneCommander 的选择习惯）。
    InvertSelection,
    /// 为所选项目新建文件夹并把它们移进去（对照 OC「从所选项目新建文件夹」）。
    NewFolderFromSelection(usize),
    /// 在另一栏以新标签打开当前选择（对照 OC「在另一侧浏览面板中新建标签页」）。
    OpenOtherNewTab(usize),
    ClearSelection(usize),
    ClickRow { pane: usize, vis_index: usize, mods: ClickMod },
    Drop { paths: Vec<PathBuf>, dest: PathBuf, copy: bool },
    CancelOp,
    ConflictReply {
        choice: crate::transfer::ConflictChoice,
        apply_all: bool,
    },
    SetConflictApplyAll(bool),
    DragOffer(Vec<PathBuf>),
    DragOutside(Vec<PathBuf>),
    DragClear,
    FocusOther,
    OpenOther(usize),
    OpenTerminal(usize),
    Duplicate(usize),
    CloseOtherTabs { pane: usize, index: usize },
    CloseStaleTabs(usize),
    RestoreTab(usize),
    TogglePreview,
    ClosePreview,
    TogglePreviewDock,
    RequestThumb(PathBuf),
    OpenWithPicker(PathBuf),
    CloseOpenWith,
    LaunchOpenWith(String),
    LaunchOpenWithDefault,
    ToggleColumns,
    OpenBatch,
    SetBatchRule(String),
    ApplyBatch,
    CloseBatch,
    NewNote,
    ToggleNote(PathBuf),
    OpenTemplates,
    CloseTemplates,
    NewFromTemplate(PathBuf),
    Undo,
    CompressSelection(crate::archive::CompressFormat),
    ExtractSelection,
    PeekArchive,
    CloseArchive,
    OpenScript,
    SetScriptProgram(String),
    RunScript,
    CloseScript,
    OpenDownload,
    SetDownloadUrl(String),
    SetDownloadCommand(String),
    StartDownload,
    CloseDownload,
    OpenStorage,
    SetPhonePath(String),
    SetCloudPath(String),
    OpenPhone,
    OpenCloud,
    CloseStorage,
    SetTag { path: PathBuf, color: String },
    ClearTag(PathBuf),
    ShowTagged(String),
    OpenWorkspace,
    SetWorkspaceName(String),
    SaveWorkspace,
    LoadWorkspace(String),
    NewWindow,
    ResetWindow,
    ToggleNotices,
    SetCloseWindowOnLastTab(bool),
    SendToTarget { pane: usize, dest: PathBuf, do_move: bool },
    ClearRecentTargets,
    ClearNotices,
    CloseWorkspace,
    OpenConvert(PathBuf),
    SetImageTool(String),
    SetConvertName(String),
    RunConvert,
    CloseConvert,
    OpenCustomView,
    SetCustomName(String),
    SetCustomColumns(String),
    SaveCustomView,
    UseCustomView(String),
    ClearCustomView,
    CloseCustomView,
}

enum Msg {
    Listed {
        pane: usize,
        tab_id: u64,
        gen: u64,
        path: PathBuf,
        entries: Result<Vec<model::Entry>, String>,
    },
    Sized {
        pane: usize,
        tab_id: u64,
        gen: u64,
        path: PathBuf,
        size: u64,
        partial: bool,
    },
    Op {
        result: Result<String, String>,
        refresh: Vec<PathBuf>,
        clear_clip: bool,
        select: Vec<PathBuf>,
        select_pane: Option<usize>,
    },
    Found {
        gen: u64,
        update: SearchUpdate,
    },
    Previewed {
        gen: u64,
        result: Result<crate::preview::Body, String>,
    },
    ThumbReady { gen: u64, path: PathBuf, bytes: Option<Vec<u8>> },
    Network {
        gen: u64,
        result: Result<Vec<crate::netfind::Service>, String>,
        note: Option<String>,
    },
}

/// 后台搜索线程送回界面的消息。
#[derive(Debug)]
pub(crate) enum SearchUpdate {
    Batch(Vec<crate::search::Hit>),
    Done(crate::search::SearchEnd),
    Failed(String),
}

pub struct FolioApp {
    pub(crate) panes: [Pane; 2],
    pub(crate) active: usize,
    pub(crate) split: f32,
    pub(crate) single_pane: bool,
    pub(crate) hide_sidebar: bool,
    pub(crate) dialog_bookmarks: Vec<String>,
    pub(crate) favorites: Vec<Favorite>,
    view_overrides: Vec<crate::dirview::ViewOverride>,
    pub(crate) places: Vec<Favorite>,
    pub(crate) recent: Vec<PathBuf>,
    pub(crate) recent_limit: usize,
    pub(crate) close_window_on_last_tab: bool,
    pub(crate) show_toolbar: bool,
    pub(crate) layout: crate::oclayout::LayoutPrefs,
    /// 分栏条里祖先目录的缓存。
    pub(crate) strip_cache: crate::oclayout::DirCache,
    /// 没有用自定义视图时的列表字段。
    pub(crate) list_fields: Vec<crate::columns::Field>,
    pub(crate) recent_targets: Vec<PathBuf>,
    /// 侧栏分区顺序（会话原样）；空表示默认顺序。
    pub(crate) sidebar_order: Vec<String>,
    /// 收藏分组改名记录（多开合并用）。
    pub(crate) group_renames: Vec<crate::fav::GroupRename>,
    pub(crate) volumes: Vec<crate::mounts::Volume>,
    volumes_at: Option<Instant>,
    watch: Option<(PathBuf, crate::watch::DirWatch)>,
    pub(crate) theme_name: String,
    pub(crate) font: String,
    pub(crate) font_size: u8,
    pub(crate) density: String,
    pub(crate) fonts: Vec<String>,
    style_applied: String,
    /// Windows 标题栏是否已按当前主题着色。
    #[cfg(windows)]
    titlebar_applied: bool,
    pub(crate) prefs: crate::prefs::Prefs,
    pub(crate) show_hidden: bool,
    pub(crate) clip: Option<Clipboard>,
    pub(crate) drag_paths: Option<Vec<PathBuf>>,
    /// 开始拖文件时 Folio 自己的 X11 顶层窗口，用来判断指针是否拖出。
    pub(crate) drag_xid: Option<u32>,
    op_cancel: Arc<AtomicBool>,
    pub(crate) op_progress: Arc<crate::transfer::OpProgress>,
    pub(crate) conflict_broker: Arc<crate::transfer::ConflictBroker>,
    pub(crate) conflict_apply_all: bool,
    pub(crate) op_label: String,
    pub(crate) show_network: bool,
    pub(crate) notices: crate::notices::Log,
    pub(crate) show_notices: bool,
    pub(crate) net_running: bool,
    pub(crate) net_found: Vec<crate::netfind::Service>,
    pub(crate) net_error: Option<String>,
    pub(crate) net_note: Option<String>,
    net_gen: u64,
    net_cancel: Arc<AtomicBool>,
    pub(crate) status: String,
    pub(crate) status_error: bool,
    /// 这一帧画界面时，各栏的重命名框 / 路径栏是否画出来了、画的时候是否已拿着焦点。
    pub(crate) field_seen: Vec<FieldSeen>,
    /// 这一帧「打字筛选」收到的字。要等界面事件处理完才决定归谁：
    /// 同一帧里点了新建、地址栏之类的按钮，这些字属于新打开的输入框。
    pending_filter: String,
    /// 测试用：当作这一帧界面里点出来的事件（比如工具栏按钮）。
    #[cfg(test)]
    pub(crate) test_ui_events: Vec<Ev>,
    /// 路径栏打开时读一次的剪贴板文字（补全用），不在每帧都去问 X 剪贴板。
    pub(crate) path_clip_text: Option<String>,
    pub(crate) busy: bool,
    pub(crate) confirm: Option<Vec<PathBuf>>,
    pub(crate) details: Option<Details>,
    pub(crate) show_help: bool,
    pub(crate) show_settings: bool,
    pub(crate) settings_section: crate::settings::Section,
    /// 每次从菜单 / 导航要求跳到某一节就加一，设置页看到变化才滚过去。
    pub(crate) settings_jump: u64,
    pub(crate) show_search: bool,
    pub(crate) search_query: String,
    pub(crate) search_hits: Vec<crate::search::Hit>,
    pub(crate) search_error: Option<String>,
    /// 在哪一栏里搜索、搜索范围（打开搜索时那一栏的当前目录，之后锁定）。
    pub(crate) search_pane: usize,
    pub(crate) search_root: PathBuf,
    /// 打开搜索后要把焦点放进输入框。
    pub(crate) search_focus: bool,
    pub(crate) search_running: bool,
    pub(crate) search_truncated: bool,
    pub(crate) search_stopped: bool,
    /// 按颜色标签列出的结果（不是按名字搜索）。
    pub(crate) search_tagged: bool,
    pub(crate) search_sort: (crate::search::SortCol, bool),
    pub(crate) search_selected: Option<PathBuf>,
    search_gen: u64,
    search_cancel: Arc<AtomicBool>,
    closed_tabs: Vec<crate::tabs::ClosedTab>,
    pub(crate) show_preview: bool,
    pub(crate) preview_text: Option<String>,
    pub(crate) preview_note: Option<String>,
    pub(crate) preview_error: Option<String>,
    pub(crate) preview_image: Option<Vec<u8>>,
    pub(crate) preview_docked: bool,
    pub(crate) thumb_cache: std::collections::HashMap<std::path::PathBuf, Option<Vec<u8>>>,
    thumb_inflight: std::collections::HashSet<std::path::PathBuf>,
    thumb_gen: u64,
    preview_gen: u64,
    preview_cancel: Arc<AtomicBool>,
    pub(crate) hide_columns: bool,
    pub(crate) show_batch: bool,
    pub(crate) batch_rule: String,
    pub(crate) batch_names: Vec<String>,
    pub(crate) batch_pairs: Vec<crate::batch::Pair>,
    pub(crate) batch_error: Option<String>,
    pub(crate) show_templates: bool,
    pub(crate) template_files: Vec<PathBuf>,
    tasks: Vec<crate::tasklog::Task>,
    next_task: u64,
    pub(crate) show_archive: bool,
    pub(crate) archive_listing: Option<crate::archive::Listing>,
    pub(crate) show_script: bool,
    pub(crate) script_program: String,
    pub(crate) show_download: bool,
    pub(crate) download_url: String,
    pub(crate) download_command: String,
    pub(crate) show_storage: bool,
    pub(crate) phone_path: String,
    pub(crate) cloud_path: String,
    pub(crate) tags: Vec<crate::tags::Tag>,
    pub(crate) show_workspace: bool,
    pub(crate) workspace_name: String,
    pub(crate) workspace_names: Vec<String>,
    pub(crate) show_convert: bool,
    pub(crate) image_tool: String,
    convert_src: Option<PathBuf>,
    pub(crate) convert_name: String,
    pub(crate) show_open_with: bool,
    /// 分栏视图里鼠标悬停的列：(pane, column_index)。
    pub(crate) miller_hover: Option<(usize, usize)>,
    pub(crate) open_with_path: Option<PathBuf>,
    pub(crate) open_with_mime: String,
    pub(crate) open_with_apps: Vec<crate::openwith::AppEntry>,
    pub(crate) show_custom_view: bool,
    pub(crate) custom_views: Vec<crate::customview::CustomView>,
    pub(crate) active_view: String,
    pub(crate) custom_name: String,
    pub(crate) custom_columns: String,
    pub(crate) home: Option<PathBuf>,
    pub(crate) ctx: Context,
    pub(crate) capacity: crate::capacity::Probe,
    /// 上次从磁盘读到/写下的收藏和最近位置，多开时三方合并用。
    shared_base: crate::merge::Shared,
    /// 还要等几帧把窗口移回主屏中央；0 表示不用。显示器尺寸头几帧可能还拿不到。
    reset_window: u8,
    next_tab_id: u64,
    size_flags: Vec<(usize, u64, Arc<AtomicU64>)>,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    dirty: bool,
    select_after: Option<(usize, Vec<PathBuf>)>,
}

#[derive(Clone, Debug)]
pub(crate) struct Details {
    pub name: String,
    pub path: String,
    pub kind: String,
    pub size: String,
    pub modified: String,
}

impl FolioApp {
    pub fn new(cc: &eframe::CreationContext<'_>, args: crate::cli::Args) -> Self {
        let (session, warning) = config::load();
        Self::with_session(&cc.egui_ctx, session, warning, args)
    }

    /// 用给定的会话建应用（测试里用默认会话，不读写真实配置）。
    pub(crate) fn with_session(
        egui_ctx: &Context,
        session: config::Session,
        warning: Option<String>,
        args: crate::cli::Args,
    ) -> Self {
        let fonts = install_fonts(egui_ctx);
        let (tx, rx) = mpsc::channel();
        let shared_base = crate::merge::Shared::of(&session);
        let home = dirs::home_dir();
        let mut app = Self {
            panes: [empty_pane(), empty_pane()],
            active: session.active,
            split: session.split,
            single_pane: session.single_pane,
            hide_sidebar: session.hide_sidebar,
            dialog_bookmarks: session.dialog_bookmarks,
            favorites: session.favorites,
            view_overrides: session.view_overrides,
            places: config::places(),
            recent: session.recent,
            recent_limit: session.recent_limit,
            close_window_on_last_tab: session.close_window_on_last_tab,
            show_toolbar: session.show_toolbar,
            layout: session.layout.sanitized(),
            strip_cache: Default::default(),
            list_fields: crate::columns::migrate(crate::columns::parse(&session.list_fields)),
            recent_targets: session.recent_targets.clone(),
            sidebar_order: session.sidebar_order.clone(),
            group_renames: session.group_renames.clone(),
            volumes: crate::mounts::live_volumes(),
            volumes_at: Some(Instant::now()),
            watch: None,
            theme_name: session.theme,
            font: session.font,
            font_size: session.font_size,
            density: session.density,
            fonts,
            style_applied: String::new(),
            #[cfg(windows)]
            titlebar_applied: false,
            prefs: session.prefs.clone().sanitized(),
            show_hidden: session.show_hidden,
            clip: None,
            drag_paths: None,
            drag_xid: None,
            op_cancel: Arc::new(AtomicBool::new(false)),
            op_progress: Arc::new(crate::transfer::OpProgress::default()),
            conflict_broker: Arc::new(crate::transfer::ConflictBroker::default()),
            conflict_apply_all: false,
            op_label: String::new(),
            show_network: false,
            notices: crate::notices::Log::new(100),
            show_notices: false,
            net_running: false,
            net_found: Vec::new(),
            net_error: None,
            net_note: None,
            net_gen: 0,
            net_cancel: Arc::new(AtomicBool::new(false)),
            status: warning.clone().unwrap_or_else(|| "就绪".to_string()),
            status_error: warning.is_some(),
            field_seen: Vec::new(),
            pending_filter: String::new(),
            #[cfg(test)]
            test_ui_events: Vec::new(),
            path_clip_text: None,
            busy: false,
            confirm: None,
            details: None,
            show_help: false,
            show_settings: false,
            settings_section: crate::settings::Section::General,
            settings_jump: 0,
            show_search: false,
            search_query: String::new(),
            search_hits: Vec::new(),
            search_error: None,
            search_pane: 0,
            search_root: PathBuf::new(),
            search_focus: false,
            search_running: false,
            search_truncated: false,
            search_stopped: false,
            search_tagged: false,
            search_sort: (crate::search::SortCol::Name, true),
            search_selected: None,
            search_gen: 0,
            search_cancel: Arc::new(AtomicBool::new(false)),
            closed_tabs: Vec::new(),
            show_preview: false,
            preview_text: None,
            preview_note: None,
            preview_error: None,
            preview_image: None,
            preview_docked: false,
            thumb_cache: std::collections::HashMap::new(),
            thumb_inflight: std::collections::HashSet::new(),
            thumb_gen: 0,
            preview_gen: 0,
            preview_cancel: Arc::new(AtomicBool::new(false)),
            hide_columns: false,
            show_batch: false,
            batch_rule: String::new(),
            batch_names: Vec::new(),
            batch_pairs: Vec::new(),
            batch_error: None,
            show_templates: false,
            template_files: Vec::new(),
            tasks: Vec::new(),
            next_task: 1,
            show_archive: false,
            archive_listing: None,
            show_script: false,
            script_program: String::new(),
            show_download: false,
            download_url: String::new(),
            download_command: session.download_command,
            show_storage: false,
            phone_path: session.phone_path,
            cloud_path: session.cloud_path,
            tags: session.tags,
            show_workspace: false,
            workspace_name: String::new(),
            workspace_names: Vec::new(),
            show_convert: false,
            image_tool: session.image_tool,
            convert_src: None,
            convert_name: String::new(),
            show_open_with: false,
            miller_hover: None,
            open_with_path: None,
            open_with_mime: String::new(),
            open_with_apps: Vec::new(),
            show_custom_view: false,
            custom_views: session.custom_views,
            active_view: session.active_view,
            custom_name: String::new(),
            custom_columns: "名称,大小,修改时间".to_string(),
            home,
            ctx: egui_ctx.clone(),
            shared_base,
            reset_window: if args.reset_window { 30 } else { 0 },
            capacity: {
                let ctx = egui_ctx.clone();
                crate::capacity::Probe::new(Some(Arc::new(move || ctx.request_repaint())))
            },
            next_tab_id: 1,
            size_flags: Vec::new(),
            tx,
            rx,
            dirty: false,
            select_after: None,
        };
        crate::prefs::publish(&app.prefs);
        let restore = app.prefs.restore_tabs;
        for (pane_index, mut saved) in session.panes.into_iter().enumerate() {
            if !restore {
                // 不恢复上次的标签：每栏只开一个主目录。
                saved.tabs = vec![app.home.clone().unwrap_or_else(|| PathBuf::from("/"))];
                saved.active = 0;
                saved.aliases.clear();
                saved.used.clear();
                saved.strip_collapsed.clear();
            }
            let mut tabs = Vec::new();
            for (tab_index, path) in saved.tabs.into_iter().enumerate() {
                let mut tab = app.make_tab(path);
                tab.alias = saved.aliases.get(tab_index).cloned().unwrap_or_default();
                if let Some(&used) = saved.used.get(tab_index).filter(|used| **used > 0) {
                    tab.last_used = used;
                }
                tab.strip_collapsed = saved.strip_collapsed.get(tab_index).copied().unwrap_or(false);
                tabs.push(tab);
            }
            let active = saved.active.min(tabs.len().saturating_sub(1));
            app.panes[pane_index] = Pane { tabs, active };
        }
        app.apply_cli(&args);
        for pane in 0..2 {
            let count = app.panes[pane].tabs.len();
            for index in 0..count {
                app.start_list(pane, index, true);
            }
        }
        app
    }

    /// 命令行给的路径：在指定栏（默认当前栏）替换当前标签，或开新标签。还没开始列目录。
    fn apply_cli(&mut self, args: &crate::cli::Args) {
        let pane = args.pane.unwrap_or(self.active).min(1);
        if args.pane.is_some() {
            self.active = pane;
        }
        let Some(path) = &args.path else { return };
        if !path.exists() {
            self.set_status(format!("命令行给的路径不存在：{}", path.display()), true);
            return;
        }
        let (dir, reselect) = crate::links::open_plan(path);
        let mut tab = self.make_tab(dir);
        tab.reselect = reselect;
        let target = &mut self.panes[pane];
        if args.new_tab || target.tabs.is_empty() {
            target.tabs.push(tab);
            target.active = target.tabs.len() - 1;
        } else {
            let index = target.active_index();
            target.tabs[index] = tab;
        }
        self.active = pane;
    }

    fn center_window(&mut self, ctx: &Context) {
        if self.reset_window == 0 {
            return;
        }
        let (monitor, outer) = ctx.input(|input| (input.viewport().monitor_size, input.viewport().outer_rect));
        match (monitor, outer) {
            (Some(monitor), Some(outer)) => {
                let (x, y) = crate::layout::centered((monitor.x, monitor.y), (outer.width(), outer.height()));
                ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(x, y)));
                self.reset_window = 0;
                self.set_status("已把窗口移回主屏中央", false);
            }
            _ => {
                self.reset_window -= 1;
                if self.reset_window == 0 {
                    self.set_status("拿不到显示器尺寸，没能移动窗口", true);
                } else {
                    ctx.request_repaint();
                }
            }
        }
    }

    pub(crate) fn palette(&self) -> Palette {
        let mut palette = theme::by_name(&self.theme_name);
        if let Some(rgb) = crate::prefs::parse_hex(&self.prefs.accent) {
            theme::apply_accent(&mut palette, rgb);
        }
        palette
    }

    pub(crate) fn metrics(&self) -> theme::Metrics {
        theme::metrics(self.font_size, &self.density)
    }

    pub(crate) fn font_family(&self) -> FontFamily {
        let label = if self.fonts.iter().any(|name| name == &self.font) {
            self.font.as_str()
        } else if let Some(first) = self.fonts.first() {
            first.as_str()
        } else {
            return FontFamily::Proportional;
        };
        FontFamily::Name(theme::family_of(label).into())
    }

    pub(crate) fn font_id(&self, size: f32) -> FontId {
        FontId::new(size, self.font_family())
    }

    pub(crate) fn current_path(&self, pane: usize) -> PathBuf {
        let pane = &self.panes[pane];
        pane.tabs[pane.active_index()].path.clone()
    }

    fn make_tab(&mut self, path: PathBuf) -> Tab {
        self.next_tab_id += 1;
        let mut tab = Tab::new(self.next_tab_id, path.clone());
        let kind = crate::dirview::resolve_with(&path, &self.view_overrides, &self.prefs.default_view, self.prefs.inherit_view);
        tab.miller = kind == "分栏";
        tab.grid = kind == "缩略图";
        tab.name_only = kind == "仅名称";
        self.size_flags
            .push((tab.id as usize, tab.id, Arc::new(AtomicU64::new(1))));
        // size flag is stored on the side so the worker can be cancelled after the tab moves.
        // The Arc lives in `size_of`.
        let _ = tab.id;
        tab
    }

    fn logic_frame(&mut self, ctx: &Context) {
        self.ctx = ctx.clone();
        if self.prefs.follow_system_theme {
            let wanted = match ctx.system_theme() {
                Some(egui::Theme::Dark) if !self.palette().dark => Some("深色"),
                Some(egui::Theme::Light) if self.palette().dark => Some("浅色"),
                _ => None,
            };
            if let Some(name) = wanted {
                self.theme_name = name.to_string();
                self.dirty = true;
            }
        }
        let style_key = format!(
            "{}|{}|{}|{}|{}|{:?}|{}",
            self.theme_name,
            self.font,
            self.font_size,
            self.density,
            self.prefs.accent,
            self.prefs.scroll_bars,
            self.prefs.animation_secs()
        );
        if self.style_applied != style_key {
            apply_style(ctx, &self.palette(), &self.metrics(), self.font_family(), &self.prefs);
            self.style_applied = style_key;
            #[cfg(windows)]
            {
                self.titlebar_applied = crate::wintitlebar::apply(&self.palette());
            }
        }
        // 启动时窗口可能还没显示，找不到就下一帧再试。
        #[cfg(windows)]
        if !self.titlebar_applied {
            self.titlebar_applied = crate::wintitlebar::apply(&self.palette());
        }
        self.poll();
        self.center_window(ctx);
        self.touch_active_tabs();
        crate::debugkeys::slow_frame();
        let debug = crate::debugkeys::on();
        if debug {
            let raw = ctx.input(|input| crate::debugkeys::describe(&input.events));
            let pane = &self.panes[self.active];
            let tab = &pane.tabs[pane.active_index()];
            crate::debugkeys::log(format!(
                "pass {} in=[{}] focus={:?} te_focused={} field_open={} rename={:?} path_edit={:?} filter={:?}",
                ctx.cumulative_pass_nr(),
                raw,
                ctx.memory(|memory| memory.focused()),
                ctx.text_edit_focused(),
                self.field_open(),
                tab.renaming.as_ref().map(|r| (r.buf.as_str(), r.focus, r.select, r.cursor)),
                tab.path_edit,
                tab.filter,
            ));
        }
        let events = self.collect_keys(ctx);
        if debug {
            let left = ctx.input(|input| crate::debugkeys::describe(&input.events));
            crate::debugkeys::log(format!("  keys→{:?} left_for_ui=[{}]", events, left));
        }
        for event in events {
            self.apply(event);
        }
    }

    fn poll(&mut self) {
        while let Ok(msg) = self.rx.try_recv() {
            self.on_msg(msg);
        }
        self.refresh_volumes();
        self.poll_watch();
    }

    fn poll_watch(&mut self) {
        let path = self.current_path(self.active);
        let same = self.watch.as_ref().is_some_and(|(watched, _)| watched == &path);
        if !same {
            self.watch = crate::watch::DirWatch::open(&path)
                .ok()
                .map(|watch| (path.clone(), watch));
        }
        let changed = self
            .watch
            .as_ref()
            .is_some_and(|(_, watch)| watch.poll_change());
        if changed {
            self.refresh_path(&path);
        }
    }

    fn refresh_volumes(&mut self) {
        let now = Instant::now();
        if self
            .volumes_at
            .is_some_and(|then| now.duration_since(then) < std::time::Duration::from_secs(2))
        {
            return;
        }
        self.volumes_at = Some(now);
        let next = crate::mounts::live_volumes();
        if next != self.volumes {
            self.volumes = next;
            self.ctx.request_repaint();
        }
    }

    fn on_msg(&mut self, msg: Msg) {
        match msg {
            Msg::Listed { pane, tab_id, gen, path, entries } => {
                let mut spawn = false;
                let mut status_err = None;
                let mut applied_select = false;
                let wanted = self.select_after.clone();
                if let Some(tab) = self.tab_mut(pane, tab_id) {
                    if crate::jobs::is_current(gen, tab.list_gen) && tab.path == path {
                        tab.loading = false;
                        match entries {
                            Ok(mut rows) => {
                                let key = tab.sort_key;
                                let asc = tab.sort_asc;
                                model::sort_entries(&mut rows, key, asc);
                                tab.entries = rows;
                                tab.error = None;
                                tab.selected.retain(|path| {
                                    tab.entries.iter().any(|entry| &entry.path == path)
                                });
                                if tab.cursor.as_ref().is_some_and(|cursor| {
                                    !tab.entries.iter().any(|entry| &entry.path == cursor)
                                }) {
                                    tab.cursor = None;
                                }
                                if let Some(path) = tab.reselect.take() {
                                    if tab.entries.iter().any(|entry| entry.path == path) {
                                        tab.selected.clear();
                                        tab.selected.insert(path.clone());
                                        tab.cursor = Some(path);
                                        tab.anchor = tab.cursor.clone();
                                        tab.reveal = true;
                                    }
                                }
                                if let Some((sel_pane, paths)) = &wanted {
                                    let here = paths.iter().any(|item| item.parent() == Some(tab.path.as_path()));
                                    if *sel_pane == pane && here {
                                        let hits: Vec<PathBuf> = paths
                                            .iter()
                                            .filter(|item| tab.entries.iter().any(|entry| &entry.path == *item))
                                            .cloned()
                                            .collect();
                                        if !hits.is_empty() {
                                            tab.selected.clear();
                                            for hit in &hits {
                                                tab.selected.insert(hit.clone());
                                            }
                                            tab.cursor = hits.first().cloned();
                                            tab.anchor = tab.cursor.clone();
                                            tab.reveal = true;
                                        }
                                        applied_select = true;
                                    }
                                }
                                spawn = true;
                            }
                            Err(err) => {
                                tab.entries.clear();
                                tab.error = Some(err.clone());
                                status_err = Some(err);
                            }
                        }
                    }
                }
                if applied_select {
                    self.select_after = None;
                }
                if let Some(err) = status_err {
                    self.set_status(err, true);
                }
                if spawn {
                    self.spawn_sizes(pane, tab_id);
                }
            }
            Msg::Sized { pane, tab_id, gen, path, size, partial } => {
                let Some(flag) = self.size_flag(tab_id) else {
                    return;
                };
                let current = flag.load(Ordering::Relaxed);
                let Some(size) = crate::jobs::take_size(gen, current, size) else {
                    return;
                };
                let Some(tab) = self.tab_mut(pane, tab_id) else {
                    return;
                };
                if let Some(entry) = tab.entries.iter_mut().find(|entry| entry.path == path) {
                    entry.size = Some(size);
                    entry.size_kind = if partial {
                        model::SizeKind::Partial
                    } else {
                        model::SizeKind::Known
                    };
                }
                if tab.sort_key == SortKey::Size {
                    let asc = tab.sort_asc;
                    model::sort_entries(&mut tab.entries, SortKey::Size, asc);
                }
            }
            Msg::ThumbReady { gen, path, bytes } => {
                if gen != self.thumb_gen {
                    return;
                }
                self.thumb_inflight.remove(&path);
                self.thumb_cache.insert(path, bytes);
                if self.thumb_cache.len() > 400 {
                    // 粗暴裁掉一半最老的键（HashMap 无序，仅防无限涨）。
                    let drop: Vec<_> = self.thumb_cache.keys().take(200).cloned().collect();
                    for key in drop {
                        self.thumb_cache.remove(&key);
                    }
                }
            }
            Msg::Op { result, refresh, clear_clip, select, select_pane } => {
                self.busy = false;
                self.conflict_broker.reset();
                self.op_label.clear();
                self.volumes_at = None;
                match result {
                    Ok(message) => {
                        if clear_clip {
                            self.clip = None;
                        }
                        if !select.is_empty() {
                            if let Some(pane) = select_pane {
                                self.select_after = Some((pane, select));
                            }
                        }
                        self.set_status(message, false);
                    }
                    Err(message) => self.set_status(message, true),
                }
                let dirs = refresh;
                for dir in dirs {
                    self.refresh_path(&dir);
                }
            }
            Msg::Previewed { gen, result } => self.finish_preview(gen, result),
            Msg::Network { gen, result, note } => {
                if crate::jobs::is_current(gen, self.net_gen) {
                    self.net_running = false;
                    match result {
                        Ok(found) => {
                            let empty = found
                                .is_empty()
                                .then(|| "没有发现共享。确认对方开了 SMB/SFTP 等服务、防火墙放行".to_string());
                            self.net_error = empty;
                            self.net_note = note;
                            self.net_found = found;
                        }
                        Err(err) => self.net_error = Some(err),
                    }
                }
            }
            Msg::Found { gen, update } => {
                if crate::jobs::is_current(gen, self.search_gen) {
                    match update {
                        SearchUpdate::Batch(hits) => {
                            self.search_hits.extend(hits);
                            self.resort_search();
                        }
                        SearchUpdate::Done(end) => {
                            self.search_running = false;
                            self.search_truncated = end.truncated;
                            self.search_stopped = end.cancelled;
                            self.resort_search();
                            let n = self.search_hits.len();
                            let text = if end.cancelled {
                                format!("搜索已停止，找到 {n} 项")
                            } else if end.truncated {
                                format!("找到 {n} 项（已到上限，结果可能不全）")
                            } else {
                                format!("找到 {n} 项")
                            };
                            self.set_status(text, false);
                        }
                        SearchUpdate::Failed(err) => {
                            self.search_running = false;
                            self.search_hits.clear();
                            self.search_error = Some(err);
                        }
                    }
                }
            }
        }
    }

    fn collect_keys(&self, ctx: &Context) -> Vec<Ev> {
        let mut events = Vec::new();
        // 有下拉、右键菜单之类的弹出层开着时，Esc 只关弹出层，并吃掉这次按键，
        // 不再触发清除选择、关预览、关对话框等别的 Esc 动作。
        if close_popups_on_escape(ctx) {
            return events;
        }
        if self.confirm.is_some() {
            ctx.input_mut(|input| {
                if input.consume_key(Modifiers::NONE, Key::Escape) {
                    events.push(Ev::CancelDelete);
                } else if input.consume_key(Modifiers::NONE, Key::Enter) {
                    events.push(Ev::DoDelete);
                }
            });
            return events;
        }
        if self.show_notices {
            let mut close = false;
            ctx.input_mut(|input| close = input.consume_key(Modifiers::NONE, Key::Escape));
            if close {
                events.push(Ev::ToggleNotices);
                return events;
            }
        }
        if self.show_settings {
            ctx.input_mut(|input| {
                if input.consume_key(Modifiers::NONE, Key::Escape) {
                    events.push(Ev::Settings(crate::settings::Gesture::Escape));
                }
            });
            return events;
        }
        if self.show_custom_view {
            ctx.input_mut(|input| {
                if input.consume_key(Modifiers::NONE, Key::Escape) {
                    events.push(Ev::CloseCustomView);
                }
            });
            return events;
        }
        if self.show_convert {
            ctx.input_mut(|input| {
                if input.consume_key(Modifiers::NONE, Key::Escape) {
                    events.push(Ev::CloseConvert);
                }
            });
            return events;
        }
        if self.show_open_with {
            ctx.input_mut(|input| {
                if input.consume_key(Modifiers::NONE, Key::Escape) {
                    events.push(Ev::CloseOpenWith);
                }
            });
            return events;
        }
        if self.show_workspace {
            ctx.input_mut(|input| {
                if input.consume_key(Modifiers::NONE, Key::Escape) {
                    events.push(Ev::CloseWorkspace);
                }
            });
            return events;
        }
        if self.show_storage {
            ctx.input_mut(|input| {
                if input.consume_key(Modifiers::NONE, Key::Escape) {
                    events.push(Ev::CloseStorage);
                }
            });
            return events;
        }
        if self.show_download {
            ctx.input_mut(|input| {
                if input.consume_key(Modifiers::NONE, Key::Escape) {
                    events.push(Ev::CloseDownload);
                }
            });
            return events;
        }
        if self.show_script {
            ctx.input_mut(|input| {
                if input.consume_key(Modifiers::NONE, Key::Escape) {
                    events.push(Ev::CloseScript);
                }
            });
            return events;
        }
        if self.show_templates {
            ctx.input_mut(|input| {
                if input.consume_key(Modifiers::NONE, Key::Escape) {
                    events.push(Ev::CloseTemplates);
                }
            });
            return events;
        }
        if self.show_batch {
            ctx.input_mut(|input| {
                if input.consume_key(Modifiers::NONE, Key::Escape) {
                    events.push(Ev::CloseBatch);
                }
            });
            return events;
        }
        if self.show_search {
            ctx.input_mut(|input| {
                if input.consume_key(Modifiers::NONE, Key::Escape) {
                    events.push(Ev::CloseSearch);
                }
            });
            return events;
        }
        if self.show_help {
            ctx.input_mut(|input| {
                if input.consume_key(Modifiers::NONE, Key::Escape)
                    || input.consume_key(Modifiers::NONE, Key::F1)
                {
                    events.push(Ev::CloseHelp);
                }
            });
            return events;
        }
        // 有输入框拿着键盘，或者刚打开、这一帧就要拿焦点的输入框（路径栏、重命名），
        // 键都归它：文字、Ctrl+A/C/X/V/Z、退格、Delete、Home/End、方向键一律不进列表。
        // 判断依据是程序自己的状态，不是 egui 当下的焦点：egui 在 Esc 那一帧、输入框某帧没画出来时
        // 都会先把焦点清掉，那时如果按焦点判断，键就会漏进列表快捷键和打字筛选。
        // 输入框这一帧没拿到的字由 `settle_typing` 在画完界面后补进去。
        if ctx.text_edit_focused() || self.field_open() {
            return events;
        }

        let pane = self.active;
        let filter_empty = self.panes[pane].tabs[self.panes[pane].active_index()]
            .filter
            .is_empty();
        // 同一帧里先按了打开输入框的键（F2、Ctrl+L、Ctrl+Shift+N……）又接着打字时，
        // 后面的键属于新输入框，先拿出来，不让下面的快捷键和「打字筛选」看到。
        let (mut tail, opener) = ctx.input_mut(split_at_text_opener);
        ctx.input_mut(|input| {
            if self.show_preview && input.consume_key(Modifiers::NONE, Key::Escape) {
                events.push(Ev::ClosePreview);
            }
            if self.prefs.space_preview && input.consume_key(Modifiers::NONE, Key::Space) {
                events.push(Ev::TogglePreview);
            }
            if input.consume_key(Modifiers::NONE, Key::F1) {
                events.push(Ev::ToggleHelp);
            }
            if input.consume_key(Modifiers::NONE, Key::F5) {
                events.push(Ev::Refresh(pane));
            }
            if input.consume_key(Modifiers::NONE, Key::F7) {
                events.push(Ev::ToggleColumns);
            }
            if input.consume_key(Modifiers::NONE, Key::F8) {
                events.push(Ev::ToggleSinglePane);
            }
            if input.consume_key(Modifiers::NONE, Key::F9) {
                events.push(Ev::ToggleSidebar);
            }
            if input.consume_key(Modifiers::COMMAND, Key::F) {
                events.push(Ev::OpenSearch);
            }
            if input.consume_key(Modifiers::NONE, Key::F6) {
                events.push(Ev::FocusOther);
            }
            if input.consume_key(Modifiers::NONE, Key::F2) {
                events.push(Ev::BeginRename(pane));
            }
            if input.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::N) {
                events.push(Ev::NewFolder(pane));
            }
            if input.consume_key(Modifiers::COMMAND | Modifiers::ALT, Key::N) {
                events.push(Ev::NewFile(pane));
            }
            if input.consume_key(Modifiers::COMMAND, Key::Z) {
                events.push(Ev::Undo);
            }
            if input.consume_key(Modifiers::COMMAND, Key::D) {
                events.push(Ev::Duplicate(pane));
            }
            if input.consume_key(Modifiers::NONE, Key::F4) {
                events.push(Ev::OpenTerminal(pane));
            }
            if input.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::T) {
                events.push(Ev::RestoreTab(pane));
            } else if input.consume_key(Modifiers::COMMAND, Key::T) {
                events.push(Ev::NewTab { pane, path: None });
            }
            if input.consume_key(Modifiers::COMMAND, Key::W) {
                events.push(Ev::CloseTab {
                    pane,
                    index: self.panes[pane].active_index(),
                });
            }
            if input.consume_key(Modifiers::COMMAND, Key::H) {
                events.push(Ev::ToggleHidden);
            }
            if input.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::A) {
                events.push(Ev::InvertSelection);
            } else if input.consume_key(Modifiers::COMMAND, Key::A) {
                events.push(Ev::SelectAll);
            }
            if input.consume_key(Modifiers::COMMAND, Key::L)
                || input.consume_key(Modifiers::ALT, Key::D)
            {
                events.push(Ev::BeginPathEdit(pane));
            }
            if input.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::C) {
                events.push(Ev::CopyPath(pane));
            }
            if input.consume_key(Modifiers::COMMAND, Key::I) {
                events.push(Ev::ShowDetails(pane));
            }
            if input.consume_key(Modifiers::ALT, Key::C) {
                events.push(Ev::CopyToOther(pane));
            }
            if input.consume_key(Modifiers::ALT, Key::M) {
                events.push(Ev::MoveToOther(pane));
            }
            if input.consume_key(Modifiers::ALT, Key::ArrowLeft) {
                events.push(Ev::Back(pane));
            }
            if input.consume_key(Modifiers::ALT, Key::ArrowRight) {
                events.push(Ev::Forward(pane));
            }
            if input.consume_key(Modifiers::ALT, Key::ArrowUp) {
                events.push(Ev::Parent(pane));
            }
            if input.consume_key(Modifiers::SHIFT, Key::Delete) {
                events.push(Ev::AskDelete(pane));
            } else if input.consume_key(Modifiers::NONE, Key::Delete) {
                events.push(Ev::Trash(pane));
            }
            if input.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Enter) {
                events.push(Ev::OpenOtherNewTab(pane));
            } else if input.consume_key(Modifiers::COMMAND, Key::Enter) {
                events.push(Ev::OpenOther(pane));
            } else if input.consume_key(Modifiers::NONE, Key::Enter) {
                events.push(Ev::OpenSelection(pane));
            }
            if input.consume_key(Modifiers::NONE, Key::Backspace) {
                if filter_empty {
                    events.push(Ev::Parent(pane));
                } else {
                    events.push(Ev::FilterPop);
                }
            }
            if input.consume_key(Modifiers::NONE, Key::Escape) {
                if filter_empty {
                    events.push(Ev::ClearSelection(pane));
                } else {
                    events.push(Ev::ClearFilter);
                }
            }
            use model::CursorMode::{Extend, FocusOnly, Select};
            for (key, delta) in [(Key::ArrowDown, 1), (Key::ArrowUp, -1)] {
                if input.consume_key(Modifiers::SHIFT, key) {
                    events.push(Ev::MoveCursor { delta, mode: Extend });
                } else if input.consume_key(Modifiers::COMMAND, key) {
                    events.push(Ev::MoveCursor { delta, mode: FocusOnly });
                } else if input.consume_key(Modifiers::NONE, key) {
                    events.push(Ev::MoveCursor { delta, mode: Select });
                }
            }
            for (key, end) in [(Key::Home, false), (Key::End, true)] {
                if input.consume_key(Modifiers::SHIFT, key) {
                    events.push(Ev::CursorTo { end, mode: Extend });
                } else if input.consume_key(Modifiers::COMMAND, key) {
                    events.push(Ev::CursorTo { end, mode: FocusOnly });
                } else if input.consume_key(Modifiers::NONE, key) {
                    events.push(Ev::CursorTo { end, mode: Select });
                }
            }
            if input.consume_key(Modifiers::COMMAND, Key::Space) {
                events.push(Ev::ToggleFocused);
            }
            if input.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Tab) {
                let len = self.panes[pane].tabs.len();
                let index = (self.panes[pane].active_index() + len - 1) % len;
                events.push(Ev::SelectTab { pane, index });
            } else if input.consume_key(Modifiers::COMMAND, Key::Tab) {
                events.push(Ev::SelectTab {
                    pane,
                    index: (self.panes[pane].active_index() + 1) % self.panes[pane].tabs.len(),
                });
            }
            for event in &input.events {
                match event {
                    Event::Copy => events.push(Ev::CopySel(pane)),
                    Event::Cut => events.push(Ev::CutSel(pane)),
                    Event::Paste(text) => events.push(Ev::Paste {
                        pane,
                        text: text.clone(),
                    }),
                    Event::Text(text)
                        if text != " " && !text.chars().any(|ch| ch.is_control()) =>
                    {
                        events.push(Ev::TypeAhead(text.clone()));
                    }
                    _ => {}
                }
            }
        });
        if opener == Some(TextOpener::Rename) {
            // 重命名框可能要等列表刷新后才画出来（新建文件夹），字先收进缓冲区。
            tail.retain(|event| match event {
                Event::Text(text) if typable(text) => {
                    events.push(Ev::RenameTyped(pane, text.clone()));
                    false
                }
                _ => true,
            });
        }
        if !tail.is_empty() {
            ctx.input_mut(|input| input.events.extend(tail));
        }
        events
    }

    /// 有没有哪一栏开着重命名框或路径栏。开着时键盘归它，列表快捷键和打字筛选都不碰。
    fn field_open(&self) -> bool {
        self.panes.iter().any(|pane| {
            let tab = &pane.tabs[pane.active_index()];
            tab.renaming.is_some() || tab.path_edit.is_some()
        })
    }

    /// 画界面之前调用：清掉上一帧记下的输入框状态。
    pub(crate) fn begin_fields(&mut self) {
        self.field_seen = vec![FieldSeen::default(); self.panes.len()];
    }

    /// 画完界面、界面事件也处理完之后调用，把这一帧没人接住的字送到该去的地方：
    /// - 重命名框 / 路径栏开着，但这一帧没拿着焦点（刚由按钮打开、还没画出来、
    ///   被滚出可见区、焦点被 egui 临时清掉……）：字按顺序收进它的缓冲区，回车 / Esc 也照办，
    ///   并在下一帧重新给它焦点，光标放在字后面。
    /// - 否则才是打字筛选。
    pub(crate) fn settle_typing(&mut self, ctx: &Context) {
        let pending = std::mem::take(&mut self.pending_filter);
        let mut claimed = false;
        for pane in 0..self.panes.len() {
            let seen = self.field_seen.get(pane).copied().unwrap_or_default();
            let index = self.panes[pane].active_index();
            if self.panes[pane].tabs[index].renaming.is_some() && !seen.rename_live {
                claimed = true;
                let mut typed = String::new();
                let mut finish = None;
                ctx.input_mut(|input| take_field_keys(input, &mut typed, &mut finish));
                if let Some(state) = &mut self.panes[pane].tabs[index].renaming {
                    if !typed.is_empty() {
                        state.type_text(&typed);
                        state.focus = true;
                    }
                }
                match finish {
                    Some(Key::Enter) => self.commit_rename(pane),
                    Some(_) => self.panes[pane].tabs[index].renaming = None,
                    None => {}
                }
            } else if self.panes[pane].tabs[index].path_edit.is_some() && !seen.path_live {
                claimed = true;
                let mut typed = String::new();
                let mut finish = None;
                ctx.input_mut(|input| take_field_keys(input, &mut typed, &mut finish));
                let tab = &mut self.panes[pane].tabs[index];
                if let Some(text) = &mut tab.path_edit {
                    if !typed.is_empty() {
                        text.push_str(&typed);
                        tab.path_focus = true;
                    }
                }
                match finish {
                    Some(Key::Enter) => self.commit_path(pane),
                    Some(_) => {
                        let tab = &mut self.panes[pane].tabs[index];
                        tab.path_edit = None;
                        tab.path_focus = false;
                    }
                    None => {}
                }
            }
        }
        if claimed || self.field_open() {
            if crate::debugkeys::on() && !pending.is_empty() {
                crate::debugkeys::log(format!("  settle: filter text {pending:?} handed to the open field"));
            }
            return;
        }
        if !pending.is_empty() && !ctx.text_edit_focused() {
            self.active_tab_mut(self.active).filter.push_str(&pending);
            ctx.request_repaint();
        }
    }

    pub(crate) fn apply(&mut self, event: Ev) {
        if self.busy && blocks_when_busy(&event) {
            self.set_status("有文件操作还在进行", true);
            return;
        }
        match event {
            Ev::Activate(pane) => self.active = pane,
            Ev::SelectTab { pane, index } => {
                if index < self.panes[pane].tabs.len() {
                    self.panes[pane].active = index;
                    self.active = pane;
                    self.dirty = true;
                }
            }
            Ev::CloseTab { pane, index } => self.close_tab(pane, index),
            Ev::NewTab { pane, path } => {
                let path = path.unwrap_or_else(|| self.current_path(pane));
                self.open_new_tab(pane, path, None);
            }
            Ev::Go { pane, path } => {
                self.active = pane;
                self.go(pane, path);
            }
            Ev::Back(pane) => self.history(pane, true),
            Ev::Forward(pane) => self.history(pane, false),
            Ev::Parent(pane) => {
                let current = self.current_path(pane);
                if let Some((parent, child)) = crate::miller::up_reselect(&current) {
                    self.go_reselect(pane, parent, Some(child));
                }
            }
            Ev::ToggleStripCollapse(pane) => {
                let tab = self.active_tab_mut(pane);
                tab.strip_collapsed = !tab.strip_collapsed;
                self.dirty = true;
                self.persist();
            }
            Ev::ToggleMiller(pane) => {
                let path = self.current_path(pane);
                let current = {
                    let tab = self.active_tab_mut(pane);
                    if tab.miller {
                        "分栏"
                    } else if tab.grid {
                        "缩略图"
                    } else if tab.name_only {
                        "仅名称"
                    } else {
                        "列表"
                    }
                };
                let next = crate::dirview::cycle_kind(current);
                {
                    let tab = self.active_tab_mut(pane);
                    tab.miller = next == "分栏";
                    tab.grid = next == "缩略图";
                    tab.name_only = next == "仅名称";
                }
                crate::dirview::set_override(&mut self.view_overrides, path, next);
                self.dirty = true;
                self.persist();
            }
            Ev::OpenEntry { pane, path } => self.open_path(pane, path),
            Ev::MakeLinks { pane, hard } => self.make_links(pane, hard),
            Ev::Eject(mount) => self.eject(mount),
            Ev::SyncDialogBookmarks(add) => self.sync_dialog_bookmarks(add),
            Ev::CopyDirForDialog => {
                let dir = self.current_path(self.active);
                self.ctx.copy_text(dir.display().to_string());
                self.set_status("已复制当前目录。在打开/保存对话框里按 Ctrl+L 粘贴，再回车", false);
            }
            Ev::OpenNetwork => {
                self.show_network = true;
                if !self.net_running && self.net_found.is_empty() {
                    self.scan_network();
                }
            }
            Ev::ScanNetwork => self.scan_network(),
            Ev::CancelNetwork => self.cancel_network(),
            Ev::CloseNetwork => {
                self.cancel_network();
                self.show_network = false;
            }
            Ev::OpenUri(uri) => {
                if let Err(err) = open_file(Path::new(&uri)) {
                    self.set_status(err, true);
                } else {
                    self.set_status(format!("已交给系统打开 {uri}"), false);
                }
            }
            Ev::ToggleSinglePane => {
                self.single_pane = !self.single_pane;
                self.dirty = true;
                let text = if self.single_pane { "已折成单栏，F6 切到另一栏" } else { "已恢复双栏" };
                self.set_status(text, false);
            }
            Ev::ToggleSidebar => {
                self.hide_sidebar = !self.hide_sidebar;
                self.dirty = true;
            }
            Ev::OpenLinkTarget { pane, path, new_tab } => match crate::links::link_target(&path) {
                Ok(target) => {
                    let (dir, reselect) = crate::links::open_plan(&target);
                    if new_tab {
                        self.open_new_tab(pane, dir, reselect);
                    } else {
                        self.go_reselect(pane, dir, reselect);
                    }
                }
                Err(err) => self.set_status(err, true),
            },
            Ev::OpenSelection(pane) => self.open_selection(pane),
            Ev::ToggleFav(path) => self.toggle_fav(path),
            Ev::FavNudge { path, up } => {
                crate::fav::nudge(&mut self.favorites, &path, up);
                self.dirty = true;
                self.persist();
            }
            Ev::FavGroup { path, group } => {
                crate::fav::set_group(&mut self.favorites, &path, group);
                self.dirty = true;
                self.persist();
            }
            Ev::FavMove { path, target, after } => {
                crate::fav::move_to(&mut self.favorites, &path, &target, after);
                self.dirty = true;
                self.persist();
            }
            Ev::RenameFavGroup { old, new } => {
                match crate::fav::validate_group_name(&self.favorites, &old, &new) {
                    Ok(name) => {
                        crate::fav::rename_group(&mut self.favorites, &old, &name);
                        let id = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map(|elapsed| elapsed.as_nanos() as u64)
                            .unwrap_or(0);
                        self.group_renames.push(crate::fav::GroupRename { id, from: old, to: name.clone() });
                        self.dirty = true;
                        self.persist();
                        self.set_status(format!("分组已改名为「{name}」"), false);
                    }
                    Err(err) => self.set_status(err, true),
                }
            }
            Ev::SidebarMove { key, target, after } => {
                let order = crate::sidebar::move_section(&self.sidebar_order, &key, &target, after);
                if order != self.sidebar_order {
                    self.sidebar_order = order;
                    self.dirty = true;
                    self.persist();
                }
            }
            Ev::RemoveFav(path) => {
                self.favorites.retain(|favorite| favorite.path != path);
                self.dirty = true;
                self.persist();
            }
            Ev::BeginPathEdit(pane) => {
                let tab = self.active_tab_mut(pane);
                tab.path_edit = Some(tab.path.display().to_string());
                tab.path_focus = true;
                tab.renaming = None;
                self.path_clip_text = crate::sysclip::read_text().ok();
            }
            Ev::CommitPath(pane) => self.commit_path(pane),
            Ev::PasteAndOpen { pane, new_tab } => self.paste_and_open(pane, new_tab),
            Ev::CancelPathEdit(pane) => {
                let tab = self.active_tab_mut(pane);
                tab.path_edit = None;
                tab.path_focus = false;
            }
            Ev::Refresh(pane) => {
                self.strip_cache.clear();
                let index = self.panes[pane].active_index();
                self.start_list(pane, index, false);
            }
            Ev::NewFolder(pane) => self.new_folder(pane),
            Ev::NewFile(pane) => self.new_file(pane),
            Ev::BeginRename(pane) => self.begin_rename(pane),
            Ev::CommitRename(pane) => self.commit_rename(pane),
            Ev::RenameTyped(pane, text) => {
                if let Some(state) = &mut self.active_tab_mut(pane).renaming {
                    state.type_text(&text);
                }
            }
            Ev::CancelRename(pane) => {
                self.active_tab_mut(pane).renaming = None;
            }
            Ev::Trash(pane) => self.trash(pane),
            Ev::AskDelete(pane) => {
                let paths = self.selection(pane);
                if paths.is_empty() {
                    self.set_status("没有选中文件", true);
                } else {
                    self.confirm = Some(paths);
                }
            }
            Ev::DoDelete => self.delete_confirmed(),
            Ev::CancelDelete => self.confirm = None,
            Ev::CopyToOther(pane) => self.transfer_other(pane, false),
            Ev::MoveToOther(pane) => self.transfer_other(pane, true),
            Ev::CopySel(pane) => self.set_clip(pane, false),
            Ev::CutSel(pane) => self.set_clip(pane, true),
            Ev::Paste { pane, text } => self.paste(pane, text),
            Ev::CopyPath(pane) => self.copy_path(pane, crate::pathcopy::Format::Plain, false),
            Ev::CopyPathAs { pane, style, current } => self.copy_path(pane, style, current),
            Ev::ShowDetails(pane) => self.show_details(pane),
            Ev::CloseDetails => self.details = None,
            Ev::SetTabAlias { pane, index, alias } => {
                if let Some(tab) = self.panes[pane].tabs.get_mut(index) {
                    tab.alias = alias;
                    self.dirty = true;
                }
            }
            Ev::TabDrop { from_pane, from, to_pane, slot, copy } => {
                self.drop_tab(from_pane, from, to_pane, slot, copy)
            }
            Ev::ClearRecent => {
                self.recent.clear();
                self.dirty = true;
                self.set_status("最近位置已清除", false);
            }
            Ev::SetRecentLimit(limit) => {
                self.recent_limit = limit;
                self.recent.truncate(limit);
                self.dirty = true;
            }
            Ev::ToggleHidden => {
                self.show_hidden = !self.show_hidden;
                self.dirty = true;
                self.persist();
                for pane in 0..2 {
                    let count = self.panes[pane].tabs.len();
                    for index in 0..count {
                        self.start_list(pane, index, false);
                    }
                }
            }
            Ev::SetTheme(name) => {
                self.theme_name = name;
                self.dirty = true;
                self.persist();
            }
            Ev::SetFont(name) => {
                self.font = name;
                self.dirty = true;
                self.persist();
            }
            Ev::SetFontSize(size) => {
                self.font_size = size;
                self.dirty = true;
                self.persist();
            }
            Ev::SetDensity(name) => {
                self.density = name;
                self.dirty = true;
                self.persist();
            }
            Ev::ToggleHelp => self.show_help = !self.show_help,
            Ev::CloseHelp => self.show_help = false,
            Ev::Settings(gesture) => {
                self.show_settings = crate::settings::next_open(self.show_settings, gesture);
            }
            Ev::OpenSettings(section) => {
                (self.show_settings, self.settings_section) =
                    crate::settings::open_at(self.show_settings, self.settings_section, section);
                self.settings_jump += 1;
            }
            Ev::OpenSearch => self.open_search(self.active),
            Ev::OpenSearchIn(pane) => self.open_search(pane),
            Ev::StopSearch => {
                self.search_cancel.store(true, Ordering::Relaxed);
            }
            Ev::SearchSort(col) => {
                let (current, asc) = self.search_sort;
                self.search_sort = if current == col {
                    (col, !asc)
                } else {
                    // 时间默认先看最近的，大小默认先看最大的。
                    let asc = !matches!(col, crate::search::SortCol::Modified | crate::search::SortCol::Size);
                    (col, asc)
                };
                self.resort_search();
            }
            Ev::SearchSelect(path) => self.search_selected = Some(path),
            Ev::OpenSearchHit(path) => self.open_search_hit(path),
            Ev::LocateSearchHit(path) => self.locate_search_hit(path),
            Ev::StartSearch(pattern) => self.start_search(pattern),
            Ev::SetSearchQuery(text) => self.search_query = text,
            Ev::SearchFocusTaken => self.search_focus = false,
            Ev::CloseSearch => {
                self.search_cancel.store(true, Ordering::Relaxed);
                self.search_running = false;
                self.show_search = false;
            }
            Ev::Reveal(path) => self.reveal(path),
            Ev::TypeAhead(text) => self.pending_filter.push_str(&text),
            Ev::FilterPop => {
                let tab = self.active_tab_mut(self.active);
                tab.filter.pop();
            }
            Ev::ClearFilter => {
                let tab = self.active_tab_mut(self.active);
                tab.filter.clear();
                tab.renaming = None;
                tab.path_edit = None;
            }
            Ev::MoveCursor { delta, mode } => {
                self.move_cursor(delta, mode);
                if self.show_preview {
                    self.start_preview();
                }
            }
            Ev::CursorTo { end, mode } => self.cursor_to(end, mode),
            Ev::ToggleFocused => {
                let tab = self.active_tab_mut(self.active);
                let cursor = tab.cursor.clone();
                model::toggle_focused(&mut tab.selected, &mut tab.anchor, cursor.as_ref());
            }
            Ev::SelectAll => self.select_all(),
            Ev::InvertSelection => self.invert_selection(),
            Ev::NewFolderFromSelection(pane) => self.new_folder_from_selection(pane),
            Ev::OpenOtherNewTab(pane) => self.open_other_new_tab(pane),
            Ev::ClearSelection(pane) => {
                let tab = self.active_tab_mut(pane);
                tab.selected.clear();
                tab.cursor = None;
                tab.anchor = None;
            }
            Ev::ClickRow { pane, vis_index, mods } => {
                self.click_row(pane, vis_index, mods);
                if self.show_preview {
                    self.start_preview();
                }
            }
            Ev::Drop { paths, dest, copy } => self.drop_paths(paths, dest, copy),
            Ev::CancelOp => {
                self.op_cancel.store(true, Ordering::Relaxed);
                self.conflict_broker.cancel();
                self.set_status("正在取消…", false);
            }
            Ev::ConflictReply { choice, apply_all } => {
                self.conflict_broker.reply(choice, apply_all);
            }
            Ev::SetConflictApplyAll(value) => {
                self.conflict_apply_all = value;
            }
            Ev::DragOffer(paths) => {
                self.drag_paths = Some(paths);
                if self.drag_xid.is_none() {
                    self.drag_xid = crate::sysdrag::top_level_at_pointer();
                }
            }
            Ev::DragOutside(paths) => match crate::sysdrag::drag(&paths, self.drag_xid) {
                Ok(crate::sysdrag::DragEnd::Returned) => {}
                Ok(crate::sysdrag::DragEnd::Dropped) => {
                    self.drag_paths = None;
                    self.drag_xid = None;
                    self.set_status("已把文件交给目标程序", false);
                }
                Ok(crate::sysdrag::DragEnd::Cancelled) => {
                    self.drag_paths = None;
                    self.drag_xid = None;
                }
                Err(err) => {
                    self.drag_paths = None;
                    self.drag_xid = None;
                    self.set_status(err, true);
                }
            },
            Ev::DragClear => {
                self.drag_paths = None;
                self.drag_xid = None;
            }
            Ev::FocusOther => self.active = 1 - self.active,
            Ev::OpenOther(pane) => self.open_other(pane),
            Ev::OpenTerminal(pane) => match open_terminal(&self.current_path(pane), &self.prefs.terminal) {
                Ok(()) => self.set_status("已打开终端", false),
                Err(err) => self.set_status(err, true),
            },
            Ev::Duplicate(pane) => self.duplicate(pane),
            Ev::CloseOtherTabs { pane, index } => self.close_other_tabs(pane, index),
            Ev::CloseStaleTabs(pane) => self.close_stale_tabs(pane),
            Ev::RestoreTab(pane) => self.restore_tab(pane),
            Ev::TogglePreviewDock => {
                self.preview_docked = !self.preview_docked;
            }
            Ev::RequestThumb(path) => self.request_thumb(path),
            Ev::TogglePreview => {
                if self.show_preview {
                    self.close_preview();
                } else {
                    self.start_preview();
                }
            }
            Ev::ClosePreview => self.close_preview(),
            Ev::ToggleColumns => {
                self.hide_columns = crate::columns::f7(self.hide_columns);
            }
            Ev::OpenBatch => self.open_batch(),
            Ev::SetBatchRule(rule) => {
                self.batch_rule = rule;
                self.refresh_batch();
            }
            Ev::ApplyBatch => self.apply_batch(),
            Ev::CloseBatch => self.show_batch = false,
            Ev::NewNote => self.new_note(),
            Ev::ToggleNote(path) => self.toggle_note(path),
            Ev::OpenTemplates => {
                let dir = crate::templates::user_dir();
                let _ = std::fs::create_dir_all(&dir);
                self.template_files = crate::templates::list_templates(&dir);
                self.show_templates = true;
            }
            Ev::CloseTemplates => self.show_templates = false,
            Ev::NewFromTemplate(path) => self.new_from_template(path),
            Ev::Undo => self.undo_last(),
            Ev::CompressSelection(format) => self.pack_selection(format),
            Ev::ExtractSelection => self.extract_selection(),
            Ev::PeekArchive => self.peek_archive(),
            Ev::CloseArchive => {
                self.show_archive = false;
                self.archive_listing = None;
            }
            Ev::OpenScript => self.show_script = true,
            Ev::SetScriptProgram(text) => self.script_program = text,
            Ev::RunScript => self.run_script(),
            Ev::CloseScript => self.show_script = false,
            Ev::OpenDownload => self.show_download = true,
            Ev::SetDownloadUrl(text) => self.download_url = text,
            Ev::SetDownloadCommand(text) => {
                self.download_command = text;
                self.dirty = true;
                self.persist();
            }
            Ev::StartDownload => self.start_download(),
            Ev::CloseDownload => self.show_download = false,
            Ev::OpenStorage => self.show_storage = true,
            Ev::SetPhonePath(text) => {
                self.phone_path = text;
                self.dirty = true;
                self.persist();
            }
            Ev::SetCloudPath(text) => {
                self.cloud_path = text;
                self.dirty = true;
                self.persist();
            }
            Ev::OpenPhone => self.open_storage("手机", &self.phone_path.clone()),
            Ev::OpenCloud => self.open_storage("云存储", &self.cloud_path.clone()),
            Ev::CloseStorage => self.show_storage = false,
            Ev::SetTag { path, color } => match crate::tags::set_tag(&mut self.tags, path, &color) {
                Ok(()) => {
                    self.dirty = true;
                    self.persist();
                    self.set_status(format!("已标为{color}"), false);
                }
                Err(err) => self.set_status(err, true),
            },
            Ev::ClearTag(path) => {
                crate::tags::clear_tag(&mut self.tags, &path);
                self.dirty = true;
                self.persist();
                self.set_status("已清除颜色", false);
            }
            Ev::ShowTagged(color) => {
                self.search_cancel.store(true, Ordering::Relaxed);
                self.search_gen = self.search_gen.wrapping_add(1);
                self.search_running = false;
                self.search_truncated = false;
                self.search_stopped = false;
                self.search_tagged = true;
                self.search_selected = None;
                if !self.show_search {
                    self.search_pane = self.active;
                    self.search_root = self.current_path(self.active);
                }
                self.search_hits = crate::tags::files_with(&self.tags, &color)
                    .into_iter()
                    .map(crate::search::Hit::from_path)
                    .collect();
                self.resort_search();
                self.search_error = None;
                self.show_search = true;
                self.search_query = format!("颜色:{color}");
            }
            Ev::OpenWorkspace => {
                let dir = crate::workspace::user_dir();
                let _ = std::fs::create_dir_all(&dir);
                self.workspace_names = crate::workspace::list_names(&dir);
                self.show_workspace = true;
            }
            Ev::SetWorkspaceName(name) => self.workspace_name = name,
            Ev::SaveWorkspace => self.save_workspace(),
            Ev::LoadWorkspace(name) => self.load_workspace(name),
            Ev::NewWindow => self.open_new_window(),
            Ev::ResetWindow => self.reset_window = 30,
            Ev::ToggleNotices => {
                self.show_notices = !self.show_notices;
                self.notices.unread_errors = 0;
            }
            Ev::ClearNotices => self.notices.clear(),
            Ev::SendToTarget { pane, dest, do_move } => {
                if dest.is_dir() {
                    let label = if do_move { "正在移动到最近目标…" } else { "正在复制到最近目标…" };
                    self.transfer_to(pane, dest, do_move, label);
                } else {
                    self.recent_targets.retain(|item| item != &dest);
                    self.dirty = true;
                    self.set_status(format!("目标已不存在，已从最近目标里移除：{}", dest.display()), true);
                }
            }
            Ev::ClearRecentTargets => {
                self.recent_targets.clear();
                self.dirty = true;
                self.set_status("已清除最近目标", false);
            }
            Ev::SetShowToolbar(on) => {
                self.show_toolbar = on;
                self.dirty = true;
            }
            Ev::SetLayout(prefs) => {
                self.layout = prefs.sanitized();
                self.dirty = true;
            }
            Ev::NewFavGroup { name, path } => self.new_fav_group(name, path),
            Ev::SetPrefs(prefs) => self.set_prefs(*prefs),

            Ev::SetFields(fields) => self.set_fields(fields),
            Ev::SetCloseWindowOnLastTab(on) => {
                self.close_window_on_last_tab = on;
                self.dirty = true;
            }
            Ev::CloseWorkspace => self.show_workspace = false,
            Ev::OpenConvert(path) => {
                let name = path
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default();
                self.convert_name = crate::convert::dest_name(&name, "jpg").unwrap_or(name);
                self.convert_src = Some(path);
                self.show_convert = true;
            }
            Ev::SetImageTool(text) => {
                self.image_tool = text;
                self.dirty = true;
                self.persist();
            }
            Ev::SetConvertName(text) => self.convert_name = text,
            Ev::RunConvert => self.run_convert(),
            Ev::CloseConvert => {
                self.show_convert = false;
                self.convert_src = None;
            }
            Ev::OpenWithPicker(path) => {
                let mime = crate::openwith::mime_for(&path);
                self.open_with_apps = crate::openwith::apps_for_mime(&mime);
                self.open_with_mime = mime;
                self.open_with_path = Some(path);
                self.show_open_with = true;
            }
            Ev::CloseOpenWith => {
                self.show_open_with = false;
                self.open_with_path = None;
                self.open_with_apps.clear();
                self.open_with_mime.clear();
            }
            Ev::LaunchOpenWith(id) => {
                if let Some(path) = self.open_with_path.clone() {
                    if let Some(app) = self.open_with_apps.iter().find(|a| a.id == id).cloned() {
                        match crate::openwith::launch(&app, &path) {
                            Ok(()) => {
                                self.set_status(format!("已用 {} 打开", app.name), false);
                                self.show_open_with = false;
                                self.open_with_path = None;
                            }
                            Err(err) => self.set_status(err, true),
                        }
                    }
                }
            }
            Ev::LaunchOpenWithDefault => {
                if let Some(path) = self.open_with_path.clone() {
                    match crate::openwith::launch_default(&path) {
                        Ok(()) => {
                            self.set_status("已用默认应用打开", false);
                            self.show_open_with = false;
                            self.open_with_path = None;
                        }
                        Err(err) => self.set_status(err, true),
                    }
                }
            }
            Ev::OpenCustomView => {
                if !self.show_custom_view {
                    self.custom_columns = crate::columns::labels(&self.fields()).join(",");
                }
                self.show_custom_view = true;
            }
            Ev::SetCustomName(text) => self.custom_name = text,
            Ev::SetCustomColumns(text) => self.custom_columns = text,
            Ev::SaveCustomView => self.save_custom_view(),
            Ev::UseCustomView(name) => {
                self.active_view = name;
                self.dirty = true;
                self.persist();
                self.show_custom_view = false;
            }
            Ev::ClearCustomView => {
                self.active_view.clear();
                self.dirty = true;
                self.persist();
            }
            Ev::CloseCustomView => self.show_custom_view = false,
        }
    }

    /// 当前生效的列表字段：用着自定义视图就是视图里的列，否则是设置里的列表字段。
    pub(crate) fn fields(&self) -> Vec<crate::columns::Field> {
        self.custom_views
            .iter()
            .find(|view| view.name == self.active_view)
            .map(crate::customview::fields)
            .unwrap_or_else(|| self.list_fields.clone())
    }

    fn set_fields(&mut self, fields: Vec<crate::columns::Field>) {
        use crate::columns::Field;
        let fields = crate::columns::parse(&crate::columns::labels(&fields));
        let had_items = self.fields().contains(&Field::Items);
        let active = self.active_view.clone();
        if let Some(view) = self.custom_views.iter_mut().find(|view| view.name == active) {
            view.columns = crate::columns::labels(&fields);
        } else {
            self.list_fields = fields.clone();
        }
        self.dirty = true;
        self.persist();
        // 文件数要另外去数，刚打开这一列时重新读一遍目录。
        if !had_items && fields.contains(&Field::Items) {
            for pane in 0..2 {
                for index in 0..self.panes[pane].tabs.len() {
                    self.start_list(pane, index, false);
                }
            }
        }
    }

    fn save_custom_view(&mut self) {
        let columns = self
            .custom_columns
            .split(|ch: char| ch == ',' || ch == '，' || ch.is_whitespace())
            .filter(|part| !part.is_empty())
            .map(|part| part.to_string())
            .collect();
        let view = crate::customview::CustomView {
            name: self.custom_name.trim().to_string(),
            columns,
        };
        match crate::customview::store(&mut self.custom_views, view) {
            Ok(()) => {
                self.active_view = self.custom_name.trim().to_string();
                self.dirty = true;
                self.persist();
                self.set_status(format!("已保存视图 {}", self.active_view), false);
            }
            Err(err) => self.set_status(err, true),
        }
    }

    fn run_convert(&mut self) {
        let Some(src) = self.convert_src.clone() else {
            self.set_status("没有要转换的图片", true);
            return;
        };
        let dir = src.parent().unwrap_or_else(|| Path::new("/")).to_path_buf();
        let dest = dir.join(self.convert_name.trim());
        let tool = {
            let trimmed = self.image_tool.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(PathBuf::from(trimmed))
            }
        };
        match crate::convert::convert_image(tool.as_deref(), &src, &dest) {
            Ok(()) => {
                self.show_convert = false;
                self.convert_src = None;
                let index = self.panes[self.active].active_index();
                self.panes[self.active].tabs[index].reselect = Some(dest);
                self.start_list(self.active, index, false);
                self.set_status("已转换图片", false);
            }
            Err(err) => self.set_status(err, true),
        }
    }

    fn save_workspace(&mut self) {
        let name = self.workspace_name.trim().to_string();
        let workspace = crate::workspace::Workspace {
            name,
            left: self.panes[0]
                .tabs
                .iter()
                .map(|tab| tab.path.clone())
                .collect(),
            right: self.panes[1]
                .tabs
                .iter()
                .map(|tab| tab.path.clone())
                .collect(),
            favorites: self.favorites.clone(),
        };
        let dir = crate::workspace::user_dir();
        match crate::workspace::save(&dir, &workspace) {
            Ok(path) => {
                self.workspace_names = crate::workspace::list_names(&dir);
                self.set_status(format!("已保存工作区 {}", path.display()), false);
            }
            Err(err) => self.set_status(err, true),
        }
    }

    fn load_workspace(&mut self, name: String) {
        let path = crate::workspace::user_dir().join(format!("{name}.json"));
        match crate::workspace::load(&path) {
            Ok(workspace) => {
                crate::workspace::merge_favorites(&mut self.favorites, &workspace.favorites);
                self.set_pane_paths(0, workspace.left);
                self.set_pane_paths(1, workspace.right);
                self.dirty = true;
                self.persist();
                self.show_workspace = false;
                self.set_status(format!("已打开工作区 {name}"), false);
            }
            Err(err) => self.set_status(err, true),
        }
    }

    fn set_pane_paths(&mut self, pane: usize, paths: Vec<PathBuf>) {
        let paths = if paths.is_empty() {
            vec![self.home.clone().unwrap_or_else(|| PathBuf::from("/"))]
        } else {
            paths
        };
        self.panes[pane].tabs.clear();
        for path in paths {
            let tab = self.make_tab(path);
            self.panes[pane].tabs.push(tab);
        }
        self.panes[pane].active = 0;
        let count = self.panes[pane].tabs.len();
        for index in 0..count {
            self.start_list(pane, index, true);
        }
    }

    fn open_new_window(&mut self) {
        let exe = match std::env::current_exe() {
            Ok(exe) => exe,
            Err(err) => {
                self.set_status(format!("找不到程序：{err}"), true);
                return;
            }
        };
        match std::process::Command::new(exe).spawn() {
            Ok(_) => self.set_status(
                "已再开一个窗口。两边共用一份会话，收藏和最近位置保存时会合并。",
                false,
            ),
            Err(err) => self.set_status(format!("无法打开新窗口：{err}"), true),
        }
    }

    fn go(&mut self, pane: usize, path: PathBuf) {
        self.go_reselect(pane, path, None);
    }

    fn go_reselect(&mut self, pane: usize, path: PathBuf, reselect: Option<PathBuf>) {
        let kind = crate::dirview::resolve_with(&path, &self.view_overrides, &self.prefs.default_view, self.prefs.inherit_view);
        let index = self.panes[pane].active_index();
        let tab = &mut self.panes[pane].tabs[index];
        if tab.path != path {
            tab.back.push(tab.path.clone());
            if tab.back.len() > 200 {
                tab.back.remove(0);
            }
            tab.forward.clear();
            tab.path = path;
        }
        tab.miller = kind == "分栏";
        tab.grid = kind == "缩略图";
        tab.name_only = kind == "仅名称";
        tab.selected.clear();
        tab.cursor = None;
        tab.anchor = None;
        tab.filter.clear();
        tab.renaming = None;
        tab.path_edit = None;
        tab.reselect = reselect;
        // 上一次的错误（比如「路径不存在」）在成功跳转后就不再挂着。
        if self.status_error {
            self.status_error = false;
            self.status = "就绪".to_string();
        }
        let tab = &mut self.panes[pane].tabs[index];
        let visited = tab.path.clone();
        self.note_recent(&visited);
        self.dirty = true;
        self.start_list(pane, index, true);
    }

    /// 全局最近位置。只记真正存在的目录，跨标签和左右栏共用一份。
    fn note_recent(&mut self, path: &Path) {
        if path.is_dir() {
            crate::recent::remember(&mut self.recent, path, self.recent_limit);
        }
    }

    fn history(&mut self, pane: usize, backward: bool) {
        let index = self.panes[pane].active_index();
        let left = self.panes[pane].tabs[index].path.clone();
        let tab = &mut self.panes[pane].tabs[index];
        let next = if backward {
            let Some(path) = tab.back.pop() else {
                return;
            };
            tab.forward.push(left.clone());
            path
        } else {
            let Some(path) = tab.forward.pop() else {
                return;
            };
            tab.back.push(left.clone());
            path
        };
        tab.path = next;
        tab.selected.clear();
        tab.cursor = None;
        tab.anchor = None;
        tab.filter.clear();
        tab.renaming = None;
        tab.path_edit = None;
        tab.reselect = Some(left);
        let visited = tab.path.clone();
        self.note_recent(&visited);
        self.dirty = true;
        self.start_list(pane, index, true);
    }

    fn open_search(&mut self, pane: usize) {
        self.active = pane;
        self.search_pane = pane;
        self.search_root = self.current_path(pane);
        self.show_search = true;
        self.search_focus = true;
        self.search_error = None;
    }

    fn resort_search(&mut self) {
        let (col, asc) = self.search_sort;
        crate::search::sort_hits(&mut self.search_hits, col, asc);
    }

    fn start_search(&mut self, pattern: String) {
        let pattern = pattern.trim().to_string();
        self.search_cancel.store(true, Ordering::Relaxed);
        self.search_gen = self.search_gen.wrapping_add(1);
        self.search_query = pattern.clone();
        self.search_hits.clear();
        self.search_error = None;
        self.search_selected = None;
        self.search_truncated = false;
        self.search_stopped = false;
        self.search_tagged = false;
        self.search_running = false;
        if pattern.is_empty() {
            return;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        self.search_cancel = Arc::clone(&cancel);
        let gen = self.search_gen;
        if self.search_root.as_os_str().is_empty() {
            self.search_root = self.current_path(self.search_pane);
        }
        let root = self.search_root.clone();
        let show_hidden = self.show_hidden;
        self.search_running = true;
        self.set_status(format!("正在搜索 {pattern}…"), false);
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        thread::spawn(move || {
            let batch_tx = tx.clone();
            let batch_ctx = ctx.clone();
            let result = crate::search::search_stream(
                &root,
                &pattern,
                &cancel,
                show_hidden,
                cfg!(windows),
                move |batch| {
                    let _ = batch_tx.send(Msg::Found { gen, update: SearchUpdate::Batch(batch) });
                    batch_ctx.request_repaint();
                },
            );
            let update = match result {
                Ok(end) => SearchUpdate::Done(end),
                Err(err) => SearchUpdate::Failed(err),
            };
            let _ = tx.send(Msg::Found { gen, update });
            ctx.request_repaint();
        });
    }

    /// 双击搜索结果：文件夹在搜索的那一栏里进入，文件交给系统打开。
    fn open_search_hit(&mut self, path: PathBuf) {
        let pane = self.search_pane;
        self.active = pane;
        if path.is_dir() {
            self.show_search = false;
            self.search_cancel.store(true, Ordering::Relaxed);
            self.search_running = false;
            self.go(pane, path);
        } else if let Err(err) = open_file(&path) {
            self.set_status(err, true);
        }
    }

    /// 定位搜索结果：搜索的那一栏跳到它所在的文件夹，选中并滚到它。
    fn locate_search_hit(&mut self, path: PathBuf) {
        let Some((parent, child)) = crate::search::reveal(&path) else {
            self.set_status("无法定位这个结果", true);
            return;
        };
        let pane = self.search_pane;
        self.active = pane;
        self.show_search = false;
        self.search_cancel.store(true, Ordering::Relaxed);
        self.search_running = false;
        self.go_reselect(pane, parent, Some(child));
    }

    fn reveal(&mut self, path: PathBuf) {
        let Some((parent, child)) = crate::search::reveal(&path) else {
            self.set_status("无法定位这个结果", true);
            return;
        };
        self.show_search = false;
        self.go_reselect(self.active, parent, Some(child));
    }

    fn close_tab(&mut self, pane: usize, index: usize) {
        if index >= self.panes[pane].tabs.len() {
            return;
        }
        let closing = &self.panes[pane].tabs[index];
        crate::tabs::remember(
            &mut self.closed_tabs,
            crate::tabs::ClosedTab {
                path: closing.path.clone(),
                alias: closing.alias.clone(),
                back: closing.back.clone(),
                forward: closing.forward.clone(),
            },
        );
        match crate::tabs::close_action(self.panes[pane].tabs.len(), self.single_pane, self.close_window_on_last_tab) {
            crate::tabs::CloseAction::CloseWindow => {
                self.ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
            crate::tabs::CloseAction::GoHome => {
                let home = self.home.clone().unwrap_or_else(|| PathBuf::from("/"));
                self.go(pane, home);
                return;
            }
            crate::tabs::CloseAction::Remove => {}
        }
        let tab = self.panes[pane].tabs.remove(index);
        if let Some(flag) = self.size_flag(tab.id) {
            flag.fetch_add(1, Ordering::Relaxed);
        }
        let pane_state = &mut self.panes[pane];
        if pane_state.active > index {
            pane_state.active -= 1;
        }
        if pane_state.active >= pane_state.tabs.len() {
            pane_state.active = pane_state.tabs.len() - 1;
        }
        self.dirty = true;
    }

    fn restore_tab(&mut self, pane: usize) {
        let Some(closed) = crate::tabs::restore(&mut self.closed_tabs) else {
            self.set_status("没有可恢复的标签", true);
            return;
        };
        let mut tab = self.make_tab(closed.path.clone());
        tab.back = closed.back;
        tab.forward = closed.forward;
        tab.alias = closed.alias;
        let insert_at = self.panes[pane].active_index() + 1;
        self.panes[pane].tabs.insert(insert_at.min(self.panes[pane].tabs.len()), tab);
        self.panes[pane].active = insert_at.min(self.panes[pane].tabs.len() - 1);
        let index = self.panes[pane].active;
        self.start_list(pane, index, true);
        self.dirty = true;
        self.set_status(format!("已恢复 {}", closed.path.display()), false);
    }

    /// 把收藏写进 GTK 书签，或撤掉 Folio 以前加的。用户自己的书签不动。
    fn sync_dialog_bookmarks(&mut self, add: bool) {
        let Some(path) = crate::dialogs::bookmarks_path() else {
            return self.set_status("找不到主目录，无法写 GTK 书签", true);
        };
        let wanted: Vec<(PathBuf, String)> = if add {
            self.favorites
                .iter()
                .filter(|favorite| favorite.path.is_dir())
                .map(|favorite| (favorite.path.clone(), favorite.alias.clone()))
                .collect()
        } else {
            Vec::new()
        };
        match crate::dialogs::sync_file(&path, &wanted, &self.dialog_bookmarks) {
            Ok(owned) => {
                let text = if add {
                    format!("已把 {} 个收藏放进 GTK 对话框侧栏（{}）", owned.len(), path.display())
                } else {
                    "已移除 Folio 加的对话框书签，你自己的书签没动".to_string()
                };
                self.dialog_bookmarks = owned;
                self.dirty = true;
                self.set_status(text, false);
            }
            Err(err) => self.set_status(err, true),
        }
    }

    /// 在后台同时跑 mDNS 发现和子网端口扫描。旧的任务先取消，结果按代次丢弃过期的。
    fn scan_network(&mut self) {
        self.cancel_network();
        self.net_gen = self.net_gen.wrapping_add(1);
        let gen = self.net_gen;
        let cancel = Arc::new(AtomicBool::new(false));
        self.net_cancel = cancel.clone();
        self.net_running = true;
        self.net_error = None;
        self.net_note = None;
        self.net_found.clear();
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        thread::spawn(move || {
            let (result, note) = crate::subnet::discover(cancel);
            let _ = tx.send(Msg::Network { gen, result, note });
            ctx.request_repaint();
        });
    }

    fn cancel_network(&mut self) {
        if self.net_running {
            self.net_cancel.store(true, Ordering::Relaxed);
            self.net_running = false;
            self.net_error = Some("已取消网络发现".to_string());
            self.net_gen = self.net_gen.wrapping_add(1);
        }
    }

    /// 安全弹出：先把停在这个卷里的标签挪回主目录，再在后台卸载并断电。
    fn eject(&mut self, mount: PathBuf) {
        let Some(volume) = self.volumes.iter().find(|volume| volume.mount == mount).cloned() else {
            self.set_status("这个卷已经不在了", true);
            return;
        };
        let steps = match crate::eject::plan(&volume) {
            Ok(steps) => steps,
            Err(err) => return self.set_status(err, true),
        };
        if self.busy {
            return self.set_status("有文件操作还在进行，等它结束再弹出", true);
        }
        let home = self.home.clone().unwrap_or_else(|| PathBuf::from("/"));
        for pane in 0..2 {
            let active = self.panes[pane].active;
            let inside: Vec<usize> = self.panes[pane]
                .tabs
                .iter()
                .enumerate()
                .filter_map(|(index, tab)| crate::eject::inside(&tab.path, &mount).then_some(index))
                .collect();
            for index in inside {
                if index == active {
                    self.go(pane, home.clone());
                } else {
                    self.panes[pane].tabs[index].path = home.clone();
                    self.start_list(pane, index, false);
                }
            }
        }
        self.volumes_at = None;
        self.spawn_op("正在弹出…", Vec::new(), false, None, move || {
            crate::eject::run(&volume, &steps, crate::eject::exec).map(|text| (text, Vec::new()))
        });
    }

    /// 路径所在的挂载点（最长前缀），找不到就用路径自己。容量按挂载点探测，切目录不重复派线程。
    pub(crate) fn mount_of(&self, path: &Path) -> PathBuf {
        self.volumes
            .iter()
            .filter(|volume| path.starts_with(&volume.mount))
            .max_by_key(|volume| volume.mount.as_os_str().len())
            .map(|volume| volume.mount.clone())
            .unwrap_or_else(|| path.to_path_buf())
    }

    fn open_new_tab(&mut self, pane: usize, path: PathBuf, reselect: Option<PathBuf>) {
        let mut tab = self.make_tab(path);
        tab.reselect = reselect;
        self.panes[pane].tabs.push(tab);
        let index = self.panes[pane].tabs.len() - 1;
        self.panes[pane].active = index;
        self.active = pane;
        self.start_list(pane, index, true);
        self.dirty = true;
    }

    /// 给选中的项目在另一栏的目录里建链接。重名时换名字，不覆盖。
    fn make_links(&mut self, pane: usize, hard: bool) {
        let paths = self.selection(pane);
        if paths.is_empty() {
            self.set_status("没有选中文件", true);
            return;
        }
        let dest = self.current_path(1 - pane);
        let mut made = Vec::new();
        let mut failure = None;
        for path in &paths {
            let result = if hard {
                crate::links::make_hardlink(path, &dest)
            } else {
                crate::links::make_symlink(path, &dest)
            };
            match result {
                Ok(link) => made.push(link),
                Err(err) => {
                    failure = Some(err);
                    break;
                }
            }
        }
        self.refresh_path(&dest);
        let kind = if hard { "硬链接" } else { "符号链接" };
        match failure {
            Some(err) if made.is_empty() => self.set_status(err, true),
            Some(err) => self.set_status(format!("已建 {} 个{kind}，之后出错：{err}", made.len()), true),
            None => self.set_status(format!("已在另一栏建 {} 个{kind}", made.len()), false),
        }
    }

    fn open_path(&mut self, pane: usize, path: PathBuf) {
        if crate::links::is_broken(&path) {
            if let Err(err) = crate::links::link_target(&path) {
                self.set_status(err, true);
            }
        } else if path.is_dir() {
            self.go(pane, path);
        } else if let Err(err) = open_file(&path) {
            self.set_status(err, true);
        }
    }

    fn open_selection(&mut self, pane: usize) {
        let paths = self.selection(pane);
        if paths.is_empty() {
            return;
        }
        if paths.len() == 1 && paths[0].is_dir() {
            self.go(pane, paths[0].clone());
            return;
        }
        let mut opened = 0usize;
        for path in paths {
            if path.is_dir() {
                let tab = self.make_tab(path);
                self.panes[pane].tabs.push(tab);
                let index = self.panes[pane].tabs.len() - 1;
                self.start_list(pane, index, true);
            } else if open_file(&path).is_ok() {
                opened += 1;
            }
            if opened > 20 {
                break;
            }
        }
        self.dirty = true;
    }

    fn commit_path(&mut self, pane: usize) {
        let text = self.active_tab_mut(pane).path_edit.clone().unwrap_or_default();
        self.active_tab_mut(pane).path_edit = None;
        self.active_tab_mut(pane).path_focus = false;
        let Some(path) = crate::pathtext::parse(&text, self.home.as_deref()) else {
            self.set_status("路径是空的", true);
            return;
        };
        if path.is_dir() {
            self.go(pane, path);
        } else if path.is_file() {
            if let Some(parent) = path.parent() {
                self.go_reselect(pane, parent.to_path_buf(), Some(path));
            }
        } else {
            self.set_status(format!("路径不存在：{}", path.display()), true);
        }
    }

    /// 路径菜单「粘贴并打开」：读剪贴板文字，是文件夹就进去，是文件就定位到它。
    fn paste_and_open(&mut self, pane: usize, new_tab: bool) {
        let text = match crate::sysclip::read_text() {
            Ok(text) => text,
            Err(err) => {
                self.set_status(err, true);
                return;
            }
        };
        let Some(path) = crate::pathtext::parse(&text, self.home.as_deref()) else {
            self.set_status("剪贴板里没有路径", true);
            return;
        };
        if !path.is_absolute() || !path.exists() {
            let shown: String = path.display().to_string().chars().take(80).collect();
            self.set_status(format!("剪贴板里的路径不存在：{shown}"), true);
            return;
        }
        let (dir, reselect) = crate::links::open_plan(&path);
        if new_tab {
            self.open_new_tab(pane, dir, reselect);
        } else {
            self.go_reselect(pane, dir, reselect);
        }
    }

    fn new_folder(&mut self, pane: usize) {
        let dir = self.current_path(pane);
        let created = fsops::create_folder(&dir);
        self.created_then_rename(pane, created, "新建文件夹");
    }

    fn new_file(&mut self, pane: usize) {
        let dir = self.current_path(pane);
        let created = fsops::create_file(&dir);
        self.created_then_rename(pane, created, "新建文件.txt");
    }

    /// 新建出来的文件或文件夹：选中它并直接进入改名，名字框里是带自动编号的默认名。
    fn created_then_rename(&mut self, pane: usize, created: Result<PathBuf, String>, fallback: &str) {
        match created {
            Ok(created) => {
                let name = created
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_else(|| fallback.to_string());
                let index = self.panes[pane].active_index();
                let tab = &mut self.panes[pane].tabs[index];
                tab.reselect = Some(created.clone());
                let is_dir = created.is_dir();
                tab.renaming = Some(RenameState::new(created, name, is_dir));
                tab.filter.clear();
                self.start_list(pane, index, false);
            }
            Err(err) => self.set_status(err, true),
        }
    }

    fn begin_rename(&mut self, pane: usize) {
        let (target, selected_count) = {
            let tab = self.active_tab_mut(pane);
            (rename_target(tab), tab.selected.len())
        };
        let Some(path) = target else {
            let msg = if selected_count > 1 {
                "一次只能重命名一个"
            } else {
                "请先选中要重命名的文件"
            };
            self.set_status(msg, true);
            return;
        };
        let buf = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let tab = self.active_tab_mut(pane);
        tab.path_edit = None;
        let is_dir = path.is_dir();
        tab.renaming = Some(RenameState::new(path, buf, is_dir));
    }

    fn open_batch(&mut self) {
        let names: Vec<String> = self
            .selection(self.active)
            .iter()
            .filter_map(|path| path.file_name().map(|name| name.to_string_lossy().into_owned()))
            .collect();
        if names.is_empty() {
            self.set_status("没有选中文件", true);
            return;
        }
        self.batch_names = names;
        if self.batch_rule.is_empty() {
            self.batch_rule = "=".to_string();
        }
        self.show_batch = true;
        self.refresh_batch();
    }

    fn refresh_batch(&mut self) {
        let dir = self.current_path(self.active);
        match crate::batch::preview(&dir, &self.batch_names, &self.batch_rule) {
            Ok(pairs) => {
                self.batch_pairs = pairs;
                self.batch_error = None;
            }
            Err(err) => {
                self.batch_pairs.clear();
                self.batch_error = Some(err);
            }
        }
    }

    fn remember_task(&mut self, label: &str, undoable: bool, from: PathBuf, to: PathBuf) {
        let id = self.next_task;
        self.next_task += 1;
        crate::tasklog::push(
            &mut self.tasks,
            crate::tasklog::Task {
                id,
                label: label.to_string(),
                undoable,
                undone: false,
                from,
                to,
            },
        );
    }

    fn open_storage(&mut self, kind: &str, raw: &str) {
        let mounted = if raw.trim().is_empty() {
            None
        } else {
            Some(PathBuf::from(raw.trim()))
        };
        match crate::storage::open_mounted(kind, mounted.as_deref()) {
            Ok(path) => {
                self.show_storage = false;
                self.go(self.active, path);
            }
            Err(err) => self.set_status(err, true),
        }
    }

    fn start_download(&mut self) {
        let dir = self.current_path(self.active);
        let command = {
            let trimmed = self.download_command.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(PathBuf::from(trimmed))
            }
        };
        match crate::fetchvid::download(command.as_deref(), self.download_url.trim(), &dir) {
            Ok(()) => {
                self.show_download = false;
                let index = self.panes[self.active].active_index();
                self.start_list(self.active, index, false);
                self.set_status("下载命令已结束", false);
            }
            Err(err) => self.set_status(err, true),
        }
    }

    fn run_script(&mut self) {
        let program = PathBuf::from(self.script_program.trim());
        if !program.is_file() {
            self.set_status("脚本程序不存在", true);
            return;
        }
        let files = self.selection(self.active);
        let args = crate::scripts::argv(&program, &files);
        if crate::scripts::joined_shell(&args) {
            self.set_status("脚本参数不能拼成命令行", true);
            return;
        }
        let mut command = std::process::Command::new(&args[0]);
        command.args(&args[1..]);
        match command.spawn() {
            Ok(_) => {
                self.show_script = false;
                self.set_status(format!("已启动 {}", args[0]), false);
            }
            Err(err) => self.set_status(format!("无法启动脚本：{err}"), true),
        }
    }

    fn pack_selection(&mut self, format: crate::archive::CompressFormat) {
        let paths = self.selection(self.active);
        if paths.is_empty() {
            self.set_status("没有选中文件", true);
            return;
        }
        let dir = self.current_path(self.active);
        let dest = match crate::archive::plan_compress(&dir, &paths, format) {
            Ok(dest) => dest,
            Err(err) => {
                self.set_status(err, true);
                return;
            }
        };
        let refresh = vec![dir];
        let pane = self.active;
        let cancel = std::sync::Arc::clone(&self.op_cancel);
        self.op_progress.reset(0);
        self.op_label = format!("正在压缩为 {}…", format.label());
        self.spawn_op(
            &format!("正在压缩为 {}…", format.label()),
            refresh,
            false,
            Some(pane),
            move || crate::archive::compress_to_cancel(&dest, &paths, format, &cancel),
        );
    }

    fn extract_selection(&mut self) {
        let paths = self.selection(self.active);
        if paths.is_empty() {
            self.set_status("没有选中压缩包", true);
            return;
        }
        if paths.iter().any(|path| crate::archive::kind_of(path).is_none()) {
            self.set_status("选中的项目里有不能解压的文件", true);
            return;
        }
        let dir = self.current_path(self.active);
        if !dir.is_dir() {
            self.set_status(format!("目标目录不存在：{}", dir.display()), true);
            return;
        }
        let refresh = vec![dir.clone()];
        let pane = self.active;
        let cancel = std::sync::Arc::clone(&self.op_cancel);
        self.op_progress.reset(0);
        self.op_label = "正在解压…".to_string();
        self.spawn_op(
            "正在解压…",
            refresh,
            false,
            Some(pane),
            move || crate::archive::extract_all_cancel(&paths, &dir, &cancel),
        );
    }

    fn peek_archive(&mut self) {
        let paths = self.selection(self.active);
        let Some(path) = paths.first() else {
            self.set_status("没有选中压缩包", true);
            return;
        };
        if crate::archive::listing_changes_directory() {
            self.set_status("压缩包不会被当成目录打开", true);
            return;
        }
        match crate::archive::list_archive(path, crate::archive::LIST_LIMIT) {
            Ok(listing) => {
                self.archive_listing = Some(listing);
                self.show_archive = true;
            }
            Err(err) => self.set_status(err, true),
        }
    }

    fn undo_last(&mut self) {
        if crate::tasklog::remembers_arbitrary_restore() {
            self.set_status("不能任意恢复", true);
            return;
        }
        let Some(id) = self
            .tasks
            .iter()
            .rev()
            .find(|task| task.undoable && !task.undone)
            .map(|task| task.id)
        else {
            self.set_status("没有可撤销的操作", true);
            return;
        };
        match crate::tasklog::undo(&mut self.tasks, id) {
            Ok(path) => {
                if let Some(parent) = path.parent() {
                    self.refresh_path(parent);
                }
                self.set_status(format!("已撤销 {}", path.display()), false);
            }
            Err(err) => self.set_status(err, true),
        }
    }

    fn apply_batch(&mut self) {
        if self.batch_pairs.is_empty() {
            self.set_status("还没有可应用的预览", true);
            return;
        }
        let planned = self.batch_pairs.clone();
        let results = crate::batch::apply(&self.batch_pairs);
        let failed = results.iter().filter(|item| item.is_err()).count();
        let ok = results.len() - failed;
        for (pair, result) in planned.iter().zip(results.iter()) {
            if result.is_ok() && pair.old_name != pair.new_name && pair.conflict.is_none() {
                if let Ok(dest) = result {
                    self.remember_task("批量改名", true, pair.from.clone(), dest.clone());
                }
            }
        }
        self.show_batch = false;
        let index = self.panes[self.active].active_index();
        self.start_list(self.active, index, false);
        if failed == 0 {
            self.set_status(format!("已改名 {ok} 项"), false);
        } else {
            let first = results.into_iter().find_map(|item| item.err()).unwrap_or_default();
            self.set_status(format!("改名 {ok} 项，{failed} 项没动。{first}"), true);
        }
    }

    fn new_from_template(&mut self, template: PathBuf) {
        let dir = self.current_path(self.active);
        let Some(name) = template.file_name().map(|name| name.to_string_lossy().into_owned()) else {
            self.set_status("模板没有名字", true);
            return;
        };
        match crate::templates::create_from(&template, &dir, &name) {
            Ok(dest) => {
                self.show_templates = false;
                let index = self.panes[self.active].active_index();
                self.panes[self.active].tabs[index].reselect = Some(dest);
                self.start_list(self.active, index, false);
                self.set_status(format!("已从模板创建 {name}"), false);
            }
            Err(err) => self.set_status(err, true),
        }
    }

    fn new_note(&mut self) {
        let dir = self.current_path(self.active);
        let mut title = "笔记".to_string();
        for index in 2..50 {
            match crate::notes::create_note(&dir, &title, "") {
                Ok(path) => {
                    let index_tab = self.panes[self.active].active_index();
                    self.panes[self.active].tabs[index_tab].reselect = Some(path.clone());
                    self.start_list(self.active, index_tab, false);
                    self.set_status(format!("已新建 {}", path.display()), false);
                    return;
                }
                Err(err) if err.contains("已有同名") => {
                    title = format!("笔记 ({index})");
                }
                Err(err) => {
                    self.set_status(err, true);
                    return;
                }
            }
        }
        self.set_status("笔记名字都占用了", true);
    }

    fn toggle_note(&mut self, path: PathBuf) {
        match crate::notes::toggle_done(&path) {
            Ok(dest) => {
                let pane = self.active;
                let index = self.panes[pane].active_index();
                self.panes[pane].tabs[index].reselect = Some(dest.clone());
                self.start_list(pane, index, false);
                self.set_status(format!("笔记状态已切换 {}", dest.display()), false);
            }
            Err(err) => self.set_status(err, true),
        }
    }

    fn commit_rename(&mut self, pane: usize) {
        let Some(state) = self.active_tab_mut(pane).renaming.clone() else {
            return;
        };
        match fsops::rename_path(&state.path, state.buf.trim()) {
            Ok(dest) => {
                self.remember_task("重命名", true, state.path.clone(), dest.clone());
                let index = self.panes[pane].active_index();
                let tab = &mut self.panes[pane].tabs[index];
                tab.renaming = None;
                tab.reselect = Some(dest);
                self.start_list(pane, index, false);
            }
            Err(err) => self.set_status(err, true),
        }
    }

    fn trash(&mut self, pane: usize) {
        let paths = self.selection(pane);
        if paths.is_empty() {
            self.set_status("没有选中文件", true);
            return;
        }
        let refresh = fsops::parent_dirs(&paths);
        self.spawn_op("正在移到回收站…", refresh, false, None, move || {
            noted(fsops::trash_paths(&paths))
        });
    }

    fn delete_confirmed(&mut self) {
        let Some(paths) = self.confirm.take() else {
            return;
        };
        let refresh = fsops::parent_dirs(&paths);
        self.spawn_op("正在永久删除…", refresh, false, None, move || {
            noted(fsops::delete_forever(&paths))
        });
    }

    fn transfer_other(&mut self, pane: usize, do_move: bool) {
        let dest = self.current_path(1 - pane);
        let paths = self.selection(pane);
        if let Err(err) = fsops::validate_other_transfer(&paths, &dest) {
            self.set_status(err, true);
            return;
        }
        let label = if do_move { "正在移动到另一侧…" } else { "正在复制到另一侧…" };
        self.transfer_to(pane, dest, do_move, label);
    }

    fn remember_target(&mut self, dest: &Path) {
        crate::recent::remember(&mut self.recent_targets, dest, crate::recent::TARGET_LIMIT);
        self.dirty = true;
    }

    fn transfer_to(&mut self, pane: usize, dest: PathBuf, do_move: bool, label: &str) {
        let paths = self.selection(pane);
        if paths.is_empty() {
            self.set_status("没有选中文件", true);
            return;
        }
        self.remember_target(&dest);
        let refresh = {
            let mut dirs = fsops::parent_dirs(&paths);
            if !dirs.iter().any(|dir| dir == &dest) {
                dirs.push(dest.clone());
            }
            dirs
        };
        self.spawn_transfer(label, refresh, false, None, paths, dest, do_move);
    }

    fn set_clip(&mut self, pane: usize, cut: bool) {
        let paths = self.selection(pane);
        if paths.is_empty() {
            self.set_status("没有选中文件", true);
            return;
        }
        let count = paths.len();
        self.ctx
            .copy_text(crate::clipuri::encode_transfer(cut, &paths));
        let _ = crate::sysclip::publish_files(cut, &paths);
        self.clip = Some(Clipboard { paths, cut });
        self.set_status(
            if cut {
                format!("已剪切 {count} 项")
            } else {
                format!("已复制 {count} 项")
            },
            false,
        );
    }

    fn paste(&mut self, pane: usize, text: String) {
        let from_desk = crate::sysclip::read_files().ok();
        let parsed = from_desk
            .filter(|item| !item.paths.is_empty())
            .unwrap_or_else(|| crate::clipuri::decode_transfer(&text));
        let (paths, cut) = if !parsed.paths.is_empty() {
            (parsed.paths, parsed.cut)
        } else if let Some(clip) = self.clip.clone() {
            (clip.paths, clip.cut)
        } else {
            self.set_status("剪贴板是空的", true);
            return;
        };
        let dest = self.current_path(pane);
        self.remember_target(&dest);
        let mut refresh = fsops::parent_dirs(&paths);
        if !refresh.iter().any(|dir| dir == &dest) {
            refresh.push(dest.clone());
        }
        let label = if cut { "正在粘贴移动…" } else { "正在粘贴…" };
        self.spawn_transfer(label, refresh, cut, None, paths, dest, cut);
    }

    fn drop_paths(&mut self, paths: Vec<PathBuf>, dest: PathBuf, copy: bool) {
        if paths.is_empty() {
            return;
        }
        self.remember_target(&dest);
        let mut refresh = fsops::parent_dirs(&paths);
        if !refresh.iter().any(|dir| dir == &dest) {
            refresh.push(dest.clone());
        }
        let label = if copy { "正在复制…" } else { "正在移动…" };
        self.spawn_transfer(label, refresh, false, None, paths, dest, !copy);
    }

    fn copy_path(&mut self, pane: usize, style: crate::pathcopy::Format, current: bool) {
        let mut paths = if current { Vec::new() } else { self.selection(pane) };
        if paths.is_empty() {
            paths.push(self.current_path(pane));
        }
        match crate::pathcopy::format(&paths, style) {
            Ok(text) => {
                self.ctx.copy_text(text);
                self.set_status("已复制路径", false);
            }
            Err(error) => self.set_status(error, true),
        }
    }

    fn show_details(&mut self, pane: usize) {
        let paths = self.selection(pane);
        let path = paths
            .into_iter()
            .next()
            .unwrap_or_else(|| self.current_path(pane));
        let name = model::folder_title(&path, self.home.as_deref());
        let meta = std::fs::symlink_metadata(&path).ok();
        let is_link = meta.as_ref().is_some_and(|meta| meta.file_type().is_symlink());
        let is_dir = path.is_dir();
        let kind = if is_link && is_dir {
            "文件夹链接"
        } else if is_link {
            "链接"
        } else if is_dir {
            "文件夹"
        } else {
            "文件"
        };
        let size = meta
            .as_ref()
            .map(|meta| {
                if is_dir && !is_link {
                    "文件夹".to_string()
                } else {
                    model::format_size(meta.len())
                }
            })
            .unwrap_or_else(|| "—".to_string());
        let modified = meta
            .and_then(|meta| meta.modified().ok())
            .map(|time| model::format_mtime(time))
            .unwrap_or_else(|| "—".to_string());
        self.details = Some(Details {
            name,
            path: path.display().to_string(),
            kind: kind.to_string(),
            size,
            modified,
        });
    }

    /// 侧栏「新建分组」：分组靠收藏项存在，所以把当前目录收藏进新分组（已收藏就移过去）。
    /// 换一套偏好。影响读目录的（隐藏规则、文件夹大小）就把所有标签重读一遍。
    fn set_prefs(&mut self, prefs: crate::prefs::Prefs) {
        let prefs = prefs.sanitized();
        let old = std::mem::replace(&mut self.prefs, prefs);
        crate::prefs::publish(&self.prefs);
        let relist = old.hidden_rules() != self.prefs.hidden_rules()
            || old.dir_sizes != self.prefs.dir_sizes
            || old.dir_size_exclude != self.prefs.dir_size_exclude;
        if relist {
            self.strip_cache.clear();
            for pane in 0..2 {
                for index in 0..self.panes[pane].tabs.len() {
                    self.start_list(pane, index, false);
                }
            }
        }
        if old.text_exts != self.prefs.text_exts && self.show_preview {
            self.invalidate_preview();
            self.start_preview();
        }
        if old.thumb_exclude != self.prefs.thumb_exclude || old.pixelated != self.prefs.pixelated {
            self.clear_thumbs();
        }
        if old.pixelated != self.prefs.pixelated && self.show_preview {
            self.invalidate_preview();
            self.start_preview();
        }
        self.dirty = true;
    }

    fn new_fav_group(&mut self, name: String, path: PathBuf) {
        let name = name.trim().to_string();
        if name.is_empty() {
            self.set_status("分组名不能为空", true);
            return;
        }
        if !self.favorites.iter().any(|favorite| favorite.path == path) {
            self.toggle_fav(path.clone());
        }
        crate::fav::set_group(&mut self.favorites, &path, name.clone());
        self.set_status(format!("已新建分组「{name}」，并把当前目录放进去"), false);
        self.dirty = true;
        self.persist();
    }

    fn toggle_fav(&mut self, path: PathBuf) {
        if let Some(index) = self.favorites.iter().position(|favorite| favorite.path == path) {
            self.favorites.remove(index);
            self.set_status("已取消收藏", false);
        } else {
            let alias = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.display().to_string());
            let ord = self.favorites.iter().map(|favorite| favorite.ord).max().unwrap_or(0) + 1;
            self.favorites.push(Favorite {
                alias,
                path,
                group: String::new(),
                ord,
            });
            self.set_status("已收藏", false);
        }
        self.dirty = true;
        self.persist();
    }

    fn selection(&self, pane: usize) -> Vec<PathBuf> {
        model::selected_ordered(&self.panes[pane].tabs[self.panes[pane].active_index()])
    }

    fn click_row(&mut self, pane: usize, vis_index: usize, mods: ClickMod) {
        let tab = self.active_tab_mut(pane);
        let visible: Vec<PathBuf> = model::visible_indices(&tab.entries, &tab.filter)
            .into_iter()
            .map(|index| tab.entries[index].path.clone())
            .collect();
        model::apply_click(&mut tab.selected, &mut tab.anchor, &visible, vis_index, mods);
        tab.cursor = visible.get(vis_index).cloned();
        self.active = pane;
    }

    fn move_cursor(&mut self, delta: isize, mode: model::CursorMode) {
        let pane = self.active;
        let visible = self.visible_paths(pane);
        if visible.is_empty() {
            return;
        }
        let tab = self.active_tab_mut(pane);
        let current = tab.cursor.as_ref().and_then(|cursor| {
            visible.iter().position(|path| path == cursor)
        });
        let next = match current {
            Some(index) => (index as isize + delta).clamp(0, visible.len() as isize - 1) as usize,
            None => {
                if delta < 0 {
                    visible.len() - 1
                } else {
                    0
                }
            }
        };
        self.place_cursor(pane, next, mode);
    }

    fn cursor_to(&mut self, end: bool, mode: model::CursorMode) {
        let pane = self.active;
        let visible = self.visible_paths(pane);
        if visible.is_empty() {
            return;
        }
        let index = if end { visible.len() - 1 } else { 0 };
        self.place_cursor(pane, index, mode);
    }

    fn place_cursor(&mut self, pane: usize, index: usize, mode: model::CursorMode) {
        let visible = self.visible_paths(pane);
        let tab = self.active_tab_mut(pane);
        if let Some(path) =
            model::place_cursor(&mut tab.selected, &mut tab.anchor, &visible, index, mode)
        {
            tab.cursor = Some(path);
            tab.reveal = true;
        }
    }

    fn select_all(&mut self) {
        let pane = self.active;
        let visible = self.visible_paths(pane);
        let tab = self.active_tab_mut(pane);
        tab.selected = visible.iter().cloned().collect();
        if tab.cursor.is_none() {
            tab.cursor = visible.first().cloned();
        }
        tab.reveal = true;
    }

    fn invert_selection(&mut self) {
        let pane = self.active;
        let visible = self.visible_paths(pane);
        let tab = self.active_tab_mut(pane);
        let mut next = std::collections::HashSet::new();
        for path in &visible {
            if !tab.selected.contains(path) {
                next.insert(path.clone());
            }
        }
        tab.selected = next;
        if tab.cursor.as_ref().map(|p| !tab.selected.contains(p)).unwrap_or(true) {
            tab.cursor = tab.selected.iter().next().cloned().or_else(|| visible.first().cloned());
        }
        tab.reveal = true;
    }

    fn new_folder_from_selection(&mut self, pane: usize) {
        let paths = self.selection(pane);
        if paths.is_empty() {
            self.set_status("没有选中文件", true);
            return;
        }
        let parent = self.current_path(pane);
        if !fsops::dir_is_writable(&parent) {
            self.set_status("当前目录不可写", true);
            return;
        }
        let folder = match fsops::create_folder(&parent) {
            Ok(folder) => folder,
            Err(err) => {
                self.set_status(err, true);
                return;
            }
        };
        let refresh = {
            let mut dirs = fsops::parent_dirs(&paths);
            if !dirs.iter().any(|dir| dir == &parent) {
                dirs.push(parent.clone());
            }
            dirs.push(folder.clone());
            dirs
        };
        self.spawn_transfer(
            "正在移入新文件夹…",
            refresh,
            false,
            Some(pane),
            paths,
            folder,
            true,
        );
    }

    fn open_other_new_tab(&mut self, pane: usize) {
        let other = 1 - pane;
        let paths = self.selection(pane);
        let (dest, reselect) = if paths.len() == 1 {
            let path = paths[0].clone();
            if path.is_dir() {
                (path, None)
            } else {
                let Some(parent) = path.parent().map(Path::to_path_buf) else {
                    return;
                };
                (parent, Some(path))
            }
        } else {
            (self.current_path(pane), None)
        };
        self.active = other;
        self.open_new_tab(other, dest, reselect);
    }

    fn visible_paths(&self, pane: usize) -> Vec<PathBuf> {
        let tab = &self.panes[pane].tabs[self.panes[pane].active_index()];
        model::visible_indices(&tab.entries, &tab.filter)
            .into_iter()
            .map(|index| tab.entries[index].path.clone())
            .collect()
    }

    fn start_list(&mut self, pane: usize, index: usize, clear_rows: bool) {
        let follows =
            pane == self.active && index == self.panes[pane].active_index();
        if follows {
            self.invalidate_preview();
        }
        let show_hidden = self.show_hidden;
        let rules = if show_hidden { Default::default() } else { self.prefs.hidden_rules() };
        let dir_sizes = self.prefs.dir_sizes;
        let exclude = self.prefs.dir_size_exclude.clone();
        let count_items = self.fields().contains(&crate::columns::Field::Items);
        let tab_id = self.panes[pane].tabs[index].id;
        if let Some(flag) = self.size_flag(tab_id) {
            flag.fetch_add(1, Ordering::Relaxed);
        }
        let tab = &mut self.panes[pane].tabs[index];
        tab.list_gen = tab.list_gen.wrapping_add(1);
        let gen = tab.list_gen;
        tab.loading = true;
        tab.error = None;
        if clear_rows {
            tab.entries.clear();
            tab.selected.clear();
            tab.cursor = None;
            tab.anchor = None;
        }
        let path = tab.path.clone();
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        thread::spawn(move || {
            let mut entries = fsops::list_dir(&path, show_hidden);
            if let Ok(entries) = entries.as_mut() {
                rules.retain(entries);
                if !dir_sizes {
                    // 不量文件夹大小：直接写「—」，不留着「…」。
                    for entry in entries.iter_mut().filter(|entry| entry.size_kind == model::SizeKind::Pending) {
                        entry.size_kind = model::SizeKind::Missing;
                    }
                } else {
                    // 排除的目录（/proc 之类）不量，写「—」。
                    for entry in entries.iter_mut().filter(|entry| {
                        entry.size_kind == model::SizeKind::Pending && crate::prefs::size_excluded(&entry.path, &exclude)
                    }) {
                        entry.size_kind = model::SizeKind::Missing;
                    }
                }
            }
            if let (true, Ok(entries)) = (count_items, entries.as_mut()) {
                fsops::count_items(entries, show_hidden);
            }
            let _ = tx.send(Msg::Listed {
                pane,
                tab_id,
                gen,
                path,
                entries,
            });
            ctx.request_repaint();
        });
        if follows && self.show_preview {
            self.start_preview();
        }
    }

    fn invalidate_preview(&mut self) {
        self.preview_cancel.store(true, Ordering::Relaxed);
        self.preview_gen = self.preview_gen.wrapping_add(1);
        self.preview_text = None;
        self.preview_note = None;
        self.preview_error = None;
        self.preview_image = None;
    }

    fn close_preview(&mut self) {
        self.invalidate_preview();
        self.show_preview = false;
    }

    fn start_preview(&mut self) {
        let pane = self.active;
        let other = 1 - pane;
        let (path, from_other) = {
            let active_tab = &self.panes[pane].tabs[self.panes[pane].active_index()];
            let active_path = active_tab
                .cursor
                .clone()
                .or_else(|| model::selected_ordered(active_tab).into_iter().next());
            if let Some(path) = active_path {
                (Some(path), false)
            } else {
                let other_tab = &self.panes[other].tabs[self.panes[other].active_index()];
                let other_path = other_tab
                    .cursor
                    .clone()
                    .or_else(|| model::selected_ordered(other_tab).into_iter().next());
                (other_path, true)
            }
        };
        let Some(path) = path else {
            self.show_preview = true;
            self.preview_text = None;
            self.preview_image = None;
            self.preview_note = None;
            // 预览跟随活动栏；两栏都没选中时说清楚。
            self.preview_error =
                Some("当前栏没有选中文件（预览跟随活动栏，另一栏也没有选中）".to_string());
            return;
        };
        let fallback_note = from_other.then(|| {
            "当前栏没有选中，已改用另一栏的选中项".to_string()
        });
        self.preview_cancel.store(true, Ordering::Relaxed);
        let cancel = Arc::new(AtomicBool::new(false));
        self.preview_cancel = Arc::clone(&cancel);
        self.preview_gen = self.preview_gen.wrapping_add(1);
        let gen = self.preview_gen;
        self.show_preview = true;
        self.preview_text = None;
        self.preview_error = None;
        self.preview_image = None;
        self.preview_note = fallback_note.or_else(|| Some("正在读取…".to_string()));
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        thread::spawn(move || {
            let result = if cancel.load(Ordering::Relaxed) {
                Err("已取消".to_string())
            } else {
                match crate::preview::kind_for(&path) {
                    crate::preview::Kind::Text => crate::preview::read_text_cancellable(&path, &cancel)
                        .map(|(text, truncated)| crate::preview::Body::Text { text, truncated }),
                    crate::preview::Kind::Image => {
                        match crate::preview::read_image_bytes(&path, &cancel) {
                            Ok(bytes) => Ok(crate::preview::Body::Image(bytes)),
                            Err(err) => {
                                let tool = crate::preview::find_tool(&["folio-thumb"]);
                                let dest = std::env::temp_dir().join(format!("folio-thumb-{gen}.bin"));
                                crate::preview::render_thumb(tool.as_deref(), &path, &dest, &cancel)
                                    .map(crate::preview::Body::Image)
                                    .map_err(|_| err)
                            }
                        }
                    }
                    crate::preview::Kind::Pdf => crate::preview::read_pdf(&path, &cancel),
                    crate::preview::Kind::Other => Ok(crate::preview::Body::Note(
                        "这种格式没有内置预览".to_string(),
                    )),
                }
            };
            let _ = tx.send(Msg::Previewed { gen, result });
            ctx.request_repaint();
        });
    }

    fn finish_preview(&mut self, gen: u64, result: Result<crate::preview::Body, String>) {
        if !crate::jobs::is_current(gen, self.preview_gen) {
            return;
        }
        // 加载完成时保留「改用另一栏」提示，避免被正文 note 覆盖。
        let fallback = self
            .preview_note
            .as_ref()
            .filter(|n| n.contains("已改用另一栏"))
            .cloned();
        let merge = |note: Option<String>| -> Option<String> {
            match (fallback.clone(), note) {
                (Some(f), Some(n)) => Some(format!("{f}；{n}")),
                (Some(f), None) => Some(f),
                (None, n) => n,
            }
        };
        match result {
            Ok(crate::preview::Body::Text { text, truncated }) => {
                self.preview_error = None;
                self.preview_image = None;
                self.preview_text = Some(text);
                self.preview_note =
                    merge(truncated.then(|| "只显示了开头一部分".to_string()));
            }
            Ok(crate::preview::Body::Image(bytes)) => {
                let Some(bytes) = crate::preview::accept_thumb(gen, self.preview_gen, bytes) else {
                    return;
                };
                self.preview_error = None;
                self.preview_text = None;
                self.preview_image = Some(bytes.clone());
                self.preview_note =
                    merge(Some(format!("图片预览 {} 字节", bytes.len())));
            }
            Ok(crate::preview::Body::Note(note)) => {
                self.preview_error = None;
                self.preview_text = None;
                self.preview_image = None;
                self.preview_note = merge(Some(note));
            }
            Err(err) => {
                self.preview_text = None;
                self.preview_note = fallback;
                self.preview_image = None;
                self.preview_error = Some(err);
            }
        }
    }

    fn spawn_sizes(&mut self, pane: usize, tab_id: u64) {
        let Some(flag) = self.size_flag(tab_id) else {
            return;
        };
        let dirs: Vec<PathBuf> = {
            let Some(tab) = self.tab_by_id(pane, tab_id) else {
                return;
            };
            tab.entries
                .iter()
                .filter(|entry| {
                    entry.is_dir
                        && !entry.is_symlink
                        && entry.size_kind == model::SizeKind::Pending
                })
                .map(|entry| entry.path.clone())
                .collect()
        };
        if dirs.is_empty() {
            return;
        }
        let gen = flag.fetch_add(1, Ordering::Relaxed) + 1;
        let flag = Arc::clone(&flag);
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let exclude = self.prefs.dir_size_exclude.clone();
        thread::spawn(move || {
            for dir in dirs {
                if flag.load(Ordering::Relaxed) != gen {
                    return;
                }
                let (size, partial) = fsops::dir_size_excluding(&dir, &flag, gen, &exclude);
                if flag.load(Ordering::Relaxed) != gen {
                    return;
                }
                let _ = tx.send(Msg::Sized {
                    pane,
                    tab_id,
                    gen,
                    path: dir,
                    size,
                    partial,
                });
                ctx.request_repaint();
            }
        });
    }

    fn refresh_path(&mut self, path: &Path) {
        self.clear_thumbs();
        for pane in 0..2 {
            let indexes: Vec<usize> = self.panes[pane]
                .tabs
                .iter()
                .enumerate()
                .filter_map(|(index, tab)| (tab.path == path).then_some(index))
                .collect();
            for index in indexes {
                self.start_list(pane, index, false);
            }
        }
    }

    fn spawn_transfer(
        &mut self,
        label: &str,
        refresh: Vec<PathBuf>,
        clear_clip: bool,
        select_pane: Option<usize>,
        paths: Vec<PathBuf>,
        dest: PathBuf,
        do_move: bool,
    ) {
        let cancel = Arc::clone(&self.op_cancel);
        let progress = Arc::clone(&self.op_progress);
        let conflict = Arc::clone(&self.conflict_broker);
        progress.reset(paths.len() as u64);
        conflict.reset();
        self.conflict_apply_all = false;
        self.op_label = label.to_string();
        self.spawn_op(label, refresh, clear_clip, select_pane, move || {
            noted(if do_move {
                fsops::move_into_tracked(&paths, &dest, &cancel, &progress, &conflict)
            } else {
                fsops::copy_into_tracked(&paths, &dest, &cancel, &progress, &conflict)
            })
        });
    }


    pub(crate) fn request_thumb(&mut self, path: PathBuf) {
        if self.thumb_cache.contains_key(&path) || self.thumb_inflight.contains(&path) {
            return;
        }
        if !crate::thumbs::is_image(&path) {
            self.thumb_cache.insert(path, None);
            return;
        }
        self.thumb_inflight.insert(path.clone());
        let gen = self.thumb_gen;
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        thread::spawn(move || {
            let bytes = crate::thumbs::make_thumb(&path).ok();
            let _ = tx.send(Msg::ThumbReady { gen, path, bytes });
            ctx.request_repaint();
        });
    }

    pub(crate) fn clear_thumbs(&mut self) {
        self.thumb_gen = self.thumb_gen.wrapping_add(1);
        self.thumb_cache.clear();
        self.thumb_inflight.clear();
    }

    fn spawn_op<F>(
        &mut self,
        label: &str,
        refresh: Vec<PathBuf>,
        clear_clip: bool,
        select_pane: Option<usize>,
        work: F,
    ) where
        F: FnOnce() -> Result<(String, Vec<PathBuf>), String> + Send + 'static,
    {
        if self.busy {
            self.set_status("有文件操作还在进行", true);
            return;
        }
        self.op_cancel.store(false, Ordering::Relaxed);
        self.busy = true;
        self.set_status(label.to_string(), false);
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        thread::spawn(move || {
            let result = panic::catch_unwind(AssertUnwindSafe(work));
            let (result, select) = match result {
                Ok(Ok((message, paths))) => (Ok(message), paths),
                Ok(Err(message)) => (Err(message), Vec::new()),
                Err(_) => (Err("文件操作意外中断".to_string()), Vec::new()),
            };
            let _ = tx.send(Msg::Op {
                result,
                refresh,
                clear_clip,
                select,
                select_pane,
            });
            ctx.request_repaint();
        });
    }

    fn open_other(&mut self, pane: usize) {
        let other = 1 - pane;
        let paths = self.selection(pane);
        let (dest, reselect) = if paths.len() == 1 {
            let path = paths[0].clone();
            if path.is_dir() {
                (path, None)
            } else {
                let Some(parent) = path.parent().map(Path::to_path_buf) else {
                    return;
                };
                (parent, Some(path))
            }
        } else {
            (self.current_path(pane), None)
        };
        self.active = other;
        if self.current_path(other) == dest {
            if let Some(path) = reselect {
                let tab = self.active_tab_mut(other);
                if tab.entries.iter().any(|entry| entry.path == path) {
                    tab.selected.clear();
                    tab.selected.insert(path.clone());
                    tab.cursor = Some(path.clone());
                    tab.anchor = Some(path);
                    tab.reveal = true;
                }
            }
            return;
        }
        self.go_reselect(other, dest, reselect);
    }

    fn duplicate(&mut self, pane: usize) {
        let paths = self.selection(pane);
        if paths.is_empty() {
            self.set_status("没有选中文件", true);
            return;
        }
        let refresh = fsops::parent_dirs(&paths);
        self.spawn_op("正在制作副本…", refresh, false, Some(pane), move || {
            fsops::duplicate(&paths)
        });
    }

    /// 每帧把两栏的当前标签记为刚用过（秒级，便宜）。
    fn touch_active_tabs(&mut self) {
        let now = chrono::Utc::now().timestamp();
        for pane in &mut self.panes {
            let index = pane.active_index();
            if let Some(tab) = pane.tabs.get_mut(index) {
                tab.last_used = now;
            }
        }
    }

    pub(crate) fn stale_tabs(&self, pane: usize) -> Vec<usize> {
        let used: Vec<i64> = self.panes[pane].tabs.iter().map(|tab| tab.last_used).collect();
        crate::tabs::stale(&used, self.panes[pane].active_index(), chrono::Utc::now().timestamp(), crate::tabs::STALE_SECS)
    }

    fn close_stale_tabs(&mut self, pane: usize) {
        let stale = self.stale_tabs(pane);
        if stale.is_empty() {
            self.set_status("这一栏没有超过 24 小时未用的标签", false);
            return;
        }
        let active_id = self.panes[pane].tabs[self.panes[pane].active_index()].id;
        for &index in stale.iter().rev() {
            let tab = self.panes[pane].tabs.remove(index);
            if let Some(flag) = self.size_flag(tab.id) {
                flag.fetch_add(1, Ordering::Relaxed);
            }
            crate::tabs::remember(
                &mut self.closed_tabs,
                crate::tabs::ClosedTab { path: tab.path, alias: tab.alias, back: tab.back, forward: tab.forward },
            );
        }
        self.panes[pane].active = self.panes[pane].tabs.iter().position(|tab| tab.id == active_id).unwrap_or(0);
        self.dirty = true;
        self.set_status(format!("已关闭 {} 个超过 24 小时未用的标签，可用“恢复关闭的标签”找回", stale.len()), false);
    }

    fn close_other_tabs(&mut self, pane: usize, keep: usize) {
        if keep >= self.panes[pane].tabs.len() || self.panes[pane].tabs.len() <= 1 {
            return;
        }
        let keep_id = self.panes[pane].tabs[keep].id;
        let removed: Vec<u64> = self.panes[pane]
            .tabs
            .iter()
            .filter(|tab| tab.id != keep_id)
            .map(|tab| tab.id)
            .collect();
        for id in removed {
            if let Some(flag) = self.size_flag(id) {
                flag.fetch_add(1, Ordering::Relaxed);
            }
        }
        self.panes[pane].tabs.retain(|tab| tab.id == keep_id);
        self.panes[pane].active = 0;
        self.active = pane;
        self.dirty = true;
    }

    /// 标签可以拖到另一栏，所以按 id 在两栏里找。
    fn tab_mut(&mut self, pane: usize, tab_id: u64) -> Option<&mut Tab> {
        let pane = self.pane_of(pane, tab_id);
        self.panes[pane].tabs.iter_mut().find(|tab| tab.id == tab_id)
    }

    fn tab_by_id(&self, pane: usize, tab_id: u64) -> Option<&Tab> {
        let pane = self.pane_of(pane, tab_id);
        self.panes[pane].tabs.iter().find(|tab| tab.id == tab_id)
    }

    fn pane_of(&self, hint: usize, tab_id: u64) -> usize {
        if self.panes[hint].tabs.iter().any(|tab| tab.id == tab_id) {
            hint
        } else {
            1 - hint
        }
    }

    fn drop_tab(&mut self, from_pane: usize, from: usize, to_pane: usize, slot: usize, copy: bool) {
        if from >= self.panes[from_pane].tabs.len() {
            return;
        }
        if copy {
            let source = &self.panes[from_pane].tabs[from];
            let (path, back, forward, alias) = (
                source.path.clone(),
                source.back.clone(),
                source.forward.clone(),
                source.alias.clone(),
            );
            let mut tab = self.make_tab(path);
            tab.back = back;
            tab.forward = forward;
            tab.alias = alias;
            let at = slot.min(self.panes[to_pane].tabs.len());
            self.panes[to_pane].tabs.insert(at, tab);
            self.panes[to_pane].active = at;
            self.start_list(to_pane, at, true);
            self.set_status("已复制标签", false);
        } else if from_pane == to_pane {
            let at = crate::tabs::reorder(&mut self.panes[to_pane].tabs, from, slot);
            self.panes[to_pane].active = at;
        } else {
            let keep = self.panes[from_pane].tabs[self.panes[from_pane].active_index()].id;
            let [left, right] = &mut self.panes;
            let (src, dst) = if from_pane == 0 {
                (&mut left.tabs, &mut right.tabs)
            } else {
                (&mut right.tabs, &mut left.tabs)
            };
            match crate::tabs::move_between(src, from, dst, slot) {
                Ok(at) => {
                    self.panes[to_pane].active = at;
                    let ids: Vec<u64> = self.panes[from_pane].tabs.iter().map(|tab| tab.id).collect();
                    let fallback = self.panes[from_pane].active;
                    self.panes[from_pane].active = crate::tabs::keep_active(&ids, keep, fallback);
                    self.active = to_pane;
                    self.set_status("已把标签移到另一栏", false);
                }
                Err(err) => {
                    self.set_status(err, true);
                    return;
                }
            }
        }
        self.dirty = true;
    }

    fn active_tab_mut(&mut self, pane: usize) -> &mut Tab {
        let index = self.panes[pane].active_index();
        &mut self.panes[pane].tabs[index]
    }

    fn size_flag(&self, tab_id: u64) -> Option<Arc<AtomicU64>> {
        self.size_flags
            .iter()
            .find(|(_, id, _)| *id == tab_id)
            .map(|(_, _, flag)| Arc::clone(flag))
    }

    fn set_status(&mut self, text: impl Into<String>, error: bool) {
        self.status = text.into();
        self.status_error = error;
        let time = chrono::Local::now().format("%H:%M:%S").to_string();
        self.notices.push(time, &self.status, error);
        if self.show_notices {
            self.notices.unread_errors = 0;
        }
    }

    fn to_session(&self) -> Session {
        Session {
            theme: self.theme_name.clone(),
            font: self.font.clone(),
            font_size: self.font_size,
            density: self.density.clone(),
            show_hidden: self.show_hidden,
            split: self.split,
            single_pane: self.single_pane,
            hide_sidebar: self.hide_sidebar,
            dialog_bookmarks: self.dialog_bookmarks.clone(),
            favorites: self.favorites.clone(),
            view_overrides: self.view_overrides.clone(),
            download_command: self.download_command.clone(),
            phone_path: self.phone_path.clone(),
            cloud_path: self.cloud_path.clone(),
            tags: self.tags.clone(),
            image_tool: self.image_tool.clone(),
            custom_views: self.custom_views.clone(),
            active_view: self.active_view.clone(),
            recent: self.recent.clone(),
            recent_limit: self.recent_limit,
            close_window_on_last_tab: self.close_window_on_last_tab,
            show_toolbar: self.show_toolbar,
            layout: self.layout,
            prefs: self.prefs.clone(),
            list_fields: crate::columns::labels(&self.list_fields),
            recent_targets: self.recent_targets.clone(),
            sidebar_order: self.sidebar_order.clone(),
            group_renames: self.group_renames.clone(),
            panes: [0, 1].map(|pane| crate::config::PaneSave {
                tabs: self.panes[pane]
                    .tabs
                    .iter()
                    .map(|tab| tab.path.clone())
                    .collect(),
                active: self.panes[pane].active_index(),
                aliases: self.panes[pane]
                    .tabs
                    .iter()
                    .map(|tab| tab.alias.clone())
                    .collect(),
                used: self.panes[pane].tabs.iter().map(|tab| tab.last_used).collect(),
                strip_collapsed: self.panes[pane]
                    .tabs
                    .iter()
                    .map(|tab| tab.strip_collapsed)
                    .collect(),
            }),
            active: self.active,
        }
    }

    fn persist(&mut self) {
        // 单元测试不碰真实的会话文件。
        if cfg!(test) {
            return;
        }
        match crate::merge::save_merged(&config::session_path(), &self.shared_base, self.to_session()) {
            Ok(written) => {
                self.shared_base = crate::merge::Shared::of(&written);
                if self.favorites != written.favorites {
                    self.favorites = written.favorites;
                }
                self.recent = written.recent;
                self.group_renames = written.group_renames;
            }
            Err(err) => self.set_status(err, true),
        }
        self.dirty = false;
    }
}

fn blocks_when_busy(event: &Ev) -> bool {
    matches!(
        event,
        Ev::Trash(_)
            | Ev::DoDelete
            | Ev::CopyToOther(_)
            | Ev::MoveToOther(_)
            | Ev::Paste { .. }
            | Ev::Drop { .. }
            | Ev::NewFolder(_)
            | Ev::NewFolderFromSelection(_)
            | Ev::NewFile(_)
            | Ev::CommitRename(_)
            | Ev::Duplicate(_)
            | Ev::CompressSelection(_)
            | Ev::ExtractSelection
    )
}

fn noted(result: Result<String, String>) -> Result<(String, Vec<PathBuf>), String> {
    result.map(|message| (message, Vec::new()))
}

/// 在 `dir` 打开终端。`choice` 空就自动找；是已知终端的名字就只试它；否则当命令行交给 sh。
fn open_terminal(dir: &Path, choice: &str) -> Result<(), String> {
    if !dir.is_dir() {
        return Err("当前路径不是文件夹".to_string());
    }
    let choice = choice.trim();
    if crate::prefs::is_custom_terminal(choice) {
        #[cfg(windows)]
        {
            let line = crate::prefs::custom_terminal_line(choice, dir);
            return Command::new("cmd")
                .args(["/C", &line])
                .current_dir(dir)
                .env("FOLIO_DIR", dir)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .map(|_| ())
                .map_err(|err| format!("无法运行终端命令：{err}"));
        }
        #[cfg(not(windows))]
        {
            let line = crate::prefs::custom_terminal_line(choice, dir);
            return Command::new("sh")
                .arg("-c")
                .arg(line)
                .current_dir(dir)
                .env("FOLIO_DIR", dir)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .map(|_| ())
                .map_err(|err| format!("无法运行终端命令：{err}"));
        }
    }
    let only = [choice];
    #[cfg(windows)]
    let default_list: &[&str] = &crate::prefs::WIN_TERMINALS;
    #[cfg(not(windows))]
    let default_list: &[&str] = &crate::prefs::TERMINALS;
    let list: &[&str] = if choice.is_empty() { default_list } else { &only };
    for bin in list.iter().copied() {
        let mut cmd = Command::new(bin);
        #[cfg(windows)]
        {
            if bin.eq_ignore_ascii_case("wt.exe") || bin.eq_ignore_ascii_case("wt") {
                cmd.args(["-d", &dir.to_string_lossy()]);
            } else if bin.to_ascii_lowercase().contains("powershell") || bin.eq_ignore_ascii_case("pwsh.exe") {
                cmd.args(["-NoExit", "-Command", &format!("Set-Location -LiteralPath '{}'", dir.display())]);
            } else {
                cmd.current_dir(dir);
            }
        }
        #[cfg(not(windows))]
        {
            cmd.current_dir(dir);
        }
        match cmd
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(_) => return Ok(()),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => continue,
            Err(err) => return Err(format!("无法打开终端：{err}")),
        }
    }
    Err("找不到终端程序".to_string())
}

pub(crate) fn rename_target_of(tab: &Tab) -> Option<PathBuf> {
    rename_target(tab)
}

fn rename_target(tab: &Tab) -> Option<PathBuf> {
    if let Some(cursor) = &tab.cursor {
        if tab.selected.contains(cursor) {
            return Some(cursor.clone());
        }
    }
    let ordered = model::selected_ordered(tab);
    if ordered.len() == 1 {
        ordered.into_iter().next()
    } else if ordered.len() > 1 {
        None
    } else {
        None
    }
}

fn open_file(path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        Command::new("cmd")
            .args(["/C", "start", "", &path.to_string_lossy()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map(|_| ())
            .map_err(|err| format!("无法打开：{err}"))
    }
    #[cfg(not(windows))]
    {
        Command::new("xdg-open")
            .arg(path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map(|_| ())
            .map_err(|err| format!("无法打开：{err}"))
    }
}

fn empty_pane() -> Pane {
    Pane {
        tabs: Vec::new(),
        active: 0,
    }
}

fn install_fonts(ctx: &Context) -> Vec<String> {
    let mut loaded = Vec::new();
    let mut want_default = true;
    for face in crate::fonts::discover() {
        if add_face(ctx, face.family, &face.path, face.index, want_default) {
            loaded.push(face.label.to_string());
            want_default = false;
        }
    }
    loaded
}

fn add_face(ctx: &Context, family: &str, path: &std::path::Path, index: u32, also_default: bool) -> bool {
    let Ok(bytes) = std::fs::read(path) else {
        return false;
    };
    let mut data = FontData::from_owned(bytes);
    data.index = index;
    data.tweak = FontTweak::default();
    let mut families = vec![InsertFontFamily {
        family: FontFamily::Name(family.into()),
        priority: FontPriority::Highest,
    }];
    if also_default {
        families.push(InsertFontFamily {
            family: FontFamily::Proportional,
            priority: FontPriority::Highest,
        });
        families.push(InsertFontFamily {
            family: FontFamily::Monospace,
            priority: FontPriority::Highest,
        });
    }
    ctx.add_font(FontInsert::new(family, data, families));
    true
}

fn apply_style(ctx: &Context, palette: &Palette, metrics: &theme::Metrics, family: FontFamily, prefs: &crate::prefs::Prefs) {
    let mut style = (*ctx.global_style()).clone();
    let font = |size: f32| FontId::new(size, family.clone());
    style.text_styles.insert(TextStyle::Body, font(metrics.body));
    style.text_styles.insert(TextStyle::Button, font(metrics.button));
    style.text_styles.insert(TextStyle::Small, font(metrics.small));
    style.text_styles.insert(TextStyle::Heading, font(metrics.heading));
    style.text_styles.insert(TextStyle::Monospace, font(metrics.small));
    style.spacing.item_spacing = egui::vec2(metrics.gap * 0.75, metrics.item_y);
    style.spacing.button_padding =
        egui::vec2((metrics.gap + 2.0).clamp(6.0, 14.0), (metrics.item_y * 0.75 + 1.0).max(2.0));
    style.spacing.interact_size = egui::vec2(40.0, metrics.interact);
    style.spacing.icon_width = (metrics.body * 0.95).clamp(12.0, 18.0);
    style.spacing.icon_width_inner = (style.spacing.icon_width * 0.55).max(7.0);
    style.spacing.icon_spacing = (metrics.gap * 0.5).clamp(3.0, 8.0);
    style.spacing.window_margin = egui::Margin::same((metrics.margin + 4.0).round() as i8);
    style.spacing.menu_margin = egui::Margin::same((metrics.margin * 0.6).round().clamp(4.0, 10.0) as i8);
    style.spacing.scroll = match prefs.scroll_bars {
        crate::prefs::ScrollBars::Thin => egui::style::ScrollStyle::thin(),
        crate::prefs::ScrollBars::Solid => egui::style::ScrollStyle::solid(),
        crate::prefs::ScrollBars::Floating => egui::style::ScrollStyle::floating(),
    };
    style.animation_time = prefs.animation_secs();
    style.visuals = theme::visuals(palette);
    let style = std::sync::Arc::new(style);
    ctx.set_global_style(style.clone());
    ctx.set_style_of(egui::Theme::Dark, style.clone());
    ctx.set_style_of(egui::Theme::Light, style);
}

impl eframe::App for FolioApp {
    fn logic(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.logic_frame(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        crate::view::draw(self, ui);
    }

    fn save(&mut self, _storage: &mut dyn eframe::Storage) {
        let _ = self.dirty;
        self.persist();
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if self.prefs.clear_history_on_exit && !self.recent.is_empty() {
            self.recent.clear();
            self.persist();
        }
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        self.palette().bg.to_normalized_gamma_f32()
    }
}

/// Esc 关闭所有开着的弹出层（面包屑 › / … 下拉、各种右键菜单、组合框）。
/// 关了就返回 true，并且这次 Esc 已被消耗。
pub(crate) fn close_popups_on_escape(ctx: &Context) -> bool {
    if !egui::Popup::is_any_open(ctx) {
        return false;
    }
    let pressed = ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape));
    if pressed {
        egui::Popup::close_all(ctx);
    }
    pressed
}

/// 会打开一个文字输入框的快捷键。
#[derive(Clone, Copy, Debug, PartialEq)]
enum TextOpener {
    /// F2、新建文件夹、新建文件：打开重命名框。
    Rename,
    /// 路径栏、搜索框之类：输入框这一帧就画出来，剩下的键原样留给它。
    Field,
}

fn text_opener(event: &Event) -> Option<TextOpener> {
    let Event::Key { key, pressed: true, modifiers, .. } = event else {
        return None;
    };
    let cmd = modifiers.command || modifiers.ctrl;
    match key {
        Key::F2 if !modifiers.any() => Some(TextOpener::Rename),
        Key::N if cmd && (modifiers.shift || modifiers.alt) => Some(TextOpener::Rename),
        Key::L | Key::F if cmd && !modifiers.shift && !modifiers.alt => Some(TextOpener::Field),
        Key::D if modifiers.alt && !cmd && !modifiers.shift => Some(TextOpener::Field),
        _ => None,
    }
}

/// 把这一帧里第一个「打开输入框」的键之后的事件拿出来。
fn split_at_text_opener(input: &mut egui::InputState) -> (Vec<Event>, Option<TextOpener>) {
    match input.events.iter().position(|event| text_opener(event).is_some()) {
        Some(at) => {
            let opener = text_opener(&input.events[at]);
            (input.events.split_off(at + 1), opener)
        }
        None => (Vec::new(), None),
    }
}

/// 能当文字输进文件名的内容（排除控制字符）。
fn typable(text: &str) -> bool {
    !text.is_empty() && !text.chars().any(|ch| ch.is_control())
}

/// 这一帧画界面时某一栏的输入框情况，由 view 填写。
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct FieldSeen {
    pub rename_drawn: bool,
    /// 画重命名框时它已经拿着焦点：这一帧的字已经由输入框自己处理了。
    pub rename_live: bool,
    pub path_drawn: bool,
    pub path_live: bool,
}

/// 按顺序取出输入框没接住的字；遇到回车或 Esc 就停下并记下来，后面的事件留着。
fn take_field_keys(input: &mut egui::InputState, typed: &mut String, finish: &mut Option<Key>) {
    let mut keep = Vec::with_capacity(input.events.len());
    let mut done = false;
    for event in std::mem::take(&mut input.events) {
        if done {
            keep.push(event);
            continue;
        }
        match &event {
            Event::Text(text) if typable(text) => typed.push_str(text),
            Event::Key { key: key @ (Key::Enter | Key::Escape), pressed: true, modifiers, .. }
                if !modifiers.any() =>
            {
                *finish = Some(*key);
                done = true;
            }
            _ => keep.push(event),
        }
    }
    input.events = keep;
}

#[cfg(test)]
mod tests {
    use super::close_popups_on_escape;
    use eframe::egui::{self, Event, Key, Modifiers, RawInput};

    fn escape_input() -> RawInput {
        RawInput {
            events: vec![Event::Key {
                key: Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
            ..Default::default()
        }
    }

    #[test]
    fn escape_closes_open_popup_and_is_consumed() {
        let ctx = egui::Context::default();
        let popup = egui::Id::unique("test-popup");
        let mut output = ctx.run_ui(escape_input(), |ui| {
            egui::Popup::open_id(ui.ctx(), popup);
            assert!(egui::Popup::is_any_open(ui.ctx()));
            assert!(close_popups_on_escape(ui.ctx()));
            assert!(!egui::Popup::is_id_open(ui.ctx(), popup));
            // 同一帧里后面的 Esc 处理（清除选择等）看不到这次按键。
            assert!(!ui.input(|i| i.key_pressed(Key::Escape)));
        });
        output.textures_delta.clear();
    }

    /// 和真实应用一样：前一帧里弹出的下拉菜单，下一帧开头（画界面之前）按 Esc 关掉。
    #[test]
    fn escape_closes_menu_opened_in_previous_frame() {
        let ctx = egui::Context::default();
        let mut frame_no = 0;
        // 画一帧，返回这帧下拉是否画出来了。
        let mut draw = |input: RawInput, before: &mut dyn FnMut(&egui::Context)| -> bool {
            let mut shown = false;
            let mut output = ctx.run_ui(input, |ui| {
                before(ui.ctx());
                let button = ui.button("›");
                // 第一帧相当于用户点开了 ›，之后交给 egui 记忆里的开关状态。
                let open = (frame_no == 0).then_some(egui::SetOpenCommand::Bool(true));
                frame_no += 1;
                shown = egui::Popup::menu(&button)
                    .open_memory(open)
                    .show(|ui| ui.label("子文件夹"))
                    .is_some();
            });
            output.textures_delta.clear();
            shown
        };
        assert!(draw(RawInput::default(), &mut |_| {}));
        assert!(draw(RawInput::default(), &mut |_| {}), "下拉应该一直开着");
        let mut closed = false;
        let shown = draw(escape_input(), &mut |ctx| closed = close_popups_on_escape(ctx));
        assert!(closed);
        assert!(!shown, "按 Esc 的这一帧下拉就不再画出来");
        assert!(!draw(RawInput::default(), &mut |_| {}));
    }

    #[test]
    fn escape_without_popup_is_left_for_other_handlers() {
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(escape_input(), |ui| {
            assert!(!close_popups_on_escape(ui.ctx()));
            assert!(ui.input(|i| i.key_pressed(Key::Escape)));
        });
        output.textures_delta.clear();
    }

    // ── 文字输入框和快捷键：模拟真实键盘输入 ──────────────────────────────

    use super::{Ev, FolioApp};
    use std::path::{Path, PathBuf};

    fn key(key: Key, modifiers: Modifiers) -> Event {
        Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }
    }

    fn text(s: &str) -> Event {
        Event::Text(s.to_string())
    }

    struct Sim {
        ctx: egui::Context,
        app: FolioApp,
        root: PathBuf,
    }

    impl Sim {
        fn new(name: &str) -> Self {
            let root = std::env::temp_dir().join(format!("folio-keys-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(root.join("sub")).unwrap();
            std::fs::write(root.join("alpha.txt"), "a").unwrap();
            std::fs::write(root.join("bravo.md"), "b").unwrap();
            let mut session = crate::config::Session::default();
            for pane in &mut session.panes {
                pane.tabs = vec![root.clone()];
                pane.active = 0;
                pane.aliases.clear();
                pane.used.clear();
                pane.strip_collapsed.clear();
            }
            session.active = 0;
            let ctx = egui::Context::default();
            let app = FolioApp::with_session(&ctx, session, None, crate::cli::Args::default());
            let mut sim = Sim { ctx, app, root };
            sim.wait_listed();
            sim
        }

        /// 跑一帧：和 eframe 一样先 logic（收快捷键）再画界面，界面里产生的事件帧末应用。
        fn frame(&mut self, events: Vec<Event>) {
            let input = RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280.0, 800.0),
                )),
                events,
                ..Default::default()
            };
            let app = &mut self.app;
            let mut output = self.ctx.run_ui(input, |ui| {
                app.logic_frame(ui.ctx());
                crate::view::draw(app, ui);
            });
            output.textures_delta.clear();
        }

        fn wait_listed(&mut self) {
            for _ in 0..300 {
                self.frame(Vec::new());
                let tab = self.tab();
                if !tab.loading && tab.entries.len() >= 3 && self.app.panes[1].tabs[0].entries.len() >= 3 {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            panic!("列表没加载出来");
        }

        fn tab(&self) -> &crate::model::Tab {
            let pane = &self.app.panes[self.app.active];
            &pane.tabs[pane.active_index()]
        }

        fn select(&mut self, name: &str) {
            let path = self.root.join(name);
            let pane = self.app.active;
            let index = self.app.panes[pane].active_index();
            let tab = &mut self.app.panes[pane].tabs[index];
            tab.selected = [path.clone()].into_iter().collect();
            tab.cursor = Some(path.clone());
            tab.anchor = Some(path);
        }

        fn rename_buf(&self) -> Option<String> {
            self.tab().renaming.as_ref().map(|state| state.buf.clone())
        }

        fn selected(&self) -> Vec<PathBuf> {
            let mut paths: Vec<_> = self.tab().selected.iter().cloned().collect();
            paths.sort();
            paths
        }
    }

    impl Drop for Sim {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    fn exists(path: &Path) -> bool {
        path.exists()
    }

    /// F2 和后面的字在同一帧到达：一个字都不能丢，也不能进「打字筛选」。
    #[test]
    fn f2_and_text_in_the_same_frame_all_reach_the_rename_field() {
        let mut sim = Sim::new("f2");
        sim.select("alpha.txt");
        sim.frame(vec![key(Key::F2, Modifiers::NONE), text("b"), text("eta")]);
        assert_eq!(sim.rename_buf().as_deref(), Some("beta.txt"), "主名被选中，打字替换它");
        assert!(sim.tab().filter.is_empty(), "字漏进了打字筛选：{:?}", sim.tab().filter);
        sim.frame(vec![text("2")]);
        assert_eq!(sim.rename_buf().as_deref(), Some("beta2.txt"));
        sim.frame(vec![key(Key::Enter, Modifiers::NONE)]);
        sim.wait_listed();
        assert!(exists(&sim.root.join("beta2.txt")));
        assert!(!exists(&sim.root.join("alpha.txt")));
    }

    /// 工具栏「重命名」在帧末才生效：下一帧（由第一个键触发）的字也要进输入框。
    #[test]
    fn first_key_after_toolbar_rename_reaches_the_field() {
        let mut sim = Sim::new("toolbar");
        sim.select("bravo.md");
        sim.frame(Vec::new());
        sim.app.apply(Ev::BeginRename(0));
        sim.frame(vec![text("c"), text("harlie")]);
        assert_eq!(sim.rename_buf().as_deref(), Some("charlie.md"));
        assert!(sim.tab().filter.is_empty());
    }

    /// 新建文件夹后重命名框要等列表刷新才出现；这期间敲的字先收着，Backspace 也不能跳到上级。
    #[test]
    fn typing_right_after_new_folder_names_it() {
        let mut sim = Sim::new("newfolder");
        let before = sim.tab().path.clone();
        sim.frame(vec![
            key(Key::N, Modifiers::COMMAND | Modifiers::SHIFT),
            text("f"),
            text("olio-scratch"),
        ]);
        sim.frame(vec![key(Key::Backspace, Modifiers::NONE)]);
        assert_eq!(sim.tab().path, before, "Backspace 被当成了「上级目录」");
        for _ in 0..100 {
            sim.frame(Vec::new());
            if sim.tab().renaming.as_ref().is_some_and(|state| !state.focus) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let buf = sim.rename_buf().unwrap();
        assert!(buf.starts_with("folio-scratc"), "重命名框里是 {buf:?}");
        assert!(sim.tab().filter.is_empty());
    }

    /// 路径栏里 Ctrl+A 是全选文字，不是全选文件；Backspace/Home/方向键也不动文件列表。
    #[test]
    fn ctrl_a_and_editing_keys_in_path_edit_leave_the_file_list_alone() {
        let mut sim = Sim::new("pathedit");
        sim.select("alpha.txt");
        let selected = sim.selected();
        let path = sim.tab().path.clone();
        // 面包屑点击和 Ctrl+L 一样：帧末打开路径栏，下一帧第一个键就是 Ctrl+A。
        sim.app.apply(Ev::BeginPathEdit(0));
        sim.frame(vec![key(Key::A, Modifiers::COMMAND)]);
        assert_eq!(sim.selected(), selected, "Ctrl+A 全选了文件");
        assert!(sim.ctx.text_edit_focused(), "路径栏应该拿着焦点");
        let id = sim.ctx.memory(|memory| memory.focused()).unwrap();
        let state = egui::TextEdit::load_state(&sim.ctx, id).unwrap();
        let range = state.cursor.char_range().unwrap();
        let full = path.display().to_string().chars().count();
        assert_eq!((range.primary.index.0.min(range.secondary.index.0), range.primary.index.0.max(range.secondary.index.0)), (0, full), "Ctrl+A 应该全选路径文字");
        for (k, m) in [
            (Key::Backspace, Modifiers::NONE),
            (Key::Home, Modifiers::NONE),
            (Key::ArrowDown, Modifiers::NONE),
            (Key::Delete, Modifiers::NONE),
        ] {
            sim.frame(vec![key(k, m)]);
        }
        sim.frame(vec![text("x")]);
        assert_eq!(sim.selected(), selected);
        assert_eq!(sim.tab().path, path, "路径栏里的键让列表换了目录");
        assert!(sim.tab().filter.is_empty());
        assert_eq!(sim.tab().path_edit.as_deref(), Some("x"));
    }

    /// Ctrl+L 和 Ctrl+A 挤在同一帧里也一样。
    #[test]
    fn ctrl_l_then_ctrl_a_in_one_frame_selects_path_text_not_files() {
        let mut sim = Sim::new("ctrll");
        sim.select("bravo.md");
        let selected = sim.selected();
        sim.frame(vec![key(Key::L, Modifiers::COMMAND), key(Key::A, Modifiers::COMMAND), text("/")]);
        assert_eq!(sim.selected(), selected);
        assert_eq!(sim.tab().path_edit.as_deref(), Some("/"));
        assert!(sim.tab().filter.is_empty());
    }

    impl Sim {
        /// 一帧里先到的键，再加上这一帧界面里点出来的事件（工具栏按钮在松开鼠标时才算点击，帧末才生效）。
        fn frame_with_click(&mut self, events: Vec<Event>, click: Ev) {
            self.app.test_ui_events.push(click);
            self.frame(events);
        }

        fn settle_listing(&mut self) {
            for _ in 0..100 {
                self.frame(Vec::new());
                if !self.tab().loading {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            for _ in 0..5 {
                self.frame(Vec::new());
            }
        }
    }

    /// 工具栏「新建文件」：点击和紧接着敲的字落在同一帧。字不能进筛选、也不能被新建时的清筛选吃掉。
    #[test]
    fn toolbar_new_file_click_and_text_in_the_same_frame() {
        let mut sim = Sim::new("tbfile");
        sim.frame_with_click(vec![text("b"), text("e")], Ev::NewFile(0));
        assert!(sim.tab().filter.is_empty(), "字进了筛选：{:?}", sim.tab().filter);
        sim.frame(vec![text("ta-note")]);
        sim.settle_listing();
        assert_eq!(sim.rename_buf().as_deref(), Some("beta-note.txt"));
        sim.frame(vec![key(Key::Enter, Modifiers::NONE)]);
        sim.settle_listing();
        assert!(exists(&sim.root.join("beta-note.txt")));
    }

    /// 工具栏「新建文件夹」后列表还没刷出来就敲完并回车。
    #[test]
    fn toolbar_new_folder_typed_and_entered_before_the_row_shows() {
        let mut sim = Sim::new("tbdir");
        sim.frame_with_click(vec![text("d")], Ev::NewFolder(0));
        sim.frame(vec![text("elta"), key(Key::Enter, Modifiers::NONE)]);
        sim.settle_listing();
        assert!(sim.tab().renaming.is_none());
        assert!(exists(&sim.root.join("delta")), "没按输入的名字建好");
        assert!(sim.tab().filter.is_empty());
    }

    /// 点地址栏（帧末打开）和敲字、回车在同一帧：字进路径栏，回车跳转。
    #[test]
    fn path_click_text_and_enter_in_one_frame() {
        let mut sim = Sim::new("pathclick");
        let target = sim.root.join("sub");
        sim.frame_with_click(vec![text("/s")], Ev::BeginPathEdit(0));
        assert_eq!(sim.tab().path_edit.as_deref(), Some(format!("{}/s", sim.root.display()).as_str()));
        sim.frame(vec![text("ub"), key(Key::Enter, Modifiers::NONE)]);
        sim.settle_listing();
        assert_eq!(sim.tab().path, target);
        assert!(sim.tab().filter.is_empty());
        assert!(sim.tab().path_edit.is_none(), "路径栏还开着：{:?}", sim.tab().path_edit);
        assert!(sim.tab().path.starts_with(&sim.root), "跳到了 {:?}", sim.tab().path);
    }

    /// Ctrl+L、打字、回车挤在同一帧：输入框这帧得到又失去焦点，也要提交，不能挂着不动。
    #[test]
    fn ctrl_l_text_enter_in_one_frame_navigates() {
        let mut sim = Sim::new("ctrllenter");
        let target = sim.root.join("sub");
        sim.frame(vec![
            key(Key::L, Modifiers::COMMAND),
            key(Key::A, Modifiers::COMMAND),
            text(&target.display().to_string()),
            key(Key::Enter, Modifiers::NONE),
        ]);
        sim.settle_listing();
        assert_eq!(sim.tab().path, target);
        assert!(sim.tab().path_edit.is_none());
    }

    /// 路径栏里 Esc 是取消，不是提交。
    #[test]
    fn escape_in_path_edit_cancels() {
        let mut sim = Sim::new("pathesc");
        let before = sim.tab().path.clone();
        sim.frame(vec![key(Key::L, Modifiers::COMMAND)]);
        sim.frame(vec![key(Key::A, Modifiers::COMMAND), text("/no/such/place")]);
        sim.frame(vec![key(Key::Escape, Modifiers::NONE)]);
        sim.settle_listing();
        assert!(sim.tab().path_edit.is_none());
        assert_eq!(sim.tab().path, before);
        assert!(!sim.app.status_error, "Esc 提交了路径：{}", sim.app.status);
    }

    /// 重命名框里 Esc 取消，不改名。
    #[test]
    fn escape_in_rename_cancels() {
        let mut sim = Sim::new("renesc");
        sim.select("alpha.txt");
        sim.frame(vec![key(Key::F2, Modifiers::NONE)]);
        sim.frame(vec![text("zzz")]);
        sim.frame(vec![key(Key::Escape, Modifiers::NONE)]);
        sim.settle_listing();
        assert!(sim.tab().renaming.is_none());
        assert!(exists(&sim.root.join("alpha.txt")));
        assert!(!exists(&sim.root.join("zzz.txt")));
    }

    /// 打字中途重命名框的焦点被 egui 清掉（比如那一行有一帧没画出来）：字不丢、不进筛选，焦点回来。
    #[test]
    fn rename_keeps_typing_when_focus_drops_for_a_frame() {
        let mut sim = Sim::new("renfocus");
        sim.select("alpha.txt");
        sim.frame(vec![key(Key::F2, Modifiers::NONE), text("g")]);
        sim.frame(vec![text("am")]);
        let id = sim.ctx.memory(|memory| memory.focused()).expect("重命名框应该有焦点");
        sim.ctx.memory_mut(|memory| memory.surrender_focus(id));
        sim.frame(vec![text("m")]);
        assert!(sim.tab().filter.is_empty(), "字进了筛选：{:?}", sim.tab().filter);
        sim.frame(vec![text("a")]);
        assert_eq!(sim.rename_buf().as_deref(), Some("gamma.txt"));
        assert!(sim.ctx.text_edit_focused(), "焦点没回到重命名框");
    }

    /// 路径栏打字中途焦点被清掉：字按顺序接上。
    #[test]
    fn path_edit_keeps_typing_when_focus_drops_for_a_frame() {
        let mut sim = Sim::new("pathfocus");
        sim.frame(vec![key(Key::L, Modifiers::COMMAND), key(Key::A, Modifiers::COMMAND), text("/tm")]);
        let id = sim.ctx.memory(|memory| memory.focused()).expect("路径栏应该有焦点");
        sim.ctx.memory_mut(|memory| memory.surrender_focus(id));
        sim.frame(vec![text("p/fo")]);
        sim.frame(vec![text("lio")]);
        assert_eq!(sim.tab().path_edit.as_deref(), Some("/tmp/folio"));
        assert!(sim.tab().filter.is_empty());
    }

    /// 「路径不存在」之类的红字在下一次成功跳转后消失。
    #[test]
    fn status_error_clears_after_successful_navigation() {
        let mut sim = Sim::new("staterr");
        sim.frame(vec![key(Key::L, Modifiers::COMMAND), key(Key::A, Modifiers::COMMAND), text("/no/such/place"), key(Key::Enter, Modifiers::NONE)]);
        sim.settle_listing();
        assert!(sim.app.status_error);
        let target = sim.root.join("sub");
        sim.frame(vec![key(Key::L, Modifiers::COMMAND), key(Key::A, Modifiers::COMMAND), text(&target.display().to_string()), key(Key::Enter, Modifiers::NONE)]);
        sim.settle_listing();
        assert_eq!(sim.tab().path, target);
        assert!(!sim.app.status_error, "红字还在：{}", sim.app.status);
    }

    /// 没有输入框开着时，打的字照常进筛选。
    #[test]
    fn plain_typing_still_filters() {
        let mut sim = Sim::new("filter");
        sim.frame(vec![text("br")]);
        assert_eq!(sim.tab().filter, "br");
    }

    #[test]
    fn rename_selection_picks_the_stem() {
        use crate::model::{rename_selection, RenameState};
        assert_eq!(rename_selection("报告.final.pdf", false), (0, 8));
        assert_eq!(rename_selection(".bashrc", false), (0, 7));
        assert_eq!(rename_selection("a.b", true), (0, 3));
        let mut state = RenameState::new(PathBuf::from("/x/alpha.txt"), "alpha.txt".into(), false);
        state.type_text("b");
        state.type_text("é");
        assert_eq!(state.buf, "bé.txt");
        assert_eq!(state.cursor, Some(2));
    }

    fn entry(name: &str) -> crate::model::Entry {
        crate::model::Entry {
            name: name.to_string(),
            path: PathBuf::from(name),
            is_dir: false,
            is_symlink: false,
            size: None,
            size_kind: crate::model::SizeKind::Pending,
            modified: None,
            created: None,
            accessed: None,
            mode: None,
            uid: None,
            items: None,
        }
    }

    fn tab_sel(names: &[&str], selected: &[&str], cursor: Option<&str>) -> crate::model::Tab {
        let mut tab = crate::model::Tab::new(1, PathBuf::from("/tmp"));
        tab.entries = names.iter().copied().map(entry).collect();
        tab.selected = selected.iter().map(|name| PathBuf::from(*name)).collect();
        tab.cursor = cursor.map(PathBuf::from);
        tab
    }

    /// F2 / 菜单「重命名」共用 rename_target：焦点在选中集里就改那一项。
    #[test]
    fn rename_target_uses_focused_item_in_the_selection() {
        let tab = tab_sel(&["a.txt", "b.txt", "c.txt"], &["a.txt", "c.txt"], Some("c.txt"));
        assert_eq!(super::rename_target(&tab), Some(PathBuf::from("c.txt")));
    }

    #[test]
    fn rename_target_single_selection_without_cursor() {
        let tab = tab_sel(&["a.txt", "b.txt"], &["b.txt"], None);
        assert_eq!(super::rename_target(&tab), Some(PathBuf::from("b.txt")));
    }

    #[test]
    fn rename_target_none_when_multiselect_and_cursor_not_in_selection() {
        let tab = tab_sel(&["a.txt", "b.txt", "c.txt"], &["a.txt", "b.txt"], Some("c.txt"));
        assert_eq!(super::rename_target(&tab), None);
        let tab = tab_sel(&["a.txt", "b.txt"], &["a.txt", "b.txt"], None);
        assert_eq!(super::rename_target(&tab), None);
        let tab = tab_sel(&["a.txt"], &[], Some("a.txt"));
        assert_eq!(super::rename_target(&tab), None);
        let tab = tab_sel(&["a.txt"], &[], None);
        assert_eq!(super::rename_target(&tab), None);
    }

    #[test]
    fn f2_is_the_rename_text_opener_without_modifiers() {
        assert_eq!(super::text_opener(&key(Key::F2, Modifiers::NONE)), Some(super::TextOpener::Rename));
        assert_eq!(super::text_opener(&key(Key::F2, Modifiers::SHIFT)), None);
        assert_eq!(super::text_opener(&key(Key::F2, Modifiers::COMMAND)), None);
        assert_eq!(super::text_opener(&key(Key::F5, Modifiers::NONE)), None);
        assert_eq!(
            super::text_opener(&key(Key::N, Modifiers::COMMAND | Modifiers::SHIFT)),
            Some(super::TextOpener::Rename)
        );
    }

    /// F2 打开重命名框，行为与 BeginRename / 菜单「重命名」相同。
    #[test]
    fn f2_begins_rename_on_the_selected_item() {
        let mut sim = Sim::new("f2one");
        sim.select("alpha.txt");
        sim.frame(vec![key(Key::F2, Modifiers::NONE)]);
        assert_eq!(sim.rename_buf().as_deref(), Some("alpha.txt"));
        assert_eq!(sim.tab().renaming.as_ref().map(|s| s.path.clone()), Some(sim.root.join("alpha.txt")));
    }

    /// 多选且焦点在选中集内：只重命名焦点那一项。
    #[test]
    fn f2_with_multiselect_renames_the_focused_item() {
        let mut sim = Sim::new("f2multi");
        sim.select("alpha.txt");
        let pane = sim.app.active;
        let index = sim.app.panes[pane].active_index();
        let bravo = sim.root.join("bravo.md");
        sim.app.panes[pane].tabs[index].selected.insert(bravo);
        sim.frame(vec![key(Key::F2, Modifiers::NONE)]);
        assert_eq!(sim.rename_buf().as_deref(), Some("alpha.txt"));
    }

    /// 多选但焦点不在选中集内：不进入重命名，并给出提示。
    #[test]
    fn f2_with_multiselect_outside_focus_does_not_rename() {
        let mut sim = Sim::new("f2multi2");
        sim.select("alpha.txt");
        let pane = sim.app.active;
        let index = sim.app.panes[pane].active_index();
        {
            let tab = &mut sim.app.panes[pane].tabs[index];
            tab.selected.insert(sim.root.join("bravo.md"));
            tab.cursor = Some(sim.root.join("sub"));
        }
        sim.frame(vec![key(Key::F2, Modifiers::NONE)]);
        assert!(sim.tab().renaming.is_none());
        assert!(sim.app.status_error);
        assert_eq!(sim.app.status, "一次只能重命名一个");
    }

    /// 没有选中项时 F2 不打开重命名框。
    #[test]
    fn f2_without_selection_does_not_rename() {
        let mut sim = Sim::new("f2none");
        sim.frame(vec![key(Key::F2, Modifiers::NONE)]);
        assert!(sim.tab().renaming.is_none());
        assert!(sim.app.status_error);
        assert_eq!(sim.app.status, "请先选中要重命名的文件");
    }

    /// 重命名框开着时再按 F2，不能打断当前编辑，也不重新选中主名。
    #[test]
    fn f2_does_not_interrupt_an_open_rename_field() {
        let mut sim = Sim::new("f2again");
        sim.select("alpha.txt");
        sim.frame(vec![key(Key::F2, Modifiers::NONE)]);
        sim.frame(vec![text("beta")]);
        assert_eq!(sim.rename_buf().as_deref(), Some("beta.txt"));
        sim.frame(vec![key(Key::F2, Modifiers::NONE)]);
        assert_eq!(sim.rename_buf().as_deref(), Some("beta.txt"));
        assert!(sim.tab().renaming.is_some());
        assert!(sim.tab().filter.is_empty());
    }

    /// 路径栏正在输入时 F2 不打开重命名。
    #[test]
    fn f2_does_not_start_rename_during_path_edit() {
        let mut sim = Sim::new("f2path");
        sim.select("alpha.txt");
        sim.frame(vec![key(Key::L, Modifiers::COMMAND)]);
        assert!(sim.tab().path_edit.is_some());
        sim.frame(vec![key(Key::F2, Modifiers::NONE)]);
        assert!(sim.tab().path_edit.is_some(), "路径栏被关掉了");
        assert!(sim.tab().renaming.is_none(), "F2 打断了路径编辑");
    }

}
