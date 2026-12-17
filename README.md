# Folio

<p align="center">
  <img src="assets/folio.png" width="96" alt="Folio 图标">
</p>

<h1 align="center">Folio</h1>

<p align="center">
  用 Rust + egui 写的双栏文件管理器，中文界面，操作习惯参考 OneCommander。<br>
  支持 Linux（X11）与 Windows。
</p>

<p align="center">
  <img alt="版本" src="https://img.shields.io/badge/version-0.1.x-blue">
  <img alt="Rust" src="https://img.shields.io/badge/rust-2021-orange">
  <img alt="平台" src="https://img.shields.io/badge/platform-Linux%20%7C%20Windows-lightgrey">
</p>

![Folio 主界面](docs/screenshots/main.png)

> Folio 与 OneCommander 没有任何从属关系，只是在交互上借鉴了它的思路。

## 特性

**浏览**

- 左右双栏，每栏独立标签页；标签可拖动、起别名，`Ctrl+Shift+T` 恢复关闭的标签
- 面包屑路径栏，每层目录都能点，`›` 下拉直接跳到同级目录；点空白处或 `Ctrl+L` 编辑路径，带自动补全
- 四种视图：列表、缩略图网格、Miller 分栏、仅名称；还可以另存自定义列视图
- 直接打字即时筛选；`Ctrl+F` 递归搜索（支持 `*` `?` 通配符，可取消）
- 空格快速预览文本、图片和 PDF，可浮动或停靠在右侧
- `F2` 重命名

**仿 OneCommander 的布局**

- 每栏顶部一条分栏条：从根到当前目录每级一列，列头是目录名，点目录直接跳
- 工具栏放进每一栏；列表上方显示项目汇总；列表背景有淡淡的当前目录名水印
- 默认列含「距今」彩色标签；状态栏有设置、快捷键、侧栏、搜索、预览、新窗口等图标
- 以上每一项都能在设置里关掉

**文件操作**

- 复制、剪切、粘贴与系统剪贴板互通（Linux：X11 `text/uri-list`；Windows：`CF_HDROP`，可与资源管理器互通）
- 可把文件拖出到微信、钉钉等程序发送（Linux：XDND；Windows：OLE DoDragDrop + CF_HDROP，复制效果）
- 分栏打开时，右键可将选中项「复制到另一侧」或「移动到另一侧」
- 跨盘移动失败或取消时保留源文件；任务列表与有限撤销
- 批量改名、模板新建、右键压缩（ZIP / tar.gz）与解压缩、压缩包只读浏览、图片格式转换、符号链接
- 回收站删除、复制路径、用其他应用打开、在终端打开（Windows：Windows Terminal / PowerShell / cmd）

**侧栏与工作区**

- 位置、驱动器（Windows 为盘符）、收藏分组、历史记录
- 局域网发现（Linux：mDNS + 子网扫描；Windows 上子网扫描暂不可用）
- 安全弹出可移动卷；工作区保存与恢复多组标签

## 下载

