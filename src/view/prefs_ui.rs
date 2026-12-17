//! 设置窗口：照 OneCommander 的设置页——左边导航 + 搜索框，右边一整页往下滚，
//! 每一节一个标题。点导航滚到那一节，滚动时导航跟着亮当前看到的那一节；
//! 搜索框按关键字过滤到具体的设置项。
//!
//! 这里每个控件都直接接到真实功能上；改动收集成 `Ev`，帧末统一处理。

use super::*;
use crate::prefs::{self, Clock, DateStyle, Prefs, ScrollBars, SizeStyle, Units};
use crate::settings::Section;

const NAV_W: f32 = 150.0;

/// 一页设置的绘制状态：当前在哪一节、哪个小标题，标题是不是已经画了（搜索时只画有命中的）。
struct Sheet {
    query: String,
    section: Section,
    sub: &'static str,
    heading_drawn: bool,
    sub_drawn: bool,
    hits: [u16; Section::ALL.len()],
    tops: Vec<(Section, f32)>,
    view_top: f32,
    jump: Option<Section>,
    palette: Palette,
}

impl Sheet {
    fn section(&mut self, section: Section) {
        self.section = section;
        self.sub = "";
        self.heading_drawn = false;
        self.sub_drawn = false;
    }

    fn sub(&mut self, title: &'static str) {
        self.sub = title;
        self.sub_drawn = false;
    }

    /// 一个设置项。`keys` 是给搜索用的关键字（中英文都可以），连同节名、小标题一起匹配。
    fn row(&mut self, ui: &mut Ui, keys: &str, add: impl FnOnce(&mut Ui)) {
        let hay = format!("{} {} {}", self.section.label(), self.sub, keys);
        if !prefs::matches(&self.query, &hay) {
            return;
        }
        if !self.heading_drawn {
            self.heading_drawn = true;
            if !self.tops.is_empty() {
                ui.add_space(18.0);
            }
            let response = ui.label(RichText::new(self.section.label()).size(20.0).strong().color(self.palette.text));
            self.tops.push((self.section, response.rect.top() - self.view_top));
            if self.jump == Some(self.section) {
                ui.scroll_to_rect(response.rect.expand2(Vec2::new(0.0, 6.0)), Some(Align::TOP));
            }
            ui.add_space(2.0);
        }
        if !self.sub_drawn && !self.sub.is_empty() {
            self.sub_drawn = true;
            ui.add_space(8.0);
            ui.label(RichText::new(self.sub).strong().color(theme::mix(self.palette.dim, self.palette.text, 0.5)));
            ui.add_space(2.0);
        }
        self.hits[self.section.index()] += 1;
        ui.indent(("pref-row", self.section.index(), self.hits[self.section.index()]), add);
        ui.add_space(3.0);
    }
}

/// 设置窗口本体。
pub(super) fn settings_window(app: &FolioApp, ctx: &Context, open: &mut bool, events: &mut Vec<Ev>) {
    let screen = ctx.content_rect();
    let size = Vec2::new((screen.width() - 40.0).clamp(360.0, 860.0), (screen.height() - 60.0).clamp(300.0, 660.0));
    egui::Window::new("设置")
        .id(egui::Id::unique("folio-settings"))
        .open(open)
        .collapsible(false)
        .resizable(true)
        .default_size(size)
        .min_size(Vec2::new(360.0, 300.0))
        .pivot(egui::Align2::CENTER_CENTER)
        .default_pos(screen.center())
        .constrain(true)
        .show(ctx, |ui| body(app, ui, events));
}

#[derive(Clone, Default)]
struct UiState {
    query: String,
    current: usize,
    hits: Vec<u16>,
    jump_seen: u64,
    last_query: String,
}

