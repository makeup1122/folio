use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{self};
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::fsops;
use crate::preview::find_tool;

pub const LIST_LIMIT: usize = 200;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompressFormat {
    Zip,
    TarGz,
}

impl CompressFormat {
    pub fn ext(self) -> &'static str {
        match self {
            Self::Zip => "zip",
            Self::TarGz => "tar.gz",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Zip => "ZIP",
            Self::TarGz => "tar.gz",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArchiveKind {
    Zip,
    Tar,
    TarGz,
    TarXz,
    TarBz2,
    SevenZ,
    Rar,
}

impl ArchiveKind {
    pub fn needs_extract_tool(self) -> bool {
        matches!(self, Self::SevenZ | Self::Rar)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Zip => "ZIP",
            Self::Tar => "tar",
            Self::TarGz => "tar.gz",
            Self::TarXz => "tar.xz",
            Self::TarBz2 => "tar.bz2",
            Self::SevenZ => "7z",
            Self::Rar => "rar",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listing {
    pub names: Vec<String>,
    pub truncated: bool,
}

/// 压缩包列表只是一份名字，不会被当成进入了新目录。
pub fn listing_changes_directory() -> bool {
    false
}

pub fn kind_of(path: &Path) -> Option<ArchiveKind> {
    path.file_name()
        .and_then(|name| name.to_str())
        .and_then(kind_from_name)
}

pub fn kind_from_name(name: &str) -> Option<ArchiveKind> {
    let lower = name.to_ascii_lowercase();
    if lower.ends_with(".tar.gz") || lower.ends_with(".tgz") {
        Some(ArchiveKind::TarGz)
    } else if lower.ends_with(".tar.xz") || lower.ends_with(".txz") {
        Some(ArchiveKind::TarXz)
    } else if lower.ends_with(".tar.bz2") || lower.ends_with(".tbz2") || lower.ends_with(".tbz") {
        Some(ArchiveKind::TarBz2)
    } else if lower.ends_with(".tar") {
        Some(ArchiveKind::Tar)
    } else if lower.ends_with(".zip") {
        Some(ArchiveKind::Zip)
    } else if lower.ends_with(".7z") {
        Some(ArchiveKind::SevenZ)
    } else if lower.ends_with(".rar") {
        Some(ArchiveKind::Rar)
    } else {
        None
    }
}

/// 去掉压缩包扩展名后的名字，例如 `相册.tar.gz` → `相册`。
pub fn archive_stem(name: &str) -> String {
    let lower = name.to_ascii_lowercase();
    let cut = if lower.ends_with(".tar.bz2") {
        ".tar.bz2".len()
    } else if lower.ends_with(".tar.gz") || lower.ends_with(".tar.xz") {
        ".tar.gz".len()
    } else if lower.ends_with(".tbz2") {
        ".tbz2".len()
    } else if lower.ends_with(".tgz")
        || lower.ends_with(".txz")
        || lower.ends_with(".tbz")
        || lower.ends_with(".tar")
        || lower.ends_with(".zip")
        || lower.ends_with(".rar")
    {
        4
    } else if lower.ends_with(".7z") {
        3
    } else {
        0
    };
    let stem = if cut > 0 && cut < name.len() {
        &name[..name.len() - cut]
    } else {
        name
    };
    if stem.is_empty() {
        name.to_string()
    } else {
        stem.to_string()
    }
}

/// 默认压缩包主文件名（不含扩展名）。
pub fn default_archive_stem(paths: &[PathBuf], cwd: &Path) -> String {
    match paths.len() {
        0 => "所选项目".to_string(),
        1 => {
            let path = &paths[0];
            if path.is_dir() {
                file_name_or(path, "文件夹")
            } else {
                single_file_stem(path)
            }
        }
        _ => cwd
            .file_name()
            .and_then(|name| name.to_str())
            .filter(|name| !name.is_empty() && *name != "/")
            .map(ToString::to_string)
            .unwrap_or_else(|| "所选项目".to_string()),
    }
}

fn single_file_stem(path: &Path) -> String {
    let name = file_name_or(path, "文件");
    if kind_from_name(&name).is_some() {
        let stem = archive_stem(&name);
        if !stem.is_empty() {
            return stem;
        }
    }
    Path::new(&name)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .filter(|stem| !stem.is_empty())
        .unwrap_or(&name)
        .to_string()
}

fn file_name_or(path: &Path, fallback: &str) -> String {
    path.file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .unwrap_or(fallback)
        .to_string()
}

/// 在目录里找一个还没有被占用的压缩包路径，重名时加 ` (2)` 这类后缀。
pub fn unique_archive_dest(dir: &Path, stem: &str, ext: &str) -> PathBuf {
    let ext = ext.trim().trim_start_matches('.');
    let first = dir.join(format!("{stem}.{ext}"));
    if !fsops::path_exists(&first) {
        return first;
    }
    for index in 2..10_000 {
        let next = dir.join(format!("{stem} ({index}).{ext}"));
        if !fsops::path_exists(&next) {
            return next;
        }
    }
    dir.join(format!("{stem}.copy.{ext}"))
}

pub fn plan_compress(
    dir: &Path,
    files: &[PathBuf],
    format: CompressFormat,
) -> Result<PathBuf, String> {
    if files.is_empty() {
        return Err("没有要压缩的文件".to_string());
    }
    prepare_sources(files)?;
    let stem = default_archive_stem(files, dir);
    Ok(unique_archive_dest(dir, &stem, format.ext()))
}

pub fn compress_to_cancel(
    dest: &Path,
    files: &[PathBuf],
    format: CompressFormat,
    cancel: &AtomicBool,
) -> Result<(String, Vec<PathBuf>), String> {
    create_archive(dest, files, format, cancel)?;
    Ok((
        format!("已压缩为 {}", dest.display()),
        vec![dest.to_path_buf()],
    ))
}

pub fn create_archive(
    dest: &Path,
    files: &[PathBuf],
    format: CompressFormat,
    cancel: &AtomicBool,
) -> Result<(), String> {
    if files.is_empty() {
        return Err("没有要压缩的文件".to_string());
    }
    if let Some(parent) = dest.parent() {
        if !parent.as_os_str().is_empty() && !parent.is_dir() {
            return Err(format!("目标目录不存在：{}", parent.display()));
        }
    }
    match format {
        CompressFormat::Zip => create_zip(dest, files, cancel),
        CompressFormat::TarGz => create_tar_archive(dest, files, true, cancel),
    }
}

/// 保留给旧测试和只打 tar 的路径。
#[cfg(test)]
fn create_tar(dest: &Path, files: &[PathBuf]) -> Result<(), String> {
    create_tar_archive(dest, files, false, &AtomicBool::new(false))
}

pub fn extract_all_cancel(
    archives: &[PathBuf],
    cwd: &Path,
    cancel: &AtomicBool,
) -> Result<(String, Vec<PathBuf>), String> {
    if archives.is_empty() {
        return Err("没有要解压的压缩包".to_string());
    }
    if !cwd.is_dir() {
        return Err(format!("目标目录不存在：{}", cwd.display()));
    }
    for path in archives {
        let Some(kind) = kind_of(path) else {
            return Err(format!("选中的项目里有不能解压的文件：{}", path.display()));
        };
        if kind.needs_extract_tool() && find_extract_tool().is_none() {
            return Err(missing_extract_tool_message(kind));
        }
    }
    let mut created = Vec::new();
    for src in archives {
        check_cancel(cancel, "已取消解压")?;
        created.push(extract_one(src, cwd, cancel)?);
    }
    let message = if created.len() == 1 {
        format!("已解压到 {}", created[0].display())
    } else {
        format!("已解压 {} 个压缩包", created.len())
    };
    Ok((message, created))
}

pub fn extract_one(src: &Path, cwd: &Path, cancel: &AtomicBool) -> Result<PathBuf, String> {
    if !src.is_file() {
        return Err(format!("找不到压缩包 {}", src.display()));
    }
    if src.metadata().map(|meta| meta.len()).unwrap_or(0) == 0 {
        return Err(format!("压缩包是空文件：{}", src.display()));
    }
    let kind = kind_of(src).ok_or_else(|| format!("无法识别压缩包格式：{}", src.display()))?;
    let listing = list_archive(src, usize::MAX)?;
    if listing.names.is_empty() {
        return Err(format!("压缩包是空的：{}", src.display()));
    }
    for name in &listing.names {
        safe_join(cwd, name)?;
    }
    let planned = plan_extract_dir(cwd, src, &listing.names)?;
    match kind {
        ArchiveKind::Zip => extract_zip(src, &planned.dest, cancel)?,
        ArchiveKind::Tar | ArchiveKind::TarGz | ArchiveKind::TarXz | ArchiveKind::TarBz2 => {
            extract_tar(src, &planned.dest, cancel)?;
        }
        ArchiveKind::SevenZ | ArchiveKind::Rar => extract_with_tool(src, &planned.dest, cancel)?,
    }
    Ok(planned.select)
}

fn plan_extract_dir(cwd: &Path, archive: &Path, names: &[String]) -> Result<ExtractPlan, String> {
    let archive_name = archive
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| "压缩包名字无效".to_string())?;
    let stem = archive_stem(archive_name);
    if let Some(top) = single_top_dir(names) {
        let existing = cwd.join(&top);
        if !fsops::path_exists(&existing) {
            return Ok(ExtractPlan {
                dest: cwd.to_path_buf(),
                select: existing,
            });
        }
        let wrapper = unique_folder(cwd, &stem);
        fs::create_dir(&wrapper).map_err(|err| io_zh(err, &wrapper, "无法创建解压目录"))?;
        return Ok(ExtractPlan {
            select: wrapper.clone(),
            dest: wrapper,
        });
    }
    let wrapper = unique_folder(cwd, &stem);
    fs::create_dir(&wrapper).map_err(|err| io_zh(err, &wrapper, "无法创建解压目录"))?;
    Ok(ExtractPlan {
        select: wrapper.clone(),
        dest: wrapper,
    })
}

struct ExtractPlan {
    dest: PathBuf,
    select: PathBuf,
}

fn unique_folder(dir: &Path, stem: &str) -> PathBuf {
    fsops::unique_dest(dir, std::ffi::OsStr::new(stem), true)
}

/// 若压缩包只有一个顶层目录、没有顶层文件，返回那个目录名。
pub fn single_top_dir(names: &[String]) -> Option<String> {
    let mut tops = BTreeSet::new();
    let mut top_is_dir = false;
    let mut top_is_file = false;
    for name in names {
        let trimmed = name.trim_matches('/');
        if trimmed.is_empty() {
            continue;
        }
        let first = trimmed.split('/').next().unwrap_or(trimmed);
        if first.is_empty() || first == "." || first == ".." {
            continue;
        }
        tops.insert(first.to_string());
        if tops.len() > 1 {
            return None;
        }
        if trimmed.contains('/') || name.ends_with('/') {
            top_is_dir = true;
        } else {
            top_is_file = true;
        }
    }
    if top_is_dir && !top_is_file {
        tops.into_iter().next()
    } else {
        None
    }
}

pub fn list_archive(path: &Path, limit: usize) -> Result<Listing, String> {
    let kind = kind_of(path).ok_or_else(|| format!("无法识别压缩包格式：{}", path.display()))?;
    match kind {
        ArchiveKind::Zip => list_zip(path, limit),
        ArchiveKind::Tar | ArchiveKind::TarGz | ArchiveKind::TarXz | ArchiveKind::TarBz2 => {
            list_tar(path, limit)
        }
        ArchiveKind::SevenZ | ArchiveKind::Rar => list_with_tool(path, kind, limit),
    }
}

pub fn list_tar(path: &Path, limit: usize) -> Result<Listing, String> {
    let tar = tar_bin()?;
    let output = Command::new(tar)
        .arg("-tf")
        .arg(path)
        .output()
        .map_err(|err| format!("无法运行 tar：{err}"))?;
    if !output.status.success() {
        return Err(tar_fail("无法列出压缩包", &output.stderr));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    truncate_names(
        text.lines()
            .map(|line| line.trim_end().to_string())
            .filter(|line| !line.is_empty()),
        limit,
    )
}

fn list_zip(path: &Path, limit: usize) -> Result<Listing, String> {
    let file = File::open(path).map_err(|err| io_zh(err, path, "无法打开压缩包"))?;
    let mut archive =
        ZipArchive::new(file).map_err(|err| format!("压缩包已损坏或格式不正确：{err}"))?;
    let mut names = Vec::new();
    for index in 0..archive.len() {
        let entry = archive
            .by_index(index)
            .map_err(|err| format!("无法读取压缩包：{err}"))?;
        names.push(entry.name().to_string());
    }
    truncate_names(names, limit)
}

fn list_with_tool(path: &Path, kind: ArchiveKind, limit: usize) -> Result<Listing, String> {
    let tool = find_extract_tool().ok_or_else(|| missing_extract_tool_message(kind))?;
    let name = tool_name(&tool);
    let output = if name == "unar" {
        Command::new(&tool)
            .arg("-list")
            .arg(path)
            .output()
            .map_err(|err| format!("无法运行 unar：{err}"))?
    } else {
        Command::new(&tool)
            .arg("l")
            .arg("-ba")
            .arg("-slt")
            .arg("--")
            .arg(path)
            .output()
            .map_err(|err| format!("无法运行 {}：{err}", name))?
    };
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "无法列出压缩包 {}",
            err.trim().to_string().if_empty("压缩包已损坏或格式不正确")
        ));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let names: Vec<String> = if name == "unar" {
        parse_unar_list(&text)
    } else {
        parse_7z_slt(&text)
    };
    truncate_names(names, limit)
}

fn parse_7z_slt(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|line| line.strip_prefix("Path = "))
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(ToString::to_string)
        .collect()
}

fn parse_unar_list(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.ends_with(':') && !line.starts_with("Archive"))
        .map(ToString::to_string)
        .collect()
}

