//! 地址栏补全：磁盘子项、收藏、最近、剪贴板路径。
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    Disk,
    Favorite,
    Recent,
    Clipboard,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Suggestion {
    pub path: PathBuf,
    pub source: Source,
}

impl Suggestion {
    pub fn label(&self) -> String {
        let tag = match self.source {
            Source::Disk => "",
            Source::Favorite => "  ·收藏",
            Source::Recent => "  ·最近",
            Source::Clipboard => "  ·剪贴板",
        };
        format!("{}{tag}", self.path.display())
    }
}

/// 从输入文本拆出「目录前缀」和「正在输入的文件名片段」。
/// 末尾 `/` 时父目录去掉尾斜杠，避免个别平台 `read_dir` 行为怪异。
pub fn split_prefix(input: &str) -> (PathBuf, String) {
    let text = input.trim();
    if text.is_empty() {
        return (PathBuf::from("/"), String::new());
    }
    if text.ends_with('/') {
        let trimmed = text.trim_end_matches('/');
        let parent = if trimmed.is_empty() {
            PathBuf::from("/")
        } else {
            PathBuf::from(trimmed)
        };
        return (parent, String::new());
    }
    let path = PathBuf::from(text);
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            (parent.to_path_buf(), name)
        }
        _ => (PathBuf::from("/"), text.trim_start_matches('/').to_string()),
    }
}

fn starts_with_ignore_case(name: &str, prefix: &str) -> bool {
    if prefix.is_empty() {
        return true;
    }
    name.to_lowercase().starts_with(&prefix.to_lowercase())
}

fn push_unique(out: &mut Vec<Suggestion>, seen: &mut Vec<PathBuf>, path: PathBuf, source: Source) {
    if seen.iter().any(|item| item == &path) {
        return;
    }
    seen.push(path.clone());
    out.push(Suggestion { path, source });
}

/// 收集补全建议。空输入时先列收藏/最近/剪贴板；有输入时磁盘子项与匹配的收藏等一起给出。
pub fn suggest(
    input: &str,
    favorites: &[PathBuf],
    recent: &[PathBuf],
    clipboard: &[PathBuf],
    limit: usize,
) -> Vec<Suggestion> {
    let limit = limit.max(1);
    let (parent, prefix) = split_prefix(input);
    let mut out = Vec::new();
    let mut seen = Vec::new();
    let input_lower = input.trim().to_lowercase();
    let empty_input = input_lower.is_empty();

    let matches_input = |path: &Path| -> bool {
        if empty_input {
            return true;
        }
        path.to_string_lossy()
            .to_lowercase()
            .contains(&input_lower)
            || path
                .file_name()
                .map(|n| starts_with_ignore_case(&n.to_string_lossy(), &prefix))
                .unwrap_or(false)
    };

    let push_tagged = |out: &mut Vec<Suggestion>,
                       seen: &mut Vec<PathBuf>,
                       paths: &[PathBuf],
                       source: Source,
                       limit: usize| {
        for path in paths {
            if out.len() >= limit {
                break;
            }
            if matches_input(path) {
                push_unique(out, seen, path.clone(), source.clone());
            }
        }
    };

    // 空输入：快捷位置优先，避免整盘根目录刷屏。
    if empty_input {
        push_tagged(&mut out, &mut seen, favorites, Source::Favorite, limit);
        push_tagged(&mut out, &mut seen, recent, Source::Recent, limit);
        push_tagged(&mut out, &mut seen, clipboard, Source::Clipboard, limit);
        return out;
    }

    if let Ok(read) = fs::read_dir(&parent) {
        let mut names: Vec<(String, PathBuf, bool)> = Vec::new();
        for item in read.flatten() {
            let name = item.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') && !prefix.starts_with('.') {
                continue;
            }
            if !starts_with_ignore_case(&name, &prefix) {
                continue;
            }
            let path = item.path();
            let is_dir = item.file_type().map(|t| t.is_dir()).unwrap_or(false);
            names.push((name, path, is_dir));
        }
        names.sort_by(|a, b| {
            b.2.cmp(&a.2)
                .then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase()))
        });
        for (_, path, _) in names {
            if out.len() >= limit {
                break;
            }
            push_unique(&mut out, &mut seen, path, Source::Disk);
        }
    }

    push_tagged(&mut out, &mut seen, favorites, Source::Favorite, limit);
    push_tagged(&mut out, &mut seen, recent, Source::Recent, limit);
    push_tagged(&mut out, &mut seen, clipboard, Source::Clipboard, limit);
    out
}