fn body(app: &FolioApp, ui: &mut Ui, events: &mut Vec<Ev>) {
    let palette = app.palette();
    let state_id = egui::Id::unique("folio-settings-state");
    let mut state: UiState = ui.data_mut(|data| data.get_temp(state_id)).unwrap_or_default();
    let jump = if state.jump_seen != app.settings_jump {
        state.jump_seen = app.settings_jump;
        Some(app.settings_section)
    } else {
        None
    };
    let full = ui.available_size();
    let height = full.y.max(240.0);
    ui.horizontal_top(|ui| {
        // 左边：搜索框 + 导航。
        ui.allocate_ui_with_layout(Vec2::new(NAV_W, height), Layout::top_down(Align::Min), |ui| {
            ui.set_width(NAV_W);
            ui.add(
                TextEdit::singleline(&mut state.query)
                    .id(egui::Id::unique("folio-settings-search"))
                    .hint_text("搜索设置…")
                    .desired_width(NAV_W),
            );
            ui.add_space(6.0);
            for section in Section::ALL {
                let index = section.index();
                let hits = state.hits.get(index).copied().unwrap_or(1);
                let current = state.current == index;
                if nav_item(ui, &palette, section, current, hits > 0).clicked() {
                    events.push(Ev::OpenSettings(section));
                }
            }
        });
        ui.separator();
        // 右边：一整页。
        let mut sheet = Sheet {
            query: state.query.trim().to_string(),
            section: Section::General,
            sub: "",
            heading_drawn: false,
            sub_drawn: false,
            hits: [0; Section::ALL.len()],
            tops: Vec::new(),
            view_top: 0.0,
            jump,
            palette: palette.clone(),
        };
        let rest = Vec2::new(ui.available_width(), height);
        // 搜索词一变就回到页首，不然结果可能停在滚动条中间看不到。
        let query_changed = state.last_query != state.query;
        state.last_query = state.query.clone();
        let mut scroll = ScrollArea::vertical();
        if query_changed {
            scroll = scroll.vertical_scroll_offset(0.0);
        }
        let output = ui.allocate_ui_with_layout(rest, Layout::top_down(Align::Min), |ui| scroll
            .id_salt("settings-page")
            .auto_shrink([false, false])
            .max_height(height)
            .show(ui, |ui| {
                sheet.view_top = ui.clip_rect().top();
                ui.set_width(ui.available_width().max(200.0));
                page(app, ui, &mut sheet, events);
                if sheet.tops.is_empty() {
                    ui.add_space(20.0);
                    ui.label(RichText::new(format!("没有和「{}」相关的设置", sheet.query)).color(palette.dim));
                }
                // 留出一屏空白，最后一节也能滚到顶上。
                // 搜索时不留：结果少于一屏就不该能滚动，停在旧位置会把结果藏起来。
                if sheet.query.is_empty() {
                    ui.add_space((ui.clip_rect().height() - 80.0).max(0.0));
                }
            }));
        let _ = output;
        if let Some(section) = crate::settings::section_in_view(&sheet.tops, 40.0) {
            state.current = section.index();
        }
        if let Some(section) = jump {
            state.current = section.index();
        }
        state.hits = sheet.hits.to_vec();
    });
    ui.data_mut(|data| data.insert_temp(state_id, state));
}

fn nav_icon(section: Section) -> Icon {
    match section {
        Section::General => Icon::Gear,
        Section::Theme => Icon::Edit,
        Section::View => Icon::ViewList,
        Section::Columns => Icon::ViewColumns,
        Section::Panes => Icon::DualPane,
        Section::Window => Icon::AppGrid,
        Section::Preview => Icon::Image,
        Section::Other => Icon::Open,
        Section::Advanced => Icon::Keyboard,
        Section::About => Icon::Info,
    }
}

