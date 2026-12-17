//! 文件类型图标：按扩展名（不分大小写）分成几类，每类一个颜色的文档形图标，
//! 上面写短标签（PDF / XLS / DOC / TXT / MD…）或画一个小图形（图片、音乐、视频…）。
//! 全部现画，不依赖系统图标主题。

use eframe::egui::{pos2, vec2, Color32, FontId, Painter, Rect, Shape, Stroke};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileKind {
    Pdf,
    Sheet,
    Doc,
    Slides,
    Text,
    Markdown,
    Image,
    Audio,
    Video,
    Archive,
    Code,
    Exec,
    DiskImage,
    Font,
    App,
    /// 认不出来：画原来的线条文档图标。
    Generic,
}

#[cfg(test)]
pub const ALL: [FileKind; 16] = [
    FileKind::Pdf,
    FileKind::Sheet,
    FileKind::Doc,
    FileKind::Slides,
    FileKind::Text,
    FileKind::Markdown,
    FileKind::Image,
    FileKind::Audio,
    FileKind::Video,
    FileKind::Archive,
    FileKind::Code,
    FileKind::Exec,
    FileKind::DiskImage,
    FileKind::Font,
    FileKind::App,
    FileKind::Generic,
];

/// 按文件名分类。`mode` 是 st_mode：没有扩展名但有可执行位的算「可执行」。
pub fn kind_of(name: &str, mode: Option<u32>) -> FileKind {
    let lower = name.to_lowercase();
    // 多段扩展名先认。
    for (suffix, kind) in [
        (".tar.gz", FileKind::Archive),
        (".tar.xz", FileKind::Archive),
        (".tar.bz2", FileKind::Archive),
        (".tar.zst", FileKind::Archive),
    ] {
        if lower.ends_with(suffix) {
            return kind;
        }
    }
    let ext = match lower.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() => ext,
        _ => "",
    };
    let by_ext = match ext {
        "pdf" => FileKind::Pdf,
        "xls" | "xlsx" | "xlsm" | "csv" | "tsv" | "ods" | "numbers" | "et" => FileKind::Sheet,
        "doc" | "docx" | "odt" | "rtf" | "pages" | "wps" => FileKind::Doc,
        "ppt" | "pptx" | "odp" | "key" | "dps" => FileKind::Slides,
        "txt" | "log" | "text" | "nfo" => FileKind::Text,
        "md" | "markdown" | "mdx" | "rst" | "org" => FileKind::Markdown,
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" | "ico" | "tif" | "tiff" | "heic"
        | "heif" | "avif" | "raw" | "cr2" | "nef" | "psd" | "xcf" | "kra" => FileKind::Image,
        "mp3" | "flac" | "wav" | "ogg" | "oga" | "opus" | "m4a" | "aac" | "wma" | "aiff" | "ape"
        | "mid" | "midi" => FileKind::Audio,
        "mp4" | "mkv" | "webm" | "avi" | "mov" | "wmv" | "flv" | "m4v" | "mpg" | "mpeg" | "m2ts"
        | "3gp" | "ogv" => FileKind::Video,
        "zip" | "rar" | "7z" | "tar" | "gz" | "tgz" | "xz" | "bz2" | "zst" | "lz" | "lzma" | "z"
        | "cab" | "deb" | "rpm" | "jar" | "apk" | "whl" | "crate" => FileKind::Archive,
        "rs" | "py" | "js" | "ts" | "mjs" | "cjs" | "jsx" | "tsx" | "c" | "h" | "cc" | "cpp" | "cxx"
        | "hpp" | "go" | "java" | "kt" | "kts" | "swift" | "rb" | "php" | "pl" | "lua" | "cs"
        | "scala" | "dart" | "zig" | "nim" | "hs" | "ml" | "ex" | "exs" | "erl" | "clj" | "r"
        | "sql" | "sh" | "bash" | "zsh" | "fish" | "ps1" | "json" | "jsonc" | "toml" | "yaml"
        | "yml" | "xml" | "ini" | "cfg" | "conf" | "html" | "htm" | "css" | "scss" | "sass"
        | "less" | "vue" | "svelte" | "lock" | "cmake" | "mk" | "gradle" | "proto" | "graphql"
        | "ipynb" | "diff" | "patch" => FileKind::Code,
        "exe" | "msi" | "bat" | "cmd" | "com" | "bin" | "run" | "appimage" | "out" | "elf"
        | "so" | "dll" | "dylib" => FileKind::Exec,
        "iso" | "img" | "dmg" | "qcow2" | "vdi" | "vmdk" | "vhd" | "vhdx" | "toast" => {
            FileKind::DiskImage
        }
        "ttf" | "otf" | "woff" | "woff2" | "ttc" | "pfb" => FileKind::Font,
        "desktop" | "flatpakref" | "snap" | "app" => FileKind::App,
        _ => FileKind::Generic,
    };
    if by_ext != FileKind::Generic {
        return by_ext;
    }
    // 常见的无扩展名文本文件。
    if matches!(
        lower.as_str(),
        "makefile" | "dockerfile" | "justfile" | "cmakelists.txt" | "gemfile" | "rakefile"
    ) {
        return FileKind::Code;
    }
    if matches!(lower.as_str(), "readme" | "license" | "copying" | "authors" | "changelog" | "todo") {
        return FileKind::Text;
    }
    if ext.is_empty() && mode.is_some_and(|mode| mode & 0o170000 == 0o100000 && mode & 0o111 != 0) {
        return FileKind::Exec;
    }
    FileKind::Generic
}

