//! 路径与 `file://` URI、复制/剪切意图文本的编解码。Linux 保留非 UTF-8 路径字节；Windows 按 UTF-8 处理。

use std::path::{Path, PathBuf};

/// 系统剪贴板里的复制或剪切意图，以及对应路径。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Transfer {
    pub cut: bool,
    pub paths: Vec<PathBuf>,
}

pub fn encode_transfer(cut: bool, paths: &[PathBuf]) -> String {
    let mut out = String::new();
    out.push_str(if cut { "cut\n" } else { "copy\n" });
    out.push_str(&encode_uri_list(paths));
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out
}

pub fn decode_transfer(text: &str) -> Transfer {
    let mut lines = text.lines().filter(|line| !line.is_empty() && !line.starts_with('#'));
    let first = lines.next().unwrap_or("");
    let (cut, rest_first) = match first {
        "cut" => (true, None),
        "copy" => (false, None),
        other => (false, Some(other)),
    };
    let mut paths = Vec::new();
    if let Some(line) = rest_first {
        if let Some(path) = uri_to_path(line) {
            paths.push(path);
        }
    }
    for line in lines {
        if let Some(path) = uri_to_path(line) {
            paths.push(path);
        }
    }
    Transfer { cut, paths }
}

/// `text/uri-list`：每条路径一行 `file://` URI，用 CRLF 分隔。
pub fn encode_uri_list(paths: &[PathBuf]) -> String {
    let mut out = String::new();
    for path in paths {
        out.push_str(&path_to_uri(path));
        out.push_str("\r\n");
    }
    out
}

pub fn decode_uri_list(text: &str) -> Vec<PathBuf> {
    text.lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .filter_map(uri_to_path)
        .collect()
}

pub fn path_to_uri(path: &Path) -> String {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        let mut uri = String::from("file://");
        for &byte in path.as_os_str().as_bytes() {
            push_uri_byte(&mut uri, byte);
        }
        uri
    }
    #[cfg(not(unix))]
    {
        // Windows：`C:\foo` → `file:///C:/foo`
        let text = path.to_string_lossy().replace('\\', "/");
        let mut uri = String::from("file:///");
        for byte in text.as_bytes() {
            push_uri_byte(&mut uri, *byte);
        }
        uri
    }
}

fn push_uri_byte(uri: &mut String, byte: u8) {
    if is_unreserved(byte) {
        uri.push(byte as char);
    } else {
        uri.push_str(&format!("%{byte:02X}"));
    }
}

fn uri_to_path(line: &str) -> Option<PathBuf> {
    let rest = line
        .strip_prefix("file://")
        .or_else(|| line.strip_prefix("file:"))?;
    let rest = rest.strip_prefix("localhost").unwrap_or(rest);

    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt;
        if !rest.starts_with('/') {
            return None;
        }
        let bytes = percent_decode(rest.as_bytes())?;
        Some(PathBuf::from(std::ffi::OsString::from_vec(bytes)))
    }
    #[cfg(not(unix))]
    {
        let decoded = percent_decode_string(rest)?;
        // `/C:/Users/x` → `C:\\Users\\x`；`//server/share` → `\\\\server\\share`
        if let Some(drive) = decoded.strip_prefix('/') {
            if drive.len() >= 2 && drive.as_bytes().get(1) == Some(&b':') {
                return Some(PathBuf::from(drive.replace('/', "\\")));
            }
            if drive.starts_with('/') {
                return Some(PathBuf::from(format!("\\\\{}", drive.trim_start_matches('/').replace('/', "\\"))));
            }
        }
        if decoded.len() >= 2 && decoded.as_bytes().get(1) == Some(&b':') {
            return Some(PathBuf::from(decoded.replace('/', "\\")));
        }
        None
    }
}

fn percent_decode(input: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(input.len());
    let mut index = 0;
    while index < input.len() {
        if input[index] == b'%' {
            if index + 2 >= input.len() {
                return None;
            }
            let hex = std::str::from_utf8(&input[index + 1..index + 3]).ok()?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            index += 3;
        } else {
            out.push(input[index]);
            index += 1;
        }
    }
    Some(out)
}

#[cfg(not(unix))]
fn percent_decode_string(input: &str) -> Option<String> {
    let bytes = percent_decode(input.as_bytes())?;
    String::from_utf8(bytes).ok()
}

fn is_unreserved(byte: u8) -> bool {
    matches!(
        byte,
        b'A'..=b'Z'
            | b'a'..=b'z'
            | b'0'..=b'9'
            | b'-'
            | b'.'
            | b'_'
            | b'~'
            | b'/'
            | b':'
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn uri_list_round_trip_keeps_real_paths() {
        let dir = std::env::temp_dir().join(format!("folio-uri-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("a file.txt");
        fs::write(&file, b"folio").unwrap();
        let listed = encode_uri_list(&[file.clone()]);
        let back = decode_uri_list(&listed);
        assert_eq!(back, vec![file.clone()]);
        assert_eq!(fs::read(&back[0]).unwrap(), b"folio");
        let transfer = encode_transfer(true, &[file.clone()]);
        let parsed = decode_transfer(&transfer);
        assert!(parsed.cut);
        assert_eq!(parsed.paths, vec![file]);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn uri_list_escapes_spaces_and_non_ascii_and_keeps_multiple_files() {
        let a = PathBuf::from(if cfg!(windows) { "C:\\临时\\a b.txt" } else { "/临时/a b.txt" });
        let b = PathBuf::from(if cfg!(windows) { "D:\\b.txt" } else { "/b.txt" });
        let text = encode_uri_list(&[a.clone(), b.clone()]);
        assert!(text.contains("%20"));
        assert!(text.contains("\r\n"));
        assert_eq!(decode_uri_list(&text), vec![a, b]);
    }
}
