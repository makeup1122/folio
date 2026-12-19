use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime};

const MAX_NODES: usize = 300_000;
pub const MAX_HITS: usize = 5_000;

/// 一条搜索结果，连同列表里要显示的元数据（在后台线程里读好，不占界面线程）。
#[derive(Clone, Debug)]
pub struct Hit {
    pub path: PathBuf,
    pub name: String,
    pub is_dir: bool,
    pub is_symlink: bool,
    pub size: Option<u64>,
    pub modified: Option<SystemTime>,
}

impl Hit {
    pub fn from_path(path: PathBuf) -> Self {
        let meta = fs::symlink_metadata(&path).ok();
        let is_symlink = meta.as_ref().is_some_and(|meta| meta.file_type().is_symlink());
        // 链接按它指向的目标算是不是文件夹（指向文件夹的链接可以双击进入）。
        let is_dir = if is_symlink {
            fs::metadata(&path).map(|meta| meta.is_dir()).unwrap_or(false)
        } else {
            meta.as_ref().is_some_and(|meta| meta.is_dir())
        };
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string());
        Self {
            size: meta.as_ref().filter(|_| !is_dir).map(|meta| meta.len()),
            modified: meta.as_ref().and_then(|meta| meta.modified().ok()),
            path,
            name,
            is_dir,
            is_symlink,
        }
    }

    /// 「文件位置」：所在目录。
    pub fn location(&self) -> String {
        self.path
            .parent()
            .map(|parent| parent.display().to_string())
            .unwrap_or_default()
    }

    /// 「类型」列，和文件列表的写法一致。
    pub fn kind_text(&self) -> String {
        if self.is_symlink && !self.is_dir {
            return "链接".to_string();
        }
        if self.is_dir {
            return if self.is_symlink { "文件夹链接".to_string() } else { "文件夹".to_string() };
        }
        match self.name.rsplit_once('.') {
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

    /// 「大小」列：文件夹不显示大小。
    pub fn size_text(&self) -> String {
        match self.size {
            Some(size) => crate::model::format_size(size),
            None => String::new(),
        }
    }
}

/// 结果列表可以按哪一列排序。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortCol {
    Name,
    Modified,
    Kind,
    Size,
    Location,
}

impl SortCol {
    pub fn label(self) -> &'static str {
        match self {
            SortCol::Name => "名称",
            SortCol::Modified => "修改时间",
            SortCol::Kind => "类型",
            SortCol::Size => "大小",
            SortCol::Location => "位置",
        }
    }
}

fn natural_name(a: &str, b: &str) -> std::cmp::Ordering {
    a.to_lowercase().cmp(&b.to_lowercase()).then_with(|| a.cmp(b))
}

/// 按某一列排序；同一列里再按位置、名称排，结果稳定。名称和位置不区分大小写。
pub fn sort_hits(hits: &mut [Hit], col: SortCol, asc: bool) {
    hits.sort_by(|a, b| {
        let tie = || natural_name(&a.location(), &b.location()).then_with(|| natural_name(&a.name, &b.name));
        let ord = match col {
            SortCol::Name => natural_name(&a.name, &b.name).then_with(tie),
            SortCol::Modified => a.modified.cmp(&b.modified).then_with(tie),
            SortCol::Kind => natural_name(&a.kind_text(), &b.kind_text()).then_with(tie),
            // 文件夹没有大小，按 0 算。
            SortCol::Size => a.size.unwrap_or(0).cmp(&b.size.unwrap_or(0)).then_with(tie),
            SortCol::Location => natural_name(&a.location(), &b.location()).then_with(|| natural_name(&a.name, &b.name)),
        };
        if asc { ord } else { ord.reverse() }
    });
}

/// 一次搜索结束时的情况。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SearchEnd {
    /// 扫过的项目或结果数到了上限，结果不完整。
    pub truncated: bool,
    /// 中途被取消（用户停止、改了搜索词或关了窗口）。
    pub cancelled: bool,
}

pub fn reveal(path: &Path) -> Option<(PathBuf, PathBuf)> {
    let parent = path.parent()?.to_path_buf();
    if parent.as_os_str().is_empty() {
        return None;
    }
    Some((parent, path.to_path_buf()))
}

pub fn name_matches(name: &str, pattern: &str) -> bool {
    if pattern.contains('*') || pattern.contains('?') {
        glob_match(pattern.as_bytes(), name.as_bytes())
    } else {
        !pattern.is_empty() && name.contains(pattern)
    }
}

/// 不区分大小写的匹配（Windows 上文件名本来就不分大小写）。
pub fn name_matches_ci(name: &str, pattern: &str) -> bool {
    name_matches(&name.to_lowercase(), &pattern.to_lowercase())
}

