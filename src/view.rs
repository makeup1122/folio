use eframe::egui::{
    self, Align, Button, CentralPanel, Color32, Context, CornerRadius, Frame, Id, Key, Label,
    Layout, Panel, Rect, RichText, ScrollArea, Sense, Stroke, StrokeKind, TextEdit, Ui,
    Vec2,
};

use crate::app::{Details, Ev, FolioApp};
use crate::icons::{self, Icon};
use crate::columns::Field;
use crate::model::{self, ClickMod, Entry, SortKey};
use crate::theme::{self, Metrics, Palette};

mod oc;
mod prefs_ui;

pub fn draw(app: &mut FolioApp, ui: &mut Ui) {
    let mut events = Vec::new();
    app.begin_fields();
    #[cfg(test)]
    events.append(&mut app.test_ui_events);
    let palette = app.palette();
    let margin = app.metrics().margin.round() as i8;
    let status = Panel::bottom("status")
        .frame(
            Frame::NONE
                .fill(palette.sidebar)
                .inner_margin(egui::Margin::symmetric(margin, (margin / 2).max(3))),
        )
        .show(ui, |ui| status_bar(app, ui, &mut events));
    let edge = status.response.rect;
    ui.painter()
        .hline(edge.x_range(), edge.top(), Stroke::new(1.0, palette.border));
    let window_w = ui.ctx().content_rect().width();
    if crate::layout::sidebar_shown(app.hide_sidebar, window_w) {
        Panel::left("sidebar")
            .resizable(true)
            .default_size(240.0)
            .min_size(200.0)
            .max_size(380.0)
            .frame(Frame::NONE.fill(palette.sidebar).inner_margin(margin))
            .show(ui, |ui| sidebar(app, ui, &mut events));
    }
    if app.show_preview && app.preview_docked {
        Panel::right("preview_dock")
            .resizable(true)
            .default_size(320.0)
            .min_size(220.0)
            .max_size(560.0)
            .frame(Frame::NONE.fill(palette.sidebar).inner_margin(margin))
            .show(ui, |ui| {
                preview_body(app, ui, &mut events, &palette, true);
            });
    }
    CentralPanel::default()
        .frame(Frame::NONE.fill(palette.bg).inner_margin(8))
        .show(ui, |ui| {
            if app.show_toolbar && !app.layout.pane_toolbar {
                let pane = app.active;
                let side = if app.single_pane { "" } else if pane == 0 { "（左栏）" } else { "（右栏）" };
                toolbar(app, ui, pane, side, &mut events);
                ui.add_space(4.0);
            }
            panes(app, ui, &mut events)
        });
    overlays(app, ui.ctx(), &mut events);
    let drag_paths = events
        .iter()
        .find_map(|event| match event {
            Ev::DragOffer(paths) => Some(paths.clone()),
            _ => None,
        })
        .or_else(|| app.drag_paths.clone());
    if let Some(paths) = drag_paths {
        let internal = events
            .iter()
            .any(|event| matches!(event, Ev::Drop { .. } | Ev::TabDrop { .. }));
        let primary_down = ui.input(|input| input.pointer.primary_down());
        if primary_down && !internal {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            let left = match app.drag_xid {
                Some(xid) => crate::sysdrag::pointer_left_window(xid),
                None => pointer_left_egui(ui),
            };
            if left {
                events.push(Ev::DragOutside(paths));
            }
        } else if ui.input(|input| input.pointer.any_released()) || internal {
            events.push(Ev::DragClear);
        }
    }
    let repaint = !events.is_empty();
    if crate::debugkeys::on() && !events.is_empty() {
        crate::debugkeys::log(format!("  ui→{:?} focus_after={:?}", events, ui.ctx().memory(|m| m.focused())));
    }
    for event in events {
        app.apply(event);
    }
    app.settle_typing(ui.ctx());
    if repaint {
        ui.ctx().request_repaint();
    }
}

/// 列表上方的一排图标按钮（仿 OneCommander 4），作用于当前焦点栏。
/// 两栏共用一条：放在两栏上面，按钮的对象跟着焦点栏走，悬停提示里写明是哪一栏。
fn toolbar(app: &FolioApp, ui: &mut Ui, pane: usize, side: &str, events: &mut Vec<Ev>) {
    let palette = app.palette();
    let tab = &app.panes[pane].tabs[app.panes[pane].active_index()];
    let selected = model::selected_ordered(tab).len();
    let rename_ok = crate::app::rename_target_of(tab).is_some();
    let on = crate::toolbar::enabled(selected, rename_ok, app.clip.is_some(), app.busy);
    let no_sel = "先选中文件";
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let mut button = |ui: &mut Ui, icon: Icon, tip: &str, enabled: bool, why: &str, event: Ev| {
            if tool_button(ui, &palette, icon, &format!("{tip}{side}"), enabled, why).clicked() {
                events.push(event);
            }
        };
        button(ui, Icon::FolderPlus, "新建文件夹  Ctrl+Shift+N", !app.busy, "正在进行文件操作", Ev::NewFolder(pane));
        button(ui, Icon::FilePlus, "新建文件  Ctrl+Alt+N", !app.busy, "正在进行文件操作", Ev::NewFile(pane));
        toolbar_sep(ui, &palette);
        button(ui, Icon::Copy, "复制  Ctrl+C", on.copy, no_sel, Ev::CopySel(pane));
        button(ui, Icon::Cut, "剪切  Ctrl+X", on.cut, no_sel, Ev::CutSel(pane));
        button(
            ui,
            Icon::Paste,
            "粘贴  Ctrl+V",
            on.paste,
            "Folio 的剪贴板是空的（从别的程序复制的文件用 Ctrl+V 粘贴）",
            Ev::Paste {
                pane,
                text: String::new(),
            },
        );
        toolbar_sep(ui, &palette);
        button(ui, Icon::Edit, "重命名  F2", on.rename, "选中一项才能重命名", Ev::BeginRename(pane));
        button(ui, Icon::Trash, "删除到回收站  Delete", on.delete, no_sel, Ev::Trash(pane));
        toolbar_sep(ui, &palette);
        button(ui, Icon::Link, "复制路径  Ctrl+Shift+C", true, "", Ev::CopyPath(pane));
        button(ui, Icon::Info, "属性  Ctrl+I", true, "", Ev::ShowDetails(pane));
        button(ui, Icon::Refresh, "刷新", true, "", Ev::Refresh(pane));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let menu = icon_button(ui, &palette, Icon::Menu, "菜单：设置、列表字段…", app.show_settings);
            egui::Popup::menu(&menu).show(|ui| settings_menu(app, ui, events));
        });
    });
}

/// 工具栏最右边 ☰ 菜单：设置的各个分区，加几个常用开关。
fn settings_menu(app: &FolioApp, ui: &mut Ui, events: &mut Vec<Ev>) {
    use crate::settings::Section;
    let mut g = MenuGroups::default();
    if g.item(ui, Icon::Gear, "设置…") {
        events.push(Ev::OpenSettings(Section::General));
    }
    if g.item(ui, Icon::ViewList, "列表字段…") {
        events.push(Ev::OpenSettings(Section::Columns));
    }
    if g.item(ui, Icon::Folder, "主题与外观…") {
        events.push(Ev::OpenSettings(Section::Theme));
    }
    g.group();
    let hidden = if app.show_hidden { "不显示隐藏文件" } else { "显示隐藏文件" };
    if g.item(ui, Icon::Eye, hidden) {
        events.push(Ev::ToggleHidden);
    }
    if g.item(ui, Icon::Close, "隐藏工具栏") {
        events.push(Ev::SetShowToolbar(false));
    }
    if g.item(ui, Icon::Keyboard, "快捷键  F1") {
        events.push(Ev::ToggleHelp);
    }
}

fn toolbar_sep(ui: &mut Ui, palette: &Palette) {
    let height = (ui.spacing().interact_size.y + 2.0).max(24.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(9.0, height), Sense::hover());
    ui.painter().vline(
        rect.center().x,
        rect.y_range().shrink(5.0),
        Stroke::new(1.0, palette.border),
    );
}

/// 工具栏按钮：和 `icon_button` 一样的外观，不能用时图标变淡、不响应点击，悬停说明原因。
fn tool_button(ui: &mut Ui, palette: &Palette, icon: Icon, tip: &str, enabled: bool, why: &str) -> egui::Response {
    if enabled {
        return icon_button(ui, palette, icon, tip, false);
    }
    let side = (ui.spacing().interact_size.y + 2.0).max(24.0);
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
    let color = palette.dim.gamma_multiply(0.45);
    icons::paint(ui.painter(), rect.shrink((side * 0.2).round()), icon, color);
    response.on_hover_text(format!("{tip}\n{why}"))
}

fn status_bar(app: &FolioApp, ui: &mut Ui, events: &mut Vec<Ev>) {
    let palette = app.palette();
    ui.horizontal(|ui| {
        if app.layout.icon_strip {
            oc::icon_strip(app, ui, events);
        } else if icon_button(ui, &palette, Icon::Gear, "设置", app.show_settings).clicked() {
            events.push(Ev::Settings(crate::settings::Gesture::Gear));
        }
        if app.busy {
            ui.spinner();
            let (done, total, current) = app.op_progress.snapshot();
            if total > 0 {
                let frac = (done as f32 / total as f32).clamp(0.0, 1.0);
                let bar = egui::ProgressBar::new(frac)
                    .desired_width(120.0)
                    .text(format!("{done}/{total}"));
                ui.add(bar);
            }
            if !current.is_empty() {
                ui.label(RichText::new(&current).small().color(palette.dim));
            }
            if ui.add(Button::new(RichText::new("取消").small())).clicked() {
                events.push(Ev::CancelOp);
            }
            ui.ctx().request_repaint();
        }
        let color = if app.status_error {
            palette.danger
        } else {
            palette.dim
        };
        let status = ui.add(
            egui::Label::new(RichText::new(&app.status).small().color(color))
                .truncate()
                .sense(egui::Sense::click()),
        );
        if status.on_hover_text("点击查看最近的消息").clicked() {
            events.push(Ev::ToggleNotices);
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let unread = app.notices.unread_errors;
            let tip = if unread > 0 {
                format!("消息：{unread} 条未读错误")
            } else {
                "消息：最近的状态消息和错误".to_string()
            };
            let bell = icon_button(ui, &palette, Icon::Bell, &tip, app.show_notices);
            if unread > 0 && !app.show_notices {
                let dot = bell.rect.right_top() + Vec2::new(-7.0, 7.0);
                ui.painter().circle_filled(dot, 4.0, palette.danger);
                ui.painter()
                    .circle_stroke(dot, 4.0, Stroke::new(1.5, palette.sidebar));
            }
            if bell.clicked() {
                events.push(Ev::ToggleNotices);
            }
            if !app.layout.icon_strip
                && icon_button(ui, &palette, Icon::Keyboard, "快捷键  F1", app.show_help).clicked()
            {
                events.push(Ev::ToggleHelp);
            }
            let pane_tip = if app.single_pane {
                "单栏：点一下恢复双栏 (F8)"
            } else {
                "双栏：点一下折成只显示当前栏 (F8)"
            };
            let pane_icon = if app.single_pane { Icon::SinglePane } else { Icon::DualPane };
            if icon_button(ui, &palette, pane_icon, pane_tip, false).clicked() {
                events.push(Ev::ToggleSinglePane);
            }
            let side_tip = if app.hide_sidebar { "侧栏：显示 (F9)" } else { "侧栏：收起 (F9)" };
            if !app.layout.icon_strip
                && icon_button(ui, &palette, Icon::Sidebar, side_tip, !app.hide_sidebar).clicked()
            {
                events.push(Ev::ToggleSidebar);
            }
            divider(ui, &palette);
            let pane = &app.panes[app.active];
            let tab = &pane.tabs[pane.active_index()];
            let total = tab.entries.len();
            let shown = model::visible_indices(&tab.entries, &tab.filter).len();
            let text = if tab.filter.is_empty() {
                format!("{total} 项")
            } else {
                format!("显示 {shown} / {total}")
            };
            ui.label(RichText::new(text).small().color(palette.dim));
            match app.capacity.get(&app.mount_of(&tab.path)) {
                crate::capacity::State::Ready(cap) => {
                    ui.label(
                        RichText::new(format!("可用 {}", model::format_size(cap.free)))
                            .small()
                            .color(palette.dim),
                    )
                    .on_hover_text(format!(
                        "共 {} · 已用 {:.0}%",
                        model::format_size(cap.total),
                        crate::capacity::used_ratio(&cap) * 100.0
                    ));
                }
                crate::capacity::State::Hung => {
                    ui.label(RichText::new("卷无响应").small().color(palette.danger))
                        .on_hover_text("查询可用空间超过 2 秒没有返回，可能是网络挂载断了");
                }
                _ => {}
            }
            let stats = model::selection_stats(tab);
            if stats.count > 0 {
                let mark = if stats.partial { "~" } else { "" };
                ui.label(
                    RichText::new(format!(
                        "已选 {} · {mark}{}",
                        stats.count,
                        model::format_size(stats.bytes)
                    ))
                    .small()
                    .color(theme::selected_text(&palette)),
                );
            }
        });
    });
}

/// 状态栏里分隔两组内容的一条短竖线。
fn divider(ui: &mut Ui, palette: &Palette) {
    let height = ui.spacing().interact_size.y * 0.6;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(9.0, height), Sense::hover());
    ui.painter()
        .vline(rect.center().x, rect.y_range(), Stroke::new(1.0, palette.border));
}

fn sidebar(app: &FolioApp, ui: &mut Ui, events: &mut Vec<Ev>) {
    let palette = app.palette();
    let metrics = app.metrics();
    let current = app.current_path(app.active);
    ui.spacing_mut().item_spacing.y = 2.0;
    let order = crate::sidebar::normalize(&app.sidebar_order);
    ScrollArea::vertical()
        .id_salt("sidebar")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let mut first = true;
            for key in order {
                let shown = match key {
                    "mounts" => app.prefs.show_drives && (sidebar_mounts_any(app) || (app.layout.drive_bars && !app.volumes.is_empty())),
                    "network" => app.prefs.show_network,
                    "recent" => app.prefs.show_history && !app.recent.is_empty(),
                    _ => true,
                };
                if !shown {
                    continue;
                }
                if !first {
                    ui.add_space(metrics.gap);
                }
                first = false;
                let section = ui.scope(|ui| {
                    sidebar_section_header(ui, &palette, key);
                    match key {
                        "places" => sidebar_places(app, ui, events, &palette, metrics, &current),
                        "mounts" => sidebar_mounts(app, ui, events, &palette, metrics, &current),
                        "network" => sidebar_network(ui, events, &palette, metrics),
                        "favorites" => sidebar_favorites(app, ui, events, &palette, metrics, &current),
                        "recent" => sidebar_recent(app, ui, events, &palette, metrics, &current),
                        _ => {}
                    }
                });
                sidebar_section_drop(ui, &palette, key, section.response.rect, events);
            }
        });
}

/// 可拖动的分区标题：按住标题拖到别的分区上就换位置。
fn sidebar_section_header(ui: &mut Ui, palette: &Palette, key: &'static str) {
    ui.add_space(4.0);
    let width = ui.available_width().max(40.0);
    let height = ui.text_style_height(&egui::TextStyle::Small) + 4.0;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::drag());
    response.dnd_set_drag_payload(crate::sidebar::SectionDrag(key));
    let dragging = response.dragged();
    let color = if dragging || response.hovered() { palette.text } else { palette.dim };
    let font = egui::FontId::new(ui.text_style_height(&egui::TextStyle::Small), egui::FontFamily::Proportional);
    ui.painter().text(
        egui::pos2(rect.left() + 6.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        crate::sidebar::title(key),
        font,
        color,
    );
    if response.hovered() || dragging {
        // 右侧画个抓手，提示可以拖。
        for col in 0..2 {
            for row in 0..3 {
                let center = egui::pos2(
                    rect.right() - 8.0 - col as f32 * 4.0,
                    rect.center().y - 4.0 + row as f32 * 4.0,
                );
                ui.painter().circle_filled(center, 1.2, palette.dim);
            }
        }
    }
    response.on_hover_text("拖动可调整分区顺序");
    ui.add_space(2.0);
}

/// 分区作为放置目标：拖着别的分区标题经过时画插入线，松手时发事件。
fn sidebar_section_drop(ui: &mut Ui, palette: &Palette, key: &'static str, rect: Rect, events: &mut Vec<Ev>) {
    let Some(payload) = egui::DragAndDrop::payload::<crate::sidebar::SectionDrag>(ui.ctx()) else {
        return;
    };
    if payload.0 == key {
        return;
    }
    let Some(pos) = ui.ctx().pointer_hover_pos() else {
        return;
    };
    if !rect.contains(pos) {
        return;
    }
    let after = pos.y > rect.center().y;
    let y = if after { rect.bottom() + 1.0 } else { rect.top() - 1.0 };
    ui.painter().hline(rect.x_range(), y, Stroke::new(2.0, palette.accent));
    if ui.input(|input| input.pointer.any_released()) {
        if let Some(payload) = egui::DragAndDrop::take_payload::<crate::sidebar::SectionDrag>(ui.ctx()) {
            events.push(Ev::SidebarMove {
                key: payload.0.to_string(),
                target: key.to_string(),
                after,
            });
        }
    }
}

fn sidebar_places(
    app: &FolioApp,
    ui: &mut Ui,
    events: &mut Vec<Ev>,
    palette: &Palette,
    metrics: Metrics,
    current: &std::path::Path,
) {
    for place in &app.places {
        let is_root = place.path == std::path::Path::new("/");
        // 用量条打开时「/」已经在驱动器里了，位置里不再重复。
        if is_root && app.layout.drive_bars && app.volumes.iter().any(|v| v.mount == place.path) {
            continue;
        }
        let icon = if app.home.as_deref() == Some(place.path.as_path()) {
            Icon::Home
        } else if is_root {
            Icon::Drive
        } else {
            oc::place_icon(&place.alias)
        };
        place_row(ui, palette, metrics, icon, &place.alias, &place.path, current, false, "", app.active, events, false);
    }
}

fn sidebar_extra_volumes(app: &FolioApp) -> Vec<crate::mounts::Volume> {
    app.volumes
        .iter()
        .filter(|volume| app.places.iter().all(|place| place.path != volume.mount))
        .cloned()
        .collect()
}

fn sidebar_mounts_any(app: &FolioApp) -> bool {
    app.volumes
        .iter()
        .any(|volume| app.places.iter().all(|place| place.path != volume.mount))
}

fn sidebar_mounts(
    app: &FolioApp,
    ui: &mut Ui,
    events: &mut Vec<Ev>,
    palette: &Palette,
    metrics: Metrics,
    current: &std::path::Path,
) {
    if app.layout.drive_bars {
        oc::drive_rows(app, ui, events, palette, metrics, current);
        return;
    }
    for volume in &sidebar_extra_volumes(app) {
        let mut alias = if volume.removable {
            format!("{} · 可移动", volume.label)
        } else {
            volume.label.clone()
        };
        let state = app.capacity.get(&volume.mount);
        if let Some(text) = crate::capacity::label(&state) {
            alias = format!("{alias} · {text}");
        }
        place_row(ui, palette, metrics, Icon::Drive, &alias, &volume.mount, current, false, "", app.active, events, volume.removable);
    }
}

fn sidebar_network(ui: &mut Ui, events: &mut Vec<Ev>, palette: &Palette, metrics: Metrics) {
    let (network, _, _) = nav_row(ui, palette, metrics, Icon::Network, "发现网络共享…", false, false, false);
    if network
        .on_hover_text("用 avahi 找局域网里的 SMB、SFTP、NFS 等共享，可随时取消")
        .clicked()
    {
        events.push(Ev::OpenNetwork);
    }
}

fn sidebar_recent(
    app: &FolioApp,
    ui: &mut Ui,
    events: &mut Vec<Ev>,
    palette: &Palette,
    metrics: Metrics,
    current: &std::path::Path,
) {
    egui::CollapsingHeader::new(RichText::new(format!("{} 处", app.recent.len().min(RECENT_SHOWN))).small().color(palette.dim))
        .id_salt("recent")
        .default_open(true)
        .show(ui, |ui| {
            for path in app.recent.iter().take(RECENT_SHOWN) {
                let alias = model::ellipsize(&model::folder_title(path, app.home.as_deref()), 24);
                place_row(ui, palette, metrics, Icon::Clock, &alias, path, current, false, "", app.active, events, false);
            }
            if ui
                .add(Button::new(RichText::new("清除最近").small().color(palette.dim)).frame(false))
                .clicked()
            {
                events.push(Ev::ClearRecent);
            }
        });
}

fn sidebar_favorites(
    app: &FolioApp,
    ui: &mut Ui,
    events: &mut Vec<Ev>,
    palette: &Palette,
    metrics: Metrics,
    current: &std::path::Path,
) {
    if app.favorites.is_empty() {
        egui::Frame::NONE
            .inner_margin(egui::Margin { left: 6, right: 4, top: 0, bottom: 0 })
            .show(ui, |ui| {
                ui.label(RichText::new("还没有收藏").small().color(palette.dim));
                ui.label(RichText::new("打开目录后点地址栏右边的星号").small().color(palette.dim));
            });
    }
    for (label, items) in crate::fav::grouped(&app.favorites) {
        if !label.is_empty() {
            ui.add_space(2.0);
            let raw = items.first().map(|favorite| favorite.group.clone()).unwrap_or_default();
            fav_group_header(app, ui, events, palette, &label, &raw);
        }
        for favorite in items {
            place_row(ui, palette, metrics, Icon::Star, &favorite.alias, &favorite.path, current, true, &favorite.group, app.active, events, false);
        }
    }
    oc::new_group_button(app, ui, events, palette);
}

/// 收藏分组标题：右键「重命名分组」，输入框里校验（不能为空、不能重名）。
fn fav_group_header(app: &FolioApp, ui: &mut Ui, events: &mut Vec<Ev>, palette: &Palette, label: &str, raw: &str) {
    let response = ui
        .add(egui::Label::new(RichText::new(label).small().color(palette.dim)).sense(Sense::click()))
        .on_hover_text("右键可重命名分组");
    let buffer_id = ui.scope_id().with(("fav-group-rename", raw.to_string()));
    if response.secondary_clicked() {
        // 每次打开菜单都从当前名字开始编辑。
        let start = if raw.is_empty() { String::new() } else { raw.to_string() };
        ui.data_mut(|data| data.insert_temp(buffer_id, start));
    }
    response.context_menu(|ui| {
        menu_label(ui, Icon::Edit, RichText::new("重命名分组").strong());
        let mut text: String = ui.data(|data| data.get_temp(buffer_id)).unwrap_or_default();
        let edit = ui.add(
            TextEdit::singleline(&mut text)
                .hint_text("新的分组名")
                .desired_width(160.0),
        );
        if !edit.has_focus() && !edit.lost_focus() {
            edit.request_focus();
        }
        ui.data_mut(|data| data.insert_temp(buffer_id, text.clone()));
        let check = crate::fav::validate_group_name(&app.favorites, raw, &text);
        // 刚打开还没改时不报「没有变化」，其余错误直接显示在输入框下面。
        if let Err(err) = &check {
            if text.trim() != raw {
                ui.label(RichText::new(err).small().color(palette.danger));
            }
        }
        let enter = edit.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
        ui.horizontal(|ui| {
            let ok = ui.add_enabled(check.is_ok(), Button::new("确定")).clicked();
            if (ok || enter) && check.is_ok() {
                events.push(Ev::RenameFavGroup {
                    old: raw.to_string(),
                    new: text.clone(),
                });
                ui.data_mut(|data| data.remove::<String>(buffer_id));
                ui.close();
            }
            if ui.add(Button::new("取消")).clicked() {
                ui.data_mut(|data| data.remove::<String>(buffer_id));
                ui.close();
            }
        });
    });
}