可以在 [Releases](https://github.com/makeup1122/folio/releases) 下载已经编译好的版本，不需要自己安装 Rust：

| 平台 | 文件 | 内容 |
| --- | --- | --- |
| Linux x86_64 | `folio-linux-x86_64.tar.gz` | `folio`、`folio.desktop`、`folio.png` |
| Windows x86_64 | `folio-windows-x86_64.zip` | `folio.exe`、`folio.png` |

每个 Release 还附带 `SHA256SUMS.txt`，可用于校验下载文件。

Linux 包在 Ubuntu 22.04 上构建，需要 glibc 2.35 或更新的系统（例如 Ubuntu 22.04+、Debian 12+）。解压后运行 `./folio`；要出现在应用菜单里，可把 `folio` 放到 `~/.local/bin/`，把 `folio.desktop` 放到 `~/.local/share/applications/`，把 `folio.png` 放到 `~/.local/share/icons/`。

## 构建与安装

需要较新的 Rust 工具链（建议 1.95+，本仓库在 1.100 上验证过）。

### Linux

需要 X11 桌面。中文界面依赖系统 CJK 字体：Debian/Mint 用 `fonts-noto-cjk`，Arch/CachyOS 用 `noto-fonts-cjk`。

```bash
git clone https://github.com/makeup1122/folio.git
cd folio
cargo test
cargo build --release
install -Dm755 target/release/folio ~/.local/bin/folio
```

可选：把 `folio.desktop` 复制到 `~/.local/share/applications/`（按需修改 `Exec` / `Icon`）。

可选外部工具：`pdftoppm` / `pdftotext`、`avahi-browse`、`udisksctl`、`tar`（tar.gz）。

### Windows

建议安装 MinGW（例如 `scoop install mingw`）并使用 `x86_64-pc-windows-gnu` 工具链；若本机已有完整 MSVC 链接器，也可用 `x86_64-pc-windows-msvc`。中文界面会尝试加载微软雅黑、宋体等系统字体。

```powershell
git clone https://github.com/makeup1122/folio.git
cd folio
rustup default 1.100.1-x86_64-pc-windows-gnu   # 示例
cargo test
cargo build --release
```

生成的可执行文件在 `target/release/folio.exe`（若设置了 `CARGO_TARGET_DIR` 则在对应目录）。

`tar.gz` 压缩/解压依赖系统里的 `tar`（Windows 10+ 通常自带）；`7z` / `rar` 需要已安装对应工具。

### 发布新版本（维护者）

推送 `v` 开头的标签后，GitHub Actions（`.github/workflows/release.yml`）会分别在 Linux 和 Windows 上构建，并创建或更新同名 Release、上传上面的文件：

```bash
git tag v0.1.2
git push origin v0.1.2
```

程序显示的版本号是 `0.1.<提交数>`，与标签没有自动关联。建议先用 `cargo run --release -- --version` 看一下当前显示的版本，再按它打标签，例如显示 `0.1.2` 时打 `v0.1.2`。标签名带 `-`（如 `v0.2.0-beta.1`）时会标记为预发布。

也可以在 Actions 页面手动运行 Release 工作流：默认只生成构建产物，不创建 Release；勾选 publish 并填写已存在的标签，才会发布到该标签的 Release。

## 配置

会话保存在：

- Linux：`~/.config/folio/session.json`
- Windows：`%APPDATA%\folio\session.json`

多个窗口同时运行时会合并保存，不会互相覆盖。

## 常用快捷键

| 键 | 作用 |
| --- | --- |
| `Enter` / `Ctrl+Enter` | 打开 / 在另一栏打开 |
| `Backspace`、`Alt+↑` | 上级目录 |
| `Alt+←` / `Alt+→` | 后退 / 前进 |
| `Ctrl+L` | 编辑路径 |
| `Ctrl+T` / `Ctrl+W` | 新标签 / 关闭标签 |
| `F6` | 切换左右栏 |
| `F2` | 重命名 |
| `F4` | 在当前目录打开终端 |
| `F8` / `F9` | 单双栏切换 / 收起侧栏 |
| `Space` | 预览 |
| `Ctrl+F` | 递归搜索 |
| `Delete` / `Shift+Delete` | 移到回收站 / 永久删除 |
| `Alt+C` / `Alt+M` | 复制 / 移动到另一侧 |
| `F1` | 查看全部快捷键 |

## 版本号

版本号由 `build.rs` 在构建时从 git 生成：`0.1.<提交数>`，括号里是短哈希。

## 文档

- [设计说明](docs/design.md)：已经定下并实现的设计与已知限制
- [功能对标清单](docs/onecommander-feature-checklist.md)：逐项对照 OneCommander 的完成情况
- [开发说明](DEVELOPMENT.md)：本地构建、测试与贡献时的约定

## 不做的事

模糊搜索、双目录同步、内容对比、重复文件查找、内置 FTP/SFTP、全文搜索、任意撤销、用 JSON 编辑主题。详见设计说明。
