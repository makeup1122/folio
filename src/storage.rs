use std::path::{Path, PathBuf};

/// 手机和云存储只有在已经挂载成目录时才能浏览。否则明确说不可用。
pub fn open_mounted(kind: &str, mounted: Option<&Path>) -> Result<PathBuf, String> {
    match mounted {
        Some(path) if path.is_dir() => Ok(path.to_path_buf()),
        _ => Err(format!("{kind}没有挂载，不能当成本地目录")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn unmounted_phone_or_cloud_is_unavailable() {
        let err = open_mounted("手机", None).unwrap_err();
        assert!(err.contains("没有挂载"));
        let missing = std::env::temp_dir().join(format!("folio-missing-cloud-{}", std::process::id()));
        let err = open_mounted("云存储", Some(&missing)).unwrap_err();
        assert!(err.contains("没有挂载"));
        let dir = std::env::temp_dir().join(format!("folio-cloud-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        assert_eq!(open_mounted("云存储", Some(&dir)).unwrap(), dir);
        let _ = fs::remove_dir_all(dir);
    }
}