/// 收藏行既是拖动源也是放置目标：拖着别的收藏经过时画插入线，松手时发 FavMove。
fn fav_drag_target(
    ui: &mut Ui,
    palette: &Palette,
    response: &egui::Response,
    path: &std::path::Path,
    events: &mut Vec<Ev>,
) {
    response.dnd_set_drag_payload(crate::fav::FavDrag(path.to_path_buf()));
    let Some(payload) = egui::DragAndDrop::payload::<crate::fav::FavDrag>(ui.ctx()) else {
        return;
    };
    if payload.0 == path {
        return;
    }
    let Some(pos) = ui.ctx().pointer_hover_pos() else {
        return;
    };
    let rect = response.rect;
    if !rect.contains(pos) {
        return;
    }
    let after = pos.y > rect.center().y;
    let y = if after { rect.bottom() } else { rect.top() };
    ui.painter().hline(rect.x_range(), y, Stroke::new(2.0, palette.accent));
    if ui.input(|input| input.pointer.any_released()) {
        if let Some(payload) = egui::DragAndDrop::take_payload::<crate::fav::FavDrag>(ui.ctx()) {
            events.push(Ev::FavMove {
                path: payload.0.clone(),
                target: path.to_path_buf(),
                after,
            });
        }
    }
}

/// 侧栏里最多列出几条最近位置。完整记录按设置里的上限保存。
const RECENT_SHOWN: usize = 10;

/// 关于：版本号随每次提交自动变化（见 build.rs）。
pub(super) fn settings_about(app: &FolioApp, ui: &mut Ui) {
    let palette = app.palette();
    caption(ui, &palette, "Folio");
    ui.label("双栏文件管理器，操作习惯靠近 OneCommander，但与它没有从属关系。");
    ui.add_space(6.0);
    let unknown = || "未知（构建时没有 git）".to_string();
    let rows = [
        ("版本", crate::version::full()),
        ("提交", crate::version::commit().unwrap_or_else(unknown)),
        ("提交时间", crate::version::commit_date().unwrap_or_else(unknown)),
        ("构建时间", crate::version::build_date().unwrap_or_else(|| "未知".to_string())),
    ];
    egui::Grid::new("about-grid").num_columns(2).spacing([16.0, 6.0]).show(ui, |ui| {
        for (key, value) in rows {
            ui.label(RichText::new(key).color(palette.dim));
            ui.label(RichText::new(value).monospace());
            ui.end_row();
        }
    });
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        if ui.add(Button::new("复制版本信息").small()).clicked() {
            ui.ctx().copy_text(format!("Folio {}", crate::version::full()));
        }
    });
    ui.label(
        RichText::new("版本号是 0.1.<提交数>，每次提交自动加一；括号里是提交哈希，带 -dirty 表示构建时有没提交的改动。")
            .small()
            .color(palette.dim),
    );
}

/// 列表字段：哪些列显示、什么顺序。
pub(super) fn settings_columns(app: &FolioApp, ui: &mut Ui, events: &mut Vec<Ev>) {
    let palette = app.palette();
    let fields = app.fields();
    let target = if app.custom_views.iter().any(|view| view.name == app.active_view) {
        format!("正在用自定义视图「{}」，改的是这个视图的列。", app.active_view)
    } else {
        "勾选要显示的列，用 ↑↓ 调整顺序（名称总在最前）。表头右键也能改。".to_string()
    };
    caption(ui, &palette, &target);
    ui.add_space(4.0);
    // 先列出已显示的（按顺序），再列出没显示的。
    let hidden: Vec<Field> = Field::ALL.into_iter().filter(|field| !fields.contains(field)).collect();
    for field in fields.iter().copied().chain(hidden) {
        ui.horizontal(|ui| {
            let mut on = fields.contains(&field);
            let locked = field == Field::Name;
            let response = ui.add_enabled(!locked, egui::Checkbox::new(&mut on, field.label()));
            if response.changed() {
                let mut next = fields.clone();
                crate::columns::toggle(&mut next, field);
                events.push(Ev::SetFields(next));
            }
            if locked {
                ui.label(RichText::new("总是显示").small().color(palette.dim));
            }
            if fields.contains(&field) && !locked {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    for (delta, text, tip) in [(1isize, "↓", "往后移"), (-1, "↑", "往前移")] {
                        let enabled = crate::columns::can_shift(&fields, field, delta);
                        if ui
                            .add_enabled(enabled, Button::new(text).small())
                            .on_hover_text(tip)
                            .clicked()
                        {
                            let mut next = fields.clone();
                            crate::columns::shift(&mut next, field, delta);
                            events.push(Ev::SetFields(next));
                        }
                    }
                });
            }
        });
    }
    ui.add_space(4.0);
    caption(ui, &palette, "栏太窄时从最后一列开始藏，名称始终留下。");
    ui.horizontal(|ui| {
        if ui.add(Button::new("恢复默认").small()).clicked() {
            events.push(Ev::SetFields(crate::columns::default_fields()));
        }
        if ui.add(Button::new("自定义视图…").small()).clicked() {
            events.push(Ev::OpenCustomView);
        }
    });
    ui.add_space(4.0);
    let mut hide = app.hide_columns;
    if ui.checkbox(&mut hide, "临时只显示名称（F7）").changed() {
        events.push(Ev::ToggleColumns);
    }
}

fn caption(ui: &mut Ui, palette: &Palette, text: &str) {
    ui.label(RichText::new(text).small().color(palette.dim));
}

/// 侧栏里的一行：左边图标，文字左对齐；悬停浅底，选中淡强调色底。
/// `closable` 时在右侧留一个悬停才出现的 ×。
/// `pane_btns` 时再留悬停出现的 1/2，分别在左栏/右栏打开。
/// 返回：(整行响应, 是否点了×, 点了哪个栏按钮 Some(0|1))。
fn nav_row(
    ui: &mut Ui,
    palette: &Palette,
    metrics: Metrics,
    icon: Icon,
    label: &str,
    selected: bool,
    closable: bool,
    pane_btns: bool,
) -> (egui::Response, bool, Option<usize>) {
    let width = ui.available_width().max(40.0);
    let height = metrics.place;
    // 可关闭的就是收藏，收藏行还能拖动排序。
    let sense = if closable { Sense::click_and_drag() } else { Sense::click() };
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), sense);
    let btn = (height - 8.0).clamp(16.0, 22.0);
    let gap = 2.0;
    let mut right = rect.right() - 4.0;
    let close_rect = if closable {
        let r = Rect::from_center_size(
            egui::pos2(right - btn * 0.5, rect.center().y),
            Vec2::splat(btn),
        );
        right = r.left() - gap;
        Some(r)
    } else {
        None
    };
    let (one_rect, two_rect) = if pane_btns {
        let two = Rect::from_center_size(
            egui::pos2(right - btn * 0.5, rect.center().y),
            Vec2::splat(btn),
        );
        right = two.left() - gap;
        let one = Rect::from_center_size(
            egui::pos2(right - btn * 0.5, rect.center().y),
            Vec2::splat(btn),
        );
        right = one.left() - gap;
        (Some(one), Some(two))
    } else {
        (None, None)
    };
    let close = close_rect.map(|r| ui.interact(r, response.id.with("close"), Sense::click()));
    let one = one_rect.map(|r| ui.interact(r, response.id.with("pane1"), Sense::click()));
    let two = two_rect.map(|r| ui.interact(r, response.id.with("pane2"), Sense::click()));
    let hovered = response.hovered()
        || close.as_ref().is_some_and(|c| c.hovered())
        || one.as_ref().is_some_and(|c| c.hovered())
        || two.as_ref().is_some_and(|c| c.hovered());
    let fill = if selected {
        palette.selection
    } else if hovered {
        palette.hover
    } else {
        Color32::TRANSPARENT
    };
    if fill != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, CornerRadius::same(8), fill);
    }
    let (icon_color, text_color) = if selected {
        let color = theme::selected_text(palette);
        (color, color)
    } else {
        (oc::place_tint(palette, icon, label), palette.text)
    };
    let icon_side = (metrics.body + 2.0).min(height - 6.0);
    let icon_rect = Rect::from_center_size(
        egui::pos2(rect.left() + 10.0 + icon_side * 0.5, rect.center().y),
        Vec2::splat(icon_side),
    );
    icons::paint(ui.painter(), icon_rect, icon, icon_color);
    let text_left = icon_rect.right() + 9.0;
    let text_right = right.max(text_left + 8.0);
    let chars = ((text_right - text_left) / (metrics.body * 0.93).max(10.0))
        .floor()
        .max(3.0) as usize;
    ui.painter().text(
        egui::pos2(text_left, rect.center().y),
        egui::Align2::LEFT_CENTER,
        model::ellipsize(label, chars),
        egui::TextStyle::Body.resolve(ui.style()),
        text_color,
    );
    let mut closed = false;
    let mut open_pane = None;
    let font = egui::TextStyle::Small.resolve(ui.style());
    if hovered {
        if let (Some(r), Some(resp)) = (one_rect, one.as_ref()) {
            if resp.hovered() {
                ui.painter()
                    .rect_filled(r, CornerRadius::same(6), palette.border);
            }
            ui.painter().text(
                r.center(),
                egui::Align2::CENTER_CENTER,
                "1",
                font.clone(),
                palette.text,
            );
            if resp.clone().on_hover_text("在左栏打开").clicked() {
                open_pane = Some(0);
            }
        }
        if let (Some(r), Some(resp)) = (two_rect, two.as_ref()) {
            if resp.hovered() {
                ui.painter()
                    .rect_filled(r, CornerRadius::same(6), palette.border);
            }
            ui.painter().text(
                r.center(),
                egui::Align2::CENTER_CENTER,
                "2",
                font,
                palette.text,
            );
            if resp.clone().on_hover_text("在右栏打开").clicked() {
                open_pane = Some(1);
            }
        }
        if let (Some(r), Some(resp)) = (close_rect, close.as_ref()) {
            if resp.hovered() {
                ui.painter()
                    .rect_filled(r, CornerRadius::same(6), palette.border);
            }
            icons::paint(ui.painter(), r.shrink(3.0), Icon::Close, palette.dim);
            closed = resp.clone().on_hover_text("取消收藏").clicked();
        }
    }
    (response, closed, open_pane)
}

#[allow(clippy::too_many_arguments)]
fn place_row(
    ui: &mut Ui,
    palette: &Palette,
    metrics: Metrics,
    icon: Icon,
    alias: &str,
    path: &std::path::Path,
    current: &std::path::Path,
    removable: bool,
    group: &str,
    pane: usize,
    events: &mut Vec<Ev>,
    ejectable: bool,
) {
    let selected = path == current;
    {
        let (response, closed, open_pane) =
            nav_row(ui, palette, metrics, icon, alias, selected, removable, removable);
        if closed {
            events.push(Ev::RemoveFav(path.to_path_buf()));
        }
        if let Some(target) = open_pane {
            events.push(Ev::Go {
                pane: target,
                path: path.to_path_buf(),
            });
        }
        response.clone().on_hover_text(path.display().to_string());
        if response.clicked() && open_pane.is_none() && !closed {
            events.push(Ev::Go {
                pane,
                path: path.to_path_buf(),
            });
        }
        if removable {
            fav_drag_target(ui, palette, &response, path, events);
        }
        if let Some(payload) = response.dnd_release_payload::<Vec<std::path::PathBuf>>() {
            let copy = ui.input(|input| input.modifiers.command);
            events.push(Ev::Drop {
                paths: (*payload).clone(),
                dest: path.to_path_buf(),
                copy,
            });
        }
        response.context_menu(|ui| {
            let mut g = MenuGroups::default();
            if g.item(ui, Icon::Back, "在左栏打开") {
                events.push(Ev::Go {
                    pane: 0,
                    path: path.to_path_buf(),
                });
            }
            if g.item(ui, Icon::Forward, "在右栏打开") {
                events.push(Ev::Go {
                    pane: 1,
                    path: path.to_path_buf(),
                });
            }
            g.group();
            if removable && g.item(ui, Icon::Up, "上移") {
                events.push(Ev::FavNudge {
                    path: path.to_path_buf(),
                    up: true,
                });
            }
            if removable && g.item(ui, Icon::Down, "下移") {
                events.push(Ev::FavNudge {
                    path: path.to_path_buf(),
                    up: false,
                });
            }
            if removable {
                g.flush(ui);
                let mut edited = group.to_string();
                menu_label(ui, Icon::Folder, "分组");
                if ui
                    .add(TextEdit::singleline(&mut edited).desired_width(140.0))
                    .changed()
                {
                    events.push(Ev::FavGroup {
                        path: path.to_path_buf(),
                        group: edited,
                    });
                }
            }
            g.group();
            if ejectable && g.item(ui, Icon::Eject, "安全弹出") {
                events.push(Ev::Eject(path.to_path_buf()));
            }
            if removable && g.item(ui, Icon::Trash, "取消收藏") {
                events.push(Ev::RemoveFav(path.to_path_buf()));
            }
        });
        if response.dnd_hover_payload::<Vec<std::path::PathBuf>>().is_some() {
            ui.painter().rect_stroke(
                response.rect,
                CornerRadius::same(8),
                Stroke::new(1.5, palette.accent),
                StrokeKind::Inside,
            );
        }
    }
}

fn panes(app: &mut FolioApp, ui: &mut Ui, events: &mut Vec<Ev>) {
    let height = ui.available_height();
    let width = ui.available_width();
    let sash = crate::layout::SASH;
    let min = crate::layout::PANE_MIN;
    let shown = crate::layout::panes_shown(app.single_pane, width, app.active);
    if shown != [true, true] {
        let pane = if shown[0] { 0 } else { 1 };
        if !app.single_pane {
            ui.allocate_ui_with_layout(
                Vec2::new(width, height),
                Layout::top_down(Align::Min),
                |ui| draw_pane(app, ui, pane, events),
            );
            return;
        }
        // 手动折成单栏时，在藏起来的那一侧留一条窄分隔条，上面的按钮点一下就展开回双栏。
        let pane_w = (width - sash).max(0.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            if pane == 1 {
                sash_strip(app, ui, height, events, false);
            }
            ui.allocate_ui_with_layout(
                Vec2::new(pane_w, height),
                Layout::top_down(Align::Min),
                |ui| draw_pane(app, ui, pane, events),
            );
            if pane == 0 {
                sash_strip(app, ui, height, events, false);
            }
        });
        return;
    }
    let mut left_w = ((width - sash) * app.split).clamp(min, (width - sash - min).max(min));
    if width < min * 2.0 + sash {
        left_w = (width - sash) * 0.5;
    }
    let right_w = (width - sash - left_w).max(0.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.allocate_ui_with_layout(
            Vec2::new(left_w, height),
            Layout::top_down(Align::Min),
            |ui| draw_pane(app, ui, 0, events),
        );
        if let Some(delta) = sash_strip(app, ui, height, events, true) {
            let next = (left_w + delta) / (width - sash).max(1.0);
            app.split = next.clamp(0.18, 0.82);
        }
        ui.allocate_ui_with_layout(
            Vec2::new(right_w, height),
            Layout::top_down(Align::Min),
            |ui| draw_pane(app, ui, 1, events),
        );
    });
}

/// 两栏之间的分隔条：拖动改比例、双击回到一半，中间的小按钮折叠/展开另一栏。
/// 返回这一帧拖动的水平距离。
fn sash_strip(app: &mut FolioApp, ui: &mut Ui, height: f32, events: &mut Vec<Ev>, draggable: bool) -> Option<f32> {
    let palette = app.palette();
    let sense = if draggable { Sense::click_and_drag() } else { Sense::hover() };
    let response = ui.allocate_response(Vec2::new(crate::layout::SASH, height), sense);
    let rect = response.rect;
    let (top, bottom) = crate::layout::grip_span(rect.height());
    let grip = Rect::from_min_max(
        egui::pos2(rect.left(), rect.top() + top),
        egui::pos2(rect.right(), rect.top() + bottom),
    );
    let grip_response = ui
        .interact(grip, Id::unique("folio-sash-grip"), Sense::click())
        .on_hover_text(if app.single_pane { "展开另一栏 (F8)" } else { "折叠另一栏，只留当前栏 (F8)" });
    let grip_color = if grip_response.hovered() {
        palette.accent
    } else if response.hovered() || response.dragged() {
        palette.dim
    } else {
        palette.border
    };
    let pill = Rect::from_center_size(grip.center(), Vec2::new(4.0, grip.height()));
    ui.painter().rect_filled(pill, CornerRadius::same(2), grip_color);
    if grip_response.clicked() {
        events.push(Ev::ToggleSinglePane);
        return None;
    }
    if grip_response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        return None;
    }
    if !draggable {
        return None;
    }
    if response.double_clicked() {
        app.split = 0.5;
        return None;
    }
    if response.hovered() || response.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
    }
    response.dragged().then(|| response.drag_delta().x)
}

fn draw_pane(app: &mut FolioApp, ui: &mut Ui, pane: usize, events: &mut Vec<Ev>) {
    let palette = app.palette();
    let active = app.active == pane;
    let rect = Rect::from_min_size(
        ui.next_widget_position(),
        Vec2::new(ui.available_width(), ui.available_height()),
    );
    if ui.input(|input| input.pointer.any_pressed()) {
        if let Some(pos) = ui.input(|input| input.pointer.interact_pos()) {
            if rect.contains(pos) {
                events.push(Ev::Activate(pane));
                // 鼠标第 4/5 键：对指针下面这一栏后退、前进。
                for button in [egui::PointerButton::Extra1, egui::PointerButton::Extra2] {
                    if ui.input(|input| input.pointer.button_pressed(button)) {
                        match crate::layout::history_button(button) {
                            Some(true) => events.push(Ev::Back(pane)),
                            Some(false) => events.push(Ev::Forward(pane)),
                            None => {}
                        }
                    }
                }
            }
        }
    }
    let radius = CornerRadius::same(10);
    ui.painter().rect_filled(rect, radius, palette.panel);
    let outline = if active {
        theme::mix(palette.border, palette.accent, 0.55)
    } else {
        palette.border
    };
    let border = if active { app.prefs.active_border } else { 1.0 };
    if border > 0.0 {
        ui.painter()
            .rect_stroke(rect, radius, Stroke::new(border, outline), StrokeKind::Inside);
    }
    let inner = rect.shrink2(Vec2::new(6.0, 4.0));
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(inner)
            .layout(Layout::top_down(Align::Min)),
        |ui| {
            ui.set_clip_rect(rect.shrink(1.0));
            ui.add_space(app.metrics().gap * 0.5);
            tab_bar(app, ui, pane, events);
            ui.add_space(2.0);
            let index = app.panes[pane].active_index();
            let strip_h = if app.panes[pane].tabs[index].miller
                || app.panes[pane].tabs[index].strip_collapsed
            {
                0.0
            } else {
                app.layout.strip_height(inner.height(), app.metrics().row)
            };
            if strip_h > 0.0 {
                oc::miller_strip(app, ui, pane, strip_h, events);
            }
            if app.show_toolbar && app.layout.pane_toolbar {
                toolbar(app, ui, pane, "", events);
                ui.add_space(2.0);
            }
            path_bar(app, ui, pane, events);
            ui.add_space(4.0);
            if !app.panes[pane].tabs[index].filter.is_empty() {
                filter_row(app, ui, pane);
            }
            if app.layout.list_summary && !app.panes[pane].tabs[index].miller {
                oc::summary_row(app, ui, pane);
            }
            let tab = &app.panes[pane].tabs[app.panes[pane].active_index()];
            // 分栏视图没有名称/大小/时间这些列，不画表头，把高度都留给各列。
            if !tab.miller {
                file_header(app, ui, pane, events);
            }
            let tab = &app.panes[pane].tabs[app.panes[pane].active_index()];
            if tab.miller {
                miller_columns(app, ui, pane, events);
            } else if tab.grid {
                thumb_grid(app, ui, pane, events);
            } else {
                file_list(app, ui, pane, events);
            }
        },
    );
    // 无障碍：不是当前栏时整栏压暗一层，一眼看出焦点在哪边。只画不拦点击。
    let both = crate::layout::panes_shown(app.single_pane, ui.ctx().content_rect().width(), app.active).len() > 1;
    if !active && both && app.prefs.inactive_dim > 0 {
        let alpha = (f32::from(app.prefs.inactive_dim) * 2.55).round() as u8;
        ui.painter().rect_filled(rect, radius, Color32::from_black_alpha(alpha));
    }
}

/// 拖动中的标签。和文件拖放的 `Vec<PathBuf>` 分开，互不误放。
#[derive(Clone, Copy, Debug)]
struct TabDrag {
    pane: usize,
    index: usize,
}

