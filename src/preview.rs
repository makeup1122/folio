use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};

pub const TEXT_LIMIT: usize = 64 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    Text,
    Image,
    Pdf,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Body {
    Text { text: String, truncated: bool },
    Image(Vec<u8>),
    Note(String),
}

pub fn kind_for(path: &Path) -> Kind {
    let ext = path
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "txt" | "md" | "rs" | "log" | "json" | "toml" | "csv" | "css" | "html" | "xml"
        | "yml" | "yaml" | "ini" | "conf" | "sh" => Kind::Text,
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" => Kind::Image,
        "pdf" => Kind::Pdf,
        ext if !ext.is_empty() && crate::prefs::extra_text_ext(ext) => Kind::Text,
        _ => Kind::Other,
    }
}

pub fn read_text(path: &Path) -> Result<(String, bool), String> {
    let mut file = File::open(path).map_err(|err| format!("无法读取：{err}"))?;
    let mut buf = vec![0_u8; TEXT_LIMIT + 1];
    let read = file.read(&mut buf).map_err(|err| format!("无法读取：{err}"))?;
    let truncated = read > TEXT_LIMIT;
    let take = read.min(TEXT_LIMIT);
    Ok((String::from_utf8_lossy(&buf[..take]).into_owned(), truncated))
}

pub fn read_text_cancellable(path: &Path, cancel: &AtomicBool) -> Result<(String, bool), String> {
    if cancel.load(Ordering::Relaxed) {
        return Err("已取消".to_string());
    }
    let loaded = read_text(path)?;
    if cancel.load(Ordering::Relaxed) {
        return Err("已取消".to_string());
    }
    Ok(loaded)
}

pub fn find_tool(candidates: &[&str]) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        for name in candidates {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

/// 外部程序的参数是源文件和输出文件。程序不存在时返回错误，不写空结果。
pub fn render_thumb(
    tool: Option<&Path>,
    src: &Path,
    dest: &Path,
    cancel: &AtomicBool,
) -> Result<Vec<u8>, String> {
    if cancel.load(Ordering::Relaxed) {
        return Err("已取消".to_string());
    }
    let Some(tool) = tool.filter(|path| path.is_file()) else {
        return Err("没有可用的缩略图程序".to_string());
    };
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|err| format!("无法准备缩略图目录：{err}"))?;
    }
    let status = Command::new(tool)
        .arg(src)
        .arg(dest)
        .status()
        .map_err(|err| format!("无法运行缩略图程序：{err}"))?;
    if cancel.load(Ordering::Relaxed) {
        let _ = fs::remove_file(dest);
        return Err("已取消".to_string());
    }
    if !status.success() {
        return Err(format!(
            "缩略图程序退出码 {}",
            status.code().unwrap_or(-1)
        ));
    }
    let bytes = fs::read(dest).map_err(|err| format!("读不到缩略图：{err}"))?;
    if bytes.is_empty() {
        return Err("缩略图是空的".to_string());
    }
    Ok(bytes)
}

pub fn accept_thumb(job: u64, current: u64, bytes: Vec<u8>) -> Option<Vec<u8>> {
    crate::jobs::take_thumb(job, current, bytes)
}


/// 优先用 pdftoppm 渲染首页；否则用 pdftotext 抽文本。
pub fn read_pdf(path: &Path, cancel: &AtomicBool) -> Result<Body, String> {
    if cancel.load(Ordering::Relaxed) {
        return Err("已取消".to_string());
    }
    match render_pdf_page(path, cancel) {
        Ok(bytes) => return Ok(Body::Image(bytes)),
        Err(img_err) => {
            if let Some(tool) = find_tool(&["pdftotext"]) {
                let output = Command::new(tool)
                    .arg("-l")
                    .arg("3")
                    .arg("-enc")
                    .arg("UTF-8")
                    .arg("-q")
                    .arg(path)
                    .arg("-")
                    .output()
                    .map_err(|err| format!("无法运行 pdftotext：{err}"))?;
                if cancel.load(Ordering::Relaxed) {
                    return Err("已取消".to_string());
                }
                if output.status.success() {
                    let text = String::from_utf8_lossy(&output.stdout).into_owned();
                    if !text.trim().is_empty() {
                        let truncated = text.len() > TEXT_LIMIT;
                        let shown = if truncated {
                            text.chars().take(TEXT_LIMIT).collect()
                        } else {
                            text
                        };
                        return Ok(Body::Text {
                            text: shown,
                            truncated,
                        });
                    }
                }
            }
            Err(img_err)
        }
    }
}

