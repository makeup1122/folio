//! 复制/移动时的进度和冲突选择。
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConflictChoice {
    Skip,
    Rename,
    Overwrite,
}

#[derive(Clone, Debug)]
pub struct ConflictAsk {
    pub src: PathBuf,
    pub dest: PathBuf,
}

/// 后台线程和界面共用的进度数字。
#[derive(Default)]
pub struct OpProgress {
    pub done: AtomicU64,
    pub total: AtomicU64,
    pub current: Mutex<String>,
}

impl OpProgress {
    pub fn reset(&self, total: u64) {
        self.done.store(0, Ordering::Relaxed);
        self.total.store(total, Ordering::Relaxed);
        if let Ok(mut current) = self.current.lock() {
            current.clear();
        }
    }

    pub fn set_current(&self, name: impl Into<String>) {
        if let Ok(mut current) = self.current.lock() {
            *current = name.into();
        }
    }

    pub fn bump(&self) {
        self.done.fetch_add(1, Ordering::Relaxed);
    }

    pub fn snapshot(&self) -> (u64, u64, String) {
        let current = self
            .current
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default();
        (
            self.done.load(Ordering::Relaxed),
            self.total.load(Ordering::Relaxed),
            current,
        )
    }
}

/// 冲突时后台线程在这里等界面点「跳过 / 改名 / 覆盖」。
pub struct ConflictBroker {
    pending: Mutex<Option<ConflictAsk>>,
    answer: Mutex<Option<(ConflictChoice, bool)>>,
    cv: Condvar,
    apply_all: Mutex<Option<ConflictChoice>>,
    cancelled: AtomicBool,
}

impl Default for ConflictBroker {
    fn default() -> Self {
        Self {
            pending: Mutex::new(None),
            answer: Mutex::new(None),
            cv: Condvar::new(),
            apply_all: Mutex::new(None),
            cancelled: AtomicBool::new(false),
        }
    }
}

impl ConflictBroker {
    pub fn reset(&self) {
        *self.pending.lock().unwrap() = None;
        *self.answer.lock().unwrap() = None;
        *self.apply_all.lock().unwrap() = None;
        self.cancelled.store(false, Ordering::Relaxed);
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
        self.cv.notify_all();
    }

    pub fn pending(&self) -> Option<ConflictAsk> {
        self.pending.lock().unwrap().clone()
    }

    pub fn reply(&self, choice: ConflictChoice, apply_all: bool) {
        if apply_all {
            *self.apply_all.lock().unwrap() = Some(choice);
        }
        *self.answer.lock().unwrap() = Some((choice, apply_all));
        self.cv.notify_all();
    }

    /// 目标已存在时问一次。取消时返回 None。
    pub fn ask(&self, src: &Path, dest: &Path) -> Option<ConflictChoice> {
        if let Some(choice) = *self.apply_all.lock().unwrap() {
            return Some(choice);
        }
        if self.cancelled.load(Ordering::Relaxed) {
            return None;
        }
        *self.pending.lock().unwrap() = Some(ConflictAsk {
            src: src.to_path_buf(),
            dest: dest.to_path_buf(),
        });
        *self.answer.lock().unwrap() = None;
        loop {
            if self.cancelled.load(Ordering::Relaxed) {
                *self.pending.lock().unwrap() = None;
                return None;
            }
            let mut answer = self.answer.lock().unwrap();
            if let Some((choice, _)) = answer.take() {
                *self.pending.lock().unwrap() = None;
                return Some(choice);
            }
            let (guard, _) = self
                .cv
                .wait_timeout(answer, Duration::from_millis(200))
                .unwrap();
            answer = guard;
            drop(answer);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::thread;

    #[test]
    fn conflict_broker_returns_the_choice_and_remembers_apply_all() {
        let broker = Arc::new(ConflictBroker::default());
        let worker = {
            let broker = Arc::clone(&broker);
            thread::spawn(move || {
                let first = broker
                    .ask(Path::new("/a"), Path::new("/b/a"))
                    .expect("choice");
                assert_eq!(first, ConflictChoice::Rename);
                let second = broker
                    .ask(Path::new("/c"), Path::new("/b/c"))
                    .expect("apply-all");
                assert_eq!(second, ConflictChoice::Rename);
            })
        };
        for _ in 0..50 {
            if broker.pending().is_some() {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert!(broker.pending().is_some());
        broker.reply(ConflictChoice::Rename, true);
        worker.join().unwrap();
    }

    #[test]
    fn progress_counts_up() {
        let progress = OpProgress::default();
        progress.reset(3);
        progress.set_current("a.txt");
        progress.bump();
        let (done, total, current) = progress.snapshot();
        assert_eq!((done, total, current.as_str()), (1, 3, "a.txt"));
    }
}