fn tab_bar(app: &mut FolioApp, ui: &mut Ui, pane: usize, events: &mut Vec<Ev>) {
    let palette = app.palette();
    let titles: Vec<String> = app.panes[pane]
        .tabs
        .iter()
        .map(|tab| {
            let folder = model::folder_title(&tab.path, app.home.as_deref());
            model::ellipsize(&crate::tabs::title(&tab.alias, &folder), 18)
        })
        .collect();
    let active = app.panes[pane].active_index();
    let focused = app.active == pane;
    let copy = ui.input(|input| input.modifiers.command);
    let tab_h = (app.metrics().tab - 4.0).max(24.0);
    let bar = ScrollArea::horizontal()
        .id_salt(("tabs", pane))
        .max_height(app.metrics().tab)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for (index, title) in titles.iter().enumerate() {
                    let (response, close) = tab_chip(ui, &palette, title, tab_h, index == active, focused);
                    if close.clicked() {
                        events.push(Ev::CloseTab { pane, index });
                    } else if response.clicked() {
                        events.push(Ev::SelectTab { pane, index });
                    }
                    if response.middle_clicked() {
                        events.push(Ev::CloseTab { pane, index });
                    }
                    if response.drag_started() {
                        response.dnd_set_drag_payload(TabDrag { pane, index });
                    }
                    if let Some(drag) = response.dnd_hover_payload::<TabDrag>() {
                        if drag.pane != pane || drag.index != index {
                            let x = response.rect.left();
                            ui.painter().vline(
                                x,
                                response.rect.y_range(),
                                Stroke::new(2.0, palette.accent),
                            );
                        }
                    }
                    if let Some(drag) = response.dnd_release_payload::<TabDrag>() {
                        events.push(Ev::TabDrop {
                            from_pane: drag.pane,
                            from: drag.index,
                            to_pane: pane,
                            slot: index,
                            copy,
                        });
                    }
                    let tab_path = app.panes[pane].tabs[index].path.clone();
                    if let Some(payload) = response.dnd_release_payload::<Vec<std::path::PathBuf>>() {
                        events.push(Ev::Drop {
                            paths: (*payload).clone(),
                            dest: tab_path.clone(),
                            copy,
                        });
                    }
                    if response.dnd_hover_payload::<Vec<std::path::PathBuf>>().is_some() {
                        ui.painter().rect_stroke(
                            response.rect,
                            CornerRadius::same(8),
                            Stroke::new(1.5, palette.accent),
                            StrokeKind::Inside,
                        );
                    }
                    let alias = app.panes[pane].tabs[index].alias.clone();
                    response.clone().on_hover_text(format!(
                        "{}\n拖动可以排序；拖到另一栏的标签上会移过去，按住 Ctrl 是复制。",
                        tab_path.display()
                    ));
                    response.context_menu(|ui| {
                        let mut g = MenuGroups::default();
                        if g.item(ui, Icon::Close, "关闭") {
                            events.push(Ev::CloseTab { pane, index });
                        }
                        if app.panes[pane].tabs.len() > 1 && g.item(ui, Icon::Close, "关闭其他") {
                            events.push(Ev::CloseOtherTabs { pane, index });
                        }
                        let stale = app.stale_tabs(pane).len();
                        if stale > 0 && g.item(ui, Icon::Clock, &format!("关闭 24 小时未用的标签（{stale} 个）")) {
                            events.push(Ev::CloseStaleTabs(pane));
                        }
                        if g.item(ui, Icon::Undo, "恢复关闭的标签") {
                            events.push(Ev::RestoreTab(pane));
                        }
                        g.group();
                        if g.item(ui, Icon::OtherPane, "在另一栏打开") {
                            events.push(Ev::Go {
                                pane: 1 - pane,
                                path: tab_path.clone(),
                            });
                        }
                        if g.item(ui, Icon::Copy, "复制到另一栏") {
                            let slot = app.panes[1 - pane].tabs.len();
                            events.push(Ev::TabDrop {
                                from_pane: pane,
                                from: index,
                                to_pane: 1 - pane,
                                slot,
                                copy: true,
                            });
                        }
                        if app.panes[pane].tabs.len() > 1 && g.item(ui, Icon::Forward, "移到另一栏") {
                            let slot = app.panes[1 - pane].tabs.len();
                            events.push(Ev::TabDrop {
                                from_pane: pane,
                                from: index,
                                to_pane: 1 - pane,
                                slot,
                                copy: false,
                            });
                        }
                        ui.separator();
                        menu_label(ui, Icon::Edit, "别名（只改标签文字，不改目录名）");
                        let mut edited = alias.clone();
                        if ui
                            .add(TextEdit::singleline(&mut edited).desired_width(160.0))
                            .changed()
                        {
                            events.push(Ev::SetTabAlias {
                                pane,
                                index,
                                alias: edited,
                            });
                        }
                        if !alias.is_empty() && menu_item(ui, Icon::Close, "清除别名") {
                            events.push(Ev::SetTabAlias {
                                pane,
                                index,
                                alias: String::new(),
                            });
                        }
                    });
                }
                let plus = icon_button(ui, &palette, Icon::Plus, "新标签  Ctrl+T", false);
                if plus.clicked() {
                    events.push(Ev::NewTab { pane, path: None });
                }
                let end = app.panes[pane].tabs.len();
                if plus.dnd_hover_payload::<TabDrag>().is_some() {
                    ui.painter().vline(
                        plus.rect.left(),
                        plus.rect.y_range(),
                        Stroke::new(2.0, palette.accent),
                    );
                }
                if let Some(drag) = plus.dnd_release_payload::<TabDrag>() {
                    events.push(Ev::TabDrop {
                        from_pane: drag.pane,
                        from: drag.index,
                        to_pane: pane,
                        slot: end,
                        copy,
                    });
                }
            });
        });
    // 指针停在标签栏上时滚轮切换标签：向上滚是上一个，向下滚是下一个，不绕回。
    if ui.rect_contains_pointer(bar.inner_rect) {
        let notches: i32 = ui.input(|input| {
            input
                .events
                .iter()
                .filter_map(|event| match event {
                    egui::Event::MouseWheel { delta, modifiers, .. } if !modifiers.shift && delta.y != 0.0 => {
                        Some(if delta.y > 0.0 { -1 } else { 1 })
                    }
                    _ => None,
                })
                .sum()
        });
        if notches != 0 {
            let count = app.panes[pane].tabs.len();
            let index = crate::tabs::wheel_step(active, count, notches);
            if index != active {
                events.push(Ev::SelectTab { pane, index });
            }
        }
    }
}

/// 一个标签：圆角药丸，当前标签抬起一层并在底部画一条强调色短线；
/// 关闭按钮在当前标签或悬停时出现。返回 (标签, 关闭按钮)。
fn tab_chip(
    ui: &mut Ui,
    palette: &Palette,
    title: &str,
    height: f32,
    active: bool,
    focused: bool,
) -> (egui::Response, egui::Response) {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let text_color = if active { palette.text } else { palette.dim };
    let galley = ui.painter().layout_no_wrap(title.to_string(), font, text_color);
    let close_side = (height - 12.0).clamp(14.0, 20.0);
    let pad = 12.0;
    let width = pad + galley.size().x + 6.0 + close_side + 6.0;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click_and_drag());
    let close_rect = Rect::from_center_size(
        egui::pos2(rect.right() - 6.0 - close_side * 0.5, rect.center().y),
        Vec2::splat(close_side),
    );
    let close = ui
        .interact(close_rect, response.id.with("close"), Sense::click())
        .on_hover_text("关闭标签  Ctrl+W，中键点标签也可以");
    let hovered = response.hovered() || close.hovered();
    let fill = if active {
        theme::raised(palette)
    } else if hovered {
        palette.hover
    } else {
        Color32::TRANSPARENT
    };
    if fill != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, CornerRadius::same(8), fill);
    }
    if active {
        let line = if focused { palette.accent } else { palette.dim };
        let underline = Rect::from_min_max(
            egui::pos2(rect.left() + pad, rect.bottom() - 2.5),
            egui::pos2(rect.right() - pad, rect.bottom() - 0.5),
        );
        ui.painter().rect_filled(underline, CornerRadius::same(1), line);
    }
    let text_pos = egui::pos2(rect.left() + pad, rect.center().y - galley.size().y * 0.5);
    ui.painter().galley(text_pos, galley, text_color);
    if active || hovered {
        if close.hovered() {
            ui.painter()
                .rect_filled(close_rect, CornerRadius::same(5), palette.border);
        }
        let color = if close.hovered() { palette.text } else { palette.dim };
        icons::paint(ui.painter(), close_rect.shrink(2.0), Icon::Close, color);
    }
    (response, close)
}

/// 每层目录一个可点的面包屑，像 OneCommander：
/// - 点击进入那一层，中键在新标签打开；
/// - 每层后面的 › 是下拉按钮，列出这一层的子文件夹；
/// - 放不下时把最老的中间层折进「…」下拉，首尾始终可见；
/// - 点地址栏空白处进入文字编辑（和 Ctrl+L、铅笔一样）。
fn breadcrumb(
    ui: &mut Ui,
    palette: &Palette,
    pane: usize,
    crumbs: &[model::Crumb],
    show_hidden: bool,
    field_h: f32,
    events: &mut Vec<Ev>,
) {
    // 先登记整条的点击区域；后加的面包屑按钮叠在它上面，会优先拿到点击。
    let bar_id = Id::unique(("folio-crumb-bar", pane));
    let bar = Rect::from_min_size(ui.max_rect().min, Vec2::new(ui.available_width(), field_h));
    let background = ui
        .interact(bar, bar_id, Sense::click())
        .on_hover_cursor(egui::CursorIcon::Text);
    if background.clicked() || background.double_clicked() {
        events.push(Ev::BeginPathEdit(pane));
    }
    ui.spacing_mut().item_spacing.x = 0.0;
    ui.spacing_mut().button_padding.x = 5.0;
    let font = egui::TextStyle::Button.resolve(ui.style());
    let text_w = |ui: &Ui, text: &str| {
        ui.painter()
            .layout_no_wrap(text.to_string(), font.clone(), palette.text)
            .size()
            .x
    };
    let pad = ui.spacing().button_padding.x * 2.0;
    let sep_w = text_w(ui, crate::prefs::display().separator()) + 6.0;
    let more_w = text_w(ui, "…") + 6.0;
    let icon_w = ui.text_style_height(&egui::TextStyle::Body).round().max(14.0) + ui.spacing().icon_spacing;
    let widths: Vec<f32> = crumbs
        .iter()
        .map(|c| text_w(ui, &c.label) + pad + 2.0 + if c.is_home { icon_w } else { 0.0 })
        .collect();
    // 右端始终留一段空白给「点空白编辑」，面包屑折叠时也按这个余量算。
    let hidden = model::crumb_overflow(
        &widths,
        sep_w,
        more_w,
        ui.available_width() - CRUMB_EDIT_GAP,
    );
    for (crumb_index, crumb) in crumbs.iter().enumerate() {
        if hidden.contains(&crumb_index) {
            if crumb_index == hidden.start {
                let more = crumb_drop_button(ui, palette, "…").on_hover_text("放不下的中间几层");
                egui::Popup::menu(&more).show(|ui| {
                        for folded in &crumbs[hidden.clone()] {
                            if menu_entry(ui, Icon::Folder, &folded.label)
                                .on_hover_text(folded.path.display().to_string())
                                .clicked()
                            {
                                events.push(Ev::Go {
                                    pane,
                                    path: folded.path.clone(),
                                });
                                ui.close();
                            }
                        }
                });
                let last_hidden = &crumbs[hidden.end - 1];
                crumb_children_menu(ui, palette, pane, &last_hidden.path, crumbs.get(hidden.end), show_hidden, events);
            }
            continue;
        }
        let last = crumb_index + 1 == crumbs.len();
        let text = if last {
            RichText::new(&crumb.label).color(palette.text).strong()
        } else {
            RichText::new(&crumb.label).color(theme::mix(palette.dim, palette.text, 0.3))
        };
        // 主目录那一层前面加个小房子，路径照样一层层拆开。
        let button = if crumb.is_home {
            Button::new((menu_icon(ui, Icon::Home), text))
        } else {
            Button::new(text)
        };
        let response = ui
            .add(
                button
                    .frame_when_inactive(false)
                    .corner_radius(CornerRadius::same(6))
                    .sense(Sense::click()),
            )
            .on_hover_text(format!("{}\n中键在新标签打开", crumb.path.display()));
        if response.clicked() {
            events.push(Ev::Go {
                pane,
                path: crumb.path.clone(),
            });
        }
        if response.middle_clicked() {
            events.push(Ev::NewTab {
                pane,
                path: Some(crumb.path.clone()),
            });
        }
        crumb_children_menu(ui, palette, pane, &crumb.path, crumbs.get(crumb_index + 1), show_hidden, events);
    }
    // 面包屑后面剩下的整段宽度单独占一块点击区：它在面包屑之后登记，压在最上层，
    // 不会被别的东西抢走点击。
    let rest = Rect::from_min_max(
        egui::pos2(ui.cursor().left(), bar.top()),
        egui::pos2(bar.right(), bar.bottom()),
    );
    if rest.width() > 1.0 {
        let blank = ui
            .interact(rest, bar_id.with("rest"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::Text)
            .on_hover_text("点击编辑路径  Ctrl+L");
        if blank.clicked() || blank.double_clicked() {
            events.push(Ev::BeginPathEdit(pane));
        }
    }
}

/// 面包屑右端至少留出的可点空白（像素）。
const CRUMB_EDIT_GAP: f32 = 28.0;

/// 地址栏里装面包屑的圆角输入框（在右到左的工具按钮之后，占满剩下的宽度）。
fn crumb_field(
    ui: &mut Ui,
    palette: &Palette,
    pane: usize,
    crumbs: &[model::Crumb],
    show_hidden: bool,
    events: &mut Vec<Ev>,
) {
    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
        let field_h = ui.spacing().interact_size.y + 2.0;
        Frame::NONE
            .fill(theme::field(palette))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(egui::Margin::symmetric(6, 0))
            .show(ui, |ui| {
                ui.set_min_size(Vec2::new(ui.available_width(), field_h));
                ui.set_max_height(field_h);
                breadcrumb(ui, palette, pane, crumbs, show_hidden, field_h, events);
            });
    });
}

/// 面包屑后面的 › 下拉：列出 `dir` 的子文件夹，点一下进入；
/// 正处在路径上的那个子文件夹加粗。
fn crumb_children_menu(
    ui: &mut Ui,
    palette: &Palette,
    pane: usize,
    dir: &std::path::Path,
    next: Option<&model::Crumb>,
    show_hidden: bool,
    events: &mut Vec<Ev>,
) {
    let response = crumb_drop_button(ui, palette, crate::prefs::display().separator()).on_hover_text("子文件夹");
    egui::Popup::menu(&response).show(|ui| {
            let children = subdirs(dir, show_hidden);
            if children.is_empty() {
                ui.label(RichText::new("没有子文件夹").color(palette.dim));
                return;
            }
            ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                for (name, path) in children {
                    let on_path = child_on_path(next, &path);
                    // egui 没有粗体字重：strong 只是更亮的字色，所以再加强调色和选中底，
                    // 让「正在这条路径上」的那一项一眼能认出来。
                    let response = if on_path {
                        let atom = menu_icon(ui, Icon::Folder);
                        let label = RichText::new(&name).strong().color(palette.accent);
                        ui.add(Button::new((atom, label)).frame(false).selected(true))
                    } else {
                        menu_entry(ui, Icon::Folder, &name)
                    };
                    if response.clicked() {
                        events.push(Ev::Go { pane, path });
                        ui.close();
                    }
                }
            });
    });
}

/// `path` 是否就是面包屑下一层（也就是当前路径经过的那个子文件夹）。
fn child_on_path(next: Option<&model::Crumb>, path: &std::path::Path) -> bool {
    next.is_some_and(|crumb| crumb.path == path)
}

/// 面包屑里的小下拉按钮（› 和 …）：平时无底，悬停或展开时圆角浅底。
fn crumb_drop_button(ui: &mut Ui, palette: &Palette, text: &str) -> egui::Response {
    let old = ui.spacing().button_padding.x;
    ui.spacing_mut().button_padding.x = 3.0;
    let response = ui.add(
        Button::new(RichText::new(text).color(palette.dim))
            .frame_when_inactive(false)
            .corner_radius(CornerRadius::same(5)),
    );
    ui.spacing_mut().button_padding.x = old;
    response
}

/// `dir` 下的子文件夹（按名字不分大小写排序）。
fn subdirs(dir: &std::path::Path, show_hidden: bool) -> Vec<(String, std::path::PathBuf)> {
    let mut out: Vec<(String, std::path::PathBuf)> = crate::fsops::list_dir(dir, show_hidden)
        .unwrap_or_default()
        .into_iter()
        .filter(|entry| entry.is_dir)
        .map(|entry| (entry.name, entry.path))
        .collect();
    out.sort_by_key(|(name, _)| name.to_lowercase());
    out
}

fn path_bar(app: &mut FolioApp, ui: &mut Ui, pane: usize, events: &mut Vec<Ev>) {
    let palette = app.palette();
    let index = app.panes[pane].active_index();
    let editing = app.panes[pane].tabs[index].path_edit.is_some();
    // 补全画在地址栏下方的不透明面板里，避免 Popup 半透明盖住表头、又被栏裁剪只露出两行。
    let mut suggest_panel: Option<(Vec<crate::pathcomplete::Suggestion>, u64, f32)> = None;
    let picked = std::cell::RefCell::new(None::<std::path::PathBuf>);
    let popup_hovered = std::cell::Cell::new(false);
    let tab_key_hit = std::cell::Cell::new(false);
    let path_lost_focus = std::cell::Cell::new(false);
    ui.vertical(|ui| {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        if icon_button(ui, &palette, Icon::Back, "后退  Alt+Left 或鼠标第 4 键", false).clicked() {
            events.push(Ev::Back(pane));
        }
        if icon_button(ui, &palette, Icon::Forward, "前进  Alt+Right", false).clicked() {
            events.push(Ev::Forward(pane));
        }
        if icon_button(ui, &palette, Icon::Up, "上级  Alt+Up", false).clicked() {
            events.push(Ev::Parent(pane));
        }
        ui.add_space(4.0);
        if editing {
            let focus = app.panes[pane].tabs[index].path_focus;
            let edit_w = (ui.available_width() - ui.spacing().interact_size.y - 12.0).max(40.0);
            app.panes[pane].tabs[index].path_focus = false;
            let tab_id = app.panes[pane].tabs[index].id;
            let text_now = app.panes[pane].tabs[index]
                .path_edit
                .clone()
                .unwrap_or_default();
            let fav_paths: Vec<_> = app.favorites.iter().map(|f| f.path.clone()).collect();
            let recent = app.recent.clone();
            let mut clip_paths = app
                .clip
                .as_ref()
                .map(|c| c.paths.clone())
                .unwrap_or_default();
            if let Some(text) = &app.path_clip_text {
                for path in crate::pathcomplete::paths_from_clipboard_text(text) {
                    if !clip_paths.iter().any(|p| p == &path) {
                        clip_paths.push(path);
                    }
                }
            }
            let suggestions = crate::pathcomplete::suggest(
                &text_now,
                &fav_paths,
                &recent,
                &clip_paths,
                48,
            );
            let tab = &mut app.panes[pane].tabs[index];
            if let Some(text) = &mut tab.path_edit {
                // 焦点要在画输入框之前给：这样打开它的这一帧里已经敲下的键（Ctrl+A、
                // 第一个字）就归输入框处理，而不是漏到文件列表的快捷键里。
                let edit_id = ui.make_persistent_id(("path", pane, tab_id));
                if focus {
                    ui.memory_mut(|memory| memory.request_focus(edit_id));
                    // 光标放到末尾：字可能是在输入框拿到焦点之前先收进来的。
                    let end = text.chars().count();
                    let mut edit_state = TextEdit::load_state(ui.ctx(), edit_id).unwrap_or_default();
                    edit_state
                        .cursor
                        .set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(end))));
                    TextEdit::store_state(ui.ctx(), edit_id, edit_state);
                }
                // 画之前就拿着焦点，这一帧的键才归它处理；否则由 settle_typing 接手。
                let live = ui.memory(|memory| memory.has_focus(edit_id));
                if let Some(seen) = app.field_seen.get_mut(pane) {
                    seen.path_drawn = true;
                    seen.path_live = live;
                }
                let output = TextEdit::singleline(text)
                    .id(edit_id)
                    .desired_width(edit_w)
                    .show(ui);
                if crate::debugkeys::on() {
                    crate::debugkeys::log(format!(
                        "  path field id={:?} requested={} has_focus={} text={:?}",
                        edit_id,
                        focus,
                        output.response.has_focus(),
                        text,
                    ));
                }
                let enter = ui.input(|input| input.key_pressed(Key::Enter));
                let escape = ui.input(|input| input.key_pressed(Key::Escape));
                let tab_key = ui.input(|input| input.key_pressed(Key::Tab));
                tab_key_hit.set(tab_key);
                let show_suggest = !suggestions.is_empty()
                    && (output.response.has_focus()
                        || output.response.hovered()
                        || output.response.lost_focus());
                if show_suggest {
                    suggest_panel = Some((suggestions.clone(), tab_id, edit_w));
                }
                // 回车 / Esc：输入框这帧拿着焦点就在这里处理（打开当帧就回车也算，
                // 那时 has_focus、lost_focus 都是假）；没拿着焦点时由 settle_typing 处理。
                if live && escape {
                    events.push(Ev::CancelPathEdit(pane));
                } else if live && enter {
                    events.push(Ev::CommitPath(pane));
                } else if !focus
                    && !enter
                    && !escape
                    && !output.response.has_focus()
                    && output.response.clicked_elsewhere()
                {
                    // 延后到补全面板画完，避免点选项时被误提交。
                    path_lost_focus.set(true);
                }
                let _ = output;
            }
        } else {
            let crumbs = {
                let tab = &app.panes[pane].tabs[index];
                model::crumbs(&tab.path, app.home.as_deref())
            };
            let show_hidden = app.show_hidden;
            let current = app.panes[pane].tabs[index].path.clone();
            let starred = app
                .favorites
                .iter()
                .any(|favorite| favorite.path == current);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                // 最右边：收起 / 展开栏顶分栏条（和 OneCommander 一样，只动本标签）。
                let collapsed = app.panes[pane].tabs[index].strip_collapsed;
                let miller_view = app.panes[pane].tabs[index].miller;
                let global_on = app.layout.miller_strip;
                let (strip_icon, strip_tip, strip_on) = if miller_view {
                    (
                        Icon::StripCollapse,
                        "分栏视图下不显示栏顶分栏条".to_string(),
                        false,
                    )
                } else if !global_on {
                    (
                        Icon::StripExpand,
                        "设置 → 分栏 里关掉了栏顶分栏条；打开后可用此按钮收起 / 展开".to_string(),
                        false,
                    )
                } else if collapsed {
                    (Icon::StripExpand, "展开栏顶分栏条".to_string(), true)
                } else {
                    (Icon::StripCollapse, "收起栏顶分栏条".to_string(), true)
                };
                if strip_on {
                    if icon_button(ui, &palette, strip_icon, &strip_tip, collapsed).clicked() {
                        events.push(Ev::ToggleStripCollapse(pane));
                    }
                } else {
                    let _ = tool_button(ui, &palette, strip_icon, &strip_tip, false, &strip_tip);
                }
                let path_button = icon_button(
                    ui,
                    &palette,
                    Icon::Edit,
                    "路径：编辑路径  Ctrl+L；右键可以粘贴并打开",
                    false,
                );
                if path_button.clicked() {
                    events.push(Ev::BeginPathEdit(pane));
                }
                path_button.context_menu(|ui| {
                    if menu_item(ui, Icon::Paste, "粘贴并打开") {
                        events.push(Ev::PasteAndOpen { pane, new_tab: false });
                    }
                    if menu_item(ui, Icon::Plus, "粘贴并在新标签打开") {
                        events.push(Ev::PasteAndOpen { pane, new_tab: true });
                    }
                });
                if icon_button(ui, &palette, Icon::Terminal, "终端：在此目录打开终端  F4", false).clicked() {
                    events.push(Ev::OpenTerminal(pane));
                }
                let tab = &app.panes[pane].tabs[index];
                let (kind, kind_icon) = if tab.miller {
                    ("分栏", Icon::ViewColumns)
                } else if tab.grid {
                    ("缩略图", Icon::ViewList)
                } else if tab.name_only {
                    ("仅名称", Icon::ViewNames)
                } else {
                    ("列表", Icon::ViewList)
                };
                let kind_tip = format!(
                    "视图：{kind}。点一下在列表、缩略图、分栏和仅名称之间切换。这个选择会记住，子目录在改之前沿用。"
                );
                if icon_button(ui, &palette, kind_icon, &kind_tip, false).clicked() {
                    events.push(Ev::ToggleMiller(pane));
                }
                if icon_button(ui, &palette, Icon::OtherPane, "另一栏：在另一栏打开  Ctrl+Enter", false).clicked() {
                    events.push(Ev::OpenOther(pane));
                }
                let searching_here = app.show_search && app.search_pane == pane;
                if icon_button(ui, &palette, Icon::Search, "搜索当前目录  Ctrl+F", searching_here).clicked() {
                    events.push(if searching_here { Ev::CloseSearch } else { Ev::OpenSearchIn(pane) });
                }
                let (star, star_tip) = if starred {
                    (Icon::StarFilled, "取消收藏")
                } else {
                    (Icon::Star, "收藏此目录")
                };
                if icon_button(ui, &palette, star, star_tip, false).clicked() {
                    let path = app.current_path(pane);
                    events.push(Ev::ToggleFav(path));
                }
                ui.add_space(4.0);
                crumb_field(ui, &palette, pane, &crumbs, show_hidden, events);
            });
        }
        if editing && icon_button(ui, &palette, Icon::Edit, "路径：编辑路径  Ctrl+L", true).clicked() {
            events.push(Ev::BeginPathEdit(pane));
        }
    });
    if let Some((suggestions, _tab_id, edit_w)) = suggest_panel.take() {
        let frame = egui::Frame::new()
            .fill(palette.panel)
            .stroke(Stroke::new(1.0, palette.border))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(egui::Margin::symmetric(8, 6));
        let panel = frame.show(ui, |ui| {
            ui.set_min_width(edit_w.max(240.0));
            ui.set_max_width(ui.available_width());
            ScrollArea::vertical()
                .max_height(220.0)
                .id_salt(("path_suggest_scroll", pane))
                .show(ui, |ui| {
                    for (i, suggestion) in suggestions.iter().enumerate() {
                        let label = suggestion.label();
                        let response = ui.selectable_label(false, &label);
                        if response.hovered() {
                            popup_hovered.set(true);
                        }
                        if response.clicked() || (i == 0 && tab_key_hit.get()) {
                            picked.replace(Some(suggestion.path.clone()));
                        }
                    }
                });
        });
        if panel.response.hovered() {
            popup_hovered.set(true);
        }
    }
    }); // vertical
    if path_lost_focus.get() && picked.borrow().is_none() && !popup_hovered.get() {
        events.push(Ev::CommitPath(pane));
    }
    if let Some(path) = picked.into_inner() {
        let tab = &mut app.panes[pane].tabs[index];
        if let Some(text) = &mut tab.path_edit {
            let display = if path.is_dir() {
                let mut shown = path.display().to_string();
                if !shown.ends_with('/') {
                    shown.push('/');
                }
                shown
            } else {
                path.display().to_string()
            };
            *text = display;
            if path.is_dir() && !tab_key_hit.get() {
                events.push(Ev::CommitPath(pane));
            } else {
                tab.path_focus = true;
            }
        }
    }
}