fn truncate_names(names: impl IntoIterator<Item = String>, limit: usize) -> Result<Listing, String> {
    let all: Vec<String> = names.into_iter().collect();
    let truncated = all.len() > limit;
    Ok(Listing {
        names: all.into_iter().take(limit).collect(),
        truncated,
    })
}

pub fn missing_extract_tool_message(kind: ArchiveKind) -> String {
    format!(
        "没有找到 7z 或 unar，无法解压 {}。请先安装 7zip（Arch/CachyOS 也可用 p7zip）或 unar",
        kind.label()
    )
}

fn find_extract_tool() -> Option<PathBuf> {
    find_tool(&["7z", "7zz", "7za", "unar"])
}

fn tar_bin() -> Result<PathBuf, String> {
    find_tool(&["tar"]).ok_or_else(|| "没有可用的 tar，请先安装 tar".to_string())
}

fn missing_tar(err: io::Error) -> String {
    if err.kind() == io::ErrorKind::NotFound {
        "没有可用的 tar，请先安装 tar".to_string()
    } else {
        format!("无法运行 tar：{err}")
    }
}

fn tar_fail(prefix: &str, stderr: &[u8]) -> String {
    let err = String::from_utf8_lossy(stderr);
    let detail = err.trim();
    if detail.is_empty() {
        format!("{prefix}：压缩包已损坏或格式不正确")
    } else {
        format!("{prefix} {detail}")
    }
}