impl FileKind {
    /// 图标上写的字；`None` 表示画图形。
    pub fn tag(self) -> Option<&'static str> {
        match self {
            FileKind::Pdf => Some("PDF"),
            FileKind::Sheet => Some("XLS"),
            FileKind::Doc => Some("DOC"),
            FileKind::Slides => Some("PPT"),
            FileKind::Text => Some("TXT"),
            FileKind::Markdown => Some("MD"),
            FileKind::Font => Some("Aa"),
            _ => None,
        }
    }

    /// 每类一个颜色：深色和浅色主题都够鲜明，白字压得住。
    pub fn color(self) -> Color32 {
        match self {
            FileKind::Pdf => Color32::from_rgb(0xE0, 0x3E, 0x36),
            FileKind::Sheet => Color32::from_rgb(0x1F, 0x9D, 0x55),
            FileKind::Doc => Color32::from_rgb(0x2B, 0x6C, 0xE0),
            FileKind::Slides => Color32::from_rgb(0xE8, 0x6A, 0x1F),
            FileKind::Text => Color32::from_rgb(0x7A, 0x86, 0x96),
            FileKind::Markdown => Color32::from_rgb(0x4B, 0x5B, 0x78),
            FileKind::Image => Color32::from_rgb(0xD9, 0x3F, 0x8E),
            FileKind::Audio => Color32::from_rgb(0x9B, 0x4D, 0xE0),
            FileKind::Video => Color32::from_rgb(0x6A, 0x4C, 0xF0),
            FileKind::Archive => Color32::from_rgb(0xC9, 0x8A, 0x12),
            FileKind::Code => Color32::from_rgb(0x12, 0x9C, 0xA8),
            FileKind::Exec => Color32::from_rgb(0x3D, 0x9A, 0x2E),
            FileKind::DiskImage => Color32::from_rgb(0x5E, 0x6E, 0x8A),
            FileKind::Font => Color32::from_rgb(0xB0, 0x3A, 0x5B),
            FileKind::App => Color32::from_rgb(0x2F, 0x8F, 0xD8),
            FileKind::Generic => Color32::GRAY,
        }
    }
}

/// 文档形状的几个关键点（单位正方形里），折角在右上。
const BODY: [(f32, f32); 5] = [(0.18, 0.06), (0.6, 0.06), (0.84, 0.3), (0.84, 0.94), (0.18, 0.94)];

/// 画一个文件类型图标。`Generic` 交回给调用方画原来的线条图标（返回 false）。
pub fn paint(painter: &Painter, rect: Rect, kind: FileKind) -> bool {
    if kind == FileKind::Generic {
        return false;
    }
    for shape in shapes(rect, kind) {
        painter.add(shape);
    }
    if let Some(tag) = kind.tag() {
        let side = rect.width().min(rect.height());
        let center = Rect::from_center_size(rect.center(), vec2(side, side));
        // 三个字母时字小一点；文档宽 0.66，留一点边。
        let scale = if tag.chars().count() >= 3 { 0.3 } else { 0.38 };
        let size = (side * scale).max(5.5);
        painter.text(
            pos2(center.left() + side * 0.51, center.top() + side * 0.64),
            eframe::egui::Align2::CENTER_CENTER,
            tag,
            FontId::proportional(size),
            Color32::WHITE,
        );
    }
    true
}

