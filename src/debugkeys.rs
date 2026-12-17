//! `FOLIO_DEBUG_KEYS=1` 时把每帧的键盘事件、焦点和处理结果打到 stderr，排查丢字用。

use eframe::egui;
use std::sync::OnceLock;
use std::time::Instant;

pub fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("FOLIO_DEBUG_KEYS").is_some_and(|v| v != "0"))
}

pub fn log(msg: impl AsRef<str>) {
    static START: OnceLock<Instant> = OnceLock::new();
    let start = START.get_or_init(Instant::now);
    eprintln!("[keys {:>8.1}ms] {}", start.elapsed().as_secs_f64() * 1000.0, msg.as_ref());
}

/// 只留键盘相关的事件，便于阅读。
pub fn describe(events: &[egui::Event]) -> String {
    let mut out = Vec::new();
    for event in events {
        match event {
            egui::Event::Key { key, pressed, modifiers, repeat, .. } => out.push(format!(
                "{}{:?}{}{}",
                if *pressed { "↓" } else { "↑" },
                key,
                mods(*modifiers),
                if *repeat { "(rep)" } else { "" }
            )),
            egui::Event::Text(text) => out.push(format!("T{text:?}")),
            egui::Event::Copy => out.push("Copy".into()),
            egui::Event::Cut => out.push("Cut".into()),
            egui::Event::Paste(text) => out.push(format!("Paste{text:?}")),
            egui::Event::Ime(ime) => out.push(format!("Ime{ime:?}")),
            egui::Event::WindowFocused(f) => out.push(format!("WinFocus({f})")),
            _ => {}
        }
    }
    out.join(" ")
}

fn mods(m: egui::Modifiers) -> String {
    let mut s = String::new();
    if m.ctrl || m.command {
        s.push_str("+C");
    }
    if m.shift {
        s.push_str("+S");
    }
    if m.alt {
        s.push_str("+A");
    }
    s
}

/// `FOLIO_DEBUG_SLOW_MS=n`：每帧多睡 n 毫秒，模拟机器忙、一帧里攒下好几个键的情况。
pub fn slow_frame() {
    static MS: OnceLock<u64> = OnceLock::new();
    let ms = *MS.get_or_init(|| {
        std::env::var("FOLIO_DEBUG_SLOW_MS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0)
    });
    if ms > 0 {
        std::thread::sleep(std::time::Duration::from_millis(ms));
    }
}
