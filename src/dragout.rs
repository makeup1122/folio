use std::path::PathBuf;
use std::thread;
use std::time::{Duration, Instant};

use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ClientMessageEvent, ConnectionExt, CreateWindowAux, EventMask, GrabMode,
    GrabStatus, KeyButMask, PropMode, SelectionNotifyEvent, Window, WindowClass,
};
use x11rb::protocol::Event;
use x11rb::rust_connection::RustConnection;

use crate::clipuri;

/// 系统拖放结束时的结果。`Returned` 表示指针回到 Folio 窗口，应继续内部拖放。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragEnd {
    Dropped,
    Cancelled,
    Returned,
}

/// 拖出窗口时交给 X11 的 `text/uri-list` 正文。
pub fn payload(paths: &[PathBuf]) -> String {
    clipuri::encode_uri_list(paths)
}

/// 当前指针所在顶层窗口的 XID。拖开始时记下 Folio 自己的窗口，用来判断指针是否离开。
pub fn top_level_at_pointer() -> Option<u32> {
    let (conn, screen) = connect().ok()?;
    let root = root_window(&conn, screen).ok()?;
    let ptr = conn.query_pointer(root).ok()?.reply().ok()?;
    Some(
        top_level(
            &conn,
            root,
            window_at(&conn, root, ptr.root_x, ptr.root_y).ok()?,
        )
        .ok()?,
    )
}

/// 指针是否已经离开给定的顶层窗口。
pub fn pointer_left_window(folio: u32) -> bool {
    let Ok((conn, screen)) = connect() else {
        return false;
    };
    let Ok(root) = root_window(&conn, screen) else {
        return false;
    };
    let Some(ptr) = conn.query_pointer(root).ok().and_then(|c| c.reply().ok()) else {
        return false;
    };
    match window_at(&conn, root, ptr.root_x, ptr.root_y) {
        Ok(win) => top_level(&conn, root, win).ok() != Some(folio),
        Err(_) => true,
    }
}