/// 底板加折角加图形（不含文字，文字要用 painter 排版）。
pub fn shapes(rect: Rect, kind: FileKind) -> Vec<Shape> {
    let side = rect.width().min(rect.height()).max(1.0);
    let square = Rect::from_center_size(rect.center(), vec2(side, side));
    let p = |x: f32, y: f32| pos2(square.left() + x * side, square.top() + y * side);
    let color = kind.color();
    let fold = mix_white(color, 0.45);
    let ink = Color32::WHITE;
    let stroke = Stroke::new((side * 0.08).clamp(1.0, 2.0), ink);
    let line = |points: &[(f32, f32)]| Shape::line(points.iter().map(|(x, y)| p(*x, *y)).collect(), stroke);
    let mut out = vec![
        Shape::convex_polygon(BODY.iter().map(|(x, y)| p(*x, *y)).collect(), color, Stroke::NONE),
        Shape::convex_polygon(vec![p(0.6, 0.06), p(0.84, 0.3), p(0.6, 0.3)], fold, Stroke::NONE),
    ];
    match kind {
        FileKind::Image => {
            out.push(Shape::convex_polygon(
                vec![p(0.27, 0.82), p(0.44, 0.56), p(0.58, 0.82)],
                ink,
                Stroke::NONE,
            ));
            out.push(Shape::convex_polygon(
                vec![p(0.48, 0.82), p(0.62, 0.64), p(0.76, 0.82)],
                ink.gamma_multiply(0.8),
                Stroke::NONE,
            ));
            out.push(Shape::circle_filled(p(0.36, 0.44), side * 0.065, ink));
        }
        FileKind::Audio => {
            out.push(line(&[(0.6, 0.78), (0.6, 0.42), (0.72, 0.38)]));
            out.push(Shape::circle_filled(p(0.52, 0.78), side * 0.09, ink));
        }
        FileKind::Video => {
            out.push(Shape::convex_polygon(
                vec![p(0.4, 0.46), p(0.68, 0.62), p(0.4, 0.78)],
                ink,
                Stroke::NONE,
            ));
        }
        FileKind::Archive => {
            // 拉链：竖着的一排小齿。
            for (k, y) in [0.36, 0.48, 0.6].iter().enumerate() {
                let x = if k % 2 == 0 { 0.46 } else { 0.54 };
                out.push(Shape::rect_filled(
                    Rect::from_center_size(p(x, *y), vec2(side * 0.1, side * 0.07)),
                    0.0,
                    ink,
                ));
            }
            out.push(Shape::rect_stroke(
                Rect::from_min_max(p(0.42, 0.68), p(0.6, 0.84)),
                1.0,
                Stroke::new(stroke.width * 0.8, ink),
                eframe::egui::StrokeKind::Inside,
            ));
        }
        FileKind::Code => {
            out.push(line(&[(0.38, 0.52), (0.28, 0.64), (0.38, 0.76)]));
            out.push(line(&[(0.64, 0.52), (0.74, 0.64), (0.64, 0.76)]));
            out.push(line(&[(0.55, 0.48), (0.47, 0.8)]));
        }
        FileKind::Exec => {
            // 终端提示符 >_
            out.push(line(&[(0.3, 0.5), (0.44, 0.62), (0.3, 0.74)]));
            out.push(line(&[(0.5, 0.78), (0.72, 0.78)]));
        }
        FileKind::DiskImage => {
            out.push(Shape::circle_stroke(p(0.51, 0.62), side * 0.2, stroke));
            out.push(Shape::circle_filled(p(0.51, 0.62), side * 0.055, ink));
        }
        FileKind::App => {
            for (x, y) in [(0.38, 0.5), (0.62, 0.5), (0.38, 0.74), (0.62, 0.74)] {
                out.push(Shape::rect_filled(
                    Rect::from_center_size(p(x, y), vec2(side * 0.16, side * 0.16)),
                    (side * 0.03).round(),
                    ink,
                ));
            }
        }
        _ => {}
    }
    out
}

