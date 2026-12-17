//! 多开窗口时会话里的共享列表（收藏、最近位置）按三方合并，而不是后写的覆盖先写的。
//! base 是本进程上次读到或写下的磁盘内容，ours 是本进程现在的，disk 是保存前重新读到的。

use std::fs::{File, OpenOptions};
#[cfg(unix)]
use std::os::unix::io::AsRawFd;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::config::Session;
use crate::fav::GroupRename;
use crate::model::Favorite;

/// 三方合并一个按 key 去重的列表：
/// - 以本进程的顺序和内容为准；
/// - 别的窗口新加的（在 disk 里、不在 base 里、本进程也没有）追加到后面；
/// - 别的窗口删掉的（在 base 里、不在 disk 里）从本进程里也去掉；
/// - 本进程删掉的（在 base 里、本进程没有）不会被 disk 带回来。
pub fn merge3<T: Clone, K: PartialEq>(base: &[T], ours: &[T], disk: &[T], key: impl Fn(&T) -> K) -> Vec<T> {
    let in_list = |list: &[T], k: &K| list.iter().any(|item| key(item) == *k);
    let mut out: Vec<T> = Vec::new();
    for item in ours {
        let k = key(item);
        if in_list(base, &k) && !in_list(disk, &k) {
            continue;
        }
        if !in_list(&out, &k) {
            out.push(item.clone());
        }
    }
    for item in disk {
        let k = key(item);
        if !in_list(base, &k) && !in_list(&out, &k) {
            out.push(item.clone());
        }
    }
    out
}

/// 参与合并的那几个列表。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shared {
    pub favorites: Vec<Favorite>,
    pub recent: Vec<PathBuf>,
    pub group_renames: Vec<GroupRename>,
}

impl Shared {
    pub fn of(session: &Session) -> Self {
        Self {
            favorites: session.favorites.clone(),
            recent: session.recent.clone(),
            group_renames: session.group_renames.clone(),
        }
    }
}

pub fn merge_session(base: &Shared, mut ours: Session, disk: &Session) -> Session {
    ours.favorites = merge3(&base.favorites, &ours.favorites, &disk.favorites, |f| f.path.clone());
    // 分组改名：收藏条目按本进程为准，所以别的窗口的改名会被本进程的旧分组名盖掉。
    // 这里把两边自上次以来的新改名按时间顺序重新套一遍：
    // 别的窗口改的名套到本进程的条目上，本进程改的名也套到别的窗口新加进旧分组的条目上。
    let mut renames = merge3(&base.group_renames, &ours.group_renames, &disk.group_renames, |r| r.id);
    renames.sort_by_key(|rename| rename.id);
    for rename in renames.iter().filter(|rename| !base.group_renames.iter().any(|seen| seen.id == rename.id)) {
        crate::fav::rename_group(&mut ours.favorites, &rename.from, &rename.to);
    }
    let excess = renames.len().saturating_sub(crate::fav::RENAME_LOG);
    renames.drain(..excess);
    ours.group_renames = renames;
    ours.recent = merge3(&base.recent, &ours.recent, &disk.recent, |p| p.clone());
    ours.recent.truncate(ours.recent_limit.max(1));
    ours
}

/// 会话文件旁边的锁。拿不到（另一个窗口正在写）就最多等一会儿，再拿不到也照样保存。
struct Lock(File);

