use eframe::egui::{Color32, CornerRadius, Shadow, Stroke, Visuals};

pub const FONTS: &[&str] = &["黑体", "宋体", "等宽"];
pub const FONT_SIZES: &[(u8, &str)] = &[(13, "小"), (14, "标准"), (16, "大"), (19, "特大")];
pub const DENSITIES: &[&str] = &["紧凑", "标准", "宽松"];

pub fn default_font() -> String {
    "黑体".to_string()
}

pub fn default_font_size() -> u8 {
    14
}

pub fn default_density() -> String {
    "标准".to_string()
}

pub fn family_of(label: &str) -> &'static str {
    match label {
        "宋体" => "folio-serif",
        "等宽" => "folio-mono",
        _ => "folio-sans",
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    pub body: f32,
    pub button: f32,
    pub small: f32,
    pub heading: f32,
    pub row: f32,
    pub place: f32,
    pub margin: f32,
    pub gap: f32,
    pub item_y: f32,
    pub interact: f32,
    pub pad_x: f32,
    pub size_w: f32,
    pub date_w: f32,
    pub icon_w: f32,
    pub name_inset: f32,
    pub chip: f32,
    pub chip_font: f32,
    pub header: f32,
    pub tab: f32,
}

pub fn metrics(font_size: u8, density: &str) -> Metrics {
    let body: f32 = match font_size {
        13 => 13.0,
        16 => 16.0,
        19 => 19.0,
        _ => 14.0,
    };
    let (row_extra, margin, gap, interact_extra, item_y) = match density {
        "紧凑" => (8.0, 6.0, 4.0, 6.0, 2.0),
        "宽松" => (18.0, 14.0, 10.0, 14.0, 6.0),
        _ => (14.0, 10.0, 8.0, 10.0, 4.0),
    };
    let small = (body - 2.0).max(11.0);
    Metrics {
        body,
        button: body,
        small,
        heading: body + 2.0,
        row: body + row_extra,
        place: body + row_extra,
        margin,
        gap,
        item_y,
        interact: (body + interact_extra).max(20.0),
        pad_x: 12.0,
        size_w: (body * 7.2).round().clamp(96.0, 156.0),
        date_w: (body * 8.8).round().clamp(118.0, 184.0),
        icon_w: (body * 1.15).clamp(14.0, 24.0),
        name_inset: body * 2.3,
        chip: small + 8.0,
        chip_font: small,
        header: body + 10.0,
        tab: (body + 18.0).max(30.0),
    }
}

#[cfg(test)]
pub fn appearance_height(metrics: &Metrics) -> f32 {
    let caption = metrics.small + metrics.item_y + 2.0;
    let combo = metrics.interact + metrics.item_y + 4.0;
    let buttons = if metrics.body >= 16.0 {
        (metrics.small + 8.0) * 2.0 + metrics.item_y
    } else {
        metrics.small + 10.0 + metrics.item_y
    };
    10.0 + metrics.heading
        + 4.0 * caption
        + 2.0 * combo
        + 2.0 * buttons
        + metrics.interact
        + 80.0
}

#[derive(Clone, Copy)]
pub struct Palette {
    pub name: &'static str,
    pub dark: bool,
    pub bg: Color32,
    pub sidebar: Color32,
    pub panel: Color32,
    pub text: Color32,
    pub dim: Color32,
    pub accent: Color32,
    pub selection: Color32,
    pub hover: Color32,
    pub border: Color32,
    pub cool: Color32,
    pub mid: Color32,
    pub warm: Color32,
    pub danger: Color32,
}

pub const PALETTES: &[Palette] = &[DARK, LIGHT, MINT, NORD];

const DARK: Palette = Palette {
    name: "深色",
    dark: true,
    bg: Color32::from_rgb(20, 22, 27),
    sidebar: Color32::from_rgb(25, 27, 33),
    panel: Color32::from_rgb(30, 33, 40),
    text: Color32::from_rgb(228, 231, 236),
    dim: Color32::from_rgb(134, 142, 156),
    accent: Color32::from_rgb(96, 145, 255),
    selection: Color32::from_rgb(45, 60, 96),
    hover: Color32::from_rgb(39, 43, 52),
    border: Color32::from_rgb(44, 48, 58),
    cool: Color32::from_rgb(120, 165, 230),
    mid: Color32::from_rgb(210, 180, 115),
    warm: Color32::from_rgb(225, 125, 108),
    danger: Color32::from_rgb(240, 112, 106),
};

