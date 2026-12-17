use std::fs;
use std::path::{Path, PathBuf};

use crate::model::valid_file_name;

pub fn user_dir() -> PathBuf {
    crate::config::session_path()
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("templates")
}

pub fn list_templates(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let Ok(read) = fs::read_dir(dir) else {
        return found;
    };
    for item in read.flatten() {
        if item.path().is_file() {
            found.push(item.path());
        }
    }
    found.sort();
    found
}

pub fn create_from(template: &Path, dest_dir: &Path, name: &str) -> Result<PathBuf, String> {
    valid_file_name(name)?;
    if !template.is_file() {
        return Err("模板不是文件".to_string());
    }
    let dest = dest_dir.join(name);
    if dest.exists() {
        return Err("已有同名文件，没有覆盖".to_string());
    }
    fs::copy(template, &dest).map_err(|err| format!("无法从模板创建：{err}"))?;
    Ok(dest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn template_create_refuses_to_clobber() {
        let dir = std::env::temp_dir().join(format!("folio-tmpl-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let template = dir.join("letter.txt");
        fs::write(&template, "正文").unwrap();
        let made = create_from(&template, &dir, "新信.txt").unwrap();
        assert_eq!(fs::read_to_string(&made).unwrap(), "正文");
        fs::write(&made, "不要盖掉").unwrap();
        let err = create_from(&template, &dir, "新信.txt").unwrap_err();
        assert!(err.contains("没有覆盖"));
        assert_eq!(fs::read_to_string(&made).unwrap(), "不要盖掉");
        let _ = fs::remove_dir_all(dir);
    }
}
