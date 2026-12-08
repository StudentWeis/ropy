<p align="center"><img src="assets/logo.png" alt="Ropy Logo" width="20%"></p>

<h2 align="center"><em><strong>R</strong>opy <strong>O</strong>rganizes <strong>P</strong>revious <strong>Y</strong>anks</em></h2>

<p align="center">
<a href="https://github.com/studentweis/ropy/blob/main/LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue" alt="License"></a>
<a href="https://github.com/studentweis/ropy/releases"><img src="https://img.shields.io/github/v/release/studentweis/ropy" alt="Release"></a>
<a href="https://rust-lang.org"><img src="https://img.shields.io/badge/language-Rust-orange" alt="Language"></a>
<br>
<a href="https://github.com/studentweis/ropy"><img src="https://img.shields.io/github/stars/studentweis/ropy?style=social" alt="Stars"></a>
<a href="https://github.com/studentweis/ropy/issues"><img src="https://img.shields.io/github/issues/studentweis/ropy" alt="Issues"></a>
</p>

<p align="center">使用 Rust 和 GPUI 编写的跨平台原生剪贴板管理器。</p>

<p align="center">
<a href="README.md">English</a> | 简体中文
</p>

<p align="center">
<img src="https://raw.githubusercontent.com/StudentWeis/ropy-images/main/screenshots/2026-10-09/ropy-themes.png" alt="Ropy" width="80%">
</p>

## 特性

- 使用 Zed 的 GPUI 构建的原生桌面应用。
- 跨平台支持：Windows、macOS 和 Linux（X11 与原生 [Wayland](docs/wayland.md)）；剪贴板和快捷键能力取决于合成器支持。
- 追踪文本、富文本（HTML/RTF）、图片和文件路径剪贴板历史，并基于内容进行去重。
- 支持列表和网格布局模式切换，灵活浏览历史记录。
- 支持使用大小写敏感和整词匹配选项搜索已加载的历史记录。
- 支持收藏和置顶记录；自动清理时会保留已置顶和已收藏的内容。
- 支持通过可配置的悬浮延迟或按住 `Space` 预览文本和图片。
- 可配置全局快捷键、主题、语言、开机自启和确认模式。
- 提供系统托盘集成，以及应用内检查更新、下载和安装更新的流程。

## 安装

从 [Releases](https://github.com/StudentWeis/ropy/releases) 下载预编译二进制文件，或通过以下包管理器安装。

### macOS

通过自建 [Homebrew tap](https://github.com/StudentWeis/homebrew-tap) 安装（使用 `brew upgrade --cask ropy` 升级；安装交由 Homebrew 管理，应用内仍可检查更新）：

```sh
brew install --cask studentweis/tap/ropy
```

手动安装 DMG 时，先确认下载来源可信，再将 `Ropy.app` 拖到应用程序文件夹。

> [!NOTE]
> 当前发布尚未签名和公证。Homebrew Cask 会自动移除 `com.apple.quarantine`；手动安装 DMG 时，请在 **系统设置 → 隐私与安全性** 中允许 Ropy 运行，或执行：
>
> ```sh
> xattr -r -d com.apple.quarantine /Applications/Ropy.app
> ```
>
> 若提示权限不足，在命令前加上 `sudo` 后重试。

### Windows

使用 [Scoop](https://scoop.sh/) 安装（运行 `scoop update ropy` 升级；Ropy 会识别标准路径下的 Scoop 安装并交由 Scoop 更新，应用内仍可检查更新）：

```powershell
scoop bucket add extras
scoop install ropy
```

### Linux（X11 与 Wayland）

- **Arch Linux（x86_64）**：从 AUR 安装 [`ropy-bin`](https://aur.archlinux.org/packages/ropy-bin)。具体命令见 [Arch 安装说明](packaging/aur/README.md#install-from-aur)。
- **Wayland**：当前源码支持原生 Wayland 窗口，无需 XWayland 或 `DISPLAY`（预编译包以对应发布说明为准），运行 `ropy --show` 可打开历史窗口。剪贴板监听需要 `data-control` 协议，自动粘贴需要 `virtual-keyboard` 协议；已完成原生 Sway 实测，GNOME、KDE 和 Niri 尚未逐一验证。唤起方式、浮动窗口规则和能力限制见 [Wayland 指南](docs/wayland.md)。

### 从源码构建

按照[开发指南](docs/development.md)准备工具链和平台依赖，并执行锁定依赖的源码构建（含 Make 命令和可选 Git hooks）。源码构建反映当前工作区，而非特定预编译版本。

## 使用

- 启动 Ropy —— 它会隐藏在系统托盘中并开始记录剪贴板历史。
- 使用全局快捷键或托盘图标打开历史窗口。
- 按 `/` 聚焦搜索，然后使用大小写敏感、整词匹配和类型筛选来优化结果。
- 使用 `Up`/`Down` 或 `J`/`K` 在条目间移动，按 `Enter` 或 `1`-`5` 确认选择。
- 按 `Shift+Enter` 以纯文本格式粘贴富文本记录。
- 在网格模式下，使用 `H`/`L` 在列之间移动。
- 按住 `Space` 预览选中的记录，按 `F` 收藏它，按 `Delete` 或 `D` 删除它。
- 使用行内操作置顶记录，使其排除在存储清理之外。
- 在设置中选择 `copy_to_clipboard` 或 `paste_immediately` 确认模式。

列表快捷键支持[在设置或帮助页中自定义](docs/keybindings.md)，例如保留 `Delete`、禁用 `D` 删除。点击“应用”后立即生效；也可以编辑 `config.toml`，文件修改需重启生效。

支持[用户自定义主题](docs/themes.md)：在设置中打开“自定义主题”，选择主题预览，复制或编辑配色后点击“保存并使用”。常用颜色直接调整，更多颜色可展开；取消编辑不会改变正在使用的主题。

## 文档

通过[文档索引](docs/README.md)查找用户指南、开发与测试命令、架构、发布验收和历史测量。设置文件或加载错误见[配置与恢复](docs/configuration.md)，提交修改见[贡献指南](CONTRIBUTING.zh-CN.md)。

## 局限性与范围

- 系统剪贴板不会暴露复制条目的原始应用程序来源。
- 插件/扩展系统：目前没有计划 —— Ropy 专注于简洁和小体积。
- 云同步：目前不支持。
- 完整的命令行历史管理：Ropy 主要提供 GUI；Linux 下的 `ropy --show` 用于打开图形窗口。

## 致谢

- 灵感来自其他剪贴板管理器，如 Ditto、Maccy 和 CopyQ。
- 感谢 Rust 社区以及 Ropy 使用的所有上游项目：[GPUI Kit](https://github.com/longbridge/gpui-kit)、[clipboard-rs](https://github.com/ChurchTao/clipboard-rs)、[redb](https://github.com/cberner/redb) 以及其他依赖项目。

## Star 历史

<a href="https://www.star-history.com/?repos=studentweis%2Fropy&type=date&legend=top-left">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=studentweis/ropy&type=date&theme=dark&legend=top-left" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=studentweis/ropy&type=date&legend=top-left" />
   <img alt="Star History Chart" src="https://api.star-history.com/chart?repos=studentweis/ropy&type=date&legend=top-left" />
 </picture>
</a>
