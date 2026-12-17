use std::fs;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Volume {
    pub device: String,
    pub mount: PathBuf,
    pub filesystem: String,
    pub removable: bool,
    pub label: String,
}

pub fn live_volumes() -> Vec<Volume> {
    #[cfg(target_os = "linux")]
    {
        let text = fs::read_to_string("/proc/mounts").unwrap_or_default();
        parse_mounts(&text)
    }
    #[cfg(windows)]
    {
        windows_volumes()
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    {
        Vec::new()
    }
}

#[cfg(target_os = "linux")]
pub fn parse_mounts(text: &str) -> Vec<Volume> {
    let mut volumes: Vec<Volume> = Vec::new();
    for line in text.lines() {
        let mut fields = line.split_whitespace();
        let Some(device) = fields.next() else { continue };
        let Some(mount) = fields.next() else { continue };
        let Some(filesystem) = fields.next() else { continue };
        let device = unescape(device);
        let mount = unescape(mount);
        if !interesting(&filesystem, &mount, &device) {
            continue;
        }
        let mount_path = PathBuf::from(&mount);
        if volumes.iter().any(|volume| volume.mount == mount_path) {
            continue;
        }
        let removable = is_removable(&mount);
        let label = if mount == "/" {
            "文件系统".to_string()
        } else {
            PathBuf::from(&mount)
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .filter(|name| !name.is_empty())
                .unwrap_or(mount.clone())
        };
        volumes.push(Volume {
            device,
            mount: mount_path,
            filesystem: filesystem.to_string(),
            removable,
            label,
        });
    }
    volumes
}

#[cfg(target_os = "linux")]
fn interesting(filesystem: &str, mount: &str, device: &str) -> bool {
    if mount == "/" || mount == "/home" {
        return true;
    }
    const PSEUDO: &[&str] = &[
        "proc", "sysfs", "devtmpfs", "devpts", "cgroup", "cgroup2", "pstore", "bpf", "tracefs",
        "debugfs", "securityfs", "configfs", "fusectl", "mqueue", "hugetlbfs", "rpc_pipefs",
        "nfsd", "autofs", "binfmt_misc", "ramfs",
    ];
    if PSEUDO.contains(&filesystem) {
        return false;
    }
    if mount.starts_with("/sys") || mount.starts_with("/proc") || mount.starts_with("/dev") {
        return false;
    }
    if mount.starts_with("/run") && !mount.starts_with("/run/media/") {
        return false;
    }
    device.starts_with("/dev/")
        || mount.starts_with("/media/")
        || mount.starts_with("/run/media/")
        || mount.starts_with("/mnt/")
        || filesystem == "fuse" || filesystem.starts_with("fuse.")
}

#[cfg(target_os = "linux")]
fn is_removable(mount: &str) -> bool {
    mount.starts_with("/media/") || mount.starts_with("/run/media/") || mount.starts_with("/mnt/")
}

#[cfg(target_os = "linux")]
fn unescape(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'\\' && index + 3 < bytes.len() {
            let octal = &text[index + 1..index + 4];
            if let Ok(value) = u8::from_str_radix(octal, 8) {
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


#[cfg(windows)]
fn windows_volumes() -> Vec<Volume> {
    let mut mask = unsafe { get_logical_drives() };
    let mut out = Vec::new();
    for i in 0..26u8 {
        if mask & 1 != 0 {
            let letter = (b'A' + i) as char;
            let root = String::from_iter([letter, ':', '\\']);
            let path = PathBuf::from(&root);
            if path.exists() {
                let removable = drive_is_removable(&root);
                let label = if removable {
                    format!("可移动磁盘 ({letter}:)")
                } else {
                    format!("本地磁盘 ({letter}:)")
                };
                out.push(Volume {
                    device: root.clone(),
                    mount: path,
                    filesystem: String::new(),
                    removable,
                    label,
                });
            }
        }
        mask >>= 1;
    }
    out
}

#[cfg(windows)]
fn get_logical_drives() -> u32 {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetLogicalDrives() -> u32;
    }
    unsafe { GetLogicalDrives() }
}

#[cfg(windows)]
fn drive_is_removable(root: &str) -> bool {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetDriveTypeW(lp_root_path_name: *const u16) -> u32;
    }
    const DRIVE_REMOVABLE: u32 = 2;
    const DRIVE_CDROM: u32 = 5;
    let wide: Vec<u16> = root.encode_utf16().chain(std::iter::once(0)).collect();
    let ty = unsafe { GetDriveTypeW(wide.as_ptr()) };
    ty == DRIVE_REMOVABLE || ty == DRIVE_CDROM
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "linux")]
    #[test]
    fn parse_mounts_keeps_filesystem_and_removable_volumes() {
        let text = "\
/dev/nvme0n1p2 / ext4 rw 0 0
/dev/sdb1 /run/media/demo/USB vfat rw 0 0
proc /proc proc rw 0 0
tmpfs /run tmpfs rw 0 0
/dev/sda1 /mnt/data\\040disk btrfs rw 0 0
";
        let volumes = parse_mounts(text);
        assert!(volumes.iter().any(|volume| volume.mount == PathBuf::from("/") && !volume.removable));
        assert!(volumes.iter().any(|volume| {
            volume.mount == PathBuf::from("/run/media/demo/USB") && volume.removable && volume.label == "USB"
        }));
        assert!(volumes.iter().any(|volume| volume.mount == PathBuf::from("/mnt/data disk") && volume.removable));
        assert!(volumes.iter().all(|volume| volume.mount != PathBuf::from("/proc")));
        assert!(volumes.iter().all(|volume| volume.mount != PathBuf::from("/run")));
    }

    #[test]
    fn live_volumes_do_not_panic() {
        let _ = live_volumes();
    }
}
