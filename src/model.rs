use std::cmp::Ordering;
use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

/// 排序键就是列表字段本身：哪一列都能点表头排序。
pub use crate::columns::Field as SortKey;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SizeKind {
    Known,
    Pending,
    Partial,
    Link,
    Missing,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ClickMod {
    Plain,
    Toggle,
    Range,
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub is_symlink: bool,
    pub size: Option<u64>,
    pub size_kind: SizeKind,
    pub modified: Option<SystemTime>,
    /// 下面几项给可选的列表字段用，读目录时顺手拿到（文件数只在那一列打开时才数）。
    pub created: Option<SystemTime>,
    pub accessed: Option<SystemTime>,
    /// st_mode（含类型位）。
    pub mode: Option<u32>,
    pub uid: Option<u32>,
    /// 文件夹里有几项（按当前是否显示隐藏文件来数），封顶 `ITEMS_CAP`。
    pub items: Option<u32>,
}

pub const ITEMS_CAP: u32 = 9999;

#[derive(Clone, Debug)]
pub struct RenameState {
    pub path: PathBuf,
    pub buf: String,
    /// 输入框还没画出来、还没拿到焦点。这段时间里敲的字由 `type_text` 先收进 `buf`。
    pub focus: bool,
    /// 输入框第一次拿到焦点时要选中的字符区间（按字符数，不是字节）。
    pub select: Option<(usize, usize)>,
    /// 输入框第一次拿到焦点时光标放在第几个字符后面；有 `select` 时以 `select` 为准。
    pub cursor: Option<usize>,
}

impl RenameState {
    /// 开始重命名：文件选中主名（不含扩展名），文件夹选中全名，直接打字就是替换。
    pub fn new(path: PathBuf, buf: String, is_dir: bool) -> Self {
        let select = Some(rename_selection(&buf, is_dir));
        Self { path, buf, focus: true, select, cursor: None }
    }

    /// 输入框拿到焦点之前敲的字：替换选区或插在光标处，之后光标停在新字后面。
    pub fn type_text(&mut self, text: &str) {
        let mut chars: Vec<char> = self.buf.chars().collect();
        let len = chars.len();
        let (start, end) = match (self.select.take(), self.cursor) {
            (Some((a, b)), _) => (a.min(len), b.min(len).max(a.min(len))),
            (None, Some(at)) => (at.min(len), at.min(len)),
            (None, None) => (len, len),
        };
        let typed: Vec<char> = text.chars().collect();
        let at = start + typed.len();
        chars.splice(start..end, typed);
        self.buf = chars.into_iter().collect();
        self.cursor = Some(at);
    }
}

/// 重命名时默认选中的字符区间：文件是最后一个点之前（`.bashrc` 这种整名选中），文件夹是全名。
pub fn rename_selection(name: &str, is_dir: bool) -> (usize, usize) {
    let total = name.chars().count();
    if is_dir {
        return (0, total);
    }
    match name.rfind('.') {
        Some(dot) if dot > 0 => (0, name[..dot].chars().count()),
        _ => (0, total),
    }
}

#[derive(Clone, Debug)]
pub struct Tab {
    pub id: u64,
    pub path: PathBuf,
    pub back: Vec<PathBuf>,
    pub forward: Vec<PathBuf>,
    pub entries: Vec<Entry>,
    pub list_gen: u64,
    pub selected: HashSet<PathBuf>,
    pub cursor: Option<PathBuf>,
    pub anchor: Option<PathBuf>,
    pub sort_key: SortKey,
    pub sort_asc: bool,
    pub filter: String,
    pub renaming: Option<RenameState>,
    pub path_edit: Option<String>,
    pub path_focus: bool,
    pub error: Option<String>,
    pub loading: bool,
    pub reveal: bool,
    pub reselect: Option<PathBuf>,
    pub miller: bool,
    pub name_only: bool,
    pub grid: bool,
    pub alias: String,
    /// 最后一次是某栏当前标签的时间（Unix 秒）。
    pub last_used: i64,
    /// 本标签是否收起了栏顶分栏条（跟设置里的全局开关分开，展开时用回原来的高度）。
    pub strip_collapsed: bool,
}

impl Tab {
    pub fn new(id: u64, path: PathBuf) -> Self {
        Self {
            id,
            path,
            back: Vec::new(),
            forward: Vec::new(),
            entries: Vec::new(),
            list_gen: 0,
            selected: HashSet::new(),
            cursor: None,
            anchor: None,
            sort_key: SortKey::Name,
            sort_asc: true,
            filter: String::new(),
            renaming: None,
            path_edit: None,
            path_focus: false,
            error: None,
            loading: true,
            reveal: false,
            reselect: None,
            miller: false,
            name_only: false,
            grid: false,
            alias: String::new(),
            last_used: chrono::Utc::now().timestamp(),
            strip_collapsed: false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Pane {
    pub tabs: Vec<Tab>,
    pub active: usize,
}

impl Pane {
    pub fn active_index(&self) -> usize {
        if self.tabs.is_empty() {
            0
        } else {
            self.active.min(self.tabs.len() - 1)
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Favorite {
    pub alias: String,
    pub path: PathBuf,
    #[serde(default)]
    pub group: String,
    #[serde(default)]
    pub ord: i64,
}

#[derive(Clone, Debug)]
pub struct Clipboard {
    pub paths: Vec<PathBuf>,
    pub cut: bool,
}

#[derive(Clone, Debug)]
pub struct Crumb {
    pub label: String,
    pub path: PathBuf,
    /// 这一层就是用户主目录（画小房子图标）。
    pub is_home: bool,
}

/// 按设置里的大小格式写（默认「1.5 MB」，1 KB = 1024 B）。
pub fn format_size(bytes: u64) -> String {
    crate::prefs::format_size(bytes)
}

/// 1 KiB and below maps to 0, 10 GB maps to 1. Folders and files share this scale.
pub fn size_heat(bytes: u64) -> f32 {
    if bytes <= 1024 {
        return 0.0;
    }
    let log = (bytes as f32).log10();
    ((log - 3.0) / 7.0).clamp(0.0, 1.0)
}

pub struct SelectionStats {
    pub count: usize,
    pub bytes: u64,
    pub partial: bool,
}

/// Sum of known selected sizes. `partial` is set when a folder is still
/// being measured or its walk was capped.
pub fn selection_stats(tab: &Tab) -> SelectionStats {
    let mut bytes = 0u64;
    let mut partial = false;
    for path in &tab.selected {
        let Some(entry) = tab.entries.iter().find(|entry| &entry.path == path) else {
            partial = true;
            continue;
        };
        match entry.size_kind {
            SizeKind::Known => bytes = bytes.saturating_add(entry.size.unwrap_or(0)),
            SizeKind::Partial => {
                bytes = bytes.saturating_add(entry.size.unwrap_or(0));
                partial = true;
            }
            SizeKind::Pending => partial = true,
            SizeKind::Link | SizeKind::Missing => {}
        }
    }
    SelectionStats {
        count: tab.selected.len(),
        bytes,
        partial,
    }
}

pub fn size_label(entry: &Entry) -> String {
    match entry.size_kind {
        SizeKind::Pending => "…".to_string(),
        SizeKind::Link => "链接".to_string(),
        SizeKind::Missing => "—".to_string(),
        SizeKind::Known | SizeKind::Partial => {
            let n = entry.size.unwrap_or(0);
            let text = format_size(n);
            if entry.size_kind == SizeKind::Partial {
                format!("~{text}")
            } else {
                text
            }
        }
    }
}

/// 按设置里的日期、时间格式写（默认「2021-01-31 15:07」）。
pub fn format_mtime(time: SystemTime) -> String {
    crate::prefs::format_time(time)
}

pub fn folder_title(path: &Path, home: Option<&Path>) -> String {
    if home.is_some_and(|home| path == home) {
        return "主目录".to_string();
    }
    if path == Path::new("/") {
        return "文件系统".to_string();
    }
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

pub fn ellipsize(text: &str, max_chars: usize) -> String {
    let count = text.chars().count();
    if max_chars == 0 || count <= max_chars {
        return text.to_string();
    }
    let keep = max_chars.saturating_sub(1);
    let mut out: String = text.chars().take(keep).collect();
    out.push('…');
    out
}

/// 地址栏放不下时要折进「…」下拉的面包屑下标范围。
///
/// 每个面包屑后面都跟一个 › 下拉按钮（宽 `sep`），折叠后多出一个「…」按钮
/// （宽 `more`，后面同样跟一个 ›）。第一个和最后一个永远显示，
/// 从最老的中间层（下标 1）开始往后折，直到放得下或只剩首尾。
pub fn crumb_overflow(widths: &[f32], sep: f32, more: f32, avail: f32) -> std::ops::Range<usize> {
    let n = widths.len();
    let full: f32 = widths.iter().map(|w| w + sep).sum();
    if full <= avail || n <= 2 {
        return 1..1;
    }
    let mut total = full + more + sep;
    let mut end = 1;
    while end < n - 1 {
        total -= widths[end] + sep;
        end += 1;
        if total <= avail {
            break;
        }
    }
    1..end
}

/// 地址栏的面包屑：总是从根 `/` 开始，每一层一个，主目录也照常拆开
/// （`/ › home › demo › src`），主目录那一层标记出来好画个小房子。
pub fn crumbs(path: &Path, home: Option<&Path>) -> Vec<Crumb> {
    let mut out = Vec::new();
    let mut acc = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Prefix(prefix) => {
                acc = PathBuf::from(prefix.as_os_str());
                out.push(Crumb {
                    label: prefix.as_os_str().to_string_lossy().to_string(),
                    path: acc.clone(),
                    is_home: false,
                });
            }
            Component::RootDir => {
                if out.is_empty() {
                    acc = PathBuf::from("/");
                    out.push(Crumb {
                        label: "/".to_string(),
                        path: acc.clone(),
                        is_home: home == Some(Path::new("/")),
                    });
                } else {
                    let raw = out[0].label.clone();
                    let label = raw.trim_end_matches('/').to_string();
                    let label = label.trim_end_matches('\\').to_string();
                    let root = PathBuf::from(format!("{}{}", label, std::path::MAIN_SEPARATOR));
                    out[0].label = label.trim_end_matches(':').to_string() + ":";
                    out[0].path = root.clone();
                    acc = root;
                }
            }
            Component::CurDir => {}
            Component::ParentDir => {
                if out.len() > 1 {
                    out.pop();
                    acc.pop();
                }
            }
            Component::Normal(part) => {
                if out.is_empty() {
                    acc = PathBuf::from("/");
                    out.push(Crumb {
                        label: "/".to_string(),
                        path: acc.clone(),
                        is_home: home == Some(Path::new("/")),
                    });
                }
                acc.push(part);
                out.push(Crumb {
                    label: part.to_string_lossy().into_owned(),
                    path: acc.clone(),
                    is_home: home == Some(acc.as_path()),
                });
            }
        }
    }
    if out.is_empty() {
        out.push(Crumb {
            label: "/".to_string(),
            path: PathBuf::from("/"),
            is_home: false,
        });
    }
    out
}
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let mut ia = a.chars().peekable();
    let mut ib = b.chars().peekable();
    loop {
        match (ia.peek().copied(), ib.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(ca), Some(cb)) if ca.is_ascii_digit() && cb.is_ascii_digit() => {
                let (av, alen) = take_number(&mut ia);
                let (bv, blen) = take_number(&mut ib);
                match av.cmp(&bv) {
                    Ordering::Equal => {
                        if alen != blen {
                            return alen.cmp(&blen);
                        }
                    }
                    other => return other,
                }
            }
            (Some(ca), Some(cb)) => {
                ia.next();
                ib.next();
                let oa = ca.to_lowercase().next().unwrap_or(ca);
                let ob = cb.to_lowercase().next().unwrap_or(cb);
                match oa.cmp(&ob) {
                    Ordering::Equal => {}
                    other => return other,
                }
            }
        }
    }
}

fn take_number(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) -> (u128, usize) {
    let mut value: u128 = 0;
    let mut len = 0;
    while let Some(ch) = chars.peek().copied() {
        if !ch.is_ascii_digit() {
            break;
        }
        chars.next();
        len += 1;
        value = value
            .saturating_mul(10)
            .saturating_add(u128::from(ch.to_digit(10).unwrap_or(0)));
    }
    (value, len)
}

pub fn cmp_name(a: &str, b: &str) -> Ordering {
    natural_cmp(a, b).then_with(|| a.cmp(b))
}

pub fn click_sort(key: &mut SortKey, asc: &mut bool, clicked: SortKey) {
    if *key == clicked {
        *asc = !*asc;
    } else {
        *key = clicked;
        *asc = matches!(clicked, SortKey::Name);
    }
}

pub fn sort_entries(entries: &mut [Entry], key: SortKey, asc: bool) {
    entries.sort_by(|a, b| {
        match (a.is_dir, b.is_dir) {
            (true, false) => return Ordering::Less,
            (false, true) => return Ordering::Greater,
            _ => {}
        }
        let primary = match key {
            SortKey::Name => {
                let ord = cmp_name(&a.name, &b.name);
                if asc { ord } else { ord.reverse() }
            }
            SortKey::Size => match (a.size, b.size) {
                (None, None) => Ordering::Equal,
                (None, Some(_)) => Ordering::Greater,
                (Some(_), None) => Ordering::Less,
                (Some(x), Some(y)) => {
                    if asc { x.cmp(&y) } else { y.cmp(&x) }
                }
            },
            SortKey::Modified => flip(a.modified.cmp(&b.modified), asc),
            // 距今越短越「小」：升序时最新的在前。
            SortKey::Age => flip(b.modified.cmp(&a.modified), asc),
            SortKey::Created => flip(a.created.cmp(&b.created), asc),
            SortKey::Accessed => flip(a.accessed.cmp(&b.accessed), asc),
            SortKey::Kind => flip(cmp_name(&kind_label(a), &kind_label(b)), asc),
            SortKey::Perms => flip(a.mode.map(|mode| mode & 0o7777).cmp(&b.mode.map(|mode| mode & 0o7777)), asc),
            SortKey::Owner => flip(a.uid.cmp(&b.uid), asc),
            SortKey::Items => flip(a.items.cmp(&b.items), asc),
            SortKey::Path => flip(
                cmp_name(&parent_label(&a.path), &parent_label(&b.path)),
                asc,
            ),
        };
        primary.then_with(|| cmp_name(&a.name, &b.name))
    });
}

fn flip(ord: Ordering, asc: bool) -> Ordering {
    if asc { ord } else { ord.reverse() }
}

/// 「类型」列：文件夹、或者按扩展名「PNG 文件」，没有扩展名就是「文件」。
pub fn kind_label(entry: &Entry) -> String {
    if entry.is_dir {
        return if entry.is_symlink { "文件夹链接".to_string() } else { "文件夹".to_string() };
    }
    match entry.name.rsplit_once('.') {
        // 短扩展名写成「TXT 文件」；长的（DESKTOP、TORRENT）只写扩展名，免得类型列放不下。
        Some((stem, ext)) if !stem.is_empty() && !ext.is_empty() => {
            if ext.chars().count() <= 4 {
                format!("{} 文件", ext.to_uppercase())
            } else {
                ext.to_uppercase()
            }
        }
        _ => "文件".to_string(),
    }
}

/// 「权限」列：ls -l 那样的十个字符。
pub fn perms_label(mode: Option<u32>) -> String {
    let Some(mode) = mode else {
        return "—".to_string();
    };
    let kind = match mode & 0o170000 {
        0o040000 => 'd',
        0o120000 => 'l',
        0o020000 => 'c',
        0o060000 => 'b',
        0o010000 => 'p',
        0o140000 => 's',
        _ => '-',
    };
    let mut out = String::with_capacity(10);
    out.push(kind);
    for shift in [6, 3, 0] {
        let bits = (mode >> shift) & 0o7;
        out.push(if bits & 4 != 0 { 'r' } else { '-' });
        out.push(if bits & 2 != 0 { 'w' } else { '-' });
        out.push(if bits & 1 != 0 { 'x' } else { '-' });
    }
    out
}

/// 「文件数」列：只有文件夹有。
pub fn items_label(entry: &Entry) -> String {
    match entry.items {
        Some(count) if count >= ITEMS_CAP => format!("{ITEMS_CAP}+ 项"),
        Some(count) => format!("{count} 项"),
        None => String::new(),
    }
}

/// 「所在位置」列：上一级目录的完整路径。
pub fn parent_label(path: &Path) -> String {
    path.parent().map(|parent| parent.display().to_string()).unwrap_or_default()
}

/// 一个字符匹配开头，更多字符匹配包含。比较时不区分大小写。
pub fn name_matches_filter(name: &str, filter: &str) -> bool {
    if filter.is_empty() {
        return true;
    }
    let name = name.to_lowercase();
    let needle = filter.to_lowercase();
    if needle.chars().count() <= 1 {
        name.starts_with(&needle)
    } else {
        name.contains(&needle)
    }
}

pub fn visible_indices(entries: &[Entry], filter: &str) -> Vec<usize> {
    if filter.is_empty() {
        return (0..entries.len()).collect();
    }
    entries
        .iter()
        .enumerate()
        .filter_map(|(index, entry)| {
            name_matches_filter(&entry.name, filter).then_some(index)
        })
        .collect()
}

pub fn apply_click(
    selected: &mut HashSet<PathBuf>,
    anchor: &mut Option<PathBuf>,
    visible: &[PathBuf],
    index: usize,
    mods: ClickMod,
) {
    let Some(path) = visible.get(index) else {
        return;
    };
    match mods {
        ClickMod::Plain => {
            selected.clear();
            selected.insert(path.clone());
            *anchor = Some(path.clone());
        }
        ClickMod::Toggle => {
            if !selected.remove(path) {
                selected.insert(path.clone());
            }
            *anchor = Some(path.clone());
        }
        ClickMod::Range => {
            let start = anchor
                .as_ref()
                .and_then(|anchor| visible.iter().position(|item| item == anchor))
                .unwrap_or(index);
            let (lo, hi) = if start <= index {
                (start, index)
            } else {
                (index, start)
            };
            selected.clear();
            for item in &visible[lo..=hi] {
                selected.insert(item.clone());
            }
        }
    }
}

/// 键盘移动焦点时怎样对待选择。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CursorMode {
    /// 普通方向键：焦点和选择一起走。
    Select,
    /// Shift：从锚点选到焦点。
    Extend,
    /// Ctrl：只挪焦点，选择不变。
    FocusOnly,
}

/// 把焦点放到 `index`，按模式更新选择。返回新的焦点。
pub fn place_cursor(
    selected: &mut HashSet<PathBuf>,
    anchor: &mut Option<PathBuf>,
    visible: &[PathBuf],
    index: usize,
    mode: CursorMode,
) -> Option<PathBuf> {
    let path = visible.get(index)?.clone();
    match mode {
        CursorMode::Select => {
            selected.clear();
            selected.insert(path.clone());
            *anchor = Some(path.clone());
        }
        CursorMode::Extend => {
            let start_path = anchor.clone().unwrap_or_else(|| path.clone());
            if let Some(start) = visible.iter().position(|item| item == &start_path) {
                let (lo, hi) = if start <= index { (start, index) } else { (index, start) };
                selected.clear();
                for item in &visible[lo..=hi] {
                    selected.insert(item.clone());
                }
            }
            *anchor = Some(start_path);
        }
        CursorMode::FocusOnly => {}
    }
    Some(path)
}

/// Ctrl+Space：切换焦点那一项的选中状态，锚点跟到焦点。
pub fn toggle_focused(
    selected: &mut HashSet<PathBuf>,
    anchor: &mut Option<PathBuf>,
    cursor: Option<&PathBuf>,
) {
    let Some(path) = cursor else { return };
    if !selected.remove(path) {
        selected.insert(path.clone());
    }
    *anchor = Some(path.clone());
}

pub fn roots_only(paths: &[PathBuf]) -> Vec<PathBuf> {
    paths
        .iter()
        .filter(|path| {
            !paths
                .iter()
                .any(|other| *other != **path && path.starts_with(other))
        })
        .cloned()
        .collect()
}

pub fn selected_ordered(tab: &Tab) -> Vec<PathBuf> {
    tab.entries
        .iter()
        .filter(|entry| tab.selected.contains(&entry.path))
        .map(|entry| entry.path.clone())
        .collect()
}

pub fn valid_file_name(name: &str) -> Result<(), String> {
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.contains('/')
        || name.contains('\0')
    {
        Err("名字无效".to_string())
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, dir: bool, size: Option<u64>) -> Entry {
        Entry {
            name: name.to_string(),
            path: PathBuf::from(name),
            is_dir: dir,
            is_symlink: false,
            size,
            size_kind: if size.is_some() {
                SizeKind::Known
            } else {
                SizeKind::Pending
            },
            modified: None,
            created: None,
            accessed: None,
            mode: None,
            uid: None,
            items: None,
        }
    }

    #[test]
    fn new_columns_sort_and_format() {
        let mut a = entry("a.txt", false, Some(1));
        let mut b = entry("b.PNG", false, Some(1));
        let mut dir = entry("sub", true, None);
        a.uid = Some(1000);
        b.uid = Some(0);
        dir.items = Some(3);
        assert_eq!(kind_label(&a), "TXT 文件");
        assert_eq!(kind_label(&b), "PNG 文件");
        assert_eq!(kind_label(&dir), "文件夹");
        assert_eq!(kind_label(&entry("Makefile", false, None)), "文件");
        assert_eq!(kind_label(&entry(".bashrc", false, None)), "文件");
        assert_eq!(kind_label(&entry("folio.desktop", false, None)), "DESKTOP");
        assert_eq!(kind_label(&entry("a.json", false, None)), "JSON 文件");
        let mut rows = vec![a.clone(), b.clone(), dir.clone()];
        sort_entries(&mut rows, SortKey::Kind, true);
        assert_eq!(rows[0].name, "sub", "文件夹总在前面");
        assert_eq!(rows[1].name, "b.PNG", "PNG 排在 TXT 前");
        sort_entries(&mut rows, SortKey::Owner, true);
        assert_eq!(rows[1].name, "b.PNG", "uid 0 在 1000 前");
        assert_eq!(perms_label(Some(0o100644)), "-rw-r--r--");
        assert_eq!(perms_label(Some(0o040755)), "drwxr-xr-x");
        assert_eq!(perms_label(Some(0o120777)), "lrwxrwxrwx");
        assert_eq!(perms_label(None), "—");
        assert_eq!(items_label(&dir), "3 项");
        assert_eq!(items_label(&a), "");
        dir.items = Some(ITEMS_CAP);
        assert_eq!(items_label(&dir), "9999+ 项");
    }

    #[test]
    fn sizes_use_binary_units() {
        assert_eq!(format_size(0), "0 B");
        assert_eq!(format_size(1024), "1 KB");
        assert_eq!(format_size(1536), "1.5 KB");
        assert_eq!(format_size(1024 * 1024), "1 MB");
    }

    #[test]
    fn heat_is_logarithmic() {
        assert_eq!(size_heat(1024), 0.0);
        assert!(size_heat(1024 * 1024) > size_heat(2048));
        assert_eq!(size_heat(10_u64.pow(10)), 1.0);
        assert_eq!(size_heat(u64::MAX), 1.0);
    }

    #[test]
    fn natural_order_puts_2_before_10() {
        assert_eq!(natural_cmp("file2", "file10"), Ordering::Less);
        assert_eq!(natural_cmp("FileB", "filea"), Ordering::Greater);
        assert_eq!(natural_cmp("a", "a"), Ordering::Equal);
    }

    #[test]
    fn directories_stay_first() {
        let mut rows = vec![
            entry("b.txt", false, Some(10)),
            entry("a", true, None),
            entry("c", true, None),
        ];
        sort_entries(&mut rows, SortKey::Name, true);
        assert_eq!(rows[0].name, "a");
        assert_eq!(rows[1].name, "c");
        assert_eq!(rows[2].name, "b.txt");
    }

    #[test]
    fn filter_is_case_insensitive() {
        let rows = vec![entry("Notes.txt", false, Some(1)), entry("图片", true, None)];
        assert_eq!(visible_indices(&rows, "notes"), vec![0]);
        assert_eq!(visible_indices(&rows, "图"), vec![1]);
        assert!(visible_indices(&rows, "zzz").is_empty());
        assert_eq!(visible_indices(&rows, "n"), vec![0]);
        assert!(visible_indices(&rows, "s").is_empty());
        assert_eq!(visible_indices(&rows, "ot"), vec![0]);
    }

    #[test]
    fn selection_stats_marks_unfinished_folders() {
        let mut tab = Tab::new(1, PathBuf::from("/tmp"));
        tab.entries = vec![entry("a.txt", false, Some(100)), entry("dir", true, None)];
        tab.entries[1].size_kind = SizeKind::Pending;
        tab.selected.insert(PathBuf::from("a.txt"));
        tab.selected.insert(PathBuf::from("dir"));
        let stats = selection_stats(&tab);
        assert_eq!(stats.count, 2);
        assert_eq!(stats.bytes, 100);
        assert!(stats.partial);
    }

    #[test]
    fn shift_click_selects_a_range() {
        let visible = vec![
            PathBuf::from("a"),
            PathBuf::from("b"),
            PathBuf::from("c"),
            PathBuf::from("d"),
        ];
        let mut selected = HashSet::new();
        let mut anchor = None;
        apply_click(&mut selected, &mut anchor, &visible, 1, ClickMod::Plain);
        apply_click(&mut selected, &mut anchor, &visible, 3, ClickMod::Range);
        assert_eq!(selected.len(), 3);
        assert!(selected.contains(&PathBuf::from("b")));
        assert!(selected.contains(&PathBuf::from("d")));
        assert!(!selected.contains(&PathBuf::from("a")));
    }

    #[test]
    fn every_level_is_a_crumb() {
        let parts = crumbs(Path::new("/tmp/folio-demo/target/release"), None);
        let labels: Vec<&str> = parts.iter().map(|crumb| crumb.label.as_str()).collect();
        assert_eq!(labels, ["/", "tmp", "folio-demo", "target", "release"]);
        assert_eq!(parts[2].path, PathBuf::from("/tmp/folio-demo"));
        assert_eq!(parts[4].path, PathBuf::from("/tmp/folio-demo/target/release"));
    }

    #[test]
    fn crumbs_all_shown_when_they_fit() {
        let widths = [20.0, 50.0, 40.0, 60.0];
        // 每个 +10 的分隔下拉：总宽 210。
        assert!(crumb_overflow(&widths, 10.0, 20.0, 210.0).is_empty());
        assert!(crumb_overflow(&widths, 10.0, 20.0, 500.0).is_empty());
    }

    #[test]
    fn crumb_overflow_folds_oldest_middle_levels_first() {
        let widths = [20.0, 50.0, 40.0, 60.0, 30.0];
        // 全部 250；放 200 时：折掉 50 那层后 = 250 + 30 - 60 = 220 仍超，再折 40 那层 = 170。
        assert_eq!(crumb_overflow(&widths, 10.0, 20.0, 200.0), 1..3);
        // 宽一点只折一层。
        assert_eq!(crumb_overflow(&widths, 10.0, 20.0, 225.0), 1..2);
        // 再窄也保留首尾：最多折到倒数第二个。
        assert_eq!(crumb_overflow(&widths, 10.0, 20.0, 10.0), 1..4);
    }

    #[test]
    fn crumb_overflow_never_hides_first_or_last() {
        assert!(crumb_overflow(&[100.0, 100.0], 10.0, 20.0, 10.0).is_empty());
        assert!(crumb_overflow(&[100.0], 10.0, 20.0, 10.0).is_empty());
        assert!(crumb_overflow(&[], 10.0, 20.0, 10.0).is_empty());
    }

    #[test]
    fn crumbs_under_home_show_every_level_from_root() {
        let home = Path::new("/home/demo");
        let parts = crumbs(Path::new("/home/demo/src"), Some(home));
        let labels: Vec<&str> = parts.iter().map(|crumb| crumb.label.as_str()).collect();
        assert_eq!(labels, ["/", "home", "demo", "src"]);
        assert_eq!(parts[1].path, PathBuf::from("/home"));
        assert!(parts[2].is_home);
        assert!(!parts[1].is_home && !parts[3].is_home);
        assert_eq!(parts[3].path, PathBuf::from("/home/demo/src"));
        // 正好停在主目录上也一样拆开，不再只剩一个「主目录」。
        let at_home = crumbs(home, Some(home));
        assert_eq!(at_home.len(), 3);
        assert!(at_home.last().unwrap().is_home);
    }

    #[test]
    fn crumbs_handle_parent_components() {
        let parts = crumbs(Path::new("/a/b/../c"), None);
        let labels: Vec<&str> = parts.iter().map(|crumb| crumb.label.as_str()).collect();
        assert_eq!(labels, ["/", "a", "c"]);
        assert_eq!(parts[2].path, PathBuf::from("/a/c"));
    }

    #[test]
    fn nested_selection_keeps_the_parent() {
        let paths = vec![
            PathBuf::from("/a"),
            PathBuf::from("/a/b"),
            PathBuf::from("/c"),
        ];
        let roots = roots_only(&paths);
        assert_eq!(roots, vec![PathBuf::from("/a"), PathBuf::from("/c")]);
    }

    #[test]
    fn ctrl_moves_focus_without_touching_selection() {
        let visible: Vec<PathBuf> = ["/a", "/b", "/c", "/d"].iter().map(PathBuf::from).collect();
        let mut selected = HashSet::new();
        let mut anchor = None;
        let cursor = place_cursor(&mut selected, &mut anchor, &visible, 0, CursorMode::Select);
        assert_eq!(cursor, Some(PathBuf::from("/a")));
        let cursor = place_cursor(&mut selected, &mut anchor, &visible, 2, CursorMode::FocusOnly);
        assert_eq!(cursor, Some(PathBuf::from("/c")));
        assert_eq!(selected.len(), 1);
        assert!(selected.contains(&PathBuf::from("/a")));
        toggle_focused(&mut selected, &mut anchor, cursor.as_ref());
        assert!(selected.contains(&PathBuf::from("/a")));
        assert!(selected.contains(&PathBuf::from("/c")));
        toggle_focused(&mut selected, &mut anchor, cursor.as_ref());
        assert!(!selected.contains(&PathBuf::from("/c")));
        toggle_focused(&mut selected, &mut anchor, cursor.as_ref());
        let cursor = place_cursor(&mut selected, &mut anchor, &visible, 3, CursorMode::Extend);
        assert_eq!(cursor, Some(PathBuf::from("/d")));
        assert_eq!(selected.len(), 2);
        assert!(selected.contains(&PathBuf::from("/c")) && selected.contains(&PathBuf::from("/d")));
        assert!(place_cursor(&mut selected, &mut anchor, &visible, 9, CursorMode::Select).is_none());
    }
}
