use std::fs;
use std::path::{Path, PathBuf};

use crate::model::valid_file_name;

pub fn create_note(dir: &Path, title: &str, body: &str) -> Result<PathBuf, String> {
    let name = if title.ends_with(".2do") || title.ends_with(".2dx") {
        title.to_string()
    } else {
        format!("{title}.2do")
    };
    valid_file_name(&name)?;
    let path = dir.join(&name);
    if path.exists() {
        return Err("已有同名笔记".to_string());
    }
    fs::write(&path, body).map_err(|err| format!("无法写下笔记：{err}"))?;
    Ok(path)
}

/// 勾选完成时在 `.2do` 和 `.2dx` 之间改名，正文不动。
pub fn toggle_done(path: &Path) -> Result<PathBuf, String> {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .ok_or_else(|| "笔记没有名字".to_string())?;
    let next = if let Some(stem) = name.strip_suffix(".2do") {
        format!("{stem}.2dx")
    } else if let Some(stem) = name.strip_suffix(".2dx") {
        format!("{stem}.2do")
    } else {
        return Err("这不是笔记文件".to_string());
    };
    let dest = path.with_file_name(&next);
    if dest.exists() {
        return Err("目标笔记已经存在".to_string());
    }
    let body = fs::read(path).map_err(|err| format!("无法读取笔记：{err}"))?;
    fs::rename(path, &dest).map_err(|err| format!("无法切换笔记状态：{err}"))?;
    let kept = fs::read(&dest).map_err(|err| format!("无法读回笔记：{err}"))?;
    if kept != body {
        return Err("笔记正文变了".to_string());
    }
    Ok(dest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggling_a_note_keeps_the_text_and_switches_extension() {
        let dir = std::env::temp_dir().join(format!("folio-note-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = create_note(&dir, "买菜", "牛奶\n面包").unwrap();
        assert!(path.ends_with("买菜.2do"));
        let done = toggle_done(&path).unwrap();
        assert!(done.ends_with("买菜.2dx"));
        assert!(!path.exists());
        assert_eq!(fs::read_to_string(&done).unwrap(), "牛奶\n面包");
        let again = toggle_done(&done).unwrap();
        assert!(again.ends_with("买菜.2do"));
        assert_eq!(fs::read_to_string(&again).unwrap(), "牛奶\n面包");
        let _ = fs::remove_dir_all(dir);
    }
}
