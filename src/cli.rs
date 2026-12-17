//! 命令行参数：`folio [-b1|-b2] [--newtab] [--reset-window] [路径]`。
//! 每次运行是一个新进程（新窗口），不去找已经开着的 Folio。

use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Args {
    /// 0 是左栏，1 是右栏；没给就用会话里的当前栏。
    pub pane: Option<usize>,
    pub new_tab: bool,
    pub path: Option<PathBuf>,
    pub reset_window: bool,
    pub help: bool,
    pub version: bool,
}

pub const USAGE: &str = "用法：folio [选项] [路径]

  路径              打开这个文件夹；给的是文件就打开它所在的文件夹并选中它
  -b1, --left       在左栏打开
  -b2, --right      在右栏打开
  -newtab, --newtab 开在新标签里，不替换当前标签
  --reset-window    把窗口移回主屏中央（窗口留在断开的显示器上时用）
  -V, --version     显示版本号
  -h, --help        显示这段说明
";

pub fn parse<I: IntoIterator<Item = String>>(args: I, cwd: &Path) -> Result<Args, String> {
    let mut out = Args::default();
    let mut only_paths = false;
    for arg in args {
        if !only_paths {
            match arg.as_str() {
                "-b1" | "--left" => {
                    out.pane = Some(0);
                    continue;
                }
                "-b2" | "--right" => {
                    out.pane = Some(1);
                    continue;
                }
                "-newtab" | "--newtab" | "--new-tab" => {
                    out.new_tab = true;
                    continue;
                }
                "--reset-window" | "-resetwindow" => {
                    out.reset_window = true;
                    continue;
                }
                "-V" | "--version" | "-version" => {
                    out.version = true;
                    continue;
                }
                "-h" | "--help" => {
                    out.help = true;
                    continue;
                }
                "--" => {
                    only_paths = true;
                    continue;
                }
                other if other.starts_with('-') && other.len() > 1 => {
                    return Err(format!("不认识的选项：{other}\n\n{USAGE}"));
                }
                _ => {}
            }
        }
        if out.path.is_some() {
            return Err(format!("只能给一个路径\n\n{USAGE}"));
        }
        let path = crate::pathtext::parse(&arg, dirs::home_dir().as_deref()).unwrap_or_else(|| PathBuf::from(&arg));
        out.path = Some(if path.is_absolute() { path } else { cwd.join(path) });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(args: &[&str]) -> Result<Args, String> {
        parse(args.iter().map(|s| s.to_string()), Path::new("/work"))
    }

    #[test]
    fn browser_and_newtab_flags_combine_with_a_path() {
        let args = run(&["-b2", "-newtab", "src"]).unwrap();
        assert_eq!(args.pane, Some(1));
        assert!(args.new_tab);
        assert_eq!(args.path, Some(PathBuf::from("/work/src")));
        let args = run(&["--left", "/etc/hosts"]).unwrap();
        assert_eq!(args.pane, Some(0));
        assert!(!args.new_tab);
        assert_eq!(args.path, Some(PathBuf::from("/etc/hosts")));
        assert_eq!(run(&[]).unwrap(), Args::default());
        assert!(run(&["--reset-window"]).unwrap().reset_window);
        assert!(run(&["-h"]).unwrap().help);
        assert!(run(&["-V"]).unwrap().version);
        assert!(run(&["--version"]).unwrap().version);
        assert!(USAGE.contains("--version"));
        assert_eq!(run(&["--", "-odd"]).unwrap().path, Some(PathBuf::from("/work/-odd")));
        assert!(run(&["--bogus"]).unwrap_err().contains("不认识"));
        assert!(run(&["/a", "/b"]).unwrap_err().contains("一个路径"));
    }
}
