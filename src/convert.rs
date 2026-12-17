use std::fs;
use std::path::Path;
use std::process::Command;

use crate::model::valid_file_name;

/// 外部程序的参数是源文件和目标文件。程序不存在或目标已存在时返回错误，不覆盖。
pub fn convert_image(tool: Option<&Path>, src: &Path, dest: &Path) -> Result<(), String> {
    if !src.is_file() {
        return Err("源文件不存在".to_string());
    }
    if dest.exists() {
        return Err("目标已存在，没有覆盖".to_string());
    }
    let Some(parent) = dest.parent() else {
        return Err("目标路径无效".to_string());
    };
    if !parent.is_dir() {
        return Err("目标目录不存在".to_string());
    }
    let Some(name) = dest.file_name().and_then(|name| name.to_str()) else {
        return Err("目标名字无效".to_string());
    };
    valid_file_name(name)?;
    let Some(tool) = tool.filter(|path| path.is_file()) else {
        return Err("没有可用的图片转换程序".to_string());
    };
    let status = Command::new(tool)
        .arg(src)
        .arg(dest)
        .status()
        .map_err(|err| format!("无法运行图片转换程序：{err}"))?;
    if !status.success() {
        let _ = fs::remove_file(dest);
        return Err(format!(
            "图片转换程序退出码 {}",
            status.code().unwrap_or(-1)
        ));
    }
    if !dest.is_file() {
        return Err("转换程序没有写出目标文件".to_string());
    }
    Ok(())
}

pub fn dest_name(src_name: &str, ext: &str) -> Result<String, String> {
    let ext = ext.trim().trim_start_matches('.');
    if ext.is_empty() || ext.contains('/') || ext.contains('.') {
        return Err("扩展名无效".to_string());
    }
    let stem = Path::new(src_name)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or(src_name);
    let name = format!("{stem}.{ext}");
    valid_file_name(&name)?;
    Ok(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

    #[cfg(unix)]
    #[test]
    fn missing_converter_and_existing_dest_do_not_clobber() {
        let dir = std::env::temp_dir().join(format!("folio-convert-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let src = dir.join("photo.png");
        let dest = dir.join("photo.jpg");
        fs::write(&src, b"png").unwrap();
        fs::write(&dest, b"keep").unwrap();
        let err = convert_image(None, &src, &dir.join("photo.webp")).unwrap_err();
        assert!(err.contains("没有可用的图片转换程序"));
        assert!(!dir.join("photo.webp").exists());
        let tool = dir.join("convert-tool");
        fs::write(&tool, "#!/bin/sh\ncp \"$1\" \"$2\"\n").unwrap();
        let mut perm = fs::metadata(&tool).unwrap().permissions();
        perm.set_mode(0o755);
        fs::set_permissions(&tool, perm).unwrap();
        let err = convert_image(Some(&tool), &src, &dest).unwrap_err();
        assert!(err.contains("没有覆盖"));
        assert_eq!(fs::read(&dest).unwrap(), b"keep");
        let fresh = dir.join("photo.webp");
        convert_image(Some(&tool), &src, &fresh).unwrap();
        assert_eq!(fs::read(&fresh).unwrap(), b"png");
        assert_eq!(dest_name("photo.png", "jpg").unwrap(), "photo.jpg");
        let _ = fs::remove_dir_all(dir);
    }
}
