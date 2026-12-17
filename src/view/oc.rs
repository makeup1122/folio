//! 仿 OneCommander 4 的几块界面：栏顶的分栏条、列表上方的汇总行、目录名水印、
//! 每栏自己的工具栏、侧栏「驱动器」的用量条和状态栏左下角的图标条。
//! 每一块都能在 设置 → 常规 / 视图 / 分栏 / 窗口 里单独关掉（见 `crate::oclayout::LayoutPrefs`）。

use super::*;
use crate::oclayout;

/// 栏顶的分栏条：从根到当前目录每级一列，列头是目录名，当前目录那一列就是列表本身的内容。
pub(super) fn miller_strip(app: &mut FolioApp, ui: &mut Ui, pane: usize, height: f32, events: &mut Vec<Ev>) {
    let palette = app.palette();
    let metrics = app.metrics();
    let index = app.panes[pane].active_index();
    let path = app.panes[pane].tabs[index].path.clone();
    let columns = oclayout::strip_columns(&path);
    if columns.is_empty() {
        return;
    }
    let show_hidden = app.show_hidden;
    // 祖先列先从缓存取好（4 秒内不重读磁盘），画的时候就不用再碰 app 的可变部分。
    let lists: Vec<Option<std::sync::Arc<Vec<Entry>>>> = columns
        .iter()
        .enumerate()
        .map(|(i, column)| (i + 1 < columns.len()).then(|| app.strip_cache.get(&column.path, show_hidden)))
        .collect();
    let gap = 4.0;
    let width = oclayout::strip_column_width(metrics.body, ui.available_width(), columns.len());
    let total_w = columns.len() as f32 * (width + gap);
    let row_h = (metrics.row * 0.82).max(metrics.body + 6.0).round();
    let title_h = metrics.body + 10.0;
    let path_key = path.display().to_string();
    let scroll_key = Id::unique(("strip-path", pane, app.panes[pane].tabs[index].id));
    let need_scroll = ui.ctx().data(|d| d.get_temp::<String>(scroll_key)) != Some(path_key.clone());
    if need_scroll {
        ui.ctx().data_mut(|d| d.insert_temp(scroll_key, path_key));
    }
    let mut area = ScrollArea::horizontal()
        .id_salt(("strip", pane))
        .max_height(height)
        .auto_shrink([false, true])
        .stick_to_right(true);
    if need_scroll {
        area = area.horizontal_scroll_offset(total_w);
    }
    let tab = &app.panes[pane].tabs[index];
    let visible = model::visible_indices(&tab.entries, &tab.filter);
    let column_bg = theme::mix(palette.panel, palette.bg, 0.55);
    let col_h = (height - 10.0).max(row_h * 3.0);
    area.show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (ci, column) in columns.iter().enumerate() {
                let last = ci + 1 == columns.len();
                let (rect, _) = ui.allocate_exact_size(Vec2::new(width, col_h), Sense::hover());
                ui.painter().rect_filled(rect, CornerRadius::same(6), column_bg);
                let title = oclayout::column_title(&column.path, app.home.as_deref());
                let title_rect = Rect::from_min_size(rect.min, Vec2::new(width, title_h));
                let title_resp = ui
                    .interact(title_rect, Id::unique(("strip-title", pane, ci)), Sense::click())
                    .on_hover_text(column.path.display().to_string());
                let title_color = if last { palette.text } else { theme::mix(palette.dim, palette.text, 0.4) };
                ui.painter().with_clip_rect(title_rect.shrink(2.0)).text(
                    egui::pos2(title_rect.left() + 8.0, title_rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    title,
                    egui::FontId::new(metrics.body, egui::FontFamily::Proportional),
                    title_color,
                );
                ui.painter().hline(
                    title_rect.x_range().shrink(6.0),
                    title_rect.bottom(),
                    Stroke::new(1.0, palette.border),
                );
                if title_resp.clicked() && !last {
                    events.push(Ev::Go { pane, path: column.path.clone() });
                }
                let body = Rect::from_min_max(egui::pos2(rect.left() + 2.0, title_rect.bottom() + 2.0), rect.max - Vec2::splat(2.0));
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(body).layout(Layout::top_down(Align::Min)));
                child.spacing_mut().item_spacing.y = 0.0;
                let count = if last { visible.len() } else { lists[ci].as_ref().map_or(0, |l| l.len()) };
                let entry_at = |row: usize| -> &Entry {
                    if last {
                        &tab.entries[visible[row]]
                    } else {
                        &lists[ci].as_ref().expect("祖先列有缓存")[row]
                    }
                };
                let marked_row = (0..count).position(|row| {
                    let entry = entry_at(row);
                    if last {
                        tab.cursor.as_ref() == Some(&entry.path)
                    } else {
                        column.selected.as_ref() == Some(&entry.path)
                    }
                });
                let mut scroll = ScrollArea::vertical()
                    .id_salt(("strip-col", pane, ci))
                    .auto_shrink([false, false])
                    .max_height(body.height());
                if let (true, Some(row)) = (need_scroll, marked_row) {
                    scroll = scroll.vertical_scroll_offset((row as f32 * row_h - body.height() * 0.4).max(0.0));
                }
                scroll.show_rows(&mut child, row_h, count, |ui, range| {
                    let max_chars = crate::miller::chars_for_width((width - 40.0).max(24.0));
                    for row in range {
                        let entry = entry_at(row);
                        let selected = if last {
                            tab.selected.contains(&entry.path)
                        } else {
                            column.selected.as_ref() == Some(&entry.path)
                        };
                        let label = model::ellipsize(&entry.name, max_chars);
                        let cell = miller_cell(ui, &palette, entry, &label, selected, row_h);
                        if label != entry.name {
                            cell.clone().on_hover_text(&entry.name);
                        }
                        cell.context_menu(|ui| miller_path_menu(ui, pane, entry, events));
                        if !cell.clicked() {
                            continue;
                        }
                        if entry.is_dir {
                            events.push(Ev::Go { pane, path: entry.path.clone() });
                        } else if last {
                            let mods = ui.input(|input| {
                                if input.modifiers.shift {
                                    ClickMod::Range
                                } else if input.modifiers.command {
                                    ClickMod::Toggle
                                } else {
                                    ClickMod::Plain
                                }
                            });
                            events.push(Ev::ClickRow { pane, vis_index: row, mods });
                            if cell.double_clicked() {
                                events.push(Ev::OpenEntry { pane, path: entry.path.clone() });
                            }
                        } else {
                            // 祖先列里的文件：跳到它所在的目录并选中它。
                            events.push(Ev::Reveal(entry.path.clone()));
                        }
                    }
                });
            }
        });
    });
    ui.add_space(2.0);
}