impl Lock {
    fn take(path: &Path, wait: Duration) -> Option<Self> {
        let file = OpenOptions::new().create(true).truncate(false).write(true).open(path).ok()?;
        let started = Instant::now();
        #[cfg(unix)]
        {
            loop {
                if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0 {
                    return Some(Self(file));
                }
                if started.elapsed() >= wait {
                    return None;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
        }
        #[cfg(not(unix))]
        {
            let _ = (wait, started);
            Some(Self(file))
        }
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        #[cfg(unix)]
        unsafe {
            libc::flock(self.0.as_raw_fd(), libc::LOCK_UN);
        }
    }
}

/// 加锁、重读磁盘、合并、原子写回。返回实际写下的会话，调用方用它更新界面和新的 base。
pub fn save_merged(path: &Path, base: &Shared, ours: Session) -> Result<Session, String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|err| format!("无法创建配置目录：{err}"))?;
    }
    let _lock = Lock::take(&path.with_extension("lock"), Duration::from_millis(500));
    let merged = match std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str::<Session>(&text).ok())
    {
        Some(disk) => merge_session(base, ours, &disk),
        None => ours,
    };
    crate::config::save_to(path, &merged)?;
    Ok(merged)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fav(path: &str) -> Favorite {
        Favorite { alias: path.trim_start_matches('/').to_string(), path: PathBuf::from(path), group: String::new(), ord: 0 }
    }

    #[test]
    fn three_way_merge_keeps_both_sides_changes() {
        let base = vec!["a", "b", "c"];
        // 本进程删了 b、加了 x；另一个窗口删了 c、加了 y。
        let ours = vec!["x", "a", "c"];
        let disk = vec!["a", "b", "y"];
        assert_eq!(merge3(&base, &ours, &disk, |s| *s), vec!["x", "a", "y"]);
        // 磁盘没变时就是本进程的内容。
        assert_eq!(merge3(&base, &ours, &base, |s| *s), ours);
    }

    #[test]
    fn two_windows_saving_in_turn_lose_nothing() {
        let dir = std::env::temp_dir().join(format!("folio-merge-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("session.json");
        let start = Session::default();
        crate::config::save_to(&path, &start).unwrap();
        let base_a = Shared::of(&start);
        let base_b = Shared::of(&start);

        let mut a = start.clone();
        a.favorites.push(fav("/a"));
        a.recent.insert(0, PathBuf::from("/ra"));
        let written_a = save_merged(&path, &base_a, a).unwrap();
        let base_a = Shared::of(&written_a);

        let mut b = start.clone();
        b.favorites.push(fav("/b"));
        b.recent.insert(0, PathBuf::from("/rb"));
        let written_b = save_merged(&path, &base_b, b).unwrap();
        assert_eq!(written_b.favorites, vec![fav("/b"), fav("/a")]);
        assert_eq!(written_b.recent, vec![PathBuf::from("/rb"), PathBuf::from("/ra")]);

        // A 删掉 /a 再保存，不会把 /b 冲掉，/a 也不会被 B 的那份带回来。
        let mut a = written_a.clone();
        a.favorites.clear();
        let written = save_merged(&path, &base_a, a).unwrap();
        assert_eq!(written.favorites, vec![fav("/b")]);
        let (loaded, _) = crate::config::load_from(&path);
        assert_eq!(loaded.favorites, vec![fav("/b")]);
        assert!(path.with_extension("lock").exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    fn grouped_fav(path: &str, group: &str) -> Favorite {
        Favorite { group: group.to_string(), ..fav(path) }
    }

    #[test]
    fn group_rename_merges_across_windows() {
        let dir = std::env::temp_dir().join(format!("folio-merge-rename-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("session.json");
        let mut start = Session::default();
        start.favorites = vec![grouped_fav("/a", "工作"), grouped_fav("/b", "工作")];
        crate::config::save_to(&path, &start).unwrap();
        let base_a = Shared::of(&start);
        let base_b = Shared::of(&start);

        // 窗口 A 把「工作」改名为「项目」并保存。
        let mut a = start.clone();
        crate::fav::rename_group(&mut a.favorites, "工作", "项目");
        a.group_renames.push(GroupRename { id: 1, from: "工作".into(), to: "项目".into() });
        let written_a = save_merged(&path, &base_a, a).unwrap();
        assert!(written_a.favorites.iter().all(|f| f.group == "项目"));

        // 窗口 B 不知道改名，往「工作」里加了 /c 再保存：改名不能被 B 的旧名盖回去，/c 也跟着进「项目」。
        let mut b = start.clone();
        b.favorites.push(grouped_fav("/c", "工作"));
        let written_b = save_merged(&path, &base_b, b).unwrap();
        assert_eq!(written_b.favorites.len(), 3);
        assert!(written_b.favorites.iter().all(|f| f.group == "项目"), "{:?}", written_b.favorites);
        assert_eq!(written_b.group_renames.len(), 1);

        // 之后 B 再新建一个叫「工作」的分组，不会被旧改名再改走。
        let base_b = Shared::of(&written_b);
        let mut b = written_b.clone();
        b.favorites.push(grouped_fav("/d", "工作"));
        let written = save_merged(&path, &base_b, b).unwrap();
        assert!(written.favorites.iter().any(|f| f.path == PathBuf::from("/d") && f.group == "工作"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn rename_log_is_capped() {
        let base = Shared::default();
        let mut ours = Session::default();
        ours.group_renames = (0..40).map(|id| GroupRename { id, from: format!("g{id}"), to: format!("g{}", id + 1) }).collect();
        let merged = merge_session(&base, ours, &Session::default());
        assert_eq!(merged.group_renames.len(), crate::fav::RENAME_LOG);
        assert_eq!(merged.group_renames[0].id, 8);
    }
}
