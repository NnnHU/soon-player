# Soon Player 构建、系统文件与发布指南

本文档汇总三平台本地构建、系统文件分布、Linux 安装卸载以及 GitHub Actions 自动编译发布流程。

---

## 1. 环境要求与本地构建

- Rust 1.95+（Edition 2024）
- 运行时需要对应平台的 `libmpv` 动态库（编译期无需 `libmpv-dev` 头文件，因采用 `libloading` 动态加载）：
  - **Linux**：`libmpv.so.2`（Ubuntu/Debian：`sudo apt install mpv` 或 `libmpv2`；编译依赖：`libx11-dev libgl1-mesa-dev libegl1-mesa-dev`）
  - **Windows**：从官方 mpv Windows 构建提取 `mpv-2.dll`（或 `libmpv-2.dll`），置于 `soon-player.exe` 同目录或系统 `PATH`（`main` CI 生成的发布 zip 会自动内置）
  - **macOS**：安装 Homebrew `mpv` 提供 `libmpv.dylib`，或在打包时指定 `LIBMPV_DYLIB`

### 常用开发命令

```bash
cd player

# 单元测试（11 项，零外部库依赖，可在无 libmpv 环境直接跑通）
cargo test --release

# 发布构建（输出 player/target/release/soon-player）
cargo build --release

# 跨平台编译检查（需已安装对应 rustup target）
cargo check --target x86_64-pc-windows-gnu
cargo check --target aarch64-apple-darwin

# 代码行数基线检查（目标 ≤ 基线 50% / 5,555 行）
bash tools/count_code.sh

# 如需修改或重生成全套水墨图标（需 python3-cairo + Pillow）
python3 tools/gen_icons.py
```

---

## 2. 三平台安装与打包

### Linux（用户级安装，无需 sudo）

```bash
cd player
./packaging/linux/install.sh
```

安装脚本会自动完成：
1. 检查系统 `libmpv.so` 是否就绪并执行 `cargo build --release`；
2. 安装可执行文件到 `~/.local/bin/soon-player`；
3. 安装 SVG / 256px PNG / 512px PNG 图标到 `~/.local/share/icons/hicolor/`；
4. 安装 `~/.local/share/applications/soon-player.desktop`（先删后写并写入 PNG 绝对路径，避免桌面缓存不刷新）；
5. 自动清理历史遗留的 `soon` / `soon.desktop`，并在存在桌面快捷方式时刷新为 `~/Desktop/Soon Player.desktop`；
6. 刷新 `update-desktop-database` 与 `gtk-update-icon-cache`。

卸载：

```bash
./player/packaging/linux/uninstall.sh          # 卸载程序、图标与桌面快捷方式
./player/packaging/linux/uninstall.sh --purge  # 同时删除 ~/.config/soon-player
```

> 提示：若 GNOME 应用列表（X11）因内存纹理缓存未立即显示新图标，按 `Alt+F2` 输入 `r` 回车重载 GNOME Shell 即可（不会关闭已打开窗口）。

### Windows

```powershell
cd player
.\packaging\windows\build.ps1 -LibmpvDll "C:\path\to\mpv-2.dll"
```

将在 `player/dist/soon-player-windows.zip` 生成便携包（含 `soon-player.exe`、`soon-player.ico` 与 `mpv-2.dll`）。

### macOS

```bash
cd player
LIBMPV_DYLIB=/opt/homebrew/lib/libmpv.dylib ./packaging/macos/bundle.sh
open "dist/Soon Player.app"
```

脚本会利用系统自带 `sips` 和 `iconutil` 将 `assets/icons/soon-player.png` 自动转换为 `Soon Player.app/Contents/Resources/soon-player.icns`；如未设置 `LIBMPV_DYLIB`，应用启动时将自动查找系统 / Homebrew 路径下的 `libmpv.dylib`。

---

## 3. 各平台系统文件清单

