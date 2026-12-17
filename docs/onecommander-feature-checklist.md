# OneCommander 详细功能清单与 Linux 实现参考

整理日期：2026-10-24。目标：为 Folio 后续开发提供可追踪的功能基线和拆分依据。

## 1. 范围、证据和使用方法

本清单覆盖官网首页、下载、定价、Pro 功能、支持入口、V4 公测介绍、V3 官方更新记录，以及在线帮助目录中的全部章节。功能用中文重新归纳；官方手册正文、截图和主题资源不复制到仓库。社区帖子、Discord、视频、安装包内部设置及未公开实现不在本次核验范围，因此“全部内容”指公开官网和官方手册可读取的内容，不表示已运行软件验证每个开关。

当前基线：

- **V3 稳定版**：下载页列出 `3.108.0.0`，日期为 `2026-09-26`；更新记录的 `3.108.0` 日期却是 `2026-03-06`，官网自身不一致，不能将其中一个当作确定发布日期。
- **V4 公测版**：公测页列出 `0.0.77.0`，仍在快速变化；V3 是官网推荐的日常生产使用版本。V4 条目单列，不默认视为 V3 已具备。
- **手册**：主要描述 V3，并明确可能包含旧界面和旧行为。与较新的更新记录冲突时，优先采用更新记录，并保留差异。
- **授权**：Windows 原版家庭非商业使用免费；商业使用需要 Pro，即使只用基础功能。这里的功能优先级与 Linux 产品是否收费无关。

证据标签：**V3**＝官方手册描述的能力；**Pro**＝官网明确列为 Pro 的选项；**V4**＝公测页明确新增或重做；**待核验**＝功能存在但细节或当前状态不足；**建议**＝本文提出的 Linux 要求，不冒充原版事实。

优先级为本文建议：**P0** 日常文件管理及数据安全基础；**P1** OneCommander 特色与主要体验；**P2** 进阶生产力；**P3** 可选集成。表中编号是需求索引，不是当前 Folio 已实现状态。表格末列的 Linux 内容均为设计建议。

