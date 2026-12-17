use std::io;
use std::path::Path;
use std::process::Command;

use crate::mounts::Volume;

/// 安全弹出要跑的命令。Linux：udisksctl；Windows：PowerShell 弹出可移动卷。
pub fn plan(volume: &Volume) -> Result<Vec<Vec<String>>, String> {
    if !volume.removable {
        return Err("这个卷不是可移动设备，不提供弹出".to_string());
    }
    #[cfg(target_os = "linux")]
    {
        if !volume.device.starts_with("/dev/") {
            return Err(format!("{} 不是块设备，只能用系统工具卸载", volume.device));
        }
        let device = volume.device.clone();
        let run = |verb: &str| {
            vec![
                "udisksctl".to_string(),
                verb.to_string(),
                "-b".to_string(),
                device.clone(),
                "--no-user-interaction".to_string(),
            ]
        };
        Ok(vec![run("unmount"), run("power-off")])
    }
    #[cfg(windows)]
    {
        let root = volume.mount.display().to_string();
        let letter = root.chars().next().unwrap_or('?');
        let script = format!(
            "(New-Object -ComObject Shell.Application).Namespace(17).ParseName('{0}:').InvokeVerb('Eject')",
            letter
        );
        let _ = root;
        Ok(vec![vec![
            "powershell".to_string(),
            "-NoProfile".to_string(),
            "-Command".to_string(),
            script,
        ]])
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    {
        Err("此平台不支持弹出".into())
    }
}

/// 按计划执行。卸载失败就停下；卸载成功但断电失败，说明可以拔但没断电。
pub fn run<F>(volume: &Volume, steps: &[Vec<String>], mut exec: F) -> Result<String, String>
where
    F: FnMut(&[String]) -> Result<(), String>,
{
    let mut steps = steps.iter();
    if let Some(step) = steps.next() {
        exec(step).map_err(|err| format!("无法卸载 {}：{err}", volume.label))?;
    }
    for step in steps {
        if let Err(err) = exec(step) {
            return Ok(format!("已卸载 {}，可以拔出（断电没成功：{err}）", volume.label));
        }
    }
    Ok(format!("已安全弹出 {}，可以拔出", volume.label))
}

pub fn exec(step: &[String]) -> Result<(), String> {
    let (program, args) = step.split_first().ok_or("空命令")?;
    let output = Command::new(program).args(args).output().map_err(|err| {
        if err.kind() == io::ErrorKind::NotFound {
            format!("没有找到 {program}")
        } else {
            format!("无法运行 {program}：{err}")
        }
    })?;
    if output.status.success() {
        return Ok(());
    }
    let text = String::from_utf8_lossy(&output.stderr).trim().to_string();
    if text.contains("busy") || text.contains("忙") {
        Err("设备正忙，先关掉正在使用它的程序".to_string())
    } else if text.is_empty() {
        Err(format!("{program} 失败（{}）", output.status))
    } else {
        Err(text)
    }
}

/// 某个路径是否在这个挂载点里面（或就是挂载点）。
pub fn inside(path: &Path, mount: &Path) -> bool {
    path.starts_with(mount)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn usb() -> Volume {
        Volume {
            device: "/dev/sdb1".to_string(),
            mount: PathBuf::from("/media/demo/USB"),
            filesystem: "vfat".to_string(),
            removable: true,
            label: "USB".to_string(),
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn plan_unmounts_then_powers_off_only_removable_block_devices() {
        let steps = plan(&usb()).unwrap();
        assert_eq!(steps[0][..4], ["udisksctl", "unmount", "-b", "/dev/sdb1"]);
        assert_eq!(steps[1][1], "power-off");
        let mut fixed = usb();
        fixed.removable = false;
        assert!(plan(&fixed).is_err());
        let mut fuse = usb();
        fuse.device = "sshfs#host".to_string();
        assert!(plan(&fuse).is_err());
        assert!(inside(Path::new("/media/demo/USB/a"), &usb().mount));
        assert!(!inside(Path::new("/media/demo/USB2"), &usb().mount));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn run_stops_on_unmount_failure_and_tolerates_power_off_failure() {
        let volume = usb();
        let steps = plan(&volume).unwrap();
        let mut calls = 0;
        let err = run(&volume, &steps, |_| {
            calls += 1;
            Err("设备正忙".to_string())
        })
        .unwrap_err();
        assert!(err.contains("无法卸载"));
        assert_eq!(calls, 1);
        let ok = run(&volume, &steps, |step| {
            if step[1] == "power-off" { Err("no drive".into()) } else { Ok(()) }
        })
        .unwrap();
        assert!(ok.contains("可以拔出") && ok.contains("断电没成功"));
        assert!(run(&volume, &steps, |_| Ok(())).unwrap().contains("已安全弹出"));
        let missing = exec(&["folio-no-such-tool".to_string()]).unwrap_err();
        assert!(missing.contains("没有找到"));
    }

    #[test]
    fn inside_checks_prefix() {
        let mount = PathBuf::from("/media/demo/USB");
        assert!(inside(Path::new("/media/demo/USB/a"), &mount));
        assert!(!inside(Path::new("/media/demo/USB2"), &mount));
    }
}
