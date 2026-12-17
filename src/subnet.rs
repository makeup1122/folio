//! 子网扫描：mDNS 没广播的机器（很多 NAS、老 Samba、只开 SSH 的服务器）靠它补上。
//! 只扫本机所在的 IPv4 网段，大于 /24 的网段只扫本机周围的 /24，避免几万个地址。
//! 每个连接都有短超时，随时可以取消。

use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use crate::netfind::Service;

/// 探测的端口，和交给系统打开时用的地址前缀。
pub const PORTS: &[(u16, &str, &str)] = &[
    (445, "SMB", "smb"),
    (22, "SFTP", "sftp"),
    (2049, "NFS", "nfs"),
    (548, "AFP", "afp"),
];

pub const CONNECT_TIMEOUT: Duration = Duration::from_millis(300);
pub const WORKERS: usize = 64;

/// 本机的非回环 IPv4 地址和前缀长度。
#[cfg(unix)]
pub fn local_networks() -> Vec<(Ipv4Addr, u8)> {
    let mut out = Vec::new();
    let mut head: *mut libc::ifaddrs = std::ptr::null_mut();
    if unsafe { libc::getifaddrs(&mut head) } != 0 {
        return out;
    }
    let mut cursor = head;
    while !cursor.is_null() {
        let item = unsafe { &*cursor };
        cursor = item.ifa_next;
        if item.ifa_addr.is_null() || item.ifa_netmask.is_null() {
            continue;
        }
        if unsafe { (*item.ifa_addr).sa_family } as i32 != libc::AF_INET {
            continue;
        }
        let addr = unsafe { &*(item.ifa_addr as *const libc::sockaddr_in) };
        let mask = unsafe { &*(item.ifa_netmask as *const libc::sockaddr_in) };
        let ip = Ipv4Addr::from(u32::from_be(addr.sin_addr.s_addr));
        let prefix = u32::from_be(mask.sin_addr.s_addr).count_ones() as u8;
        if ip.is_loopback() || ip.is_link_local() || ip.is_unspecified() {
            continue;
        }
        if !out.contains(&(ip, prefix)) {
            out.push((ip, prefix));
        }
    }
    unsafe { libc::freeifaddrs(head) };
    out
}

/// 一个网段里要扫的主机：去掉网络号、广播地址和本机。前缀小于 24 的按本机所在的 /24 算。
pub fn hosts(own: Ipv4Addr, prefix: u8) -> Vec<Ipv4Addr> {
    let prefix = prefix.clamp(24, 32);
    if prefix >= 31 {
        return Vec::new();
    }
    let mask = u32::MAX << (32 - prefix);
    let network = u32::from(own) & mask;
    let broadcast = network | !mask;
    (network + 1..broadcast)
        .map(Ipv4Addr::from)
        .filter(|ip| *ip != own)
        .collect()
}

/// 所有本机网段要扫的主机，去重。
pub fn all_hosts(networks: &[(Ipv4Addr, u8)]) -> Vec<Ipv4Addr> {
    let mut out: Vec<Ipv4Addr> = Vec::new();
    for (ip, prefix) in networks {
        for host in hosts(*ip, *prefix) {
            if !out.contains(&host) && !networks.iter().any(|(own, _)| *own == host) {
                out.push(host);
            }
        }
    }
    out
}

/// 对每个主机的每个端口试一次 TCP 连接。取消后尽快返回 Err。
pub fn scan(
    hosts: &[Ipv4Addr],
    ports: &[(u16, &'static str, &'static str)],
    cancel: &AtomicBool,
    timeout: Duration,
    workers: usize,
) -> Result<Vec<Service>, String> {
    let jobs: Vec<(Ipv4Addr, u16, &'static str, &'static str)> = hosts
        .iter()
        .flat_map(|host| ports.iter().map(move |(port, kind, scheme)| (*host, *port, *kind, *scheme)))
        .collect();
    let next = AtomicUsize::new(0);
    let found = Mutex::new(Vec::new());
    thread::scope(|scope| {
        for _ in 0..workers.max(1).min(jobs.len().max(1)) {
            scope.spawn(|| loop {
                if cancel.load(Ordering::Relaxed) {
                    return;
                }
                let index = next.fetch_add(1, Ordering::Relaxed);
                let Some(&(host, port, kind, scheme)) = jobs.get(index) else {
                    return;
                };
                let addr = SocketAddr::from((host, port));
                if TcpStream::connect_timeout(&addr, timeout).is_ok() {
                    let uri = if crate::netfind::default_port(scheme) == Some(port) {
                        format!("{scheme}://{host}/")
                    } else {
                        format!("{scheme}://{host}:{port}/")
                    };
                    if let Ok(mut found) = found.lock() {
                        found.push(Service {
                            name: host.to_string(),
                            host: host.to_string(),
                            address: host.to_string(),
                            kind,
                            uri,
                        });
                    }
                }
            });
        }
    });
    if cancel.load(Ordering::Relaxed) {
        return Err("已取消网络发现".to_string());
    }
    let mut found = found.into_inner().unwrap_or_default();
    found.sort_by(|a, b| {
        a.address
            .parse::<Ipv4Addr>()
            .ok()
            .cmp(&b.address.parse::<Ipv4Addr>().ok())
            .then(a.kind.cmp(b.kind))
    });
    Ok(found)
}

