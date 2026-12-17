//! 从系统里找中文字体。Debian/Mint 和 Arch/CachyOS 的路径不一样。
use std::path::{Path, PathBuf};
use std::process::Command;

pub struct FaceFile {
    pub label: &'static str,
    pub family: &'static str,
    pub path: PathBuf,
    pub index: u32,
}

#[derive(Clone, Copy)]
struct Candidate {
    path: &'static str,
    index: u32,
}

/// Noto Sans CJK 的 TTC 里，简体黑体是 2，等宽简体是 7。
const SANS: &[Candidate] = &[
    Candidate { path: "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc", index: 2 },
    Candidate { path: "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc", index: 2 },
    Candidate { path: "/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc", index: 2 },
    Candidate { path: "/usr/share/fonts/noto/NotoSansCJK-Regular.ttc", index: 2 },
    Candidate { path: "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc", index: 2 },
    Candidate { path: "/usr/share/fonts/noto-cjk/NotoSansCJKsc-Regular.otf", index: 0 },
    Candidate { path: "/usr/share/fonts/OTF/NotoSansCJKsc-Regular.otf", index: 0 },
    Candidate { path: "/usr/share/fonts/noto/NotoSansCJKsc-Regular.otf", index: 0 },
    Candidate { path: "/usr/share/fonts/opentype/noto/NotoSansCJKsc-Regular.otf", index: 0 },
    Candidate { path: "/usr/share/fonts/adobe-source-han-sans/SourceHanSansCN-Regular.otf", index: 0 },
    Candidate { path: "/usr/share/fonts/adobe-source-han-sans/SourceHanSansSC-Regular.otf", index: 0 },
    Candidate { path: "/usr/share/fonts/OTF/SourceHanSansCN-Regular.otf", index: 0 },
    Candidate { path: "/usr/share/fonts/OTF/SourceHanSansSC-Regular.otf", index: 0 },
    Candidate { path: "/usr/share/fonts/source-han-sans-cn/SourceHanSansCN-Regular.otf", index: 0 },
];

const SERIF: &[Candidate] = &[
    Candidate { path: "/usr/share/fonts/opentype/noto/NotoSerifCJK-Regular.ttc", index: 2 },
    Candidate { path: "/usr/share/fonts/noto-cjk/NotoSerifCJK-Regular.ttc", index: 2 },
    Candidate { path: "/usr/share/fonts/google-noto-cjk/NotoSerifCJK-Regular.ttc", index: 2 },
    Candidate { path: "/usr/share/fonts/noto/NotoSerifCJK-Regular.ttc", index: 2 },
    Candidate { path: "/usr/share/fonts/truetype/noto/NotoSerifCJK-Regular.ttc", index: 2 },
    Candidate { path: "/usr/share/fonts/noto-cjk/NotoSerifCJKsc-Regular.otf", index: 0 },
    Candidate { path: "/usr/share/fonts/OTF/NotoSerifCJKsc-Regular.otf", index: 0 },
    Candidate { path: "/usr/share/fonts/noto/NotoSerifCJKsc-Regular.otf", index: 0 },
    Candidate { path: "/usr/share/fonts/adobe-source-han-serif/SourceHanSerifCN-Regular.otf", index: 0 },
    Candidate { path: "/usr/share/fonts/adobe-source-han-serif/SourceHanSerifSC-Regular.otf", index: 0 },
    Candidate { path: "/usr/share/fonts/OTF/SourceHanSerifCN-Regular.otf", index: 0 },
    Candidate { path: "/usr/share/fonts/OTF/SourceHanSerifSC-Regular.otf", index: 0 },
];