/// 列表上方的汇总：左边「N 项目 / 已选择」，右边「已选大小 / 总大小」。
pub(super) fn summary_row(app: &FolioApp, ui: &mut Ui, pane: usize) {
    let palette = app.palette();
    let tab = &app.panes[pane].tabs[app.panes[pane].active_index()];
    let visible = model::visible_indices(&tab.entries, &tab.filter);
    let stats = model::selection_stats(tab);
    let left = oclayout::summary_left(tab.entries.len(), visible.len(), !tab.filter.is_empty(), stats.count);
    let total = oclayout::total_bytes(&tab.entries, &visible);
    let right = oclayout::summary_right(total, (stats.count > 0).then_some((stats.bytes, stats.partial)));
    let height = ui.text_style_height(&egui::TextStyle::Small) + 6.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
    let font = egui::TextStyle::Small.resolve(ui.style());
    ui.painter().text(
        egui::pos2(rect.left() + 8.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        left,
        font.clone(),
        palette.dim,
    );
    ui.painter().text(
        egui::pos2(rect.right() - 8.0, rect.center().y),
        egui::Align2::RIGHT_CENTER,
        right,
        font,
        palette.dim,
    );
}

/// 列表区顶部居中的大号目录名，很淡，画在行的下面。
pub(super) fn watermark(app: &FolioApp, ui: &Ui, rect: Rect, path: &std::path::Path) {
    let palette = app.palette();
    let text = oclayout::watermark_text(path, app.home.as_deref());
    if text.is_empty() || rect.height() < 80.0 {
        return;
    }
    let size = (rect.width() / 9.0).clamp(28.0, 72.0);
    let alpha = if palette.dark { 0.06 } else { 0.08 };
    ui.painter().with_clip_rect(rect).text(
        egui::pos2(rect.center().x, rect.top() + size * 0.9),
        egui::Align2::CENTER_CENTER,
        text,
        egui::FontId::new(size, egui::FontFamily::Proportional),
        palette.text.gamma_multiply(alpha),
    );
}

/// 侧栏「驱动器」：每个卷一行，名字、用量文字，下面一条细用量条。
pub(super) fn drive_rows(app: &FolioApp, ui: &mut Ui, events: &mut Vec<Ev>, palette: &Palette, metrics: Metrics, current: &std::path::Path) {
    for volume in &app.volumes {
        let label = if volume.removable { format!("{} · 可移动", volume.label) } else { volume.label.clone() };
        let state = app.capacity.get(&volume.mount);
        let (usage, ratio) = match &state {
            crate::capacity::State::Ready(cap) => (
                oclayout::usage_text(cap.total.saturating_sub(cap.free), cap.total),
                Some(crate::capacity::used_ratio(cap)),
            ),
            crate::capacity::State::Hung => ("无响应".to_string(), None),
            _ => (String::new(), None),
        };
        let width = ui.available_width().max(40.0);
        let height = metrics.place + 6.0;
        let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
        let selected = current == volume.mount;
        let fill = if selected {
            palette.selection
        } else if response.hovered() {
            palette.hover
        } else {
            Color32::TRANSPARENT
        };
        if fill != Color32::TRANSPARENT {
            ui.painter().rect_filled(rect, CornerRadius::same(8), fill);
        }
        let text_color = if selected { theme::selected_text(palette) } else { palette.text };
        let icon_side = (metrics.body + 2.0).min(height - 10.0);
        let icon_rect = Rect::from_center_size(egui::pos2(rect.left() + 10.0 + icon_side * 0.5, rect.top() + height * 0.4), Vec2::splat(icon_side));
        icons::paint(ui.painter(), icon_rect, Icon::Drive, if selected { text_color } else { place_tint(palette, Icon::Drive, "") });
        let text_left = icon_rect.right() + 9.0;
        let small = egui::TextStyle::Small.resolve(ui.style());
        let usage_g = ui.painter().layout_no_wrap(usage.clone(), small, palette.dim);
        let name_room = (rect.right() - 8.0 - usage_g.size().x - 6.0 - text_left).max(20.0);
        let chars = (name_room / (metrics.body * 0.93).max(10.0)).floor().max(3.0) as usize;
        ui.painter().text(
            egui::pos2(text_left, icon_rect.center().y),
            egui::Align2::LEFT_CENTER,
            model::ellipsize(&label, chars),
            egui::TextStyle::Body.resolve(ui.style()),
            text_color,
        );
        ui.painter().galley(
            egui::pos2(rect.right() - 8.0 - usage_g.size().x, icon_rect.center().y - usage_g.size().y * 0.5),
            usage_g,
            palette.dim,
        );
        if let Some(ratio) = ratio {
            let bar = Rect::from_min_max(
                egui::pos2(text_left, rect.bottom() - 7.0),
                egui::pos2(rect.right() - 8.0, rect.bottom() - 4.0),
            );
            ui.painter().rect_filled(bar, CornerRadius::same(2), theme::mix(palette.border, palette.bg, 0.3));
            let fill_color = if ratio > 0.9 { palette.danger } else { theme::mix(palette.accent, palette.cool, 0.4) };
            let mut used = bar;
            used.set_right(bar.left() + bar.width() * ratio.clamp(0.0, 1.0));
            ui.painter().rect_filled(used, CornerRadius::same(2), fill_color);
        }
        let response = response.on_hover_text(format!("{}\n{}", volume.mount.display(), volume.device));
        if response.clicked() {
            events.push(Ev::Go { pane: app.active, path: volume.mount.clone() });
        }
        if let Some(payload) = response.dnd_release_payload::<Vec<std::path::PathBuf>>() {
            let copy = ui.input(|input| input.modifiers.command);
            events.push(Ev::Drop { paths: (*payload).clone(), dest: volume.mount.clone(), copy });
        }
        response.context_menu(|ui| {
            if menu_item(ui, Icon::Back, "在左栏打开") {
                events.push(Ev::Go { pane: 0, path: volume.mount.clone() });
            }
            if menu_item(ui, Icon::Forward, "在右栏打开") {
                events.push(Ev::Go { pane: 1, path: volume.mount.clone() });
            }
            if volume.removable && menu_item(ui, Icon::Eject, "弹出") {
                events.push(Ev::Eject(volume.mount.clone()));
            }
        });
    }
}

/// 侧栏图标的颜色：主目录蓝、图片粉、下载绿…（仿 OneCommander 的彩色图标），
/// 和主题的文字色混一点，浅色主题下也不刺眼。
pub(super) fn place_tint(palette: &Palette, icon: Icon, alias: &str) -> Color32 {
    let (r, g, b) = match (icon, alias) {
        (Icon::Home, _) => (110, 170, 240),
        (Icon::Drive, _) => (150, 160, 236),
        (Icon::Star | Icon::StarFilled, _) => (236, 190, 90),
        (Icon::Network, _) => (128, 206, 140),
        (Icon::Clock, _) => (170, 176, 190),
        (Icon::Image, _) => (226, 130, 170),
        (Icon::Download, _) => (128, 206, 140),
        (Icon::Note, _) => (110, 190, 220),
        (Icon::AppGrid, _) => (236, 168, 104),
        _ => (226, 190, 110),
    };
    theme::mix(Color32::from_rgb(r, g, b), palette.text, if palette.dark { 0.1 } else { 0.35 })
}

/// 常用位置按名字配图标。
pub(super) fn place_icon(alias: &str) -> Icon {
    match alias {
        "桌面" => Icon::AppGrid,
        "文档" => Icon::Note,
        "下载" => Icon::Download,
        "图片" => Icon::Image,
        _ => Icon::Folder,
    }
}

/// 侧栏「收藏」下面的「新建分组」：输入组名，把当前目录放进去。
pub(super) fn new_group_button(app: &FolioApp, ui: &mut Ui, events: &mut Vec<Ev>, palette: &Palette) {
    let response = ui
        .add(Button::new(RichText::new("＋ 新建分组").small().color(palette.dim)).frame(false))
        .on_hover_text("新建一个收藏分组，并把当前目录放进去");
    let buffer_id = Id::unique("fav-new-group");
    let current = app.current_path(app.active);
    egui::Popup::menu(&response).show(|ui| {
        let mut text: String = ui.data(|data| data.get_temp(buffer_id)).unwrap_or_default();
        let edit = ui.add(TextEdit::singleline(&mut text).hint_text("分组名").desired_width(160.0));
        if !edit.has_focus() && !edit.lost_focus() {
            edit.request_focus();
        }
        ui.data_mut(|data| data.insert_temp(buffer_id, text.clone()));
        let taken = app.favorites.iter().any(|f| f.group == text.trim());
        let ok_name = !text.trim().is_empty() && !taken;
        if taken {
            ui.label(RichText::new("已有同名分组").small().color(palette.danger));
        }
        let enter = edit.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
        ui.horizontal(|ui| {
            if (ui.add_enabled(ok_name, Button::new("新建")).clicked() || enter) && ok_name {
                events.push(Ev::NewFavGroup { name: text.trim().to_string(), path: current.clone() });
                ui.data_mut(|data| data.remove::<String>(buffer_id));
                ui.close();
            }
            if ui.button("取消").clicked() {
                ui.data_mut(|data| data.remove::<String>(buffer_id));
                ui.close();
            }
        });
    });
}

/// 状态栏左下角的一排图标：设置、快捷键、侧栏、搜索、预览、新窗口。
pub(super) fn icon_strip(app: &FolioApp, ui: &mut Ui, events: &mut Vec<Ev>) {
    let palette = app.palette();
    if icon_button(ui, &palette, Icon::Gear, "设置", app.show_settings).clicked() {
        events.push(Ev::Settings(crate::settings::Gesture::Gear));
    }
    if icon_button(ui, &palette, Icon::Keyboard, "快捷键  F1", app.show_help).clicked() {
        events.push(Ev::ToggleHelp);
    }
    let side_tip = if app.hide_sidebar { "侧栏：显示 (F9)" } else { "侧栏：收起 (F9)" };
    if icon_button(ui, &palette, Icon::Sidebar, side_tip, !app.hide_sidebar).clicked() {
        events.push(Ev::ToggleSidebar);
    }
    if icon_button(ui, &palette, Icon::Search, "搜索  Ctrl+Shift+F", app.show_search).clicked() {
        events.push(if app.show_search { Ev::CloseSearch } else { Ev::OpenSearch });
    }
    if icon_button(ui, &palette, Icon::Eye, "预览  空格", app.show_preview).clicked() {
        events.push(Ev::TogglePreview);
    }
    if icon_button(ui, &palette, Icon::Plus, "新窗口", false).clicked() {
        events.push(Ev::NewWindow);
    }
    divider(ui, &palette);
}

/// 设置 → 常规 / 视图 / 分栏 / 窗口：仿 OneCommander 的各块界面开关。
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_places_get_their_own_icons() {
        assert_eq!(place_icon("下载"), Icon::Download);
        assert_eq!(place_icon("图片"), Icon::Image);
        assert_eq!(place_icon("项目"), Icon::Folder);
    }

    #[test]
    fn tints_differ_between_places_and_stay_readable_on_light_themes() {
        let dark = &theme::PALETTES[0];
        assert_ne!(place_tint(dark, Icon::Home, ""), place_tint(dark, Icon::Star, ""));
        for item in theme::PALETTES {
            let tint = place_tint(item, Icon::Drive, "");
            assert_ne!(tint, item.panel, "{} 的图标和底色一样", item.name);
        }
    }
}
