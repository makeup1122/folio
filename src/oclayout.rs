//! 仿 OneCommander 4 的布局开关和几处纯计算：顶部分栏条、列表上方的统计行、
//! 文件夹名水印、「距今」彩色标签、侧栏驱动器用量。界面在 view.rs 里画，这里只放能测的逻辑。

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};

/// 设置 → 外观 → 布局 里的几项开关。旧会话没有这一项，按默认（全开）读。
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LayoutPrefs {
    /// 每栏顶部的分栏条：从根到当前目录每层一列。
    pub miller_strip: bool,
    /// 分栏条占这一栏高度的比例。
    pub strip_frac: f32,
    /// 列表背景里淡淡的当前文件夹名。
    pub watermark: bool,
    /// 工具栏放进每一栏（地址栏那一行），不再在两栏上面共用一条。
    pub pane_toolbar: bool,
    /// 表头上面一行「N 项目 · 已选」和大小合计。
    pub list_summary: bool,
    /// 大小列画成彩色胶囊；关掉就是右对齐的纯文字（OneCommander 的样子）。
    pub size_chips: bool,
    /// 侧栏驱动器下面画用量条。
    pub drive_bars: bool,
    /// 状态栏左边的一排图标（设置、帮助、侧栏、搜索、新窗口…）。
    pub icon_strip: bool,
}

impl Default for LayoutPrefs {
    fn default() -> Self {
        Self {
            miller_strip: true,
            strip_frac: STRIP_FRAC_DEFAULT,
            watermark: true,
            pane_toolbar: true,
            list_summary: true,
            size_chips: false,
            drive_bars: true,
            icon_strip: true,
        }
    }
}

pub const STRIP_FRAC_DEFAULT: f32 = 0.22;
pub const STRIP_FRAC_MIN: f32 = 0.12;
pub const STRIP_FRAC_MAX: f32 = 0.45;

impl LayoutPrefs {
    /// 读回来的比例可能被手改坏，夹到合理范围。
    pub fn sanitized(mut self) -> Self {
        if !self.strip_frac.is_finite() {
            self.strip_frac = STRIP_FRAC_DEFAULT;
        }
        self.strip_frac = self.strip_frac.clamp(STRIP_FRAC_MIN, STRIP_FRAC_MAX);
        self
    }

    /// 分栏条的实际高度：太矮的栏不画（返回 0），否则按比例，至少放得下标题加四五行。
    pub fn strip_height(&self, pane_h: f32, row_h: f32) -> f32 {
        if !self.miller_strip {
            return 0.0;
        }
        let min = row_h * 5.0 + 24.0;
        if pane_h < min * 3.0 {
            return 0.0;
        }
        (pane_h * self.strip_frac).max(min).round()
    }
}

/// 「距今」标签的几档颜色。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgeBand {
    /// 一小时以内（含「刚刚」）：橙红。
    Minutes,
    /// 一天以内：橙。
    Hours,
    /// 一个月以内：绿。
    Days,
    /// 一年以内：蓝紫。
    Months,
    /// 一年以上：淡紫。
    Years,
}

/// 修改时间距今多久，写成 OneCommander 那样的短标签：2分、5时、11天、6月、3年。
pub fn age_badge(modified: SystemTime, now: SystemTime) -> (String, AgeBand) {
    let secs = now.duration_since(modified).unwrap_or(Duration::ZERO).as_secs();
    const MIN: u64 = 60;
    const HOUR: u64 = 3600;
    const DAY: u64 = 86_400;
    const MONTH: u64 = DAY * 30;
    const YEAR: u64 = DAY * 365;
    if secs < MIN {
        ("刚刚".to_string(), AgeBand::Minutes)
    } else if secs < HOUR {
        (format!("{}分", secs / MIN), AgeBand::Minutes)
    } else if secs < DAY {
        (format!("{}时", secs / HOUR), AgeBand::Hours)
    } else if secs < MONTH {
        (format!("{}天", secs / DAY), AgeBand::Days)
    } else if secs < YEAR {
        (format!("{}月", (secs / MONTH).clamp(1, 11)), AgeBand::Months)
    } else {
        (format!("{}年", secs / YEAR), AgeBand::Years)
    }
}

/// 每档的底色（深色主题和浅色主题共用，字一律用深色）。
pub fn band_rgb(band: AgeBand) -> (u8, u8, u8) {
    match band {
        AgeBand::Minutes => (236, 128, 112),
        AgeBand::Hours => (236, 168, 104),
        AgeBand::Days => (128, 206, 140),
        AgeBand::Months => (150, 160, 236),
        AgeBand::Years => (206, 196, 230),
    }
}

/// 列表上方统计行左边：「22 项目」「9 项目 1 已选择」；过滤时写「显示 3 / 22 项目」。
pub fn summary_left(total: usize, shown: usize, filtered: bool, selected: usize) -> String {
    let mut text = if filtered {
        format!("显示 {shown} / {total} 项目")
    } else {
        format!("{total} 项目")
    };
    if selected > 0 {
        text.push_str(&format!("  {selected} 已选择"));
    }
    text
}