const MONO: &[Candidate] = &[
    Candidate { path: "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc", index: 7 },
    Candidate { path: "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc", index: 7 },
    Candidate { path: "/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc", index: 7 },
    Candidate { path: "/usr/share/fonts/noto/NotoSansCJK-Regular.ttc", index: 7 },
    Candidate { path: "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc", index: 7 },
    Candidate { path: "/usr/share/fonts/opentype/noto/NotoSansMonoCJK-Regular.ttc", index: 2 },
    Candidate { path: "/usr/share/fonts/noto-cjk/NotoSansMonoCJK-Regular.ttc", index: 2 },
    Candidate { path: "/usr/share/fonts/noto-cjk/NotoSansMonoCJKsc-Regular.otf", index: 0 },
    Candidate { path: "/usr/share/fonts/OTF/NotoSansMonoCJKsc-Regular.otf", index: 0 },
];


#[cfg(windows)]
const WIN_SANS: &[Candidate] = &[
    Candidate { path: r"C:\Windows\Fonts\msyh.ttc", index: 0 },
    Candidate { path: r"C:\Windows\Fonts\msyh.ttf", index: 0 },
    Candidate { path: r"C:\Windows\Fonts\simhei.ttf", index: 0 },
    Candidate { path: r"C:\Windows\Fonts\msyhbd.ttc", index: 0 },
];

#[cfg(windows)]
const WIN_SERIF: &[Candidate] = &[
    Candidate { path: r"C:\Windows\Fonts\simsun.ttc", index: 0 },
    Candidate { path: r"C:\Windows\Fonts\simsun.ttf", index: 0 },
    Candidate { path: r"C:\Windows\Fonts\simkai.ttf", index: 0 },
];

#[cfg(windows)]
const WIN_MONO: &[Candidate] = &[
    Candidate { path: r"C:\Windows\Fonts\msyh.ttc", index: 0 },
    Candidate { path: r"C:\Windows\Fonts\simsun.ttc", index: 0 },
];

const FALLBACK: &[Candidate] = &[
    Candidate { path: "/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf", index: 0 },
    Candidate { path: "/usr/share/fonts/truetype/droid/DroidSansFallback.ttf", index: 0 },
    Candidate { path: "/usr/share/fonts/droid/DroidSansFallbackFull.ttf", index: 0 },
    Candidate { path: "/usr/share/fonts/wenquanyi/wqy-microhei/wqy-microhei.ttc", index: 0 },
    Candidate { path: "/usr/share/fonts/wenquanyi/wqy-zenhei/wqy-zenhei.ttc", index: 0 },
    Candidate { path: "/usr/share/fonts/TTF/wqy-microhei.ttc", index: 0 },
    Candidate { path: "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc", index: 0 },
    Candidate { path: "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc", index: 0 },
    Candidate { path: "/usr/share/fonts/wqy-microhei/wqy-microhei.ttc", index: 0 },
    Candidate { path: "/usr/share/fonts/wqy-zenhei/wqy-zenhei.ttc", index: 0 },
];

const FC_SANS: &[&str] = &[
    "Noto Sans CJK SC:style=Regular",
    "Source Han Sans SC:style=Regular",
    "Source Han Sans CN:style=Regular",
    "sans-serif:lang=zh-CN",
];
const FC_SERIF: &[&str] = &[
    "Noto Serif CJK SC:style=Regular",
    "Source Han Serif SC:style=Regular",
    "serif:lang=zh-CN",
];
const FC_MONO: &[&str] = &[
    "Noto Sans Mono CJK SC:style=Regular",
    "monospace:lang=zh-CN",
];

pub fn discover() -> Vec<FaceFile> {
    let mut loaded = Vec::new();
    #[cfg(windows)]
    {
        if let Some(face) = pick("黑体", "folio-sans", WIN_SANS, &[]) {
            loaded.push(face);
        }
        if let Some(face) = pick("宋体", "folio-serif", WIN_SERIF, &[]) {
            loaded.push(face);
        }
        if let Some(face) = pick("等宽", "folio-mono", WIN_MONO, &[]) {
            loaded.push(face);
        }
        if !loaded.is_empty() {
            return loaded;
        }
    }
    if let Some(face) = pick("黑体", "folio-sans", SANS, FC_SANS) {
        loaded.push(face);
    }
    if let Some(face) = pick("宋体", "folio-serif", SERIF, FC_SERIF) {
        loaded.push(face);
    }
    if let Some(face) = pick("等宽", "folio-mono", MONO, FC_MONO) {
        loaded.push(face);
    }
    if loaded.is_empty() {
        if let Some(face) = pick("黑体", "folio-sans", FALLBACK, &[":lang=zh-CN"]) {
            loaded.push(face);
        }
    }
    loaded
}