const LIGHT: Palette = Palette {
    name: "浅色",
    dark: false,
    bg: Color32::from_rgb(236, 238, 242),
    sidebar: Color32::from_rgb(245, 246, 248),
    panel: Color32::from_rgb(255, 255, 255),
    text: Color32::from_rgb(26, 30, 36),
    dim: Color32::from_rgb(104, 112, 124),
    accent: Color32::from_rgb(48, 104, 232),
    selection: Color32::from_rgb(223, 233, 253),
    hover: Color32::from_rgb(241, 243, 246),
    border: Color32::from_rgb(222, 225, 231),
    cool: Color32::from_rgb(52, 104, 186),
    mid: Color32::from_rgb(160, 112, 26),
    warm: Color32::from_rgb(190, 74, 58),
    danger: Color32::from_rgb(200, 52, 52),
};

const MINT: Palette = Palette {
    name: "薄荷",
    dark: true,
    bg: Color32::from_rgb(24, 32, 30),
    sidebar: Color32::from_rgb(18, 26, 24),
    panel: Color32::from_rgb(30, 40, 38),
    text: Color32::from_rgb(220, 236, 228),
    dim: Color32::from_rgb(130, 156, 146),
    accent: Color32::from_rgb(72, 196, 150),
    selection: Color32::from_rgb(30, 86, 70),
    hover: Color32::from_rgb(37, 50, 46),
    border: Color32::from_rgb(40, 58, 52),
    cool: Color32::from_rgb(110, 190, 210),
    mid: Color32::from_rgb(230, 200, 110),
    warm: Color32::from_rgb(240, 120, 90),
    danger: Color32::from_rgb(240, 120, 110),
};

const NORD: Palette = Palette {
    name: "北欧",
    dark: true,
    bg: Color32::from_rgb(46, 52, 64),
    sidebar: Color32::from_rgb(36, 41, 51),
    panel: Color32::from_rgb(59, 66, 82),
    text: Color32::from_rgb(216, 222, 233),
    dim: Color32::from_rgb(136, 148, 168),
    accent: Color32::from_rgb(136, 192, 208),
    selection: Color32::from_rgb(67, 86, 112),
    hover: Color32::from_rgb(66, 74, 91),
    border: Color32::from_rgb(70, 79, 97),
    cool: Color32::from_rgb(129, 161, 193),
    mid: Color32::from_rgb(235, 203, 139),
    warm: Color32::from_rgb(191, 97, 106),
    danger: Color32::from_rgb(191, 97, 106),
};

pub fn by_name(name: &str) -> Palette {
    PALETTES
        .iter()
        .copied()
        .find(|palette| palette.name == name)
        .unwrap_or(DARK)
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    Color32::from_rgba_unmultiplied(
        mix_u8(a.r(), b.r(), t),
        mix_u8(a.g(), b.g(), t),
        mix_u8(a.b(), b.b(), t),
        255,
    )
}

fn mix_u8(a: u8, b: u8, t: f32) -> u8 {
    (f32::from(a) * (1.0 - t) + f32::from(b) * t).round() as u8
}

pub fn heat_color(palette: &Palette, t: f32) -> Color32 {
    if t < 0.5 {
        mix(palette.cool, palette.mid, t * 2.0)
    } else {
        mix(palette.mid, palette.warm, (t - 0.5) * 2.0)
    }
}

/// 输入框、地址栏这类“凹进去”的底色：比面板略深（浅色主题里略灰）。
pub fn field(palette: &Palette) -> Color32 {
    mix(palette.panel, palette.bg, 0.6)
}

/// 当前标签的底色：在面板上轻轻抬起来一点。
pub fn raised(palette: &Palette) -> Color32 {
    if palette.dark {
        mix(palette.panel, palette.text, 0.07)
    } else {
        mix(palette.panel, palette.bg, 0.75)
    }
}

/// 选中项上的文字颜色：带一点强调色，但比强调色本身柔和。
pub fn selected_text(palette: &Palette) -> Color32 {
    if palette.dark {
        mix(palette.accent, palette.text, 0.45)
    } else {
        mix(palette.accent, palette.text, 0.2)
    }
}

/// 大小标签：热度颜色往文字色靠一些，底色只留很淡的一层。
pub fn chip_colors(palette: &Palette, heat: Color32) -> (Color32, Color32) {
    let text = mix(heat, palette.text, if palette.dark { 0.3 } else { 0.15 });
    let fill = mix(palette.panel, heat, if palette.dark { 0.16 } else { 0.12 });
    (fill, text)
}

