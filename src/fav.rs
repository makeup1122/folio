use std::path::{Path, PathBuf};

use crate::model::Favorite;

/// 没有分组的收藏在侧栏里显示成这个名字；不能拿它当新分组名。
pub const UNGROUPED: &str = "未分组";

/// 一次分组改名。记进会话，多开窗口合并时把别的窗口的改名也套到本窗口的收藏上。
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GroupRename {
    pub id: u64,
    pub from: String,
    pub to: String,
}

/// 会话里最多留几条改名记录。
pub const RENAME_LOG: usize = 32;

/// 检查分组新名字：去掉首尾空白后不能为空、不能叫「未分组」、不能和别的分组重名、不能没变。
/// old 是分组原来的值（未分组是空串）。通过时返回整理后的名字。
pub fn validate_group_name(favorites: &[Favorite], old: &str, new: &str) -> Result<String, String> {
    let name = new.trim();
    if name.is_empty() {
        return Err("分组名不能为空".to_string());
    }
    if name == UNGROUPED {
        return Err(format!("「{UNGROUPED}」是保留名"));
    }
    if name == old {
        return Err("名字没有变化".to_string());
    }
    if favorites.iter().any(|favorite| favorite.group != old && favorite.group == name) {
        return Err(format!("已经有叫「{name}」的分组"));
    }
    Ok(name.to_string())
}

/// 把分组 from 里的收藏全部改到 to，返回改了几条。
pub fn rename_group(favorites: &mut [Favorite], from: &str, to: &str) -> usize {
    let mut count = 0;
    for favorite in favorites.iter_mut().filter(|favorite| favorite.group == from) {
        favorite.group = to.to_string();
        count += 1;
    }
    count
}

pub fn grouped(favorites: &[Favorite]) -> Vec<(String, Vec<Favorite>)> {
    let mut items = favorites.to_vec();
    items.sort_by(|left, right| {
        left.group
            .cmp(&right.group)
            .then(left.ord.cmp(&right.ord))
            .then(left.alias.cmp(&right.alias))
    });
    let mut groups = Vec::new();
    for item in items {
        let name = if item.group.is_empty() {
            UNGROUPED.to_string()
        } else {
            item.group.clone()
        };
        if groups
            .last()
            .is_some_and(|(label, _): &(String, Vec<Favorite>)| label == &name)
        {
            groups.last_mut().unwrap().1.push(item);
        } else {
            groups.push((name, vec![item]));
        }
    }
    groups
}

pub fn nudge(favorites: &mut [Favorite], path: &Path, up: bool) {
    let Some(index) = favorites.iter().position(|favorite| favorite.path == path) else {
        return;
    };
    let group = favorites[index].group.clone();
    let mut mates: Vec<usize> = favorites
        .iter()
        .enumerate()
        .filter(|(_, favorite)| favorite.group == group)
        .map(|(index, _)| index)
        .collect();
    mates.sort_by_key(|&index| (favorites[index].ord, favorites[index].alias.clone()));
    let Some(pos) = mates.iter().position(|&item| item == index) else {
        return;
    };
    let neighbor = if up {
        pos.checked_sub(1)
    } else if pos + 1 < mates.len() {
        Some(pos + 1)
    } else {
        None
    };
    let Some(neighbor) = neighbor else { return };
    let other = mates[neighbor];
    let left = favorites[index].ord;
    let right = favorites[other].ord;
    favorites[index].ord = right;
    favorites[other].ord = left;
    if favorites[index].ord == favorites[other].ord {
        if up {
            favorites[index].ord -= 1;
        } else {
            favorites[index].ord += 1;
        }
    }
}

/// 拖动收藏时携带的数据：被拖的那条收藏的路径。
#[derive(Clone, Debug)]
pub struct FavDrag(pub PathBuf);

/// 把 path 那条收藏挪到 target 前面（after 为真时挪到后面）。
/// 拖到别的分组里的条目上就改成那个分组；目标分组里的顺序号重新从 0 排。
pub fn move_to(favorites: &mut [Favorite], path: &Path, target: &Path, after: bool) {
    if path == target {
        return;
    }
    let Some(from) = favorites.iter().position(|favorite| favorite.path == path) else {
        return;
    };
    let Some(to) = favorites.iter().position(|favorite| favorite.path == target) else {
        return;
    };
    let group = favorites[to].group.clone();
    let mut mates: Vec<usize> = favorites
        .iter()
        .enumerate()
        .filter(|(index, favorite)| *index != from && favorite.group == group)
        .map(|(index, _)| index)
        .collect();
    mates.sort_by_key(|&index| (favorites[index].ord, favorites[index].alias.clone()));
    let Some(pos) = mates.iter().position(|&index| index == to) else {
        return;
    };
    mates.insert(if after { pos + 1 } else { pos }, from);
    favorites[from].group = group;
    for (ord, index) in mates.into_iter().enumerate() {
        favorites[index].ord = ord as i64;
    }
}