fn pick(label: &'static str, family: &'static str, cands: &[Candidate], patterns: &[&str]) -> Option<FaceFile> {
    if let Some(c) = first_existing(cands) {
        return Some(FaceFile {
            label,
            family,
            path: PathBuf::from(c.path),
            index: c.index,
        });
    }
    for pat in patterns {
        if let Some((path, index)) = fontconfig_match(pat) {
            return Some(FaceFile { label, family, path, index });
        }
    }
    None
}

fn first_existing(cands: &[Candidate]) -> Option<Candidate> {
    cands.iter().copied().find(|c| Path::new(c.path).is_file())
}

fn fontconfig_match(pattern: &str) -> Option<(PathBuf, u32)> {
    // 用 fc-list 而不是 fc-match：后者在找不到目标字体时仍会返回默认英文字体。
    let output = Command::new("fc-list")
        .args(["-f", "%{file}\n%{index}\n", pattern])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let (path, index) = parse_fc_list(&String::from_utf8_lossy(&output.stdout))?;
    path.is_file().then_some((path, index))
}

/// 解析 `fc-list -f '%{file}\n%{index}\n'` 的输出，取第一款。
pub fn parse_fc_list(stdout: &str) -> Option<(PathBuf, u32)> {
    let mut lines = stdout.lines().map(str::trim).filter(|l| !l.is_empty());
    let file = lines.next()?;
    if file.is_empty() || file == "(null)" {
        return None;
    }
    let path = PathBuf::from(file);
    if !path.is_absolute() {
        return None;
    }
    let index = lines
        .next()
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(0);
    Some((path, index))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn debian_and_arch_paths_are_listed() {
        let sans: Vec<_> = SANS.iter().map(|c| c.path).collect();
        assert!(sans.contains(&"/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc"));
        assert!(sans.contains(&"/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc"));
        let mono = MONO.iter().find(|c| c.path.contains("NotoSansCJK-Regular.ttc") && c.path.contains("noto-cjk"));
        assert_eq!(mono.map(|c| c.index), Some(7));
    }

    #[test]
    fn first_existing_picks_the_first_real_file() {
        let dir = std::env::temp_dir().join(format!("folio-font-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let a = dir.join("missing.ttc");
        let b = dir.join("found.otf");
        fs::write(&b, b"x").unwrap();
        let a_s = a.to_str().unwrap().to_string();
        let b_s = b.to_str().unwrap().to_string();
        // Candidate 的 path 是 'static，测试里改用 is_file 逻辑直接验证函数行为：
        let cands = [
            Candidate { path: Box::leak(a_s.into_boxed_str()), index: 2 },
            Candidate { path: Box::leak(b_s.into_boxed_str()), index: 0 },
        ];
        let got = first_existing(&cands).unwrap();
        assert_eq!(got.path, cands[1].path);
        assert_eq!(got.index, 0);
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn parse_fc_list_reads_file_and_index() {
        let parsed = parse_fc_list("/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc\n2\n").unwrap();
        assert_eq!(parsed.0, PathBuf::from("/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc"));
        assert_eq!(parsed.1, 2);
        assert!(parse_fc_list("").is_none());
        assert!(parse_fc_list("NotoSansCJK-Regular.ttc\n0\n").is_none());
        assert_eq!(
            parse_fc_list("/usr/share/fonts/OTF/NotoSansCJKsc-Regular.otf\n").unwrap().1,
            0
        );
    }
}
