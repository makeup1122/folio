use std::path::Path;
#[cfg(not(target_os = "linux"))]
use std::path::PathBuf;
#[cfg(not(target_os = "linux"))]
use std::time::SystemTime;

/// 目录变化监听。Linux 用 inotify；其他平台比较目录修改时间。
pub struct DirWatch {
    #[cfg(target_os = "linux")]
    fd: i32,
    #[cfg(target_os = "linux")]
    wd: i32,
    #[cfg(not(target_os = "linux"))]
    path: PathBuf,
    #[cfg(not(target_os = "linux"))]
    stamp: std::sync::Mutex<Option<SystemTime>>,
}

impl DirWatch {
    pub fn open(path: &Path) -> Result<Self, String> {
        #[cfg(target_os = "linux")]
        {
            use std::ffi::CString;
            use std::os::unix::ffi::OsStrExt;
            let fd = unsafe { libc::inotify_init1(libc::IN_NONBLOCK | libc::IN_CLOEXEC) };
            if fd < 0 {
                return Err(format!("无法监听 {}：{}", path.display(), std::io::Error::last_os_error()));
            }
            let bytes = path.as_os_str().as_bytes();
            let name = CString::new(bytes).map_err(|_| format!("路径含有空字节：{}", path.display()))?;
            let mask = libc::IN_CREATE
                | libc::IN_DELETE
                | libc::IN_MODIFY
                | libc::IN_MOVED_FROM
                | libc::IN_MOVED_TO
                | libc::IN_ATTRIB
                | libc::IN_CLOSE_WRITE;
            let wd = unsafe { libc::inotify_add_watch(fd, name.as_ptr(), mask) };
            if wd < 0 {
                unsafe { libc::close(fd) };
                return Err(format!("无法监听 {}：{}", path.display(), std::io::Error::last_os_error()));
            }
            Ok(Self { fd, wd })
        }
        #[cfg(not(target_os = "linux"))]
        {
            let stamp = std::fs::metadata(path).and_then(|m| m.modified()).ok();
            Ok(Self {
                path: path.to_path_buf(),
                stamp: std::sync::Mutex::new(stamp),
            })
        }
    }

    pub fn poll_change(&self) -> bool {
        #[cfg(target_os = "linux")]
        {
            let mut buf = [0u8; 4096];
            let read = unsafe { libc::read(self.fd, buf.as_mut_ptr().cast(), buf.len()) };
            read > 0
        }
        #[cfg(not(target_os = "linux"))]
        {
            let now = std::fs::metadata(&self.path).and_then(|m| m.modified()).ok();
            let Ok(mut guard) = self.stamp.lock() else { return false };
            let changed = match (*guard, now) {
                (Some(prev), Some(cur)) => cur > prev,
                (None, Some(_)) => true,
                _ => false,
            };
            if changed {
                *guard = now;
            }
            changed
        }
    }
}

#[cfg(target_os = "linux")]
impl Drop for DirWatch {
    fn drop(&mut self) {
        unsafe {
            libc::inotify_rm_watch(self.fd, self.wd);
            libc::close(self.fd);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::thread;
    use std::time::Duration;

    #[test]
    fn creating_a_file_wakes_the_directory_watch() {
        let dir = std::env::temp_dir().join(format!("folio-watch-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let watch = DirWatch::open(&dir).unwrap();
        let _ = watch.poll_change();
        fs::write(dir.join("arrived.txt"), b"x").unwrap();
        let mut seen = false;
        for _ in 0..50 {
            if watch.poll_change() {
                seen = true;
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        assert!(seen);
        let _ = fs::remove_dir_all(dir);
    }
}
