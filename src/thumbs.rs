//! 缩略图网格用的小图生成与缓存键。
use std::path::Path;

use crate::preview;

pub const CELL: u32 = 96;

pub fn is_image(path: &Path) -> bool {
    let ext = path.extension().and_then(|ext| ext.to_str()).unwrap_or("").to_ascii_lowercase();
    matches!(preview::kind_for(path), preview::Kind::Image) && !crate::prefs::thumb_excluded(&ext)
}

/// 读文件并缩到不超过 CELL 的 RGBA PNG 字节。
pub fn make_thumb(path: &Path) -> Result<Vec<u8>, String> {
    let bytes = std::fs::read(path).map_err(|err| format!("无法读取：{err}"))?;
    if bytes.len() > 30 * 1024 * 1024 {
        return Err("太大".into());
    }
    let img = image::load_from_memory(&bytes).map_err(|err| format!("无法解码：{err}"))?;
    let resized = img.thumbnail(CELL, CELL);
    let mut out = Vec::new();
    let mut cursor = std::io::Cursor::new(&mut out);
    resized
        .write_to(&mut cursor, image::ImageFormat::Png)
        .map_err(|err| format!("无法编码缩略图：{err}"))?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn make_thumb_shrinks_a_png() {
        let dir = std::env::temp_dir().join(format!("folio-thumb-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("big.png");
        let img = image::RgbaImage::from_pixel(200, 120, image::Rgba([0, 128, 255, 255]));
        img.save(&path).unwrap();
        assert!(is_image(&path));
        let bytes = make_thumb(&path).unwrap();
        let (w, h, _) = preview::decode_rgba(&bytes).unwrap();
        assert!(w <= CELL as usize && h <= CELL as usize);
        assert!(w > 0 && h > 0);
        let _ = fs::remove_dir_all(dir);
    }
}
