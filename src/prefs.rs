//! 设置窗口照 OneCommander 的设置页重排后新加的偏好：大小 / 日期格式、隐藏规则、
//! 强调色、无障碍、预览和终端。这里只放能测的逻辑和存盘结构；界面在 view/prefs_ui.rs。
//!
//! 大小、日期和路径分隔符要在很多地方用（列表、属性、状态栏、后台线程），
//! 所以当前取值另外放一份在全局 `display()` 里，改设置时由应用更新。

use std::path::Path;
use std::sync::RwLock;
use std::time::SystemTime;

use chrono::{DateTime, Local, NaiveDateTime, Timelike};
use serde::{Deserialize, Serialize};

/// 大小怎么写。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SizeStyle {
    /// 「1.5 MB」：一位小数，整数时不写小数（原来的样子）。
    #[default]
    Short,
    /// 「1,234.56 MB」：两位小数，千分位逗号。
    Fixed,
    /// 「1,234,567,890」：字节数，千分位逗号，不写单位。
    Grouped,
    /// 「1 234 567 890 B」：字节数，千分位空格。
    Spaced,
}

impl SizeStyle {
    pub const ALL: [SizeStyle; 4] = [SizeStyle::Short, SizeStyle::Fixed, SizeStyle::Grouped, SizeStyle::Spaced];
}

/// 1 KB 是 1024 还是 1000 字节。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Units {
    #[default]
    Binary,
    Decimal,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DateStyle {
    /// 2021-01-31
    #[default]
    Ymd,
    /// 2021/01/31
    YmdSlash,
    /// 2021年1月31日
    Chinese,
    /// 31.01.2021
    Dmy,
    /// 01/31/2021
    Mdy,
}

impl DateStyle {
    pub const ALL: [DateStyle; 5] = [DateStyle::Ymd, DateStyle::YmdSlash, DateStyle::Chinese, DateStyle::Dmy, DateStyle::Mdy];

    pub fn label(self) -> &'static str {
        match self {
            DateStyle::Ymd => "yyyy-MM-dd",
            DateStyle::YmdSlash => "yyyy/MM/dd",
            DateStyle::Chinese => "yyyy年M月d日",
            DateStyle::Dmy => "dd.MM.yyyy",
            DateStyle::Mdy => "MM/dd/yyyy",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Clock {
    #[default]
    H24,
    /// 「下午 3:05」
    H12,
}

/// 滚动条样式，对应 egui 的三种 ScrollStyle。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScrollBars {
    /// 细条，悬停变粗（原来的样子）。
    #[default]
    Thin,
    /// 实心宽条，一直占位置。
    Solid,
    /// 浮在内容上，不用时淡出。
    Floating,
}

impl ScrollBars {
    pub const ALL: [ScrollBars; 3] = [ScrollBars::Thin, ScrollBars::Solid, ScrollBars::Floating];

    pub fn label(self) -> &'static str {
        match self {
            ScrollBars::Thin => "细",
            ScrollBars::Solid => "实心",
            ScrollBars::Floating => "浮动",
        }
    }
}

/// 面包屑里每层之间的分隔符（点它弹出子文件夹）。
pub const SEPARATORS: [&str; 6] = ["›", ">", "/", "»", "·", "|"];

/// 默认视图可选的几种，和 dirview 里的名字一致。
pub const VIEWS: [&str; 4] = ["列表", "缩略图", "分栏", "仅名称"];

/// 自动找终端时依次试这些（第一个是 Debian/Ubuntu 的系统默认终端）。
pub const TERMINALS: [&str; 12] = [
    "x-terminal-emulator",
    "gnome-terminal",
    "kgx",
    "konsole",
    "xfce4-terminal",
    "mate-terminal",
    "tilix",
    "alacritty",
    "kitty",
    "wezterm",
    "foot",
    "xterm",
];

/// Windows 上自动找终端时依次试这些。
pub const WIN_TERMINALS: [&str; 4] = [
    "wt.exe",
    "powershell.exe",
    "pwsh.exe",
    "cmd.exe",
];


