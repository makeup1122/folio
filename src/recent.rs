use std::path::{Path, PathBuf};

/// 最近位置默认留多少条。
pub const DEFAULT_LIMIT: usize = 30;
/// 设置里可选的上限。
pub const LIMITS: &[usize] = &[10, 30, 100];

/// 记一个刚打开的目录。重复的挪到最前面，超出上限的从尾部丢掉。
pub fn remember(list: &mut Vec<PathBuf>, path: &Path, limit: usize) {
    list.retain(|item| item != path);
    list.insert(0, path.to_path_buf());
    list.truncate(limit.max(1));
}

/// 读会话时把上限收进可选范围，列表也按上限截断。
pub fn normalize(list: &mut Vec<PathBuf>, limit: &mut usize) {
    if !LIMITS.contains(limit) {
        *limit = DEFAULT_LIMIT;
    }
    let mut seen = Vec::new();
    list.retain(|item| {
        if seen.contains(item) {
            false
        } else {
            seen.push(item.clone());
            true
        }
    });
    list.truncate(*limit);
}

/// 最近目标留多少条。
pub const TARGET_LIMIT: usize = 10;

pub fn default_limit() -> usize {
    DEFAULT_LIMIT
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicates_move_to_top_and_limit_drops_oldest() {
        let mut list = Vec::new();
        remember(&mut list, Path::new("/a"), 3);
        remember(&mut list, Path::new("/b"), 3);
        remember(&mut list, Path::new("/c"), 3);
        remember(&mut list, Path::new("/a"), 3);
        assert_eq!(
            list,
            vec![PathBuf::from("/a"), PathBuf::from("/c"), PathBuf::from("/b")]
        );
        remember(&mut list, Path::new("/d"), 3);
        assert_eq!(list.len(), 3);
        assert_eq!(list[0], PathBuf::from("/d"));
        assert!(!list.contains(&PathBuf::from("/b")));
        list.clear();
        assert!(list.is_empty());
    }

    #[test]
    fn normalize_fixes_limit_and_dedupes() {
        let mut list = vec![PathBuf::from("/a"), PathBuf::from("/a"), PathBuf::from("/b")];
        let mut limit = 7;
        normalize(&mut list, &mut limit);
        assert_eq!(limit, DEFAULT_LIMIT);
        assert_eq!(list, vec![PathBuf::from("/a"), PathBuf::from("/b")]);
        let mut many: Vec<PathBuf> = (0..20).map(|n| PathBuf::from(format!("/{n}"))).collect();
        let mut small = 10;
        normalize(&mut many, &mut small);
        assert_eq!(many.len(), 10);
    }

    #[test]
    fn recent_targets_keep_ten_newest() {
        let mut targets = Vec::new();
        for index in 0..12 {
            remember(&mut targets, Path::new(&format!("/t{index}")), TARGET_LIMIT);
        }
        assert_eq!(targets.len(), TARGET_LIMIT);
        assert_eq!(targets[0], PathBuf::from("/t11"));
        assert!(!targets.contains(&PathBuf::from("/t1")));
    }
}
