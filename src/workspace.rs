use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::model::Favorite;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Workspace {
    pub name: String,
    pub left: Vec<PathBuf>,
    pub right: Vec<PathBuf>,
    pub favorites: Vec<Favorite>,
}

pub fn save(dir: &Path, workspace: &Workspace) -> Result<PathBuf, String> {
    if workspace.name.is_empty() || workspace.name.contains('/') || workspace.name.contains('\0') {
        return Err("工作区名字无效".to_string());
    }
    fs::create_dir_all(dir).map_err(|err| format!("无法创建工作区目录：{err}"))?;
    let path = dir.join(format!("{}.json", workspace.name));
    let text = serde_json::to_string_pretty(workspace).map_err(|err| err.to_string())?;
    fs::write(&path, text).map_err(|err| format!("无法保存工作区：{err}"))?;
    Ok(path)
}

pub fn user_dir() -> PathBuf {
    crate::config::session_path()
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("workspaces")
}

pub fn list_names(dir: &Path) -> Vec<String> {
    let mut names = Vec::new();
    let Ok(read) = fs::read_dir(dir) else {
        return names;
    };
    for item in read.flatten() {
        let path = item.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
            continue;
        }
        if let Some(name) = path.file_stem().and_then(|name| name.to_str()) {
            names.push(name.to_string());
        }
    }
    names.sort();
    names
}

pub fn load(path: &Path) -> Result<Workspace, String> {
    let text = fs::read_to_string(path).map_err(|err| format!("无法读取工作区：{err}"))?;
    serde_json::from_str(&text).map_err(|err| format!("工作区无法解析：{err}"))
}

/// 多个窗口共用收藏：按路径合并，后来的别名和分组盖过同路径的旧项。
pub fn merge_favorites(shared: &mut Vec<Favorite>, incoming: &[Favorite]) {
    for item in incoming {
        if let Some(existing) = shared.iter_mut().find(|favorite| favorite.path == item.path) {
            existing.alias = item.alias.clone();
            existing.group = item.group.clone();
            existing.ord = item.ord;
        } else {
            shared.push(item.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn named_workspace_roundtrip_and_shared_favorites() {
        let dir = std::env::temp_dir().join(format!("folio-ws-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let left = dir.join("left");
        let right = dir.join("right");
        fs::create_dir_all(&left).unwrap();
        fs::create_dir_all(&right).unwrap();
        let workspace = Workspace {
            name: "写作".to_string(),
            left: vec![left.clone()],
            right: vec![right.clone()],
            favorites: vec![Favorite {
                alias: "左".to_string(),
                path: left.clone(),
                group: "工作".to_string(),
                ord: 1,
            }],
        };
        let path = save(&dir, &workspace).unwrap();
        let loaded = load(&path).unwrap();
        assert_eq!(loaded.name, "写作");
        assert_eq!(loaded.left, vec![left.clone()]);
        assert_eq!(loaded.right, vec![right.clone()]);
        let mut shared = loaded.favorites.clone();
        merge_favorites(
            &mut shared,
            &[Favorite {
                alias: "左边".to_string(),
                path: left.clone(),
                group: "工作".to_string(),
                ord: 2,
            }],
        );
        assert_eq!(shared.len(), 1);
        assert_eq!(shared[0].alias, "左边");
        assert_eq!(shared[0].ord, 2);
        assert_eq!(list_names(&dir), vec!["写作".to_string()]);
        let _ = fs::remove_dir_all(dir);
    }
}