#[cfg(test)]
pub fn search(
    root: &Path,
    pattern: &str,
    cancel: &AtomicBool,
    show_hidden: bool,
) -> Result<Vec<PathBuf>, String> {
    let mut hits = Vec::new();
    let end = search_stream(root, pattern, cancel, show_hidden, false, |batch| {
        hits.extend(batch.into_iter().map(|hit| hit.path));
    })?;
    if end.cancelled {
        return Err("已取消".to_string());
    }
    Ok(hits)
}

/// 后台搜索：边找边把结果分批交给 on_batch，界面可以一边显示一边继续。
/// 不进入隐藏目录和符号链接；show_hidden 为假时也跳过隐藏文件。
pub fn search_stream(
    root: &Path,
    pattern: &str,
    cancel: &AtomicBool,
    show_hidden: bool,
    case_insensitive: bool,
    mut on_batch: impl FnMut(Vec<Hit>),
) -> Result<SearchEnd, String> {
    if pattern.is_empty() {
        return Err("请输入要找的名字".to_string());
    }
    let mut end = SearchEnd::default();
    let mut batch = Vec::new();
    let mut last_flush = Instant::now();
    let mut stack = vec![root.to_path_buf()];
    let mut seen = 0usize;
    let mut found = 0usize;
    'walk: while let Some(dir) = stack.pop() {
        if cancel.load(Ordering::Relaxed) {
            end.cancelled = true;
            break;
        }
        let read = match fs::read_dir(&dir) {
            Ok(read) => read,
            Err(_) => continue,
        };
        for item in read.flatten() {
            seen += 1;
            if seen > MAX_NODES || found >= MAX_HITS {
                end.truncated = true;
                break 'walk;
            }
            if seen % 256 == 0 && cancel.load(Ordering::Relaxed) {
                end.cancelled = true;
                break 'walk;
            }
            let name = item.file_name();
            let display = name.to_string_lossy();
            let hidden = display.starts_with('.');
            if !show_hidden && hidden {
                continue;
            }
            let path = item.path();
            let matched = if case_insensitive {
                name_matches_ci(&display, pattern)
            } else {
                name_matches(&display, pattern)
            };
            if matched {
                found += 1;
                batch.push(Hit::from_path(path.clone()));
            }
            // 攒一小批或隔一小会儿就交出去，结果能陆续显示出来。
            if !batch.is_empty()
                && (batch.len() >= 64 || last_flush.elapsed() >= Duration::from_millis(120))
            {
                on_batch(std::mem::take(&mut batch));
                last_flush = Instant::now();
            }
            let meta = match fs::symlink_metadata(&path) {
                Ok(meta) => meta,
                Err(_) => continue,
            };
            if meta.is_dir() && !meta.file_type().is_symlink() && !(hidden && !show_hidden) {
                stack.push(path);
            }
        }
    }
    if !batch.is_empty() {
        on_batch(batch);
    }
    Ok(end)
}