pub fn set_group(favorites: &mut [Favorite], path: &Path, group: String) {
    if let Some(favorite) = favorites.iter_mut().find(|favorite| favorite.path == path) {
        favorite.group = group;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{self, Session};
    use std::fs;

    #[test]
    fn favorite_group_order_survives_a_session_reload() {
        let dir = std::env::temp_dir().join(format!("folio-fav-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("session.json");
        let mut session = Session::default();
        session.favorites = vec![
            Favorite {
                alias: "b".to_string(),
                path: "/b".into(),
                group: "工作".to_string(),
                ord: 1,
            },
            Favorite {
                alias: "a".to_string(),
                path: "/a".into(),
                group: "工作".to_string(),
                ord: 0,
            },
            Favorite {
                alias: "c".to_string(),
                path: "/c".into(),
                group: "生活".to_string(),
                ord: 0,
            },
        ];
        config::save_to(&path, &session).unwrap();
        let mut loaded: Session = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        let groups = grouped(&loaded.favorites);
        assert_eq!(groups[0].0, "工作");
        assert_eq!(groups[0].1[0].alias, "a");
        assert_eq!(groups[0].1[1].alias, "b");
        assert_eq!(groups[1].0, "生活");
        nudge(&mut loaded.favorites, Path::new("/a"), false);
        let groups = grouped(&loaded.favorites);
        assert_eq!(groups[0].1[0].alias, "b");
        assert_eq!(groups[0].1[1].alias, "a");
        let _ = fs::remove_dir_all(dir);
    }

    fn fav(alias: &str, group: &str, ord: i64) -> Favorite {
        Favorite { alias: alias.to_string(), path: format!("/{alias}").into(), group: group.to_string(), ord }
    }

    fn aliases(groups: &[(String, Vec<Favorite>)], index: usize) -> Vec<String> {
        groups[index].1.iter().map(|favorite| favorite.alias.clone()).collect()
    }

    #[test]
    fn drag_reorders_within_a_group() {
        let mut favs = vec![fav("a", "工作", 0), fav("b", "工作", 1), fav("c", "工作", 2)];
        move_to(&mut favs, Path::new("/c"), Path::new("/a"), false);
        assert_eq!(aliases(&grouped(&favs), 0), vec!["c", "a", "b"]);
        move_to(&mut favs, Path::new("/c"), Path::new("/b"), true);
        assert_eq!(aliases(&grouped(&favs), 0), vec!["a", "b", "c"]);
        // 拖到自己身上不变。
        move_to(&mut favs, Path::new("/a"), Path::new("/a"), true);
        assert_eq!(aliases(&grouped(&favs), 0), vec!["a", "b", "c"]);
    }

    #[test]
    fn drag_into_another_group_adopts_it() {
        let mut favs = vec![fav("a", "工作", 0), fav("b", "工作", 1), fav("x", "生活", 0)];
        move_to(&mut favs, Path::new("/a"), Path::new("/x"), true);
        let groups = grouped(&favs);
        assert_eq!(aliases(&groups, 0), vec!["b"]);
        assert_eq!(groups[1].0, "生活");
        assert_eq!(aliases(&groups, 1), vec!["x", "a"]);
    }

    #[test]
    fn group_rename_validates_and_renames_all_members() {
        let mut favs = vec![fav("a", "工作", 0), fav("b", "工作", 1), fav("x", "生活", 0), fav("u", "", 0)];
        assert!(validate_group_name(&favs, "工作", "  ").is_err());
        assert!(validate_group_name(&favs, "工作", "工作").is_err());
        assert!(validate_group_name(&favs, "工作", "生活").is_err());
        assert!(validate_group_name(&favs, "工作", UNGROUPED).is_err());
        assert_eq!(validate_group_name(&favs, "工作", " 项目 ").unwrap(), "项目");
        assert_eq!(rename_group(&mut favs, "工作", "项目"), 2);
        let groups = grouped(&favs);
        assert!(groups.iter().any(|(label, items)| label == "项目" && items.len() == 2));
        assert!(groups.iter().all(|(label, _)| label != "工作"));
        // 未分组也能改名成正式分组。
        assert_eq!(validate_group_name(&favs, "", "杂项").unwrap(), "杂项");
        assert_eq!(rename_group(&mut favs, "", "杂项"), 1);
    }
}
