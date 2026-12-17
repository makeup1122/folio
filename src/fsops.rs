use std::fs;
#[cfg(test)]
use std::fs::File;
use std::io;
#[cfg(unix)]
use std::os::unix::fs::MetadataExt;
#[cfg(test)]
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use crate::model::{Entry, SizeKind, roots_only, valid_file_name};
use crate::transfer::{ConflictBroker, ConflictChoice, OpProgress};

const MAX_NODES: usize = 80_000;
const MAX_TIME: Duration = Duration::from_secs(4);


fn name_is_hidden(name: &std::ffi::OsStr) -> bool {
    #[cfg(unix)]
    {
        #[cfg(unix)]
    use std::os::unix::ffi::OsStrExt;
        name.as_bytes().first() == Some(&b'.')
    }
    #[cfg(windows)]
    {
        name.to_string_lossy().starts_with('.')
    }
    #[cfg(not(any(unix, windows)))]
    {
        name.to_string_lossy().starts_with('.')
    }
}

fn entry_is_hidden(path: &Path, name: &std::ffi::OsStr) -> bool {
    if name_is_hidden(name) {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if let Ok(meta) = fs::symlink_metadata(path) {
            const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
            const FILE_ATTRIBUTE_SYSTEM: u32 = 0x4;
            let attrs = meta.file_attributes();
            return attrs & (FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM) != 0;
        }
    }
    let _ = path;
    false
}

pub fn list_dir(path: &Path, show_hidden: bool) -> Result<Vec<Entry>, String> {
    let read = fs::read_dir(path).map_err(|err| format!("无法打开 {}：{err}", path.display()))?;
    let mut entries = Vec::new();
    for item in read {
        let item = match item {
            Ok(item) => item,
            Err(_) => continue,
        };
        let file_name = item.file_name();
        let path = item.path();
        if !show_hidden && entry_is_hidden(&path, &file_name) {
            continue;
        }
        let name = file_name.to_string_lossy().into_owned();
        let link_meta = match fs::symlink_metadata(&path) {
            Ok(meta) => meta,
            Err(_) => continue,
        };
        let is_symlink = link_meta.file_type().is_symlink();
        let followed = if is_symlink {
            fs::metadata(&path).ok()
        } else {
            None
        };
        let is_dir = if is_symlink {
            followed.as_ref().is_some_and(|meta| meta.is_dir())
        } else {
            link_meta.is_dir()
        };
        let size = if is_dir {
            None
        } else if is_symlink {
            followed.as_ref().map(|meta| meta.len())
        } else {
            Some(link_meta.len())
        };
        let modified = followed
            .as_ref()
            .and_then(|meta| meta.modified().ok())
            .or_else(|| link_meta.modified().ok());
        let size_kind = if is_symlink && is_dir {
            SizeKind::Link
        } else if is_dir {
            SizeKind::Pending
        } else if size.is_some() {
            SizeKind::Known
        } else {
            SizeKind::Missing
        };
        entries.push(Entry {
            name,
            path,
            is_dir,
            is_symlink,
            size,
            size_kind,
            modified,
            created: link_meta.created().ok(),
            accessed: followed
                .as_ref()
                .and_then(|meta| meta.accessed().ok())
                .or_else(|| link_meta.accessed().ok()),
            mode: {
                #[cfg(unix)]
                { Some(link_meta.mode()) }
                #[cfg(not(unix))]
                { None }
            },
            uid: {
                #[cfg(unix)]
                { Some(link_meta.uid()) }
                #[cfg(not(unix))]
                { None }
            },
            items: None,
        });
    }
    Ok(entries)
}

/// 「文件数」列打开时，给每个文件夹数一下里面有几项（封顶 `ITEMS_CAP`，不往下递归）。
pub fn count_items(entries: &mut [Entry], show_hidden: bool) {
    for entry in entries.iter_mut().filter(|entry| entry.is_dir) {
        entry.items = fs::read_dir(&entry.path).ok().map(|read| {
            let mut count = 0u32;
            for item in read.flatten() {
                let n = item.file_name();
                let p = item.path();
                if !show_hidden && entry_is_hidden(&p, &n) {
                    continue;
                }
                count += 1;
                if count >= crate::model::ITEMS_CAP {
                    break;
                }
            }
            count
        });
    }
}

/// Sum regular files under `root`. Symlinks are not followed, so a link cycle cannot recurse.
/// Returns `(bytes, partial)` when the walk hits the node or time cap, or is cancelled.
#[cfg(test)]
pub fn dir_size(root: &Path, cancel: &AtomicU64, expect: u64) -> (u64, bool) {
    dir_size_excluding(root, cancel, expect, &[])
}