fn tool_name(path: &Path) -> &str {
    path.file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("7z")
}

struct Source {
    parent: PathBuf,
    name: PathBuf,
    path: PathBuf,
}

fn prepare_sources(files: &[PathBuf]) -> Result<Vec<Source>, String> {
    let mut sources = Vec::new();
    let mut seen = BTreeSet::new();
    for path in files {
        if !fsops::path_exists(path) {
            return Err(format!("找不到 {}", path.display()));
        }
        let name = path
            .file_name()
            .ok_or_else(|| format!("路径无效：{}", path.display()))?;
        let key = name.to_os_string();
        if !seen.insert(key) {
            return Err(format!(
                "选中的项目有相同的名字（{}），无法打进同一个压缩包",
                name.to_string_lossy()
            ));
        }
        let parent = path.parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."));
        sources.push(Source {
            parent,
            name: PathBuf::from(name),
            path: path.to_path_buf(),
        });
    }
    Ok(sources)
}

fn create_zip(dest: &Path, files: &[PathBuf], cancel: &AtomicBool) -> Result<(), String> {
    let sources = prepare_sources(files)?;
    let tmp = partial_path(dest);
    let result = (|| {
        let file = File::create(&tmp).map_err(|err| io_zh(err, &tmp, "无法创建压缩包"))?;
        let mut zip = ZipWriter::new(file);
        for source in &sources {
            check_cancel(cancel, "已取消压缩")?;
            add_zip_path(&mut zip, &source.path, &source.name, cancel)?;
        }
        zip.finish()
            .map_err(|err| format!("无法完成压缩包：{err}"))?;
        Ok(())
    })();
    finish_temp(dest, &tmp, result, "已取消压缩", cancel)
}