/// 以 XDND 把文件拖给其他 X11 程序。不抢指针（winit 在按下时已有隐式抓取，再 Grab 会失败），
/// 用 QueryPointer 轮询位置和按键，并提供 `text/uri-list`。对外一律声明复制，避免聊天窗口
/// 接收后把源文件删掉。指针回到 `folio` 且键还按着时返回 `Returned`。
pub fn drag(paths: &[PathBuf], folio: Option<u32>) -> Result<DragEnd, String> {
    if paths.is_empty() {
        return Err("没有拖出的文件".to_string());
    }
    let uris = payload(paths).into_bytes();
    let text = paths
        .iter()
        .map(|path| path.to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("\n")
        .into_bytes();
    run_xdnd(&uris, &text, folio)
}

fn run_xdnd(uris: &[u8], text: &[u8], folio: Option<u32>) -> Result<DragEnd, String> {
    let (conn, screen) = connect()?;
    let root = root_window(&conn, screen)?;
    let window = make_window(&conn, screen)?;
    let atoms = Atoms::intern(&conn)?;
    conn.change_property(
        PropMode::REPLACE,
        window,
        atoms.xdnd_type_list,
        u32::from(AtomEnum::ATOM),
        32,
        3,
        &atom_bytes(&[atoms.uri_list, atoms.utf8, atoms.text_plain]),
    )
    .map_err(xerr)?;
    conn.change_property(
        PropMode::REPLACE,
        window,
        atoms.xdnd_action_list,
        u32::from(AtomEnum::ATOM),
        32,
        1,
        &atom_bytes(&[atoms.action_copy]),
    )
    .map_err(xerr)?;
    let time = server_time(&conn, window, atoms.stamp)?;
    conn.set_selection_owner(window, atoms.xdnd_selection, time)
        .map_err(xerr)?
        .check()
        .map_err(xerr)?;
    conn.flush().map_err(xerr)?;

    let cursor = font_cursor(&conn, 52).ok(); // XC_fleur
    let grabbed = try_grab(&conn, window, cursor, time);
    let mut target: Option<Target> = None;
    let mut last_pos = (i16::MIN, i16::MIN);
    let mut outcome: Option<DragEnd> = None;

    while outcome.is_none() {
        while let Some(event) = conn.poll_for_event().map_err(xerr)? {
            if let Event::KeyPress(key) = &event {
                if is_escape(&conn, key.detail) {
                    if let Some(current) = target.take() {
                        let _ = send_client(
                            &conn,
                            current.message_window,
                            atoms.xdnd_leave,
                            [window, 0, 0, 0, 0],
                        );
                    }
                    outcome = Some(DragEnd::Cancelled);
                    break;
                }
            }
            if handle_selection(&conn, &event, &atoms, window, uris, text)? {
                continue;
            }
            if let Event::ClientMessage(msg) = &event {
                if msg.type_ == atoms.xdnd_status {
                    if let Some(current) = target.as_mut() {
                        apply_status(current, msg.data.as_data32());
                    }
                }
            }
        }
        if outcome.is_some() {
            break;
        }

        let ptr = conn
            .query_pointer(root)
            .map_err(xerr)?
            .reply()
            .map_err(xerr)?;
        let held = ptr.mask.contains(KeyButMask::BUTTON1);
        if !held {
            outcome = Some(finish_drop(
                &conn,
                &atoms,
                window,
                time,
                uris,
                text,
                target.take(),
            )?);
            break;
        }

        if let Some(folio) = folio {
            if let Ok(over) = window_at(&conn, root, ptr.root_x, ptr.root_y) {
                if top_level(&conn, root, over).ok() == Some(folio) {
                    if let Some(current) = target.take() {
                        let _ = send_client(
                            &conn,
                            current.message_window,
                            atoms.xdnd_leave,
                            [window, 0, 0, 0, 0],
                        );
                    }
                    outcome = Some(DragEnd::Returned);
                    break;
                }
            }
        }

        let pos = (ptr.root_x, ptr.root_y);
        let aware = find_aware(&conn, root, pos.0, pos.1, &atoms);
        if target.as_ref().map(|t| t.window) != aware.as_ref().map(|t| t.window) {
            if let Some(current) = target.take() {
                let _ = send_client(
                    &conn,
                    current.message_window,
                    atoms.xdnd_leave,
                    [window, 0, 0, 0, 0],
                );
            }
            if let Some(mut next) = aware {
                let version = next.version.min(5);
                let flags = version << 24;
                let _ = send_client(
                    &conn,
                    next.message_window,
                    atoms.xdnd_enter,
                    [window, flags, atoms.uri_list, atoms.utf8, atoms.text_plain],
                );
                next.version = version;
                target = Some(next);
                last_pos = (i16::MIN, i16::MIN);
            }
        }

        if let Some(current) = target.as_mut() {
            let moved = pos != last_pos;
            let in_rect = current.ignore_rect.map_or(false, |rect| {
                contains_rect(rect, pos) && !current.want_position
            });
            if moved && !in_rect {
                let packed = ((pos.0 as u32) << 16) | (pos.1 as u16 as u32);
                let _ = send_client(
                    &conn,
                    current.message_window,
                    atoms.xdnd_position,
                    [window, 0, packed, time, atoms.action_copy],
                );
                last_pos = pos;
            }
        }
        conn.flush().map_err(xerr)?;
        thread::sleep(Duration::from_millis(8));
    }

    if grabbed {
        let _ = conn.ungrab_pointer(time);
    }
    if let Some(cursor) = cursor {
        let _ = conn.free_cursor(cursor);
    }
    conn.flush().map_err(xerr)?;
    Ok(outcome.unwrap_or(DragEnd::Cancelled))
}

fn finish_drop(
    conn: &RustConnection,
    atoms: &Atoms,
    window: Window,
    time: u32,
    uris: &[u8],
    text: &[u8],
    target: Option<Target>,
) -> Result<DragEnd, String> {
    let Some(target) = target else {
        return Ok(DragEnd::Cancelled);
    };
    if !target.accepted {
        let _ = send_client(
            conn,
            target.message_window,
            atoms.xdnd_leave,
            [window, 0, 0, 0, 0],
        );
        conn.flush().map_err(xerr)?;
        return Ok(DragEnd::Cancelled);
    }
    let _ = send_client(
        conn,
        target.message_window,
        atoms.xdnd_drop,
        [window, 0, time, 0, 0],
    );
    conn.flush().map_err(xerr)?;
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(4) {
        match conn.poll_for_event().map_err(xerr)? {
            Some(event) => {
                let _ = handle_selection(conn, &event, atoms, window, uris, text)?;
                if let Event::ClientMessage(msg) = event {
                    if msg.type_ == atoms.xdnd_finished {
                        return Ok(DragEnd::Dropped);
                    }
                }
            }
            None => thread::sleep(Duration::from_millis(10)),
        }
    }
    // 有的目标不发 XdndFinished，但选择已经取走，仍算拖出成功。
    Ok(DragEnd::Dropped)
}

fn handle_selection(
    conn: &RustConnection,
    event: &Event,
    atoms: &Atoms,
    _window: Window,
    uris: &[u8],
    text: &[u8],
) -> Result<bool, String> {
    match event {
        Event::SelectionRequest(request) if request.selection == atoms.xdnd_selection => {
            answer(conn, request, atoms, uris, text)?;
            conn.flush().map_err(xerr)?;
            Ok(true)
        }
        Event::SelectionClear(clear) if clear.selection == atoms.xdnd_selection => Ok(true),
        _ => Ok(false),
    }
}

fn answer(
    conn: &RustConnection,
    request: &x11rb::protocol::xproto::SelectionRequestEvent,
    atoms: &Atoms,
    uris: &[u8],
    text: &[u8],
) -> Result<(), String> {
    let mut property = request.property;
    if property == u32::from(AtomEnum::NONE) {
        property = request.target;
    }
    if request.target == atoms.targets {
        let atoms_out = [
            atoms.targets,
            atoms.uri_list,
            atoms.utf8,
            atoms.text_plain,
            u32::from(AtomEnum::STRING),
        ];
        change(
            conn,
            request.requestor,
            property,
            u32::from(AtomEnum::ATOM),
            32,
            atoms_out.len() as u32,
            &atom_bytes(&atoms_out),
        )?;
    } else if request.target == atoms.uri_list {
        change(
            conn,
            request.requestor,
            property,
            atoms.uri_list,
            8,
            uris.len() as u32,
            uris,
        )?;
    } else if request.target == atoms.utf8
        || request.target == atoms.text_plain
        || request.target == u32::from(AtomEnum::STRING)
    {
        let data = if request.target == atoms.utf8 {
            uris
        } else {
            text
        };
        let typ = if request.target == u32::from(AtomEnum::STRING) {
            u32::from(AtomEnum::STRING)
        } else {
            request.target
        };
        change(
            conn,
            request.requestor,
            property,
            typ,
            8,
            data.len() as u32,
            data,
        )?;
    } else {
        property = u32::from(AtomEnum::NONE);
    }
    let notify = SelectionNotifyEvent {
        response_type: 31,
        sequence: 0,
        time: request.time,
        requestor: request.requestor,
        selection: request.selection,
        target: request.target,
        property,
    };
    conn.send_event(false, request.requestor, EventMask::NO_EVENT, notify)
        .map_err(xerr)?;
    Ok(())
}

fn change(
    conn: &RustConnection,
    window: Window,
    property: Atom,
    type_: Atom,
    format: u8,
    data_len: u32,
    data: &[u8],
) -> Result<(), String> {
    conn.change_property(
        PropMode::REPLACE,
        window,
        property,
        type_,
        format,
        data_len,
        data,
    )
    .map_err(xerr)?;
    Ok(())
}

#[derive(Clone, Copy)]
struct Target {
    window: Window,
    message_window: Window,
    version: u32,
    accepted: bool,
    want_position: bool,
    ignore_rect: Option<(i16, i16, u16, u16)>,
}

fn apply_status(target: &mut Target, data: [u32; 5]) {
    let flags = data[1];
    target.accepted = flags & 1 != 0;
    target.want_position = flags & 2 != 0;
    let x = (data[2] >> 16) as i16;
    let y = data[2] as i16;
    let w = (data[3] >> 16) as u16;
    let h = data[3] as u16;
    target.ignore_rect = if w == 0 && h == 0 {
        None
    } else {
        Some((x, y, w, h))
    };
}

fn contains_rect(rect: (i16, i16, u16, u16), pos: (i16, i16)) -> bool {
    let (x, y, w, h) = rect;
    pos.0 >= x
        && pos.1 >= y
        && (pos.0 as i32) < x as i32 + w as i32
        && (pos.1 as i32) < y as i32 + h as i32
}

fn find_aware(
    conn: &RustConnection,
    root: Window,
    x: i16,
    y: i16,
    atoms: &Atoms,
) -> Option<Target> {
    let mut win = window_at(conn, root, x, y).ok()?;
    loop {
        if let Some((message, version)) = aware_target(conn, win, atoms) {
            return Some(Target {
                window: win,
                message_window: message,
                version,
                accepted: false,
                want_position: false,
                ignore_rect: None,
            });
        }
        let tree = conn.query_tree(win).ok()?.reply().ok()?;
        if tree.parent == 0 || tree.parent == root {
            return None;
        }
        win = tree.parent;
    }
}

fn aware_target(conn: &RustConnection, win: Window, atoms: &Atoms) -> Option<(Window, u32)> {
    if let Some(proxy) = property_window(conn, win, atoms.xdnd_proxy) {
        if property_window(conn, proxy, atoms.xdnd_proxy) == Some(win) {
            if let Some(version) = property_u32(conn, proxy, atoms.xdnd_aware) {
                return Some((proxy, version));
            }
        }
    }
    property_u32(conn, win, atoms.xdnd_aware).map(|version| (win, version))
}

fn property_u32(conn: &RustConnection, window: Window, atom: Atom) -> Option<u32> {
    let reply = conn
        .get_property(false, window, atom, AtomEnum::ANY, 0, 1)
        .ok()?
        .reply()
        .ok()?;
    if reply.value.len() < 4 {
        return None;
    }
    Some(u32::from_ne_bytes(reply.value[..4].try_into().ok()?))
}

fn property_window(conn: &RustConnection, window: Window, atom: Atom) -> Option<Window> {
    property_u32(conn, window, atom).filter(|id| *id != 0)
}

fn window_at(conn: &RustConnection, root: Window, x: i16, y: i16) -> Result<Window, String> {
    let mut win = root;
    // 最多往下走几层，避免坏窗口树死循环。
    for _ in 0..64 {
        let reply = conn
            .translate_coordinates(root, win, x, y)
            .map_err(xerr)?
            .reply()
            .map_err(xerr)?;
        if reply.child == 0 {
            return Ok(if win == root { reply.child } else { win });
        }
        win = reply.child;
    }
    Ok(win)
}

fn top_level(conn: &RustConnection, root: Window, mut win: Window) -> Result<Window, String> {
    if win == 0 {
        return Ok(root);
    }
    for _ in 0..64 {
        let tree = conn.query_tree(win).map_err(xerr)?.reply().map_err(xerr)?;
        if tree.parent == 0 || tree.parent == root {
            return Ok(win);
        }
        win = tree.parent;
    }
    Ok(win)
}

fn send_client(
    conn: &RustConnection,
    dest: Window,
    typ: Atom,
    data: [u32; 5],
) -> Result<(), String> {
    let event = ClientMessageEvent::new(32, dest, typ, data);
    conn.send_event(false, dest, EventMask::NO_EVENT, event)
        .map_err(xerr)?;
    Ok(())
}

fn try_grab(conn: &RustConnection, window: Window, cursor: Option<u32>, time: u32) -> bool {
    let mask = EventMask::BUTTON_RELEASE
        | EventMask::BUTTON_PRESS
        | EventMask::POINTER_MOTION
        | EventMask::KEY_PRESS;
    let cursor = cursor.unwrap_or(0);
    match conn.grab_pointer(
        false,
        window,
        mask,
        GrabMode::ASYNC,
        GrabMode::ASYNC,
        x11rb::NONE,
        cursor,
        time,
    ) {
        Ok(cookie) => cookie
            .reply()
            .ok()
            .is_some_and(|reply| reply.status == GrabStatus::SUCCESS),
        Err(_) => false,
    }
}

fn font_cursor(conn: &RustConnection, glyph: u16) -> Result<u32, String> {
    let font = conn.generate_id().map_err(xerr)?;
    conn.open_font(font, b"cursor")
        .map_err(xerr)?
        .check()
        .map_err(xerr)?;
    let cursor = conn.generate_id().map_err(xerr)?;
    conn.create_glyph_cursor(
        cursor,
        font,
        font,
        glyph,
        glyph + 1,
        0,
        0,
        0,
        65535,
        65535,
        65535,
    )
    .map_err(xerr)?
    .check()
    .map_err(xerr)?;
    let _ = conn.close_font(font);
    Ok(cursor)
}

fn is_escape(conn: &RustConnection, keycode: u8) -> bool {
    const XK_ESCAPE: u32 = 0xff1b;
    if let Ok(cookie) = conn.get_keyboard_mapping(keycode, 1) {
        if let Ok(reply) = cookie.reply() {
            return reply.keysyms.contains(&XK_ESCAPE);
        }
    }
    keycode == 9
}

fn server_time(conn: &RustConnection, window: Window, atom: Atom) -> Result<u32, String> {
    conn.change_property(
        PropMode::APPEND,
        window,
        atom,
        u32::from(AtomEnum::INTEGER),
        32,
        0,
        &[],
    )
    .map_err(xerr)?;
    conn.flush().map_err(xerr)?;
    let started = Instant::now();
    while started.elapsed() < Duration::from_millis(80) {
        if let Some(Event::PropertyNotify(event)) = conn.poll_for_event().map_err(xerr)? {
            return Ok(event.time);
        }
        thread::sleep(Duration::from_millis(1));
    }
    Ok(x11rb::CURRENT_TIME)
}

fn make_window(conn: &RustConnection, screen: usize) -> Result<Window, String> {
    let setup = conn.setup();
    let root = setup.roots.get(screen).ok_or("没有 X11 屏幕")?;
    let window = conn.generate_id().map_err(xerr)?;
    conn.create_window(
        x11rb::COPY_DEPTH_FROM_PARENT,
        window,
        root.root,
        0,
        0,
        1,
        1,
        0,
        WindowClass::INPUT_OUTPUT,
        root.root_visual,
        &CreateWindowAux::new().event_mask(EventMask::PROPERTY_CHANGE | EventMask::KEY_PRESS),
    )
    .map_err(xerr)?;
    Ok(window)
}

fn root_window(conn: &RustConnection, screen: usize) -> Result<Window, String> {
    conn.setup()
        .roots
        .get(screen)
        .map(|screen| screen.root)
        .ok_or_else(|| "没有 X11 屏幕".to_string())
}

fn connect() -> Result<(RustConnection, usize), String> {
    x11rb::connect(None).map_err(|err| format!("无法连接 X11：{err}"))
}

fn intern(conn: &RustConnection, name: &[u8]) -> Result<Atom, String> {
    Ok(conn
        .intern_atom(false, name)
        .map_err(xerr)?
        .reply()
        .map_err(xerr)?
        .atom)
}

fn atom_bytes(atoms: &[Atom]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(atoms.len() * 4);
    for atom in atoms {
        bytes.extend_from_slice(&atom.to_ne_bytes());
    }
    bytes
}

fn xerr<E: std::fmt::Display>(err: E) -> String {
    err.to_string()
}

struct Atoms {
    xdnd_aware: Atom,
    xdnd_proxy: Atom,
    xdnd_enter: Atom,
    xdnd_position: Atom,
    xdnd_status: Atom,
    xdnd_leave: Atom,
    xdnd_drop: Atom,
    xdnd_finished: Atom,
    xdnd_selection: Atom,
    xdnd_type_list: Atom,
    xdnd_action_list: Atom,
    action_copy: Atom,
    uri_list: Atom,
    utf8: Atom,
    text_plain: Atom,
    targets: Atom,
    stamp: Atom,
}

impl Atoms {
    fn intern(conn: &RustConnection) -> Result<Self, String> {
        Ok(Self {
            xdnd_aware: intern(conn, b"XdndAware")?,
            xdnd_proxy: intern(conn, b"XdndProxy")?,
            xdnd_enter: intern(conn, b"XdndEnter")?,
            xdnd_position: intern(conn, b"XdndPosition")?,
            xdnd_status: intern(conn, b"XdndStatus")?,
            xdnd_leave: intern(conn, b"XdndLeave")?,
            xdnd_drop: intern(conn, b"XdndDrop")?,
            xdnd_finished: intern(conn, b"XdndFinished")?,
            xdnd_selection: intern(conn, b"XdndSelection")?,
            xdnd_type_list: intern(conn, b"XdndTypeList")?,
            xdnd_action_list: intern(conn, b"XdndActionList")?,
            action_copy: intern(conn, b"XdndActionCopy")?,
            uri_list: intern(conn, b"text/uri-list")?,
            utf8: intern(conn, b"UTF8_STRING")?,
            text_plain: intern(conn, b"text/plain")?,
            targets: intern(conn, b"TARGETS")?,
            stamp: intern(conn, b"FOLIO_XDND_TIME")?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn outward_drag_payload_round_trips_a_real_file() {
        let dir = std::env::temp_dir().join(format!("folio-drag-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("note.txt");
        fs::write(&file, b"drag").unwrap();
        let text = payload(&[file.clone()]);
        assert_eq!(clipuri::decode_uri_list(&text), vec![file.clone()]);
        assert!(text.ends_with("\r\n"));
        assert_eq!(fs::read(file).unwrap(), b"drag");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn payload_lists_several_paths() {
        let paths = vec![
            PathBuf::from("/tmp/one.txt"),
            PathBuf::from("/tmp/two spaced.txt"),
        ];
        let text = payload(&paths);
        assert_eq!(clipuri::decode_uri_list(&text), paths);
        assert!(text.contains("%20"));
        assert_eq!(text.matches("\r\n").count(), 2);
    }
}
