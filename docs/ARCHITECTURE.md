# Soon Player 架构与开发说明

本文档面向需要阅读、修改或扩展 Soon Player 源码的开发者，介绍模块分层、线程模型、主题与国际化设计以及后端替换方式。

---

## 1. 模块分层

`player/src/` 共 19 个 Rust 源文件（总计 4,696 行），按职责严格划分为四层：

| 模块 | 职责 |
| --- | --- |
| `main.rs` | 极简入口，直接委托 `app::run()` |
| `app.rs` | `winit` 事件循环（`ApplicationHandler`）、多窗口 `HashMap<WindowId, WindowState>`、OpenGL 上下文切换、鼠标/键盘/拖放输入、动作分发、窗口图标与 X11 `WM_CLASS` |
| `ipc.rs` | 单实例本地通信（Unix Domain Socket / Windows Named Pipe），JSON 行协议 `{paths, new_window}`，`0600` 权限、2 秒读写超时、16 并发连接上限 |
| `probe.rs` | 零依赖纯 Rust 媒体头时长探测（WAV/FLAC/MP4/OGG/MP3）+ `ffprobe` 回退与单一持久化后台队列 |
| `player/backend.rs` | **后端抽象边界**：`PlayerState`、`PlayerCommand`、`PlayerEvent`、`RenderTarget`、`PlayerBackend` trait 与无依赖测试桩 `MockBackend` |
| `backend/libmpv/` | 首个后端实现：`ffi.rs`（`libloading` 最小 C ABI）、`mod.rs`（客户端线程、属性监听、异步命令与回复）、`render.rs`（`mpv_render_context` OpenGL 集成） |
| `ui/` | 纯 `egui` 自绘前端：`mod.rs`（配置结构/快捷键/滚轮）、`i18n.rs`（14 语言国际化）、`theme.rs`（5 套水墨配色）、`titlebar.rs`、`controls.rs`、`overlay.rs`（水墨山水背景/音量条/中心按钮/通知）、`menu.rs`、`settings.rs`、`icons.rs` |

核心边界约束：**`ui/` 与 `app.rs` 的业务层只依赖 `player/backend.rs` 定义的自有类型，绝不引入 `libmpv` 符号或类型。**

---

## 2. 线程模型与 libmpv 契约

`libmpv` 的 `vo=libmpv` 要求渲染线程绝不能阻塞等待 mpv core 锁（否则触发 200ms 超时、黑屏或画面冻住）。因此 Soon Player 严格分离渲染线程与 mpv 客户端线程：

```mermaid
flowchart LR
    UI["winit 主线程 / 渲染线程 (app.rs)"]
    Shared["Shared (Mutex state/events/commands + revision)"]
    Client["soon-player-mpv 独立线程 (backend/libmpv/mod.rs)"]
    Core["libmpv Core"]
    GL["OpenGL FBO (mpv_render_context)"]

    UI -->|"command() + mpv_wakeup"| Shared
    Shared -->|"读取命令队列"| Client
    Client -->|"mpv_command_async / wait_event(-1)"| Core
    Core -->|"observe_property / END_FILE / COMMAND_REPLY"| Client
    Client -->|"更新 state/events + Notify(Wake)"| Shared
    Shared -->|"poll() 按 revision 拷贝"| UI
    UI -->|"mpv_render_context_render / report_swap"| GL
```

关键不变量：
1. **渲染线程只调渲染 API**：主线程只能调 `mpv_render_context_render`、`mpv_render_context_report_swap` 和非阻塞的 `mpv_wakeup`。
2. **所有状态由 mpv 推送**：客户端线程通过 `mpv_observe_property` 监听 17 个属性（含 `time-pos`、`duration`、`volume`、`speed`、`pause`、`mute`、`eof-reached`、`idle-active`、`width`、`height`、`hwdec-current`、`path`、`media-title`、`track-list`、`chapter-list`、`playlist`、`playlist-pos`）。
3. **重绘驱动**：`egui_ctx.set_request_repaint_callback` 与 `mpv_render_context_set_update_callback` 均通过 `EventLoopProxy::send_event(UserEvent::Wake(window_id))` 唤醒窗口，暂停空闲时零轮询。
4. **安全析构顺序**：`WindowState::drop` 先激活窗口 GL 上下文并显式调用 `self.painter.destroy()`，随后按字段顺序先析构 `backend`（释放 `mpv_render_context` 与 `mpv_terminate_destroy`），最后销毁 GL surface 与 context。
5. **独立文件对话框线程**：`Ctrl+O` / 加载字幕在后台线程调用 `rfd::FileDialog`，完成后发 `UserEvent::FilePicked`，播放不卡顿，且由 `picking_file` 标志防止重复弹窗。

