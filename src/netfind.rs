use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

/// 局域网里发现的一个共享服务。Folio 只列出来、复制地址或交给系统打开，不自己实现协议。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Service {
    pub name: String,
    pub host: String,
    pub address: String,
    pub kind: &'static str,
    pub uri: String,
}

/// 关心的 mDNS 服务类型，和交给系统打开时用的地址前缀。
const KINDS: &[(&str, &str, &str)] = &[
    ("_smb._tcp", "SMB", "smb"),
    ("_sftp-ssh._tcp", "SFTP", "sftp"),
    ("_nfs._tcp", "NFS", "nfs"),
    ("_webdav._tcp", "WebDAV", "dav"),
    ("_afpovertcp._tcp", "AFP", "afp"),
];

pub const TIMEOUT: Duration = Duration::from_secs(8);

pub fn command() -> Vec<String> {
    ["avahi-browse", "-a", "-t", "-p", "-r", "-k"].iter().map(|s| s.to_string()).collect()
}

/// 解析 `avahi-browse -p -r` 的输出，只要已解析（`=` 开头）的行，同一个地址只留一条。
pub fn parse(text: &str) -> Vec<Service> {
    let mut out: Vec<Service> = Vec::new();
    for line in text.lines() {
        let fields: Vec<&str> = line.split(';').collect();
        if fields.len() < 9 || fields[0] != "=" {
            continue;
        }
        let Some(&(_, kind, scheme)) = KINDS.iter().find(|(ty, _, _)| *ty == fields[4]) else {
            continue;
        };
        let host = unescape(fields[6]);
        let address = fields[7].to_string();
        let port: u16 = fields[8].parse().unwrap_or(0);
        let uri = if address.contains(':') || port == 0 {
            format!("{scheme}://{host}/")
        } else if default_port(scheme) == Some(port) {
            format!("{scheme}://{address}/")
        } else {
            format!("{scheme}://{address}:{port}/")
        };
        if out.iter().any(|item| item.uri == uri) {
            continue;
        }
        out.push(Service {
            name: unescape(fields[3]),
            host,
            address,
            kind,
            uri,
        });
    }
    out.sort_by(|a, b| a.name.cmp(&b.name).then(a.kind.cmp(b.kind)));
    out
}

pub fn default_port(scheme: &str) -> Option<u16> {
    match scheme {
        "smb" => Some(445),
        "sftp" => Some(22),
        "nfs" => Some(2049),
        "dav" => Some(80),
        "afp" => Some(548),
        _ => None,
    }
}

/// avahi 用 `\ddd`（十进制）转义名字里的特殊字符。
fn unescape(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'\\' && index + 4 <= bytes.len() {
            let digits = &bytes[index + 1..index + 4];
            let value = digits
                .iter()
                .all(u8::is_ascii_digit)
                .then(|| std::str::from_utf8(digits).ok()?.parse::<u8>().ok())
                .flatten();
            if let Some(value) = value {
                out.push(value);
                index += 4;
                continue;
            }
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// 跑发现命令。可以随时取消（直接结束子进程）；超时后把已经拿到的结果交回来。
pub fn run(cmd: &[String], cancel: &AtomicBool, timeout: Duration) -> Result<Vec<Service>, String> {
    let (program, args) = cmd.split_first().ok_or("空命令")?;
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|err| {
            if err.kind() == std::io::ErrorKind::NotFound {
                format!("没有找到 {program}，请安装 avahi-utils 后再试")
            } else {
                format!("无法运行 {program}：{err}")
            }
        })?;
    let mut stdout = child.stdout.take().ok_or("拿不到输出")?;
    let reader = thread::spawn(move || {
        let mut text = String::new();
        let _ = stdout.read_to_string(&mut text);
        text
    });
    let started = Instant::now();
    let mut cancelled = false;
    loop {
        if cancel.load(Ordering::Relaxed) {
            cancelled = true;
            let _ = child.kill();
            let _ = child.wait();
            break;
        }
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if started.elapsed() >= timeout => {
                let _ = child.kill();
                let _ = child.wait();
                break;
            }
            Ok(None) => thread::sleep(Duration::from_millis(50)),
            Err(err) => return Err(format!("发现任务出错：{err}")),
        }
    }
    let text = reader.join().unwrap_or_default();
    if cancelled {
        return Err("已取消网络发现".to_string());
    }
    Ok(parse(&text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_keeps_resolved_file_services_only() {
        let text = "\
+;eth0;IPv4;NAS;_smb._tcp;local
=;eth0;IPv4;My\\032NAS;_smb._tcp;local;nas.local;192.168.1.5;445;\"\"
=;eth0;IPv6;My\\032NAS;_smb._tcp;local;nas.local;fe80::1;445;\"\"
=;eth0;IPv4;box;_sftp-ssh._tcp;local;box.local;192.168.1.9;2222;\"\"
=;eth0;IPv4;printer;_ipp._tcp;local;p.local;192.168.1.7;631;\"\"
=;eth0;IPv4;My\\032NAS;_smb._tcp;local;nas.local;192.168.1.5;445;\"\"
";
        let found = parse(text);
        assert_eq!(found.len(), 3);
        assert_eq!(found[0].name, "My NAS");
        assert!(found.iter().any(|s| s.uri == "smb://192.168.1.5/"));
        assert!(found.iter().any(|s| s.uri == "smb://nas.local/"));
        assert!(found.iter().any(|s| s.uri == "sftp://192.168.1.9:2222/" && s.kind == "SFTP"));
    }

    #[test]
    fn run_can_be_cancelled_and_reports_missing_tool() {
        let cancel = AtomicBool::new(false);
        let missing = run(&["folio-no-such-avahi".to_string()], &cancel, TIMEOUT).unwrap_err();
        assert!(missing.contains("avahi-utils"));
        cancel.store(true, Ordering::Relaxed);
        let started = Instant::now();
        let err = run(&["sleep".to_string(), "30".to_string()], &cancel, TIMEOUT).unwrap_err();
        assert!(err.contains("已取消"));
        assert!(started.elapsed() < Duration::from_secs(5));
        let quiet = AtomicBool::new(false);
        let started = Instant::now();
        let found = run(&["sleep".to_string(), "30".to_string()], &quiet, Duration::from_millis(200)).unwrap();
        assert!(found.is_empty());
        assert!(started.elapsed() < Duration::from_secs(5));
    }
}
