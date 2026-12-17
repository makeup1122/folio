//! 状态栏消息的历史：状态栏一次只显示最后一条，这里留着最近的若干条，免得错过。

use std::collections::VecDeque;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub time: String,
    pub text: String,
    pub error: bool,
    /// 连续重复了几次（同一条消息不重复占行）。
    pub repeat: u32,
}

#[derive(Debug)]
pub struct Log {
    items: VecDeque<Notice>,
    cap: usize,
    /// 打开历史窗口后又来了几条错误。
    pub unread_errors: usize,
}

impl Log {
    pub fn new(cap: usize) -> Self {
        Self { items: VecDeque::new(), cap: cap.max(1), unread_errors: 0 }
    }

    pub fn push(&mut self, time: String, text: &str, error: bool) {
        if text.trim().is_empty() {
            return;
        }
        if error {
            self.unread_errors += 1;
        }
        if let Some(last) = self.items.back_mut() {
            if last.text == text && last.error == error {
                last.repeat += 1;
                last.time = time;
                return;
            }
        }
        self.items.push_back(Notice { time, text: text.to_string(), error, repeat: 1 });
        while self.items.len() > self.cap {
            self.items.pop_front();
        }
    }

    /// 新的在前。
    pub fn newest_first(&self) -> impl Iterator<Item = &Notice> {
        self.items.iter().rev()
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn clear(&mut self) {
        self.items.clear();
        self.unread_errors = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_newest_collapses_repeats_and_counts_errors() {
        let mut log = Log::new(3);
        log.push("1".into(), "a", false);
        log.push("2".into(), "a", false);
        log.push("3".into(), "", false);
        assert_eq!(log.len(), 1);
        assert_eq!(log.newest_first().next().unwrap().repeat, 2);
        assert_eq!(log.newest_first().next().unwrap().time, "2");
        log.push("4".into(), "b", true);
        log.push("5".into(), "c", false);
        log.push("6".into(), "d", false);
        let texts: Vec<_> = log.newest_first().map(|n| n.text.as_str()).collect();
        assert_eq!(texts, ["d", "c", "b"]);
        assert_eq!(log.unread_errors, 1);
        log.clear();
        assert_eq!((log.len(), log.unread_errors), (0, 0));
    }
}