fn mix_white(color: Color32, amount: f32) -> Color32 {
    let lerp = |c: u8| (c as f32 + (255.0 - c as f32) * amount).round() as u8;
    Color32::from_rgb(lerp(color.r()), lerp(color.g()), lerp(color.b()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extensions_map_case_insensitively() {
        assert_eq!(kind_of("报告.PDF", None), FileKind::Pdf);
        assert_eq!(kind_of("a.xlsx", None), FileKind::Sheet);
        assert_eq!(kind_of("a.CSV", None), FileKind::Sheet);
        assert_eq!(kind_of("a.ods", None), FileKind::Sheet);
        assert_eq!(kind_of("a.docx", None), FileKind::Doc);
        assert_eq!(kind_of("a.rtf", None), FileKind::Doc);
        assert_eq!(kind_of("a.pptx", None), FileKind::Slides);
        assert_eq!(kind_of("a.odp", None), FileKind::Slides);
        assert_eq!(kind_of("notes.txt", None), FileKind::Text);
        assert_eq!(kind_of("README.md", None), FileKind::Markdown);
        assert_eq!(kind_of("p.JPEG", None), FileKind::Image);
        assert_eq!(kind_of("s.flac", None), FileKind::Audio);
        assert_eq!(kind_of("m.MKV", None), FileKind::Video);
        assert_eq!(kind_of("a.tar.gz", None), FileKind::Archive);
        assert_eq!(kind_of("a.7z", None), FileKind::Archive);
        for name in ["main.rs", "a.py", "a.ts", "x.cpp", "a.go", "A.java", "run.sh", "Cargo.toml", "a.json", "a.yaml", "i.html", "s.css"] {
            assert_eq!(kind_of(name, None), FileKind::Code, "{name}");
        }
        assert_eq!(kind_of("Makefile", None), FileKind::Code);
        assert_eq!(kind_of("setup.exe", None), FileKind::Exec);
        assert_eq!(kind_of("Foo.AppImage", None), FileKind::Exec);
        assert_eq!(kind_of("ubuntu.iso", None), FileKind::DiskImage);
        assert_eq!(kind_of("Noto.ttf", None), FileKind::Font);
        assert_eq!(kind_of("folio.desktop", None), FileKind::App);
    }

    #[test]
    fn fallbacks() {
        assert_eq!(kind_of("data.xyz", None), FileKind::Generic);
        assert_eq!(kind_of("noext", None), FileKind::Generic);
        // 点文件不是扩展名。
        assert_eq!(kind_of(".bashrc", None), FileKind::Generic);
        assert_eq!(kind_of(".md", None), FileKind::Generic);
        // 没扩展名但可执行：可执行文件；目录的 x 位不算。
        assert_eq!(kind_of("folio", Some(0o100755)), FileKind::Exec);
        assert_eq!(kind_of("folio", Some(0o100644)), FileKind::Generic);
        assert_eq!(kind_of("dir", Some(0o040755)), FileKind::Generic);
        // 有扩展名时以扩展名为准。
        assert_eq!(kind_of("a.txt", Some(0o100755)), FileKind::Text);
        assert_eq!(kind_of("LICENSE", None), FileKind::Text);
    }

    #[test]
    fn every_kind_draws_inside_its_box_and_tags_are_short() {
        let rect = Rect::from_min_size(pos2(10.0, 20.0), vec2(16.0, 16.0));
        for kind in ALL {
            assert!(kind.tag().is_none_or(|tag| tag.chars().count() <= 3), "{kind:?}");
            if kind == FileKind::Generic {
                continue;
            }
            let shapes = shapes(rect, kind);
            assert!(shapes.len() >= 2, "{kind:?}");
            if kind.tag().is_none() {
                assert!(shapes.len() >= 3, "{kind:?} 没有图形也没有字");
            }
            for shape in &shapes {
                assert!(rect.expand(1.5).contains_rect(shape.visual_bounding_rect()), "{kind:?}");
            }
        }
        let colors: std::collections::HashSet<_> = ALL.iter().map(|kind| kind.color()).collect();
        assert_eq!(colors.len(), ALL.len(), "每类颜色都不同");
    }
}