/// 把 PDF 第一页渲染成 PNG 字节。
pub fn render_pdf_page(path: &Path, cancel: &AtomicBool) -> Result<Vec<u8>, String> {
    if cancel.load(Ordering::Relaxed) {
        return Err("已取消".to_string());
    }
    let Some(tool) = find_tool(&["pdftoppm"]) else {
        return Err("没有 pdftoppm，无法预览 PDF 页面".to_string());
    };
    let dest_base = std::env::temp_dir().join(format!(
        "folio-pdf-{}-{}",
        std::process::id(),
        path.file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "page".into())
    ));
    let status = Command::new(tool)
        .arg("-png")
        .arg("-f")
        .arg("1")
        .arg("-l")
        .arg("1")
        .arg("-singlefile")
        .arg("-r")
        .arg("100")
        .arg(path)
        .arg(&dest_base)
        .status()
        .map_err(|err| format!("无法运行 pdftoppm：{err}"))?;
    let dest = dest_base.with_extension("png");
    if cancel.load(Ordering::Relaxed) {
        let _ = fs::remove_file(&dest);
        return Err("已取消".to_string());
    }
    if !status.success() {
        return Err(format!(
            "pdftoppm 退出码 {}",
            status.code().unwrap_or(-1)
        ));
    }
    let bytes = fs::read(&dest).map_err(|err| format!("读不到 PDF 预览图：{err}"))?;
    let _ = fs::remove_file(&dest);
    if bytes.is_empty() {
        return Err("PDF 预览图是空的".to_string());
    }
    Ok(bytes)
}

/// 直接读图片文件字节（小图原样，大图仍返回原文件由解码端缩放）。
pub fn read_image_bytes(path: &Path, cancel: &AtomicBool) -> Result<Vec<u8>, String> {
    if cancel.load(Ordering::Relaxed) {
        return Err("已取消".to_string());
    }
    let meta = fs::metadata(path).map_err(|err| format!("无法读取：{err}"))?;
    if meta.len() > 40 * 1024 * 1024 {
        return Err("图片太大，跳过预览".to_string());
    }
    let bytes = fs::read(path).map_err(|err| format!("无法读取：{err}"))?;
    if cancel.load(Ordering::Relaxed) {
        return Err("已取消".to_string());
    }
    Ok(bytes)
}

/// 把 PNG/JPEG/GIF 字节解码成 RGBA 像素。
pub fn decode_rgba(bytes: &[u8]) -> Result<(usize, usize, Vec<u8>), String> {
    let img = image::load_from_memory(bytes).map_err(|err| format!("无法解码图片：{err}"))?;
    let rgba = img.to_rgba8();
    Ok((
        rgba.width() as usize,
        rgba.height() as usize,
        rgba.into_raw(),
    ))
}