/// 统计行右边：没选时是这一层文件大小合计，选了写「已选 / 合计」。
/// `partial` 表示还有文件夹在算或算不出来，前面加「~」。
pub fn summary_right(total: u64, selected: Option<(u64, bool)>) -> String {
    let total = crate::model::format_size(total);
    match selected {
        Some((bytes, partial)) => {
            let mark = if partial { "~" } else { "" };
            format!("{mark}{} / {total}", crate::model::format_size(bytes))
        }
        None => total,
    }
}

/// 这一层看得见的文件合计（文件夹只算已经量出来的）。
pub fn total_bytes(entries: &[crate::model::Entry], visible: &[usize]) -> u64 {
    visible
        .iter()
        .filter_map(|index| entries.get(*index))
        .filter(|entry| !entry.is_dir || matches!(entry.size_kind, crate::model::SizeKind::Known))
        .filter_map(|entry| entry.size)
        .fold(0u64, |sum, size| sum.saturating_add(size))
}

/// 水印写什么：当前文件夹名（主目录、根目录用中文名）。
pub fn watermark_text(path: &Path, home: Option<&Path>) -> String {
    crate::model::folder_title(path, home)
}

/// 把文件名拆成「主名」和「.扩展名」，扩展名画淡一点。
/// 文件夹、点开头的隐藏文件（.bashrc）、没有扩展名的都不拆。
pub fn split_ext(name: &str, is_dir: bool) -> (&str, &str) {
    if is_dir {
        return (name, "");
    }
    match name.rfind('.') {
        Some(at) if at > 0 && at + 1 < name.len() && name.len() - at <= 9 => name.split_at(at),
        _ => (name, ""),
    }
}

/// 侧栏驱动器一行右边的用量：「58.4 / 238 GB」，单位按总量取，两边同一单位好比较。
pub fn usage_text(used: u64, total: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut unit = 0;
    let mut scale = 1f64;
    while (total as f64) / scale >= 1024.0 && unit < 4 {
        scale *= 1024.0;
        unit += 1;
    }
    let fmt = |v: f64| {
        if v >= 100.0 || unit == 0 {
            format!("{v:.0}")
        } else {
            format!("{v:.1}")
        }
    };
    format!("{} / {} {}", fmt(used as f64 / scale), fmt(total as f64 / scale), UNITS[unit])
}

/// 分栏条的列：从根到当前目录，每层一列，最后一列就是当前目录（它的内容就是下面的列表）。
/// 列太多放不下时由界面横向滚到最右边。
pub fn strip_columns(path: &Path) -> Vec<crate::miller::Column> {
    crate::miller::columns_for(path)
}

/// 分栏条每列的标题：根目录叫「文件系统」，主目录叫「主目录」，其余用文件夹名。
pub fn column_title(path: &Path, home: Option<&Path>) -> String {
    crate::model::folder_title(path, home)
}

/// 分栏条的宽度：按字号给一个固定列宽，放不下时横向滚。
pub fn strip_column_width(body: f32, available: f32, count: usize) -> f32 {
    let base = (body * 13.0).clamp(150.0, 260.0);
    if count == 0 {
        return base;
    }
    // 列少的时候把空间分给各列，但不超过 1.6 倍基准宽。
    (available / count as f32).clamp(base, base * 1.6)
}

/// 分栏条祖先列的目录缓存：每帧都去读祖先目录太费，几秒内复用一次读到的结果。
#[derive(Default)]
pub struct DirCache {
    items: std::collections::HashMap<(PathBuf, bool), (std::time::Instant, std::sync::Arc<Vec<crate::model::Entry>>)>,
}

/// 缓存多久就重新读。
pub const DIR_CACHE_TTL: Duration = Duration::from_secs(4);

impl DirCache {
    pub fn get(&mut self, dir: &Path, show_hidden: bool) -> std::sync::Arc<Vec<crate::model::Entry>> {
        let now = std::time::Instant::now();
        let key = (dir.to_path_buf(), show_hidden);
        if let Some((at, entries)) = self.items.get(&key) {
            if now.duration_since(*at) < DIR_CACHE_TTL {
                return entries.clone();
            }
        }
        let mut entries = crate::fsops::list_dir(dir, show_hidden).unwrap_or_default();
        crate::model::sort_entries(&mut entries, crate::model::SortKey::Name, true);
        let entries = std::sync::Arc::new(entries);
        self.items.insert(key, (now, entries.clone()));
        // 不让缓存无限长：只留最近用到的几十个目录。
        if self.items.len() > 64 {
            self.items.retain(|_, (at, _)| now.duration_since(*at) < DIR_CACHE_TTL);
        }
        entries
    }