fn filter_row(app: &mut FolioApp, ui: &mut Ui, pane: usize) {
    let palette = app.palette();
    let index = app.panes[pane].active_index();
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!("筛选：{}", app.panes[pane].tabs[index].filter)).color(palette.accent),
        );
        if small(ui, "清除").clicked() {
            app.panes[pane].tabs[index].filter.clear();
        }
    });
}

fn file_header(app: &mut FolioApp, ui: &mut Ui, pane: usize, events: &mut Vec<Ev>) {
    let palette = app.palette();
    let metrics = app.metrics();
    let width = ui.available_width();
    let index = app.panes[pane].active_index();
    let name_only = app.panes[pane].tabs[index].name_only;
    let cols = visible_columns(app, width, metrics, name_only);
    let fields = app.fields();
    let (key, asc) = {
        let tab = &app.panes[pane].tabs[index];
        (tab.sort_key, tab.sort_asc)
    };
    let clicked = header_row(ui, &palette, metrics, width, &cols, &fields, key, asc, events);
    if let Some(field) = clicked {
        let tab = &mut app.panes[pane].tabs[index];
        model::click_sort(&mut tab.sort_key, &mut tab.sort_asc, field);
        model::sort_entries(&mut tab.entries, tab.sort_key, tab.sort_asc);
    }
    ui.painter().hline(
        ui.min_rect().x_range(),
        ui.cursor().top(),
        Stroke::new(1.0, palette.border),
    );
    ui.add_space(3.0);
}

/// 表头这一行：点击排序（返回点中的列）、左右拖动换顺序、任意位置右键出字段菜单。
/// 不碰 `FolioApp`，方便用 egui 的输入事件直接测。
#[allow(clippy::too_many_arguments)]
fn header_row(
    ui: &mut Ui,
    palette: &Palette,
    metrics: Metrics,
    width: f32,
    cols: &[(Field, f32)],
    fields: &[Field],
    key: SortKey,
    asc: bool,
    events: &mut Vec<Ev>,
) -> Option<Field> {
    let palette = *palette;
    let mut clicked = None;
    let visible: Vec<Field> = cols.iter().map(|(field, _)| *field).collect();
    let mut cells: Vec<(Field, egui::Response)> = Vec::new();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let name = HeaderCell {
            label: Field::Name.label().to_string(),
            width: name_width(width, cols),
            align: egui::Align2::LEFT_CENTER,
            inset: metrics.name_inset,
        };
        let response = header_cell(ui, &palette, name, metrics.header, key == SortKey::Name, asc, false);
        if response.clicked() {
            clicked = Some(Field::Name);
        }
        response
            .on_hover_text("点击排序；右键选择显示哪些列")
            .context_menu(|ui| header_menu(ui, fields, &visible, Some(Field::Name), events));
        for (field, w) in cols.iter().copied() {
            let cell = HeaderCell {
                label: field.label().to_string(),
                width: w,
                align: column_align(field),
                inset: 6.0,
            };
            let mut response = header_cell(ui, &palette, cell, metrics.header, key == field, asc, true);
            if !response.dragged() {
                let tip = column_tip(field).map(|tip| format!("{tip}\n\n")).unwrap_or_default();
                response = response.on_hover_text(format!("{tip}点击排序；左右拖动调整顺序；右键选择显示哪些列"));
            }
            if response.clicked() {
                clicked = Some(field);
            }
            response.context_menu(|ui| header_menu(ui, fields, &visible, Some(field), events));
            cells.push((field, response));
        }
        // 最后一列右边如果还有空，也能右键。
        let rest = ui.available_width();
        if rest > 0.5 {
            let (_, response) = ui.allocate_exact_size(Vec2::new(rest, metrics.header), Sense::click());
            response.context_menu(|ui| header_menu(ui, fields, &visible, None, events));
        }
    });
    // 拖动表头换顺序：拖的时候画插入竖线和跟着指针的列名，松开时落到最近的空位。
    let edges: Vec<(f32, f32)> = cells.iter().map(|(_, response)| response.rect.x_range()).map(|r| (r.min, r.max)).collect();
    for (field, response) in &cells {
        if !(response.dragged() || response.drag_stopped()) {
            continue;
        }
        let Some(pointer) = ui.ctx().pointer_latest_pos() else { continue };
        let slot = crate::columns::drop_slot(&edges, pointer.x);
        if response.drag_stopped() {
            let mut next = fields.to_vec();
            if crate::columns::move_to_slot(&mut next, *field, &visible, slot) {
                events.push(Ev::SetFields(next));
            }
            continue;
        }
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        let x = match edges.get(slot) {
            Some((left, _)) => *left,
            None => edges.last().map(|(_, right)| *right).unwrap_or(response.rect.right()),
        };
        let y = response.rect.y_range();
        let painter = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::unique("folio-header-drag")));
        painter.line_segment([egui::pos2(x, y.min), egui::pos2(x, y.max + 4.0)], Stroke::new(2.5, palette.accent));
        painter.circle_filled(egui::pos2(x, y.min), 3.0, palette.accent);
        let ghost = egui::Rect::from_center_size(egui::pos2(pointer.x, response.rect.center().y), response.rect.size());
        painter.rect_filled(ghost, CornerRadius::same(4), theme::mix(palette.panel, palette.accent, 0.25).gamma_multiply(0.92));
        painter.text(ghost.center(), egui::Align2::CENTER_CENTER, field.label(), egui::TextStyle::Small.resolve(ui.style()), palette.text);
    }
    clicked
}

/// 表头右键：全部字段的勾选、点中那一列的左移/右移、恢复默认，最后是更多设置。
/// `clicked` 是右键点中的列；点在表头空白处时为 None。
fn header_menu(ui: &mut Ui, fields: &[Field], visible: &[Field], clicked: Option<Field>, events: &mut Vec<Ev>) {
    ui.set_min_width(190.0);
    ui.label(RichText::new("显示的列").small().weak());
    for field in Field::ALL {
        let mut on = fields.contains(&field);
        let locked = field == Field::Name;
        let squeezed = on && !locked && !visible.contains(&field);
        let text = if squeezed { format!("{}（窗口太窄，暂时藏起）", field.label()) } else { field.label().to_string() };
        let response = ui.add_enabled(!locked, egui::Checkbox::new(&mut on, text));
        let response = if locked {
            response.on_disabled_hover_text("名称列总是显示，固定在最左边")
        } else {
            response
        };
        if response.changed() {
            let mut next = fields.to_vec();
            crate::columns::toggle(&mut next, field);
            events.push(Ev::SetFields(next));
        }
    }
    if let Some(clicked) = clicked.filter(|field| *field != Field::Name) {
        ui.separator();
        for (delta, text) in [(-1isize, "左移"), (1, "右移")] {
            let enabled = crate::columns::can_shift(fields, clicked, delta);
            if ui
                .add_enabled(enabled, Button::new(format!("{text}「{}」", clicked.label())))
                .clicked()
            {
                let mut next = fields.to_vec();
                crate::columns::shift(&mut next, clicked, delta);
                events.push(Ev::SetFields(next));
                ui.close();
            }
        }
    }
    ui.separator();
    let defaults = crate::columns::default_fields();
    if ui
        .add_enabled(fields != defaults.as_slice(), Button::new("恢复默认"))
        .on_hover_text("名称、大小、修改时间")
        .clicked()
    {
        events.push(Ev::SetFields(defaults));
        ui.close();
    }
    if ui.button("更多设置…").on_hover_text("打开设置里的「列表字段」").clicked() {
        events.push(Ev::OpenSettings(crate::settings::Section::Columns));
        ui.close();
    }
    ui.label(RichText::new("提示：左右拖动表头也能调整顺序").small().weak());
}

/// 胶囊和数字居中，文字靠左。
fn column_align(field: Field) -> egui::Align2 {
    match field {
        Field::Size | Field::Modified | Field::Created | Field::Accessed | Field::Items | Field::Age => {
            egui::Align2::CENTER_CENTER
        }
        _ => egui::Align2::LEFT_CENTER,
    }
}

fn column_tip(field: Field) -> Option<&'static str> {
    match field {
        Field::Size => Some("按大小上色：冷色较小，暖色较大。文件夹大小在后台计算，很大的目录显示近似值。"),
        Field::Created => Some("有的文件系统不记录创建时间，那时显示 —。"),
        Field::Items => Some("文件夹里直接有几项（不往下数），超过 9999 显示 9999+。"),
        Field::Owner => Some("按用户编号排序。"),
        Field::Age => Some("修改时间距今多久：橙红是一小时内，绿是一个月内，蓝紫是一年内，淡紫是更久。"),
        _ => None,
    }
}

struct HeaderCell {
    label: String,
    width: f32,
    align: egui::Align2,
    inset: f32,
}

/// 列表表头的一格：小号弱化文字，当前排序列用正文色并带箭头。
fn header_cell(
    ui: &mut Ui,
    palette: &Palette,
    cell: HeaderCell,
    height: f32,
    active: bool,
    asc: bool,
    draggable: bool,
) -> egui::Response {
    let sense = if draggable { Sense::click_and_drag() } else { Sense::click() };
    let (rect, response) = ui.allocate_exact_size(Vec2::new(cell.width, height), sense);
    if draggable && response.hovered() && !response.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
    }
    let arrow = if active {
        if asc { " ↑" } else { " ↓" }
    } else {
        ""
    };
    let color = if response.dragged() {
        palette.dim.gamma_multiply(0.5)
    } else if active || response.hovered() {
        palette.text
    } else {
        palette.dim
    };
    let x = match cell.align {
        egui::Align2::LEFT_CENTER => rect.left() + cell.inset,
        egui::Align2::RIGHT_CENTER => rect.right() - cell.inset,
        _ => rect.center().x,
    };
    ui.painter().text(
        egui::pos2(x, rect.center().y),
        cell.align,
        format!("{}{arrow}", cell.label),
        egui::TextStyle::Small.resolve(ui.style()),
        color,
    );
    response
}


fn thumb_grid(app: &mut FolioApp, ui: &mut Ui, pane: usize, events: &mut Vec<Ev>) {
    let palette = app.palette();
    let metrics = app.metrics();
    let index = app.panes[pane].active_index();
    let tab_id = app.panes[pane].tabs[index].id;
    let entries: Vec<model::Entry> = {
        let tab = &app.panes[pane].tabs[index];
        let idxs = model::visible_indices(&tab.entries, &tab.filter);
        idxs.into_iter().map(|i| tab.entries[i].clone()).collect()
    };
    let selected: std::collections::HashSet<_> = app.panes[pane].tabs[index].selected.clone();
    let cursor = app.panes[pane].tabs[index].cursor.clone();
    let cell = 108.0;
    let gap = 8.0;
    let available = ui.available_width().max(cell);
    let cols = ((available + gap) / (cell + gap)).floor().max(1.0) as usize;
    let copy = ui.input(|input| input.modifiers.command);
    let mut need_thumbs = Vec::new();
    ScrollArea::vertical()
        .id_salt(("grid", pane, tab_id))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::new(gap, gap);
            for chunk in entries.chunks(cols) {
                ui.horizontal(|ui| {
                    for (offset, entry) in chunk.iter().enumerate() {
                        let vis_i = entries
                            .iter()
                            .position(|e| e.path == entry.path)
                            .unwrap_or(offset);
                        let is_selected = selected.contains(&entry.path);
                        let is_cursor = cursor.as_ref() == Some(&entry.path);
                        let fill = if is_selected {
                            palette.selection
                        } else if is_cursor {
                            palette.hover
                        } else {
                            palette.panel
                        };
                        let (rect, response) = ui.allocate_exact_size(
                            Vec2::new(cell, cell + 28.0),
                            Sense::click_and_drag(),
                        );
                        ui.painter().rect_filled(rect, 8.0, fill);
                        ui.painter().rect_stroke(
                            rect,
                            8.0,
                            Stroke::new(
                                1.0,
                                if is_selected {
                                    palette.accent
                                } else {
                                    palette.border
                                },
                            ),
                            StrokeKind::Inside,
                        );
                        let thumb_rect = Rect::from_min_size(
                            rect.min + Vec2::new(6.0, 6.0),
                            Vec2::new(cell - 12.0, cell - 12.0),
                        );
                        let mut drew = false;
                        if crate::thumbs::is_image(&entry.path) {
                            match app.thumb_cache.get(&entry.path) {
                                Some(Some(bytes)) => {
                                    if let Ok(color) = crate::preview::decode_color_image(bytes) {
                                        let scale = (thumb_rect.width() / color.width() as f32)
                                            .min(thumb_rect.height() / color.height() as f32)
                                            .min(1.0);
                                        let size = Vec2::new(
                                            color.width() as f32 * scale,
                                            color.height() as f32 * scale,
                                        );
                                        let tex = ui.ctx().load_texture(
                                            format!("thumb-{}", entry.path.display()),
                                            color,
                                            texture_options(app.prefs.pixelated),
                                        );
                                        let img_rect =
                                            Rect::from_center_size(thumb_rect.center(), size);
                                        ui.painter().image(
                                            tex.id(),
                                            img_rect,
                                            Rect::from_min_max(
                                                egui::pos2(0.0, 0.0),
                                                egui::pos2(1.0, 1.0),
                                            ),
                                            Color32::WHITE,
                                        );
                                        drew = true;
                                    }
                                }
                                Some(None) => {}
                                None => need_thumbs.push(entry.path.clone()),
                            }
                        }
                        if !drew {
                            let icon_rect =
                                Rect::from_center_size(thumb_rect.center(), Vec2::splat(36.0));
                            if entry.is_dir {
                                icons::paint(ui.painter(), icon_rect, Icon::Folder, palette.dim);
                            } else {
                                paint_file_icon(ui.painter(), icon_rect, &entry, &palette);
                            }
                        }
                        let name = model::ellipsize(
                            &entry
                                .path
                                .file_name()
                                .map(|n| n.to_string_lossy().into_owned())
                                .unwrap_or_else(|| entry.path.display().to_string()),
                            14,
                        );
                        let name_pos = egui::pos2(rect.left() + 4.0, rect.bottom() - 22.0);
                        ui.painter().text(
                            name_pos,
                            egui::Align2::LEFT_TOP,
                            name,
                            egui::FontId::proportional(metrics.body * 0.85),
                            palette.text,
                        );
                        if response.double_clicked() {
                            events.push(Ev::OpenEntry {
                                pane,
                                path: entry.path.clone(),
                            });
                        } else if response.clicked() {
                            let mods = if copy {
                                ClickMod::Toggle
                            } else if ui.input(|i| i.modifiers.shift) {
                                ClickMod::Range
                            } else {
                                ClickMod::Plain
                            };
                            events.push(Ev::ClickRow {
                                pane,
                                vis_index: vis_i,
                                mods,
                            });
                        }
                        if response.drag_started() {
                            let paths = if selected.contains(&entry.path) {
                                model::selected_ordered(&app.panes[pane].tabs[index])
                            } else {
                                vec![entry.path.clone()]
                            };
                            start_file_drag(&response, paths, events);
                        }
                        response.context_menu(|ui| {
                            entry_context_menu(ui, app, pane, entry, vis_i, events);
                        });
                    }
                });
            }
        });
    for path in need_thumbs {
        events.push(Ev::RequestThumb(path));
    }
}

fn miller_columns(app: &mut FolioApp, ui: &mut Ui, pane: usize, events: &mut Vec<Ev>) {
    let palette = app.palette();
    let path = app.current_path(pane);
    let columns = crate::miller::columns_for(&path);
    let hover = app
        .miller_hover
        .filter(|(p, _)| *p == pane)
        .map(|(_, col)| col);
    // 列间距 4 像素要先扣掉，否则列宽加起来比栏宽多几像素，横向滚动会把第一列的图标推出去。
    const MILLER_GAP: f32 = 4.0;
    let gaps = MILLER_GAP * columns.len().saturating_sub(1) as f32;
    let widths = crate::miller::column_widths(columns.len(), ui.available_width() - gaps, hover);
    let index = app.panes[pane].active_index();
    let current_entries = app.panes[pane].tabs[index].entries.clone();
    let show_hidden = app.show_hidden;
    let row_h = app.metrics().row;
    let mut hovered_col: Option<usize> = None;
    let mut scroll_x_to: Option<f32> = None;
    // 首次进入或路径变化时，把含选中祖先的列滚进水平视口。
    let path_key = path.display().to_string();
    let scroll_key = Id::unique(("miller-scroll-path", pane));
    let need_scroll = ui.ctx().data(|d| d.get_temp::<String>(scroll_key)) != Some(path_key.clone());
    if need_scroll {
        ui.ctx().data_mut(|d| d.insert_temp(scroll_key, path_key));
        // 目标：让倒数第二列（直接父级）尽量可见；宽度累加到那一列左侧。
        if columns.len() >= 2 {
            let target = columns.len() - 2;
            scroll_x_to = Some(widths.iter().take(target).sum::<f32>());
        }
    }
    // 各列撑满整栏剩余高度（和列表视图一样），每列自己竖向滚动；底部留出横向滚动条。
    let column_h = (ui.available_height() - 12.0).max(80.0);
    let mut area = ScrollArea::horizontal()
        .id_salt(("miller", pane))
        .auto_shrink([false, false]);
    if let Some(x) = scroll_x_to {
        area = area.horizontal_scroll_offset(x);
    }
    area.show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = MILLER_GAP;
                for (column_index, column) in columns.iter().enumerate() {
                    let width = widths.get(column_index).copied().unwrap_or(120.0);
                    // 左边留出图标、右边留出目录箭头的位置。
                    let max_chars = crate::miller::chars_for_width((width - 36.0).max(24.0));
                    let response = ui
                        .allocate_ui_with_layout(
                            Vec2::new(width.max(48.0), column_h),
                            Layout::top_down(Align::Min),
                            |ui| {
                                ui.set_max_width(width.max(48.0));
                                ui.set_min_height(column_h);
                                let frame = egui::Frame::new()
                                    .fill(if hover == Some(column_index) {
                                        app.palette().hover
                                    } else {
                                        egui::Color32::TRANSPARENT
                                    })
                                    .inner_margin(egui::Margin::same(2));
                                frame.show(ui, |ui| {
                                    let entries = if column_index + 1 == columns.len() {
                                        current_entries.clone()
                                    } else {
                                        app.strip_cache.get(&column.path, show_hidden).as_ref().clone()
                                    };
                                    let selected_idx = column.selected.as_ref().and_then(|sel| {
                                        entries.iter().position(|e| &e.path == sel)
                                    });
                                    let inner_h = column_h - 4.0;
                                    let mut col_scroll = ScrollArea::vertical()
                                        .id_salt(("miller-col", pane, column_index))
                                        .auto_shrink([false, false])
                                        .min_scrolled_height(inner_h)
                                        .max_height(inner_h);
                                    // 只在路径变化时把选中项滚到列中间，之后不再抢用户的滚动。
                                    if let (true, Some(idx)) = (need_scroll, selected_idx) {
                                        let row_step = row_h + ui.spacing().item_spacing.y;
                                        col_scroll = col_scroll.vertical_scroll_offset(
                                            (idx as f32 * row_step - inner_h * 0.4).max(0.0),
                                        );
                                    }
                                    col_scroll.show(ui, |ui| {
                                        // 列框有 2 像素内边距，内容宽度以它给的为准，不再按整列宽撑开。
                                        ui.set_max_width(ui.available_width());
                                        for entry in &entries {
                                            let selected = column.selected.as_ref() == Some(&entry.path)
                                                || app.panes[pane].tabs[index]
                                                    .selected
                                                    .contains(&entry.path);
                                            let raw = entry.name.clone();
                                            let label = model::ellipsize(&raw, max_chars);
                                            let cell = miller_cell(ui, &palette, entry, &label, selected, row_h)
                                                .on_hover_text(&raw);
                                            // 右键：最后一列就是当前目录，用和列表一样的菜单；
                                            // 祖先列里的项只给按路径能做的操作。
                                            let in_tab = (column_index + 1 == columns.len())
                                                .then(|| current_entries.iter().position(|e| e.path == entry.path))
                                                .flatten();
                                            if let Some(entry_index) = in_tab {
                                                let vis = visible_index(app, pane, entry_index);
                                                if cell.secondary_clicked()
                                                    && !app.panes[pane].tabs[index].selected.contains(&entry.path)
                                                {
                                                    events.push(Ev::ClickRow {
                                                        pane,
                                                        vis_index: vis,
                                                        mods: ClickMod::Plain,
                                                    });
                                                }
                                                cell.context_menu(|ui| {
                                                    entry_context_menu(ui, app, pane, entry, vis, events);
                                                });
                                            } else {
                                                cell.context_menu(|ui| {
                                                    miller_path_menu(ui, pane, entry, events);
                                                });
                                            }
                                            if cell.clicked() {
                                                if entry.is_dir {
                                                    events.push(Ev::Go {
                                                        pane,
                                                        path: entry.path.clone(),
                                                    });
                                                } else {
                                                    events.push(Ev::OpenEntry {
                                                        pane,
                                                        path: entry.path.clone(),
                                                    });
                                                }
                                            }
                                        }
                                        // 列里剩下的空白：右键给当前目录的空白处菜单。
                                        let rest = ui.available_height();
                                        if rest > 4.0 {
                                            let (_, blank) = ui.allocate_exact_size(
                                                Vec2::new(ui.available_width(), rest),
                                                Sense::click(),
                                            );
                                            blank.context_menu(|ui| blank_menu(ui, pane, events));
                                        }
                                    });
                                });
                            },
                        )
                        .response;
                    // 用指针是否在列矩形内判断悬停，比 response.hovered 更稳（内部 ScrollArea 会抢悬停）。
                    if ui.rect_contains_pointer(response.rect) {
                        hovered_col = Some(column_index);
                    }
                }
            });
        });
    let prev = app.miller_hover;
    match hovered_col {
        Some(col) => app.miller_hover = Some((pane, col)),
        None => {
            if app.miller_hover.is_some_and(|(p, _)| p == pane) {
                app.miller_hover = None;
            }
        }
    }
    if app.miller_hover != prev {
        ui.ctx().request_repaint();
    }
}