/// 强调色色板（照 OneCommander 的色块，偏暗一点以配深色主题）。
pub const SWATCHES: [(u8, u8, u8); 30] = [
    (0xC2, 0x8B, 0x1E), (0xC7, 0x6B, 0x1F), (0xC0, 0x57, 0x2B), (0xA8, 0x55, 0x37), (0xB0, 0x44, 0x2E),
    (0xC0, 0x64, 0x5A), (0xB2, 0x4A, 0x55), (0xC4, 0x45, 0x50), (0xB2, 0x3A, 0x48), (0xB8, 0x2E, 0x66),
    (0xA8, 0x2C, 0x78), (0xA0, 0x2E, 0x8C), (0x95, 0x4A, 0x9E), (0x7E, 0x2C, 0x8A), (0x2E, 0x72, 0xB8),
    (0x1F, 0x5A, 0x9C), (0x5C, 0x6B, 0xC0), (0x6B, 0x5C, 0xA8), (0x7A, 0x5A, 0xB5), (0x8E, 0x55, 0xB8),
    (0x2B, 0x8A, 0xA0), (0x41, 0x91, 0xA1), (0x2E, 0x9A, 0x8C), (0x2E, 0x8B, 0x6B), (0x2F, 0xA0, 0x60),
    (0x3E, 0x8E, 0x3E), (0x6B, 0x8E, 0x23), (0x8A, 0x7A, 0x50), (0x6E, 0x72, 0x7A), (0x60, 0x91, 0xFF),
];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    /// 大小、日期、距今、文件数这几列用等宽字，数字上下对齐。
    pub mono_numbers: bool,
    /// 偶数行加一层淡底，0 表示不加（百分比，最多 20）。
    pub row_shading: u8,
    /// 列表里显示文件扩展名。
    pub show_ext: bool,
    /// 「类型」列显示着的时候，名字后面不再写扩展名。
    pub hide_ext_with_type: bool,
    /// 修改时间和「距今」按新旧上色。
    pub age_colors: bool,
    pub date_style: DateStyle,
    pub clock: Clock,
    pub size_style: SizeStyle,
    pub units: Units,
    /// 1 GB 以上的大小用醒目的颜色。
    pub big_highlight: bool,
    /// 后台量文件夹大小。
    pub dir_sizes: bool,
    /// 量文件夹大小时不进去的目录：以 / 开头按路径前缀，否则按某一级目录名（不分大小写）。
    pub dir_size_exclude: Vec<String>,
    pub animations: bool,
    /// 动画时长（毫秒）。
    pub anim_ms: u16,
    /// 跟随系统的深浅色：系统是深色就用「深色」，浅色就用「浅色」。
    pub follow_system_theme: bool,
    /// 自定义强调色「#RRGGBB」，空表示用主题自带的。
    pub accent: String,
    pub crumb_sep: String,
    pub scroll_bars: ScrollBars,
    /// 当前栏的边框粗细（像素）。
    pub active_border: f32,
    /// 不是当前栏时调暗多少（百分比，最多 60）。
    pub inactive_dim: u8,
    /// 这些开头的名字也算隐藏文件（逗号分开）。点开头的总是隐藏。
    pub hidden_prefixes: String,
    /// 这些扩展名的文件算隐藏文件。
    pub hidden_exts: String,
    /// 这些完整名字算隐藏文件。
    pub hidden_names: String,
    /// 没有单独设过视图的目录用什么视图。
    pub default_view: String,
    /// 子目录沿用父目录设过的视图。
    pub inherit_view: bool,
    /// 启动时恢复上次的标签。
    pub restore_tabs: bool,
    /// 侧栏显示「驱动器」。
    pub show_drives: bool,
    /// 侧栏显示「发现」（局域网里找到的设备）。
    pub show_network: bool,
    /// 侧栏显示「历史记录」。
    pub show_history: bool,
    /// 关窗口时清掉历史记录。
    pub clear_history_on_exit: bool,
    /// 终端：空表示自动找；`TERMINALS` 里的名字直接运行；别的当命令行交给 sh，`{dir}` 换成当前目录。
    pub terminal: String,
    /// 空格键打开 / 关闭预览。
    pub space_preview: bool,
    /// 预览和缩略图放大时用像素化（最近邻），不平滑。
    pub pixelated: bool,
    /// 额外当文本预览的扩展名。
    pub text_exts: String,
    /// 这些扩展名不生成缩略图。
    pub thumb_exclude: String,
}

pub const ANIM_MS_DEFAULT: u16 = 80;
pub const ANIM_MS_MAX: u16 = 500;
pub const ROW_SHADING_MAX: u8 = 20;
pub const INACTIVE_DIM_MAX: u8 = 60;
pub const BORDER_MAX: f32 = 4.0;

