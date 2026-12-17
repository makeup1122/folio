use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub const COLORS: &[&str] = &["红", "橙", "黄", "绿", "蓝", "紫"];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tag {
    pub path: PathBuf,
    pub color: String,
}

pub fn set_tag(tags: &mut Vec<Tag>, path: PathBuf, color: &str) -> Result<(), String> {
    if !COLORS.contains(&color) {
        return Err("没有这种颜色".to_string());
    }
    if let Some(existing) = tags.iter_mut().find(|tag| tag.path == path) {
        existing.color = color.to_string();
    } else {
        tags.push(Tag {
            path,
            color: color.to_string(),
        });
    }
    Ok(())
}

pub fn clear_tag(tags: &mut Vec<Tag>, path: &Path) {
    tags.retain(|tag| tag.path != path);
}

pub fn color_of(tags: &[Tag], path: &Path) -> Option<String> {
    tags.iter()
        .find(|tag| tag.path == path)
        .map(|tag| tag.color.clone())
}

pub fn rgb(color: &str) -> Option<(u8, u8, u8)> {
    match color {
        "红" => Some((214, 72, 72)),
        "橙" => Some((214, 132, 48)),
        "黄" => Some((214, 186, 64)),
        "绿" => Some((72, 168, 96)),
        "蓝" => Some((64, 132, 214)),
        "紫" => Some((150, 96, 204)),
        _ => None,
    }
}

pub fn files_with(tags: &[Tag], color: &str) -> Vec<PathBuf> {
    tags.iter()
        .filter(|tag| tag.color == color)
        .map(|tag| tag.path.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_tags_are_not_age_or_size() {
        let mut tags = Vec::new();
        let path = PathBuf::from("/tmp/folio-tag-demo");
        set_tag(&mut tags, path.clone(), "蓝").unwrap();
        assert_eq!(color_of(&tags, &path).as_deref(), Some("蓝"));
        assert_eq!(files_with(&tags, "蓝"), vec![path.clone()]);
        assert!(files_with(&tags, "红").is_empty());
        assert!(set_tag(&mut tags, path.clone(), "体积").is_err());
        assert_ne!(color_of(&tags, &path).as_deref(), Some("体积"));
        clear_tag(&mut tags, &path);
        assert!(color_of(&tags, &path).is_none());
    }
}
