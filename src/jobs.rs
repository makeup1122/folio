/// 后台任务的代次。目录已经换过之后，旧的大小、缩略图和搜索结果都丢掉。
pub fn is_current(job: u64, current: u64) -> bool {
    job == current
}

pub fn apply_if_current<T>(job: u64, current: u64, value: T) -> Option<T> {
    if is_current(job, current) {
        Some(value)
    } else {
        None
    }
}

pub fn take_size(job: u64, current: u64, size: u64) -> Option<u64> {
    apply_if_current(job, current, size)
}

pub fn take_thumb(job: u64, current: u64, bytes: Vec<u8>) -> Option<Vec<u8>> {
    apply_if_current(job, current, bytes)
}

#[cfg(test)]
pub fn take_search(job: u64, current: u64, hits: Vec<std::path::PathBuf>) -> Option<Vec<std::path::PathBuf>> {
    apply_if_current(job, current, hits)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn stale_size_thumbnail_and_search_results_are_dropped() {
        assert_eq!(take_size(4, 4, 12), Some(12));
        assert_eq!(take_size(4, 5, 12), None);
        assert_eq!(take_thumb(1, 2, vec![1, 2, 3]), None);
        assert_eq!(take_thumb(2, 2, vec![9]).as_deref(), Some(&[9][..]));
        let hit = PathBuf::from("/tmp/found");
        assert!(take_search(7, 8, vec![hit.clone()]).is_none());
        assert_eq!(take_search(8, 8, vec![hit.clone()]).unwrap(), vec![hit]);
    }
}
