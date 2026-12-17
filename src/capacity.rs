//! 卷容量的后台探测。statvfs 在挂起的网络挂载上可能一直不返回，所以永远不在界面线程里调用：
//! 每个路径同时只有一个探测线程，超时就显示「无响应」，那个线程卡住也不会再派新的。

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Capacity {
    pub total: u64,
    pub free: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    Pending,
    Ready(Capacity),
    Unavailable,
    Hung,
}

pub const TIMEOUT: Duration = Duration::from_secs(2);
pub const STALE: Duration = Duration::from_secs(10);

type ProbeFn = fn(&Path) -> Option<Capacity>;
type Notify = Arc<dyn Fn() + Send + Sync>;

struct Slot {
    state: State,
    started: Instant,
    done: Option<Instant>,
}

#[derive(Clone)]
pub struct Probe {
    slots: Arc<Mutex<HashMap<PathBuf, Slot>>>,
    probe: ProbeFn,
    notify: Option<Notify>,
    timeout: Duration,
    stale: Duration,
}

impl Probe {
    pub fn new(notify: Option<Notify>) -> Self {
        Self::with(statvfs, notify, TIMEOUT, STALE)
    }

    pub fn with(probe: ProbeFn, notify: Option<Notify>, timeout: Duration, stale: Duration) -> Self {
        Self {
            slots: Arc::new(Mutex::new(HashMap::new())),
            probe,
            notify,
            timeout,
            stale,
        }
    }

    /// 读当前状态，必要时在后台派一次探测。不会阻塞。
    pub fn get(&self, path: &Path) -> State {
        let now = Instant::now();
        let mut slots = match self.slots.lock() {
            Ok(slots) => slots,
            Err(_) => return State::Unavailable,
        };
        let spawn = match slots.get(path) {
            None => true,
            Some(slot) if slot.state == State::Pending => false,
            Some(slot) => slot.done.is_some_and(|done| now.duration_since(done) >= self.stale),
        };
        if spawn {
            let previous = slots.get(path).map(|slot| slot.state.clone());
            slots.insert(
                path.to_path_buf(),
                Slot { state: State::Pending, started: now, done: None },
            );
            let shared = self.slots.clone();
            let probe = self.probe;
            let notify = self.notify.clone();
            let key = path.to_path_buf();
            thread::spawn(move || {
                let result = probe(&key);
                if let Ok(mut slots) = shared.lock() {
                    slots.insert(
                        key,
                        Slot {
                            state: result.map_or(State::Unavailable, State::Ready),
                            started: now,
                            done: Some(Instant::now()),
                        },
                    );
                }
                if let Some(notify) = notify {
                    notify();
                }
            });
            // 刷新期间先给旧值，避免数字闪掉。
            if let Some(State::Ready(old)) = previous {
                return State::Ready(old);
            }
            return State::Pending;
        }
        let slot = &slots[path];
        if slot.state == State::Pending && now.duration_since(slot.started) >= self.timeout {
            State::Hung
        } else {
            slot.state.clone()
        }
    }
}

/// 这个路径所在文件系统的总量和当前用户可用量。
#[cfg(unix)]
fn statvfs(path: &Path) -> Option<Capacity> {
    use std::os::unix::ffi::OsStrExt;
    let c_path = std::ffi::CString::new(path.as_os_str().as_bytes()).ok()?;
    let mut stat = unsafe { std::mem::zeroed::<libc::statvfs>() };
    let rc = unsafe { libc::statvfs(c_path.as_ptr(), &mut stat) };
    if rc != 0 || stat.f_frsize == 0 {
        return None;
    }
    let unit = stat.f_frsize as u64;
    Some(Capacity {
        total: (stat.f_blocks as u64).saturating_mul(unit),
        free: (stat.f_bavail as u64).saturating_mul(unit),
    })
}

#[cfg(windows)]
fn statvfs(path: &Path) -> Option<Capacity> {
    use std::os::windows::ffi::OsStrExt;
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    let mut free_to_caller: u64 = 0;
    let mut total: u64 = 0;
    let mut free_total: u64 = 0;
    #[link(name = "kernel32")]
    extern "system" {
        fn GetDiskFreeSpaceExW(
            lp_directory_name: *const u16,
            lp_free_bytes_available_to_caller: *mut u64,
            lp_total_number_of_bytes: *mut u64,
            lp_total_number_of_free_bytes: *mut u64,
        ) -> i32;
    }
    let ok = unsafe {
        GetDiskFreeSpaceExW(
            wide.as_ptr(),
            &mut free_to_caller,
            &mut total,
            &mut free_total,
        )
    };
    if ok == 0 || total == 0 {
        return None;
    }
    Some(Capacity {
        total,
        free: free_to_caller,
    })
}

#[cfg(not(any(unix, windows)))]
fn statvfs(_path: &Path) -> Option<Capacity> {
    None
}

/// 侧栏里一个卷后面显示的短文字。
pub fn label(state: &State) -> Option<String> {
    match state {
        State::Ready(cap) => Some(format!("剩 {}", crate::model::format_size(cap.free))),
        State::Hung => Some("无响应".to_string()),
        State::Pending | State::Unavailable => None,
    }
}

/// 已用比例，0 到 1。
pub fn used_ratio(cap: &Capacity) -> f32 {
    if cap.total == 0 {
        0.0
    } else {
        (cap.total.saturating_sub(cap.free) as f64 / cap.total as f64).clamp(0.0, 1.0) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wait_for(probe: &Probe, path: &Path, want: fn(&State) -> bool) -> State {
        let started = Instant::now();
        loop {
            let state = probe.get(path);
            if want(&state) || started.elapsed() > Duration::from_secs(5) {
                return state;
            }
            thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn real_temp_dir_has_a_capacity() {
        let probe = Probe::new(None);
        let tmp = std::env::temp_dir();
        let state = wait_for(&probe, &tmp, |state| matches!(state, State::Ready(_)));
        let State::Ready(cap) = state else { panic!("{state:?}") };
        assert!(cap.total >= cap.free && cap.total > 0);
        assert!(used_ratio(&cap) <= 1.0);
        assert!(label(&state).unwrap().starts_with("剩 "));
    }

    fn slow(_: &Path) -> Option<Capacity> {
        thread::sleep(Duration::from_secs(3));
        None
    }

    #[test]
    fn hung_mount_never_blocks_and_is_reported() {
        let probe = Probe::with(slow, None, Duration::from_millis(50), STALE);
        let path = Path::new("/net/hung");
        let started = Instant::now();
        assert_eq!(probe.get(path), State::Pending);
        assert!(started.elapsed() < Duration::from_millis(100));
        thread::sleep(Duration::from_millis(80));
        assert_eq!(probe.get(path), State::Hung);
        assert_eq!(label(&State::Hung).as_deref(), Some("无响应"));
        // 卡住期间只派过一个线程，再问也不阻塞。
        assert_eq!(probe.get(path), State::Hung);
        assert!(started.elapsed() < Duration::from_millis(500));
    }
}