fn add_zip_path(
    zip: &mut ZipWriter<File>,
    path: &Path,
    rel: &Path,
    cancel: &AtomicBool,
) -> Result<(), String> {
    check_cancel(cancel, "已取消压缩")?;
    let meta = fs::symlink_metadata(path).map_err(|err| io_zh(err, path, "无法读取"))?;
    let name = zip_entry_name(rel);
    if meta.file_type().is_symlink() {
        return Err(format!(
            "暂不把符号链接打进压缩包：{}",
            path.display()
        ));
    }
    let mode = unix_mode(&meta);
    if meta.is_dir() {
        let dir_name = if name.ends_with('/') {
            name.clone()
        } else {
            format!("{name}/")
        };
        zip.add_directory(&dir_name, zip_options(mode))
            .map_err(|err| format!("无法写入目录 {dir_name}：{err}"))?;
        let entries = fs::read_dir(path).map_err(|err| io_zh(err, path, "无法读取目录"))?;
        for entry in entries {
            let entry = entry.map_err(|err| format!("无法读取目录项：{err}"))?;
            add_zip_path(zip, &entry.path(), &rel.join(entry.file_name()), cancel)?;
        }
        return Ok(());
    }
    zip.start_file(&name, zip_options(mode))
        .map_err(|err| format!("无法写入 {name}：{err}"))?;
    let mut src = File::open(path).map_err(|err| io_zh(err, path, "无法读取"))?;
    io::copy(&mut src, zip).map_err(|err| format!("无法写入 {name}：{err}"))?;
    Ok(())
}

fn zip_options(mode: u32) -> SimpleFileOptions {
    SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .unix_permissions(mode)
}

fn unix_mode(meta: &fs::Metadata) -> u32 {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.permissions().mode() & 0o7777
    }
    #[cfg(not(unix))]
    {
        let _ = meta;
        0o644
    }
}

fn zip_entry_name(rel: &Path) -> String {
    let mut parts = Vec::new();
    for component in rel.components() {
        if let Component::Normal(part) = component {
            parts.push(part.to_string_lossy().into_owned());
        }
    }
    parts.join("/")
}

fn create_tar_archive(
    dest: &Path,
    files: &[PathBuf],
    gzip: bool,
    cancel: &AtomicBool,
) -> Result<(), String> {
    let sources = prepare_sources(files)?;
    let tar = tar_bin()?;
    let tmp = partial_path(dest);
    let result = (|| {
        check_cancel(cancel, "已取消压缩")?;
        let mut command = Command::new(&tar);
        command.arg(if gzip { "-czf" } else { "-cf" }).arg(&tmp);
        for source in &sources {
            let name = source.name.to_string_lossy();
            let stored = if name.starts_with('-') {
                format!("./{name}")
            } else {
                name.into_owned()
            };
            command.arg("-C").arg(&source.parent).arg(stored);
        }
        let output = command.output().map_err(missing_tar)?;
        if !output.status.success() {
            return Err(tar_fail("压缩失败", &output.stderr));
        }
        Ok(())
    })();
    finish_temp(dest, &tmp, result, "已取消压缩", cancel)
}

fn extract_zip(src: &Path, dest: &Path, cancel: &AtomicBool) -> Result<(), String> {
    let file = File::open(src).map_err(|err| io_zh(err, src, "无法打开压缩包"))?;
    let mut archive =
        ZipArchive::new(file).map_err(|err| format!("压缩包已损坏或格式不正确：{err}"))?;
    if !dest.is_dir() {
        fs::create_dir_all(dest).map_err(|err| io_zh(err, dest, "无法创建解压目录"))?;
    }
    for index in 0..archive.len() {
        check_cancel(cancel, "已取消解压")?;
        let mut entry = archive
            .by_index(index)
            .map_err(|err| format!("无法读取压缩包：{err}"))?;
        let Some(rel) = entry.enclosed_name() else {
            return Err(format!(
                "压缩包里有不安全的路径（{}），已取消解压",
                entry.name()
            ));
        };
        let out = dest.join(rel);
        safe_under(dest, &out)?;
        if entry.is_dir() || entry.name().ends_with('/') {
            fs::create_dir_all(&out).map_err(|err| io_zh(err, &out, "无法创建目录"))?;
            continue;
        }
        if let Some(parent) = out.parent() {
            fs::create_dir_all(parent).map_err(|err| io_zh(err, parent, "无法创建目录"))?;
        }
        let mut outfile = File::create(&out).map_err(|err| io_zh(err, &out, "无法写入"))?;
        io::copy(&mut entry, &mut outfile).map_err(|err| format!("无法解压到 {}：{err}", out.display()))?;
    }
    Ok(())
}

