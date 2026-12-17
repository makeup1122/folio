use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Column {
    pub path: PathBuf,
    /// 这一列里被下一列展开的子目录。当前目录这一列是 None。
    pub selected: Option<PathBuf>,
}

/// 从根到当前目录，每一层一列。上一列选中的是下一列的路径。
pub fn columns_for(path: &Path) -> Vec<Column> {
    let mut chain = Vec::new();
    let mut cursor = path.to_path_buf();
    loop {
        chain.push(cursor.clone());
        if !cursor.pop() {
            break;
        }
    }
    chain.reverse();
    chain
        .iter()
        .enumerate()
        .map(|(index, dir)| Column {
            path: dir.clone(),
            selected: chain.get(index + 1).cloned(),
        })
        .collect()
}

/// 返回上级目录，以及要重新选中的刚离开的子路径。
pub fn up_reselect(path: &Path) -> Option<(PathBuf, PathBuf)> {
    let parent = path.parent()?.to_path_buf();
    if parent.as_os_str().is_empty() {
        return None;
    }
    Some((parent, path.to_path_buf()))
}

/// 祖先列默认压窄；`hover` 指向某列时把它临时拉宽，方便点选。
/// 展开宽度从「当前列」借用，祖先列左边缘尽量不动，避免悬停抖动。
/// 当前列（最后一列）在无悬停时最宽。
pub fn column_widths(count: usize, available: f32, hover: Option<usize>) -> Vec<f32> {
    if count == 0 {
        return Vec::new();
    }
    if count == 1 {
        return vec![available.max(0.0)];
    }
    let available = available.max(0.0);
    let current_idx = count - 1;
    let ancestors = count - 1;
    // 祖先列少时给它们更宽（最多 150），能看清名字；列多时才压到 64，靠悬停展开。
    let compressed = (available * 0.6 / ancestors as f32).clamp(64.0, 150.0);
    let expanded = (available * 0.34).clamp(168.0, 280.0);

    let mut widths = vec![compressed; count];
    // 先给祖先压缩宽，总和可超过 available（水平滚动）。
    for i in 0..current_idx {
        widths[i] = compressed;
    }
    let ancestor_total = compressed * ancestors as f32;
    widths[current_idx] = (available - ancestor_total).max(120.0);

    if let Some(hi) = hover.filter(|&i| i < current_idx) {
        let boost = (expanded - compressed).max(0.0);
        widths[hi] = expanded;
        // 从当前列借宽度，其他祖先不动 → 悬停列左缘稳定
        widths[current_idx] = (widths[current_idx] - boost).max(96.0);
    }

    let sum: f32 = widths.iter().sum();
    if sum + 0.5 < available {
        widths[current_idx] += available - sum;
    }
    widths
}


/// 按列宽估算可显示的字数，压缩列用省略名，避免换行把列撑破。
pub fn chars_for_width(width: f32) -> usize {
    ((width - 12.0) / 9.0).floor().max(2.0) as usize
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn deep_path_builds_ancestor_columns_and_up_reselects_the_child() {
        let root = std::env::temp_dir().join(format!("folio-miller-{}", std::process::id()));
        let deep = root.join("a").join("b");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&deep).unwrap();
        let columns = columns_for(&deep);
        assert!(columns.len() >= 3);
        assert_eq!(columns.last().unwrap().path, deep);
        assert!(columns.last().unwrap().selected.is_none());
        let parent_col = &columns[columns.len() - 2];
        assert_eq!(parent_col.path, root.join("a"));
        assert_eq!(parent_col.selected.as_ref(), Some(&deep));
        let (parent, child) = up_reselect(&deep).unwrap();
        assert_eq!(parent, root.join("a"));
        assert_eq!(child, deep);
        let widths = column_widths(columns.len(), 640.0, None);
        assert_eq!(widths.len(), columns.len());
        assert!(widths.last().unwrap() + 0.1 >= widths[0]);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn hover_expands_compressed_ancestor() {
        // 很多列时祖先会压窄；悬停某一列应显著变宽，且不挤动左侧祖先
        let n = 8;
        let base = column_widths(n, 640.0, None);
        assert!(base[0] <= 80.0, "expected compressed, got {}", base[0]);
        let hovered = column_widths(n, 640.0, Some(1));
        assert!(
            hovered[1] > base[1] + 40.0,
            "hover should expand: base={} hover={}",
            base[1],
            hovered[1]
        );
        assert!(hovered[1] >= 150.0);
        // 左侧祖先宽度不变（展开从当前列借用）
        assert!((hovered[0] - base[0]).abs() < 0.5);
        assert!(hovered[n - 1] + 1.0 >= 90.0);
    }

    #[test]
    fn few_ancestors_get_readable_width() {
        // 双栏里常见的 4 列（/、workspace、folio、assets）不该被压成两三个字。
        let widths = column_widths(4, 500.0, None);
        assert!(widths[0] >= 90.0, "{widths:?}");
        assert!(widths[3] >= 120.0, "{widths:?}");
        assert!((widths.iter().sum::<f32>() - 500.0).abs() < 1.0);
    }

    #[test]
    fn chars_for_width_keeps_at_least_one_glyph() {
        assert!(chars_for_width(64.0) >= 2);
        assert!(chars_for_width(168.0) > chars_for_width(64.0));
    }
}