/// 把子网扫描结果并进 mDNS 结果：同一地址同一种服务只留 mDNS 那条（它有名字）。
pub fn merge(mut mdns: Vec<Service>, scanned: Vec<Service>) -> Vec<Service> {
    for item in scanned {
        if !mdns.iter().any(|known| known.address == item.address && known.kind == item.kind) {
            mdns.push(item);
        }
    }
    mdns
}

/// 后台线程里跑：mDNS 和子网扫描同时进行，合并结果。mDNS 工具缺失只算提示，不算失败。
pub fn discover(cancel: Arc<AtomicBool>) -> (Result<Vec<Service>, String>, Option<String>) {
    let mdns_cancel = cancel.clone();
    let mdns = thread::spawn(move || {
        crate::netfind::run(&crate::netfind::command(), &mdns_cancel, crate::netfind::TIMEOUT)
    });
    let networks = local_networks();
    let targets = all_hosts(&networks);
    let scanned = scan(&targets, PORTS, &cancel, CONNECT_TIMEOUT, WORKERS);
    let mdns = mdns.join().unwrap_or_else(|_| Err("mDNS 发现线程出错".to_string()));
    if cancel.load(Ordering::Relaxed) {
        return (Err("已取消网络发现".to_string()), None);
    }
    let mut notes = Vec::new();
    let mdns = match mdns {
        Ok(found) => found,
        Err(err) => {
            notes.push(err);
            Vec::new()
        }
    };
    let scanned = match scanned {
        Ok(found) => found,
        Err(err) => return (Err(err), None),
    };
    if networks.is_empty() {
        notes.push("没有找到本机的 IPv4 网段，跳过子网扫描".to_string());
    } else {
        let ranges: Vec<String> = networks.iter().map(|(ip, prefix)| format!("{ip}/{prefix}")).collect();
        notes.push(format!("已扫描子网 {}（{} 个地址）", ranges.join("、"), targets.len()));
    }
    (Ok(merge(mdns, scanned)), Some(notes.join("；")))
}


#[cfg(not(unix))]
pub fn local_networks() -> Vec<(std::net::Ipv4Addr, u8)> {
    Vec::new()
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::time::Instant;

    #[test]
    fn hosts_skip_network_broadcast_and_self_and_cap_at_24() {
        let own = Ipv4Addr::new(192, 168, 1, 20);
        let list = hosts(own, 24);
        assert_eq!(list.len(), 253);
        assert!(!list.contains(&own));
        assert_eq!(list[0], Ipv4Addr::new(192, 168, 1, 1));
        assert_eq!(*list.last().unwrap(), Ipv4Addr::new(192, 168, 1, 254));
        assert_eq!(hosts(Ipv4Addr::new(10, 1, 2, 3), 8).len(), 253);
        assert_eq!(hosts(Ipv4Addr::new(10, 0, 0, 1), 30), vec![Ipv4Addr::new(10, 0, 0, 2)]);
        assert!(hosts(Ipv4Addr::new(10, 0, 0, 1), 32).is_empty());
        let both = all_hosts(&[(own, 24), (Ipv4Addr::new(192, 168, 1, 21), 24)]);
        assert_eq!(both.len(), 252);
    }

    #[test]
    fn scan_finds_an_open_port_and_merge_prefers_mdns() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let ports: &[(u16, &str, &str)] = &[(port, "SMB", "smb")];
        let cancel = AtomicBool::new(false);
        let found = scan(&[Ipv4Addr::LOCALHOST], ports, &cancel, CONNECT_TIMEOUT, 4).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].uri, format!("smb://127.0.0.1:{port}/"));
        let named = Service {
            name: "NAS".into(),
            host: "nas.local".into(),
            address: "127.0.0.1".into(),
            kind: "SMB",
            uri: "smb://127.0.0.1/".into(),
        };
        let merged = merge(vec![named.clone()], found);
        assert_eq!(merged, vec![named]);
    }

    #[test]
    fn cancelled_scan_returns_quickly() {
        let cancel = AtomicBool::new(true);
        let hosts = hosts(Ipv4Addr::new(10, 255, 255, 1), 24);
        let started = Instant::now();
        let err = scan(&hosts, PORTS, &cancel, Duration::from_secs(3), 8).unwrap_err();
        assert!(err.contains("已取消"));
        assert!(started.elapsed() < Duration::from_secs(1));
        let _ = local_networks();
    }
}