fn glob_match(pattern: &[u8], text: &[u8]) -> bool {
    let mut pattern_index = 0;
    let mut text_index = 0;
    let mut star_pattern = None;
    let mut star_text = 0;
    while text_index < text.len() {
        if pattern_index < pattern.len()
            && (pattern[pattern_index] == b'?' || pattern[pattern_index] == text[text_index])
        {
            pattern_index += 1;
            text_index += 1;
        } else if pattern_index < pattern.len() && pattern[pattern_index] == b'*' {
            star_pattern = Some(pattern_index);
            star_text = text_index;
            pattern_index += 1;
        } else if let Some(star) = star_pattern {
            pattern_index = star + 1;
            star_text += 1;
            text_index = star_text;
        } else {
            return false;
        }
    }
    while pattern_index < pattern.len() && pattern[pattern_index] == b'*' {
        pattern_index += 1;
    }
    pattern_index == pattern.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp_root(tag: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("folio-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        root
    }

    #[test]
    fn search_finds_a_nested_name_and_can_be_cancelled() {
        let root = temp_root("find");
        let nested = root.join("sub");
        fs::create_dir_all(&nested).unwrap();
        let hit = nested.join("needle.txt");
        fs::write(&hit, b"x").unwrap();
        fs::create_dir_all(root.join(".hidden")).unwrap();
        fs::write(root.join(".hidden").join("needle.txt"), b"z").unwrap();

        let cancel = AtomicBool::new(false);
        let found = search(&root, "needle*", &cancel, false).unwrap();
        assert_eq!(found, vec![hit.clone()]);
        let (parent, child) = reveal(&hit).unwrap();
        assert_eq!(parent, nested);
        assert_eq!(child, hit);

        cancel.store(true, Ordering::Relaxed);
        let err = search(&root, "needle*", &cancel, true).unwrap_err();
        assert!(err.contains("取消"));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn stream_reports_hits_with_metadata_in_batches() {
        let root = temp_root("find-stream");
        let nested = root.join("docs");
        fs::create_dir_all(&nested).unwrap();
        for i in 0..150 {
            fs::write(nested.join(format!("report-{i:03}.txt")), vec![b'x'; i]).unwrap();
        }
        fs::create_dir_all(root.join("report-dir")).unwrap();
        let cancel = AtomicBool::new(false);
        let mut batches = 0;
        let mut hits = Vec::new();
        let end = search_stream(&root, "report*", &cancel, false, false, |batch| {
            batches += 1;
            hits.extend(batch);
        })
        .unwrap();
        assert_eq!(end, SearchEnd::default());
        assert_eq!(hits.len(), 151);
        assert!(batches >= 2, "结果应该分批交出，实际 {batches} 批");
        let dir = hits.iter().find(|hit| hit.name == "report-dir").unwrap();
        assert!(dir.is_dir);
        assert_eq!(dir.kind_text(), "文件夹");
        assert_eq!(dir.size, None);
        assert_eq!(dir.location(), root.display().to_string());
        let file = hits.iter().find(|hit| hit.name == "report-007.txt").unwrap();
        assert_eq!(file.size, Some(7));
        assert!(file.modified.is_some());
        assert_eq!(file.kind_text(), "TXT 文件");
        assert_eq!(file.location(), nested.display().to_string());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn case_insensitive_matching_and_cancel_flag() {
        let root = temp_root("find-ci");
        fs::write(root.join("ReadMe.MD"), b"x").unwrap();
        let cancel = AtomicBool::new(false);
        let mut hits = Vec::new();
        search_stream(&root, "readme*", &cancel, false, false, |b| hits.extend(b)).unwrap();
        assert!(hits.is_empty());
        search_stream(&root, "readme*", &cancel, false, true, |b| hits.extend(b)).unwrap();
        assert_eq!(hits.len(), 1);
        cancel.store(true, Ordering::Relaxed);
        let end = search_stream(&root, "readme*", &cancel, false, true, |_| {}).unwrap();
        assert!(end.cancelled);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn sorting_by_each_column() {
        let hit = |path: &str, is_dir: bool, size: Option<u64>, secs: u64| Hit {
            path: PathBuf::from(path),
            name: Path::new(path).file_name().unwrap().to_string_lossy().into_owned(),
            is_dir,
            is_symlink: false,
            size,
            modified: Some(SystemTime::UNIX_EPOCH + Duration::from_secs(secs)),
        };
        let base = vec![
            hit("/r/b/Apple.txt", false, Some(30), 10),
            hit("/r/a/banana.PNG", false, Some(10), 30),
            hit("/r/c/cherry", true, None, 20),
        ];
        let names = |hits: &[Hit]| hits.iter().map(|h| h.name.clone()).collect::<Vec<_>>();

        let mut hits = base.clone();
        sort_hits(&mut hits, SortCol::Name, true);
        assert_eq!(names(&hits), ["Apple.txt", "banana.PNG", "cherry"]);
        sort_hits(&mut hits, SortCol::Name, false);
        assert_eq!(names(&hits), ["cherry", "banana.PNG", "Apple.txt"]);

        let mut hits = base.clone();
        sort_hits(&mut hits, SortCol::Modified, true);
        assert_eq!(names(&hits), ["Apple.txt", "cherry", "banana.PNG"]);

        let mut hits = base.clone();
        sort_hits(&mut hits, SortCol::Size, false);
        assert_eq!(names(&hits), ["Apple.txt", "banana.PNG", "cherry"]);

        let mut hits = base.clone();
        sort_hits(&mut hits, SortCol::Location, true);
        assert_eq!(names(&hits), ["banana.PNG", "Apple.txt", "cherry"]);

        let mut hits = base.clone();
        sort_hits(&mut hits, SortCol::Kind, true);
        assert_eq!(names(&hits), ["banana.PNG", "Apple.txt", "cherry"]);
        assert_eq!(SortCol::Location.label(), "位置");
    }

    #[cfg(unix)]
    #[test]
    fn search_does_not_follow_symlink_outside_when_hidden_filtered() {
        use std::os::unix::fs::symlink;
        let root = temp_root("find-link");
        let outside = root.with_extension("outside");
        let _ = fs::remove_dir_all(&outside);
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("only-via-link.txt"), b"y").unwrap();
        symlink(&outside, root.join("link")).unwrap();
        let cancel = AtomicBool::new(false);
        assert!(search(&root, "only-via-link.txt", &cancel, true)
            .unwrap()
            .is_empty());
        let _ = fs::remove_dir_all(root);
        let _ = fs::remove_dir_all(outside);
    }
}