/// 同 `dir_size`，但不进 `exclude` 规则（见 `prefs::size_excluded`）命中的子目录。
pub fn dir_size_excluding(root: &Path, cancel: &AtomicU64, expect: u64, exclude: &[String]) -> (u64, bool) {
    if !crate::jobs::is_current(cancel.load(Ordering::Relaxed), expect) {
        return (0, true);
    }
    let started = Instant::now();
    let mut stack = vec![root.to_path_buf()];
    let mut total = 0u64;
    let mut seen = 0usize;
    while let Some(dir) = stack.pop() {
        if !crate::jobs::is_current(cancel.load(Ordering::Relaxed), expect) {
            return (total, true);
        }
        let read = match fs::read_dir(&dir) {
            Ok(read) => read,
            Err(_) => continue,
        };
        for item in read.flatten() {
            seen += 1;
            if seen > MAX_NODES || started.elapsed() > MAX_TIME {
                return (total, true);
            }
            if seen % 128 == 0 && !crate::jobs::is_current(cancel.load(Ordering::Relaxed), expect) {
                return (total, true);
            }
            let path = item.path();
            let meta = match fs::symlink_metadata(&path) {
                Ok(meta) => meta,
                Err(_) => continue,
            };
            if meta.file_type().is_symlink() {
                continue;
            }
            if meta.is_dir() {
                if !crate::prefs::size_excluded(&path, exclude) {
                    stack.push(path);
                }
            } else {
                total = total.saturating_add(meta.len());
            }
        }
    }
    (total, false)
}

pub fn path_exists(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

fn resolved(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}

/// 目录存在且当前用户可在其中创建文件（需要写和进入权限）。
pub fn dir_is_writable(path: &Path) -> bool {
    if !path.is_dir() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        let bytes = path.as_os_str().as_bytes();
        if bytes.contains(&0) {
            return false;
        }
        let mut buf = Vec::with_capacity(bytes.len() + 1);
        buf.extend_from_slice(bytes);
        buf.push(0);
        return unsafe { libc::access(buf.as_ptr().cast(), libc::W_OK | libc::X_OK) == 0 };
    }
    #[cfg(not(unix))]
    {
        // 试着在目录里创建并删除临时文件
        let probe = path.join(format!(".folio-write-probe-{}", std::process::id()));
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&probe) {
            Ok(_) => {
                let _ = std::fs::remove_file(&probe);
                true
            }
            Err(_) => false,
        }
    }
}

/// 把当前栏选中的项复制或移动到另一栏当前目录之前的检查。
/// 源与目标是同一目录，或目标落在要复制/移动的文件夹里面时返回明确错误。
pub fn validate_other_transfer(srcs: &[PathBuf], dest_dir: &Path) -> Result<(), String> {
    let srcs = crate::model::roots_only(srcs);
    if srcs.is_empty() {
        return Err("没有选中文件".to_string());
    }
    if !dest_dir.is_dir() {
        return Err("另一侧不是文件夹".to_string());
    }
    let dest = resolved(dest_dir);
    let same_dir = srcs.iter().all(|src| {
        src.parent()
            .map(|parent| resolved(parent) == dest)
            .unwrap_or(false)
    });
    if same_dir {
        return Err("另一侧和当前是同一目录，无法复制或移动".to_string());
    }
    for src in &srcs {
        let src = resolved(src);
        if dest == src || dest.starts_with(&src) {
            return Err(format!("不能把 {} 复制或移动到它自己里面", src.display()));
        }
    }
    Ok(())
}

pub fn unique_dest(dir: &Path, src_name: &std::ffi::OsStr, is_dir: bool) -> PathBuf {
    let candidate = dir.join(src_name);
    if !path_exists(&candidate) {
        return candidate;
    }
    let name = src_name.to_string_lossy();
    let (stem, ext) = if is_dir {
        (name.as_ref(), None)
    } else if let Some((stem, ext)) = name.rsplit_once('.') {
        if stem.is_empty() {
            (name.as_ref(), None)
        } else {
            (stem, Some(ext))
        }
    } else {
        (name.as_ref(), None)
    };
    for index in 2..10_000 {
        let next = match ext {
            Some(ext) => format!("{stem} ({index}).{ext}"),
            None => format!("{stem} ({index})"),
        };
        let path = dir.join(next);
        if !path_exists(&path) {
            return path;
        }
    }
    dir.join(format!("{name}.copy"))
}