    /// 文件操作、刷新之后让下一帧重新读。
    pub fn clear(&mut self) {
        self.items.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ago(secs: u64) -> (String, AgeBand) {
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(2_000_000_000);
        age_badge(now - Duration::from_secs(secs), now)
    }

    #[test]
    fn age_badges_follow_onecommander_buckets() {
        assert_eq!(ago(10), ("刚刚".to_string(), AgeBand::Minutes));
        assert_eq!(ago(120), ("2分".to_string(), AgeBand::Minutes));
        assert_eq!(ago(5 * 3600), ("5时".to_string(), AgeBand::Hours));
        assert_eq!(ago(4 * 86_400), ("4天".to_string(), AgeBand::Days));
        assert_eq!(ago(46 * 86_400), ("1月".to_string(), AgeBand::Months));
        assert_eq!(ago(200 * 86_400), ("6月".to_string(), AgeBand::Months));
        assert_eq!(ago(364 * 86_400), ("11月".to_string(), AgeBand::Months));
        assert_eq!(ago(800 * 86_400), ("2年".to_string(), AgeBand::Years));
        // 未来的时间（时钟不准）按刚刚算，不会崩。
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1000);
        assert_eq!(age_badge(now + Duration::from_secs(50), now).1, AgeBand::Minutes);
    }

    #[test]
    fn summary_texts() {
        assert_eq!(summary_left(22, 22, false, 0), "22 项目");
        assert_eq!(summary_left(9, 9, false, 1), "9 项目  1 已选择");
        assert_eq!(summary_left(22, 3, true, 0), "显示 3 / 22 项目");
        assert_eq!(summary_right(4_508_876, None), "4.3 MB");
        assert_eq!(summary_right(4_508_876, Some((842_752, false))), "823 KB / 4.3 MB");
        assert_eq!(summary_right(2048, Some((1024, true))), "~1 KB / 2 KB");
    }

    #[test]
    fn extensions_are_split_only_for_real_files() {
        assert_eq!(split_ext("报表.xlsx", false), ("报表", ".xlsx"));
        assert_eq!(split_ext("archive.tar.gz", false), ("archive.tar", ".gz"));
        assert_eq!(split_ext(".bashrc", false), (".bashrc", ""));
        assert_eq!(split_ext("Makefile", false), ("Makefile", ""));
        assert_eq!(split_ext("v1.2", true), ("v1.2", ""));
        assert_eq!(split_ext("trailing.", false), ("trailing.", ""));
        assert_eq!(split_ext("odd.verylongextension", false), ("odd.verylongextension", ""));
    }

    #[test]
    fn drive_usage_uses_one_unit() {
        let gb = 1024u64.pow(3);
        assert_eq!(usage_text(58 * gb + gb / 2, 238 * gb), "58.5 / 238 GB");
        assert_eq!(usage_text(512 * 1024, 2 * 1024 * 1024), "0.5 / 2.0 MB");
        assert_eq!(usage_text(10, 100), "10 / 100 B");
    }

    #[test]
    fn strip_height_respects_toggle_and_small_panes() {
        let prefs = LayoutPrefs::default();
        assert!(prefs.strip_height(900.0, 24.0) >= 900.0 * STRIP_FRAC_DEFAULT - 1.0);
        assert_eq!(prefs.strip_height(200.0, 24.0), 0.0, "太矮的栏不画分栏条");
        let off = LayoutPrefs { miller_strip: false, ..prefs };
        assert_eq!(off.strip_height(900.0, 24.0), 0.0);
        let bad = LayoutPrefs { strip_frac: f32::NAN, ..prefs }.sanitized();
        assert_eq!(bad.strip_frac, STRIP_FRAC_DEFAULT);
        let big = LayoutPrefs { strip_frac: 3.0, ..prefs }.sanitized();
        assert_eq!(big.strip_frac, STRIP_FRAC_MAX);
    }

    #[test]
    fn strip_columns_run_from_root_to_current() {
        let cols = strip_columns(Path::new("/tmp/a/b"));
        let paths: Vec<_> = cols.iter().map(|c| c.path.display().to_string()).collect();
        assert_eq!(paths, ["/", "/tmp", "/tmp/a", "/tmp/a/b"]);
        assert_eq!(cols[0].selected.as_deref(), Some(Path::new("/tmp")));
        assert_eq!(cols[3].selected, None);
        assert_eq!(column_title(Path::new("/"), None), "文件系统");
        assert_eq!(column_title(Path::new("/home/me"), Some(Path::new("/home/me"))), "主目录");
        assert_eq!(watermark_text(Path::new("/x/财务"), None), "财务");
        let w = strip_column_width(14.0, 2000.0, 2);
        assert!(w <= 14.0 * 13.0 * 1.6 + 0.1);
        assert!(strip_column_width(14.0, 300.0, 6) >= 150.0);
    }

    #[test]
    fn old_sessions_without_layout_get_defaults() {
        let prefs: LayoutPrefs = serde_json::from_str("{}").unwrap();
        assert_eq!(prefs, LayoutPrefs::default());
        let prefs: LayoutPrefs = serde_json::from_str(r#"{"watermark":false}"#).unwrap();
        assert!(!prefs.watermark && prefs.miller_strip);
    }
}