pub fn default_dir_size_exclude() -> Vec<String> {
    ["/proc", "/sys", "/dev", "/run"].iter().map(|item| item.to_string()).collect()
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            mono_numbers: false,
            row_shading: 0,
            show_ext: true,
            hide_ext_with_type: false,
            age_colors: true,
            date_style: DateStyle::Ymd,
            clock: Clock::H24,
            size_style: SizeStyle::Short,
            units: Units::Binary,
            big_highlight: false,
            dir_sizes: true,
            dir_size_exclude: default_dir_size_exclude(),
            animations: true,
            anim_ms: ANIM_MS_DEFAULT,
            follow_system_theme: false,
            accent: String::new(),
            crumb_sep: SEPARATORS[0].to_string(),
            scroll_bars: ScrollBars::Thin,
            active_border: 1.0,
            inactive_dim: 0,
            hidden_prefixes: String::new(),
            hidden_exts: String::new(),
            hidden_names: String::new(),
            default_view: VIEWS[0].to_string(),
            inherit_view: true,
            restore_tabs: true,
            show_drives: true,
            show_network: true,
            show_history: true,
            clear_history_on_exit: false,
            terminal: String::new(),
            space_preview: true,
            pixelated: false,
            text_exts: String::new(),
            thumb_exclude: String::new(),
        }
    }
}

impl Prefs {
    /// 读回来的值可能被手改坏，夹到合理范围。
    pub fn sanitized(mut self) -> Self {
        self.row_shading = self.row_shading.min(ROW_SHADING_MAX);
        self.inactive_dim = self.inactive_dim.min(INACTIVE_DIM_MAX);
        self.anim_ms = self.anim_ms.min(ANIM_MS_MAX);
        if !self.active_border.is_finite() {
            self.active_border = 1.0;
        }
        self.active_border = self.active_border.clamp(0.0, BORDER_MAX);
        if !SEPARATORS.contains(&self.crumb_sep.as_str()) {
            self.crumb_sep = SEPARATORS[0].to_string();
        }
        if !VIEWS.contains(&self.default_view.as_str()) {
            self.default_view = VIEWS[0].to_string();
        }
        if !self.accent.is_empty() && parse_hex(&self.accent).is_none() {
            self.accent.clear();
        }
        self
    }

    pub fn display(&self) -> Display {
        Display {
            size_style: self.size_style,
            units: self.units,
            date_style: self.date_style,
            clock: self.clock,
            sep: SEPARATORS.iter().position(|sep| *sep == self.crumb_sep).unwrap_or(0),
        }
    }

    pub fn hidden_rules(&self) -> HiddenRules {
        HiddenRules {
            prefixes: parse_list(&self.hidden_prefixes),
            exts: parse_list(&self.hidden_exts).into_iter().map(|ext| ext.trim_start_matches('.').to_lowercase()).collect(),
            names: parse_list(&self.hidden_names),
        }
    }

    /// 动画时长（秒），关掉动画时是 0。
    pub fn animation_secs(&self) -> f32 {
        if self.animations {
            f32::from(self.anim_ms) / 1000.0
        } else {
            0.0
        }
    }
}

/// 很多地方都要用的显示格式，全局一份（小、可复制）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Display {
    pub size_style: SizeStyle,
    pub units: Units,
    pub date_style: DateStyle,
    pub clock: Clock,
    pub sep: usize,
}

impl Display {
    pub const DEFAULT: Display = Display {
        size_style: SizeStyle::Short,
        units: Units::Binary,
        date_style: DateStyle::Ymd,
        clock: Clock::H24,
        sep: 0,
    };

    pub fn separator(&self) -> &'static str {
        SEPARATORS.get(self.sep).copied().unwrap_or(SEPARATORS[0])
    }
}

static DISPLAY: RwLock<Display> = RwLock::new(Display::DEFAULT);
/// 预览和缩略图用的扩展名表：额外的文本扩展名、不做缩略图的扩展名。
static EXT_LISTS: RwLock<(Vec<String>, Vec<String>)> = RwLock::new((Vec::new(), Vec::new()));

pub fn display() -> Display {
    DISPLAY.read().map(|guard| *guard).unwrap_or(Display::DEFAULT)
}

/// 把设置推到全局（大小 / 日期格式、分隔符、预览扩展名）。
pub fn publish(prefs: &Prefs) {
    if let Ok(mut guard) = DISPLAY.write() {
        *guard = prefs.display();
    }
    if let Ok(mut guard) = EXT_LISTS.write() {
        *guard = (ext_list(&prefs.text_exts), ext_list(&prefs.thumb_exclude));
    }
}