fn is_exdev(err: &io::Error) -> bool {
    err.kind() == io::ErrorKind::CrossesDevices || err.raw_os_error() == Some(18)
}

fn name_is_dir(path: &Path) -> bool {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_symlink() => {
            fs::metadata(path).is_ok_and(|meta| meta.is_dir())
        }
        Ok(meta) => meta.is_dir(),
        Err(_) => false,
    }
}

fn contained(src: &Path, dest_dir: &Path) -> bool {
    dest_dir == src || dest_dir.starts_with(src)
}

fn copy_rec(src: &Path, dst: &Path) -> Result<(), String> {
    let meta = fs::symlink_metadata(src)
        .map_err(|err| format!("无法读取 {}：{err}", src.display()))?;
    if meta.file_type().is_symlink() {
        let target = fs::read_link(src).map_err(|err| format!("无法读取链接：{err}"))?;
        {
            #[cfg(unix)]
            { std::os::unix::fs::symlink(&target, dst) }
            #[cfg(windows)]
            {
                if target.exists() && target.is_dir() {
                    std::os::windows::fs::symlink_dir(&target, dst)
                } else {
                    std::os::windows::fs::symlink_file(&target, dst)
                }
            }
            #[cfg(not(any(unix, windows)))]
            { Err(io::Error::new(io::ErrorKind::Unsupported, "symlink unsupported")) }
        }
            .map_err(|err| format!("无法创建链接 {}：{err}", dst.display()))?;
        return Ok(());
    }
    if meta.is_dir() {
        fs::create_dir(dst).map_err(|err| format!("无法创建 {}：{err}", dst.display()))?;
        for item in fs::read_dir(src).map_err(|err| format!("无法读取 {}：{err}", src.display()))? {
            let item = item.map_err(|err| err.to_string())?;
            copy_rec(&item.path(), &dst.join(item.file_name()))?;
        }
    } else {
        fs::copy(src, dst).map_err(|err| format!("无法复制 {}：{err}", src.display()))?;
    }
    Ok(())
}

pub fn remove_all(path: &Path) -> Result<(), String> {
    let meta = fs::symlink_metadata(path)
        .map_err(|err| format!("无法删除 {}：{err}", path.display()))?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        fs::remove_file(path).map_err(|err| format!("无法删除 {}：{err}", path.display()))
    } else {
        fs::remove_dir_all(path).map_err(|err| format!("无法删除 {}：{err}", path.display()))
    }
}

fn copy_one(
    src: &Path,
    dest_dir: &Path,
    cancel: &AtomicBool,
    conflict: Option<&ConflictBroker>,
) -> Result<(), String> {
    if cancel.load(Ordering::Relaxed) {
        return Err("已取消".to_string());
    }
    if contained(src, dest_dir) {
        return Err(format!("不能把 {} 复制到它自己里面", src.display()));
    }
    let name = src
        .file_name()
        .ok_or_else(|| format!("无法复制 {}", src.display()))?;
    let Some(dest) = resolve_dest(src, dest_dir, name, conflict, cancel)? else {
        return Ok(());
    };
    copy_rec(src, &dest)
}

fn move_one(
    src: &Path,
    dest_dir: &Path,
    cancel: &AtomicBool,
    conflict: Option<&ConflictBroker>,
) -> Result<(), String> {
    if cancel.load(Ordering::Relaxed) {
        return Err("已取消".to_string());
    }
    if src.parent() == Some(dest_dir) {
        return Ok(());
    }
    if contained(src, dest_dir) {
        return Err(format!("不能把 {} 移动到它自己里面", src.display()));
    }
    let name = src
        .file_name()
        .ok_or_else(|| format!("无法移动 {}", src.display()))?;
    let Some(dest) = resolve_dest(src, dest_dir, name, conflict, cancel)? else {
        return Ok(());
    };
    match fs::rename(src, &dest) {
        Ok(()) => Ok(()),
        Err(err) if is_exdev(&err) => cross_device_move(src, &dest, cancel),
        Err(err) => Err(format!("无法移动 {}：{err}", src.display())),
    }
}

