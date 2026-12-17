use std::path::PathBuf;
use std::thread;
use std::time::{Duration, Instant};

use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ConnectionExt, CreateWindowAux, EventMask, PropMode, SelectionNotifyEvent,
    Window, WindowClass,
};
use x11rb::protocol::Event;
use x11rb::rust_connection::RustConnection;

use crate::clipuri::{self, Transfer};

/// 在 X11 上声明剪贴板所有者，并提供 `text/uri-list` 与
/// `x-special/gnome-copied-files`。调用方继续用文本剪贴板放同一份内容。
pub fn publish_files(cut: bool, paths: &[PathBuf]) -> Result<(), String> {
    let transfer = clipuri::encode_transfer(cut, paths).into_bytes();
    let uris = clipuri::encode_uri_list(paths).into_bytes();
    thread::Builder::new()
        .name("folio-clipboard".into())
        .spawn(move || {
            let _ = serve(transfer, uris);
        })
        .map_err(|err| format!("无法发布剪贴板：{err}"))?;
    Ok(())
}

pub fn read_files() -> Result<Transfer, String> {
    let (conn, screen) = connect()?;
    let window = make_window(&conn, screen)?;
    let clipboard = intern(&conn, b"CLIPBOARD")?;
    let gnome = intern(&conn, b"x-special/gnome-copied-files")?;
    let uri = intern(&conn, b"text/uri-list")?;
    let property = intern(&conn, b"FOLIO_CLIP")?;
    if let Some(text) = convert(&conn, window, clipboard, gnome, property)? {
        let parsed = clipuri::decode_transfer(&text);
        if !parsed.paths.is_empty() {
            return Ok(parsed);
        }
    }
    if let Some(text) = convert(&conn, window, clipboard, uri, property)? {
        let paths = clipuri::decode_uri_list(&text);
        if !paths.is_empty() {
            return Ok(Transfer { cut: false, paths });
        }
    }
    Err("剪贴板里没有文件".to_string())
}

/// 读剪贴板里的纯文本（UTF8_STRING）。
pub fn read_text() -> Result<String, String> {
    let (conn, screen) = connect()?;
    let window = make_window(&conn, screen)?;
    let clipboard = intern(&conn, b"CLIPBOARD")?;
    let utf8 = intern(&conn, b"UTF8_STRING")?;
    let property = intern(&conn, b"FOLIO_CLIP")?;
    convert(&conn, window, clipboard, utf8, property)?.ok_or_else(|| "剪贴板里没有文字".to_string())
}

fn serve(transfer: Vec<u8>, uris: Vec<u8>) -> Result<(), String> {
    let (conn, screen) = connect()?;
    let window = make_window(&conn, screen)?;
    let clipboard = intern(&conn, b"CLIPBOARD")?;
    let targets = intern(&conn, b"TARGETS")?;
    let utf8 = intern(&conn, b"UTF8_STRING")?;
    let gnome = intern(&conn, b"x-special/gnome-copied-files")?;
    let uri = intern(&conn, b"text/uri-list")?;
    conn.set_selection_owner(window, clipboard, x11rb::CURRENT_TIME)
        .map_err(|err| err.to_string())?
        .check()
        .map_err(|err| err.to_string())?;
    conn.flush().map_err(|err| err.to_string())?;
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(120) {
        let event = match conn.poll_for_event() {
            Ok(Some(event)) => event,
            Ok(None) => {
                thread::sleep(Duration::from_millis(20));
                continue;
            }
            Err(_) => break,
        };
        match event {
            Event::SelectionClear(_) => break,
            Event::SelectionRequest(request) => {
                let _ = answer(&conn, &request, targets, utf8, gnome, uri, &transfer, &uris);
                let _ = conn.flush();
            }
            _ => {}
        }
    }
    Ok(())
}

fn answer(
    conn: &RustConnection,
    request: &x11rb::protocol::xproto::SelectionRequestEvent,
    targets: Atom,
    utf8: Atom,
    gnome: Atom,
    uri: Atom,
    transfer: &[u8],
    uris: &[u8],
) -> Result<(), String> {
    let mut property = request.property;
    if property == u32::from(AtomEnum::NONE) {
        property = request.target;
    }
    let supported = request.target == targets
        || request.target == utf8
        || request.target == gnome
        || request.target == uri
        || request.target == u32::from(AtomEnum::STRING);
    if supported {
        if request.target == targets {
            let atoms = [targets, utf8, gnome, uri, u32::from(AtomEnum::STRING)];
            let mut bytes = Vec::new();
            for atom in atoms {
                bytes.extend_from_slice(&atom.to_ne_bytes());
            }
            change(conn, request.requestor, property, u32::from(AtomEnum::ATOM), 32, atoms.len() as u32, &bytes)?;
        } else {
            let data = if request.target == uri { uris } else { transfer };
            change(conn, request.requestor, property, utf8, 8, data.len() as u32, data)?;
        }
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
        .map_err(|err| err.to_string())?;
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
    conn.change_property(PropMode::REPLACE, window, property, type_, format, data_len, data)
        .map_err(|err| err.to_string())?;
    Ok(())
}

fn convert(
    conn: &RustConnection,
    window: Window,
    selection: Atom,
    target: Atom,
    property: Atom,
) -> Result<Option<String>, String> {
    conn.convert_selection(window, selection, target, property, x11rb::CURRENT_TIME)
        .map_err(|err| err.to_string())?;
    conn.flush().map_err(|err| err.to_string())?;
    let started = Instant::now();
    while started.elapsed() < Duration::from_millis(400) {
        match conn.poll_for_event().map_err(|err| err.to_string())? {
            Some(Event::SelectionNotify(event)) => {
                if event.property == u32::from(AtomEnum::NONE) {
                    return Ok(None);
                }
                let reply = conn
                    .get_property(false, window, event.property, AtomEnum::ANY, 0, 1_000_000)
                    .map_err(|err| err.to_string())?
                    .reply()
                    .map_err(|err| err.to_string())?;
                if reply.value.is_empty() {
                    return Ok(None);
                }
                return Ok(Some(String::from_utf8_lossy(&reply.value).into_owned()));
            }
            Some(_) => {}
            None => thread::sleep(Duration::from_millis(10)),
        }
    }
    Ok(None)
}

fn connect() -> Result<(RustConnection, usize), String> {
    x11rb::connect(None).map_err(|err| format!("无法连接 X11：{err}"))
}

fn make_window(conn: &RustConnection, screen: usize) -> Result<Window, String> {
    let setup = conn.setup();
    let root = setup.roots.get(screen).ok_or("没有 X11 屏幕")?;
    let window = conn.generate_id().map_err(|err| err.to_string())?;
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
        &CreateWindowAux::new(),
    )
    .map_err(|err| err.to_string())?;
    Ok(window)
}

fn intern(conn: &RustConnection, name: &[u8]) -> Result<Atom, String> {
    Ok(conn
        .intern_atom(false, name)
        .map_err(|err| err.to_string())?
        .reply()
        .map_err(|err| err.to_string())?
        .atom)
}
