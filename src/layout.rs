/// 每一栏至少要这么宽才放得下两栏。
pub const PANE_MIN: f32 = 220.0;
pub const SASH: f32 = 8.0;
/// 分隔条中间折叠按钮的高度。
pub const GRIP: f32 = 40.0;
/// 窗口比这窄时自动收起侧栏，变宽后自动回来。
pub const SIDEBAR_MIN_WINDOW: f32 = 720.0;

/// 侧栏这一帧显不显示。手动收起优先；窗口过窄时临时收起，不改保存的设置。
pub fn sidebar_shown(hide_sidebar: bool, window_w: f32) -> bool {
    !hide_sidebar && window_w >= SIDEBAR_MIN_WINDOW
}

/// 哪几栏这一帧要画。单栏模式或宽度不够两栏时，只画当前栏。
pub fn panes_shown(single_pane: bool, central_w: f32, active: usize) -> [bool; 2] {
    if single_pane || central_w < PANE_MIN * 2.0 + SASH {
        [active == 0, active == 1]
    } else {
        [true, true]
    }
}

/// 分隔条中间折叠按钮的上下边（相对分隔条顶部）。太矮时占满整条。
pub fn grip_span(height: f32) -> (f32, f32) {
    let len = GRIP.min(height.max(0.0));
    let top = (height - len) * 0.5;
    (top, top + len)
}

/// 鼠标侧键：第 4 键（Extra1）后退，第 5 键（Extra2）前进。返回 `Some(true)` 表示后退。
pub fn history_button(button: eframe::egui::PointerButton) -> Option<bool> {
    match button {
        eframe::egui::PointerButton::Extra1 => Some(true),
        eframe::egui::PointerButton::Extra2 => Some(false),
        _ => None,
    }
}

/// 窗口放到显示器中央时左上角的位置。窗口比屏幕大就贴左上角。
pub fn centered(monitor: (f32, f32), window: (f32, f32)) -> (f32, f32) {
    (((monitor.0 - window.0) * 0.5).max(0.0), ((monitor.1 - window.1) * 0.5).max(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collapse_follows_manual_choice_then_width() {
        assert_eq!(panes_shown(false, 1200.0, 0), [true, true]);
        assert_eq!(panes_shown(true, 1200.0, 1), [false, true]);
        assert_eq!(panes_shown(false, 400.0, 1), [false, true]);
        assert_eq!(panes_shown(false, PANE_MIN * 2.0 + SASH, 0), [true, true]);
        assert!(sidebar_shown(false, 1000.0));
        assert!(!sidebar_shown(false, 600.0));
        assert!(!sidebar_shown(true, 1000.0));
        assert_eq!(grip_span(400.0), (180.0, 220.0));
        assert_eq!(grip_span(20.0), (0.0, 20.0));
        assert_eq!(history_button(eframe::egui::PointerButton::Extra1), Some(true));
        assert_eq!(history_button(eframe::egui::PointerButton::Extra2), Some(false));
        assert_eq!(history_button(eframe::egui::PointerButton::Middle), None);
    }
}