fn extract_tar(src: &Path, dest: &Path, cancel: &AtomicBool) -> Result<(), String> {
    check_cancel(cancel, "已取消解压")?;
    let tar = tar_bin()?;
    if !dest.is_dir() {
        fs::create_dir_all(dest).map_err(|err| io_zh(err, dest, "无法创建解压目录"))?;
    }
    let output = Command::new(tar)
        .arg("-xf")
        .arg(src)
        .arg("-C")
        .arg(dest)
        .output()
        .map_err(missing_tar)?;
    if !output.status.success() {
        return Err(tar_fail("解压失败", &output.stderr));
    }
    Ok(())
}

fn extract_with_tool(src: &Path, dest: &Path, cancel: &AtomicBool) -> Result<(), String> {
    check_cancel(cancel, "已取消解压")?;
    let kind = kind_of(src).unwrap_or(ArchiveKind::SevenZ);
    let tool = find_extract_tool().ok_or_else(|| missing_extract_tool_message(kind))?;
    if !dest.is_dir() {
        fs::create_dir_all(dest).map_err(|err| io_zh(err, dest, "无法创建解压目录"))?;
    }
    let name = tool_name(&tool);
    let output = if name == "unar" {
        Command::new(&tool)
            .arg("-output-directory")
            .arg(dest)
            .arg("-no-directory")
            .arg("-force-overwrite")
            .arg(src)
            .output()
            .map_err(|err| format!("无法运行 unar：{err}"))?
    } else {
        Command::new(&tool)
            .arg("x")
            .arg(format!("-o{}", dest.display()))
            .arg("-y")
            .arg("--")
            .arg(src)
            .output()
            .map_err(|err| format!("无法运行 {name}：{err}"))?
    };
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        let detail = err.trim();
        if detail.is_empty() {
            return Err("解压失败：压缩包已损坏或格式不正确".to_string());
        }
        return Err(format!("解压失败 {detail}"));
    }
    Ok(())
}

/// 把条目路径限制在 `base` 下，拒绝绝对路径和 `..`。
pub fn safe_join(base: &Path, name: &str) -> Result<PathBuf, String> {
    let normalized = name.replace('\\', "/");
    if normalized.starts_with('/')
        || normalized.starts_with("~/")
        || Path::new(&normalized).is_absolute()
    {
        return Err(format!("压缩包里有不安全的路径（{name}），已取消解压"));
    }
    let trimmed = normalized.trim_matches('/');
    if trimmed.is_empty() {
        return Ok(base.to_path_buf());
    }
    let path = Path::new(trimmed);
    if path.components().any(|component| {
        matches!(
            component,
            Component::ParentDir | Component::Prefix(_) | Component::RootDir
        )
    }) {
        return Err(format!("压缩包里有不安全的路径（{name}），已取消解压"));
    }
    Ok(base.join(path))
}

fn safe_under(base: &Path, out: &Path) -> Result<(), String> {
    let base = fs::canonicalize(base).unwrap_or_else(|_| base.to_path_buf());
    // 目标可能还不存在，检查父目录。
    let check = if out.exists() {
        fs::canonicalize(out).unwrap_or_else(|_| out.to_path_buf())
    } else if let Some(parent) = out.parent() {
        let parent = fs::canonicalize(parent).unwrap_or_else(|_| parent.to_path_buf());
        parent.join(out.file_name().unwrap_or_default())
    } else {
        out.to_path_buf()
    };
    if check == base || check.starts_with(&base) {
        Ok(())
    } else {
        Err(format!(
            "压缩包里有不安全的路径（{}），已取消解压",
            out.display()
        ))
    }
}

fn partial_path(dest: &Path) -> PathBuf {
    let name = dest
        .file_name()
        .map(|name| format!("{}.partial", name.to_string_lossy()))
        .unwrap_or_else(|| "archive.partial".to_string());
    match dest.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.join(name),
        _ => PathBuf::from(name),
    }
}

fn finish_temp(
    dest: &Path,
    tmp: &Path,
    result: Result<(), String>,
    cancel_msg: &str,
    cancel: &AtomicBool,
) -> Result<(), String> {
    if result.is_err() || cancel.load(Ordering::Relaxed) {
        let _ = fs::remove_file(tmp);
    }
    if let Err(err) = result {
        return Err(err);
    }
    if cancel.load(Ordering::Relaxed) {
        return Err(cancel_msg.to_string());
    }
    fs::rename(tmp, dest).map_err(|err| {
        let _ = fs::remove_file(tmp);
        io_zh(err, dest, "无法写出压缩包")
    })?;
    Ok(())
}

fn check_cancel(cancel: &AtomicBool, message: &str) -> Result<(), String> {
    if cancel.load(Ordering::Relaxed) {
        Err(message.to_string())
    } else {
        Ok(())
    }
}

fn io_zh(err: io::Error, path: &Path, verb: &str) -> String {
    match err.kind() {
        io::ErrorKind::PermissionDenied => {
            format!("没有权限访问 {}：{err}", path.display())
        }
        io::ErrorKind::NotFound => format!("找不到 {}：{err}", path.display()),
        _ => format!("{verb} {}：{err}", path.display()),
    }
}

