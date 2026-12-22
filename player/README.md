# Soon Player

一个**自己的原生播放器前端**：Rust + egui/winit/glutin，直接 OpenGL 渲染，**不使用 Electron/Tauri/WebView，不加载 mpv 的 uosc/Lua 配置**。

libmpv 只作为**可替换的播放后端**：UI 层只依赖 `PlayerBackend` trait，当前实现是 `LibmpvBackend`；以后可以换成 FFmpeg/GStreamer 或别的内核，而不改 UI。

## 状态

- Linux X11：可运行，已实测播放、无边框拖动、右键菜单、空格暂停、多窗口、截图/轨道/章节菜单。
- Windows：CI 构建/测试并打包绿色版 zip（`main` CI 自动内置官方 `libmpv-2.dll`）；真机已通过编译、11 项单测与 `--hidden` 无窗口启动（libmpv / OpenGL 3.3 / Named Pipe）；可见窗口播放交互仍待真机验收。
- macOS：交叉 `cargo check --target aarch64-apple-darwin` 通过，CI 构建/打包 `Soon Player.app`（arm64）；尚未真机验收。
- 当前是 **v0.1 MVP**，不是完整替代 mpv 的成品；功能范围见下。

## 功能

- 原生无边框窗口，自绘标题栏、底部控制条、右键菜单，纯矢量图标；自带中国水墨风独立 Logo（窗口图标 + 三平台打包图标）与空窗口水墨山水背景。
- 内置 5 套中国传统水墨配色：松烟墨（暗·默认）、青绿山水（暗）、宣纸淡墨（亮）、胭脂夜雨（暗）、月白瓷青（亮），可在设置面板或右键菜单「水墨配色」即时切换并跨窗口同步。
- 界面语言支持「跟随系统」及 14 种主流语言（简体中文、繁體中文、English、日本語、Español、Français、Deutsch、Português、Русский、Italiano、Türkçe、Polski、Nederlands、Bahasa Indonesia），首次启动自动参考系统语言，可在设置面板或右键菜单即时切换并跨窗口同步。
- 底部两行：按钮在上，最下面是全宽导航进度条。
- 音量在右侧竖向控制，不占底部进度条空间。
- 鼠标滚轮默认调音量（每格 5），`Shift`+滚轮快进/后退（每格 5 秒）；滚轮落在菜单上时照常滚动菜单。调音量时右侧音量条显示约 1.2 秒；静音时调音量会自动解除静音。
- 方向键与滚轮 seek 按精确时间跳转（不是关键帧），拖动进度条时用关键帧预览、松手后精确落点。
- 空窗口/暂停时显示视频中心大播放按钮。
- 设置面板（F10 / Ctrl+, / 底部“设置”按钮，再按 F10 或 Esc 关闭）：可逐项显示/隐藏播放/暂停、停止、上一个/下一个、时间、导航条、音量、速度、轨道、更多菜单、全屏、中心播放按钮；设置原子保存到 `~/.config/soon-player/settings.json`。
- 窗口边缘高对比聚焦边框：当前窗口浅灰白，非当前窗口暗灰色，叠加时能看出谁在上面。
- 拖动画面任意位置移动窗口；拖动不会误触暂停；单击暂停/继续。
- 边缘 8 方向缩放、最大化/最小化/关闭、全屏、置顶。
- 音乐模式（洁净音频播放器）：播放纯音频时自动隐藏视频画布并缩为精简水墨音频条；若播放列表同时含音频和视频则统一保持视频模式不切换；底部控制栏、音乐条、右键菜单与 `Ctrl+M` 均可一键切换。
- 播放列表与循环模式：视频模式下在主窗口**右侧停靠展开**（不遮挡视频画面），音乐模式下在主窗口**下方独立展开**，支持 `×` / `Esc` / `L` / 按钮快速收起；拖进主界面立即播放，拖进播放列表不打断当前播放直接追加排队，支持鼠标拖拽调整顺序、多选打开/追加、命令行多文件与顺序 / 列表循环 / 单曲循环（`R` 切换并持久化）。
- 快捷键：空格暂停；`←`/`→` seek 5 秒（`Shift` 1 秒，`Ctrl` 60 秒）；`↑`/`↓` 音量；`M` 静音；`[`/`]` 速度；`Backspace` 速度复位；`PgUp`/`PgDn` 上一个/下一个文件；`L` 播放列表；`R` 循环模式；`Ctrl+M` 音乐/视频模式；`F`/`Enter`/`F11` 全屏，`Esc` 退出全屏；`F5` 截图；`Ctrl+O` 打开；`Ctrl+N` 新窗口；`Ctrl+W` 关闭；`Ctrl+T` 置顶；`F10`/`Ctrl+,` 设置；`Q` 退出。
- 右键菜单：打开文件、新窗口、播放/暂停、停止、上一个/下一个、章节、视频/音频/字幕轨道、加载字幕、速度、画面比例、旋转、音画同步、全屏、置顶、截图、关闭、退出。
- 多窗口：一个进程管理多个独立窗口，每个窗口自己的 libmpv 实例；`Ctrl+N` 或菜单“新建窗口”。
- 单实例：再次执行 `soon-player 视频` 会把路径交给现有进程并在当前窗口换片，实测客户端交接 2–4ms；`--new-window` 强制新窗口，`--no-single-instance` 绕过。
- 拖入文件即播放；一次拖入多个文件进播放列表，1 秒内的再次拖入追加，否则替换。
- 轨道菜单里再点一次已选中的轨道会关闭它（隐藏字幕 / 静音）。
- 停止后清空标题、进度和轨道列表；没有视频时按 F5 提示“没有正在播放的视频”，不会假装保存。
- 播放失败、截图完成/失败时在标题栏下方显示提示，5 秒后消失；播放到末尾后按播放从头重播。
- 设置在所有窗口之间即时同步。
- 硬解：libmpv `hwdec=auto-safe`；本机 NVIDIA 上实测 `hwdec-current=nvdec`。
- 设置 `SOON_MPV_LOG=warn`（或 `info` / `debug` / `v`）可把 libmpv 日志打到 stderr，用于排查解码/渲染问题。
- 不加载 mpv 配置：启动选项包含 `config=no`、`load-scripts=no`、`osc=no`、`input-default-bindings=no`，避免继承 `~/.config/mpv` 的 uosc/Lua。
- 中文 UI：打包 Droid Sans Fallback 字体（见 `assets/fonts/`）。