fn nav_item(ui: &mut Ui, palette: &Palette, section: Section, current: bool, has_hits: bool) -> egui::Response {
    let height = ui.text_style_height(&egui::TextStyle::Body) + 12.0;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(NAV_W, height), Sense::click());
    let bg = if current {
        palette.selection
    } else if response.hovered() {
        palette.hover
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, CornerRadius::same(6), bg);
    if current {
        let bar = Rect::from_min_size(rect.left_top() + Vec2::new(0.0, 6.0), Vec2::new(3.0, rect.height() - 12.0));
        ui.painter().rect_filled(bar, CornerRadius::same(2), palette.accent);
    }
    let color = if has_hits { palette.text } else { palette.dim.gamma_multiply(0.6) };
    let icon = Rect::from_center_size(egui::pos2(rect.left() + 18.0, rect.center().y), Vec2::splat(15.0));
    icons::paint(ui.painter(), icon, nav_icon(section), if current { palette.accent } else { palette.dim });
    ui.painter().text(
        egui::pos2(rect.left() + 34.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        section.label(),
        egui::TextStyle::Body.resolve(ui.style()),
        color,
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// 一行文字输入：没聚焦时显示当前值，回车或离开时才提交，免得每敲一个字就重读目录。
fn text_pref(ui: &mut Ui, salt: &str, current: &str, hint: &str, width: f32) -> Option<String> {
    let id = egui::Id::unique(("folio-pref-text", salt));
    let focused = ui.memory(|memory| memory.has_focus(id));
    let mut buf = if focused {
        ui.data_mut(|data| data.get_temp::<String>(id)).unwrap_or_else(|| current.to_string())
    } else {
        current.to_string()
    };
    let response = ui.add(TextEdit::singleline(&mut buf).id(id).hint_text(hint).desired_width(width));
    if response.has_focus() {
        ui.data_mut(|data| data.insert_temp(id, buf.clone()));
        None
    } else if response.lost_focus() {
        ui.data_mut(|data| data.remove::<String>(id));
        (buf != current).then_some(buf)
    } else {
        None
    }
}

fn hint(ui: &mut Ui, palette: &Palette, text: &str) {
    ui.label(RichText::new(text).small().color(palette.dim));
}

fn choice<T: PartialEq + Copy>(ui: &mut Ui, value: &mut T, options: &[(T, &str)]) {
    ui.horizontal_wrapped(|ui| {
        for (option, label) in options {
            if ui.add(Button::selectable(*value == *option, *label).small()).clicked() {
                *value = *option;
            }
        }
    });
}

fn labeled(ui: &mut Ui, palette: &Palette, label: &str, add: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.add_sized(Vec2::new(120.0, ui.spacing().interact_size.y), egui::Label::new(RichText::new(label).color(palette.text)));
        add(ui);
    });
}

/// 自动找终端时，PATH 里实际有的那些（只查一次）。
fn installed_terminals() -> &'static [&'static str] {
    static FOUND: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    FOUND.get_or_init(|| prefs::TERMINALS.iter().copied().filter(|bin| prefs::on_path(bin)).collect())
}

