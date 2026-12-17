//! 帮系统的打开/保存对话框更快到达 Folio 里常用的位置。
//!
//! 只做两件稳妥的事：把收藏写进 GTK 书签（GTK 对话框和多数走 xdg-desktop-portal-gtk 的
//! 对话框会在侧栏里显示），以及复制当前目录让用户在对话框里 Ctrl+L 粘贴。
//! 不去控制别的程序的对话框，Qt、Electron 自带对话框和 Wine 程序未必读这些书签。

use std::fs;
use std::path::{Path, PathBuf};

use crate::clipuri::path_to_uri;

pub fn bookmarks_path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| dirs::home_dir().map(|home| home.join(".config")))?;
    Some(base.join("gtk-3.0").join("bookmarks"))
}

fn line_uri(line: &str) -> &str {
    line.split_once(' ').map_or(line, |(uri, _)| uri).trim()
}

/// 合并书签文本。先去掉以前 Folio 加的（`owned`），用户自己的行原样保留、顺序不变；
/// 再把收藏里还没有的追加到末尾。返回新文本和这次 Folio 拥有的地址。
/// 用户自己已经有的地址不算 Folio 的，以后也不会被删。
pub fn merge(existing: &str, wanted: &[(PathBuf, String)], owned: &[String]) -> (String, Vec<String>) {
    let mut lines: Vec<String> = existing
        .lines()
        .filter(|line| !line.trim().is_empty())
        .filter(|line| !owned.iter().any(|uri| uri == line_uri(line)))
        .map(str::to_string)
        .collect();
    let mut now_owned = Vec::new();
    for (path, label) in wanted {
        let uri = path_to_uri(path);
        if lines.iter().any(|line| line_uri(line) == uri) {
            continue;
        }
        let label = label.replace(['\n', '\r'], " ");
        lines.push(if label.trim().is_empty() { uri.clone() } else { format!("{uri} {}", label.trim()) });
        now_owned.push(uri);
    }
    let mut text = lines.join("\n");
    if !text.is_empty() {
        text.push('\n');
    }
    (text, now_owned)
}

/// 读、合并、原子写回。文件不存在时当作空的。
pub fn sync_file(path: &Path, wanted: &[(PathBuf, String)], owned: &[String]) -> Result<Vec<String>, String> {
    let existing = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(err) => return Err(format!("无法读取 {}：{err}", path.display())),
    };
    let (text, now_owned) = merge(&existing, wanted, owned);
    if text == existing {
        return Ok(now_owned);
    }
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|err| format!("无法创建 {}：{err}", dir.display()))?;
    }
    let tmp = path.with_extension("folio-tmp");
    fs::write(&tmp, text).map_err(|err| format!("无法写入 {}：{err}", tmp.display()))?;
    fs::rename(&tmp, path).map_err(|err| {
        let _ = fs::remove_file(&tmp);
        format!("无法更新 {}：{err}", path.display())
    })?;
    Ok(now_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn merge_keeps_user_lines_and_only_removes_what_folio_added() {
        let user = "file:///home/me/Work 工作\nsftp://nas/ NAS\n";
        let wanted = vec![
            (PathBuf::from("/home/me/Work"), "工作".to_string()),
            (PathBuf::from("/home/me/My Pics"), "图片".to_string()),
        ];
        let (text, owned) = merge(user, &wanted, &[]);
        assert_eq!(owned, vec!["file:///home/me/My%20Pics".to_string()]);
        assert_eq!(text, "file:///home/me/Work 工作\nsftp://nas/ NAS\nfile:///home/me/My%20Pics 图片\n");
        let (again, owned2) = merge(&text, &wanted, &owned);
        assert_eq!(again, text);
        assert_eq!(owned2, owned);
        let (removed, none) = merge(&text, &[], &owned);
        assert_eq!(removed, user);
        assert!(none.is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn sync_file_creates_and_rewrites_atomically() {
        let dir = std::env::temp_dir().join(format!("folio-dialogs-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("gtk-3.0").join("bookmarks");
        let wanted = vec![(PathBuf::from("/tmp"), String::new())];
        let owned = sync_file(&path, &wanted, &[]).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "file:///tmp\n");
        sync_file(&path, &[], &owned).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "");
        assert!(!path.with_extension("folio-tmp").exists());
        let _ = fs::remove_dir_all(dir);
    }
}