## 构建与运行（Linux）

运行时只需要系统 libmpv；**不需要 libmpv-dev**，因为代码通过 `libloading` 动态加载：

```bash
# Ubuntu / Debian：提供 libmpv.so.2
sudo apt install mpv

cd player
cargo build --release
./target/release/soon-player /path/to/video.mp4
```

也可以：

```bash
./target/release/soon-player              # 打开空窗口，拖文件进去
```

用 `packaging/linux/install.sh` 安装到 `~/.local/bin/soon-player` 和桌面启动器。

## Windows

1. 安装 Rust（MSVC toolchain）。
2. 发布包：GitHub Releases 的 `soon-player-windows-x86_64.zip` 为绿色免安装版。`v0.1.0` 的包需自备官方 **`mpv-2.dll`**（或 `libmpv-2.dll`）放到 `soon-player.exe` 同目录（或系统 PATH）；`main` 的 CI 已改为自动拉取官方 `shinchiro/mpv-winbuild-cmake` 的 `libmpv-2.dll`（连同 `LICENSE.txt` / `THIRD_PARTY_LICENSES.txt`）一并打包，下一个 tag 版本起可直接双击运行。
3. 自行构建：`cargo build --release` 后把 `target\release\soon-player.exe` 与 `mpv-2.dll` 放在一起；或运行 `packaging/windows/build.ps1 -LibmpvDll <路径>` 生成 zip。`build.rs` 在 Windows 构建时会把 `soon-player.ico` 嵌入 `.exe`，Release 构建启用 GUI 子系统（无控制台黑框），缺少 libmpv 时弹窗提示。