| 数据类型 | Linux | Windows | macOS |
| --- | --- | --- | --- |
| 可执行程序 | `~/.local/bin/soon-player` | `soon-player.exe` | `Soon Player.app/Contents/MacOS/soon-player` |
| 桌面入口 | `~/.local/share/applications/soon-player.desktop` | — | `Soon Player.app/Contents/Info.plist` |
| 应用图标 | `~/.local/share/icons/hicolor/*/apps/soon-player.*` | `.exe` 内嵌图标资源 + 运行时窗口图标 | `Soon Player.app/Contents/Resources/soon-player.icns` |
| 配置文件 | `$XDG_CONFIG_HOME/soon-player/settings.json`（默认 `~/.config/soon-player/settings.json`） | `%APPDATA%\soon-player\settings.json` | `~/.config/soon-player/settings.json` |
| 单实例通信 | `$XDG_RUNTIME_DIR/soon-player-$USER.sock`（`0600`） | Named Pipe `soon-player-<USER>` | `/tmp/soon-player-$USER.sock`（`0600`） |
| 截图输出 | `~/Pictures/soon-player-<epoch_ms>.png` | `%USERPROFILE%\Pictures\soon-player-<epoch_ms>.png` | `~/Pictures/soon-player-<epoch_ms>.png` |

---

## 4. 上传 GitHub 与自动编译发布

项目已配置 [.github/workflows/build.yml](../.github/workflows/build.yml)：

- **每次 `push` / `pull_request` / 手动触发**：在 `ubuntu-24.04`、`windows-latest` 上执行 `cargo build --release`、`cargo test --release` 并打包（Linux `tar.gz` + Ubuntu/Debian `.deb`，Windows `.zip`）；`macos-latest` 作为单独任务构建打包（GitHub 的 macOS arm64 机器可能因容量限制排队较久）。
- **推送 `v*` 标签（如 `v0.1.0`）**：Linux + Windows 构建完成后即运行 `release` 任务创建 **GitHub Release**（附 Linux `.tar.gz`、`.deb`、Windows `.zip`，自动生成 Release Notes）；macOS 任务完成后由 `release-macos` 任务把 `soon-player-macos.zip` 补上传到同一 Release，不需要等 macOS 排队。

### 首次上传步骤

```bash
cd soon

git init -b main
git add .
git status                 # 确认未包含 player/target/、player/dist/、.zcode/
git commit -m "feat: initial Soon Player release"
git remote add origin https://github.com/<你的用户名>/<仓库名>.git
git push -u origin main

# 如需自动发布一个 GitHub Release：
git tag v0.1.0
git push origin v0.1.0
```

> 说明：CI 构建的 `soon-player-windows-x86_64.zip` 会自动拉取 `shinchiro/mpv-winbuild-cmake` 最新非 v3 的 `x86_64` 官方构建并内置 `libmpv-2.dll`（连同 `LICENSE.txt` 与 `THIRD_PARTY_LICENSES.txt`），Windows 用户解压后双击 `soon-player.exe` 即可直接播放；Linux（`.deb` 自动声明 `Depends: libmpv2`）与 macOS（需安装 Homebrew `mpv`）仍由系统提供 `libmpv`。

---

## 5. 调试环境变量

| 环境变量 | 说明 |
| --- | --- |
| `RUST_LOG=warn\|info\|debug` | 控制播放器自身日志级别 |
| `SOON_MPV_LOG=warn\|info\|debug\|v` | 将 `libmpv` 内部日志转发到 `stderr`，排查硬解或渲染问题 |
| `SOON_TIMING=1` | 输出启动各阶段耗时（配合 `--benchmark-first-frame` 可测首帧耗时） |

---

## 6. 当前跨平台验证状态与已知限制

- **Linux X11**：已在本机完整构建、运行、测试并安装。
- **Windows**：交叉 `cargo check` 通过；已在真机通过编译、11 项单测与 `--hidden` 无窗口启动（libmpv / OpenGL 3.3 / Named Pipe）；可见窗口播放交互仍待真机验收。
- **macOS**：交叉 `cargo check` 通过；CI 已构建打包 `Soon Player.app`（arm64），**尚未在 macOS 真机验收**。
- **已知限制**：
  - Linux 仅启用 X11（未启用 Wayland feature）；
  - macOS OpenGL 已被 Apple 标记废弃，长期可迁移至 Metal/wgpu；
  - 暂不提供播放列表侧栏、记忆播放位置、在线字幕与 HDR 专用界面。