/// 决定最终目标路径。返回 `Ok(None)` 表示跳过这一项。
fn resolve_dest(
    src: &Path,
    dest_dir: &Path,
    name: &std::ffi::OsStr,
    conflict: Option<&ConflictBroker>,
    cancel: &AtomicBool,
) -> Result<Option<PathBuf>, String> {
    let candidate = dest_dir.join(name);
    if !candidate.exists() {
        return Ok(Some(candidate));
    }
    let choice = match conflict {
        Some(broker) => {
            if cancel.load(Ordering::Relaxed) {
                return Err("已取消".to_string());
            }
            match broker.ask(src, &candidate) {
                Some(c) => c,
                None => return Err("已取消".to_string()),
            }
        }
        // 没有冲突面板时保持旧行为：自动改名
        None => ConflictChoice::Rename,
    };
    match choice {
        ConflictChoice::Skip => Ok(None),
        ConflictChoice::Rename => Ok(Some(unique_dest(dest_dir, name, name_is_dir(src)))),
        ConflictChoice::Overwrite => {
            remove_all(&candidate)?;
            Ok(Some(candidate))
        }
    }
}

/// 跨设备移动：复制成功之后才删除源。失败或取消时源文件仍在，并且返回错误。
pub fn cross_device_move(src: &Path, dest: &Path, cancel: &AtomicBool) -> Result<(), String> {
    cross_device_move_with(src, dest, cancel, || {})
}

pub fn cross_device_move_with(
    src: &Path,
    dest: &Path,
    cancel: &AtomicBool,
    after_copy: impl FnOnce(),
) -> Result<(), String> {
    if cancel.load(Ordering::Relaxed) {
        return Err("已取消".to_string());
    }
    copy_rec(src, dest)?;
    after_copy();
    if cancel.load(Ordering::Relaxed) {
        let _ = remove_all(dest);
        return Err("已取消".to_string());
    }
    remove_all(src)?;
    Ok(())
}

#[cfg(test)]
pub fn copy_into(srcs: &[PathBuf], dest_dir: &Path) -> Result<String, String> {
    transfer(srcs, dest_dir, false, &AtomicBool::new(false), None, None)
}

#[allow(dead_code)]
pub fn copy_into_cancellable(
    srcs: &[PathBuf],
    dest_dir: &Path,
    cancel: &AtomicBool,
) -> Result<String, String> {
    transfer(srcs, dest_dir, false, cancel, None, None)
}

pub fn copy_into_tracked(
    srcs: &[PathBuf],
    dest_dir: &Path,
    cancel: &AtomicBool,
    progress: &OpProgress,
    conflict: &ConflictBroker,
) -> Result<String, String> {
    transfer(
        srcs,
        dest_dir,
        false,
        cancel,
        Some(progress),
        Some(conflict),
    )
}

/// Copy each item into its own parent under a new name. Returns the new paths.
pub fn duplicate(srcs: &[PathBuf]) -> Result<(String, Vec<PathBuf>), String> {
    let srcs = roots_only(srcs);
    if srcs.is_empty() {
        return Err("没有选中文件".to_string());
    }
    let mut made = Vec::new();
    for (index, src) in srcs.iter().enumerate() {
        let parent = src
            .parent()
            .ok_or_else(|| format!("无法复制 {}", src.display()))?;
        let name = src
            .file_name()
            .ok_or_else(|| format!("无法复制 {}", src.display()))?;
        let dest = unique_dest(parent, name, name_is_dir(src));
        if let Err(err) = copy_rec(src, &dest) {
            if index == 0 {
                return Err(err);
            }
            return Err(format!("{err}（已制作 {index} 个副本）"));
        }
        made.push(dest);
    }
    let count = made.len();
    Ok((format!("已制作 {count} 个副本"), made))
}

#[cfg(test)]
pub fn move_into(srcs: &[PathBuf], dest_dir: &Path) -> Result<String, String> {
    transfer(srcs, dest_dir, true, &AtomicBool::new(false), None, None)
}

#[allow(dead_code)]
pub fn move_into_cancellable(
    srcs: &[PathBuf],
    dest_dir: &Path,
    cancel: &AtomicBool,
) -> Result<String, String> {
    transfer(srcs, dest_dir, true, cancel, None, None)
}

pub fn move_into_tracked(
    srcs: &[PathBuf],
    dest_dir: &Path,
    cancel: &AtomicBool,
    progress: &OpProgress,
    conflict: &ConflictBroker,
) -> Result<String, String> {
    transfer(
        srcs,
        dest_dir,
        true,
        cancel,
        Some(progress),
        Some(conflict),
    )
}

