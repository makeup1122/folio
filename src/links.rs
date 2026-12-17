use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::fsops::unique_dest;

/// 在 `dir` 里给 `target` 建符号链接。重名时换一个名字，不覆盖已有文件。
/// 链接里写绝对路径，链接挪到别处也还指向原处。
pub fn make_symlink(target: &Path, dir: &Path) -> Result<PathBuf, String> {
    let name = target.file_name().ok_or("不能给这个路径建链接")?;
    let absolute = absolute(target);
    let is_dir = absolute.is_dir();
    let dest = unique_dest(dir, name, is_dir);
    {
        #[cfg(unix)]
        { std::os::unix::fs::symlink(&absolute, &dest) }
        #[cfg(windows)]
        {
            if absolute.is_dir() {
                std::os::windows::fs::symlink_dir(&absolute, &dest)
            } else {
                std::os::windows::fs::symlink_file(&absolute, &dest)
            }
        }
        #[cfg(not(any(unix, windows)))]
        { Err(std::io::Error::new(std::io::ErrorKind::Unsupported, "symlink unsupported")) }
    }
        .map_err(|err| format!("无法创建符号链接 {}：{err}", dest.display()))?;
    Ok(dest)
}

/// 在 `dir` 里给 `target` 建硬链接。目录和跨文件系统都不行，会直接说明原因。
pub fn make_hardlink(target: &Path, dir: &Path) -> Result<PathBuf, String> {
    let meta = fs::symlink_metadata(target)
        .map_err(|err| format!("无法读取 {}：{err}", target.display()))?;
    if meta.is_dir() {
        return Err("文件夹不能建硬链接，可以改建符号链接".to_string());
    }
    let name = target.file_name().ok_or("不能给这个路径建链接")?;
    let dest = unique_dest(dir, name, false);
    fs::hard_link(target, &dest).map_err(|err| hardlink_error(&err, &dest))?;
    Ok(dest)
}

pub fn hardlink_error(err: &io::Error, dest: &Path) -> String {
    if err.kind() == io::ErrorKind::CrossesDevices || (cfg!(unix) && err.raw_os_error() == Some(18)) || err.kind() == io::ErrorKind::CrossesDevices {
        "硬链接不能跨文件系统：目标目录在另一个分区或设备上。可以改建符号链接".to_string()
    } else {
        format!("无法创建硬链接 {}：{err}", dest.display())
    }
}

/// 符号链接最终指向哪里。相对链接按链接所在目录解析。目标不存在时报清楚。
pub fn link_target(link: &Path) -> Result<PathBuf, String> {
    let meta = fs::symlink_metadata(link)
        .map_err(|err| format!("无法读取 {}：{err}", link.display()))?;
    if !meta.file_type().is_symlink() {
        return Err("这不是符号链接".to_string());
    }
    let raw = fs::read_link(link).map_err(|err| format!("无法读取链接：{err}"))?;
    let joined = if raw.is_absolute() {
        raw
    } else {
        link.parent().unwrap_or(Path::new("/")).join(raw)
    };
    match fs::canonicalize(&joined) {
        Ok(path) => Ok(path),
        Err(_) => Err(format!("链接已失效，目标不存在：{}", joined.display())),
    }
}

/// 打开链接目标时去哪个目录、选中什么：文件夹直接进入，文件则进入所在目录并选中它。
pub fn open_plan(target: &Path) -> (PathBuf, Option<PathBuf>) {
    if target.is_dir() {
        (target.to_path_buf(), None)
    } else {
        let parent = target.parent().unwrap_or(Path::new("/")).to_path_buf();
        (parent, Some(target.to_path_buf()))
    }
}

/// 链接是不是坏的：链接本身在，指向的东西不在。
pub fn is_broken(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|meta| meta.file_type().is_symlink())
        && fs::metadata(path).is_err()
}

fn absolute(path: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map(|dir| dir.join(path))
            .unwrap_or_else(|_| path.to_path_buf())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(unix)]
    use std::os::unix::fs::MetadataExt;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("folio-links-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[cfg(unix)]
    #[test]
    fn symlink_and_hardlink_never_overwrite() {
        let dir = scratch("make");
        let src = dir.join("a.txt");
        fs::write(&src, "hi").unwrap();
        let out = dir.join("out");
        fs::create_dir(&out).unwrap();
        fs::write(out.join("a.txt"), "keep").unwrap();
        let link = make_symlink(&src, &out).unwrap();
        assert_eq!(link, out.join("a (2).txt"));
        assert_eq!(fs::read_to_string(out.join("a.txt")).unwrap(), "keep");
        assert_eq!(link_target(&link).unwrap(), fs::canonicalize(&src).unwrap());
        let hard = make_hardlink(&src, &out).unwrap();
        assert_eq!(hard, out.join("a (3).txt"));
        assert_eq!(fs::metadata(&hard).unwrap().ino(), fs::metadata(&src).unwrap().ino());
        assert!(make_hardlink(&out, &dir).unwrap_err().contains("文件夹"));
        let sub = make_symlink(&out, &dir).unwrap();
        assert_eq!(sub, dir.join("out (2)"));
        assert!(sub.is_dir());
        let _ = fs::remove_dir_all(dir);
    }

    #[cfg(unix)]
    #[test]
    fn broken_links_and_relative_targets_are_explained() {
        let dir = scratch("broken");
        fs::write(dir.join("real"), "x").unwrap();
        std::os::unix::fs::symlink("real", dir.join("rel")).unwrap();
        assert_eq!(link_target(&dir.join("rel")).unwrap(), fs::canonicalize(dir.join("real")).unwrap());
        std::os::unix::fs::symlink(dir.join("gone"), dir.join("dead")).unwrap();
        assert!(is_broken(&dir.join("dead")));
        assert!(!is_broken(&dir.join("rel")));
        assert!(link_target(&dir.join("dead")).unwrap_err().contains("链接已失效"));
        assert!(link_target(&dir.join("real")).unwrap_err().contains("不是符号链接"));
        let real = fs::canonicalize(dir.join("real")).unwrap();
        assert_eq!(open_plan(&real), (real.parent().unwrap().to_path_buf(), Some(real.clone())));
        assert_eq!(open_plan(real.parent().unwrap()), (real.parent().unwrap().to_path_buf(), None));
        let _ = fs::remove_dir_all(dir);
    }

    #[cfg(unix)]
    #[test]
    fn cross_device_hardlink_has_a_clear_message() {
        let err = io::Error::from_raw_os_error(libc::EXDEV);
        let text = hardlink_error(&err, Path::new("/mnt/x"));
        assert!(text.contains("不能跨文件系统"));
        let other = io::Error::from_raw_os_error(libc::EACCES);
        assert!(hardlink_error(&other, Path::new("/mnt/x")).starts_with("无法创建硬链接"));
    }
}
