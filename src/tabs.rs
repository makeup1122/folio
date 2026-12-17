use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClosedTab {
    pub path: PathBuf,
    pub alias: String,
    pub back: Vec<PathBuf>,
    pub forward: Vec<PathBuf>,
}

pub fn remember(stack: &mut Vec<ClosedTab>, closed: ClosedTab) {
    stack.push(closed);
    if stack.len() > 20 {
        stack.remove(0);
    }
}

pub fn restore(stack: &mut Vec<ClosedTab>) -> Option<ClosedTab> {
    stack.pop()
}

/// 标签上显示的名字。别名只改标签文字，不改目录名。
pub fn title(alias: &str, folder: &str) -> String {
    let alias = alias.trim();
    if alias.is_empty() {
        folder.to_string()
    } else {
        alias.to_string()
    }
}

/// 同一栏里把 `from` 拖到 `slot` 前面。`slot` 可以等于长度，表示放到最后。返回新位置。
pub fn reorder<T>(tabs: &mut Vec<T>, from: usize, slot: usize) -> usize {
    if from >= tabs.len() {
        return from;
    }
    let slot = slot.min(tabs.len());
    let item = tabs.remove(from);
    let to = if slot > from { slot - 1 } else { slot };
    tabs.insert(to, item);
    to
}

/// 把一栏的标签挪到另一栏的 `slot` 前面。来源只剩一个标签时不挪，改用复制。
pub fn move_between<T>(
    src: &mut Vec<T>,
    from: usize,
    dst: &mut Vec<T>,
    slot: usize,
) -> Result<usize, String> {
    if from >= src.len() {
        return Err("标签已经不在了".to_string());
    }
    if src.len() <= 1 {
        return Err("这一栏只剩一个标签，按住 Ctrl 拖可以复制过去".to_string());
    }
    let item = src.remove(from);
    let to = slot.min(dst.len());
    dst.insert(to, item);
    Ok(to)
}

/// 挪动以后原来激活的标签落到哪里。按 id 找，找不到就收进范围。
pub fn keep_active(ids: &[u64], active_id: u64, fallback: usize) -> usize {
    ids.iter()
        .position(|id| *id == active_id)
        .unwrap_or_else(|| fallback.min(ids.len().saturating_sub(1)))
}

/// 滚轮在标签栏上转了 `notches` 格（正数往后），返回新的标签下标，两头停住不绕回。
pub fn wheel_step(active: usize, count: usize, notches: i32) -> usize {
    if count == 0 {
        return 0;
    }
    (active as i64 + notches as i64).clamp(0, count as i64 - 1) as usize
}

/// 超过一天没当过当前标签的算陈旧。
pub const STALE_SECS: i64 = 24 * 60 * 60;

/// 可以关掉的陈旧标签下标。当前标签永远不算；没记录（0）的不算。
pub fn stale(used: &[i64], active: usize, now: i64, max_age: i64) -> Vec<usize> {
    used.iter()
        .enumerate()
        .filter(|(index, at)| *index != active && **at > 0 && now - **at > max_age)
        .map(|(index, _)| index)
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseAction {
    /// 普通关闭，栏里还有别的标签。
    Remove,
    /// 栏里只剩这一个：回到主目录，栏不能空。
    GoHome,
    /// 单栏且打开了“关掉最后标签就关窗口”。
    CloseWindow,
}

pub fn close_action(tab_count: usize, single_pane: bool, close_window_on_last: bool) -> CloseAction {
    if tab_count > 1 {
        CloseAction::Remove
    } else if single_pane && close_window_on_last {
        CloseAction::CloseWindow
    } else {
        CloseAction::GoHome
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn alias_only_changes_the_label() {
        assert_eq!(title("", "下载"), "下载");
        assert_eq!(title("  ", "下载"), "下载");
        assert_eq!(title("素材", "下载"), "素材");
    }

    #[test]
    fn reorder_inside_a_pane() {
        let mut tabs = vec!['a', 'b', 'c', 'd'];
        assert_eq!(reorder(&mut tabs, 0, 3), 2);
        assert_eq!(tabs, vec!['b', 'c', 'a', 'd']);
        assert_eq!(reorder(&mut tabs, 3, 0), 0);
        assert_eq!(tabs, vec!['d', 'b', 'c', 'a']);
        assert_eq!(reorder(&mut tabs, 1, 99), 3);
        assert_eq!(tabs, vec!['d', 'c', 'a', 'b']);
        assert_eq!(reorder(&mut tabs, 2, 2), 2);
        assert_eq!(tabs, vec!['d', 'c', 'a', 'b']);
    }

    #[test]
    fn moving_between_panes_keeps_one_tab_behind() {
        let mut left = vec![1, 2];
        let mut right = vec![9];
        assert_eq!(move_between(&mut left, 0, &mut right, 0), Ok(0));
        assert_eq!(left, vec![2]);
        assert_eq!(right, vec![1, 9]);
        assert!(move_between(&mut left, 0, &mut right, 5).is_err());
        assert_eq!(left, vec![2]);
        assert_eq!(keep_active(&[5, 6, 7], 7, 0), 2);
        assert_eq!(keep_active(&[5, 6], 9, 4), 1);
    }

    #[test]
    fn restoring_the_last_closed_tab_returns_its_path_and_history() {
        let dir = std::env::temp_dir().join(format!("folio-tab-{}", std::process::id()));
        let earlier = dir.join("earlier");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&earlier).unwrap();
        let mut stack = Vec::new();
        remember(
            &mut stack,
            ClosedTab {
                path: dir.clone(),
                alias: String::new(),
                back: vec![earlier.clone()],
                forward: vec![dir.join("forward")],
            },
        );
        let restored = restore(&mut stack).unwrap();
        assert_eq!(restored.path, dir);
        assert_eq!(restored.back, vec![earlier]);
        assert_eq!(restored.forward, vec![dir.join("forward")]);
        assert!(restore(&mut stack).is_none());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn wheel_moves_between_tabs_and_stops_at_ends() {
        assert_eq!(wheel_step(1, 4, 1), 2);
        assert_eq!(wheel_step(1, 4, -1), 0);
        assert_eq!(wheel_step(0, 4, -3), 0);
        assert_eq!(wheel_step(3, 4, 2), 3);
        assert_eq!(wheel_step(0, 0, 1), 0);
    }

    #[test]
    fn stale_tabs_skip_the_active_one_and_unknown_times() {
        let now = 100_000;
        let used = [now - STALE_SECS - 1, now - 10, 0, now - STALE_SECS - 5];
        assert_eq!(stale(&used, 1, now, STALE_SECS), vec![0, 3]);
        assert_eq!(stale(&used, 0, now, STALE_SECS), vec![3]);
        assert!(stale(&[now - STALE_SECS], 5, now, STALE_SECS).is_empty());
    }

    #[test]
    fn closing_the_last_tab_only_closes_the_window_when_opted_in_and_single() {
        assert_eq!(close_action(3, true, true), CloseAction::Remove);
        assert_eq!(close_action(1, true, true), CloseAction::CloseWindow);
        assert_eq!(close_action(1, false, true), CloseAction::GoHome);
        assert_eq!(close_action(1, true, false), CloseAction::GoHome);
    }
}
