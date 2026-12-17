//! 用其他应用打开：按 MIME 扫描 .desktop，列出可选程序。
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppEntry {
    pub id: String,
    pub name: String,
    pub exec: String,
    pub desktop_path: PathBuf,
}

/// 用 xdg-mime 查文件类型；失败时按扩展名猜一下。
pub fn mime_for(path: &Path) -> String {
    #[cfg(target_os = "linux")]
    {
        let out = Command::new("xdg-mime")
            .args(["query", "filetype"])
            .arg(path)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output();
        if let Ok(out) = out {
            if out.status.success() {
                let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !text.is_empty() {
                    return text;
                }
            }
        }
    }
    guess_mime(path)
}

fn guess_mime(path: &Path) -> String {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    match ext.as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" => "image/png".into(),
        "pdf" => "application/pdf".into(),
        "txt" | "md" | "rs" | "toml" | "json" | "log" | "csv" => "text/plain".into(),
        "html" | "htm" => "text/html".into(),
        "mp4" | "webm" | "mkv" | "avi" => "video/mp4".into(),
        "mp3" | "ogg" | "flac" | "wav" => "audio/mpeg".into(),
        "zip" | "tar" | "gz" | "7z" | "rar" => "application/zip".into(),
        _ => "application/octet-stream".into(),
    }
}

fn desktop_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(home) = dirs::home_dir() {
        dirs.push(home.join(".local/share/applications"));
    }
    dirs.push(PathBuf::from("/usr/local/share/applications"));
    dirs.push(PathBuf::from("/usr/share/applications"));
    if let Ok(data) = std::env::var("XDG_DATA_DIRS") {
        for part in data.split(':') {
            if part.is_empty() {
                continue;
            }
            dirs.push(PathBuf::from(part).join("applications"));
        }
    }
    dirs
}

fn parse_desktop(path: &Path) -> Option<(String, String, Vec<String>, bool)> {
    let text = fs::read_to_string(path).ok()?;
    let mut name = None;
    let mut exec = None;
    let mut mimes = Vec::new();
    let mut no_display = false;
    let mut hidden = false;
    let mut in_entry = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_entry || line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            match key {
                "Name" if name.is_none() => name = Some(value.to_string()),
                "Name[zh_CN]" | "Name[zh]" => name = Some(value.to_string()),
                "Exec" => exec = Some(value.to_string()),
                "MimeType" => {
                    mimes = value
                        .split(';')
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .collect();
                }
                "NoDisplay" if value.eq_ignore_ascii_case("true") => no_display = true,
                "Hidden" if value.eq_ignore_ascii_case("true") => hidden = true,
                "Type" if value != "Application" => return None,
                _ => {}
            }
        }
    }
    if no_display || hidden {
        return None;
    }
    Some((name?, exec?, mimes, true))
}

fn mime_matches(listed: &[String], wanted: &str) -> bool {
    if listed.iter().any(|m| m == wanted) {
        return true;
    }
    // 通配：image/* 匹配 image/png
    if let Some((major, _)) = wanted.split_once('/') {
        let wild = format!("{major}/*");
        if listed.iter().any(|m| m == &wild) {
            return true;
        }
    }
    false
}

/// 列出能打开该 MIME 的应用；若没有精确匹配，退回声明了 application/octet-stream 的。
pub fn apps_for_mime(mime: &str) -> Vec<AppEntry> {
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut fallback = Vec::new();
    for dir in desktop_dirs() {
        let Ok(rd) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in rd.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("desktop") {
                continue;
            }
            let Some((name, exec, mimes, _)) = parse_desktop(&path) else {
                continue;
            };
            let id = path
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| name.clone());
            if !seen.insert(id.clone()) {
                continue;
            }
            let app = AppEntry {
                id,
                name,
                exec,
                desktop_path: path,
            };
            if mime_matches(&mimes, mime) {
                out.push(app);
            } else if mimes.iter().any(|m| m == "application/octet-stream") {
                fallback.push(app);
            }
        }
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    if out.is_empty() {
        fallback.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        return fallback;
    }
    out
}