fn page(app: &FolioApp, ui: &mut Ui, sheet: &mut Sheet, events: &mut Vec<Ev>) {
    let palette = app.palette();
    let mut p: Prefs = app.prefs.clone();
    let mut layout = app.layout;
    let field_w = (ui.available_width() - 140.0).clamp(160.0, 420.0);

    // ── 常规 ──
    sheet.section(Section::General);
    sheet.sub("启动与标签");
    sheet.row(ui, "启动 恢复 标签 restore tabs startup session", |ui| {
        ui.checkbox(&mut p.restore_tabs, "启动时恢复上次打开的标签")
            .on_hover_text("不勾时每次启动两栏都只开主目录");
    });
    sheet.row(ui, "关闭 最后 标签 窗口 close last tab", |ui| {
        let mut close_last = app.close_window_on_last_tab;
        if ui
            .checkbox(&mut close_last, "单栏时关掉最后一个标签就关窗口")
            .on_hover_text("不勾时关掉最后一个标签会回到主目录")
            .changed()
        {
            events.push(Ev::SetCloseWindowOnLastTab(close_last));
        }
    });
    sheet.sub("显示");
    sheet.row(ui, "隐藏文件 显示 hidden dotfiles ctrl+h", |ui| {
        let mut hidden = app.show_hidden;
        if ui.checkbox(&mut hidden, "显示隐藏文件（Ctrl+H）").changed() {
            events.push(Ev::ToggleHidden);
        }
    });
    sheet.row(ui, "工具栏 toolbar 按钮", |ui| {
        let mut toolbar = app.show_toolbar;
        if ui
            .checkbox(&mut toolbar, "显示列表上方的工具栏")
            .on_hover_text("新建、复制、剪切、粘贴、删除等按钮")
            .changed()
        {
            events.push(Ev::SetShowToolbar(toolbar));
        }
        ui.checkbox(&mut layout.pane_toolbar, "工具栏放进每一栏")
            .on_hover_text("不勾时两栏共用最上面的一条工具栏");
    });
    sheet.sub("侧栏");
    sheet.row(ui, "侧栏 驱动器 磁盘 挂载 drives mounts 用量条 usage", |ui| {
        ui.checkbox(&mut p.show_drives, "显示「驱动器」");
        ui.add_enabled_ui(p.show_drives, |ui| {
            ui.checkbox(&mut layout.drive_bars, "驱动器下面画用量条");
        });
    });
    sheet.row(ui, "侧栏 发现 网络 局域网 network", |ui| {
        ui.checkbox(&mut p.show_network, "显示「发现」（局域网里的设备）");
    });
    sheet.sub("历史记录");
    sheet.row(ui, "历史 最近 位置 recent history 侧栏 清除 退出", |ui| {
        ui.checkbox(&mut p.show_history, "侧栏显示最近去过的位置");
        ui.checkbox(&mut p.clear_history_on_exit, "关窗口时清除历史记录");
        ui.horizontal_wrapped(|ui| {
            ui.label("保留");
            for limit in crate::recent::LIMITS {
                if ui
                    .add(Button::selectable(app.recent_limit == *limit, format!("{limit} 条")).small())
                    .clicked()
                    && app.recent_limit != *limit
                {
                    events.push(Ev::SetRecentLimit(*limit));
                }
            }
            if ui.add(Button::new("立即清除").small()).clicked() {
                events.push(Ev::ClearRecent);
            }
        });
    });
    sheet.sub("命令行");
    sheet.row(ui, "终端 命令行 terminal shell F4 console", |ui| {
        let custom = prefs::is_custom_terminal(&p.terminal);
        let shown = if p.terminal.trim().is_empty() {
            "自动".to_string()
        } else if custom {
            "自定义命令".to_string()
        } else {
            p.terminal.clone()
        };
        labeled(ui, &palette, "打开终端（F4）", |ui| {
            egui::ComboBox::from_id_salt("pref-terminal").selected_text(shown).show_ui(ui, |ui| {
                ui.selectable_value(&mut p.terminal, String::new(), "自动");
                for bin in installed_terminals() {
                    ui.selectable_value(&mut p.terminal, bin.to_string(), *bin);
                }
                if ui.selectable_label(custom, "自定义命令…").clicked() && !custom {
                    p.terminal = "xterm -e bash -c 'cd {dir}; exec bash'".to_string();
                }
            });
        });
        if custom {
            if let Some(text) = text_pref(ui, "terminal", &p.terminal, "命令行，{dir} 换成当前目录", field_w + 120.0) {
                p.terminal = text;
            }
            hint(ui, &palette, "交给 sh 运行，工作目录就是当前目录；{dir} 会换成带引号的路径。");
        } else {
            hint(ui, &palette, "自动时依次试 x-terminal-emulator、gnome-terminal、konsole… 第一个装了的。");
        }
    });

    // ── 主题 ──
    sheet.section(Section::Theme);
    sheet.sub("配色");
    sheet.row(ui, "主题 配色 深色 浅色 theme dark light color scheme 跟随系统", |ui| {
        let mut theme_name = app.theme_name.clone();
        labeled(ui, &palette, "主题", |ui| {
            ui.add_enabled_ui(!p.follow_system_theme, |ui| {
                egui::ComboBox::from_id_salt("theme").selected_text(&theme_name).width(field_w.min(220.0)).show_ui(ui, |ui| {
                    for item in theme::PALETTES {
                        ui.selectable_value(&mut theme_name, item.name.to_string(), item.name);
                    }
                });
            });
        });
        if theme_name != app.theme_name {
            events.push(Ev::SetTheme(theme_name));
        }
        ui.checkbox(&mut p.follow_system_theme, "跟随系统的深色 / 浅色")
            .on_hover_text("系统切到深色就用「深色」，切到浅色就用「浅色」");
    });
    sheet.row(ui, "强调色 颜色 accent color 色板 hex", |ui| {
        ui.label("强调色");
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(4.0);
            for (index, rgb) in prefs::SWATCHES.iter().enumerate() {
                let hex = prefs::to_hex(*rgb);
                let on = p.accent.eq_ignore_ascii_case(&hex);
                let (rect, response) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
                ui.painter().rect_filled(rect, CornerRadius::same(4), Color32::from_rgb(rgb.0, rgb.1, rgb.2));
                if on {
                    ui.painter().rect_stroke(rect, CornerRadius::same(4), Stroke::new(2.0, palette.text), StrokeKind::Outside);
                }
                if response.on_hover_text(&hex).clicked() {
                    p.accent = hex;
                }
                if index % 15 == 14 {
                    ui.end_row();
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label(RichText::new("自定义").color(palette.dim));
            if let Some(text) = text_pref(ui, "accent", &p.accent, "#RRGGBB", 90.0) {
                let text = text.trim().to_string();
                if text.is_empty() {
                    p.accent.clear();
                } else if let Some(rgb) = prefs::parse_hex(&text) {
                    p.accent = prefs::to_hex(rgb);
                }
            }
            if ui.add_enabled(!p.accent.is_empty(), Button::new("用主题自带的").small()).clicked() {
                p.accent.clear();
            }
        });
    });
    sheet.row(ui, "项目 状态 悬停 选中 预览 item state hover selected sample", |ui| {
        item_states(ui, &palette);
    });
    sheet.sub("字体");
    sheet.row(ui, "字体 字号 font size typeface", |ui| {
        if !app.fonts.is_empty() {
            let mut font = app.font.clone();
            labeled(ui, &palette, "字体", |ui| {
                egui::ComboBox::from_id_salt("font").selected_text(&font).width(field_w.min(220.0)).show_ui(ui, |ui| {
                    for name in &app.fonts {
                        ui.selectable_value(&mut font, name.clone(), name);
                    }
                });
            });
            if font != app.font {
                events.push(Ev::SetFont(font));
            }
        }
        labeled(ui, &palette, "字号", |ui| {
            for (size, label) in theme::FONT_SIZES {
                if ui.add(Button::selectable(app.font_size == *size, *label).small()).clicked() && app.font_size != *size {
                    events.push(Ev::SetFontSize(*size));
                }
            }
        });
    });
    sheet.row(ui, "间距 密度 行高 density spacing compact", |ui| {
        labeled(ui, &palette, "间距", |ui| {
            for name in theme::DENSITIES {
                if ui.add(Button::selectable(app.density == *name, *name).small()).clicked() && app.density != *name {
                    events.push(Ev::SetDensity((*name).to_string()));
                }
            }
        });
    });
    sheet.sub("界面");
    sheet.row(ui, "动画 animation 时长 速度", |ui| {
        ui.checkbox(&mut p.animations, "启用动画（展开、滚动、悬停过渡）");
        ui.add_enabled_ui(p.animations, |ui| {
            labeled(ui, &palette, "动画时长", |ui| {
                ui.add(egui::Slider::new(&mut p.anim_ms, 20..=prefs::ANIM_MS_MAX).suffix(" 毫秒"));
            });
        });
    });
    sheet.row(ui, "滚动条 scrollbar 样式", |ui| {
        labeled(ui, &palette, "滚动条", |ui| {
            for style in ScrollBars::ALL {
                if ui.add(Button::selectable(p.scroll_bars == style, style.label()).small()).clicked() {
                    p.scroll_bars = style;
                }
            }
        });
    });
    sheet.row(ui, "路径 分隔符 面包屑 breadcrumb separator", |ui| {
        labeled(ui, &palette, "路径分隔符", |ui| {
            for sep in prefs::SEPARATORS {
                if ui.add(Button::selectable(p.crumb_sep == sep, sep).small()).clicked() {
                    p.crumb_sep = sep.to_string();
                }
            }
        });
    });

    // ── 视图 ──
    sheet.section(Section::View);
    sheet.sub("列表");
    sheet.row(ui, "隔行 底纹 斑马纹 行 shading zebra alternate rows", |ui| {
        labeled(ui, &palette, "隔行底纹", |ui| {
            ui.add(egui::Slider::new(&mut p.row_shading, 0..=prefs::ROW_SHADING_MAX).suffix(" %"));
        });
    });
    sheet.row(ui, "扩展名 后缀 extension 类型", |ui| {
        ui.checkbox(&mut p.show_ext, "名字后面显示扩展名");
        ui.add_enabled_ui(p.show_ext, |ui| {
            ui.checkbox(&mut p.hide_ext_with_type, "显示「类型」列时不再写扩展名");
        });
    });
    sheet.row(ui, "等宽 数字 对齐 monospace numbers", |ui| {
        ui.checkbox(&mut p.mono_numbers, "大小、日期这些数字列用等宽字，上下对齐");
    });
    sheet.row(ui, "颜色 新旧 距今 时间 上色 age colors 大小 小块 chips 高亮 big", |ui| {
        ui.checkbox(&mut p.age_colors, "修改时间、「距今」按新旧上色");
        ui.checkbox(&mut layout.size_chips, "大小列用彩色小块");
        ui.checkbox(&mut p.big_highlight, "1 GB 以上的大小醒目显示");
    });
    sheet.row(ui, "汇总 项目数 水印 summary watermark", |ui| {
        ui.checkbox(&mut layout.list_summary, "列表上方显示项目数和大小");
        ui.checkbox(&mut layout.watermark, "列表背景显示目录名水印");
    });
    sheet.sub("格式");
    sheet.row(ui, "日期 时间 格式 12 24 小时 date time format clock", |ui| {
        labeled(ui, &palette, "日期", |ui| {
            egui::ComboBox::from_id_salt("pref-date").selected_text(p.date_style.label()).show_ui(ui, |ui| {
                for style in DateStyle::ALL {
                    ui.selectable_value(&mut p.date_style, style, style.label());
                }
            });
        });
        labeled(ui, &palette, "时间", |ui| {
            choice(ui, &mut p.clock, &[(Clock::H24, "24 小时"), (Clock::H12, "12 小时（上午 / 下午）")]);
        });
    });
    sheet.row(ui, "大小 格式 单位 字节 size format units bytes 1024 1000 KB KiB", |ui| {
        labeled(ui, &palette, "大小", |ui| {
            egui::ComboBox::from_id_salt("pref-size")
                .selected_text(size_style_label(p.size_style))
                .show_ui(ui, |ui| {
                    for style in SizeStyle::ALL {
                        ui.selectable_value(&mut p.size_style, style, size_style_label(style));
                    }
                });
        });
        labeled(ui, &palette, "单位", |ui| {
            choice(ui, &mut p.units, &[(Units::Binary, "1 KB = 1024 B"), (Units::Decimal, "1 KB = 1000 B")]);
        });
        let sample = format!(
            "示例：{}　{}",
            prefs::format_size_with(1_234_567_890, p.size_style, p.units),
            prefs::format_naive(sample_time(), p.date_style, p.clock)
        );
        hint(ui, &palette, &sample);
    });
    sheet.sub("文件夹大小");
    sheet.row(ui, "文件夹 大小 计算 后台 排除 folder size exclude", |ui| {
        ui.checkbox(&mut p.dir_sizes, "后台计算文件夹大小");
        ui.add_enabled_ui(p.dir_sizes, |ui| {
            labeled(ui, &palette, "不计算", |ui| {
                let joined = p.dir_size_exclude.join(", ");
                if let Some(text) = text_pref(ui, "dir-exclude", &joined, "/proc, node_modules", field_w) {
                    p.dir_size_exclude = prefs::parse_list(&text);
                }
            });
            hint(ui, &palette, "以 / 开头的按路径前缀排除，其余按目录名（不分大小写），比如 node_modules、.git。");
        });
    });
    sheet.sub("隐藏文件");
    sheet.row(ui, "隐藏 文件 规则 前缀 扩展名 hidden rules prefix", |ui| {
        hint(ui, &palette, "点开头的总是隐藏。下面这些在「不显示隐藏文件」时也藏起来，逗号分开：");
        labeled(ui, &palette, "名字开头是", |ui| {
            if let Some(text) = text_pref(ui, "hidden-prefixes", &p.hidden_prefixes, "~$, #", field_w) {
                p.hidden_prefixes = text;
            }
        });
        labeled(ui, &palette, "扩展名是", |ui| {
            if let Some(text) = text_pref(ui, "hidden-exts", &p.hidden_exts, "tmp, bak", field_w) {
                p.hidden_exts = text;
            }
        });
        labeled(ui, &palette, "完整名字是", |ui| {
            if let Some(text) = text_pref(ui, "hidden-names", &p.hidden_names, "Thumbs.db, desktop.ini", field_w) {
                p.hidden_names = text;
            }
        });
    });
    sheet.sub("默认视图");
    sheet.row(ui, "默认 视图 继承 父目录 default view inherit 缩略图 列表", |ui| {
        labeled(ui, &palette, "新目录用", |ui| {
            for view in prefs::VIEWS {
                if ui.add(Button::selectable(p.default_view == view, view).small()).clicked() {
                    p.default_view = view.to_string();
                }
            }
        });
        ui.checkbox(&mut p.inherit_view, "子目录沿用父目录设过的视图");
    });

    // ── 列表字段 ──
    sheet.section(Section::Columns);
    sheet.row(ui, "列 字段 顺序 columns fields 名称 大小 修改 类型 权限 所有者 自定义视图", |ui| {
        settings_columns(app, ui, events);
    });

    // ── 分栏 ──
    sheet.section(Section::Panes);
    sheet.row(ui, "分栏条 miller 栏顶 高度 strip", |ui| {
        ui.checkbox(&mut layout.miller_strip, "栏顶显示分栏条")
            .on_hover_text("从根到当前目录每级一列，点目录直接跳过去。地址栏最右边的按钮可以按标签临时收起/展开，不改这里的开关和高度");
        ui.add_enabled_ui(layout.miller_strip, |ui| {
            labeled(ui, &palette, "分栏条高度", |ui| {
                ui.add(
                    egui::Slider::new(&mut layout.strip_frac, crate::oclayout::STRIP_FRAC_MIN..=crate::oclayout::STRIP_FRAC_MAX)
                        .show_value(false),
                );
            });
        });
    });
    sheet.row(ui, "单栏 双栏 single dual pane F6", |ui| {
        let mut single = app.single_pane;
        if ui.checkbox(&mut single, "单栏模式（F6 切到另一栏）").changed() {
            events.push(Ev::ToggleSinglePane);
        }
    });

    // ── 窗口 ──
    sheet.section(Section::Window);
    sheet.sub("无障碍");
    sheet.row(ui, "边框 当前栏 粗细 焦点 border active accessibility", |ui| {
        labeled(ui, &palette, "当前栏边框", |ui| {
            ui.add(egui::Slider::new(&mut p.active_border, 0.0..=prefs::BORDER_MAX).step_by(0.5).suffix(" 像素"));
        });
    });
    sheet.row(ui, "调暗 非当前栏 dim inactive pane", |ui| {
        labeled(ui, &palette, "非当前栏调暗", |ui| {
            ui.add(egui::Slider::new(&mut p.inactive_dim, 0..=prefs::INACTIVE_DIM_MAX).suffix(" %"));
        });
    });
    sheet.sub("状态栏与窗口");
    sheet.row(ui, "状态栏 图标条 status bar icons", |ui| {
        ui.checkbox(&mut layout.icon_strip, "状态栏左边显示图标条");
    });
    sheet.row(ui, "窗口 主屏 中央 找回 reset window monitor", |ui| {
        if ui
            .add(Button::new("把窗口移回主屏中央").small())
            .on_hover_text("窗口跑到断开的显示器上时用；命令行 folio --reset-window 也可以")
            .clicked()
        {
            events.push(Ev::ResetWindow);
        }
    });

    // ── 预览 ──
    sheet.section(Section::Preview);
    sheet.row(ui, "空格 预览 space preview 快速查看", |ui| {
        ui.checkbox(&mut p.space_preview, "空格键打开 / 关闭预览");
    });
    sheet.row(ui, "像素化 平滑 缩放 图片 pixelated nearest", |ui| {
        ui.checkbox(&mut p.pixelated, "图片放大时像素化（不平滑），适合像素画和截图");
    });
    sheet.row(ui, "文本 预览 扩展名 text preview extensions", |ui| {
        labeled(ui, &palette, "也当文本预览", |ui| {
            if let Some(text) = text_pref(ui, "text-exts", &p.text_exts, "py, c, go, lua", field_w) {
                p.text_exts = text;
            }
        });
        hint(ui, &palette, "内置：txt md rs log json toml csv css html xml yml yaml ini conf sh");
    });
    sheet.row(ui, "缩略图 排除 thumbnail exclude", |ui| {
        labeled(ui, &palette, "不做缩略图", |ui| {
            if let Some(text) = text_pref(ui, "thumb-exclude", &p.thumb_exclude, "gif, bmp", field_w) {
                p.thumb_exclude = text;
            }
        });
    });

    // ── 其他 ──
    sheet.section(Section::Other);
    sheet.sub("打开 / 保存对话框");
    sheet.row(ui, "对话框 书签 gtk 打开 保存 dialog bookmarks 收藏 同步", |ui| {
        hint(ui, &palette, "尽力而为：只对 GTK 和走桌面门户的对话框有效，Qt、Electron 自带对话框和 Wine 程序可能不读。");
        ui.horizontal_wrapped(|ui| {
            let text = if app.dialog_bookmarks.is_empty() { "收藏放进对话框侧栏" } else { "重新同步收藏" };
            if ui
                .add(Button::new(text).small())
                .on_hover_text("写入 ~/.config/gtk-3.0/bookmarks，保留你自己的书签")
                .clicked()
            {
                events.push(Ev::SyncDialogBookmarks(true));
            }
            if !app.dialog_bookmarks.is_empty() && ui.add(Button::new("移除").small()).clicked() {
                events.push(Ev::SyncDialogBookmarks(false));
            }
            if ui
                .add(Button::new("复制当前目录").small())
                .on_hover_text("在对话框里按 Ctrl+L 粘贴，再回车")
                .clicked()
            {
                events.push(Ev::CopyDirForDialog);
            }
        });
    });

    // ── 高级 ──
    sheet.section(Section::Advanced);
    sheet.row(ui, "配置 文件 位置 config session json", |ui| {
        let path = crate::config::session_path();
        labeled(ui, &palette, "配置文件", |ui| {
            ui.label(RichText::new(path.display().to_string()).monospace().small());
            if ui.add(Button::new("复制").small()).clicked() {
                ui.ctx().copy_text(path.display().to_string());
            }
        });
        hint(ui, &palette, "退出、改设置时自动保存。命令行 folio --reset-window 只重置窗口位置。");
    });
    sheet.row(ui, "恢复 默认 重置 reset defaults", |ui| {
        if ui
            .add(Button::new("这一页的偏好恢复默认").small())
            .on_hover_text("格式、隐藏规则、强调色、无障碍、预览、终端这些；主题、字体、收藏、列不动")
            .clicked()
        {
            p = Prefs::default();
        }
    });

    // ── 关于 ──
    sheet.section(Section::About);
    sheet.row(ui, "关于 版本 提交 构建 about version", |ui| {
        settings_about(app, ui);
    });

    if layout != app.layout {
        events.push(Ev::SetLayout(layout));
    }
    if p != app.prefs {
        events.push(Ev::SetPrefs(Box::new(p)));
    }
}