trait IfEmpty {
    fn if_empty(self, fallback: &str) -> String;
}

impl IfEmpty for String {
    fn if_empty(self, fallback: &str) -> String {
        if self.is_empty() {
            fallback.to_string()
        } else {
            self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn scratch(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "folio-archive-{name}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&path).unwrap();
        path
    }

    fn cleanup(dir: PathBuf) {
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn kind_from_name_recognizes_compound_extensions() {
        assert_eq!(kind_from_name("a.ZIP"), Some(ArchiveKind::Zip));
        assert_eq!(kind_from_name("a.tar"), Some(ArchiveKind::Tar));
        assert_eq!(kind_from_name("a.tar.gz"), Some(ArchiveKind::TarGz));
        assert_eq!(kind_from_name("a.tgz"), Some(ArchiveKind::TarGz));
        assert_eq!(kind_from_name("a.tar.xz"), Some(ArchiveKind::TarXz));
        assert_eq!(kind_from_name("a.TXZ"), Some(ArchiveKind::TarXz));
        assert_eq!(kind_from_name("a.tar.bz2"), Some(ArchiveKind::TarBz2));
        assert_eq!(kind_from_name("a.tbz2"), Some(ArchiveKind::TarBz2));
        assert_eq!(kind_from_name("a.7z"), Some(ArchiveKind::SevenZ));
        assert_eq!(kind_from_name("a.rar"), Some(ArchiveKind::Rar));
        assert_eq!(kind_from_name("a.gz"), None);
        assert_eq!(kind_from_name("a.xz"), None);
        assert_eq!(kind_from_name("notes.txt"), None);
        assert_eq!(kind_from_name("archive.tar.gz.bak"), None);
        assert_eq!(kind_of(Path::new("/tmp/相册.TAR.GZ")), Some(ArchiveKind::TarGz));
    }

    #[test]
    fn archive_stem_strips_compound_suffixes() {
        assert_eq!(archive_stem("相册.zip"), "相册");
        assert_eq!(archive_stem("相册.tar.gz"), "相册");
        assert_eq!(archive_stem("pack.tgz"), "pack");
        assert_eq!(archive_stem("pack.TAR.BZ2"), "pack");
        assert_eq!(archive_stem("file.7z"), "file");
        assert_eq!(archive_stem(".zip"), ".zip");
    }

    #[test]
    fn default_names_follow_selection_and_avoid_clobber() {
        let dir = scratch("names");
        let file = dir.join("报告.pdf");
        fs::write(&file, b"pdf").unwrap();
        let folder = dir.join("相册");
        fs::create_dir(&folder).unwrap();
        assert_eq!(default_archive_stem(&[file.clone()], &dir), "报告");
        assert_eq!(default_archive_stem(&[folder.clone()], &dir), "相册");
        assert_eq!(
            default_archive_stem(&[file.clone(), folder.clone()], &dir),
            dir.file_name().unwrap().to_str().unwrap()
        );
        assert_eq!(default_archive_stem(&[], Path::new("/")), "所选项目");
        assert_eq!(
            unique_archive_dest(&dir, "报告", "zip"),
            dir.join("报告.zip")
        );
        fs::write(dir.join("报告.zip"), b"x").unwrap();
        assert_eq!(
            unique_archive_dest(&dir, "报告", "zip"),
            dir.join("报告 (2).zip")
        );
        fs::write(dir.join("相册.tar.gz"), b"x").unwrap();
        assert_eq!(
            unique_archive_dest(&dir, "相册", "tar.gz"),
            dir.join("相册 (2).tar.gz")
        );
        let planned = plan_compress(&dir, &[file], CompressFormat::Zip).unwrap();
        assert_eq!(planned, dir.join("报告 (2).zip"));
        cleanup(dir);
    }

    #[test]
    fn single_top_dir_detects_wrapper_and_mixed_roots() {
        assert_eq!(
            single_top_dir(&["相册/".into(), "相册/a.txt".into()]),
            Some("相册".into())
        );
        assert_eq!(
            single_top_dir(&["相册/a.txt".into(), "相册/b/c.txt".into()]),
            Some("相册".into())
        );
        assert_eq!(single_top_dir(&["a.txt".into(), "b.txt".into()]), None);
        assert_eq!(single_top_dir(&["相册/a.txt".into(), "其他.txt".into()]), None);
        assert_eq!(single_top_dir(&["readme.txt".into()]), None);
    }

    #[test]
    fn safe_join_rejects_parent_and_absolute_paths() {
        let base = Path::new("/tmp/out");
        assert!(safe_join(base, "../secret").is_err());
        assert!(safe_join(base, "/etc/passwd").is_err());
        assert!(safe_join(base, "foo/../../etc/passwd").is_err());
        assert_eq!(safe_join(base, "a/b.txt").unwrap(), PathBuf::from("/tmp/out/a/b.txt"));
        assert_eq!(safe_join(base, "a\\b.txt").unwrap(), PathBuf::from("/tmp/out/a/b.txt"));
        let err = safe_join(base, "../x").unwrap_err();
        assert!(err.contains("不安全"));
    }

    #[test]
    fn missing_tool_message_is_chinese_and_names_packages() {
        let message = missing_extract_tool_message(ArchiveKind::SevenZ);
        assert!(message.contains("7z 或 unar"));
        assert!(message.contains("7zip"));
        assert!(message.contains("p7zip"));
        assert!(message.contains("unar"));
        assert!(message.contains("7z"));
        let rar = missing_extract_tool_message(ArchiveKind::Rar);
        assert!(rar.contains("无法解压 rar"), "{rar}");
    }

    #[test]
    fn zip_roundtrip_file_folder_and_chinese_name() {
        let dir = scratch("zip-round");
        let file = dir.join("空文件.txt");
        fs::write(&file, b"").unwrap();
        let notes = dir.join("说明.txt");
        fs::write(&notes, "你好 Folio").unwrap();
        let folder = dir.join("子目录");
        fs::create_dir(&folder).unwrap();
        fs::write(folder.join("里面.txt"), "inside").unwrap();
        let dest = plan_compress(
            &dir,
            &[file.clone(), notes.clone(), folder.clone()],
            CompressFormat::Zip,
        )
        .unwrap();
        assert_eq!(dest, dir.join(format!("{}.zip", dir.file_name().unwrap().to_string_lossy())));
        compress_to_cancel(&dest, &[file, notes, folder], CompressFormat::Zip, &AtomicBool::new(false)).unwrap();
        assert!(dest.is_file());
        let listing = list_archive(&dest, LIST_LIMIT).unwrap();
        assert!(listing.names.iter().any(|name| name.contains("说明.txt")));
        assert!(listing.names.iter().any(|name| name.contains("空文件.txt")));
        assert!(listing.names.iter().any(|name| name.contains("子目录")));
        let out = dir.join("extracted");
        fs::create_dir(&out).unwrap();
        let selected = extract_one(&dest, &out, &AtomicBool::new(false)).unwrap();
        assert_eq!(selected, out.join(archive_stem(&dest.file_name().unwrap().to_string_lossy())));
        assert_eq!(fs::read_to_string(selected.join("说明.txt")).unwrap(), "你好 Folio");
        assert_eq!(fs::read_to_string(selected.join("空文件.txt")).unwrap(), "");
        assert_eq!(fs::read_to_string(selected.join("子目录/里面.txt")).unwrap(), "inside");
        cleanup(dir);
    }

    #[test]
    fn zip_single_folder_extracts_without_extra_nesting() {
        let dir = scratch("zip-folder");
        let folder = dir.join("相册");
        fs::create_dir(&folder).unwrap();
        fs::write(folder.join("p.txt"), "pic").unwrap();
        let dest = plan_compress(&dir, &[folder.clone()], CompressFormat::Zip).unwrap();
        assert_eq!(dest, dir.join("相册.zip"));
        compress_to_cancel(&dest, &[folder], CompressFormat::Zip, &AtomicBool::new(false)).unwrap();
        // 原文件夹还在当前目录时会改用「相册 (2)」，所以解到空目录里验证不会多套一层。
        let out = dir.join("out");
        fs::create_dir(&out).unwrap();
        let selected = extract_one(&dest, &out, &AtomicBool::new(false)).unwrap();
        assert_eq!(selected, out.join("相册"));
        assert_eq!(fs::read_to_string(out.join("相册/p.txt")).unwrap(), "pic");
        assert!(!out.join("相册/相册").exists());
        cleanup(dir);
    }

    #[test]
    fn extract_uses_unique_folder_when_top_dir_already_exists() {
        let dir = scratch("zip-conflict");
        let folder = dir.join("相册");
        fs::create_dir(&folder).unwrap();
        fs::write(folder.join("p.txt"), "pic").unwrap();
        let dest = plan_compress(&dir, &[folder.clone()], CompressFormat::Zip).unwrap();
        compress_to_cancel(&dest, &[folder], CompressFormat::Zip, &AtomicBool::new(false)).unwrap();
        fs::write(dir.join("相册/keep.txt"), "keep").unwrap();
        let selected = extract_one(&dest, &dir, &AtomicBool::new(false)).unwrap();
        assert_eq!(selected, dir.join("相册 (2)"));
        assert_eq!(fs::read_to_string(selected.join("相册/p.txt")).unwrap(), "pic");
        assert_eq!(fs::read_to_string(dir.join("相册/keep.txt")).unwrap(), "keep");
        cleanup(dir);
    }

    #[cfg(unix)]
    #[test]
    fn tar_gz_roundtrip_and_listing_limit() {
        let dir = scratch("targz");
        let a = dir.join("a.txt");
        let b = dir.join("b.txt");
        fs::write(&a, "a").unwrap();
        fs::write(&b, "b").unwrap();
        let packed = dir.join("pack.tar.gz");
        create_archive(&packed, &[a, b], CompressFormat::TarGz, &AtomicBool::new(false)).unwrap();
        let listing = list_archive(&packed, 1).unwrap();
        assert_eq!(listing.names.len(), 1);
        assert!(listing.truncated);
        assert!(listing.names[0].ends_with("a.txt") || listing.names[0].ends_with("b.txt"));
        let full = list_archive(&packed, LIST_LIMIT).unwrap();
        assert!(!full.truncated);
        assert_eq!(full.names.len(), 2);
        assert!(!listing_changes_directory());
        let out = extract_one(&packed, &dir, &AtomicBool::new(false)).unwrap();
        assert_eq!(out, dir.join("pack"));
        assert_eq!(fs::read_to_string(out.join("a.txt")).unwrap(), "a");
        assert_eq!(fs::read_to_string(out.join("b.txt")).unwrap(), "b");
        cleanup(dir);
    }

    #[cfg(unix)]
    #[test]
    fn archive_listing_stops_at_the_limit_and_is_not_a_directory_change() {
        let dir = scratch("tar-plain");
        let a = dir.join("a.txt");
        let b = dir.join("b.txt");
        fs::write(&a, "a").unwrap();
        fs::write(&b, "b").unwrap();
        let packed = dir.join("pack.tar");
        create_tar(&packed, &[a, b]).unwrap();
        let listing = list_tar(&packed, 1).unwrap();
        assert_eq!(listing.names.len(), 1);
        assert!(listing.truncated);
        assert!(listing.names[0].ends_with("a.txt") || listing.names[0].ends_with("b.txt"));
        let full = list_tar(&packed, LIST_LIMIT).unwrap();
        assert!(!full.truncated);
        assert_eq!(full.names.len(), 2);
        assert!(!listing_changes_directory());
        cleanup(dir);
    }

    #[test]
    fn corrupt_and_empty_archives_report_chinese_errors() {
        let dir = scratch("bad");
        let empty = dir.join("empty.zip");
        fs::write(&empty, b"").unwrap();
        let err = extract_one(&empty, &dir, &AtomicBool::new(false)).unwrap_err();
        assert!(err.contains("空"), "{err}");
        let garbage = dir.join("坏的.zip");
        fs::write(&garbage, b"not a zip").unwrap();
        let err = extract_one(&garbage, &dir, &AtomicBool::new(false)).unwrap_err();
        assert!(err.contains("损坏") || err.contains("不正确"), "{err}");
        let missing = dir.join("没有.zip");
        let err = extract_one(&missing, &dir, &AtomicBool::new(false)).unwrap_err();
        assert!(err.contains("找不到"), "{err}");
        cleanup(dir);
    }

    #[test]
    fn sevenz_without_tool_or_unreadable_archive_is_explicit() {
        let dir = scratch("sevenz");
        let fake = dir.join("pack.7z");
        fs::write(&fake, b"not-7z").unwrap();
        if find_extract_tool().is_none() {
            let err = extract_all_cancel(&[fake], &dir, &AtomicBool::new(false)).unwrap_err();
            assert!(err.contains("7z 或 unar"), "{err}");
            assert!(err.contains("7zip") || err.contains("p7zip"), "{err}");
        } else {
            let err = extract_all_cancel(&[fake], &dir, &AtomicBool::new(false)).unwrap_err();
            assert!(!err.is_empty(), "{err}");
            assert!(
                err.contains("损坏") || err.contains("不正确") || err.contains("失败") || err.contains("无法"),
                "{err}"
            );
        }
        cleanup(dir);
    }

    #[test]
    fn duplicate_names_and_missing_sources_are_rejected() {
        let dir = scratch("dup");
        let other = scratch("dup-other");
        fs::write(dir.join("a.txt"), "1").unwrap();
        fs::write(other.join("a.txt"), "2").unwrap();
        let err = plan_compress(
            &dir,
            &[dir.join("a.txt"), other.join("a.txt")],
            CompressFormat::Zip,
        )
        .unwrap_err();
        assert!(err.contains("相同的名字"), "{err}");
        let err = plan_compress(&dir, &[dir.join("没有这个.txt")], CompressFormat::Zip).unwrap_err();
        assert!(err.contains("找不到"), "{err}");
        let err = compress_to_cancel(&dir.join("x.zip"), &[], CompressFormat::Zip, &AtomicBool::new(false)).unwrap_err();
        assert!(err.contains("没有要压缩"), "{err}");
        cleanup(dir);
        cleanup(other);
    }

    #[cfg(unix)]
    #[test]
    fn tar_extract_rejects_parent_paths() {
        let dir = scratch("evil-tar");
        let src = dir.join("ok.txt");
        fs::write(&src, "x").unwrap();
        let evil = dir.join("evil.tar");
        let status = Command::new("tar")
            .arg("-cf")
            .arg(&evil)
            .arg("-C")
            .arg(&dir)
            .arg("--transform")
            .arg("s,ok.txt,../escaped.txt,")
            .arg("ok.txt")
            .status()
            .unwrap();
        assert!(status.success());
        let listing = list_tar(&evil, LIST_LIMIT).unwrap();
        assert!(
            listing.names.iter().any(|name| name.contains("..")),
            "{listing:?}"
        );
        let err = extract_one(&evil, &dir, &AtomicBool::new(false)).unwrap_err();
        assert!(err.contains("不安全"), "{err}");
        assert!(!dir.join("escaped.txt").exists());
        cleanup(dir);
    }

    #[test]
    fn cancelled_compress_leaves_no_partial_file() {
        let dir = scratch("cancel");
        let file = dir.join("a.txt");
        fs::write(&file, "a").unwrap();
        let dest = dir.join("a.zip");
        let cancel = AtomicBool::new(true);
        let err = compress_to_cancel(&dest, &[file], CompressFormat::Zip, &cancel).unwrap_err();
        assert!(err.contains("取消"), "{err}");
        assert!(!dest.exists());
        let leftovers: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| name.contains("partial") || name.ends_with(".zip"))
            .collect();
        assert!(leftovers.is_empty(), "{leftovers:?}");
        cleanup(dir);
    }
}