## macOS

1. 安装 Rust；准备 `libmpv.dylib`（Homebrew mpv 或官方构建）。
2. 构建：

```bash
cd player
cargo build --release
LIBMPV_DYLIB=/path/to/libmpv.dylib ./packaging/macos/bundle.sh
open "dist/Soon Player.app"
```

macOS 上使用 OpenGL（已废弃但仍可用）；后续可以把 `VideoSink` 换成 Metal/wgpu 实现。

## 代码结构

```text
player/
├── build.rs                    # Windows 构建期嵌入 .ico 资源
├── src/
│   ├── main.rs                 # 极简入口（Windows Release 隐藏控制台）
│   ├── app.rs                  # winit 应用、多窗口、输入、动作分发、IPC 接入
│   ├── ipc.rs                  # 单实例 local socket/named pipe
│   ├── probe.rs                # 纯 Rust 五格式文件头时长探测 + ffprobe 回退与单后台队列
│   ├── player/
│   │   ├── mod.rs
│   │   └── backend.rs          # PlayerBackend trait、PlayerState、MockBackend
│   ├── backend/
│   │   └── libmpv/
│   │       ├── mod.rs          # LibmpvBackend：独立客户端线程、observe_property、异步命令
│   │       ├── ffi.rs          # libloading + 最小 libmpv C ABI
│   │       └── render.rs       # libmpv OpenGL render context
│   └── ui/
│       ├── mod.rs              # 设置项、快捷键、滚轮、UI 动作
│       ├── i18n.rs             # 14 种界面语言与系统语言识别
│       ├── theme.rs            # 5 套水墨主题与字体/样式
│       ├── titlebar.rs         # 自绘标题栏（拖动手柄）
│       ├── controls.rs         # 底部控制条、进度条
│       ├── overlay.rs          # 水墨背景、音量条、中心播放按钮、通知条
│       ├── settings.rs         # 设置面板（语言/主题/显隐，原子写入）
│       ├── menu.rs             # 自绘右键菜单、轨道/章节/配色/语言子菜单
│       └── icons.rs            # 纯矢量图标（不依赖图标字体）
├── assets/                     # 字体、i18n/locales.json、水墨图标
├── tools/
│   ├── count_code.sh
│   ├── gen_icons.py
│   └── bench_startup.py
└── packaging/
```

### 替换后端

`src/player/backend.rs` 定义：

```rust
pub trait PlayerBackend {
    fn state(&self) -> &PlayerState;
    fn command(&mut self, command: PlayerCommand);
    fn poll(&mut self) -> Vec<PlayerEvent>;
    fn render(&mut self, target: RenderTarget) -> Result<(), String>;
    fn set_viewport(&mut self, width: u32, height: u32);
    fn report_swap(&self);
}
```

UI 只认识 `PlayerState` / `PlayerCommand` / `Track` 等自有类型，不认识 libmpv。新后端只需实现这个 trait，并把视频渲染到当前 OpenGL FBO（`RenderTarget`）。`MockBackend` 用于测试，证明 UI 不依赖 libmpv。

## 性能实测

环境：Ubuntu 24.04、X11、NVIDIA GTX 1070（显示输出）、1080p H.264 单帧视频。

| 指标 | mpv + uosc | Soon Player |
| --- | ---: | ---: |
| 首帧（内部日志） | ~580 ms | **370–430 ms**（单次可见运行，存在波动） |
| 进程 wall（启动→首帧→退出） | ~2141 ms | **~841 ms** |
| 窗口出现 | 首帧前 | **~25–30 ms**（window+display 阶段） |
| 重复打开（单实例命令交接） | — | **2–4 ms**（不含服务端换片/解码） |
| 手写代码 | 11,111 行（uosc Lua + 配置） | **4,696 行** |

结论：