fn transfer(
    srcs: &[PathBuf],
    dest_dir: &Path,
    do_move: bool,
    cancel: &AtomicBool,
    progress: Option<&OpProgress>,
    conflict: Option<&ConflictBroker>,
) -> Result<String, String> {
    let srcs = roots_only(srcs);
    if srcs.is_empty() {
        return Err("没有选中文件".to_string());
    }
    if !dest_dir.is_dir() {
        return Err("目标不是文件夹".to_string());
    }
    let verb = if do_move { "移动" } else { "复制" };
    if let Some(progress) = progress {
        progress.reset(srcs.len() as u64);
    }
    let mut done = 0usize;
    for src in srcs.iter() {
        if cancel.load(Ordering::Relaxed) {
            return Err("已取消".to_string());
        }
        if let Some(progress) = progress {
            let name = src
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| src.display().to_string());
            progress.set_current(name);
        }
        let result = if do_move {
            move_one(src, dest_dir, cancel, conflict)
        } else {
            copy_one(src, dest_dir, cancel, conflict)
        };
        if let Err(err) = result {
            if done == 0 {
                return Err(err);
            }
            return Err(format!("{err}（已{verb} {done} 项）"));
        }
        if let Some(progress) = progress {
            progress.bump();
        }
        done += 1;
    }
    if cancel.load(Ordering::Relaxed) {
        return Err("已取消".to_string());
    }
    Ok(format!("已{verb} {done} 项"))
}

pub fn trash_paths(srcs: &[PathBuf]) -> Result<String, String> {
    let srcs = roots_only(srcs);
    if srcs.is_empty() {
        return Err("没有选中文件".to_string());
    }
    for (index, src) in srcs.iter().enumerate() {
        if let Err(err) = trash::delete(src) {
            let message = format!("无法移到回收站：{err}");
            if index == 0 {
                return Err(message);
            }
            return Err(format!("{message}（已处理 {index} 项）"));
        }
    }
    Ok(format!("已移到回收站 {} 项", srcs.len()))
}

pub fn delete_forever(srcs: &[PathBuf]) -> Result<String, String> {
    let srcs = roots_only(srcs);
    if srcs.is_empty() {
        return Err("没有选中文件".to_string());
    }
    for (index, src) in srcs.iter().enumerate() {
        if let Err(err) = remove_all(src) {
            if index == 0 {
                return Err(err);
            }
            return Err(format!("{err}（已删除 {index} 项）"));
        }
    }
    Ok(format!("已永久删除 {} 项", srcs.len()))
}

pub fn rename_path(src: &Path, new_name: &str) -> Result<PathBuf, String> {
    valid_file_name(new_name)?;
    let parent = src.parent().ok_or("不能重命名这个路径")?;
    let dest = parent.join(new_name);
    if dest == src {
        return Ok(dest);
    }
    if path_exists(&dest) {
        return Err("已经有同名文件".to_string());
    }
    fs::rename(src, &dest).map_err(|err| format!("无法重命名：{err}"))?;
    Ok(dest)
}

pub fn create_folder(dir: &Path) -> Result<PathBuf, String> {
    let dest = unique_dest(dir, std::ffi::OsStr::new("新建文件夹"), true);
    fs::create_dir(&dest).map_err(|err| format!("无法新建文件夹：{err}"))?;
    Ok(dest)
}

/// 新建空文件「新建文件.txt」，重名时自动加 (2)、(3)…，返回实际路径。
pub fn create_file(dir: &Path) -> Result<PathBuf, String> {
    let dest = unique_dest(dir, std::ffi::OsStr::new("新建文件.txt"), false);
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&dest)
        .map_err(|err| format!("无法新建文件：{err}"))?;
    Ok(dest)
}

/// 「所有者」列：uid 换成用户名（读一次 /etc/passwd 记下来），查不到就显示数字。
pub fn owner_name(uid: u32) -> String {
    use std::collections::HashMap;
    use std::sync::OnceLock;
    static NAMES: OnceLock<HashMap<u32, String>> = OnceLock::new();
    let names = NAMES.get_or_init(|| {
        fs::read_to_string("/etc/passwd")
            .map(|text| parse_passwd(&text))
            .unwrap_or_default()
    });
    names.get(&uid).cloned().unwrap_or_else(|| uid.to_string())
}

fn parse_passwd(text: &str) -> std::collections::HashMap<u32, String> {
    text.lines()
        .filter_map(|line| {
            let mut parts = line.split(':');
            let name = parts.next()?;
            let uid = parts.nth(1)?.parse().ok()?;
            Some((uid, name.to_string()))
        })
        .collect()
}

pub fn parent_dirs(paths: &[PathBuf]) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    for path in paths {
        if let Some(parent) = path.parent() {
            if !dirs.iter().any(|dir| dir == parent) {
                dirs.push(parent.to_path_buf());
            }
        }
    }
    dirs
}

