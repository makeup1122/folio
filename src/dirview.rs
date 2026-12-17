use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ViewOverride {
    pub path: PathBuf,
    pub kind: String,
}

pub fn normalize_kind(kind: &str) -> String {
    match kind {
        "分栏" => "分栏".to_string(),
        "仅名称" => "仅名称".to_string(),
        "缩略图" => "缩略图".to_string(),
        _ => "列表".to_string(),
    }
}

/// 列表 → 缩略图 → 分栏 → 仅名称 → 列表。
pub fn cycle_kind(kind: &str) -> &'static str {
    match normalize_kind(kind).as_str() {
        "列表" => "缩略图",
        "缩略图" => "分栏",
        "分栏" => "仅名称",
        "仅名称" => "列表",
        _ => "缩略图",
    }
}

/// 当前目录有自己的记录就用它，否则沿父目录向上找，直到列表。
#[cfg(test)]
pub fn resolve(path: &Path, overrides: &[ViewOverride]) -> String {
    resolve_with(path, overrides, "列表", true)
}

/// 目录用什么视图：先看它自己设过没有；`inherit` 时再往上找父目录设过的；都没有就用 `fallback`。
pub fn resolve_with(path: &Path, overrides: &[ViewOverride], fallback: &str, inherit: bool) -> String {
    let mut cursor = path.to_path_buf();
    loop {
        if let Some(found) = overrides.iter().rev().find(|item| item.path == cursor) {
            return normalize_kind(&found.kind);
        }
        if !inherit || !cursor.pop() {
            break;
        }
    }
    normalize_kind(fallback)
}

pub fn set_override(overrides: &mut Vec<ViewOverride>, path: PathBuf, kind: &str) {
    let kind = normalize_kind(kind);
    if let Some(existing) = overrides.iter_mut().find(|item| item.path == path) {
        existing.kind = kind;
    } else {
        overrides.push(ViewOverride { path, kind });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_view_and_inheritance_switch() {
        let overrides = vec![ViewOverride { path: PathBuf::from("/a"), kind: "缩略图".into() }];
        assert_eq!(resolve_with(Path::new("/a/b"), &overrides, "分栏", true), "缩略图");
        assert_eq!(resolve_with(Path::new("/a/b"), &overrides, "分栏", false), "分栏");
        assert_eq!(resolve_with(Path::new("/a"), &overrides, "分栏", false), "缩略图");
        assert_eq!(resolve_with(Path::new("/z"), &overrides, "仅名称", true), "仅名称");
    }
    use std::fs;

    #[test]
    fn an_override_sticks_and_a_child_inherits_until_it_sets_its_own() {
        let root = std::env::temp_dir().join(format!("folio-view-{}", std::process::id()));
        let parent = root.join("parent");
        let child = parent.join("child");
        let sibling = parent.join("sibling");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&child).unwrap();
        fs::create_dir_all(&sibling).unwrap();
        let mut overrides = Vec::new();
        set_override(&mut overrides, parent.clone(), "分栏");
        assert_eq!(resolve(&parent, &overrides), "分栏");
        assert_eq!(resolve(&child, &overrides), "分栏");
        assert_eq!(resolve(&sibling, &overrides), "分栏");
        set_override(&mut overrides, child.clone(), "列表");
        assert_eq!(resolve(&child, &overrides), "列表");
        assert_eq!(resolve(&parent, &overrides), "分栏");
        assert_eq!(resolve(&sibling, &overrides), "分栏");
        set_override(&mut overrides, sibling.clone(), "仅名称");
        assert_eq!(resolve(&sibling, &overrides), "仅名称");
        assert_eq!(resolve(&child, &overrides), "列表");
        assert_eq!(cycle_kind("列表"), "缩略图");
        assert_eq!(cycle_kind("缩略图"), "分栏");
        assert_eq!(cycle_kind("分栏"), "仅名称");
        assert_eq!(cycle_kind("仅名称"), "列表");
        assert_eq!(cycle_kind("别的"), "缩略图");
        let _ = fs::remove_dir_all(root);
    }
}
