/// 设置弹窗怎么开关。齿轮来回切，关闭按钮和 Esc 只关。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gesture {
    Gear,
    Close,
    Escape,
}

/// 设置窗口左边导航的分区（照 OneCommander 的设置页）。右边是一整页，点导航滚到对应的标题。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    General,
    Theme,
    View,
    Columns,
    Panes,
    Window,
    Preview,
    Other,
    Advanced,
    About,
}

impl Section {
    pub const ALL: [Section; 10] = [
        Section::General,
        Section::Theme,
        Section::View,
        Section::Columns,
        Section::Panes,
        Section::Window,
        Section::Preview,
        Section::Other,
        Section::Advanced,
        Section::About,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Section::General => "常规",
            Section::Theme => "主题",
            Section::View => "视图",
            Section::Columns => "列表字段",
            Section::Panes => "分栏",
            Section::Window => "窗口",
            Section::Preview => "预览",
            Section::Other => "其他",
            Section::Advanced => "高级",
            Section::About => "关于",
        }
    }

    pub fn index(self) -> usize {
        Section::ALL.iter().position(|item| *item == self).unwrap_or(0)
    }
}

/// 滚动到哪儿算「正在看哪一节」：最后一个标题顶端已经过了视口顶端（留 `slack` 像素余量）的那一节。
/// `tops` 是各节标题相对视口顶端的位置，按页面顺序；没画出来的节不在里面。
pub fn section_in_view(tops: &[(Section, f32)], slack: f32) -> Option<Section> {
    let mut current = tops.first().map(|(section, _)| *section);
    for (section, top) in tops {
        if *top <= slack {
            current = Some(*section);
        }
    }
    current
}

/// 从菜单直接打开某个分区：没开就打开，开着就切过去（不会像齿轮那样关掉）。
pub fn open_at(_open: bool, _current: Section, wanted: Section) -> (bool, Section) {
    (true, wanted)
}

pub fn next_open(open: bool, gesture: Gesture) -> bool {
    match gesture {
        Gesture::Gear => !open,
        Gesture::Close | Gesture::Escape => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_opens_settings_at_a_section_without_toggling_it_off() {
        assert_eq!(open_at(false, Section::Theme, Section::Columns), (true, Section::Columns));
        assert_eq!(open_at(true, Section::Columns, Section::Columns), (true, Section::Columns));
        let labels: Vec<&str> = Section::ALL.iter().map(|section| section.label()).collect();
        assert_eq!(labels, ["常规", "主题", "视图", "列表字段", "分栏", "窗口", "预览", "其他", "高级", "关于"]);
        assert_eq!(Section::Preview.index(), 6);
    }

    #[test]
    fn nav_highlights_the_section_scrolled_to() {
        let tops = [(Section::General, -300.0), (Section::Theme, -20.0), (Section::View, 120.0)];
        assert_eq!(section_in_view(&tops, 40.0), Some(Section::Theme));
        assert_eq!(section_in_view(&tops[2..], 40.0), Some(Section::View));
        assert_eq!(section_in_view(&[], 40.0), None);
    }

    #[test]
    fn gear_toggles_and_close_or_escape_shuts_settings() {
        assert!(!next_open(false, Gesture::Close));
        assert!(!next_open(true, Gesture::Close));
        assert!(!next_open(true, Gesture::Escape));
        assert!(next_open(false, Gesture::Gear));
        assert!(!next_open(true, Gesture::Gear));
        assert!(next_open(next_open(false, Gesture::Gear), Gesture::Gear) == false);
    }
}