/// 修改时间文字的颜色：不画底、不画框，只给日期上色。
/// 颜色按时间走一条固定的鲜明色带（对数时间）：今天绿 → 一天青 → 一周蓝 → 一月紫，一年以上灰紫。
/// 在行底色（含悬停）上对比度至少 4.5:1，选中行上至少 3:1；不够就往白（深色主题）或黑（浅色主题）推。
pub fn mtime_text_color(palette: &Palette, age: f32) -> Color32 {
    let tint = mtime_tint(age);
    let toward = if palette.dark { Color32::WHITE } else { Color32::BLACK };
    let readable = |c: Color32| {
        contrast(c, palette.bg) >= 4.5 && contrast(c, palette.hover) >= 4.5 && contrast(c, palette.selection) >= 3.0
    };
    // 浅色主题先压暗一点，饱和色在白底上普遍偏亮。
    let start = if palette.dark { 0.0 } else { 0.2 };
    let mut t = start;
    while t < 0.9 {
        let color = mix(tint, toward, t);
        if readable(color) {
            return color;
        }
        t += 0.02;
    }
    mix(tint, toward, 0.9)
}

/// WCAG 相对亮度对比度。
pub fn contrast(a: Color32, b: Color32) -> f32 {
    fn lum(c: Color32) -> f32 {
        let ch = |v: u8| {
            let v = v as f32 / 255.0;
            if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * ch(c.r()) + 0.7152 * ch(c.g()) + 0.0722 * ch(c.b())
    }
    let (x, y) = (lum(a), lum(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

/// `age` 是 `age::heat`（一年为 1）。换成对数时间，再在几个色标之间插值。
fn mtime_tint(age: f32) -> Color32 {
    let hours = age.clamp(0.0, 1.0) * 8760.0;
    let s = (1.0 + hours).ln() / (1.0f32 + 8760.0).ln();
    let stops: [(f32, Color32); 5] = [
        (0.0, Color32::from_rgb(0x2E, 0xD5, 0x73)),   // 刚刚：绿
        (0.355, Color32::from_rgb(0x1F, 0xC8, 0xB4)), // 一天：青绿
        (0.566, Color32::from_rgb(0x3B, 0x9B, 0xFF)), // 一周：蓝
        (0.73, Color32::from_rgb(0x8E, 0x6B, 0xFF)),  // 一月：紫
        (1.0, Color32::from_rgb(0x9A, 0x8C, 0xB8)),   // 一年以上：灰紫
    ];
    for pair in stops.windows(2) {
        let ((s0, c0), (s1, c1)) = (pair[0], pair[1]);
        if s <= s1 {
            return mix(c0, c1, ((s - s0) / (s1 - s0)).clamp(0.0, 1.0));
        }
    }
    stops[4].1
}

pub fn visuals(palette: &Palette) -> Visuals {
    let mut visuals = if palette.dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    let field = field(palette);
    visuals.panel_fill = palette.bg;
    visuals.window_fill = palette.panel;
    visuals.extreme_bg_color = field;
    visuals.text_edit_bg_color = Some(field);
    visuals.faint_bg_color = palette.sidebar;
    visuals.code_bg_color = field;
    visuals.weak_text_color = Some(palette.dim);
    visuals.window_corner_radius = CornerRadius::same(12);
    visuals.menu_corner_radius = CornerRadius::same(10);
    visuals.window_stroke = Stroke::new(1.0, palette.border);
    let shadow_alpha = if palette.dark { 120 } else { 36 };
    visuals.window_shadow = Shadow {
        offset: [0, 8],
        blur: 28,
        spread: 0,
        color: Color32::from_black_alpha(shadow_alpha),
    };
    visuals.popup_shadow = Shadow {
        offset: [0, 4],
        blur: 16,
        spread: 0,
        color: Color32::from_black_alpha(shadow_alpha),
    };
    visuals.selection.bg_fill = palette.selection;
    visuals.selection.stroke = Stroke::new(1.0, selected_text(palette));
    visuals.hyperlink_color = palette.accent;
    visuals.warn_fg_color = palette.danger;
    visuals.error_fg_color = palette.danger;
    visuals.striped = false;

    let text = Stroke::new(1.0, palette.text);
    let hairline = Stroke::new(1.0, palette.border);
    let button = if palette.dark {
        mix(palette.panel, palette.text, 0.06)
    } else {
        mix(palette.panel, palette.bg, 0.7)
    };
    let radius = CornerRadius::same(8);

    visuals.widgets.noninteractive.fg_stroke = text;
    visuals.widgets.noninteractive.bg_fill = palette.sidebar;
    visuals.widgets.noninteractive.weak_bg_fill = palette.sidebar;
    visuals.widgets.noninteractive.bg_stroke = hairline;
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(8);

    visuals.widgets.inactive.fg_stroke = text;
    visuals.widgets.inactive.weak_bg_fill = button;
    // 复选框、单选框和滑块轨道用这个底色，要和窗口底色拉开差距才看得见。
    visuals.widgets.inactive.bg_fill = palette.border;
    visuals.widgets.inactive.bg_stroke = Stroke::NONE;
    visuals.widgets.inactive.corner_radius = radius;
    visuals.widgets.inactive.expansion = 0.0;

    visuals.widgets.hovered.fg_stroke = text;
    visuals.widgets.hovered.weak_bg_fill = palette.hover;
    visuals.widgets.hovered.bg_fill = palette.hover;
    visuals.widgets.hovered.bg_stroke = hairline;
    visuals.widgets.hovered.corner_radius = radius;
    visuals.widgets.hovered.expansion = 0.0;

    visuals.widgets.active.fg_stroke = text;
    visuals.widgets.active.weak_bg_fill = mix(palette.hover, palette.selection, 0.6);
    visuals.widgets.active.bg_fill = mix(palette.hover, palette.selection, 0.6);
    visuals.widgets.active.bg_stroke = Stroke::NONE;
    visuals.widgets.active.corner_radius = radius;
    visuals.widgets.active.expansion = 0.0;

    visuals.widgets.open.fg_stroke = text;
    visuals.widgets.open.weak_bg_fill = palette.hover;
    visuals.widgets.open.bg_fill = field;
    visuals.widgets.open.bg_stroke = hairline;
    visuals.widgets.open.corner_radius = radius;
    visuals
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::size_heat;

    #[test]
    fn heat_moves_from_cool_toward_warm() {
        let cool = heat_color(&DARK, size_heat(1024));
        let warm = heat_color(&DARK, size_heat(10_u64.pow(10)));
        assert!(warm.r() > cool.r());
        assert!(cool.b() > warm.b());
    }

    #[test]
    fn chips_are_softer_than_the_raw_heat_color() {
        for palette in PALETTES {
            let heat = heat_color(palette, 1.0);
            let (fill, text) = chip_colors(palette, heat);
            let spread = |c: Color32| c.r().max(c.g()).max(c.b()) - c.r().min(c.g()).min(c.b());
            assert!(spread(text) <= spread(heat));
            assert!(spread(fill) < spread(heat));
        }
    }

    #[test]
    fn mtime_text_is_vivid_readable_and_follows_the_ramp() {
        let spread = |c: Color32| c.r().max(c.g()).max(c.b()) as i32 - c.r().min(c.g()).min(c.b()) as i32;
        let day = 24.0 / 8760.0;
        let ages = [0.0, day, day * 7.0, day * 30.0, 1.0];
        for palette in PALETTES {
            let colors: Vec<Color32> = ages.iter().map(|age| mtime_text_color(palette, *age)).collect();
            for (age, color) in ages.iter().zip(&colors) {
                assert!(contrast(*color, palette.bg) >= 4.5, "{} {age} {color:?}", palette.name);
                assert!(contrast(*color, palette.hover) >= 4.5, "{} {age} {color:?}", palette.name);
                assert!(contrast(*color, palette.selection) >= 3.0, "{} {age} {color:?}", palette.name);
            }
            // 新文件的字明显有颜色，不是灰；越旧越淡。
            assert!(spread(colors[0]) >= 70, "{} {:?}", palette.name, colors[0]);
            assert!(spread(colors[4]) < spread(colors[0]));
            for pair in colors.windows(2) {
                assert_ne!(pair[0], pair[1]);
            }
            // 和普通说明文字、大小标签的字都不一样。
            assert_ne!(colors[0], palette.dim);
            let (_, size_text) = chip_colors(palette, heat_color(palette, 1.0));
            assert_ne!(colors[0], size_text);
            // 色相顺序：今天偏绿，一周偏蓝。
            assert!(colors[0].g() > colors[0].b());
            assert!(colors[2].b() > colors[2].r());
        }
    }

    #[test]
    fn standard_metrics_match_the_original_list() {
        let metrics = metrics(14, "标准");
        assert_eq!(metrics.row, 28.0);
        assert_eq!(metrics.margin, 10.0);
        assert_eq!(metrics.size_w, 101.0);
        assert_eq!(metrics.date_w, 123.0);
        assert_eq!(metrics.body, 14.0);
        assert_eq!(metrics.small, 12.0);
        assert_eq!(metrics.chip, 20.0);
    }

    #[test]
    fn density_and_size_open_up_the_list() {
        let compact = metrics(14, "紧凑");
        let standard = metrics(14, "标准");
        let roomy = metrics(14, "宽松");
        assert!(roomy.row > standard.row && standard.row > compact.row);
        assert!(roomy.margin > compact.margin);
        assert!(roomy.gap > compact.gap);
        assert!(metrics(19, "标准").size_w > metrics(13, "标准").size_w);
        assert!(appearance_height(&roomy) > appearance_height(&compact));
    }
}

/// 用自定义强调色替换主题的强调色，选中底色跟着从强调色调出来。
pub fn apply_accent(palette: &mut Palette, (r, g, b): (u8, u8, u8)) {
    palette.accent = Color32::from_rgb(r, g, b);
    let t = if palette.dark { 0.32 } else { 0.24 };
    palette.selection = mix(palette.panel, palette.accent, t);
}