/// 从剪贴板文本里抽出路径：支持 folio transfer、uri-list、或纯路径行。
pub fn paths_from_clipboard_text(text: &str) -> Vec<PathBuf> {
    let transfer = crate::clipuri::decode_transfer(text);
    if !transfer.paths.is_empty() {
        return transfer.paths;
    }
    let uri = crate::clipuri::decode_uri_list(text);
    if !uri.is_empty() {
        return uri;
    }
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .filter(|line| line.starts_with('/') || line.starts_with('~'))
        .map(|line| {
            if let Some(rest) = line.strip_prefix("~/") {
                if let Some(home) = dirs::home_dir() {
                    return home.join(rest);
                }
            }
            if line == "~" {
                return dirs::home_dir().unwrap_or_else(|| PathBuf::from("/"));
            }
            PathBuf::from(line)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn scratch(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("folio-pc-{tag}-{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn split_prefix_handles_trailing_slash_and_partial_name() {
        assert_eq!(
            split_prefix("/tmp/foo/"),
            (PathBuf::from("/tmp/foo"), String::new())
        );
        assert_eq!(split_prefix("/"), (PathBuf::from("/"), String::new()));
        assert_eq!(
            split_prefix("/tmp/fo"),
            (PathBuf::from("/tmp"), "fo".to_string())
        );
    }

    #[test]
    fn suggest_lists_disk_children_and_tagged_sources() {
        let dir = scratch("sug");
        fs::create_dir(dir.join("alpha")).unwrap();
        fs::create_dir(dir.join("beta")).unwrap();
        fs::write(dir.join("alpha.txt"), b"x").unwrap();
        let fav = dir.join("alpha");
        let recent = dir.join("beta");
        let clip = PathBuf::from("/clip/only");
        let input = format!("{}/a", dir.display());
        let hits = suggest(
            &input,
            &[fav.clone()],
            &[recent.clone()],
            &[clip.clone()],
            20,
        );
        assert!(
            hits.iter().any(|s| s.path == dir.join("alpha") && s.source == Source::Disk),
            "{hits:?}"
        );
        assert!(hits.iter().any(|s| s.path == dir.join("alpha.txt")));
        let open = suggest("", &[fav.clone()], &[recent.clone()], &[clip.clone()], 10);
        assert!(open.iter().any(|s| s.source == Source::Favorite));
        assert!(open.iter().any(|s| s.source == Source::Recent));
        assert!(open.iter().any(|s| s.path == clip && s.source == Source::Clipboard));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn trailing_slash_lists_all_disk_children() {
        let dir = scratch("all");
        fs::create_dir(dir.join("assets")).unwrap();
        fs::create_dir(dir.join("docs")).unwrap();
        fs::create_dir(dir.join("src")).unwrap();
        fs::create_dir(dir.join("target")).unwrap();
        fs::write(dir.join("Cargo.toml"), b"x").unwrap();
        fs::write(dir.join("README.md"), b"x").unwrap();
        let input = format!("{}/", dir.display());
        let hits = suggest(&input, &[], &[], &[], 32);
        let names: Vec<_> = hits
            .iter()
            .filter(|s| s.source == Source::Disk)
            .map(|s| s.path.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        for need in ["assets", "docs", "src", "target", "Cargo.toml", "README.md"] {
            assert!(names.iter().any(|n| n == need), "missing {need} in {names:?}");
        }
        let _ = fs::remove_dir_all(dir);
    }

    #[cfg(unix)]
    #[test]
    fn clipboard_text_yields_paths() {
        let text = "copy\nfile:///tmp/a\nfile:///tmp/b\n";
        let paths = paths_from_clipboard_text(text);
        assert_eq!(paths, vec![PathBuf::from("/tmp/a"), PathBuf::from("/tmp/b")]);
        let plain = paths_from_clipboard_text("/home/x\n/tmp/y\n");
        assert_eq!(plain, vec![PathBuf::from("/home/x"), PathBuf::from("/tmp/y")]);
    }
}
