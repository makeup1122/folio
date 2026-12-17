use std::path::Path;
use std::process::Command;

/// 只运行用户配置的外部命令。没配置或文件不存在时返回错误，不创建结果。
pub fn download(command: Option<&Path>, url: &str, dest_dir: &Path) -> Result<(), String> {
    if url.is_empty() || !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err("只接受 http 或 https 链接".to_string());
    }
    let Some(command) = command.filter(|path| path.is_file()) else {
        return Err("没有配置视频下载命令".to_string());
    };
    if !dest_dir.is_dir() {
        return Err("下载目录不存在".to_string());
    }
    let status = Command::new(command)
        .arg(url)
        .arg(dest_dir)
        .status()
        .map_err(|err| format!("无法运行下载命令：{err}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("下载命令退出码 {}", status.code().unwrap_or(-1)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn missing_downloader_is_an_error() {
        let dir = std::env::temp_dir().join(format!("folio-dl-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let err = download(None, "https://example.com/v", &dir).unwrap_err();
        assert!(err.contains("没有配置视频下载命令"));
        assert!(download(Some(Path::new("/no/such/folio-ytdlp")), "https://example.com/v", &dir)
            .unwrap_err()
            .contains("没有配置"));
        assert!(dir.read_dir().unwrap().next().is_none());
        let _ = fs::remove_dir_all(dir);
    }
}