fn ext_list(text: &str) -> Vec<String> {
    parse_list(text).into_iter().map(|ext| ext.trim_start_matches('.').to_lowercase()).collect()
}

/// 用户另外加的文本扩展名里有没有这个（小写、不带点）。
pub fn extra_text_ext(ext: &str) -> bool {
    EXT_LISTS.read().map(|lists| lists.0.iter().any(|item| item == ext)).unwrap_or(false)
}

/// 这个扩展名是不是被排除在缩略图之外。
pub fn thumb_excluded(ext: &str) -> bool {
    EXT_LISTS.read().map(|lists| lists.1.iter().any(|item| item == ext)).unwrap_or(false)
}

/// 逗号（中英文都行）、分号或换行分开的列表，去掉空白和空项。
pub fn parse_list(text: &str) -> Vec<String> {
    text.split([',', '，', ';', '；', '\n'])
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(str::to_string)
        .collect()
}

fn group_digits(mut n: u64, sep: char) -> String {
    let mut parts = Vec::new();
    loop {
        if n < 1000 {
            parts.push(n.to_string());
            break;
        }
        parts.push(format!("{:03}", n % 1000));
        n /= 1000;
    }
    parts.reverse();
    parts.join(&sep.to_string())
}

pub fn format_size_with(bytes: u64, style: SizeStyle, units: Units) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let base = match units {
        Units::Binary => 1024.0,
        Units::Decimal => 1000.0,
    };
    match style {
        SizeStyle::Grouped => return group_digits(bytes, ','),
        SizeStyle::Spaced => return format!("{} B", group_digits(bytes, ' ')),
        SizeStyle::Short | SizeStyle::Fixed => {}
    }
    if (bytes as f64) < base {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= base && unit < 4 {
        value /= base;
        unit += 1;
    }
    let text = match style {
        SizeStyle::Fixed => {
            let cents = (value * 100.0).round() as u64;
            format!("{}.{:02}", group_digits(cents / 100, ','), cents % 100)
        }
        _ if value >= 100.0 || (value - value.round()).abs() < 0.05 => format!("{value:.0}"),
        _ => format!("{value:.1}"),
    };
    format!("{text} {}", UNITS[unit])
}

/// 按当前设置写大小。
pub fn format_size(bytes: u64) -> String {
    let display = display();
    format_size_with(bytes, display.size_style, display.units)
}

pub fn format_naive(dt: NaiveDateTime, date: DateStyle, clock: Clock) -> String {
    let day = match date {
        DateStyle::Ymd => dt.format("%Y-%m-%d").to_string(),
        DateStyle::YmdSlash => dt.format("%Y/%m/%d").to_string(),
        DateStyle::Chinese => dt.format("%Y年%-m月%-d日").to_string(),
        DateStyle::Dmy => dt.format("%d.%m.%Y").to_string(),
        DateStyle::Mdy => dt.format("%m/%d/%Y").to_string(),
    };
    let time = match clock {
        Clock::H24 => dt.format("%H:%M").to_string(),
        Clock::H12 => {
            let (pm, hour) = dt.hour12();
            format!("{}{}:{:02}", if pm { "下午" } else { "上午" }, hour, dt.minute())
        }
    };
    format!("{day} {time}")
}

/// 按当前设置写时间（本地时区）。
pub fn format_time(time: SystemTime) -> String {
    let display = display();
    let dt: DateTime<Local> = time.into();
    format_naive(dt.naive_local(), display.date_style, display.clock)
}

/// 除了点开头以外，另外算作隐藏文件的规则。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HiddenRules {
    pub prefixes: Vec<String>,
    /// 小写、不带点。
    pub exts: Vec<String>,
    pub names: Vec<String>,
}

impl HiddenRules {
    pub fn is_empty(&self) -> bool {
        self.prefixes.is_empty() && self.exts.is_empty() && self.names.is_empty()
    }

    pub fn hides(&self, name: &str, is_dir: bool) -> bool {
        if self.names.iter().any(|item| item == name) {
            return true;
        }
        if self.prefixes.iter().any(|prefix| name.starts_with(prefix.as_str())) {
            return true;
        }
        if is_dir || self.exts.is_empty() {
            return false;
        }
        match name.rfind('.') {
            Some(dot) if dot > 0 => {
                let ext = name[dot + 1..].to_lowercase();
                self.exts.iter().any(|item| *item == ext)
            }
            _ => false,
        }
    }

