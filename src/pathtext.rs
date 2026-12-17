//! 把用户输入或剪贴板里的一段文字解释成路径：去掉首尾空白和引号，认 `file://` 地址和 `~`。

use std::path::{Path, PathBuf};

pub fn parse(text: &str, home: Option<&Path>) -> Option<PathBuf> {
    let line = text.lines().map(str::trim).find(|line| !line.is_empty())?;
    let line = strip_quotes(line);
    if line.starts_with("file://") {
        return crate::clipuri::decode_uri_list(line).into_iter().next();
    }
    if line == "~" {
        return home.map(Path::to_path_buf);
    }
    if let Some(rest) = line.strip_prefix("~/") {
        return home.map(|home| home.join(rest));
    }
    Some(PathBuf::from(line))
}

fn strip_quotes(line: &str) -> &str {
    for quote in ['"', '\''] {
        if line.len() >= 2 && line.starts_with(quote) && line.ends_with(quote) {
            return &line[1..line.len() - 1];
        }
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn quotes_uris_and_tilde_are_understood() {
        let home = Path::new("/home/me");
        assert_eq!(parse("  /tmp/a b \n", Some(home)), Some(PathBuf::from("/tmp/a b")));
        assert_eq!(parse("\"/tmp/x\"", Some(home)), Some(PathBuf::from("/tmp/x")));
        assert_eq!(parse("'/tmp/y'", Some(home)), Some(PathBuf::from("/tmp/y")));
        assert_eq!(parse("file:///tmp/%E4%B8%AD", Some(home)), Some(PathBuf::from("/tmp/中")));
        assert_eq!(parse("~", Some(home)), Some(PathBuf::from("/home/me")));
        assert_eq!(parse("~/文档", Some(home)), Some(PathBuf::from("/home/me/文档")));
        assert_eq!(parse("\n\n/second\n/third", Some(home)), Some(PathBuf::from("/second")));
        assert_eq!(parse("   ", Some(home)), None);
    }
}
