# Soon Player

<p align="center">
  <img src="player/assets/icons/soon-player-256.png" width="128" height="128" alt="Soon Player 水墨图标">
</p>

<p align="center">
  <strong>简体中文</strong> · <a href="README.en.md">English</a>
</p>

**Soon Player**（命令行 `soon-player`）是一个原生、轻量、专注的跨平台视频与音频播放器。

名字来自 “Soon” 与中文 **瞬**（shùn）的谐音：瞬间、很快；也代表简洁、专注、打开即看。  
完全使用 Rust + `egui` / `winit` / `glutin` / OpenGL 自绘界面，**不使用 Electron/Tauri/WebView，不加载 mpv 的 uosc/Lua 配置**；`libmpv` 通过动态加载封装在可替换的 `PlayerBackend` trait 后方。

---

## 下载

从 [GitHub Releases](https://github.com/NnnHU/soon-player/releases) 下载（当前版本 `v0.1.0`）：

| 平台 | 文件 | 说明 |
| --- | --- | --- |
| Linux x86_64 | `soon-player-linux-x86_64.tar.gz`<br>`soon-player_0.1.0_amd64.deb` | `.deb` 自动声明依赖 `libmpv2`；`tar.gz` 解压后运行 `install.sh` 做用户级安装 |
| Windows x86_64 | `soon-player-windows-x86_64.zip` | 绿色免安装版，解压即用。`v0.1.0` 需自备官方 `mpv-2.dll` / `libmpv-2.dll` 放在 `soon-player.exe` 同目录或 PATH；`main` 的 CI 已改为自动内置官方 `libmpv-2.dll`，下一个 tag 版本起可直接双击运行 |
| macOS arm64 | `soon-player-macos.zip` | `Soon Player.app`；需要系统或 Homebrew 提供 `libmpv.dylib` |

> Windows `.exe` 已内嵌水墨图标，Release 构建无控制台黑框；缺失 `libmpv` 时会有弹窗提示。

---

## 核心特性

- **水墨国风视觉**：独立水墨「瞬」字矢量图标 + 空窗口程序化水墨山水背景 + 飞白水墨圆环中心播放按钮。
- **5 套中国传统水墨配色**（实时切换、跨窗口同步、原子持久化）：
  - 松烟墨（暗·默认）、青绿山水（暗）、宣纸淡墨（亮）、胭脂夜雨（暗）、月白瓷青（亮）。
- **多语言界面（14 种主流语言）**：默认首次启动自动识别系统语言，内置简体中文、繁體中文、English、日本語、Español、Français、Deutsch、Português、Русский、Italiano、Türkçe、Polski、Nederlands、Bahasa Indonesia，可在设置面板或右键菜单随时切换（全部词条通过内嵌字库 0 缺字形校验）。
- **原生无边框交互**：拖动画面移动窗口、单击暂停、双击全屏、8 方向边缘缩放、全屏、窗口置顶、高对比聚焦边框。
- **跟手操控**：鼠标滚轮默认调音量（每格 5，上限 200，静音调音量自动解除静音），`Shift`+滚轮精确 seek；拖动进度条使用关键帧预览、松手精确落点。
- **多窗口与单实例 IPC**：一个进程管理多个独立窗口（`Ctrl+N` 新建）；再次运行 `soon-player 视频.mp4` 自动复用现有窗口换片（支持相对路径自动解析），`--new-window` 强制新窗。
- **音乐模式（洁净音频播放器）**：播放纯音频（MP3 / FLAC / WAV / OGG / M4A / AAC / OPUS 等）时自动隐藏视频画面、收起为精简水墨音频条；若播放列表同时包含音频与视频，则统一保持视频模式不来回切换；也可通过底部控制栏/音乐条快捷按钮、右键菜单或 `Ctrl+M` 随时手动切换。
- **播放列表与循环模式**：视频模式在主窗口**右侧外延停靠**（不遮挡视频画面），音乐模式在主窗口**下方独立展开**，支持右上角 `×`、`Esc`、`L` 或按钮随时收起；拖入主界面立即播放，拖入播放列表不打断当前播放直接追加排队，支持鼠标拖拽排序与**顺序 / 列表循环 / 单曲循环**（`R` 切换并自动持久化）。
- **完整播放能力**：音/视/字幕轨道选择与关闭、外挂字幕、章节跳转、倍速、画面比例、旋转、音画同步、异步校验结果的截图、多文件拖放（1 秒内合为播放列表）、NVDEC / `hwdec=auto-safe` 硬解。
- **可定制界面与会话记忆**：设置面板（`F10` / `Ctrl+,` / 底部「设置」按钮，前景模态弹窗）可逐项开关界面元素、「音频自动进入音乐模式」及「启动时恢复上次播放内容与列表」（默认开启，退出时自动原子保存列表/当前曲目/进度到 `session.json`，下次直接打开无缝续播），暂停时零空转重绘。

---

## 快速开始

### Linux（Ubuntu / Debian）

```bash
# 运行时仅需系统 libmpv.so.2（不需要 libmpv-dev）
sudo apt install mpv

# 构建并安装到当前用户目录
cd player
./packaging/linux/install.sh
```

安装完成后可直接运行：

```bash
soon-player                          # 打开空窗口，拖入视频播放
soon-player 视频.mp4                 # 直接播放（单实例复用当前窗口）
soon-player --new-window 视频2.mp4   # 强制打开新窗口
```

或在桌面 / 应用列表中启动 **Soon Player**。卸载请运行：

```bash
./player/packaging/linux/uninstall.sh          # 卸载程序与图标（保留用户设置）
./player/packaging/linux/uninstall.sh --purge  # 一并清除 ~/.config/soon-player
```

### Windows / macOS

详见 [构建、系统文件与发布指南](docs/BUILD_AND_RELEASE.md) 与 [player/README.md](player/README.md)。  
- **Windows**：下载 `soon-player-windows-x86_64.zip` 解压，双击 `soon-player.exe`。`v0.1.0` 需把官方 `mpv-2.dll`（或 `libmpv-2.dll`）放在 exe 同目录或 PATH；`main` 的 CI 已改为自动内置官方 `libmpv-2.dll`，下一个 tag 版本起免配置即可运行。自行从源码编译时运行 `packaging/windows/build.ps1 -LibmpvDll <路径>` 生成便携包。
- **macOS**：安装 Homebrew `mpv` 提供 `libmpv.dylib`（或本地打包时传入 `LIBMPV_DYLIB`）。

---

## 快捷键与鼠标操作

| 操作 | 功能 |
| --- | --- |
| `Space` / 单击视频 | 播放 / 暂停（文件末尾按播放从头重播） |
| `←` / `→` | 后退 / 快进 5 秒（`Shift` 1 秒，`Ctrl`/`Cmd` 60 秒，精确跳转） |
| 鼠标滚轮 / `↑` `↓` | 调节音量（滚轮每格 5，键盘每步 2，上限 200） |
| `Shift` + 鼠标滚轮 | 后退 / 快进 5 秒 |
| `M` | 静音 / 取消静音 |
| `[` / `]` / `Backspace` | 减速 / 加速 / 重置 1.0x |
| `PgUp` / `PgDn` | 播放列表上一个 / 下一个文件 |
| `L` / `R` | 打开或收起播放列表 / 切换循环模式（顺序 → 列表 → 单曲） |
| `Ctrl`/`Cmd` + `M` | 手动切换音乐模式 / 视频模式 |
| `F` / `Enter` / `F11` / 双击 / 中键 | 切换全屏（`Esc` 退出） |
| `F5` | 截图至 `Pictures/soon-player-<毫秒时间戳>.png` |
| `Ctrl`/`Cmd` + `O` / `N` / `W` / `T` | 打开文件 / 新建窗口 / 关闭窗口 / 置顶 |
| `F10` / `Ctrl`/`Cmd` + `,` | 打开或关闭设置面板 |
| 拖动画面 / 拖动标题栏 / 窗口边缘 8px | 移动窗口 / 8 方向缩放 |
| `Q` | 退出全部窗口 |

---

## 项目目录与系统文件

```text
soon/
├── README.md                      # 简体中文主页（本文件）
├── README.en.md                   # English homepage
├── LICENSE                        # MIT 许可证
├── docs/
│   ├── ARCHITECTURE.md            # 模块架构、libmpv 线程契约、主题/14 语言与后端替换说明
│   └── BUILD_AND_RELEASE.md       # 三平台构建、系统文件路径与 GitHub 自动编译发布指南
├── .github/workflows/build.yml    # CI：Linux/Windows 编译测试打包（含 .deb、Windows 内置 libmpv-2.dll）；macOS 独立任务；Tag 发布 Release
└── player/                        # Soon Player Rust 源码、图标、打包与工具
    ├── Cargo.toml
    ├── build.rs                   # Windows 构建期给 .exe 嵌入 .ico 资源
    ├── README.md                  # 播放器详细说明与历史测试记录
    ├── src/                       # 手写 Rust 源码（4,696 行）
    ├── assets/                    # 内嵌字体、14 语言词条（i18n/locales.json）与水墨图标资产
    ├── packaging/                 # linux / windows / macos 打包与安装卸载脚本
    └── tools/                     # 代码行数统计、启动基准与图标生成脚本
```

Linux 本地安装涉及的系统文件：

| 用途 | 路径 |
| --- | --- |
| 可执行程序 | `~/.local/bin/soon-player` |
| 桌面启动器 | `~/.local/share/applications/soon-player.desktop`（及可选 `~/Desktop/Soon Player.desktop`） |
| 应用图标 | `~/.local/share/icons/hicolor/{scalable,256x256,512x512}/apps/soon-player.{svg,png}` |
| 用户配置 | `~/.config/soon-player/settings.json`（及会话文件 `session.json`，优先 `$XDG_CONFIG_HOME`） |
| 单实例 Socket | `$XDG_RUNTIME_DIR/soon-player-$USER.sock`（权限 `0600`） |
| 截图输出 | `~/Pictures/soon-player-<epoch_ms>.png` |

---

## 实测性能与代码规模

测试环境：Ubuntu 24.04 X11、NVIDIA GTX 1070、1080p H.264。

| 指标 | mpv + uosc（基线） | Soon Player |
| --- | ---: | ---: |
| 冷启动首帧 | ~580 ms | **370–430 ms**（约 1.4–1.6×） |
| 进程 wall（启动→首帧→退出） | ~2141 ms | **~841 ms**（约 2.5×） |
| 窗口出现 | — | **~25–30 ms** |
| 重复打开（单实例交接） | — | **2–4 ms**（不含服务端换片/解码） |
| 手写代码量 | 11,111 行 | **4,696 行（42.3%，减少 57.7%）** |

> 注：冷启动首帧受 `libmpv` + OpenGL 初始化固有下限约束，未达到 2×，如实披露不虚报。

---

## 跨平台状态与更多文档

- **Linux X11**：已构建、测试并在本机安装运行。
- **Windows**：交叉 `cargo check` 通过；CI 自动构建、测试并打包绿色版 ZIP；已在 Windows 真机通过编译、11 项单元测试与 `--hidden` 无窗口启动（libmpv / OpenGL 3.3 / Named Pipe）；**可见窗口的播放交互仍待真机验收**。
- **macOS**：交叉 `cargo check` 通过；CI 自动构建、测试并打包 `Soon Player.app`（arm64）；**尚未在 macOS 真机验收**。

延伸阅读：
- [架构与开发说明](docs/ARCHITECTURE.md)
- [构建、系统文件与 GitHub 发布指南](docs/BUILD_AND_RELEASE.md)
- [播放器详细手册](player/README.md)

---

## 开源协议（MIT License）

本项目源码与原创水墨图标基于 **[MIT License](LICENSE)** 开源，可自由使用、修改、分发与商用，仅需保留版权与许可声明。

第三方组件说明：
- 内嵌字体 `player/assets/fonts/DroidSansFallbackFull.ttf` 遵循 Apache License 2.0（见 [LICENSE-DroidSansFallback.txt](player/assets/fonts/LICENSE-DroidSansFallback.txt)）。
- 播放后端 `libmpv` 通过运行时动态加载调用，不静态链接进二进制，由目标系统或用户自行提供并遵循其自身许可。
- Windows CI 生成的便携包会附带官方 `shinchiro/mpv-winbuild-cmake` 的 `libmpv-2.dll` 及其 `LICENSE.txt` / `THIRD_PARTY_LICENSES.txt`。