#[cfg(test)]
fn write_bytes(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = File::create(path)?;
    file.write_all(bytes)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicU64;
    use std::time::SystemTime;

    fn scratch(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("folio-{name}-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&path).unwrap();
        path
    }

    #[cfg(unix)]
    #[test]
    fn list_reads_extra_fields_and_counts_items_on_request() {
        let dir = scratch("fields");
        fs::create_dir(dir.join("sub")).unwrap();
        write_bytes(&dir.join("sub/a"), b"1").unwrap();
        write_bytes(&dir.join("sub/.h"), b"1").unwrap();
        write_bytes(&dir.join("f.txt"), b"1").unwrap();
        let mut entries = list_dir(&dir, false).unwrap();
        let file = entries.iter().find(|entry| entry.name == "f.txt").unwrap();
        assert!(file.mode.is_some_and(|mode| mode & 0o170000 == 0o100000));
        assert!(file.uid.is_some() && file.accessed.is_some());
        assert!(entries.iter().all(|entry| entry.items.is_none()));
        count_items(&mut entries, false);
        let sub = entries.iter().find(|entry| entry.name == "sub").unwrap();
        assert_eq!(sub.items, Some(1));
        count_items(&mut entries, true);
        let sub = entries.iter().find(|entry| entry.name == "sub").unwrap();
        assert_eq!(sub.items, Some(2));
        let _ = fs::remove_dir_all(dir);
        let names = parse_passwd("root:x:0:0:root:/root:/bin/bash\ndemo:x:1000:1000::/home/demo:/bin/sh\nbad");
        assert_eq!(names.get(&1000).map(String::as_str), Some("demo"));
        assert_eq!(names.get(&0).map(String::as_str), Some("root"));
    }

    #[test]
    fn new_file_gets_a_suffix_when_the_name_is_taken() {
        let dir = scratch("newfile");
        let first = create_file(&dir).unwrap();
        assert_eq!(first, dir.join("新建文件.txt"));
        let second = create_file(&dir).unwrap();
        assert_eq!(second, dir.join("新建文件 (2).txt"));
        assert!(second.is_file());
        assert_eq!(fs::metadata(&second).unwrap().len(), 0);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn list_hides_dotfiles_until_asked() {
        let dir = scratch("list");
        write_bytes(&dir.join("visible.txt"), b"hi").unwrap();
        write_bytes(&dir.join(".secret"), b"no").unwrap();
        fs::create_dir(dir.join("sub")).unwrap();
        let shown = list_dir(&dir, false).unwrap();
        assert!(shown.iter().any(|entry| entry.name == "visible.txt"));
        assert!(shown.iter().all(|entry| entry.name != ".secret"));
        let all = list_dir(&dir, true).unwrap();
        assert!(all.iter().any(|entry| entry.name == ".secret"));
        let _ = fs::remove_dir_all(dir);
    }

    #[cfg(unix)]
    #[test]
    fn dir_size_skips_symlink_cycles() {
        let dir = scratch("size");
        write_bytes(&dir.join("a.txt"), &[1, 2, 3, 4]).unwrap();
        let nested = dir.join("nested");
        fs::create_dir(&nested).unwrap();
        write_bytes(&nested.join("b.txt"), &[9, 9]).unwrap();
        std::os::unix::fs::symlink(&dir, dir.join("loop")).unwrap();
        let cancel = AtomicU64::new(1);
        let (size, partial) = dir_size(&dir, &cancel, 1);
        assert_eq!(size, 6);
        assert!(!partial);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn copy_and_move_avoid_clobbering() {
        let dir = scratch("copy");
        let src = dir.join("note.txt");
        write_bytes(&src, b"one").unwrap();
        let dest = dir.join("dest");
        fs::create_dir(&dest).unwrap();
        write_bytes(&dest.join("note.txt"), b"old").unwrap();
        copy_into(&[src.clone()], &dest).unwrap();
        assert_eq!(fs::read(dest.join("note (2).txt")).unwrap(), b"one");
        move_into(&[src.clone()], &dest).unwrap();
        assert!(!src.exists());
        assert!(dest.join("note (3).txt").exists() || dest.join("note (2).txt").exists());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn refuses_to_copy_a_directory_into_itself() {
        let dir = scratch("into");
        let inner = dir.join("inner");
        fs::create_dir(&inner).unwrap();
        let err = copy_into(&[dir.clone()], &inner).unwrap_err();
        assert!(err.contains("自己"));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn duplicate_keeps_the_original_and_names_the_copy() {
        let dir = scratch("dup");
        let src = dir.join("note.txt");
        write_bytes(&src, b"one").unwrap();
        let (message, made) = duplicate(&[src.clone()]).unwrap();
        assert!(message.contains('1'));
        assert_eq!(fs::read(&src).unwrap(), b"one");
        assert_eq!(made.len(), 1);
        assert_eq!(fs::read(&made[0]).unwrap(), b"one");
        assert_ne!(made[0], src);
        let _ = fs::remove_dir_all(dir);
    }

    #[cfg(unix)]
    #[test]
    fn non_utf8_names_survive_listing_and_copy() {
        #[cfg(unix)]
    use std::os::unix::ffi::OsStrExt;
        let dir = scratch("utf8");
        let name = std::ffi::OsStr::from_bytes(b"caf\xff.txt");
        let src = dir.join(name);
        write_bytes(&src, b"raw").unwrap();
        let hidden = dir.join(std::ffi::OsStr::from_bytes(b".hid\xff"));
        write_bytes(&hidden, b"no").unwrap();
        let shown = list_dir(&dir, false).unwrap();
        assert!(shown.iter().any(|entry| {
            entry.path.file_name().unwrap().as_bytes() == b"caf\xff.txt"
        }));
        assert!(shown.iter().all(|entry| {
            entry.path.file_name().unwrap().as_bytes() != b".hid\xff"
        }));
        let dest = dir.join("out");
        fs::create_dir(&dest).unwrap();
        copy_into(&[src.clone()], &dest).unwrap();
        let copied = dest.join(name);
        assert_eq!(copied.file_name().unwrap().as_bytes(), b"caf\xff.txt");
        assert_eq!(fs::read(&copied).unwrap(), b"raw");
        assert_eq!(fs::read(&src).unwrap(), b"raw");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn trash_moves_the_file_out_and_records_it() {
        // 回收站在家目录。若系统临时目录和它不在同一设备，rename 会 EXDEV。
        let dir = {
            let nanos = SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let base = dirs::home_dir().unwrap_or_else(std::env::temp_dir);
            let path = base.join(format!("folio-trash-{}-{nanos}", std::process::id()));
            fs::create_dir_all(&path).unwrap();
            path
        };
        let file = dir.join(format!("folio-trash-{}-{}.txt", std::process::id(), dir.file_name().unwrap().to_string_lossy()));
        write_bytes(&file, b"bye").unwrap();
        trash_paths(&[file.clone()]).unwrap();
        assert!(!file.exists());
        let recorded = trash::os_limited::list().unwrap().into_iter()
            .find(|item| item.original_path() == file)
            .expect("Freedesktop trashinfo");
        assert!(Path::new(&recorded.id).is_file());
        trash::os_limited::restore_all([recorded]).unwrap();
        assert_eq!(fs::read(&file).unwrap(), b"bye");
        let _ = fs::remove_dir_all(dir);
    }

    #[cfg(unix)]
    #[test]
    fn failed_or_cancelled_cross_device_move_keeps_the_source() {
        let dir = scratch("exdev");
        let src = dir.join("src.txt");
        write_bytes(&src, b"keep").unwrap();
        let dest_dir = dir.join("ro");
        fs::create_dir(&dest_dir).unwrap();
        let mut perms = fs::metadata(&dest_dir).unwrap().permissions();
        perms.set_readonly(true);
        fs::set_permissions(&dest_dir, perms).unwrap();
        let blocked = dest_dir.join("src.txt");
        let cancel = AtomicBool::new(false);
        let err = cross_device_move(&src, &blocked, &cancel).unwrap_err();
        assert!(!err.is_empty());
        assert_eq!(fs::read(&src).unwrap(), b"keep");
        assert!(!blocked.exists());
        let mut perms = fs::metadata(&dest_dir).unwrap().permissions();
        perms.set_readonly(false);
        fs::set_permissions(&dest_dir, perms).unwrap();

        let dest = dir.join("out.txt");
        let cancel = AtomicBool::new(false);
        let err = cross_device_move_with(&src, &dest, &cancel, || {
            cancel.store(true, Ordering::Relaxed);
        })
        .unwrap_err();
        assert!(err.contains("取消"));
        assert_eq!(fs::read(&src).unwrap(), b"keep");
        assert!(!dest.exists());

        let cancel = AtomicBool::new(true);
        assert!(cross_device_move(&src, &dest, &cancel).is_err());
        assert_eq!(fs::read(&src).unwrap(), b"keep");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn conflict_overwrite_and_skip() {
        use crate::transfer::{ConflictBroker, ConflictChoice, OpProgress};
        use std::sync::Arc;
        use std::thread;

        let dir = scratch("conflict");
        let src_dir = dir.join("src");
        let dest_dir = dir.join("dest");
        fs::create_dir_all(&src_dir).unwrap();
        fs::create_dir_all(&dest_dir).unwrap();
        write_bytes(&src_dir.join("a.txt"), b"new").unwrap();
        write_bytes(&dest_dir.join("a.txt"), b"old").unwrap();

        let broker = Arc::new(ConflictBroker::default());
        let progress = Arc::new(OpProgress::default());
        let cancel = Arc::new(AtomicBool::new(false));
        let worker = {
            let broker = Arc::clone(&broker);
            let progress = Arc::clone(&progress);
            let cancel = Arc::clone(&cancel);
            let src = src_dir.join("a.txt");
            let dest_dir = dest_dir.clone();
            thread::spawn(move || {
                copy_into_tracked(&[src], &dest_dir, &cancel, &progress, &broker)
            })
        };
        for _ in 0..50 {
            if broker.pending().is_some() {
                break;
            }
            thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(broker.pending().is_some());
        broker.reply(ConflictChoice::Overwrite, false);
        worker.join().unwrap().unwrap();
        assert_eq!(fs::read(dest_dir.join("a.txt")).unwrap(), b"new");

        write_bytes(&src_dir.join("b.txt"), b"srcb").unwrap();
        write_bytes(&dest_dir.join("b.txt"), b"destb").unwrap();
        let broker = Arc::new(ConflictBroker::default());
        let progress = Arc::new(OpProgress::default());
        let cancel = Arc::new(AtomicBool::new(false));
        let worker = {
            let broker = Arc::clone(&broker);
            let progress = Arc::clone(&progress);
            let cancel = Arc::clone(&cancel);
            let src = src_dir.join("b.txt");
            let dest_dir = dest_dir.clone();
            thread::spawn(move || {
                copy_into_tracked(&[src], &dest_dir, &cancel, &progress, &broker)
            })
        };
        for _ in 0..50 {
            if broker.pending().is_some() {
                break;
            }
            thread::sleep(std::time::Duration::from_millis(10));
        }
        broker.reply(ConflictChoice::Skip, false);
        worker.join().unwrap().unwrap();
        assert_eq!(fs::read(dest_dir.join("b.txt")).unwrap(), b"destb");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn other_pane_transfer_copies_moves_and_renames() {
        let dir = scratch("other-ok");
        let left = dir.join("left");
        let right = dir.join("right");
        fs::create_dir(&left).unwrap();
        fs::create_dir(&right).unwrap();
        let src = left.join("note.txt");
        write_bytes(&src, b"one").unwrap();
        write_bytes(&right.join("note.txt"), b"old").unwrap();
        validate_other_transfer(&[src.clone()], &right).unwrap();
        copy_into(&[src.clone()], &right).unwrap();
        assert_eq!(fs::read(&src).unwrap(), b"one");
        assert_eq!(fs::read(right.join("note (2).txt")).unwrap(), b"one");
        let extra = left.join("extra.txt");
        write_bytes(&extra, b"two").unwrap();
        validate_other_transfer(&[extra.clone()], &right).unwrap();
        move_into(&[extra.clone()], &right).unwrap();
        assert!(!extra.exists());
        assert_eq!(fs::read(right.join("extra.txt")).unwrap(), b"two");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn other_pane_transfer_rejects_same_directory() {
        let dir = scratch("other-same");
        let file = dir.join("note.txt");
        write_bytes(&file, b"one").unwrap();
        let err = validate_other_transfer(&[file.clone()], &dir).unwrap_err();
        assert!(err.contains("同一目录"), "{err}");
        assert_eq!(fs::read(&file).unwrap(), b"one");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn other_pane_transfer_rejects_destination_inside_source() {
        let dir = scratch("other-inside");
        let folder = dir.join("folder");
        let inner = folder.join("inner");
        fs::create_dir_all(&inner).unwrap();
        write_bytes(&folder.join("a.txt"), b"keep").unwrap();
        let err = validate_other_transfer(&[folder.clone()], &inner).unwrap_err();
        assert!(err.contains("自己"), "{err}");
        assert!(folder.join("a.txt").is_file());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn dir_is_writable_matches_access() {
        let dir = scratch("writable");
        assert!(dir_is_writable(&dir));
        assert!(!dir_is_writable(&dir.join("missing")));
        let file = dir.join("f.txt");
        write_bytes(&file, b"x").unwrap();
        assert!(!dir_is_writable(&file));
        let _ = fs::remove_dir_all(dir);
    }
}