/// 分栏视图的一行：和列表一样左对齐，前面是文件夹/文件图标，目录右侧有 › 提示。
fn miller_cell(
    ui: &mut Ui,
    palette: &Palette,
    entry: &Entry,
    label: &str,
    selected: bool,
    row_h: f32,
) -> egui::Response {
    let width = ui.available_width().max(40.0);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, row_h), Sense::click());
    let fill = if selected {
        palette.selection
    } else if response.hovered() {
        palette.hover
    } else {
        Color32::TRANSPARENT
    };
    if fill != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, CornerRadius::same(6), fill);
    }
    let text_color = if selected {
        theme::selected_text(palette)
    } else {
        palette.text
    };
    let side = (row_h - 8.0).clamp(10.0, 16.0);
    let icon = Rect::from_center_size(egui::pos2(rect.left() + 6.0 + side * 0.5, rect.center().y), Vec2::splat(side));
    if entry.is_dir {
        let color = theme::mix(palette.accent, palette.panel, if palette.dark { 0.12 } else { 0.0 });
        icons::paint(ui.painter(), icon, Icon::Folder, color);
    } else {
        paint_file_icon(ui.painter(), icon, &entry, &palette);
    }
    let font = egui::TextStyle::Body.resolve(ui.style());
    let galley = ui.painter().layout_no_wrap(label.to_string(), font.clone(), text_color);
    let text_pos = egui::pos2(icon.right() + 6.0, rect.center().y - galley.size().y * 0.5);
    ui.painter()
        .with_clip_rect(rect.shrink2(Vec2::new(14.0, 0.0)).with_min_x(rect.left()))
        .galley(text_pos, galley, text_color);
    if entry.is_dir {
        ui.painter().text(
            egui::pos2(rect.right() - 6.0, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            "›",
            font,
            if selected { text_color } else { palette.dim },
        );
    }
    response
}

fn file_list(app: &mut FolioApp, ui: &mut Ui, pane: usize, events: &mut Vec<Ev>) {
    let palette = app.palette();
    let index = app.panes[pane].active_index();
    let loading = app.panes[pane].tabs[index].loading;
    let error = app.panes[pane].tabs[index].error.clone();
    let visible = model::visible_indices(
        &app.panes[pane].tabs[index].entries,
        &app.panes[pane].tabs[index].filter,
    );
    let metrics = app.metrics();
    let width = ui.available_width();
    let name_only = app.panes[pane].tabs[index].name_only;
    let cols = visible_columns(app, width, metrics, name_only);
    let list_h = ui.available_height().max(40.0);
    let origin = ui.next_widget_position();
    let list_rect = Rect::from_min_size(origin, Vec2::new(width, list_h));
    ui.advance_cursor_after_rect(list_rect);
    let mut list_ui = ui.new_child(egui::UiBuilder::new().max_rect(list_rect));
    let background = list_ui.interact(
        list_rect,
        Id::unique(("list-bg", pane, index)),
        Sense::click(),
    );
    if app.layout.watermark {
        oc::watermark(app, &list_ui, list_rect, &app.panes[pane].tabs[index].path);
    }

    if visible.is_empty() {
        list_ui.add_space(12.0);
        if let Some(error) = &error {
            list_ui.label(RichText::new(error).color(palette.danger));
        } else if loading {
            list_ui.horizontal(|ui| {
                ui.spinner();
                ui.label("正在读取…");
            });
        } else if app.panes[pane].tabs[index].filter.is_empty() {
            list_ui.label(RichText::new("这个文件夹是空的").color(palette.dim));
        } else {
            list_ui.label(RichText::new("没有匹配的文件").color(palette.dim));
        }
    } else {
        let reveal = app.panes[pane].tabs[index].reveal;
        let cursor = app.panes[pane].tabs[index].cursor.clone();
        let mut area = ScrollArea::vertical()
            .id_salt(("files", pane, app.panes[pane].tabs[index].id))
            .auto_shrink([false, false]);
        if reveal {
            if let Some(cursor) = &cursor {
                if let Some(row) = visible.iter().position(|entry| {
                    app.panes[pane].tabs[index].entries[*entry].path == *cursor
                }) {
                    area = area.vertical_scroll_offset(row as f32 * (metrics.row + 1.0));
                }
            }
            app.panes[pane].tabs[index].reveal = false;
        }
        list_ui.spacing_mut().item_spacing.y = 1.0;
        let tab_id = app.panes[pane].tabs[index].id;
        area.show_rows(&mut list_ui, metrics.row, visible.len(), |ui, range| {
            for row in range {
                let entry_index = visible[row];
                draw_row(
                    app, ui, pane, entry_index, row, &cols, width, metrics, tab_id, events,
                );
            }
        });
    }

    if background.clicked() {
        events.push(Ev::ClearSelection(pane));
    }
    background.context_menu(|ui| blank_menu(ui, pane, events));
    if let Some(payload) = background.dnd_release_payload::<Vec<std::path::PathBuf>>() {
        let copy = ui.input(|input| input.modifiers.command);
        events.push(Ev::Drop {
            paths: (*payload).clone(),
            dest: app.current_path(pane),
            copy,
        });
    }
}

fn draw_row(
    app: &mut FolioApp,
    ui: &mut Ui,
    pane: usize,
    entry_index: usize,
    row: usize,
    cols: &[(Field, f32)],
    width: f32,
    metrics: Metrics,
    tab_id: u64,
    events: &mut Vec<Ev>,
) {
    let palette = app.palette();
    let index = app.panes[pane].active_index();
    let entry = app.panes[pane].tabs[index].entries[entry_index].clone();
    let selected = app.panes[pane].tabs[index].selected.contains(&entry.path);
    let cursor = app.panes[pane].tabs[index].cursor.as_ref() == Some(&entry.path);
    let renaming = app.panes[pane].tabs[index]
        .renaming
        .as_ref()
        .is_some_and(|state| state.path == entry.path);
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(width, metrics.row), Sense::click_and_drag());
    let card = rect.shrink2(Vec2::new(0.0, 1.0));
    let bg = if selected {
        palette.selection
    } else if response.hovered() {
        palette.hover
    } else {
        Color32::TRANSPARENT
    };
    let bg = if bg == Color32::TRANSPARENT && row % 2 == 1 && app.prefs.row_shading > 0 {
        theme::mix(palette.panel, palette.text, f32::from(app.prefs.row_shading) / 200.0)
    } else {
        bg
    };
    if bg != Color32::TRANSPARENT {
        ui.painter().rect_filled(card, CornerRadius::same(7), bg);
    }
    let age_shown = cols.iter().any(|(field, _)| *field == Field::Age);
    if let (Some(modified), false) = (entry.modified, age_shown) {
        let tone = crate::age::heat(modified, std::time::SystemTime::now());
        let color = theme::mix(theme::heat_color(&palette, tone), palette.panel, 0.25);
        let inset = (card.height() * 0.28).round();
        let mark = Rect::from_min_max(
            egui::pos2(card.left() + 3.0, card.top() + inset),
            egui::pos2(card.left() + 6.0, card.bottom() - inset),
        );
        ui.painter().rect_filled(mark, CornerRadius::same(2), color);
    }
    if cursor {
        ui.painter().rect_stroke(
            card,
            CornerRadius::same(7),
            Stroke::new(1.0, palette.accent.gamma_multiply(0.75)),
            StrokeKind::Inside,
        );
    }
    if entry.is_dir && response.dnd_hover_payload::<Vec<std::path::PathBuf>>().is_some() {
        ui.painter().rect_stroke(
            card,
            CornerRadius::same(7),
            Stroke::new(1.5, palette.accent),
            StrokeKind::Inside,
        );
    }

    let icon = Rect::from_center_size(
        egui::pos2(rect.left() + metrics.name_inset * 0.5 + 2.0, rect.center().y),
        Vec2::splat(metrics.icon_w),
    );
    if entry.is_dir {
        let color = theme::mix(palette.accent, palette.panel, if palette.dark { 0.12 } else { 0.0 });
        icons::paint(ui.painter(), icon, Icon::Folder, color);
    } else {
        paint_file_icon(ui.painter(), icon, &entry, &palette);
    }
    if entry.is_symlink {
        let badge = Rect::from_center_size(icon.right_bottom() - Vec2::splat(2.0), Vec2::splat(9.0));
        ui.painter().circle_filled(badge.center(), 5.0, palette.panel);
        icons::paint(ui.painter(), badge, Icon::Link, palette.text);
    }
    if let Some(color) = crate::tags::color_of(&app.tags, &entry.path) {
        if let Some((red, green, blue)) = crate::tags::rgb(&color) {
            let dot = icon.right_top() + Vec2::new(-1.0, 2.0);
            ui.painter().circle_filled(dot, 4.5, palette.panel);
            ui.painter()
                .circle_filled(dot, 3.5, Color32::from_rgb(red, green, blue));
        }
    }

    let name_w = (name_width(width, cols) - metrics.name_inset).max(20.0);
    let name_rect = Rect::from_min_size(
        egui::pos2(rect.left() + metrics.name_inset, rect.top()),
        Vec2::new(name_w, rect.height()),
    );
    if renaming {
        let focus = app.panes[pane].tabs[index]
            .renaming
            .as_ref()
            .is_some_and(|state| state.focus);
        if let Some(state) = &mut app.panes[pane].tabs[index].renaming {
            state.focus = false;
            let mut edit_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(name_rect.shrink(2.0))
                    .layout(Layout::left_to_right(Align::Center)),
            );
            let edit_id = edit_ui.make_persistent_id(("rename", tab_id));
            if focus {
                // 先给焦点、摆好选区再画：打开这一帧里敲的键直接进输入框。
                // 选区 / 光标只在这里用一次（take），之后输入框自己管。
                begin_rename_focus(ui.ctx(), edit_id, state.select.take(), state.cursor.take());
            }
            let live = ui.memory(|memory| memory.has_focus(edit_id));
            if let Some(seen) = app.field_seen.get_mut(pane) {
                seen.rename_drawn = true;
                seen.rename_live = live;
            }
            let output = TextEdit::singleline(&mut state.buf)
                .id(edit_id)
                .desired_width(name_rect.width())
                .show(&mut edit_ui);
            if crate::debugkeys::on() {
                crate::debugkeys::log(format!(
                    "  rename field id={:?} requested={} has_focus={} buf={:?} range={:?}",
                    edit_id,
                    focus,
                    output.response.has_focus(),
                    state.buf,
                    output.cursor_range.map(|r| (r.primary.index.0, r.secondary.index.0)),
                ));
            }
            let enter = ui.input(|input| input.key_pressed(Key::Enter));
            let escape = ui.input(|input| input.key_pressed(Key::Escape));
            if live {
                // 焦点中途丢了（比如这一行下一帧没画出来）时，补进来的字接在光标后面。
                if let Some(range) = output.cursor_range {
                    state.cursor = Some(range.primary.index.0);
                }
            }
            if live && escape {
                events.push(Ev::CancelRename(pane));
            } else if live && enter {
                events.push(Ev::CommitRename(pane));
            } else if !focus
                && !enter
                && !escape
                && !output.response.has_focus()
                && output.response.clicked_elsewhere()
            {
                // 只有点了别处才算「离开即确认」。焦点被 egui 自己清掉（这一行有一帧没画、
                // 窗口失焦……）不算，字由 settle_typing 接着收、焦点要回来。
                events.push(Ev::CommitRename(pane));
            }
        }
    } else {
        let chars = (name_w / (metrics.body * 0.93).max(12.0)).floor().max(4.0) as usize;
        let kind_shown = cols.iter().any(|(field, _)| *field == Field::Kind);
        let hide_ext = !app.prefs.show_ext || (app.prefs.hide_ext_with_type && kind_shown);
        let shown_name = if hide_ext {
            crate::oclayout::split_ext(&entry.name, entry.is_dir).0
        } else {
            entry.name.as_str()
        };
        let name = model::ellipsize(shown_name, chars);
        // 坏链接：链接在，目标不在。读目录时跟随失败，所以没有大小。
        let broken = entry.is_symlink && !entry.is_dir && entry.size.is_none();
        let color = if broken { palette.danger } else { palette.text };
        paint_name(ui, &palette, &name, entry.is_dir, name_rect, app.font_id(metrics.body), color);
    }

    let mut x = rect.left() + name_width(width, cols);
    for (field, w) in cols.iter().copied() {
        let cell = Rect::from_min_size(egui::pos2(x, rect.top()), Vec2::new(w, rect.height()));
        x += w;
        // 数字列可选等宽字，上下对齐。
        let num_font = |size: f32| {
            if app.prefs.mono_numbers {
                egui::FontId::monospace(size)
            } else {
                app.font_id(size)
            }
        };
        let chip_font = num_font(metrics.chip_font);
        let look = CellLook {
            age_colors: app.prefs.age_colors,
            big_highlight: app.prefs.big_highlight,
        };
        match field {
            Field::Size => paint_size(ui, &palette, &entry, cell, metrics, chip_font, app.layout.size_chips, look),
            Field::Age => paint_age(ui, &palette, &entry, cell, metrics, num_font(metrics.chip_font), look),
            Field::Modified => paint_mtime(ui, &palette, entry.modified, cell, num_font(metrics.chip_font + 1.0), look),
            Field::Created => paint_mtime(ui, &palette, entry.created, cell, num_font(metrics.chip_font + 1.0), look),
            Field::Accessed => paint_mtime(ui, &palette, entry.accessed, cell, num_font(metrics.chip_font + 1.0), look),
            _ => paint_text_cell(ui, &palette, &entry, field, cell, app.font_id(metrics.chip_font + 1.0)),
        }
    }

    let mods = ui.input(|input| {
        if input.modifiers.shift {
            ClickMod::Range
        } else if input.modifiers.command {
            ClickMod::Toggle
        } else {
            ClickMod::Plain
        }
    });
    if response.middle_clicked() && entry.is_symlink {
        // 中键点链接：在新标签打开它的目标，文件目标会被选中。
        events.push(Ev::OpenLinkTarget {
            pane,
            path: entry.path.clone(),
            new_tab: true,
        });
    } else if response.middle_clicked() && entry.is_dir {
        events.push(Ev::NewTab {
            pane,
            path: Some(entry.path.clone()),
        });
    } else if response.clicked() {
        events.push(Ev::ClickRow {
            pane,
            vis_index: visible_index(app, pane, entry_index),
            mods,
        });
        if response.double_clicked() {
            events.push(Ev::OpenEntry {
                pane,
                path: entry.path.clone(),
            });
        }
    } else if response.secondary_clicked() && !selected {
        events.push(Ev::ClickRow {
            pane,
            vis_index: visible_index(app, pane, entry_index),
            mods: ClickMod::Plain,
        });
    }
    if response.drag_started() {
        let paths = if selected {
            model::selected_ordered(&app.panes[pane].tabs[index])
        } else {
            vec![entry.path.clone()]
        };
        start_file_drag(&response, paths, events);
    }
    if entry.is_dir {
        if let Some(payload) = response.dnd_release_payload::<Vec<std::path::PathBuf>>() {
            let copy = ui.input(|input| input.modifiers.command);
            events.push(Ev::Drop {
                paths: (*payload).clone(),
                dest: entry.path.clone(),
                copy,
            });
        }
    }
    response.context_menu(|ui| {
        let vis = visible_index(app, pane, entry_index);
        entry_context_menu(ui, app, pane, &entry, vis, events);
    });
}


fn start_file_drag(response: &egui::Response, paths: Vec<std::path::PathBuf>, events: &mut Vec<Ev>) {
    if paths.is_empty() {
        return;
    }
    response.dnd_set_drag_payload(paths.clone());
    events.push(Ev::DragOffer(paths));
}

fn can_transfer_other(app: &FolioApp, pane: usize) -> bool {
    !app.single_pane && crate::fsops::dir_is_writable(&app.current_path(1 - pane))
}

fn pointer_left_egui(ui: &Ui) -> bool {
    let rect = ui.ctx().content_rect().expand(4.0);
    match ui.input(|input| input.pointer.latest_pos()) {
        Some(pos) => !rect.contains(pos),
        None => false,
    }
}

/// 空白处右键菜单（列表、缩略图、分栏视图共用），作用于当前目录。
fn blank_menu(ui: &mut Ui, pane: usize, events: &mut Vec<Ev>) {
    let mut g = MenuGroups::default();
    if g.item(ui, Icon::Paste, "粘贴") {
        events.push(Ev::Paste {
            pane,
            text: String::new(),
        });
    }
    if g.item(ui, Icon::FolderPlus, "新建文件夹") {
        events.push(Ev::NewFolder(pane));
    }
    if g.item(ui, Icon::FilePlus, "新建文件") {
        events.push(Ev::NewFile(pane));
    }
    if g.item(ui, Icon::Note, "新建笔记") {
        events.push(Ev::NewNote);
    }
    if g.item(ui, Icon::File, "从模板新建") {
        events.push(Ev::OpenTemplates);
    }
    g.group();
    if g.item(ui, Icon::OtherPane, "在另一栏打开") {
        events.push(Ev::OpenOther(pane));
    }
    if g.item(ui, Icon::Terminal, "在终端中打开") {
        events.push(Ev::OpenTerminal(pane));
    }
    if g.item(ui, Icon::Refresh, "刷新") {
        events.push(Ev::Refresh(pane));
    }
    if g.item(ui, Icon::Check, "反选") {
        events.push(Ev::InvertSelection);
    }
    if g.item(ui, Icon::Edit, "编辑路径") {
        events.push(Ev::BeginPathEdit(pane));
    }
    g.flush(ui);
    copy_path_menu(ui, pane, true, events);
    g.group();
    if g.item(ui, Icon::Search, "搜索") {
        events.push(Ev::OpenSearch);
    }
    if g.item(ui, Icon::Eye, "预览") {
        events.push(Ev::TogglePreview);
    }
    if g.item(ui, Icon::ViewNames, "隐藏其他列") {
        events.push(Ev::ToggleColumns);
    }
    if g.item(ui, Icon::ViewList, "自定义视图") {
        events.push(Ev::OpenCustomView);
    }
    g.group();
    if g.item(ui, Icon::Edit, "批量改名") {
        events.push(Ev::OpenBatch);
    }
    if g.item(ui, Icon::Terminal, "运行脚本") {
        events.push(Ev::OpenScript);
    }
    if g.item(ui, Icon::Download, "下载视频") {
        events.push(Ev::OpenDownload);
    }
    if g.item(ui, Icon::Phone, "手机和云存储") {
        events.push(Ev::OpenStorage);
    }
    if g.item(ui, Icon::DualPane, "工作区") {
        events.push(Ev::OpenWorkspace);
    }
    g.group();
    if g.item(ui, Icon::Undo, "撤销") {
        events.push(Ev::Undo);
    }
}

