use std::path::{Path, PathBuf};

/// 参数是数组。路径里的空格和分号各自留在一个元素里，不拼成 shell 字符串。
pub fn argv(program: &Path, files: &[PathBuf]) -> Vec<String> {
    let mut args = Vec::with_capacity(files.len() + 1);
    args.push(program.to_string_lossy().into_owned());
    for file in files {
        args.push(file.to_string_lossy().into_owned());
    }
    args
}

pub fn joined_shell(args: &[String]) -> bool {
    args.iter().any(|arg| arg.contains(" && ") || arg.contains(" | "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn script_arguments_stay_an_array() {
        let files = vec![
            PathBuf::from("/tmp/my file.txt"),
            PathBuf::from("/tmp/a;rm.txt"),
        ];
        let args = argv(Path::new("/usr/bin/python3"), &files);
        assert_eq!(args.len(), 3);
        assert_eq!(args[0], "/usr/bin/python3");
        assert_eq!(args[1], "/tmp/my file.txt");
        assert_eq!(args[2], "/tmp/a;rm.txt");
        assert!(!joined_shell(&args));
    }
}