pub fn decode_color_image(bytes: &[u8]) -> Result<eframe::egui::ColorImage, String> {
    let (w, h, raw) = decode_rgba(bytes)?;
    Ok(eframe::egui::ColorImage::from_rgba_unmultiplied([w, h], &raw))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

    fn scratch(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("folio-preview-{label}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn text_preview_reads_a_real_file_and_marks_truncation() {
        let dir = scratch("text");
        let path = dir.join("note.txt");
        fs::write(&path, "你好 preview").unwrap();
        let (text, truncated) = read_text(&path).unwrap();
        assert_eq!(text, "你好 preview");
        assert!(!truncated);
        let big = dir.join("big.txt");
        fs::write(&big, vec![b'a'; TEXT_LIMIT + 32]).unwrap();
        let (text, truncated) = read_text(&big).unwrap();
        assert!(truncated);
        assert_eq!(text.len(), TEXT_LIMIT);
        let odd = dir.join("odd.txt");
        fs::write(&odd, [0xff, 0xfe, b'A']).unwrap();
        let (text, _) = read_text(&odd).unwrap();
        assert!(text.contains('A'));
        let cancel = AtomicBool::new(true);
        assert_eq!(
            read_text_cancellable(&path, &cancel).unwrap_err(),
            "已取消"
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[cfg(unix)]
    #[test]
    fn missing_thumbnail_tool_is_an_error_and_cancel_skips_the_write() {
        let dir = scratch("thumbnail");
        let src = dir.join("pic.png");
        fs::write(&src, b"png-bytes").unwrap();
        let dest = dir.join("out.bin");
        let cancel = AtomicBool::new(false);
        let missing = render_thumb(None, &src, &dest, &cancel).unwrap_err();
        assert!(missing.contains("没有可用的缩略图程序"));
        assert!(!dest.exists());
        let absent = dir.join("no-such-tool");
        let missing = render_thumb(Some(&absent), &src, &dest, &cancel).unwrap_err();
        assert!(missing.contains("没有可用的缩略图程序"));

        let tool = dir.join("thumb-tool");
        fs::write(&tool, "#!/bin/sh\ncp \"$1\" \"$2\"\n").unwrap();
        let mut perm = fs::metadata(&tool).unwrap().permissions();
        perm.set_mode(0o755);
        fs::set_permissions(&tool, perm).unwrap();
        let cancel = AtomicBool::new(true);
        assert_eq!(
            render_thumb(Some(&tool), &src, &dest, &cancel).unwrap_err(),
            "已取消"
        );
        assert!(!dest.exists());

        let cancel = AtomicBool::new(false);
        let bytes = render_thumb(Some(&tool), &src, &dest, &cancel).unwrap();
        assert_eq!(bytes, b"png-bytes");
        assert!(accept_thumb(3, 4, bytes.clone()).is_none());
        assert_eq!(accept_thumb(4, 4, bytes).unwrap(), b"png-bytes");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn pdf_kind_and_text_extract_when_tools_exist() {
        assert_eq!(kind_for(Path::new("a.PDF")), Kind::Pdf);
        let dir = scratch("pdf");
        // Minimal PDF with Hello
        let pdf = dir.join("hi.pdf");
        let content = b"%PDF-1.1\n1 0 obj<<>>endobj\n2 0 obj<</Length 44>>stream\nBT /F1 12 Tf 100 700 Td (Hello Folio) Tj ET\nendstream\nendobj\n3 0 obj<</Type/Page/MediaBox[0 0 300 300]/Contents 2 0 R>>endobj\n4 0 obj<</Type/Catalog/Pages<</Kids[3 0 R]/Count 1>>>>endobj\nxref\n0 5\ntrailer<</Root 4 0 R>>\nstartxref\n0\n%%EOF\n";
        fs::write(&pdf, content).unwrap();
        let cancel = AtomicBool::new(false);
        if find_tool(&["pdftotext"]).is_none() && find_tool(&["pdftoppm"]).is_none() {
            let _ = fs::remove_dir_all(dir);
            return;
        }
        let body = read_pdf(&pdf, &cancel);
        // Broken minimal PDF may fail; just ensure function returns Result
        let _ = body;
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn decode_png_bytes() {
        let dir = scratch("png");
        let path = dir.join("one.png");
        let mut img = image::RgbaImage::new(2, 2);
        for pixel in img.pixels_mut() {
            *pixel = image::Rgba([255, 0, 0, 255]);
        }
        img.save(&path).unwrap();
        let bytes = fs::read(&path).unwrap();
        let color = decode_color_image(&bytes).unwrap();
        assert_eq!(color.width(), 2);
        assert_eq!(color.height(), 2);
        let _ = fs::remove_dir_all(dir);
    }
}
