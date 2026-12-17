//! 构建时读 git 信息，生成版本号：`0.1.<提交数>`，再带上短哈希和是否有未提交改动。
//! 没有 git（比如从源码包构建）时什么都不设，程序退回 Cargo.toml 里的版本。

use std::path::Path;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git").args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=Cargo.toml");
    // 改了源码就重跑一次，这样「-dirty」和构建时间跟得上。
    println!("cargo:rerun-if-changed=src");
    let epoch = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    println!("cargo:rustc-env=FOLIO_BUILD_EPOCH={epoch}");

    let Some(git_dir) = git(&["rev-parse", "--git-dir"]) else { return };
    let git_dir = Path::new(&git_dir);
    for name in ["HEAD", "index", "packed-refs"] {
        println!("cargo:rerun-if-changed={}", git_dir.join(name).display());
    }
    if let Some(head_ref) = git(&["symbolic-ref", "-q", "HEAD"]) {
        println!("cargo:rerun-if-changed={}", git_dir.join(head_ref).display());
    }

    let (Some(count), Some(hash)) = (git(&["rev-list", "--count", "HEAD"]), git(&["rev-parse", "--short=7", "HEAD"])) else {
        return;
    };
    let dirty = git(&["status", "--porcelain"]).map(|s| !s.is_empty()).unwrap_or(false);
    let date = git(&["log", "-1", "--format=%ct"]).unwrap_or_default();
    println!("cargo:rustc-env=FOLIO_GIT_COUNT={count}");
    println!("cargo:rustc-env=FOLIO_GIT_HASH={hash}");
    println!("cargo:rustc-env=FOLIO_GIT_DIRTY={}", if dirty { "1" } else { "0" });
    println!("cargo:rustc-env=FOLIO_GIT_DATE={date}");
}
