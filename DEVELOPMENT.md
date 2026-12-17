# Folio 开发说明

## 环境

- Rust 工具链（建议 1.95+）
- Linux：X11 桌面；Windows：MinGW（`windows-gnu`）或 MSVC 链接器
- 中文字体：Linux 需系统 CJK 字体；Windows 使用系统自带的微软雅黑 / 宋体等

## 常用命令

```bash
cargo test
cargo build --release
```

Linux 上可将发布二进制安装到 `~/.local/bin/folio`。Windows 上直接运行 `target/release/folio.exe`。

## 平台相关

- Linux：eframe 开启 `x11`；剪贴板与拖出走 X11（`x11clip` / `dragout`）
- Windows：eframe 用 glow 原生后端；剪贴板走 CF_HDROP（winclip）；对外拖放走 OLE DoDragDrop（windrag）
- 会话路径：`dirs::config_dir()/folio/session.json`

## 文档

功能取舍与已知限制见 `docs/design.md`；与 OneCommander 的对照见 `docs/onecommander-feature-checklist.md`。

版本号由 `build.rs` 从 git 提交数生成，格式 `0.1.<count>`。