fn entry_context_menu(
    ui: &mut Ui,
    app: &FolioApp,
    pane: usize,
    entry: &Entry,
    vis_index: usize,
    events: &mut Vec<Ev>,
) {
    let select_this = |events: &mut Vec<Ev>| {
        events.push(Ev::ClickRow {
            pane,
            vis_index,
            mods: ClickMod::Plain,
        });
    };
    let mut g = MenuGroups::default();
    // 打开
    if g.item(ui, Icon::Open, "打开") {
        events.push(Ev::OpenEntry {
            pane,
            path: entry.path.clone(),
        });
    }
    if !entry.is_dir && g.item(ui, Icon::AppGrid, "用其他应用打开") {
        events.push(Ev::OpenWithPicker(entry.path.clone()));
    }
    if g.item(ui, Icon::Eye, "预览") {
        events.push(Ev::TogglePreview);
    }
    if entry.is_dir && g.item(ui, Icon::Plus, "在新标签打开") {
        events.push(Ev::NewTab {
            pane,
            path: Some(entry.path.clone()),
        });
    }
    if g.item(ui, Icon::OtherPane, "在另一栏打开") {
        select_this(events);
        events.push(Ev::OpenOther(pane));
    }
    if g.item(ui, Icon::Plus, "在另一侧新建标签页打开") {
        select_this(events);
        events.push(Ev::OpenOtherNewTab(pane));
    }
    if entry.is_symlink && g.item(ui, Icon::Link, "打开链接目标") {
        events.push(Ev::OpenLinkTarget {
            pane,
            path: entry.path.clone(),
            new_tab: false,
        });
    }
    if entry.is_symlink && g.item(ui, Icon::Link, "在新标签打开链接目标") {
        events.push(Ev::OpenLinkTarget {
            pane,
            path: entry.path.clone(),
            new_tab: true,
        });
    }
    // 剪贴板与发送
    g.group();
    if g.item(ui, Icon::Copy, "复制") {
        events.push(Ev::CopySel(pane));
    }
    if g.item(ui, Icon::Cut, "剪切") {
        events.push(Ev::CutSel(pane));
    }
    if can_transfer_other(app, pane) {
        let in_sel = app.panes[pane].tabs[app.panes[pane].active_index()]
            .selected
            .contains(&entry.path);
        if g.item(ui, Icon::Copy, "复制到另一侧") {
            if !in_sel {
                select_this(events);
            }
            events.push(Ev::CopyToOther(pane));
        }
        if g.item(ui, Icon::OtherPane, "移动到另一侧") {
            if !in_sel {
                select_this(events);
            }
            events.push(Ev::MoveToOther(pane));
        }
    }
    if g.item(ui, Icon::Paste, "粘贴") {
        events.push(Ev::Paste {
            pane,
            text: String::new(),
        });
    }
    g.flush(ui);
    copy_path_menu(ui, pane, false, events);
    let here = app.panes[pane].tabs[app.panes[pane].active_index()].path.clone();
    let targets: Vec<&std::path::PathBuf> = app.recent_targets.iter().filter(|dir| **dir != here).collect();
    if !targets.is_empty() {
        let in_selection = app.panes[pane].tabs[app.panes[pane].active_index()].selected.contains(&entry.path);
        for (title, do_move) in [("复制到最近目标", false), ("移动到最近目标", true)] {
            icon_menu(ui, Icon::Clock, title, |ui| {
                for dest in &targets {
                    let name = dest.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| dest.display().to_string());
                    if menu_entry(ui, Icon::Folder, &name).on_hover_text(dest.display().to_string()).clicked() {
                        if !in_selection {
                            select_this(events);
                        }
                        events.push(Ev::SendToTarget { pane, dest: (*dest).clone(), do_move });
                        ui.close();
                    }
                }
                ui.separator();
                if menu_item(ui, Icon::Close, "清除最近目标") {
                    events.push(Ev::ClearRecentTargets);
                }
            });
        }
    }
    // 修改
    g.group();
    if g.item(ui, Icon::Edit, "重命名  F2") {
        select_this(events);
        events.push(Ev::BeginRename(pane));
    }
    if g.item(ui, Icon::Duplicate, "制作副本") {
        select_this(events);
        events.push(Ev::Duplicate(pane));
    }
    if g.item(ui, Icon::FolderPlus, "从所选新建文件夹") {
        if !app.panes[pane].tabs[app.panes[pane].active_index()]
            .selected
            .contains(&entry.path)
        {
            select_this(events);
        }
        events.push(Ev::NewFolderFromSelection(pane));
    }
    g.flush(ui);
    icon_menu(ui, Icon::Link, "在另一栏建链接", |ui| {
        if menu_item(ui, Icon::Link, "符号链接") {
            events.push(Ev::MakeLinks { pane, hard: false });
        }
        if !entry.is_dir && menu_item(ui, Icon::Link, "硬链接（同一文件系统）") {
            events.push(Ev::MakeLinks { pane, hard: true });
        }
    });
    if crate::preview::kind_for(&entry.path) == crate::preview::Kind::Image
        && g.item(ui, Icon::Image, "转换图片")
    {
        events.push(Ev::OpenConvert(entry.path.clone()));
    }
    let tab = &app.panes[pane].tabs[app.panes[pane].active_index()];
    let in_archive_selection = tab.selected.contains(&entry.path);
    let archive_paths = if in_archive_selection {
        model::selected_ordered(tab)
    } else {
        vec![entry.path.clone()]
    };
    let all_archives = !archive_paths.is_empty()
        && archive_paths
            .iter()
            .all(|path| crate::archive::kind_of(path).is_some());
    let single_archive = archive_paths.len() == 1 && all_archives;
    g.flush(ui);
    icon_menu(ui, Icon::Archive, "压缩", |ui| {
        if menu_item(ui, Icon::Archive, "ZIP") {
            if !in_archive_selection {
                select_this(events);
            }
            events.push(Ev::CompressSelection(crate::archive::CompressFormat::Zip));
        }
        if menu_item(ui, Icon::Archive, "tar.gz") {
            if !in_archive_selection {
                select_this(events);
            }
            events.push(Ev::CompressSelection(crate::archive::CompressFormat::TarGz));
        }
    });
    if all_archives && g.item(ui, Icon::Archive, "解压缩") {
        if !in_archive_selection {
            select_this(events);
        }
        events.push(Ev::ExtractSelection);
    }
    if single_archive && g.item(ui, Icon::Archive, "查看压缩包") {
        if !in_archive_selection {
            select_this(events);
        }
        events.push(Ev::PeekArchive);
    }
    if (entry.name.ends_with(".2do") || entry.name.ends_with(".2dx"))
        && g.item(ui, Icon::Check, "切换笔记完成")
    {
        events.push(Ev::ToggleNote(entry.path.clone()));
    }
    if entry.is_dir && g.item(ui, Icon::Star, "收藏") {
        events.push(Ev::ToggleFav(entry.path.clone()));
    }
    // 删除
    g.group();
    if g.item(ui, Icon::Trash, "移到回收站") {
        events.push(Ev::Trash(pane));
    }
    // 属性
    g.group();
    if g.item(ui, Icon::Info, "属性") {
        events.push(Ev::ShowDetails(pane));
    }
}


/// 分栏视图里祖先列条目的右键菜单：只做不依赖当前选择的、按路径的操作。
fn miller_path_menu(ui: &mut Ui, pane: usize, entry: &Entry, events: &mut Vec<Ev>) {
    let mut g = MenuGroups::default();
    if g.item(ui, Icon::Open, "打开") {
        if entry.is_dir {
            events.push(Ev::Go {
                pane,
                path: entry.path.clone(),
            });
        } else {
            events.push(Ev::OpenEntry {
                pane,
                path: entry.path.clone(),
            });
        }
    }
    if entry.is_dir && g.item(ui, Icon::Plus, "在新标签打开") {
        events.push(Ev::NewTab {
            pane,
            path: Some(entry.path.clone()),
        });
    }
    if entry.is_dir && g.item(ui, Icon::OtherPane, "在另一栏打开") {
        events.push(Ev::Go {
            pane: 1 - pane,
            path: entry.path.clone(),
        });
    }
    g.group();
    if g.item(ui, Icon::Copy, "复制路径") {
        ui.ctx().copy_text(entry.path.display().to_string());
    }
    if entry.is_dir {
        g.group();
        if g.item(ui, Icon::Star, "收藏") {
            events.push(Ev::ToggleFav(entry.path.clone()));
        }
    }
}

fn visible_index(app: &FolioApp, pane: usize, entry_index: usize) -> usize {
    let index = app.panes[pane].active_index();
    let tab = &app.panes[pane].tabs[index];
    model::visible_indices(&tab.entries, &tab.filter)
        .iter()
        .position(|index| *index == entry_index)
        .unwrap_or(0)
}

fn paint_size(
    ui: &Ui,
    palette: &Palette,
    entry: &Entry,
    rect: Rect,
    metrics: Metrics,
    font: egui::FontId,
    chips: bool,
    look: CellLook,
) {
    let label = model::size_label(entry);
    let big = look.big_highlight && entry.size.is_some_and(|size| size >= BIG_SIZE);
    if !chips {
        // OneCommander 的样子：右对齐的纯文字，文件夹还没量出来时是淡的。
        let color = match entry.size_kind {
            _ if big => theme::heat_color(palette, 1.0),
            model::SizeKind::Known if !entry.is_dir || entry.size.is_some() => theme::mix(palette.dim, palette.text, 0.55),
            _ => palette.dim,
        };
        let galley = ui.painter().layout_no_wrap(label, font, color);
        let pos = egui::pos2(rect.right() - 10.0 - galley.size().x, rect.center().y - galley.size().y * 0.5);
        ui.painter().with_clip_rect(rect).galley(pos, galley, color);
        return;
    }
    let galley = ui
        .painter()
        .layout_no_wrap(label, font, palette.dim);
    let chip_w = (galley.size().x + 16.0).min(rect.width() - 8.0);
    let chip = Rect::from_center_size(
        rect.center(),
        Vec2::new(chip_w, metrics.chip),
    );
    let colors = match entry.size {
        Some(size) if matches!(entry.size_kind, model::SizeKind::Known | model::SizeKind::Partial) => {
            Some(theme::chip_colors(palette, theme::heat_color(palette, model::size_heat(size))))
        }
        _ => None,
    };
    let text_color = match colors {
        Some((fill, text)) => {
            ui.painter()
                .rect_filled(chip, CornerRadius::same((metrics.chip * 0.5) as u8), fill);
            text
        }
        None => palette.dim,
    };
    let pos = chip.center() - galley.size() * 0.5;
    ui.painter().galley(pos, galley, text_color);
}


/// 「大小高亮」从多大开始（1 GB）。
const BIG_SIZE: u64 = 1 << 30;

/// 设置里影响单元格配色的几项。
#[derive(Clone, Copy)]
struct CellLook {
    age_colors: bool,
    big_highlight: bool,
}

/// 「距今」列：按时长分档的彩色圆角小块，深色字（仿 OneCommander）。关掉按新旧上色时是淡色文字。
fn paint_age(ui: &Ui, palette: &Palette, entry: &Entry, rect: Rect, metrics: Metrics, font: egui::FontId, look: CellLook) {
    let Some(modified) = entry.modified else {
        return;
    };
    let (label, band) = crate::oclayout::age_badge(modified, std::time::SystemTime::now());
    if !look.age_colors {
        ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, label, font, theme::mix(palette.dim, palette.text, 0.55));
        return;
    }
    let (r, g, b) = crate::oclayout::band_rgb(band);
    let text = Color32::from_rgb(28, 30, 36);
    let galley = ui.painter().layout_no_wrap(label, font, text);
    let w = (galley.size().x + 12.0).clamp(30.0, rect.width() - 6.0);
    let h = (metrics.chip - 2.0).min(rect.height() - 4.0).max(10.0);
    let chip = Rect::from_center_size(rect.center(), Vec2::new(w, h));
    ui.painter().rect_filled(chip, CornerRadius::same(4), Color32::from_rgb(r, g, b));
    ui.painter().galley(chip.center() - galley.size() * 0.5, galley, text);
}

/// 文件名：扩展名画淡一点（「报表」亮、「.xlsx」淡），文件夹整个名字一样亮。
fn paint_name(ui: &Ui, palette: &Palette, name: &str, is_dir: bool, rect: Rect, font: egui::FontId, color: Color32) {
    let (stem, ext) = crate::oclayout::split_ext(name, is_dir);
    let mut job = egui::text::LayoutJob::default();
    job.append(stem, 0.0, egui::TextFormat::simple(font.clone(), color));
    if !ext.is_empty() {
        job.append(ext, 0.0, egui::TextFormat::simple(font, theme::mix(color, palette.panel, 0.45)));
    }
    let galley = ui.painter().layout_job(job);
    let pos = egui::pos2(rect.left(), rect.center().y - galley.size().y * 0.5);
    ui.painter().with_clip_rect(rect).galley(pos, galley, color);
}

fn paint_mtime(ui: &Ui, palette: &Palette, time: Option<std::time::SystemTime>, rect: Rect, font: egui::FontId, look: CellLook) {
    // 只给文字上色，不画底也不画框；和表头一样居中。
    let (label, color) = match time {
        Some(modified) if !look.age_colors => (model::format_mtime(modified), theme::mix(palette.dim, palette.text, 0.55)),
        Some(modified) => {
            let age = crate::age::heat(modified, std::time::SystemTime::now());
            (model::format_mtime(modified), theme::mtime_text_color(palette, age))
        }
        None => ("—".to_string(), palette.dim),
    };
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, label, font, color);
}

/// 文件的图标：认得出类型的画彩色文档图标（PDF、XLS、DOC…），认不出的画原来的线条图标。
fn paint_file_icon(painter: &egui::Painter, rect: Rect, entry: &Entry, palette: &Palette) {
    let kind = crate::filetype::kind_of(&entry.name, entry.mode);
    if !crate::filetype::paint(painter, rect, kind) {
        icons::paint(painter, rect, Icon::File, palette.dim);
    }
}

/// 名称以外这一栏真正放得下的列和各自宽度（按用户的顺序，窄了从后往前藏）。
fn visible_columns(app: &FolioApp, width: f32, metrics: Metrics, name_only: bool) -> Vec<(Field, f32)> {
    let widths = |field: Field| field.width(metrics.body, metrics.size_w, metrics.date_w);
    crate::columns::fit(&app.fields(), width, metrics.body, widths, name_only || app.hide_columns)
        .into_iter()
        .map(|field| (field, widths(field)))
        .collect()
}

fn name_width(width: f32, cols: &[(Field, f32)]) -> f32 {
    let used: f32 = cols.iter().map(|(_, w)| *w).sum();
    (width - used).max(80.0)
}

/// 类型、权限、所有者、文件数、所在位置这些纯文字列。
fn paint_text_cell(ui: &Ui, palette: &Palette, entry: &Entry, field: Field, cell: Rect, font: egui::FontId) {
    let text = match field {
        Field::Kind => model::kind_label(entry),
        Field::Perms => model::perms_label(entry.mode),
        Field::Owner => entry.uid.map(crate::fsops::owner_name).unwrap_or_else(|| "—".to_string()),
        Field::Items => model::items_label(entry),
        Field::Path => model::parent_label(&entry.path),
        _ => String::new(),
    };
    if text.is_empty() {
        return;
    }
    let room = (cell.width() - 12.0).max(10.0);
    let mono = egui::FontId::monospace(font.size);
    let text = match field {
        Field::Path => fit_text(ui, &text, &font, room, true),
        // 权限固定 10 个字符，截断就看不懂了，列宽按它留够。
        Field::Perms => text,
        _ => fit_text(ui, &text, &font, room, false),
    };
    let (pos, align) = if column_align(field) == egui::Align2::CENTER_CENTER {
        (cell.center(), egui::Align2::CENTER_CENTER)
    } else {
        (egui::pos2(cell.left() + 6.0, cell.center().y), egui::Align2::LEFT_CENTER)
    };
    let font = if field == Field::Perms { mono } else { font };
    ui.painter().text(pos, align, text, font, palette.dim);
}

/// 按实际字宽截断到 `room` 以内（中文一个字差不多两个英文字母宽，按字数估会估错）。
/// `from_start` 为真时保留结尾（路径看最后几级）。
fn fit_text(ui: &Ui, text: &str, font: &egui::FontId, room: f32, from_start: bool) -> String {
    let width = |s: &str| {
        ui.painter()
            .layout_no_wrap(s.to_string(), font.clone(), Color32::WHITE)
            .size()
            .x
    };
    if width(text) <= room {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut keep = chars.len();
    while keep > 1 {
        keep -= 1;
        let candidate: String = if from_start {
            std::iter::once('…').chain(chars[chars.len() - keep..].iter().copied()).collect()
        } else {
            chars[..keep].iter().copied().chain(std::iter::once('…')).collect()
        };
        if width(&candidate) <= room {
            return candidate;
        }
    }
    "…".to_string()
}

fn small(ui: &mut Ui, text: &str) -> egui::Response {
    ui.add(Button::new(text).small())
}

/// 方形图标按钮：平时没有底色，悬停时浅底，`selected` 时淡强调色底。
/// 原来按钮上的中文名放进悬停提示里。
fn icon_button(ui: &mut Ui, palette: &Palette, icon: Icon, tip: &str, selected: bool) -> egui::Response {
    let side = (ui.spacing().interact_size.y + 2.0).max(24.0);
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(side), Sense::click());
    let fill = if selected {
        palette.selection
    } else if response.hovered() {
        palette.hover
    } else {
        Color32::TRANSPARENT
    };
    if fill != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, CornerRadius::same(7), fill);
    }
    let color = if selected {
        theme::selected_text(palette)
    } else if response.hovered() {
        palette.text
    } else {
        theme::mix(palette.dim, palette.text, 0.35)
    };
    icons::paint(ui.painter(), rect.shrink((side * 0.2).round()), icon, color);
    response.on_hover_text(tip)
}

fn copy_path_menu(ui: &mut Ui, pane: usize, current: bool, events: &mut Vec<Ev>) {
    icon_menu(ui, Icon::Copy, if current { "复制当前目录路径" } else { "复制路径" }, |ui| {
        for (icon, label, style) in [
            (Icon::File, "普通路径", crate::pathcopy::Format::Plain),
            (Icon::Link, "文件 URI", crate::pathcopy::Format::Uri),
            (Icon::Terminal, "Shell 转义", crate::pathcopy::Format::Shell),
        ] {
            if menu_item(ui, icon, label) {
                events.push(Ev::CopyPathAs { pane, style, current });
            }
        }
    });
}

/// 菜单项左侧的线条图标，颜色跟随文字（悬停、禁用时一起变）。
fn menu_icon<'a>(ui: &Ui, icon: Icon) -> egui::Atom<'a> {
    let side = ui.text_style_height(&egui::TextStyle::Body).round().max(14.0);
    egui::Atom::paint(Vec2::splat(side), move |ui, args| {
        icons::paint(ui.painter(), args.rect, icon, args.fallback_text_color);
    })
}

/// 菜单里不可点的说明行（输入框上方的标题），同样带图标。
fn menu_label(ui: &mut Ui, icon: Icon, text: impl Into<egui::WidgetText>) {
    ui.horizontal(|ui| {
        let side = ui.text_style_height(&egui::TextStyle::Body).round().max(14.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
        icons::paint(ui.painter(), rect, icon, ui.visuals().text_color());
        ui.label(text);
    });
}

/// 带图标的菜单项，返回 Response 以便加悬停提示；点击后不自动关菜单。
fn menu_entry(ui: &mut Ui, icon: Icon, label: impl Into<egui::WidgetText>) -> egui::Response {
    let atom = menu_icon(ui, icon);
    ui.add(Button::new((atom, label)).frame(false))
}

/// 带图标的菜单项，点击后关闭菜单。
fn menu_item(ui: &mut Ui, icon: Icon, label: &str) -> bool {
    let clicked = menu_entry(ui, icon, label).clicked();
    if clicked {
        ui.close();
    }
    clicked
}

/// 带图标的子菜单。
fn icon_menu<R>(ui: &mut Ui, icon: Icon, label: &str, add: impl FnOnce(&mut Ui) -> R) {
    let atom = menu_icon(ui, icon);
    ui.menu_button((atom, label), add);
}

/// 菜单分组：组与组之间画分割线。空组（条件都不满足）不画，
/// 所以不会出现开头、结尾或连着两条的分割线。
#[derive(Default)]
struct MenuGroups {
    started: bool,
    pending: bool,
}

impl MenuGroups {
    /// 开始新的一组。
    fn group(&mut self) {
        if self.started {
            self.pending = true;
        }
    }

    /// 即将画一项：需要的话返回 true 表示先画分割线。
    fn before_item(&mut self) -> bool {
        let sep = self.pending;
        self.pending = false;
        self.started = true;
        sep
    }

    /// 手动画的项（如子菜单）之前调用。
    fn flush(&mut self, ui: &mut Ui) {
        if self.before_item() {
            ui.separator();
        }
    }

    fn item(&mut self, ui: &mut Ui, icon: Icon, label: &str) -> bool {
        self.flush(ui);
        menu_item(ui, icon, label)
    }
}



fn preview_body(
    app: &FolioApp,
    ui: &mut Ui,
    events: &mut Vec<Ev>,
    palette: &Palette,
    docked: bool,
) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("预览").strong());
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui
                .add(Button::new(if docked { "浮窗" } else { "侧栏" }).small())
                .on_hover_text("在浮动窗口和右侧停靠栏之间切换")
                .clicked()
            {
                events.push(Ev::TogglePreviewDock);
            }
            if ui.add(Button::new("关闭").small()).clicked() {
                events.push(Ev::ClosePreview);
            }
        });
    });
    // 按短语分行，避免窄侧栏把「和 PDF」从中间截断。
    ui.label(
        RichText::new("空格开关；Esc 关闭。")
            .small()
            .color(palette.dim),
    );
    ui.label(
        RichText::new("支持文本、图片和 PDF")
            .small()
            .color(palette.dim),
    );
    ui.label(
        RichText::new("（pdftoppm / pdftotext）。")
            .small()
            .color(palette.dim),
    );
    if let Some(err) = &app.preview_error {
        ui.label(RichText::new(err).color(palette.danger));
    }
    if let Some(note) = &app.preview_note {
        ui.label(RichText::new(note).color(palette.dim));
    }
    if let Some(bytes) = &app.preview_image {
        match crate::preview::decode_color_image(bytes) {
            Ok(color) => {
                let max_w = ui.available_width().max(80.0);
                let max_h = if docked { 420.0 } else { 280.0 };
                let scale = (max_w / color.width() as f32)
                    .min(max_h / color.height() as f32)
                    .min(1.0);
                let size = Vec2::new(
                    color.width() as f32 * scale,
                    color.height() as f32 * scale,
                );
                let tex = ui.ctx().load_texture(
                    "folio-preview",
                    color,
                    texture_options(app.prefs.pixelated),
                );
                ui.image((tex.id(), size));
            }
            Err(err) => {
                ui.label(RichText::new(err).color(palette.danger));
            }
        }
    }
    if let Some(text) = &app.preview_text {
        let max_h = if docked { 480.0 } else { 280.0 };
        ScrollArea::vertical().max_height(max_h).show(ui, |ui| {
            ui.label(text);
        });
    }
}

fn transfer_job_panel(app: &FolioApp, ctx: &Context, events: &mut Vec<Ev>, palette: &Palette) {
    let (done, total, current) = app.op_progress.snapshot();
    let pending = app.conflict_broker.pending();
    let title = if app.op_label.is_empty() {
        "文件操作".to_string()
    } else {
        app.op_label.clone()
    };
    // 有冲突时用 Modal 挡住下方文件列表；仅进度时仍用普通窗口。
    if pending.is_some() {
        egui::Modal::new(Id::unique("folio-transfer-conflict")).show(ctx, |ui| {
            transfer_job_body(ui, &title, true, done, total, &current, pending.as_ref(), app, events, palette);
        });
    } else {
        egui::Window::new(title.clone())
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                transfer_job_body(ui, &title, false, done, total, &current, None, app, events, palette);
            });
    }
    ctx.request_repaint();
}

fn transfer_job_body(
    ui: &mut Ui,
    title: &str,
    show_title: bool,
    done: u64,
    total: u64,
    current: &str,
    pending: Option<&crate::transfer::ConflictAsk>,
    app: &FolioApp,
    events: &mut Vec<Ev>,
    palette: &Palette,
) {
    ui.set_min_width(360.0);
    if show_title {
        ui.label(RichText::new(title).strong());
    }
    if total > 0 {
        let frac = (done as f32 / total as f32).clamp(0.0, 1.0);
        ui.add(
            egui::ProgressBar::new(frac)
                .desired_width(320.0)
                .text(format!("{done} / {total}")),
        );
    } else {
        ui.spinner();
    }
    if !current.is_empty() {
        ui.label(RichText::new(format!("当前：{current}")).color(palette.dim));
    }
    if let Some(ask) = pending {
        ui.separator();
        ui.label(
            RichText::new("目标已存在同名项")
                .strong()
                .color(palette.danger),
        );
        ui.label(format!("源：{}", ask.src.display()));
        ui.label(format!("目标：{}", ask.dest.display()));
        let mut apply_all = app.conflict_apply_all;
        if ui.checkbox(&mut apply_all, "以后都这样").changed() {
            events.push(Ev::SetConflictApplyAll(apply_all));
        }
        ui.horizontal(|ui| {
            if ui.button("跳过").clicked() {
                events.push(Ev::ConflictReply {
                    choice: crate::transfer::ConflictChoice::Skip,
                    apply_all,
                });
            }
            if ui.button("改名").clicked() {
                events.push(Ev::ConflictReply {
                    choice: crate::transfer::ConflictChoice::Rename,
                    apply_all,
                });
            }
            if ui
                .button(RichText::new("覆盖").color(palette.danger))
                .clicked()
            {
                events.push(Ev::ConflictReply {
                    choice: crate::transfer::ConflictChoice::Overwrite,
                    apply_all,
                });
            }
        });
    }
    ui.separator();
    if ui.button("取消操作").clicked() {
        events.push(Ev::CancelOp);
    }
}