fn size_style_label(style: SizeStyle) -> &'static str {
    match style {
        SizeStyle::Short => "简短（1.1 GB）",
        SizeStyle::Fixed => "两位小数（1.15 GB）",
        SizeStyle::Grouped => "字节，逗号分组（1,234,567,890）",
        SizeStyle::Spaced => "字节，空格分组（1 234 567 890 B）",
    }
}

fn sample_time() -> chrono::NaiveDateTime {
    chrono::NaiveDate::from_ymd_opt(2026, 1, 31)
        .and_then(|day| day.and_hms_opt(15, 7, 0))
        .unwrap_or_default()
}

/// 四种项目状态的样子：默认、悬停、选中、选中且悬停（跟着主题和强调色变）。
fn item_states(ui: &mut Ui, palette: &Palette) {
    ui.label("项目状态");
    ui.horizontal_wrapped(|ui| {
        let states = [
            ("默认", Color32::TRANSPARENT),
            ("悬停", palette.hover),
            ("选中", palette.selection),
            ("选中且悬停", theme::mix(palette.selection, palette.text, 0.08)),
        ];
        for (label, fill) in states {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(112.0, 28.0), Sense::hover());
            ui.painter().rect_filled(rect, CornerRadius::same(7), palette.panel);
            if fill != Color32::TRANSPARENT {
                ui.painter().rect_filled(rect.shrink(1.0), CornerRadius::same(7), fill);
            }
            ui.painter().rect_stroke(rect, CornerRadius::same(7), Stroke::new(1.0, palette.border), StrokeKind::Inside);
            let icon = Rect::from_center_size(egui::pos2(rect.left() + 14.0, rect.center().y), Vec2::splat(14.0));
            icons::paint(ui.painter(), icon, Icon::Folder, palette.accent);
            ui.painter().text(
                egui::pos2(rect.left() + 28.0, rect.center().y),
                egui::Align2::LEFT_CENTER,
                label,
                egui::TextStyle::Small.resolve(ui.style()),
                palette.text,
            );
        }
    });
}