/// 把 Exec= 模板换成可运行的 argv。%f/%F/%u/%U 换成路径；丢掉其余字段码。
pub fn expand_exec(exec: &str, path: &Path) -> Vec<String> {
    let path_s = path.to_string_lossy();
    let mut args = Vec::new();
    let mut buf = String::new();
    let mut chars = exec.chars().peekable();
    let mut in_quote: Option<char> = None;
    while let Some(ch) = chars.next() {
        if let Some(q) = in_quote {
            if ch == q {
                in_quote = None;
            } else if ch == '%' {
                if let Some(code) = chars.next() {
                    match code {
                        'f' | 'F' | 'u' | 'U' => buf.push_str(&path_s),
                        '%' => buf.push('%'),
                        _ => {}
                    }
                }
            } else {
                buf.push(ch);
            }
            continue;
        }
        match ch {
            '"' | '\'' => in_quote = Some(ch),
            ' ' | '\t' => {
                if !buf.is_empty() {
                    args.push(std::mem::take(&mut buf));
                }
            }
            '%' => {
                if let Some(code) = chars.next() {
                    match code {
                        'f' | 'F' | 'u' | 'U' => buf.push_str(&path_s),
                        '%' => buf.push('%'),
                        _ => {}
                    }
                }
            }
            _ => buf.push(ch),
        }
    }
    if !buf.is_empty() {
        args.push(buf);
    }
    // 若 Exec 里完全没有路径占位，把路径追加到末尾。
    let has_path = exec.contains("%f")
        || exec.contains("%F")
        || exec.contains("%u")
        || exec.contains("%U");
    if !has_path {
        args.push(path_s.into_owned());
    }
    args
}

pub fn launch(app: &AppEntry, path: &Path) -> Result<(), String> {
    let argv = expand_exec(&app.exec, path);
    if argv.is_empty() {
        return Err("应用没有可执行命令".into());
    }
    let mut cmd = Command::new(&argv[0]);
    if argv.len() > 1 {
        cmd.args(&argv[1..]);
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|err| format!("无法启动 {}：{err}", app.name))
}

pub fn launch_default(path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        Command::new("cmd")
            .args(["/C", "start", "", &path.to_string_lossy()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map(|_| ())
            .map_err(|err| format!("无法打开：{err}"))
    }
    #[cfg(not(windows))]
    {
        Command::new("xdg-open")
            .arg(path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map(|_| ())
            .map_err(|err| format!("无法打开：{err}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn expand_exec_replaces_f() {
        let args = expand_exec("foo --bar %f", Path::new("/tmp/a b.txt"));
        assert_eq!(args, vec!["foo", "--bar", "/tmp/a b.txt"]);
    }

    #[test]
    fn expand_exec_appends_when_no_placeholder() {
        let args = expand_exec("gedit", Path::new("/tmp/x.txt"));
        assert_eq!(args, vec!["gedit", "/tmp/x.txt"]);
    }

    #[test]
    fn expand_exec_handles_quotes() {
        let args = expand_exec(r#"/usr/bin/foo "hello %f""#, Path::new("/t"));
        assert_eq!(args, vec!["/usr/bin/foo", "hello /t"]);
    }

    #[test]
    fn mime_matches_wildcard() {
        assert!(mime_matches(&["image/*".into()], "image/png"));
        assert!(!mime_matches(&["image/*".into()], "text/plain"));
    }

    #[test]
    fn parse_and_list_from_temp_desktop() {
        let dir = std::env::temp_dir().join(format!("folio-openwith-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let desk = dir.join("folio-test-viewer.desktop");
        let mut f = fs::File::create(&desk).unwrap();
        writeln!(
            f,
            "[Desktop Entry]\nType=Application\nName=Folio Test Viewer\nExec=true %f\nMimeType=text/plain;image/png;\n"
        )
        .unwrap();
        // 直接解析
        let parsed = parse_desktop(&desk).unwrap();
        assert_eq!(parsed.0, "Folio Test Viewer");
        assert!(parsed.2.iter().any(|m| m == "text/plain"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn guess_mime_for_pdf() {
        assert_eq!(guess_mime(Path::new("a.PDF")), "application/pdf");
    }
}