/// 搜索窗口：在某一栏的当前目录里按名字找，结果用列表显示
/// （名称、修改时间、类型、大小、文件位置），可以排序、打开和定位。
fn search_window(app: &FolioApp, ctx: &Context, events: &mut Vec<Ev>, palette: &Palette) {
    let palette = *palette;
    let metrics = app.metrics();
    let hits = app.search_hits.clone();
    let error = app.search_error.clone();
    let mut query = app.search_query.clone();
    let mut submitted = false;
    let side = if app.search_pane == 0 { "左栏" } else { "右栏" };
    egui::Window::new("搜索")
        .collapsible(false)
        .resizable(true)
        .default_width(860.0)
        .min_width(520.0)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .show(ctx, |ui| {
            // 搜索范围：打开搜索时那一栏的当前目录。
            ui.horizontal(|ui| {
                ui.label(RichText::new("搜索范围").color(palette.dim));
                let root = app.search_root.display().to_string();
                let room = (ui.available_width() - 70.0).max(80.0);
                let shown = fit_text(ui, &root, &egui::TextStyle::Body.resolve(ui.style()), room, true);
                ui.label(RichText::new(shown).color(palette.text)).on_hover_text(&root);
                ui.label(RichText::new(format!("（{side}）")).color(palette.dim));
            });
            ui.horizontal(|ui| {
                let button_w = 64.0;
                let output = TextEdit::singleline(&mut query)
                    .id_salt("folio-search")
                    .hint_text("名字的一部分，或 *.pdf 这样的通配符")
                    .desired_width((ui.available_width() - button_w - 12.0).max(120.0))
                    .show(ui);
                if app.search_focus {
                    output.response.request_focus();
                }
                let enter = ui.input(|input| input.key_pressed(Key::Enter));
                let enter_here = enter && (output.response.has_focus() || output.response.lost_focus());
                if app.search_running {
                    if ui.add(Button::new("停止").min_size(Vec2::new(button_w, 0.0))).clicked() {
                        events.push(Ev::StopSearch);
                    }
                } else if ui.add(Button::new("搜索").min_size(Vec2::new(button_w, 0.0))).clicked() {
                    submitted = true;
                }
                if enter_here {
                    // 输入框里回车：词改了就重新搜；没改而且已经有结果，就打开选中的那条。
                    let unchanged = query.trim() == app.search_query.trim();
                    if unchanged && !app.search_running && !hits.is_empty() {
                        if let Some(path) = app
                            .search_selected
                            .clone()
                            .or_else(|| hits.first().map(|hit| hit.path.clone()))
                        {
                            events.push(Ev::OpenSearchHit(path));
                        }
                    } else {
                        submitted = true;
                    }
                }
            });
            ui.label(
                RichText::new(if cfg!(windows) {
                    "在搜索范围及其子目录里按名字查找，不分大小写。* 和 ? 是通配符，不进入隐藏目录和符号链接。"
                } else {
                    "在搜索范围及其子目录里按名字查找，大小写敏感。* 和 ? 是通配符，不进入隐藏目录和符号链接。"
                })
                .small()
                .color(palette.dim),
            );
            // 按颜色标签查找（原先在空白处右键菜单里）。
            ui.horizontal(|ui| {
                ui.label(RichText::new("按颜色标签找：").color(palette.dim));
                for color in crate::tags::COLORS {
                    if ui
                        .add(Button::new(RichText::new(format!("● {color}")).color(tag_chip(color))).small())
                        .clicked()
                    {
                        events.push(Ev::ShowTagged(color.to_string()));
                    }
                }
            });
            if let Some(err) = &error {
                ui.label(RichText::new(err).color(palette.danger));
            }
            ui.horizontal(|ui| {
                if app.search_running {
                    ui.spinner();
                    ui.label(format!("正在搜索… 已找到 {} 项", hits.len()));
                } else if app.search_tagged {
                    ui.label(format!("{}：{} 项", app.search_query, hits.len()));
                } else if app.search_stopped {
                    ui.label(format!("已停止，找到 {} 项", hits.len()));
                } else if !app.search_query.trim().is_empty() && error.is_none() {
                    let more = if app.search_truncated { "（已到上限，结果可能不全）" } else { "" };
                    ui.label(format!("找到 {} 项{more}", hits.len()));
                }
            });
            search_results(app, ui, &palette, metrics, &hits, events);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("单击选中 · 双击打开文件 / 进入文件夹 · 点「位置」或行尾的 ◎ 定位到所在文件夹 · 右键有更多操作")
                        .small()
                        .color(palette.dim),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.add(Button::new("关闭")).clicked() {
                        events.push(Ev::CloseSearch);
                    }
                });
            });
        });
    if app.search_focus {
        // 焦点只在打开时抢一次，之后用户可以自己点别处。
        events.push(Ev::SearchFocusTaken);
    }
    if query != app.search_query {
        events.push(Ev::SetSearchQuery(query.clone()));
        // 边输入边搜：停顿一下再开始，旧的搜索会被取消。
        submitted = !query.trim().is_empty() || !app.search_hits.is_empty();
    }
    if submitted {
        events.push(Ev::StartSearch(query));
    }
}

/// 结果列表的列宽：名称和位置分剩下的宽度，位置窄了从开头截断。
fn search_columns(width: f32, row_h: f32) -> (f32, f32, f32, f32, f32, f32) {
    let locate = row_h.max(22.0);
    let mtime = 136.0;
    let kind = 92.0;
    let size = 80.0;
    let rest = (width - locate - mtime - kind - size).max(160.0);
    let name = (rest * 0.45).max(120.0);
    let location = (rest - name).max(40.0);
    (name, mtime, kind, size, location, locate)
}

fn search_results(
    app: &FolioApp,
    ui: &mut Ui,
    palette: &Palette,
    metrics: Metrics,
    hits: &[crate::search::Hit],
    events: &mut Vec<Ev>,
) {
    use crate::search::SortCol;
    let row_h = metrics.row.max(22.0);
    let font = egui::TextStyle::Body.resolve(ui.style());
    let width = ui.available_width() - 12.0;
    let (name_w, mtime_w, kind_w, size_w, loc_w, locate_w) = search_columns(width, row_h);
    let (sort_col, sort_asc) = app.search_sort;
    // 表头：点一下按这一列排序，再点一下反过来。
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for (col, w, align) in [
            (SortCol::Name, name_w, Align::LEFT),
            (SortCol::Modified, mtime_w, Align::Center),
            (SortCol::Kind, kind_w, Align::LEFT),
            (SortCol::Size, size_w, Align::RIGHT),
            (SortCol::Location, loc_w, Align::LEFT),
        ] {
            let (rect, response) = ui.allocate_exact_size(Vec2::new(w, row_h), Sense::click());
            if response.hovered() {
                ui.painter().rect_filled(rect, CornerRadius::same(4), palette.hover);
            }
            let arrow = if sort_col == col { if sort_asc { " ↑" } else { " ↓" } } else { "" };
            let text = format!("{}{arrow}", col.label());
            let color = if sort_col == col { palette.text } else { palette.dim };
            let (pos, anchor) = match align {
                Align::RIGHT => (egui::pos2(rect.right() - 8.0, rect.center().y), egui::Align2::RIGHT_CENTER),
                Align::Center => (rect.center(), egui::Align2::CENTER_CENTER),
                _ => (egui::pos2(rect.left() + 8.0, rect.center().y), egui::Align2::LEFT_CENTER),
            };
            ui.painter().text(pos, anchor, text, font.clone(), color);
            if response.clicked() {
                events.push(Ev::SearchSort(col));
            }
            response.on_hover_text(format!("按{}排序", col.label()));
        }
        ui.allocate_exact_size(Vec2::new(locate_w, row_h), Sense::hover());
    });
    let line = ui.available_rect_before_wrap();
    ui.painter().hline(line.x_range(), line.top(), Stroke::new(1.0, palette.border));

    let list_h = (ui.available_height() - row_h - 16.0).clamp(160.0, 520.0);
    let (area, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), list_h), Sense::hover());
    let mut list = ui.new_child(egui::UiBuilder::new().max_rect(area));
    if hits.is_empty() {
        if !app.search_running && !app.search_query.trim().is_empty() && app.search_error.is_none() {
            list.label(RichText::new("没有找到匹配的文件").color(palette.dim));
        }
        return;
    }
    let selected = app.search_selected.clone();
    ScrollArea::vertical()
        .id_salt("folio-search-results")
        .auto_shrink([false, false])
        .show_rows(&mut list, row_h, hits.len(), |ui, range| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for i in range {
                let hit = &hits[i];
                let is_selected = selected.as_ref() == Some(&hit.path);
                let (rect, response) = ui.allocate_exact_size(Vec2::new(width, row_h), Sense::click());
                let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
                let fill = if is_selected {
                    Some(palette.selection)
                } else if response.hovered() {
                    Some(palette.hover)
                } else if i % 2 == 1 {
                    Some(palette.panel.gamma_multiply(0.6))
                } else {
                    None
                };
                if let Some(fill) = fill {
                    ui.painter().rect_filled(rect, CornerRadius::same(4), fill);
                }
                let text_color = if is_selected { theme::selected_text(palette) } else { palette.text };
                let dim = if is_selected { text_color } else { palette.dim };
                let mut x = rect.left();
                // 名称：图标 + 名字
                let icon_side = (row_h - 8.0).max(12.0);
                let icon_rect = Rect::from_min_size(
                    egui::pos2(x + 6.0, rect.center().y - icon_side / 2.0),
                    Vec2::splat(icon_side),
                );
                let entry = Entry {
                    name: hit.name.clone(),
                    path: hit.path.clone(),
                    is_dir: hit.is_dir,
                    is_symlink: hit.is_symlink,
                    size: hit.size,
                    size_kind: model::SizeKind::Known,
                    modified: hit.modified,
                    created: None,
                    accessed: None,
                    mode: None,
                    uid: None,
                    items: None,
                };
                paint_file_icon(ui.painter(), icon_rect, &entry, palette);
                let name_left = icon_rect.right() + 6.0;
                let name_room = (x + name_w - name_left - 6.0).max(10.0);
                let shown = fit_text(ui, &hit.name, &font, name_room, false);
                let name_color = if hit.is_dir && !is_selected { palette.accent } else { text_color };
                ui.painter().text(
                    egui::pos2(name_left, rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    shown,
                    font.clone(),
                    name_color,
                );
                x += name_w;
                // 修改时间
                let mtime = hit.modified.map(model::format_mtime).unwrap_or_else(|| "—".to_string());
                ui.painter().text(
                    egui::pos2(x + mtime_w / 2.0, rect.center().y),
                    egui::Align2::CENTER_CENTER,
                    mtime,
                    font.clone(),
                    dim,
                );
                x += mtime_w;
                // 类型
                let kind = hit.kind_text();
                let kind = fit_text(ui, &kind, &font, kind_w - 12.0, false);
                ui.painter().text(egui::pos2(x + 8.0, rect.center().y), egui::Align2::LEFT_CENTER, kind, font.clone(), dim);
                x += kind_w;
                // 大小
                let size = hit.size_text();
                ui.painter().text(egui::pos2(x + size_w - 8.0, rect.center().y), egui::Align2::RIGHT_CENTER, size, font.clone(), dim);
                x += size_w;
                // 文件位置：点它可以定位
                let loc_rect = Rect::from_min_size(egui::pos2(x, rect.top()), Vec2::new(loc_w, row_h));
                let location = hit.location();
                let loc_shown = fit_text(ui, &location, &font, loc_w - 12.0, true);
                let loc_response = ui.interact(loc_rect, response.id.with("loc"), Sense::click());
                let loc_color = if loc_response.hovered() { palette.accent } else { dim };
                ui.painter().text(egui::pos2(x + 8.0, rect.center().y), egui::Align2::LEFT_CENTER, &loc_shown, font.clone(), loc_color);
                if loc_response.hovered() {
                    let galley_w = ui.painter().layout_no_wrap(loc_shown.clone(), font.clone(), loc_color).size().x;
                    let y = rect.center().y + font.size * 0.55;
                    ui.painter().hline(x + 8.0..=x + 8.0 + galley_w, y, Stroke::new(1.0, palette.accent));
                }
                loc_response.clone().on_hover_text(format!("{location}\n点击定位到这里"));
                if loc_response.clicked() {
                    events.push(Ev::LocateSearchHit(hit.path.clone()));
                }
                x += loc_w;
                // 行尾的定位按钮
                let btn = Rect::from_center_size(egui::pos2(x + locate_w / 2.0, rect.center().y), Vec2::splat(row_h - 4.0));
                let btn_response = ui.interact(btn, response.id.with("locate"), Sense::click());
                if btn_response.hovered() {
                    ui.painter().rect_filled(btn, CornerRadius::same(5), palette.hover);
                }
                let c = btn.center();
                let r = (row_h - 4.0) * 0.26;
                let stroke = Stroke::new(1.4, if btn_response.hovered() { palette.text } else { palette.dim });
                ui.painter().circle_stroke(c, r, stroke);
                ui.painter().circle_filled(c, r * 0.35, stroke.color);
                for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                    ui.painter().line_segment(
                        [egui::pos2(c.x + dx * r * 0.7, c.y + dy * r * 0.7), egui::pos2(c.x + dx * r * 1.6, c.y + dy * r * 1.6)],
                        stroke,
                    );
                }
                btn_response.clone().on_hover_text("定位：跳到它所在的文件夹并选中它");
                if btn_response.clicked() {
                    events.push(Ev::LocateSearchHit(hit.path.clone()));
                }

                if response.clicked() && !loc_response.clicked() && !btn_response.clicked() {
                    events.push(Ev::SearchSelect(hit.path.clone()));
                }
                if response.double_clicked() && !loc_response.double_clicked() && !btn_response.clicked() {
                    events.push(Ev::OpenSearchHit(hit.path.clone()));
                }
                response.context_menu(|ui| {
                    events.push(Ev::SearchSelect(hit.path.clone()));
                    if menu_item(ui, Icon::Open, if hit.is_dir { "进入文件夹" } else { "打开" }) {
                        events.push(Ev::OpenSearchHit(hit.path.clone()));
                    }
                    if menu_item(ui, Icon::Folder, "定位所在位置") {
                        events.push(Ev::LocateSearchHit(hit.path.clone()));
                    }
                    ui.separator();
                    if menu_item(ui, Icon::Copy, "复制完整路径") {
                        ui.ctx().copy_text(hit.path.display().to_string());
                    }
                });
            }
        });
}

fn overlays(app: &FolioApp, ctx: &Context, events: &mut Vec<Ev>) {
    let palette = app.palette();
    if app.busy {
        transfer_job_panel(app, ctx, events, &palette);
    }
    if app.show_settings {
        let mut open = true;
        prefs_ui::settings_window(app, ctx, &mut open, events);
        if !open {
            events.push(Ev::Settings(crate::settings::Gesture::Close));
        }
    }
    if app.show_search {
        search_window(app, ctx, events, &palette);
    }
    if app.show_notices {
        let mut open = true;
        egui::Window::new("最近的消息")
            .open(&mut open)
            .collapsible(false)
            .default_width(520.0)
            .anchor(egui::Align2::RIGHT_BOTTOM, Vec2::new(-12.0, -40.0))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("共 {} 条，只留最近 100 条，不写入磁盘", app.notices.len())).small().color(palette.dim));
                    if ui.add(Button::new("清空").small()).clicked() {
                        events.push(Ev::ClearNotices);
                    }
                });
                ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                    if app.notices.len() == 0 {
                        ui.label(RichText::new("还没有消息").color(palette.dim));
                    }
                    for notice in app.notices.newest_first() {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(&notice.time).small().monospace().color(palette.dim));
                            let color = if notice.error { palette.danger } else { palette.text };
                            ui.label(RichText::new(&notice.text).color(color));
                            if notice.repeat > 1 {
                                ui.label(RichText::new(format!("×{}", notice.repeat)).small().color(palette.dim));
                            }
                        });
                    }
                });
            });
        if !open {
            events.push(Ev::ToggleNotices);
        }
    }
    if app.show_network {
        let mut open = true;
        egui::Window::new("网络共享")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_min_width(460.0);
                ui.label(
                    RichText::new("通过 mDNS 和扫描本机子网（SMB/SFTP/NFS/AFP 端口）发现。Folio 不自己连接这些协议，只复制地址或交给系统打开。")
                        .small()
                        .color(palette.dim),
                );
                ui.horizontal(|ui| {
                    if app.net_running {
                        ui.spinner();
                        ui.label("正在查找（mDNS + 子网扫描）…");
                        if ui.add(Button::new("取消")).clicked() {
                            events.push(Ev::CancelNetwork);
                        }
                    } else if ui.add(Button::new("重新查找")).clicked() {
                        events.push(Ev::ScanNetwork);
                    }
                });
                if let Some(err) = &app.net_error {
                    ui.label(RichText::new(err).color(palette.danger));
                }
                if let Some(note) = &app.net_note {
                    ui.label(RichText::new(note).small().color(palette.dim));
                }
                ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                    for service in &app.net_found {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(service.kind).strong());
                            ui.label(&service.name)
                                .on_hover_text(format!("{} · {}", service.host, service.address));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui.add(Button::new("用系统打开").small()).clicked() {
                                    events.push(Ev::OpenUri(service.uri.clone()));
                                }
                                if ui.add(Button::new("复制地址").small()).on_hover_text(&service.uri).clicked() {
                                    ui.ctx().copy_text(service.uri.clone());
                                }
                            });
                        });
                    }
                });
            });
        if !open {
            events.push(Ev::CloseNetwork);
        }
    }
    if app.show_custom_view {
        let views = app.custom_views.clone();
        let mut name = app.custom_name.clone();
        let mut columns = app.custom_columns.clone();
        egui::Window::new("自定义视图")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_min_width(420.0);
                ui.label("列用逗号分开，可用：名称、大小、修改时间、类型、创建时间、访问时间、权限、所有者、文件数、所在位置。名称必须留下。保存后就用这个视图，设置里的「列表字段」和表头右键改的也是它。");
                ui.label("名字");
                let _ = TextEdit::singleline(&mut name)
                    .id_salt("folio-view-name")
                    .desired_width(ui.available_width())
                    .show(ui);
                ui.label("列");
                let _ = TextEdit::singleline(&mut columns)
                    .id_salt("folio-view-cols")
                    .desired_width(ui.available_width())
                    .show(ui);
                ui.horizontal(|ui| {
                    if ui.add(Button::new("保存并使用")).clicked() {
                        events.push(Ev::SaveCustomView);
                    }
                    if ui.add(Button::new("恢复内置")).clicked() {
                        events.push(Ev::ClearCustomView);
                    }
                    if ui.add(Button::new("关闭")).clicked() {
                        events.push(Ev::CloseCustomView);
                    }
                });
                for view in &views {
                    if ui.add(Button::new(&view.name).frame(false)).clicked() {
                        events.push(Ev::UseCustomView(view.name.clone()));
                    }
                }
            });
        if name != app.custom_name {
            events.push(Ev::SetCustomName(name));
        }
        if columns != app.custom_columns {
            events.push(Ev::SetCustomColumns(columns));
        }
    }
    if app.show_convert {
        let mut tool = app.image_tool.clone();
        let mut name = app.convert_name.clone();
        egui::Window::new("转换图片")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_min_width(420.0);
                ui.label("填写转换程序。参数依次是源文件和目标文件。目标已存在时不会覆盖。没有这个程序就报错。");
                ui.label("程序");
                let _ = TextEdit::singleline(&mut tool)
                    .id_salt("folio-image-tool")
                    .desired_width(ui.available_width())
                    .show(ui);
                ui.label("新文件名");
                let _ = TextEdit::singleline(&mut name)
                    .id_salt("folio-image-name")
                    .desired_width(ui.available_width())
                    .show(ui);
                ui.horizontal(|ui| {
                    if ui.add(Button::new("转换")).clicked() {
                        events.push(Ev::RunConvert);
                    }
                    if ui.add(Button::new("关闭")).clicked() {
                        events.push(Ev::CloseConvert);
                    }
                });
            });
        if tool != app.image_tool {
            events.push(Ev::SetImageTool(tool));
        }
        if name != app.convert_name {
            events.push(Ev::SetConvertName(name));
        }
    }
    if app.show_open_with {
        let mime = app.open_with_mime.clone();
        let path_label = app
            .open_with_path
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        let apps = app.open_with_apps.clone();
        egui::Window::new("用其他应用打开")
            .collapsible(false)
            .resizable(true)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_min_width(420.0);
                ui.set_max_height(420.0);
                ui.label(path_label);
                ui.label(format!("类型：{mime}"));
                ui.separator();
                egui::ScrollArea::vertical().show(ui, |ui| {
                    if apps.is_empty() {
                        ui.label("没有找到声明支持该类型的应用。仍可用系统默认打开。");
                    }
                    for app_entry in &apps {
                        if ui
                            .add(Button::new(&app_entry.name).min_size(Vec2::new(ui.available_width(), 28.0)))
                            .clicked()
                        {
                            events.push(Ev::LaunchOpenWith(app_entry.id.clone()));
                        }
                    }
                });
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.add(Button::new("系统默认")).clicked() {
                        events.push(Ev::LaunchOpenWithDefault);
                    }
                    if ui.add(Button::new("关闭")).clicked() {
                        events.push(Ev::CloseOpenWith);
                    }
                });
            });
    }
    if app.show_workspace {
        let names = app.workspace_names.clone();
        let mut name = app.workspace_name.clone();
        let folder = crate::workspace::user_dir();
        egui::Window::new("工作区")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_min_width(380.0);
                ui.label(format!("保存在 {}", folder.display()));
                ui.label("保存左右栏的路径和收藏。打开时按路径合并收藏。");
                let _ = TextEdit::singleline(&mut name)
                    .id_salt("folio-workspace")
                    .desired_width(ui.available_width())
                    .show(ui);
                ui.horizontal(|ui| {
                    if ui.add(Button::new("保存")).clicked() {
                        events.push(Ev::SaveWorkspace);
                    }
                    if ui.add(Button::new("新窗口")).clicked() {
                        events.push(Ev::NewWindow);
                    }
                    if ui.add(Button::new("关闭")).clicked() {
                        events.push(Ev::CloseWorkspace);
                    }
                });
                for saved in &names {
                    if ui.add(Button::new(saved).frame(false)).clicked() {
                        events.push(Ev::LoadWorkspace(saved.clone()));
                    }
                }
            });
        if name != app.workspace_name {
            events.push(Ev::SetWorkspaceName(name));
        }
    }
    if app.show_storage {
        let mut phone = app.phone_path.clone();
        let mut cloud = app.cloud_path.clone();
        egui::Window::new("手机和云存储")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_min_width(420.0);
                ui.label("只有已经挂载成目录的路径才能打开。没挂载时会说明不可用，不会假装能浏览。");
                ui.label("手机");
                let _ = TextEdit::singleline(&mut phone)
                    .id_salt("folio-phone")
                    .desired_width(ui.available_width())
                    .show(ui);
                ui.label("云存储");
                let _ = TextEdit::singleline(&mut cloud)
                    .id_salt("folio-cloud")
                    .desired_width(ui.available_width())
                    .show(ui);
                ui.horizontal(|ui| {
                    if ui.add(Button::new("打开手机")).clicked() {
                        events.push(Ev::OpenPhone);
                    }
                    if ui.add(Button::new("打开云存储")).clicked() {
                        events.push(Ev::OpenCloud);
                    }
                    if ui.add(Button::new("关闭")).clicked() {
                        events.push(Ev::CloseStorage);
                    }
                });
            });
        if phone != app.phone_path {
            events.push(Ev::SetPhonePath(phone));
        }
        if cloud != app.cloud_path {
            events.push(Ev::SetCloudPath(cloud));
        }
    }
    if app.show_download {
        let mut url = app.download_url.clone();
        let mut command = app.download_command.clone();
        egui::Window::new("下载视频")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_min_width(420.0);
                ui.label("只运行你填的外部命令，参数是链接和当前目录。没有这个命令时不会假装下载成功。");
                ui.label("命令");
                let _ = TextEdit::singleline(&mut command)
                    .id_salt("folio-dl-cmd")
                    .desired_width(ui.available_width())
                    .show(ui);
                ui.label("链接");
                let _ = TextEdit::singleline(&mut url)
                    .id_salt("folio-dl-url")
                    .desired_width(ui.available_width())
                    .show(ui);
                ui.horizontal(|ui| {
                    if ui.add(Button::new("下载")).clicked() {
                        events.push(Ev::StartDownload);
                    }
                    if ui.add(Button::new("关闭")).clicked() {
                        events.push(Ev::CloseDownload);
                    }
                });
            });
        if command != app.download_command {
            events.push(Ev::SetDownloadCommand(command));
        }
        if url != app.download_url {
            events.push(Ev::SetDownloadUrl(url));
        }
    }
    if app.show_script {
        let mut program = app.script_program.clone();
        egui::Window::new("运行脚本")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_min_width(420.0);
                ui.label("填写可执行文件的路径。选中的文件会作为独立参数传进去，不会拼成一条 shell 命令。");
                let _ = TextEdit::singleline(&mut program)
                    .id_salt("folio-script")
                    .desired_width(ui.available_width())
                    .show(ui);
                ui.horizontal(|ui| {
                    if ui.add(Button::new("运行")).clicked() {
                        events.push(Ev::RunScript);
                    }
                    if ui.add(Button::new("关闭")).clicked() {
                        events.push(Ev::CloseScript);
                    }
                });
            });
        if program != app.script_program {
            events.push(Ev::SetScriptProgram(program));
        }
    }
    if app.show_archive {
        let listing = app.archive_listing.clone();
        egui::Window::new("压缩包")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_min_width(360.0);
                ui.label("这里只列出名字，不会进入压缩包，也不会把当前目录换成它。");
                if let Some(listing) = &listing {
                    if listing.truncated {
                        ui.label(format!("只显示前 {} 项", listing.names.len()));
                    }
                    ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
                        for name in &listing.names {
                            ui.label(name);
                        }
                    });
                }
                if ui.add(Button::new("关闭")).clicked() {
                    events.push(Ev::CloseArchive);
                }
            });
    }
    if app.show_templates {
        let files = app.template_files.clone();
        let folder = crate::templates::user_dir();
        egui::Window::new("从模板新建")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_min_width(380.0);
                ui.label(format!("模板目录：{}", folder.display()));
                ui.label("已有同名文件时不会覆盖。");
                if files.is_empty() {
                    ui.label("这个目录里还没有模板文件。");
                }
                for path in &files {
                    let label = path
                        .file_name()
                        .map(|name| name.to_string_lossy().into_owned())
                        .unwrap_or_else(|| path.display().to_string());
                    if ui.add(Button::new(label).frame(false)).clicked() {
                        events.push(Ev::NewFromTemplate(path.clone()));
                    }
                }
                if ui.add(Button::new("关闭")).clicked() {
                    events.push(Ev::CloseTemplates);
                }
            });
    }
    if app.show_batch {
        let pairs = app.batch_pairs.clone();
        let error = app.batch_error.clone();
        let mut rule = app.batch_rule.clone();
        egui::Window::new("批量改名")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_min_width(420.0);
                ui.label("规则写成 查找=替换。* 和 ? 匹配整个文件名，$n 是序号。下面先给出旧名和新名，点「应用」才写磁盘。有冲突的那一项不会覆盖。");
                let output = TextEdit::singleline(&mut rule)
                    .id_salt("folio-batch")
                    .desired_width(ui.available_width())
                    .show(ui);
                let _ = output;
                if let Some(err) = &error {
                    ui.label(RichText::new(err).color(palette.danger));
                }
                ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                    for pair in &pairs {
                        let line = format!("{}  →  {}", pair.old_name, pair.new_name);
                        ui.label(line);
                        if let Some(conflict) = &pair.conflict {
                            ui.label(RichText::new(conflict).color(palette.danger));
                        }
                    }
                });
                ui.horizontal(|ui| {
                    if ui.add(Button::new("应用")).clicked() {
                        events.push(Ev::ApplyBatch);
                    }
                    if ui.add(Button::new("关闭")).clicked() {
                        events.push(Ev::CloseBatch);
                    }
                });
            });
        if rule != app.batch_rule {
            events.push(Ev::SetBatchRule(rule));
        }
    }
    if app.show_preview && !app.preview_docked {
        egui::Window::new("预览")
            .collapsible(false)
            .resizable(true)
            .anchor(egui::Align2::RIGHT_TOP, Vec2::new(-12.0, 48.0))
            .show(ctx, |ui| {
                ui.set_min_width(320.0);
                preview_body(app, ui, events, &palette, false);
            });
    }
    if app.show_help {
        egui::Window::new("快捷键")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_min_width(420.0);
                ui.label(format!(
                    "Folio {}。双栏文件管理器，操作习惯靠近 OneCommander，但与它没有从属关系。",
                    crate::version::full()
                ));
                ui.label(RichText::new("路径栏的「分栏」在标准列表和 Miller 列之间切换。").color(palette.dim));
                ui.add_space(6.0);
                for (keys, action) in HELP {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(*keys).color(palette.accent).monospace());
                        ui.label(*action);
                    });
                }
                ui.add_space(8.0);
                ui.label(RichText::new("拖到另一栏或收藏上会移动；按住 Ctrl 再拖是复制。").color(palette.dim));
                if ui.add(Button::new("关闭")).clicked() {
                    events.push(Ev::CloseHelp);
                }
            });
    }

    if let Some(paths) = &app.confirm {
        let names: Vec<String> = paths
            .iter()
            .take(6)
            .map(|path| {
                path.file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_else(|| path.display().to_string())
            })
            .collect();
        let extra = paths.len().saturating_sub(names.len());
        let count = paths.len();
        egui::Window::new("永久删除")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.label(format!("永久删除这 {count} 项？不能从回收站恢复。"));
                for name in &names {
                    ui.label(RichText::new(name).color(palette.danger));
                }
                if extra > 0 {
                    ui.label(format!("以及其他 {extra} 项"));
                }
                ui.horizontal(|ui| {
                    if ui.add(Button::new("永久删除")).clicked() {
                        events.push(Ev::DoDelete);
                    }
                    if ui.add(Button::new("取消")).clicked() {
                        events.push(Ev::CancelDelete);
                    }
                });
            });
    }

    if let Some(details) = &app.details {
        let tag = crate::tags::color_of(&app.tags, std::path::Path::new(&details.path));
        show_details(ctx, details, tag.as_deref(), events);
    }
}