- **代码量**：4,696 / 11,111 = **42.3%**，即减少 **57.7%**，满足“减少 50%”目标。
- **进程 wall**：约 **2.5× 快**，超过“提高 100%”。
- **重复打开**：单实例客户端交接实测 **2–4ms**；已有进程复用窗口/GL/libmpv，只需 `loadfile`。实际换片首帧取决于文件大小和解码，未计入这个 2–4ms。
- **首帧**：比 mpv+uosc 快约 **1.4–1.6×**，但没有达到“首帧快 2×”。原因是 libmpv + OpenGL context/render context 的初始化和首帧解码本身就有约 580ms 的下限；在我们的实测路径里，GL context 约 120–190ms、libmpv render context 约 160ms、libmpv 初始化约 90ms。要首帧快 2×，必须换掉 libmpv/FFmpeg 或使用专用硬件路径，代价是兼容性大幅下降。
- 首帧数据用单次可见运行，因为反复弹窗会影响桌面；正式优化时建议用 `tools/bench_startup.py --direct` 或独立测试机。

`tools/bench_startup.py` 默认在 **Xephyr** 里跑，避免主桌面反复弹窗；Xephyr 是软件/嵌套 GL，不能代表真实显卡性能。正式数字请用 `--direct` 在真实显示上测，并注意会打开可见窗口。

## 代码量检查

```bash
./tools/count_code.sh
```

基线 = 旧 mpv + uosc 归档（uosc Lua 10,680 行 + mpv/input/uosc 配置 431 行 = 11,111 行；归档不随仓库发布，缺失时脚本使用此记录值）；新代码 = `player/src/**/*.rs`。

## 测试

```bash
cd player
cargo test          # 滚轮换算、X11 滚轮去重、命令映射、track-list/chapter-list 解析
cargo build --release
```

已做过的界面/行为检查：

- 真实桌面（NVIDIA）：视频正常渲染、NVDEC、无边框、底部控件、右键中文菜单、空格暂停、拖动窗口不误暂停、`Q` 退出。
- Xephyr 自动化（XTest + 截图）：滚轮调音量与音量条、`Shift` 滚轮 seek、菜单上滚动不改音量、点空白处关菜单不暂停、菜单贴边不出窗口、点按钮后空格仍可用、到末尾重播、播放失败提示、音量上限 200、连续截图不重名、设置保存与多窗口同步、单实例交接与 `PgUp`/`PgDn`、字幕开关、暂停时点菜单即时出现、暂停空闲不空转重绘。
- 多窗口：通过右键菜单“新建窗口”创建第二个独立窗口。
- 启动基准：见上表。

## 已知限制

- Linux 只启用/验证了 X11；Wayland 需要额外启用 winit/glutin 的 wayland feature 并测试（当前依赖里未启用）。
- 没有 OpenSubtitles、缩略图预览、DRM/商业流媒体、HDR 专用 UI。
- 界面设置保存到 `settings.json`，开启「启动时恢复上次播放内容与列表」（默认开启）时退出自动原子保存列表/曲目/进度到 `session.json`，关闭该选项时自动清理。
- 单实例使用本地 socket/named pipe；正常退出会清理 socket；进程被强杀时可能留下 socket 文件，下次启动会通过 `try_overwrite` 覆盖。
- Windows 可见窗口播放交互与 macOS 真机尚未验收；CI 保证三平台构建、11 项单测与打包。
- macOS OpenGL 已废弃；当前能用，但不是长期方案。
- X11 的滚轮按“按下 + 抬起”连发去重（15ms 内的同向整格视为同一格）；如果某种设备把抬起事件延迟到 15ms 以后，一格会算两格。
- 文件对话框在 Linux 走 xdg-desktop-portal；没有 portal 的桌面环境可能需要替换为 GTK 后端。

## 相关文件

- `packaging/linux/install.sh`
- `packaging/windows/build.ps1`
- `packaging/macos/bundle.sh`
- `.github/workflows/build.yml`（项目根目录）