    pub fn retain(&self, entries: &mut Vec<crate::model::Entry>) {
        if !self.is_empty() {
            entries.retain(|entry| !self.hides(&entry.name, entry.is_dir));
        }
    }
}

/// 量文件夹大小时要不要跳过这个目录。
pub fn size_excluded(path: &Path, rules: &[String]) -> bool {
    rules.iter().map(|rule| rule.trim()).filter(|rule| !rule.is_empty()).any(|rule| {
        if rule.starts_with('/') {
            path.starts_with(rule)
        } else {
            path.components().any(|part| part.as_os_str().to_string_lossy().eq_ignore_ascii_case(rule))
        }
    })
}

/// 设置页的搜索：空格分开的每个词都要出现在 `hay` 里（不分大小写）。
pub fn matches(query: &str, hay: &str) -> bool {
    let hay = hay.to_lowercase();
    query.split_whitespace().all(|term| hay.contains(&term.to_lowercase()))
}

pub fn parse_hex(text: &str) -> Option<(u8, u8, u8)> {
    let hex = text.trim().trim_start_matches('#');
    if hex.len() != 6 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let byte = |at: usize| u8::from_str_radix(&hex[at..at + 2], 16).ok();
    Some((byte(0)?, byte(2)?, byte(4)?))
}

pub fn to_hex((r, g, b): (u8, u8, u8)) -> String {
    format!("#{r:02X}{g:02X}{b:02X}")
}

/// 单引号包起来给 sh 用。
pub fn shell_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

/// 终端设置是不是一个自定义命令行（不是空、也不是已知终端的名字）。
pub fn is_custom_terminal(choice: &str) -> bool {
    let choice = choice.trim();
    !choice.is_empty() && !TERMINALS.contains(&choice) && !WIN_TERMINALS.contains(&choice)
}

/// 自定义终端命令：`{dir}` 换成加了引号的目录。
pub fn custom_terminal_line(template: &str, dir: &Path) -> String {
    template.replace("{dir}", &shell_quote(&dir.to_string_lossy()))
}