fn show_details(ctx: &Context, details: &Details, tag: Option<&str>, events: &mut Vec<Ev>) {
    egui::Window::new("属性")
        .collapsible(false)
        .resizable(true)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .show(ctx, |ui| {
            ui.set_min_width(360.0);
            detail_line(ui, "名称", &details.name);
            detail_line(ui, "类型", &details.kind);
            detail_line(ui, "大小", &details.size);
            detail_line(ui, "修改时间", &details.modified);
            ui.label(RichText::new("路径").strong());
            ui.add(Label::new(&details.path).wrap());
            // 颜色标签不再放在右键菜单里，改在属性窗口里设置。
            ui.horizontal(|ui| {
                ui.label(RichText::new("颜色标签").strong());
                for color in crate::tags::COLORS {
                    let chip = tag_chip(color);
                    let on = tag == Some(*color);
                    if ui
                        .add(Button::selectable(on, RichText::new(format!("● {color}")).color(chip)))
                        .clicked()
                        && !on
                    {
                        events.push(Ev::SetTag {
                            path: std::path::PathBuf::from(&details.path),
                            color: color.to_string(),
                        });
                    }
                }
                if ui.add_enabled(tag.is_some(), Button::new("清除")).clicked() {
                    events.push(Ev::ClearTag(std::path::PathBuf::from(&details.path)));
                }
            });
            ui.horizontal(|ui| {
                if ui.add(Button::new("复制路径")).clicked() {
                    ui.ctx().copy_text(details.path.clone());
                }
                if ui.add(Button::new("关闭")).clicked() {
                    events.push(Ev::CloseDetails);
                }
            });
        });
}

fn tag_chip(color: &str) -> Color32 {
    crate::tags::rgb(color)
        .map(|(r, g, b)| Color32::from_rgb(r, g, b))
        .unwrap_or(Color32::GRAY)
}

fn detail_line(ui: &mut Ui, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).strong());
        ui.label(value);
    });
}

const HELP: &[(&str, &str)] = &[
    ("Enter", "打开文件或进入文件夹"),
    ("Ctrl+Enter", "在另一栏打开"),
    ("Ctrl+D", "制作副本"),
    ("Ctrl+Z", "撤销最近一次可撤销的改名"),
    ("F4", "在当前目录打开终端"),
    ("Backspace / Alt+↑", "上级目录；正在筛选时先删一个字"),
    ("Alt+←  Alt+→", "后退 / 前进"),
    ("鼠标第 4/5 键", "指针下那一栏后退 / 前进"),
    ("Ctrl+L", "编辑路径"),
    ("Ctrl+T  Ctrl+W", "新标签 / 关闭标签"),
    ("Ctrl+Tab", "下一个标签"),
    ("Ctrl+Shift+Tab", "上一个标签"),
    ("F6", "切换左右栏"),
    ("F2", "重命名"),
    ("F5", "刷新"),
    ("F7", "临时藏起大小和时间"),
    ("F8", "单栏 / 双栏（窗口太窄时自动只显示当前栏）"),
    ("F9", "收起 / 显示侧栏（窗口太窄时自动收起）"),
    ("Delete", "移到回收站"),
    ("Shift+Delete", "永久删除"),
    ("Ctrl+C  Ctrl+X  Ctrl+V", "复制 / 剪切 / 粘贴"),
    ("Alt+C  Alt+M", "复制或移动到另一栏"),
    ("Ctrl+Shift+N", "新建文件夹"),
    ("Ctrl+Alt+N", "新建文件"),
    ("Ctrl+H", "显示或隐藏点文件"),
    ("Ctrl+A", "全选"),
    ("Ctrl+Shift+A", "反选可见项"),
    ("Ctrl+Shift+Enter", "在另一侧新建标签页打开"),
    ("Ctrl+↑  Ctrl+↓", "只移动焦点，不改选择"),
    ("Ctrl+Space", "选上或取消焦点那一项"),
    ("Ctrl+Shift+C", "复制路径"),
    ("Ctrl+I", "属性"),
    ("直接打字", "筛选当前文件夹。一个字符匹配开头"),
    ("Space", "打开或关闭预览"),
    ("Esc", "清除筛选；没有筛选时取消选择"),
    ("F1", "打开或关闭这个列表"),
];

/// 重命名框第一次出现：拿焦点，并选中主名（或把光标放到先前已收进来的字后面）。
fn begin_rename_focus(
    ctx: &egui::Context,
    id: egui::Id,
    select: Option<(usize, usize)>,
    cursor: Option<usize>,
) {
    use egui::text::{CCursor, CCursorRange};
    ctx.memory_mut(|memory| memory.request_focus(id));
    let range = match (select, cursor) {
        (Some((start, end)), _) => Some(CCursorRange::two(CCursor::new(start), CCursor::new(end))),
        (None, Some(at)) => Some(CCursorRange::one(CCursor::new(at))),
        (None, None) => None,
    };
    if let Some(range) = range {
        let mut edit_state = TextEdit::load_state(ctx, id).unwrap_or_default();
        edit_state.cursor.set_char_range(Some(range));
        TextEdit::store_state(ctx, id, edit_state);
    }
}

#[cfg(test)]
mod tests {
    use super::MenuGroups;
    use eframe::egui;

    /// 用 egui 自己的输入事件模拟一次左键单击（不是桌面自动化），返回这帧产生的事件。
    fn click_crumb_bar(pane_w: f32, path: &str, click_x_from_right: f32, double: bool) -> Vec<String> {
        use egui::{Event, PointerButton, Pos2, RawInput, Rect, Vec2};
        let ctx = egui::Context::default();
        let palette = crate::theme::PALETTES[0];
        let crumbs = crate::model::crumbs(std::path::Path::new(path), None);
        let mut out: Vec<String> = Vec::new();
        let mut field_right = 0.0;
        let frame = |events: Vec<Event>, out: &mut Vec<String>, field_right: &mut f32| {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(pane_w, 120.0))),
                events,
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                ui.horizontal(|ui| {
                    // 和地址栏一样：先是前进后退，再是右到左的工具按钮，最后是面包屑框。
                    ui.spacing_mut().item_spacing.x = 2.0;
                    for _ in 0..3 {
                        let _ = super::icon_button(ui, &palette, crate::icons::Icon::Back, "", false);
                    }
                    ui.add_space(4.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        for _ in 0..5 {
                            let _ = super::icon_button(ui, &palette, crate::icons::Icon::Star, "", false);
                        }
                        ui.add_space(4.0);
                        *field_right = ui.available_rect_before_wrap().right();
                        let mut evs = Vec::new();
                        super::crumb_field(ui, &palette, 0, &crumbs, false, &mut evs);
                        for ev in evs {
                            out.push(match ev {
                                super::Ev::BeginPathEdit(_) => "edit".into(),
                                super::Ev::Go { path, .. } => format!("go {}", path.display()),
                                _ => "other".into(),
                            });
                        }
                    });
                });
            });
            output.textures_delta.clear();
        };
        frame(vec![], &mut out, &mut field_right);
        frame(vec![], &mut out, &mut field_right);
        let pos = Pos2::new(field_right - click_x_from_right, 14.0);
        let press = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        let clicks = if double { 2 } else { 1 };
        frame(vec![Event::PointerMoved(pos)], &mut out, &mut field_right);
        for _ in 0..clicks {
            frame(vec![press(true)], &mut out, &mut field_right);
            frame(vec![press(false)], &mut out, &mut field_right);
        }
        out
    }

    /// 用 egui 输入事件在表头上点、拖、右键，返回每帧的「点中的列」和产生的事件，以及弹出菜单是否开着。
    struct HeaderSim {
        ctx: egui::Context,
        cols: Vec<(crate::columns::Field, f32)>,
        fields: Vec<crate::columns::Field>,
        row_w: f32,
        ui_w: f32,
    }

    impl HeaderSim {
        fn new(row_w: f32, ui_w: f32) -> Self {
            use crate::columns::Field;
            let fields = vec![Field::Name, Field::Size, Field::Modified, Field::Kind];
            let cols = vec![(Field::Size, 100.0), (Field::Modified, 120.0), (Field::Kind, 80.0)];
            HeaderSim { ctx: egui::Context::default(), cols, fields, row_w, ui_w }
        }

        fn frame(&self, events: Vec<egui::Event>) -> (Option<crate::columns::Field>, Vec<super::Ev>) {
            use egui::{Pos2, RawInput, Rect, Vec2};
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(self.ui_w, 300.0))),
                events,
                ..Default::default()
            };
            let palette = crate::theme::PALETTES[0];
            let metrics = crate::theme::metrics(14, "标准");
            let mut clicked = None;
            let mut evs = Vec::new();
            let mut output = self.ctx.run_ui(input, |ui| {
                clicked = super::header_row(
                    ui,
                    &palette,
                    metrics,
                    self.row_w,
                    &self.cols,
                    &self.fields,
                    crate::columns::Field::Name,
                    true,
                    &mut evs,
                );
            });
            output.textures_delta.clear();
            (clicked, evs)
        }

        fn button(&self, pos: egui::Pos2, button: egui::PointerButton, pressed: bool) -> egui::Event {
            egui::Event::PointerButton { pos, button, pressed, modifiers: Default::default() }
        }

        /// 在 `pos` 右键，返回之后菜单是否开着。
        fn right_click(&self, pos: egui::Pos2) -> bool {
            use egui::{Event, PointerButton};
            self.frame(vec![]);
            self.frame(vec![Event::PointerMoved(pos)]);
            self.frame(vec![self.button(pos, PointerButton::Secondary, true)]);
            self.frame(vec![self.button(pos, PointerButton::Secondary, false)]);
            self.frame(vec![]);
            egui::Popup::is_any_open(&self.ctx)
        }
    }

    #[test]
    fn header_right_click_opens_field_menu_anywhere_on_the_row() {
        use egui::Pos2;
        // 名称列、中间的列、最后一列的右端都能右键。
        for x in [20.0, 520.0, 798.0] {
            let sim = HeaderSim::new(800.0, 800.0);
            assert!(sim.right_click(Pos2::new(x, 8.0)), "x={x}");
        }
        // 列没占满整行时，最后一列右边的空白也能右键。
        let sim = HeaderSim::new(600.0, 800.0);
        assert!(sim.right_click(Pos2::new(760.0, 8.0)));
    }

    #[test]
    fn header_click_sorts_and_drag_reorders() {
        use crate::columns::Field;
        use egui::{Event, PointerButton, Pos2};
        // 名称 500，大小 500..600，修改时间 600..720，类型 720..800。
        let sim = HeaderSim::new(800.0, 800.0);
        sim.frame(vec![]);
        let at = Pos2::new(550.0, 8.0);
        sim.frame(vec![Event::PointerMoved(at)]);
        sim.frame(vec![sim.button(at, PointerButton::Primary, true)]);
        let (clicked, evs) = sim.frame(vec![sim.button(at, PointerButton::Primary, false)]);
        assert_eq!(clicked, Some(Field::Size));
        assert!(evs.is_empty());

        // 把「大小」拖到最右边：点击不触发排序，松开时发出新的字段顺序。
        let sim = HeaderSim::new(800.0, 800.0);
        sim.frame(vec![]);
        sim.frame(vec![Event::PointerMoved(at)]);
        sim.frame(vec![sim.button(at, PointerButton::Primary, true)]);
        let mut sorted = None;
        for x in [570.0, 620.0, 700.0, 780.0, 795.0] {
            let (clicked, _) = sim.frame(vec![Event::PointerMoved(Pos2::new(x, 8.0))]);
            sorted = sorted.or(clicked);
        }
        let end = Pos2::new(795.0, 8.0);
        let (clicked, evs) = sim.frame(vec![sim.button(end, PointerButton::Primary, false)]);
        assert_eq!(sorted.or(clicked), None, "拖动不算点击排序");
        let moved = evs.iter().find_map(|ev| match ev {
            super::Ev::SetFields(next) => Some(next.clone()),
            _ => None,
        });
        assert_eq!(moved, Some(vec![Field::Name, Field::Modified, Field::Kind, Field::Size]));
    }

    #[test]
    fn clicking_blank_end_of_narrow_crumb_bar_enters_edit() {
        let got = click_crumb_bar(380.0, "/tmp/folio-demo/target", 12.0, false);
        assert!(got.iter().any(|e| e == "edit"), "{got:?}");
    }

    #[test]
    fn clicking_blank_end_of_crowded_crumb_bar_enters_edit() {
        // 很深的路径会折叠，右端仍要留出能点的空白。
        let got = click_crumb_bar(
            380.0,
            "/tmp/folio-demo/target/release/build/some-very-long-directory-name/out/deeper",
            8.0,
            false,
        );
        assert!(got.iter().any(|e| e == "edit"), "{got:?}");
    }

    #[test]
    fn dropdown_marks_the_child_on_the_current_path() {
        let crumbs = crate::model::crumbs(std::path::Path::new("/tmp/folio-demo/target/"), None);
        // 「tmp」后面的 › 列里应能看到 folio-demo。
        let workspace = crumbs.iter().position(|c| c.label == "tmp").unwrap();
        let next = crumbs.get(workspace + 1);
        assert!(super::child_on_path(next, std::path::Path::new("/tmp/folio-demo")));
        assert!(!super::child_on_path(next, std::path::Path::new("/tmp/folio-other")));
        // 最后一层后面的 › 没有「下一层」，谁都不加粗。
        assert!(!super::child_on_path(crumbs.get(crumbs.len()), std::path::Path::new("/x")));
    }

    #[test]
    fn double_click_on_crumb_bar_enters_edit() {
        let got = click_crumb_bar(380.0, "/tmp/folio-demo/target", 10.0, true);
        assert!(got.iter().any(|e| e == "edit"), "{got:?}");
    }

    /// 按顺序模拟：Some(true) = 画一项，Some(false) = 条件不满足的项，None = 开新组。
    /// 返回画出来的序列，"|" 表示分割线。
    fn layout(steps: &[Option<bool>]) -> String {
        let mut g = MenuGroups::default();
        let mut out = String::new();
        for step in steps {
            match step {
                None => g.group(),
                Some(true) => {
                    if g.before_item() {
                        out.push('|');
                    }
                    out.push('x');
                }
                Some(false) => {}
            }
        }
        out
    }

    #[test]
    fn separators_only_between_non_empty_groups() {
        let (x, skip, grp) = (Some(true), Some(false), None);
        assert_eq!(layout(&[x, x, grp, x, grp, x]), "xx|x|x");
        // 空组不产生分割线，也不会连续两条。
        assert_eq!(layout(&[x, grp, skip, skip, grp, x]), "x|x");
        // 开头的空组、结尾的空组都不画线。
        assert_eq!(layout(&[grp, skip, grp, x, grp, skip]), "x");
        assert_eq!(layout(&[skip, grp, grp]), "");
    }

    /// 类型列：常见类型名按实际字宽放得下，放不下时按字宽截断并以「…」结尾。
    #[test]
    fn kind_labels_fit_the_kind_column() {
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let size = crate::theme::default_font_size() as f32;
            let font = egui::FontId::proportional(size);
            let room = crate::columns::Field::Kind.width(size, 0.0, 0.0) - 12.0;
            for label in ["DESKTOP", "TORRENT", "JSON 文件", "文件夹链接", "XLSX 文件"] {
                assert_eq!(super::fit_text(ui, label, &font, room, false), label, "{label} 被截断了");
            }
            let long = "VERYLONGEXTENSIONNAME";
            let cut = super::fit_text(ui, long, &font, room, false);
            assert!(cut.ends_with('…') && cut.len() < long.len());
            let width = ui.painter().layout_no_wrap(cut, font.clone(), egui::Color32::WHITE).size().x;
            assert!(width <= room);
            let tail = super::fit_text(ui, "/home/demo/很长很长的文件夹/子目录", &font, 60.0, true);
            assert!(tail.starts_with('…') && tail.ends_with("子目录"), "{tail}");
        });
        output.textures_delta.clear();
    }

}

/// 图片放大时平滑还是像素化（设置 › 预览）。
fn texture_options(pixelated: bool) -> egui::TextureOptions {
    if pixelated {
        egui::TextureOptions::NEAREST
    } else {
        egui::TextureOptions::LINEAR
    }
}
