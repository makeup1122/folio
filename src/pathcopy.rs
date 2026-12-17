use std::path::PathBuf;

#[derive(Clone, Copy, Debug)]
pub enum Format {
    Plain,
    Uri,
    Shell,
}

pub fn format(paths: &[PathBuf], style: Format) -> Result<String, &'static str> {
    paths
        .iter()
        .map(|path| match style {
            Format::Uri => Ok(crate::clipuri::path_to_uri(path)),
            Format::Plain | Format::Shell => {
                let text = path.to_str().ok_or("路径含非 UTF-8 字节，请使用文件 URI")?;
                Ok(if matches!(style, Format::Shell) {
                    format!("'{}'", text.replace('\'', "'\"'\"'"))
                } else {
                    text.to_owned()
                })
            }
        })
        .collect::<Result<Vec<_>, _>>()
        .map(|parts| {
            parts.join(if matches!(style, Format::Shell) {
                " "
            } else {
                "\n"
            })
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(unix)]
    use std::os::unix::ffi::OsStringExt;

    #[cfg(unix)]
    #[test]
    fn shell_arguments_keep_quotes_newlines_and_metacharacters() {
        let paths = vec![
            PathBuf::from("/tmp/a 'quoted'\n$(touch nope);"),
            PathBuf::from("/tmp/中文"),
        ];
        let script = format!("printf '%s\\0' {}", format(&paths, Format::Shell).unwrap());
        let output = std::process::Command::new("sh")
            .arg("-c")
            .arg(script)
            .output()
            .unwrap();
        assert!(output.status.success());
        assert_eq!(
            output.stdout,
            b"/tmp/a 'quoted'\n$(touch nope);\0/tmp/\xe4\xb8\xad\xe6\x96\x87\0"
        );
    }

    #[cfg(unix)]
    #[test]
    fn invalid_utf8_requires_lossless_uri() {
        let paths = vec![PathBuf::from(std::ffi::OsString::from_vec(
            b"/tmp/\xff a".to_vec(),
        ))];
        assert!(format(&paths, Format::Plain).is_err());
        assert!(format(&paths, Format::Shell).is_err());
        assert_eq!(format(&paths, Format::Uri).unwrap(), "file:///tmp/%FF%20a");
    }


    #[test]
    fn plain_paths_join_with_newlines() {
        let paths = vec![PathBuf::from("/tmp/a"), PathBuf::from("/tmp/b")];
        assert_eq!(format(&paths, Format::Plain).unwrap(), "/tmp/a
/tmp/b");
    }
}

