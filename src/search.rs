use std::fs;
#[cfg(unix)]
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

const MAX_NODES: usize = 80_000;
const MAX_HITS: usize = 200;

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

pub fn search(
    root: &Path,
    pattern: &str,
    cancel: &AtomicBool,
    show_hidden: bool,
) -> Result<Vec<PathBuf>, String> {
    if pattern.is_empty() {
        return Err("请输入要找的名字".to_string());
    }
    if cancel.load(Ordering::Relaxed) {
        return Err("已取消".to_string());
    }
    let mut hits = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    let mut seen = 0usize;
    while let Some(dir) = stack.pop() {
        if cancel.load(Ordering::Relaxed) {
            return Err("已取消".to_string());
        }
        let read = match fs::read_dir(&dir) {
            Ok(read) => read,
            Err(_) => continue,
        };
        for item in read.flatten() {
            seen += 1;
            if seen > MAX_NODES || hits.len() >= MAX_HITS {
                return Ok(hits);
            }
            if cancel.load(Ordering::Relaxed) {
                return Err("已取消".to_string());
            }
            let name = item.file_name();
            if !show_hidden && name.to_string_lossy().starts_with('.') {
                continue;
            }
            let path = item.path();
            let display = name.to_string_lossy();
            if name_matches(&display, pattern) {
                hits.push(path.clone());
            }
            let meta = match fs::symlink_metadata(&path) {
                Ok(meta) => meta,
                Err(_) => continue,
            };
            if meta.is_dir() && !meta.file_type().is_symlink() {
                stack.push(path);
            }
        }
    }
    Ok(hits)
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

    #[test]
    fn search_finds_a_nested_name_and_can_be_cancelled() {
        let root = std::env::temp_dir().join(format!("folio-find-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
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

    #[cfg(unix)]
    #[test]
    fn search_does_not_follow_symlink_outside_when_hidden_filtered() {
        use std::os::unix::fs::symlink;
        let root = std::env::temp_dir().join(format!("folio-find-link-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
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