---

## 3. 替换播放后端

如需将播放内核替换为 FFmpeg、GStreamer 或自研解码器，只需在 `player/src/backend/` 下实现 `PlayerBackend` trait：

```rust
pub trait PlayerBackend {
    fn state(&self) -> &PlayerState;
    fn command(&mut self, command: PlayerCommand);
    fn poll(&mut self) -> Vec<PlayerEvent>;
    fn render(&mut self, target: RenderTarget) -> Result<(), String>;
    fn set_viewport(&mut self, width: u32, height: u32);
    fn report_swap(&self) {}
}
```

- 视频帧渲染到调用方提供的 OpenGL `RenderTarget { fbo, width, height }` 即可无缝叠加整个水墨 `egui` 界面。
- 事件通知（如截图成败、播放失败）通过结构化 `PlayerEvent` 上报，UI 会自动按当前语言格式化提示。

---

## 4. 水墨主题、双语与持久化设计

### 水墨主题（`ui/theme.rs` + `ui/overlay.rs`）
- `InkTheme` 定义 5 套传统配色：`Songyan`（松烟墨·暗）、`Qinglv`（青绿山水·暗）、`Xuanzhi`（宣纸淡墨·亮）、`Yanzhi`（胭脂夜雨·暗）、`Yuebai`（月白瓷青·亮）。
- 每套配色生成统一的 `ThemePalette`，同步控制空窗口水墨山水（渐变宣纸/墨底、淡月、三层远中近山峦、云岚、水波、朱砂「瞬」字小印）、飞白圆环中心按钮、标题栏、控制条、音量条、右键菜单、通知条及窗口聚焦边框。
- 视频加载后自动隐藏水墨山水背景并将 GL 清屏色切回纯黑，不干扰观影。

### 多语言国际化（`ui/i18n.rs` + `assets/i18n/locales.json`）
- `Language` 支持 `Auto`（默认）及 14 种主流语言（简体中文、繁體中文、English、日本語、Español、Français、Deutsch、Português、Русский、Italiano、Türkçe、Polski、Nederlands、Bahasa Indonesia）。
- 全部翻译词条统一存放在 `player/assets/i18n/locales.json`，编译期通过 `include_str!` 嵌入并在首次访问时解析缓存到 `OnceLock<LocaleBundle>`，便于社区贡献新语言且渲染期零堆分配。
- `Auto` 启动时通过 `OnceLock` 检测一次系统语言：Linux/macOS 读取 `LC_ALL` → `LC_MESSAGES` → `LANG` → `LANGUAGE`，Windows 调用 `GetUserDefaultUILanguage()` 自动映射对应语言（含简/繁区分）。
- 设置窗口使用固定 `Id::unique("settings-window")`，切换语言不漂移。

### 配置持久化（`ui/settings.rs`）
- `ControlSettings`（`language`、`theme` + 12 个控制项 bool）带 `#[serde(default)]` 向后兼容。
- 写入时先写同目录临时文件 `settings.json.tmp.<pid>` 再 `fs::rename` 原子替换，防止异常退出损坏配置。

---

## 5. 图标生成流水线

全部应用图标资产由 [player/tools/gen_icons.py](../player/tools/gen_icons.py)（基于 PyCairo + Pillow）统一生成至 `player/assets/icons/`：

- `soon-player.svg`：纯矢量图标（「瞬」字印文由 `Noto Serif CJK SC Bold` 提取为 `<path>`，无运行时字体依赖）
- `soon-player.png`（512×512）与 `soon-player-256.png`（256×256）
- `soon-player.ico`（Windows 多尺寸 16–256px）
- `soon-player-64.rgba`（64×64 原始 RGBA，16 KB，编译期嵌入 `app.rs` 供 `winit` 运行时窗口图标直接使用，无需引入图像解码依赖）