主要入口：[首页](https://onecommander.com/)、[下载](https://onecommander.com/download)、[Pro 功能](https://onecommander.com/pro-features)、[定价](https://onecommander.com/pricing)、[V4 公测](https://onecommander.com/beta)、[更新记录](https://onecommander.com/releasenotes.txt)、[官方手册](https://onecommander.com/help2/)。

## 2. 窗口、布局和工作区

依据：[布局](https://onecommander.com/help2/BrowsersandLayouts.html)、[窗口](https://onecommander.com/help2/Windows.html)、[主界面](https://onecommander.com/help2/MainWindow.html)、[分隔条](https://onecommander.com/help2/Resizingpanesandbrowsers.html)。

| ID | 原版功能及行为 | 状态 | Linux 对应与优先级 |
| --- | --- | --- | --- |
| WIN-01 | 单窗口可同时显示两个独立浏览器，每个浏览器有自己的目录和标签 | V3 | P0：左右栏状态独立 |
| WIN-02 | Standard：左右双浏览器，每栏上方导航、下方当前目录 | V3 | P1：支持导航区域显隐 |
| WIN-03 | Columns：浏览器上下排列，当前目录位于 Miller 列最右侧 | V3 | P1：独立布局模式 |
| WIN-04 | Classic：单浏览器，大文件列表，右侧预览 | V3 | P1：单栏布局 |
| WIN-05 | 拖动浏览器及内部区域分隔条改变尺寸 | V3 | P0：分隔比例持久化 |
| WIN-06 | 分隔条按钮将区域收起或恢复；双栏可折为单栏 | V3 | P1：恢复收起前状态 |
| WIN-07 | 窗口过窄时自动收起浏览器，变宽时恢复 | V3 | P1：设定最小可用宽度 |
| WIN-08 | 创建多个窗口，各自具有布局；窗口之间共享收藏 | V3 | P2：共享配置并协调写入 |
| WIN-09 | 命名窗口保存标签、布局、屏幕位置，之后按名称打开 | V3 | P2：保存工作区 |
| WIN-10 | 未命名临时窗口不保存布局和标签 | V3 | P2：明确临时会话语义 |
| WIN-11 | 切换布局保留浏览内容；未命名窗口切换单双栏存在保存限制 | V3 | P1：明确哪些状态保留 |
| WIN-12 | 拖出标签或收藏创建窗口 | V3 | P2：跨窗口拖动 |
| WIN-13 | 窗口丢失到断开的显示器时，可重置到主屏中央 | V3 | P1：校验恢复后的可见区域 |
| WIN-14 | 状态通知短暂显示，并可打开近期通知列表 | V3 | P1：集中展示失败、进度和诊断 |

## 3. 路径导航、Miller Columns 和历史

依据：[导航列](https://onecommander.com/help2/FolderColumnsandNavigationPane.html)、[路径编辑](https://onecommander.com/help2/PathEditDropdown.html)、[列设置](https://onecommander.com/help2/Columns.html)。

| ID | 原版功能及行为 | 状态 | Linux 对应与优先级 |
| --- | --- | --- | --- |
| NAV-01 | 面包屑和 Miller 导航列之间切换 | V3 | P1：同一路径的两种呈现 |
| NAV-02 | 每层祖先目录占一列，单击目录在右侧展开下一层 | V3 | P1：深层目录的核心导航 |
| NAV-03 | 打开新的深层目录时左侧祖先列自动压缩 | V3 | P1：为当前目录留足空间 |
| NAV-04 | 悬停压缩列时展开，离开后收起；可禁用 | V3 | P1：减少误触，支持静态列 |
| NAV-05 | 配置列宽、对齐、悬停延迟、展开速度及新列动画 | V3 | P2：设置合理默认值 |
| NAV-06 | 点击祖先列标题或上级按钮返回上级 | V3 | P0：返回时定位刚离开的目录 |
| NAV-07 | 用左右方向键在祖先列间移动，右方向键进入当前目录 | V3 | P1：定义网格与文本输入焦点例外 |
| NAV-08 | 后退、前进；每标签保留自己的访问历史 | V3 | P0：独立历史栈 |
| NAV-09 | 鼠标第 4/5 键后退、前进 | V3 | P1：与常见浏览器一致 |
| NAV-10 | 编辑完整路径并回车跳转；路径自动补全 | V3 | P0：支持 `/`、`~`；补全异步执行 |
| NAV-11 | 路径下拉可查找收藏、近期标签；显示剪贴板路径 | V3 | P1：统一跳转入口 |
| NAV-12 | 路径下拉显示祖先目录及当前标签历史 | V3 | P1：保留来源与顺序 |
| NAV-13 | 路径复制有引号、正斜线、双反斜线、长路径和 8.3 等格式 | V3；默认格式设置部分 Pro | P1：保留普通路径、URI、Shell 转义格式；Windows 格式可选 |
| NAV-14 | 路径菜单提供“粘贴并打开” | V3 | P1：校验路径并报告错误 |
| NAV-15 | 导航列或当前目录支持直接键入过滤 | V3 | P1：过滤状态归属于对应区域 |

## 4. 标签页

依据：[标签](https://onecommander.com/help2/Tabs.html)、[其他设置](https://onecommander.com/help2/Other.html)。

| ID | 原版功能及行为 | 状态 | Linux 对应与优先级 |
| --- | --- | --- | --- |
| TAB-01 | 每浏览器多标签；新建默认克隆当前标签，也可指定固定目录 | V3 | P0：不共享可变历史对象 |
| TAB-02 | 新标签插入当前位置后或标签末尾 | V3 | P1：用户可选 |
| TAB-03 | 中键目录、收藏或祖先列目录，在新标签打开 | V3 | P1：统一入口行为 |
| TAB-04 | 文件夹菜单可在当前栏、另一栏的新标签或新窗口打开 | V3 | P0：显式选择目标 |
| TAB-05 | Ctrl+W、中键、关闭按钮关闭标签 | V3 | P0：明确最后一标签策略 |
| TAB-06 | 恢复误关标签 | V3；快捷键文档冲突 | P1：恢复路径、历史和选择 |
| TAB-07 | 关闭其他标签、关闭超过 24 小时未使用的陈旧标签 | V3 | P2：菜单动作可预期 |
| TAB-08 | 拖动重排标签；在两个浏览器间移动 | V3 | P1：保留完整标签状态 |
| TAB-09 | 拖到另一浏览器的“+”复制标签；菜单也可复制 | V3 | P1：区分移动和复制 |
| TAB-10 | 为标签设别名，显示目录名或完整路径 | V3 | P1：别名不改变目录名称 |
| TAB-11 | 大量标签自动变窄，悬停提示完整路径 | V3 | P1：关闭目标仍可识别 |
| TAB-12 | 标签接受文件拖入，复制或移动到该标签目录 | V3 | P1：显示目标及操作 |
| TAB-13 | 非活动标签主要保存路径、滚动、选择、历史，激活时重新列目录 | V3 | P1：控制大量标签的内存 |
| TAB-14 | 标签滚轮切换；单栏关闭最后标签可关闭窗口 | V3，更新记录 | P2：作为可选交互 |
| TAB-15 | 锁定标签不受支持 | V3 明确限制 | P3：如开发则作为新增能力 |

## 5. 侧栏、收藏、驱动器和历史

依据：[侧栏](https://onecommander.com/help2/Sidebar.html)、[收藏](https://onecommander.com/help2/Favorites.html)、[驱动器列](https://onecommander.com/help2/DrivesColumn.html)、[网络驱动器](https://onecommander.com/help2/NetworkDrives.html)。

| ID | 原版功能及行为 | 状态 | Linux 对应与优先级 |
| --- | --- | --- | --- |
| SIDE-01 | 侧栏折叠、展开；分组可收起 | V3 | P1：记住显示状态 |
| SIDE-02 | 显示已连接、本地及映射驱动器 | V3 | P0：显示文件系统、挂载点、可移动设备 |
| SIDE-03 | 驱动器显示容量信息，可弹出移动设备 | V3 | P1：挂载状态与安全卸载 |
| SIDE-04 | 收藏分组数量可扩展；新建、命名、移动、删除分组 | V3 | P1：结构化收藏 |
| SIDE-05 | 添加当前目录；拖入分组标题可创建收藏 | V3 | P1：区别拖入收藏条目的搬运行为 |
| SIDE-06 | 拖动排序收藏、跨组移动 | V3 | P1：持久化排序 |
| SIDE-07 | 收藏别名、移除收藏，均不改变真实文件 | V3 | P0：明确删除对象 |
| SIDE-08 | 单击在活动栏打开；悬停 1/2 按钮指定浏览器 | V3 | P1：快捷定向打开 |
| SIDE-09 | 收藏支持新标签、另一栏标签；也是复制移动目标 | V3 | P1：统一路径目标模型 |
| SIDE-10 | 默认用户目录收藏可重建；回收站入口有保留机制 | V3 | P1：XDG 用户目录与回收站 |
| SIDE-11 | 全局最近访问历史跨窗口和标签；重复目录移到顶部 | V3 | P1：可配置上限、清理记录 |
| SIDE-12 | 网络计算机发现：系统发现或子网 IP 扫描 | V3 | P3：独立网络发现任务，允许取消 |
| SIDE-13 | 网络路径直接访问、映射驱动器、系统凭证登录 | V3 | P2：挂载层及系统密钥环；不沿用盘符模型 |
| SIDE-14 | 已挂载第三方远端或加密容器可按普通文件系统浏览 | V3，兼容性依赖挂载实现 | P2：对变更监听失败提供手动刷新 |

## 6. 文件视图、动态列、排序和筛选

依据：[文件夹面板](https://onecommander.com/help2/FolderPane.html)、[文件视图](https://onecommander.com/help2/FileViews.html)、[视图编辑器](https://onecommander.com/help2/FileViewDesignerEditor.html)、[视图设置](https://onecommander.com/help2/View.html)、[通用设置](https://onecommander.com/help2/General.html)。

| ID | 原版功能及行为 | 状态 | Linux 对应与优先级 |
| --- | --- | --- | --- |
| VIEW-01 | 默认详细视图：名称、元数据、年龄、修改时间、属性、大小 | V3 | P0：基础列；P1：扩展列 |
| VIEW-02 | Name Only 仅名称视图 | V3 | P1：长名称浏览 |
| VIEW-03 | PowerShell 风格视图改变列顺序 | V3 | P2：通过自定义视图提供 |
| VIEW-04 | 缩略图网格；Ctrl+滚轮调整缩略图大小 | V3 | P1：可取消的缩略图加载 |
| VIEW-05 | Thumbs+Details 缩略图加元数据/摘要 | V3 | P1：媒体目录浏览 |
| VIEW-06 | Adaptive 自适应行高：图片缩略图、文本摘要、普通条目单行 | V3 | P2：异步加载后保持滚动锚点 |
| VIEW-07 | 目录记忆视图；子目录继承父目录视图，允许覆盖 | V3 | P1：明确继承和重置规则 |
| VIEW-08 | 自动识别适合缩略图详情的目录 | V3 | P2：不覆盖用户已指定视图 |
| VIEW-09 | 排序方向、目录置顶、目录始终按名称排序 | V3 | P0：逐目录记忆 |
| VIEW-10 | 按名称、类型、日期、大小等属性排序；网格有独立排序菜单 | V3 | P0：稳定排序及未知值处理 |
| VIEW-11 | F7 隐藏其他列，临时腾出长文件名空间 | V3 | P1：可逆切换 |
| VIEW-12 | 列随可用宽度及移除优先级自动隐藏，名称获得剩余空间 | V3 | P1：动态列核心机制 |
| VIEW-13 | 视图编辑器调整列顺序、对齐、宽度、最小宽度、隐藏顺序 | V3 | P2：配置约束验证 |
| VIEW-14 | 编辑器加载真实目录数据预览，可载入、保存、另存或临时应用 | V3 | P2：自定义视图与内置视图分开 |
| VIEW-15 | 缩略图网格不能在该视图编辑器中编辑 | V3 限制 | P2：另设网格配置 |
| VIEW-16 | 文件“年龄”以冷暖色表示距最后修改的时间 | V3 | P1：与文件体积颜色分开建模 |
| VIEW-17 | 文件大小有视觉配色；更新记录提及 GB 级大小跟随强调色 | V3；具体映射待核验 | P1：不可将 Folio 的对数冷暖映射写成原版算法 |
| VIEW-18 | 可配置字体大小、行间距、年龄颜色及动画速度 | V3；改字体为 Pro | P1：高 DPI 与可读性 |
| VIEW-19 | 显示/隐藏隐藏项、系统项及临时文件 | V3；部分过滤规则 Pro | P0：Linux 点文件；P2：可配置排除规则 |
| VIEW-20 | 直接键入快速筛选：单字符匹配开头，多字符匹配包含 | V3 | P1：与递归搜索分开 |
| VIEW-21 | 以 `.pdf` 等扩展名文本筛选；Esc 或清除按钮恢复 | V3 | P0：空格默认用于预览，需处理输入冲突 |
| VIEW-22 | 像素平滑滚动或按行滚动；高分辨率触摸板选项 | V3 | P1：适配不同输入设备 |
| VIEW-23 | 指定目录中的 cover/folder/front/background/poster.jpg 可成为背景 | V3 | P2：按需加载，避免额外扫描 |
| VIEW-24 | 可显示快捷视图切换按钮，空间不足时隐藏 | V3 | P2：提供菜单兜底 |

## 7. 选择、打开和基础文件操作

依据：[选择与打开](https://onecommander.com/help2/Selectingandopeningfilesandfolde.html)、[基础操作](https://onecommander.com/help2/Basicfolderandfileoperations.html)、[模板](https://onecommander.com/help2/NewFileTemplates.html)、[快捷键](https://onecommander.com/help2/Shortcutkeys.html)。

| ID | 原版功能及行为 | 状态 | Linux 对应与优先级 |
| --- | --- | --- | --- |
| FILE-01 | 单击选择，Ctrl 多选，Shift 范围选择，Ctrl+A 全选 | V3 | P0：排序和刷新后保持合理选择 |
| FILE-02 | 中键拖出选择矩形，不需先寻找空白区域 | V3 | P1：可配置以免与桌面中键行为冲突 |
| FILE-03 | Ctrl+方向键移动焦点，Ctrl+Space 切换选择；Ctrl+Shift 扩选 | V3 | P1：区分焦点与选择 |
| FILE-04 | 双击或 Enter 打开；单击打开可配置 | V3 | P0：默认应用打开 |
| FILE-05 | 多选后 Enter 打开多个文件 | V3 | P1：大量打开前提示 |
| FILE-06 | Open With 选择应用；Windows 可执行文件可提权或带参数运行 | V3 | P1：应用选择；P3：参数启动，Linux 权限另设计 |
| FILE-07 | 新建目录；可创建后进入或把已选文件移入 | V3 | P0：新建；P1：组合动作 |
| FILE-08 | 重命名；慢速二次点击触发可配置 | V3 | P0：扩展名、冲突与权限错误 |
| FILE-09 | 重命名时 Tab 确认并进入下一条，F2 切换名称/扩展名选择 | V3，更新记录 | P1：连续整理工作流 |
| FILE-10 | 多选 F2 打开 File Automator | V3，更新记录 | P2：进入批处理预览 |
| FILE-11 | Ctrl+D 复制单文件；多文件可复制后原地粘贴 | V3 | P0：明确副本命名规则 |
| FILE-12 | 系统文件剪贴板复制、剪切、粘贴 | V3 | P0：与桌面文件管理器互通 |
| FILE-13 | Alt+C / Alt+M 复制/移动到另一浏览器 | V3 | P0：目标路径可见 |
| FILE-14 | 删除到回收站 | V3 | P0：Freedesktop Trash 语义 |
| FILE-15 | 永久删除快捷键在旧手册标为未实现 | 待核验 | P0 建议：确认、逐项结果；不能宣称原版完整支持 |
| FILE-16 | 属性查看；系统完整右键菜单 | V3 | P0：大小、时间、类型、权限；P1：桌面动作 |
| FILE-17 | 创建快捷方式；粘贴为快捷方式 | V3，更新记录 | P2：区分 `.desktop` 启动器和符号链接 |
| FILE-18 | 创建符号链接、硬链接 | Pro | P1：链接本体操作、跨设备硬链接报错 |
| FILE-19 | 打开链接目标；中键在新标签打开目标，文件目标则定位文件 | V3，更新记录 | P1：断链有明确提示 |
| FILE-20 | 自定义文件模板为真实文件副本，保留预填内容 | V3 | P1：模板目录与真实文件隔离 |
| FILE-21 | 从选中文件创建模板；多个同类型模板并存；编辑模板目录 | V3 | P1：可命名、排序 |
| FILE-22 | 模板弹窗输入文件名，创建或创建并用默认应用打开 | V3 | P1：不能覆盖已有文件而不提示 |

## 8. 拖放、剪贴板和任务系统

依据：[拖放](https://onecommander.com/help2/DragDrop.html)、[剪贴板](https://onecommander.com/help2/Clipboard.html)、[视频下载](https://onecommander.com/help2/Downloadanywebsitevideoasafile.html)、[更新记录](https://onecommander.com/releasenotes.txt)。

| ID | 原版功能及行为 | 状态 | Linux 对应与优先级 |
| --- | --- | --- | --- |
| IO-01 | 默认拖动始终移动；Ctrl 拖动复制，不依赖是否跨盘 | V3 | P0：操作类型始终可见 |
| IO-02 | 可切换到 Explorer 风格：同盘移动、跨盘复制 | V3 | P2：与 Linux 桌面习惯比较后定默认值 |
| IO-03 | Alt 拖动显示额外操作菜单；不支持右键拖动 | V3 | P1：可选复制、移动、链接等 |
| IO-04 | 拖入目录行、另一栏、收藏、路径段、标签作为目标 | V3 | P1：统一验证目标路径 |
| IO-05 | 与外部应用交换真实文件 | V3；特殊虚拟对象有限制 | P0：系统 URI 拖放；X11/Wayland 分别验证 |
| IO-06 | 拖动显示复制/移动颜色提示；边缘自动滚动 | V3 | P1：自动滚动速度可控 |
| IO-07 | 文件拖到配置过的脚本或可执行类型，作为输入运行 | V3，更新记录；类型配置可能 Pro | P3：显式显示执行意图 |
| IO-08 | 剪贴板文本粘贴为带时间戳的 txt 文件 | V3 | P2：提示内容类型与目标 |
| IO-09 | 位图粘贴为 png；更新记录包含透明图像支持 | V3 | P2：保留透明度 |
| IO-10 | URL 粘贴可保存为文本、网址链接文件或下载文件 | V3 | P2：仅公共链接，无浏览器会话权限 |
| IO-11 | 从剪贴板路径新开标签；复制文件路径和当前目录路径 | V3 | P1：支持多路径及 URI |
| IO-12 | 视频 URL 通过外部 yt-dlp 下载；可附说明和字幕文本 | V3，外部依赖 | P3：可配置依赖，任务可取消 |
| IO-13 | 自定义网站视频/音频下载命令 | Pro | P3：独立扩展命令 |
| IO-14 | 文件操作后端可选择 Windows Shell、Taskmaster 或 TeraCopy | V3，更新记录 | P1：Linux 使用自己的任务引擎，后端接口可扩展 |
| IO-15 | Taskmaster 任务详情、冲突策略预设、成功后自动关闭 | V3，更新记录 | P1：任务面板及逐项失败结果 |
| IO-16 | Taskmaster 对支持且未覆盖文件的操作提供撤销 | V3，更新记录 | P1：限制可撤销范围，不承诺任意恢复 |
| IO-17 | Taskmaster 可保留原文件时间 | V3，更新记录 | P1：区分修改时间和平台不可移植的创建时间 |
| IO-18 | 最近目标列表，可清理 | V3，更新记录 | P2：与访问历史分开 |

## 9. 预览、缩略图和元数据

依据：[预览](https://onecommander.com/help2/Preview.html)、[详情面板](https://onecommander.com/help2/DetailsPane.html)、[预览设置](https://onecommander.com/help2/Preview1.html)、[文件夹面板](https://onecommander.com/help2/FolderPane.html)。

| ID | 原版功能及行为 | 状态 | Linux 对应与优先级 |
| --- | --- | --- | --- |
| PRE-01 | 主窗口内嵌预览，以及 Space 打开的独立预览窗口 | V3 | P1：共享加载器，独立窗口状态 |
| PRE-02 | Space 开关预览，Esc 关闭，上下键切换前后文件 | V3 | P1：按当前排序导航 |
| PRE-03 | 根据类型选择查看方式，可手动切换内置查看模式 | V3 | P2：失败时回退图标和属性 |
| PRE-04 | 可选外部 QuickLook / Seer，独立于内嵌预览 | V3，外部依赖 | P3：Linux 外部预览器命令接口 |
| PRE-05 | 图片滚轮围绕鼠标缩放、拖动平移；插值可配置 | V3 | P1：大图解码限制 |
| PRE-06 | 纯文本预览可滚动、选择、复制，不是文本编辑器 | V3 | P1：编码识别及截断提示 |
| PRE-07 | PDF 翻页，适合整页或页宽 | V3 | P1：异步渲染，不阻止移动/删除 |
| PRE-08 | 内置音视频播放；独立预览窗口可设自动播放 | V3 | P2：播放器后端与预览生命周期 |
| PRE-09 | 视频左右键按时间或时长比例跳转 | V3 | P2：可配置步长 |
| PRE-10 | 视频逐帧前进/后退，依赖编解码器；滚轮缩放 | V3 | P2：明确不支持时的反馈 |
| PRE-11 | 带 GPS 的照片提供地图定位按钮 | V3 | P2：外部浏览器打开坐标 |
| PRE-12 | 地图提供商可选 | Pro | P2：可配置 URL 模板 |
| PRE-13 | Word/Excel 预览仅独立窗口、依赖系统组件；Store 版有限制 | V3 | P2：Linux 另选转换或渲染后端，不能直接复用 COM |
| PRE-14 | 图片分辨率、文档页数、音频作者等可显示在条目旁 | V3 | P1：可扩展类型元数据接口 |
| PRE-15 | 详情面板展示属性和元数据，预览与属性区域比例可调 | V3 | P1：展示完整名称与后台计算状态 |
| PRE-16 | PDF 页数/书签、音乐流派/码率、邮件收件人/附件信息 | V3，更新记录 | P2：按格式增量实现 |
| PRE-17 | Adaptive / Thumbs+Details 内嵌文本摘要 | V3 | P2：文本长度和行数受控 |
| PRE-18 | 配置摘要扩展名、摘要行数、缩略图排除扩展名和预览关联类型 | Pro | P2：可调整内容探测策略 |
| PRE-19 | 缩略图依赖系统处理器及图像/视频编解码器 | V3 | P1：Linux 使用可替换后端，不承诺所有扩展名 |
| PRE-20 | 自定义文件图标、文件夹图标及文件夹缩略图样式 | V3；样式选项部分 Pro | P2：兼容图标主题并支持用户覆盖 |
| PRE-21 | 手动重生成缩略图，缓存随替换文件更新 | V3，更新记录 | P1：避免过期图像 |
| PRE-22 | 压缩包预览可列出前 200 项，与进入压缩包浏览不同 | V3，更新记录 | P2：只读预览并显示截断 |

## 10. 搜索、颜色标签、笔记和自动整理

依据：[搜索](https://onecommander.com/help2/Searchingfilesfolders.html)、[文件夹面板](https://onecommander.com/help2/FolderPane.html)、[File Automator](https://onecommander.com/help2/FileAutomator.html)、[首页](https://onecommander.com/)、[更新记录](https://onecommander.com/releasenotes.txt)。

| ID | 原版功能及行为 | 状态 | Linux 对应与优先级 |
| --- | --- | --- | --- |
| FIND-01 | F3 / Ctrl+F 递归搜索当前目录及子目录，亦可从卷根开始 | V3 | P1：异步遍历、可取消 |
| FIND-02 | 文件/目录名称匹配，支持 `*`、`?` 通配符 | V3 | P1：写明大小写与隐藏目录规则 |
| FIND-03 | 从搜索结果在主窗口定位文件；支持多个结果打开 | V3 | P1：定位后选中目标 |
| FIND-04 | 为文件分配颜色标签，并按标签排序 | V3 | P2：标签与年龄色、体积色相互独立 |
| FIND-05 | 搜索窗口的 Tag 页按颜色找出已标记文件 | V3 | P2：路径改名/移动后维护索引 |
| FIND-06 | 快速标签弹窗及数字选色 | V3，更新记录 | P2：快捷键可配置 |
| NOTE-01 | 当前目录创建多条笔记/待办，列表最多展示四行 | V3 | P2：文件随目录一起迁移 |
| NOTE-02 | `.2do` 文本文件，双击编辑，预览看全文 | V3 | P2：决定是否兼容该格式 |
| NOTE-03 | 勾选完成切换成 `.2dx`，正常删除操作可删除待办 | V3 | P2：格式与状态转换规范 |
| AUTO-01 | File Automator 批量重命名，支持正则规则 | V3 | P2：先展示旧名/新名及冲突 |
| AUTO-02 | 简单命名规则含时间变量，更新记录提及 `$s` 秒 | V3；规则全集待核验 | P2：规则语法独立记录 |
| AUTO-03 | 批量图片格式转换、缩放 | V3 | P2：输出目录、质量及覆盖规则 |
| AUTO-04 | 批量对文件执行自定义脚本 | Pro | P3：逐文件结果、退出状态 |
| AUTO-05 | 手册对 Automator 参数说明很少，无法确认所有规则、格式和撤销能力 | 待核验 | P2：实现前补充交互核验，避免臆造 |

搜索边界：官方手册明确未实现模糊搜索；即时搜索、日期区间搜索仅列为未来计划。没有足够证据将全文内容搜索、重复文件检测、校验和对比或目录同步列为已实现功能。

## 11. 外部工具、脚本、压缩包和平台集成

依据：[首页](https://onecommander.com/)、[Pro 功能](https://onecommander.com/pro-features)、[压缩包](https://onecommander.com/help2/Archives.html)、[手机](https://onecommander.com/help2/Phonestorage.html)、[高级设置](https://onecommander.com/help2/Advanced.html)、[更新记录](https://onecommander.com/releasenotes.txt)。

| ID | 原版功能及行为 | 状态 | Linux 对应与优先级 |
| --- | --- | --- | --- |
| EXT-01 | Scripts 菜单对已选文件或当前目录运行 PowerShell、Batch、Python 等 | V3 | P2：Shell/Python/任意命令执行器 |
| EXT-02 | 脚本菜单支持文件夹组织、图标、分隔符和排序 | V3，更新记录 | P2：用户脚本目录 |
| EXT-03 | 脚本可获取选中文件、非活动浏览器选择、设置和脚本目录等上下文 | V3；变量细节需核验 | P2：定义稳定变量或结构化输入 |
| EXT-04 | 脚本执行器通过 ScriptExecutors.json 等配置 | V3，更新记录 | P2：参数必须按数组传递，避免路径注入 |
| EXT-05 | Scripts 菜单超过 8 项 | Pro | P2：Linux 不必保留商业数量限制 |
| EXT-06 | 当前目录打开终端，终端及参数可配置 | Pro | P0：桌面默认终端及工作目录 |
| EXT-07 | Windows Shell 上下文菜单扩展；可排除部分条目 | V3；排除为 Pro | P2：桌面应用动作与自定义动作 |
| EXT-08 | Dialog Connector 协助打开/保存对话框切换路径，含最近路径与窗口跟随 | V3，更新记录；兼容性需核验 | P3：优先研究 Portal，不能假设可控制所有应用对话框 |
| EXT-09 | 默认文件管理器注册与 Win+E 接管 | V3；默认管理器为实验性 | P2：`inode/directory` MIME 关联和 `.desktop` |
| EXT-10 | 支持 WSL 相关路径/启动；云盘同步状态图标 | V3，更新记录 | P3：挂载点、云提供商元数据；不移植 Windows 专属实现 |
| EXT-11 | Android Phone Link 目录作为普通目录浏览，依赖 Windows 同步 | V3 | P3：另评估桌面手机集成 |
| EXT-12 | USB MTP 不原生支持；手机可借助外部挂载方式 | V3 限制 | P3：若加入 MTP，标为 Linux 新增能力 |
| EXT-13 | FTP/SFTP 非内置协议，需外部挂载成文件系统 | V3 限制 | P2：先支持已挂载路径；原生协议另立需求 |
| EXT-14 | 支持内置压缩；旧手册也描述解压 | V3；存在版本冲突 | P2：具体格式和参数需实测 |
| EXT-15 | 3.103 起移除内置解压，3.104 继续提示该变更 | V3 更新记录 | P2：稳定版清单不得把解压视为当前可用 |
| EXT-16 | 不把压缩包当虚拟目录进入浏览 | V3 明确限制 | P3：若实现虚拟浏览则独立扩展 |

## 12. 外观、输入和可定制性

依据：[主题](https://onecommander.com/help2/Themes.html)、[创建主题](https://onecommander.com/help2/Creatingthemes.html)、[主题设置](https://onecommander.com/help2/Theme.html)、[窗口设置](https://onecommander.com/help2/Window.html)、[快捷键](https://onecommander.com/help2/Shortcutkeys.html)。

| ID | 原版功能及行为 | 状态 | Linux 对应与优先级 |
| --- | --- | --- | --- |
| UI-01 | 多套内置明暗主题，独立于系统或跟随系统切换 | V3 | P1：监听桌面颜色偏好 |
| UI-02 | 强调色、选择色、悬停色；部分主题固定强调色 | V3 | P1：语义色与主题色分开 |
| UI-03 | 自定义 XAML 主题，可调整颜色、边框、边距等公开样式 | V3 | P2：Linux 使用自身主题格式，不兼容 WPF 即可 |
| UI-04 | 文件/文件夹/菜单图标包可自定义 | V3 | P2：自定义资源优先级 |
| UI-05 | 字体选择、默认视图、大小格式、文件夹缩略图风格 | Pro | P1：中文字体、KiB/KB 等规则明确 |
| UI-06 | 细滚动条或较宽滚动条、全局动画设置 | V3 | P1：兼顾可访问性 |
| UI-07 | 快捷键编辑器，可调整导航与通知等动作按键 | V3 | P1：检测冲突并可恢复默认 |
| UI-08 | 多语言翻译，更新记录包含捷克语、德语、波兰语等 | V3；语言全集待核验 | P1：中文先行，文案可翻译 |
| UI-09 | 高 DPI 推荐，自定义渲染及图形加速 | 官网 | P1：缩放、混合 DPI、多屏验证 |
| UI-10 | 默认无广告、无用户跟踪；文件操作在本地完成 | 官网产品声明 | P1 建议：本地优先，联网动作明确 |

## 13. 设置、生命周期、命令行、性能和分发

依据：[设置](https://onecommander.com/help2/Settings.html)、[迁移](https://onecommander.com/help2/Migratingsettings.html)、[启动关闭](https://onecommander.com/help2/Startingclosing.html)、[命令行](https://onecommander.com/help2/StartingfromCommandline.html)、[内存](https://onecommander.com/help2/Memorymanagement.html)、[更新](https://onecommander.com/help2/Updating.html)、[下载](https://onecommander.com/download)。

| ID | 原版功能及行为 | 状态 | Linux 对应与优先级 |
| --- | --- | --- | --- |
| SYS-01 | 持久化全局设置、标签、收藏、历史、视图与窗口状态 | V3 | P0：配置与会话、缓存分别存放 |
| SYS-02 | 设置保存生成备份，损坏后自动恢复；另存之前版本 | V3 | P0：原子写入与迁移版本号 |
| SYS-03 | 机器相关状态与可迁移设置分开；支持手工迁移主题、模板、脚本 | V3 | P1：导入导出及无效路径处理 |
| SYS-04 | 配置不能放云同步目录，不能多机直接共用 | V3 限制 | P1 建议：导出而非直接共享活跃数据库 |
| SYS-05 | 启动恢复标签或打开指定默认目录 | V3 | P0：会话恢复策略 |
| SYS-06 | 关闭窗口可继续后台驻留，托盘重新唤起；也可完全退出 | V3 | P2：区分关闭窗口与停止任务 |
| SYS-07 | 自启动、全局唤起快捷键、屏幕下半部停靠式窗口 | V3 | P3：按桌面环境能力启用 |
| SYS-08 | 虚拟桌面间选择把窗口移来或切换过去 | V3 | P3：X11/Wayland 能力有别 |
| SYS-09 | 以管理员或其他用户重新启动 | V3；其他用户为 Pro | P3：避免整个 GUI 长期 root，按操作授权 |
| SYS-10 | CLI 打开路径、当前标签/新标签、另一浏览器、命名窗口 | V3 | P1：设计原生 CLI 参数 |
| SYS-11 | CLI 重置窗口位置、后台无窗口启动 | V3 | P2：可脚本化 |
| SYS-12 | CLI `-b1/-b2` 可与 `-newtab` 组合定向浏览器 | V3，更新记录 | P1：以接口测试固定语义 |
| SYS-13 | 文件变化自动监听刷新；手动 F5 / Ctrl+R 兜底 | V3 | P0：监听失效和事件风暴处理 |
| SYS-14 | 图标、缩略图、属性、目录大小缓存 | 官网及手册 | P1：缓存失效、容量与清理策略 |
| SYS-15 | 切换目录释放列表与预览资源，非活动标签不保留完整缩略图列表 | V3 | P1：资源取消及生命周期 |
| SYS-16 | Unicode 与 Windows 超长路径支持 | 官网 | P0 建议：Linux 非 UTF-8 路径也不能损坏 |
| SYS-17 | 更新通知、稳定/Version ahead 通道、一键更新 | V3 | P2：Linux 交给包管理器或独立更新机制 |
| SYS-18 | 安装版、便携版、Store、Winget、Scoop 分发 | 官网 | P2：Linux 打包策略另定，不能照搬 Windows 渠道 |
| SYS-19 | 设置位置、程序位置、帮助和支持入口 | V3 | P1：诊断和用户自助 |
| SYS-20 | 关于页显示版本与许可；Pro 激活和企业/教育授权 | 官网 | P3：Linux 产品许可方案另定 |

## 14. V4 公测版增量（与 V3 分开排期）

本节仅摘要公测页中的增量方向，细粒度参数和稳定性需在固定版本上复验。依据：[V4 官方介绍](https://onecommander.com/beta)。

| ID | 公测页确认的变化 | Linux 规划参考 |
| --- | --- | --- |
| V4-01 | 重写渲染/数据管线，提高目录加载与滚动响应 | P1：目录扫描与 UI 解耦 |
| V4-02 | FFmpeg 视频预览，扩展图像缩略图格式与高清支持 | P2：可替换解码后端 |
| V4-03 | 独立目录大小数据库，缓存后可按目录大小排序 | P1：后台计算和持久索引 |
| V4-04 | Taskmaster 默认处理复制移动，改进进度/ETA及撤销历史 | P1：任务引擎与操作日志 |
| V4-05 | 重做拖放，增强外部应用及虚拟对象兼容和视觉反馈 | P1：制定跨应用测试矩阵 |
| V4-06 | 新主题、窗口效果、可定制工具栏/菜单/图标/视图 | P2：提供用户扩展资源 |
| V4-07 | 恢复完整多窗口会话，扩展命名/临时窗口及虚拟桌面行为 | P2：会话结构支持多窗口 |
| V4-08 | 扩展元数据、云和挂载存储处理 | P2：后端能力探测 |
| V4-09 | 回收站菜单恢复操作；重新提供解压 | P1/P2：分别实现与验证 |
| V4-10 | 设置搜索、过滤及非模态设置窗口 | P2：即时试用设置 |
| V4-11 | 扩展 CLI，含多路径和从 CLI 修改设置 | P2：稳定命令协议 |
| V4-12 | .NET 10、x64/ARM64 构建方向 | Linux 使用既有技术栈；ARM64 另行验证 |

注意：V4 页既介绍 ARM 原生支持，又说明 ARM64 下载接近正式版时提供；不能据此断言 ARM64 包已可下载。公测当前仅便携包、没有受支持的 V3 配置迁移路径，可能重置配置，自动更新被强制开启。这些是原版公测运维状态，不是 Linux 产品必须复制的规则。

## 15. Pro 边界汇总

依据：[官方 Pro 功能列表](https://onecommander.com/pro-features)。原版明确列为 Pro 的项目包括：商业使用权；字体、大小显示格式、默认视图、文件夹缩略图风格；当前目录终端；照片地图提供商；缩略图排除；摘要扩展名与行数；隐藏名称/前缀/扩展名；屏蔽 Shell 菜单项；Outlook 拖入邮件命名；Automator 自定义脚本；超过 8 个菜单脚本；符号/硬链接；修改网站音视频下载命令；预览关联类型。

以上用于理解产品分层，不是 Folio 的收费要求。原版许可不适用于 Linux 软件，也不意味着其实现代码或视觉资源可以直接移植。

## 16. 重要差异、缺口及未证实能力

| 项目 | 可确认结论 | 开发前动作 |
| --- | --- | --- |
| 文件年龄色 vs 大小色 | 年龄冷暖色有明确手册定义；大小也有颜色，但没有查到完整映射公式 | 两种视觉编码独立，记录 Folio 自己的算法 |
| 目录大小排序 | V3 手册明确不支持；V4 数据库缓存后支持 | 标注版本差异，不套用旧限制到 V4 |
| 解压 | 手册旧描述支持；V3 3.103 移除；V4 恢复 | 对固定版本实测格式和错误处理 |
| 永久删除 | 手册快捷键表仍标未实现 | 不将常见文件管理器行为自动归给 OneCommander |
| 恢复标签快捷键 | Tabs 章节为 Ctrl+Shift+T；旧快捷键表却将其写为剪贴板路径新标签；Clipboard 写 Ctrl+Shift+Alt+T | 优先参考功能专章，最终用实际版本确认 |
| 全局唤起快捷键 | 不同手册页出现 Win+Alt+E / O，文本自相矛盾 | Linux 重新分配并允许编辑 |
| 搜索 | 名称递归、通配符和颜色标签已确认；模糊搜索未支持 | 全文、日期范围、索引搜索另立需求 |
| 文件标签存储 | 路径变化后标签维护可从更新记录确认；确切存储格式和跨机语义不足 | 选择路径数据库/xattr及失效策略 |
| 操作任务 | Taskmaster 详情、冲突和有限撤销有证据 | 暂停/断点续传/崩溃恢复不能视为已确认能力 |
| Automator | 重命名、正则、图片转换和缩放、脚本有证据 | 规则顺序、格式全集、EXIF 模板、预览/撤销细节均待核验 |
| 协议与手机 | 无内置 FTP/SFTP/MTP；依赖挂载或 Windows Phone Link | Linux 接入层独立设计 |
| 压缩包 | 列表预览不等于可进入压缩包编辑 | 虚拟文件系统作为独立扩展 |
| 稳定版与公测版 | 不同代际、不同文档更新时间 | 后续每项需求记录目标代际 |

未找到足够官方证据的能力：双目录同步、内容差异比较、重复文件识别、内置 FTP/SFTP 客户端、完整文件内容索引、任意操作撤销、所有格式预览、任意中断后的复制续传。它们可以成为 Linux 新增需求，但不列为原版已实现功能。

## 17. 面向 Linux 的开发约束与验收建议

**本节全部是建议，不是原版功能声明。**

| 领域 | 需要定义的行为 | 最小验收场景 |
| --- | --- | --- |
| 路径与编码 | 区分显示文本和原始路径；大小写敏感；保留非 UTF-8 名称 | 中文、emoji、换行、无效 UTF-8、很长目录链可操作 |
| 链接 | 默认复制链接本体；目录大小遍历不盲目跟随链接 | 断链、循环链接、跨挂载目录不死循环 |
| 复制移动 | 同文件系统原子改名；跨文件系统复制成功后才删除源 | 磁盘写满、读写失败、权限不足时源数据完整 |
| 冲突 | 跳过、改名、替换的范围明确，覆盖前可检查 | 单文件和目录合并冲突均有逐项结果 |
| 任务生命周期 | 取消、退出、崩溃时不误报成功；定义部分目标处理 | 大目录操作中取消/关窗，界面与磁盘状态一致 |
| 元数据 | 定义权限、mtime、ACL、xattr、稀疏文件等保留等级 | 跨盘复制后按承诺核对，不静默丢失关键属性 |
| 回收站 | 按 Freedesktop 规则存放、恢复和处理同名冲突 | 不同挂载点删除、恢复、缺失原目录 |
| 剪贴板与拖放 | 系统文件 URI、复制/剪切意图；与桌面应用互通 | Cinnamon/GNOME/KDE；X11/Wayland 分别测试 |
| 默认应用 | 文件类型关联、终端、目录打开、沙箱应用的 Portal | 从浏览器/编辑器打开目录能定位正确位置 |
| 挂载与权限 | 本地与远端后端能力不同；权限提升按操作执行 | 设备拔出、远端离线、凭证过期不挂死 UI |
| 异步与缓存 | 离开目录取消旧任务；过期结果不能污染新目录 | 快速切换标签、替换图片、删除预览文件 |
| 目录大小 | 标记未知、计算中、部分结果、完整结果 | 超大目录、不可读项、硬链接计数策略清晰 |
| 性能 | 定义首屏时间、滚动帧率、内存、取消时延的测量环境 | 本地大目录、慢网络、海量缩略图、数百标签 |
| 配置与恢复 | 原子保存、版本迁移、多窗口并发写入 | 断电式终止、损坏配置、旧配置升级 |
| 预览安全与稳定 | 解码器失败隔离，文件句柄及时释放 | 畸形文件、超大图、预览时改名/移动/删除 |
| 可访问性 | 键盘完整路径、焦点可见、颜色信息有文字替代 | 不用鼠标完成浏览和复制，关闭颜色仍可读 |
| 桌面兼容 | 多显示器、混合 DPI、窗口管理器限制 | 拔掉副屏后重启能恢复可见窗口 |

## 18. 与当前 Folio 的关系和推荐排期

当前仓库的 [design.md](design.md) 是 0.0.1 已定设计；本文件是后续目标清单，不修改原有版本承诺，也不表示代码已逐项审计。

基于现有设计文档，Folio 已声明具备：双栏、多标签、面包屑/路径编辑、收藏、体积配色、主题、基础复制移动/重命名/回收站、目录大小后台计算、会话保存和终端入口。现有文档同时明确：Miller 列、预览、缩略图、压缩包、自动整理、笔记、手动颜色标签、多窗口尚未纳入 v1；系统文件剪贴板、外部拖放及退出时后台任务完整性仍有已知限制。这是设计文档对照，不是本次运行测试结论。

建议顺序：

1. **基础可靠性 P0**：完成系统文件剪贴板、外部拖放、任务退出处理、跨盘失败保护、冲突策略及真实文件系统边界验证。
2. **特色体验 P1**：Miller 导航列、动态详情列、目录视图继承、年龄色、预览与缩略图、递归搜索、收藏分组和关闭标签恢复。
3. **工作流 P2**：命名工作区/多窗口、标签与笔记、模板、批量改名与图片转换、自定义视图、主题、任务历史与有限撤销、压缩包能力。
4. **可选扩展 P3**：脚本生态、视频下载、打开/保存对话框连接、网络发现、手机及云提供商集成。

建议为每个进入实现的 ID 建立任务，记录：目标版本、交互设计、数据模型、错误行为、验收场景、关联代码、实现状态。不要直接用本清单替换当前版本设计；确认开发范围后再更新 `design.md`。

## 19. 官网与手册覆盖索引

官网已读取：主页、支持、下载、定价、Pro 功能页、V4 公测页和 V3 更新记录。首页 About 内容位于主页内；许可、安装和 Store 限制通过手册相应章节交叉核对。付款流程、社区会话和下载软件未执行。

以下列出本次读取的官方帮助全部目录条目，便于后续逐页复核。章节存在不表示其中每个历史行为仍在最新版有效；功能冲突见第 16 节。

- [Introduction](https://onecommander.com/help2/Introduction.html)
- [Welcome](https://onecommander.com/help2/Welcome.html)
- [System requirements](https://onecommander.com/help2/Systemrequirements.html)
- [Terminology](https://onecommander.com/help2/Terminology.html)
- [What's new](https://onecommander.com/help2/Whatsnew.html)
- [Software License Agreement](https://onecommander.com/help2/SoftwareLicenseAgreement.html)
- [Get Started](https://onecommander.com/help2/GetStarted.html)
- [Installing](https://onecommander.com/help2/Installing.html)
- [Limitations of Microsoft Store version](https://onecommander.com/help2/LimitationsofMicrosoftStoreversi.html)
- [Updating](https://onecommander.com/help2/Updating.html)
- [Versioning](https://onecommander.com/help2/Versioning.html)
- [Uninstalling](https://onecommander.com/help2/Uninstalling.html)
- [Migrating settings](https://onecommander.com/help2/Migratingsettings.html)
- [Purchasing Pro license](https://onecommander.com/help2/PurchasingProlicense.html)
- [Full reference guide](https://onecommander.com/help2/Fullreferenceguide.html)
- [Opening One Commander for the first time](https://onecommander.com/help2/OpeningOneCommanderforthefirstti.html)
- [Starting/closing](https://onecommander.com/help2/Startingclosing.html)
- [Starting from Command line](https://onecommander.com/help2/StartingfromCommandline.html)
- [Main Window](https://onecommander.com/help2/MainWindow.html)
- [Windows](https://onecommander.com/help2/Windows.html)
- [Resizing panes and browsers](https://onecommander.com/help2/Resizingpanesandbrowsers.html)
- [Browsers and Layouts](https://onecommander.com/help2/BrowsersandLayouts.html)
- [Sidebar](https://onecommander.com/help2/Sidebar.html)
- [Favorites](https://onecommander.com/help2/Favorites.html)
- [Network Drives](https://onecommander.com/help2/NetworkDrives.html)
- [Selecting and opening files and folders](https://onecommander.com/help2/Selectingandopeningfilesandfolde.html)
- [Folder Pane](https://onecommander.com/help2/FolderPane.html)
- [Folder Columns and Navigation Pane](https://onecommander.com/help2/FolderColumnsandNavigationPane.html)
- [File Views](https://onecommander.com/help2/FileViews.html)
- [Basic folder and file operations](https://onecommander.com/help2/Basicfolderandfileoperations.html)
- [Path Edit Dropdown](https://onecommander.com/help2/PathEditDropdown.html)
- [New File (Templates)](https://onecommander.com/help2/NewFileTemplates.html)
- [Drives Column](https://onecommander.com/help2/DrivesColumn.html)
- [Tabs](https://onecommander.com/help2/Tabs.html)
- [Preview](https://onecommander.com/help2/Preview.html)
- [Themes](https://onecommander.com/help2/Themes.html)
- [Details Pane](https://onecommander.com/help2/DetailsPane.html)
- [Drag&Drop](https://onecommander.com/help2/DragDrop.html)
- [Searching files/folders](https://onecommander.com/help2/Searchingfilesfolders.html)
- [Archives](https://onecommander.com/help2/Archives.html)
- [Phone storage](https://onecommander.com/help2/Phonestorage.html)
- [Context Menu extensions](https://onecommander.com/help2/ContextMenuextensions.html)
- [Clipboard](https://onecommander.com/help2/Clipboard.html)
- [Download any website video as a file](https://onecommander.com/help2/Downloadanywebsitevideoasafile.html)
- [About](https://onecommander.com/help2/About.html)
- [Shortcut keys](https://onecommander.com/help2/Shortcutkeys.html)
- [Settings](https://onecommander.com/help2/Settings.html)
- [General](https://onecommander.com/help2/General.html)
- [Other](https://onecommander.com/help2/Other.html)
- [Preview](https://onecommander.com/help2/Preview1.html)
- [Columns](https://onecommander.com/help2/Columns.html)
- [Theme](https://onecommander.com/help2/Theme.html)
- [View](https://onecommander.com/help2/View.html)
- [Window](https://onecommander.com/help2/Window.html)
- [Advanced](https://onecommander.com/help2/Advanced.html)
- [Advanced users](https://onecommander.com/help2/Advancedusers.html)
- [Creating themes](https://onecommander.com/help2/Creatingthemes.html)
- [Memory management](https://onecommander.com/help2/Memorymanagement.html)
- [File Automator](https://onecommander.com/help2/FileAutomator.html)
- [File View Designer/Editor](https://onecommander.com/help2/FileViewDesignerEditor.html)
- [5._Troubleshooting.html](https://onecommander.com/help2/5_Troubleshootinghtml.html)
- [Opening/saving Microsoft 365/Office documents](https://onecommander.com/help2/OpeningsavingMicrosoft365Officed.html)
- [F.A.Q Random](https://onecommander.com/help2/FAQRandom.html)

## 20. Folio 实现状态（2026-10-25）

这一节记录最近两轮完成的条目，更早的条目见 README 和 `docs/design.md`。「已做」的意思是：代码已经提交，纯逻辑有单元测试，`cargo test`（84 项）和 `cargo build --release` 都通过，没有警告。界面交互（拖动、菜单、快捷键、鼠标侧键、窗口移动）没有在真实桌面上手动验证。

| 编号 | 状态 | 说明 |
| --- | --- | --- |
| WIN-06 | 已做 | F8 和状态栏按钮切换单栏/双栏，F9 收起侧栏。分隔条中间有折叠握把，双击分隔条恢复一半；手动单栏时另一侧留细条可点开 |
| WIN-07 | 已做 | 不够两栏宽（2×220+6 像素）时只显示当前栏，窗口窄于 720 像素时收起侧栏，变宽后恢复，不写进会话 |
| WIN-13 | 已做，有差异 | 设置里「移回主屏中央」或 `--reset-window`。只做手动重置：egui 拿不到完整多屏布局，不自动判断窗口是否落在断开的显示器上 |
| WIN-14 | 已做 | 状态栏点状态文字或「消息」看最近 100 条，带时间，错误标红并在按钮上显示未读数。只在内存里 |
| NAV-09 | 已做 | 鼠标第 4/5 键对指针下的那一栏后退/前进 |
| NAV-14 | 已做 | 路径按钮右键「粘贴并打开」「粘贴并在新标签打开」；认引号、`file://`、`~`，文件则选中 |
| TAB-07 | 已做 | 「关闭其他」之外，右键「关闭 24 小时未用的标签」，使用时间随会话保存，关掉的可恢复 |
| TAB-08 | 已做 | 拖动重排；拖到另一栏是移动，保留历史和别名；一栏只剩一个标签时不能移走 |
| TAB-09 | 已做 | 按住 Ctrl 拖，或拖到「+」，都是复制；右键也有「复制到另一栏」 |
| TAB-10 | 已做，有差异 | 别名只改标签文字。没有别名时显示目录名；完整路径在悬停提示里，不提供切换 |
| TAB-14 | 已做 | 指针在标签栏上时滚轮切换标签；设置里可选「单栏时关掉最后一个标签就关窗口」，默认关闭 |
| SIDE-03 | 已做 | 可移动卷安全弹出（udisksctl）。侧栏挂载逐个显示剩余容量，后台探测 2 秒超时标「无响应」。没有在真实 U 盘和挂死的网络卷上验证 |
| SIDE-11 | 已做 | 全局共用，重复的挪到最前，上限 10/30/100，可清除。多个进程保存时加锁并三方合并 |
| SIDE-12 | 已做，有差异 | avahi mDNS 加本机 IPv4 子网（最多 /24）端口扫描，合并结果，可取消。不内置协议，只复制地址或交给系统。没有对真实网络主机验证 |
| FILE-03 | 已做 | Ctrl+方向键和 Ctrl+Home/End 只移动焦点，Ctrl+Space 切换选中，Shift 扩选 |
| FILE-18 | 已做 | 在另一栏建符号链接或硬链接，不覆盖。文件夹不能建硬链接，跨设备时（EXDEV）提示原因 |
| FILE-19 | 已做 | 「打开链接目标」和中键在新标签打开：文件夹直接进入，文件则定位并选中。坏链接标红并提示 |
| IO-18 | 已做 | 复制到另一栏、粘贴、拖放的目标记为最近目标（10 条），文件右键直接复制/移动过去，可清除，与访问历史分开 |
| SYS-10 | 部分 | `folio 路径`、`-newtab`、`-b1/-b2` 已做；不做命名窗口，也不把参数转给已经开着的窗口 |
| SYS-11 | 部分 | `--reset-window` 已做；不做无窗口后台启动 |
| SYS-12 | 已做 | `-b1/-b2` 可与 `-newtab` 组合，解析有单元测试 |
| EXT-08 | 部分，不再做 | 收藏写进 GTK 书签（只动 Folio 自己加的行），可复制当前目录在对话框里 Ctrl+L 粘贴。对话框窗口跟随和对话框内最近路径需要控制别的程序的对话框，不做 |
| WIN-02 | 已做（2026-10-26） | 每栏上方加分栏条（祖先目录各一列）、本栏工具栏和项目汇总行，照 OneCommander 4 截图排布，设置 → 外观 → 布局 可逐项关掉 |
| NAV-02 | 已做（2026-10-26） | 列表视图上方也有一条祖先列分栏条，点目录跳转、点文件跳过去并选中 |

## 21. Windows 对照补充（2026-12-17）

对照本机安装目录 OneCommander0.0.69.0（OneCommander.exe FileVersion 0.0.96.0）。未反编译、未拷贝其资源。

本次在 Folio 中完成或确认的 Windows 侧能力：

| 项 | 状态 | 说明 |
| --- | --- | --- |
| 平台后端 | 已做 | Windows 用 eframe/glow；Linux 仍用 X11 |
| 会话路径 | 已做 | %APPDATA%\folio\session.json |
| 中文字体 | 已做 | 微软雅黑 / 宋体等 |
| 盘符与用量 | 已做 | GetLogicalDrives + 容量探测 |
| 剪贴板文件 | 已做 | CF_HDROP，可与资源管理器互通 |
| 拖出到微信/钉钉 | 已做 | Windows OLE DoDragDrop + IDataObject(CF_HDROP)，复制效果；Linux 仍为 XDND |
| 打开/终端 | 已做 | cmd start；wt / PowerShell / cmd |
| 弹出可移动卷 | 已做 | PowerShell Shell.Application Eject |
| 压缩 | 已做 | ZIP 跨平台；tar.gz 依赖系统 tar |
| 此电脑 / 资源管理器集成 / OneDrive | 不做 | 见 design.md |
| 云母/亚克力、图标包、Office 预览 | 不做 | 代价高且非日常必需 |

仍跳过的 OneCommander 能力（与既有 design 一致）：命名窗口、全局热键、File Automator 全套、主题 JSON 编辑、FTP/SFTP、内容对比等。



## 22. OneCommander 功能对照补强（2026-12-17）

对照来源：OneCommander0.0.69.0（exe FileVersion 0.0.96.0）的 zh-Hans\OneCommander.resources.dll 资源字符串（含 Shortcuts），以及 Settings/Themes。未反编译、未拷贝其资源。

### 对照看到的日常能力（摘录）

- 双栏：复制/移动到另一侧、在另一侧新建标签页打开、F6 切换焦点
- 标签：关闭其他、恢复关闭的标签、Ctrl+T/W
- 选择：全选；OC 快捷说明里有切换隐藏文件、切换第二栏/预览/侧栏
- 新建：从所选项目新建文件夹并移入；新建并打开
- 路径：粘贴并打开、多种复制路径格式
- 压缩/解压、终端、属性、刷新、收藏分组

### 本次实际补上

| 项 | Folio 实现 |
| --- | --- |
| 反选可见项 | 右键空白「反选」；Ctrl+Shift+A |
| 从所选新建文件夹 | 右键「从所选新建文件夹」，建夹后移入所选（对应 OC Menu_NewFolderFromSelection） |
| 在另一侧新建标签页打开 | 右键与 Ctrl+Shift+Enter（对应 OC Menu_OpenInNewTabOtherBrowser） |
| Windows 拖出到外部程序 | OLE 拖放源（见 §21） |

### 对照后仍跳过（原因）

| OC 能力 | 原因 |
| --- | --- |
| 颜色标签 / QuickTag | design 未把完整标签体系当 v1 缺口；Folio 已有属性里颜色字段 |
| 创建 .lnk 快捷方式 | FILE-17 为 P2；Linux 用符号链接已覆盖主要场景 |
| 映射网络驱动器 / 挂载盘符 | Windows 专属，design 明确不做资源管理器深度集成 |
| File Automator / 主题 JSON / 云母亚克力 | design「明确不做」 |
| 预览独立窗口、通知面板、脚本按钮 | 非日常必需或代价高 |
| 关闭 24h 未用标签等 | Folio 已有「关闭其他 / 关闭陈旧标签」 |