/// PATH 里有没有这个程序。
pub fn on_path(bin: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|paths| std::env::split_paths(&paths).any(|dir| dir.join(bin).is_file()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    #[test]
    fn size_styles_and_units() {
        let n = 1_234_567_890u64;
        assert_eq!(format_size_with(n, SizeStyle::Short, Units::Binary), "1.1 GB");
        assert_eq!(format_size_with(n, SizeStyle::Short, Units::Decimal), "1.2 GB");
        assert_eq!(format_size_with(n, SizeStyle::Fixed, Units::Decimal), "1.23 GB");
        assert_eq!(format_size_with(1_234_560, SizeStyle::Fixed, Units::Decimal), "1.23 MB");
        assert_eq!(format_size_with(n, SizeStyle::Grouped, Units::Binary), "1,234,567,890");
        assert_eq!(format_size_with(n, SizeStyle::Spaced, Units::Binary), "1 234 567 890 B");
        assert_eq!(format_size_with(999, SizeStyle::Grouped, Units::Binary), "999");
        assert_eq!(format_size_with(1000, SizeStyle::Short, Units::Decimal), "1 KB");
        assert_eq!(format_size_with(1000, SizeStyle::Short, Units::Binary), "1000 B");
        assert_eq!(format_size_with(1536, SizeStyle::Short, Units::Binary), "1.5 KB");
        assert_eq!(format_size_with(0, SizeStyle::Fixed, Units::Binary), "0 B");
        // 10 TB 以上还停在 TB，千分位照写。
        assert_eq!(format_size_with(5_000_000_000_000_000, SizeStyle::Fixed, Units::Decimal), "5,000.00 TB");
    }

    #[test]
    fn date_and_clock_styles() {
        let dt = NaiveDate::from_ymd_opt(2021, 1, 5).unwrap().and_hms_opt(15, 7, 0).unwrap();
        assert_eq!(format_naive(dt, DateStyle::Ymd, Clock::H24), "2021-01-05 15:07");
        assert_eq!(format_naive(dt, DateStyle::YmdSlash, Clock::H24), "2021/01/05 15:07");
        assert_eq!(format_naive(dt, DateStyle::Chinese, Clock::H24), "2021年1月5日 15:07");
        assert_eq!(format_naive(dt, DateStyle::Dmy, Clock::H12), "05.01.2021 下午3:07");
        assert_eq!(format_naive(dt, DateStyle::Mdy, Clock::H12), "01/05/2021 下午3:07");
        let morning = NaiveDate::from_ymd_opt(2021, 1, 5).unwrap().and_hms_opt(0, 30, 0).unwrap();
        assert_eq!(format_naive(morning, DateStyle::Ymd, Clock::H12), "2021-01-05 上午12:30");
    }

    #[test]
    fn hidden_rules_cover_prefix_extension_and_name() {
        let prefs = Prefs {
            hidden_prefixes: "~$, #".to_string(),
            hidden_exts: "tmp，.TEMP".to_string(),
            hidden_names: "Thumbs.db\nlost+found".to_string(),
            ..Prefs::default()
        };
        let rules = prefs.hidden_rules();
        assert!(rules.hides("~$报告.docx", false));
        assert!(rules.hides("#draft#", false));
        assert!(rules.hides("a.TMP", false));
        assert!(rules.hides("b.temp", false));
        assert!(rules.hides("Thumbs.db", false));
        assert!(rules.hides("lost+found", true));
        // 扩展名规则不管文件夹，也不把整个名字当扩展名。
        assert!(!rules.hides("cache.tmp", true));
        assert!(!rules.hides("tmp", false));
        assert!(!rules.hides("thumbs.db", false));
        assert!(!rules.hides("报告.docx", false));
        assert!(Prefs::default().hidden_rules().is_empty());
    }

    #[test]
    fn size_exclusions_match_prefix_or_whole_component() {
        let rules = vec!["/proc".to_string(), "node_modules".to_string(), " ".to_string()];
        assert!(size_excluded(Path::new("/proc"), &rules));
        assert!(size_excluded(Path::new("/proc/1/fd"), &rules));
        assert!(!size_excluded(Path::new("/process"), &rules));
        assert!(size_excluded(Path::new("/home/a/web/Node_Modules/x"), &rules));
        assert!(!size_excluded(Path::new("/home/a/node_modules_old"), &rules));
        assert!(!size_excluded(Path::new("/home/a"), &[]));
    }

    #[test]
    fn search_needs_every_term() {
        assert!(matches("", "任何"));
        assert!(matches("大小", "大小格式 size"));
        assert!(matches("SIZE 格式", "大小格式 size"));
        assert!(!matches("大小 颜色", "大小格式 size"));
    }

    #[test]
    fn hex_round_trip_and_bad_values_are_dropped() {
        assert_eq!(parse_hex("#4191a1"), Some((0x41, 0x91, 0xA1)));
        assert_eq!(parse_hex("4191A1"), Some((0x41, 0x91, 0xA1)));
        assert_eq!(parse_hex("#41"), None);
        assert_eq!(parse_hex("#GG0000"), None);
        assert_eq!(to_hex((0x41, 0x91, 0xA1)), "#4191A1");
        let bad = Prefs {
            accent: "red".into(),
            crumb_sep: "x".into(),
            default_view: "瀑布".into(),
            row_shading: 99,
            inactive_dim: 200,
            active_border: f32::NAN,
            anim_ms: 9000,
            ..Prefs::default()
        }
        .sanitized();
        assert_eq!(bad.accent, "");
        assert_eq!(bad.crumb_sep, "›");
        assert_eq!(bad.default_view, "列表");
        assert_eq!((bad.row_shading, bad.inactive_dim, bad.anim_ms), (ROW_SHADING_MAX, INACTIVE_DIM_MAX, ANIM_MS_MAX));
        assert_eq!(bad.active_border, 1.0);
    }

    #[test]
    fn custom_terminal_quotes_the_directory() {
        assert!(!is_custom_terminal(""));
        assert!(!is_custom_terminal("konsole"));
        assert!(is_custom_terminal("alacritty --working-directory {dir}"));
        assert_eq!(
            custom_terminal_line("st -d {dir}", Path::new("/tmp/it's here")),
            "st -d '/tmp/it'\\''s here'"
        );
    }

    #[test]
    fn list_parsing_accepts_chinese_commas() {
        assert_eq!(parse_list(" a，b, ,c;d\n"), ["a", "b", "c", "d"]);
    }

    #[test]
    fn old_sessions_without_prefs_get_defaults() {
        let prefs: Prefs = serde_json::from_str("{\"row_shading\":5}").unwrap();
        assert_eq!(prefs.row_shading, 5);
        assert!(prefs.show_ext && prefs.dir_sizes && prefs.space_preview);
        assert_eq!(prefs.dir_size_exclude, default_dir_size_exclude());
        assert_eq!(prefs.display(), Display::DEFAULT);
    }
}
