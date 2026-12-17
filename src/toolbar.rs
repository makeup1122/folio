/// 列表上方工具栏（仿 OneCommander 4）：哪些按钮能点。
/// 作用于当前焦点栏；不能用的按钮灰掉，悬停说明原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Enabled {
    pub copy: bool,
    pub cut: bool,
    pub paste: bool,
    pub delete: bool,
    pub rename: bool,
}

/// `selected` 是焦点栏选中的项数，`rename_ok` 表示正好能确定一个重命名目标，
/// `clip` 表示 Folio 自己的剪贴板里有东西，`busy` 时正在跑的文件操作会挡住写操作。
pub fn enabled(selected: usize, rename_ok: bool, clip: bool, busy: bool) -> Enabled {
    let any = selected > 0;
    Enabled {
        copy: any,
        cut: any && !busy,
        paste: clip && !busy,
        delete: any && !busy,
        rename: rename_ok && !busy,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toolbar_disables_actions_without_selection_or_clipboard() {
        let idle = enabled(0, false, false, false);
        assert!(!idle.copy && !idle.cut && !idle.paste && !idle.delete && !idle.rename);
        let one = enabled(1, true, false, false);
        assert!(one.copy && one.cut && one.delete && one.rename);
        assert!(!one.paste);
        let many = enabled(3, false, true, false);
        assert!(many.copy && many.paste && !many.rename);
        let busy = enabled(1, true, true, true);
        assert!(busy.copy, "复制只写剪贴板，忙时也能用");
        assert!(!busy.cut && !busy.paste && !busy.delete && !busy.rename);
    }
}
