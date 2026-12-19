use std::collections::HashMap;
use std::fs;
use std::num::NonZeroU32;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use egui_glow::Painter;
use glutin::config::ConfigTemplateBuilder;
use glutin::context::{ContextApi, ContextAttributesBuilder, PossiblyCurrentContext, Version};
use glutin::display::{Display, GetGlDisplay, GlDisplay};
use glutin::prelude::*;
use glutin::surface::{Surface, SurfaceAttributesBuilder, WindowSurface};
use glutin_winit::{DisplayBuilder, GlWindow};
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalPosition;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
#[cfg(target_os = "linux")]
use winit::platform::x11::WindowAttributesExtX11;
use winit::raw_window_handle::HasWindowHandle;
use winit::window::{
    Fullscreen, Icon, ResizeDirection, Window, WindowId, WindowLevel,
};

const WINDOW_ICON_RGBA: &[u8] = include_bytes!("../assets/icons/soon-player-64.rgba");

use crate::backend::libmpv::render::Notify;
use crate::backend::libmpv::LibmpvBackend;
use crate::player::{PlayerBackend, PlayerCommand, PlayerEvent, RenderTarget};
use crate::ipc::{self, IpcRequest};
use crate::ui::{self, UiAction, UiState};

#[derive(Clone, Debug)]
enum UserEvent {
    Wake(WindowId),
    RemoteOpen(IpcRequest),
    FilePicked {
        window: WindowId,
        subtitle: bool,
        path: Option<PathBuf>,
    },
}

/// How long the volume overlay stays up after the wheel or the keyboard changed it.
const VOLUME_HINT: Duration = Duration::from_millis(1200);
/// How long a notice (playback error, screenshot path) stays on screen.
const NOTICE_TIME: Duration = Duration::from_secs(5);

#[derive(Default)]
struct PointerState {
    pressed: Option<PhysicalPosition<f64>>,
    dragged: bool,
    resizing: bool,
    last_release: Option<Instant>,
    last_release_pos: Option<PhysicalPosition<f64>>,
    last_click_replayed: bool,
    cursor: Option<PhysicalPosition<f64>>,
    /// When the last dropped file was opened: files dropped together join one playlist.
    last_drop: Option<Instant>,
    /// The last whole wheel notch, for telling X11's release echo from a second notch.
    last_wheel: Option<(f32, f32, Instant)>,
}

impl PointerState {
    /// X11 reports one wheel notch as a press and a release of button 4/5, and winit
    /// turns both into `MouseWheel`. The release follows the press within microseconds;
    /// a second real notch never comes that fast.
    fn wheel_echo(&mut self, x: f32, y: f32) -> bool {
        if x != 0.0 || y.abs() != 1.0 {
            return false;
        }
        let now = Instant::now();
        let echo = matches!(self.last_wheel, Some((last_x, last_y, at)) if last_x == x && last_y == y && at.elapsed() < Duration::from_millis(15));
        self.last_wheel = Some((x, y, now));
        echo
    }
}

struct WindowState {
    // Drop order matters: libmpv render context and egui painter before GL context.
    backend: Box<dyn PlayerBackend>,
    painter: Painter,
    egui_state: egui_winit::State,
    egui_ctx: egui::Context,
    surface: Surface<WindowSurface>,
    context: PossiblyCurrentContext,
    _display: Arc<Display>,
    gl: Arc<glow::Context>,
    window: Window,
    ui: UiState,
    pointer: PointerState,
    focused: bool,
    on_top: bool,
    picking_file: bool,
    first_frame_reported: bool,
    last_title: String,
    opened_at: Instant,
}

impl WindowState {
    fn new(
        event_loop: &ActiveEventLoop,
        path: Option<String>,
        proxy: EventLoopProxy<UserEvent>,
        opened_at: Instant,
        hidden: bool,
    ) -> Result<Self, String> {
        let timing = std::env::var_os("SOON_TIMING").is_some();
        let mark = |label: &str| {
            if timing {
                eprintln!(
                    "TIMING {label} {:.1} ms",
                    opened_at.elapsed().as_secs_f64() * 1000.0
                );
            }
        };
        let window_icon = Icon::from_rgba(WINDOW_ICON_RGBA.to_vec(), 64, 64).ok();
        let attrs = Window::default_attributes()
            .with_title("Soon Player")
            .with_window_icon(window_icon)
            .with_inner_size(winit::dpi::LogicalSize::new(960.0, 540.0))
            .with_decorations(false)
            .with_visible(!hidden)
            .with_window_level(WindowLevel::Normal);
        #[cfg(target_os = "linux")]
        let attrs = attrs.with_name("soon-player", "soon-player");
        let template = ConfigTemplateBuilder::new();
        let (window, gl_config) = DisplayBuilder::new()
            .with_window_attributes(Some(attrs))
            .build(event_loop, template, |configs| {
                configs
                    .reduce(|acc, config| {
                        if config.num_samples() < acc.num_samples() {
                            config
                        } else {
                            acc
                        }
                    })
                    .expect("no OpenGL config")
            })
            .map_err(|error| format!("创建 OpenGL 窗口失败：{error}"))?;
        let window = window.ok_or_else(|| "glutin 没有创建窗口".to_owned())?;
        mark("window+display");
        let window_id = window.id();
        let notify: Notify = Arc::new(move || {
            let _ = proxy.send_event(UserEvent::Wake(window_id));
        });
        let repaint = notify.clone();
        let mut backend = LibmpvBackend::new_core(notify)?;
        mark("libmpv core");
        let display = Arc::new(gl_config.display());
        let raw_handle = window.window_handle().ok().map(|handle| handle.as_raw());
        #[cfg(target_os = "macos")]
        let gl_version = Version::new(3, 2);
        #[cfg(not(target_os = "macos"))]
        let gl_version = Version::new(3, 3);
        let context_attrs = ContextAttributesBuilder::new()
            .with_context_api(ContextApi::OpenGl(Some(gl_version)))
            .build(raw_handle);
        let not_current = unsafe {
            display
                .create_context(&gl_config, &context_attrs)
                .map_err(|error| format!("创建 OpenGL context 失败：{error}"))?
        };
        let surface_attrs = window
            .build_surface_attributes(SurfaceAttributesBuilder::<WindowSurface>::new())
            .map_err(|error| format!("创建窗口 surface 属性失败：{error}"))?;
        let surface = unsafe {
            display
                .create_window_surface(&gl_config, &surface_attrs)
                .map_err(|error| format!("创建窗口 surface 失败：{error}"))?
        };
        let context = not_current
            .make_current(&surface)
            .map_err(|error| format!("激活 OpenGL context 失败：{error}"))?;
        mark("gl context");
        let gl = Arc::new(unsafe {
            glow::Context::from_loader_function_cstr(|name| display.get_proc_address(name))
        });
        mark("gl loader");

        let mut ui_state = UiState::default();
        ui_state.settings = ui::settings::load();
        let egui_ctx = egui::Context::default();
        // egui asks for more frames through this callback: a menu or tooltip that
        // is about to open, a layer that has to fade, a hint that has expired.
        egui_ctx.set_request_repaint_callback(move |_| repaint());
        ui::configure(&egui_ctx, ui_state.settings.theme);
        let egui_state = egui_winit::State::new(
            egui_ctx.clone(),
            egui::ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            None,
            None,
        );
        mark("egui state");
        let painter = Painter::new(gl.clone(), "", None, false)
            .map_err(|error| format!("创建 egui OpenGL painter 失败：{error}"))?;
        mark("egui painter");
        backend.attach_render(display.clone())?;
        mark("mpv render context");
        if let Some(path) = path {
            backend.command(PlayerCommand::Open(path));
            mark("file command");
        }
        let state = Self {
            backend: Box::new(backend),
            painter,
            egui_state,
            egui_ctx,
            surface,
            context,
            _display: display,
            gl,
            window,
            ui: ui_state,
            pointer: PointerState::default(),
            focused: true,
            on_top: false,
            picking_file: false,
            first_frame_reported: false,
            last_title: String::new(),
            opened_at,
        };
        state.window.request_redraw();
        mark("state");
        Ok(state)
    }

    fn draw(&mut self, event_loop: &ActiveEventLoop, benchmark: bool) -> Vec<UiAction> {
        // Each window has its own GL context. The event loop switches windows,
        // so the context must be made current before any GL/libmpv/egui work.
        if let Err(error) = self.context.make_current(&self.surface) {
            log::error!("make_current failed: {error}");
            return Vec::new();
        }
        let lang = self.ui.settings.language.resolve();
        let strings = lang.strings();
        for event in self.backend.poll() {
            let notice = match event {
                PlayerEvent::Error(message) => Some(message),
                PlayerEvent::ScreenshotSaved(path) => {
                    Some(format!("{}{path}", strings.screenshot_saved))
                }
                PlayerEvent::ScreenshotFailed(err) => {
                    Some(format!("{}{err}", strings.screenshot_failed))
                }
                PlayerEvent::OpenFailed { name, error } => {
                    Some(format!("{}{name}: {error}", strings.cannot_play))
                }
                _ => None,
            };
            if let Some(message) = notice {
                self.ui.notice = Some((message, Instant::now()));
            }
        }
        let player_state = self.backend.state().clone();
        if player_state.title != self.last_title {
            self.last_title = player_state.title.clone();
            let title = if self.last_title.is_empty() {
                "Soon Player".to_owned()
            } else {
                format!("{} - Soon Player", self.last_title)
            };
            self.window.set_title(&title);
        }
        // Expire the transient hints.
        if self
            .ui
            .volume_changed
            .is_some_and(|changed| changed.elapsed() >= VOLUME_HINT)
        {
            self.ui.volume_changed = None;
        }
        if self
            .ui
            .notice
            .as_ref()
            .is_some_and(|(_, shown)| shown.elapsed() >= NOTICE_TIME)
        {
            self.ui.notice = None;
        }
        let mut actions = Vec::new();
        let focused = self.focused;
        let fullscreen = self.window.fullscreen().is_some();
        let menu_open = self.ui.menu_open;
        let settings_open = self.ui.settings_open;
        let ui_settings = self.ui.settings;
        let palette = ui_settings.theme.palette();
        let volume_hint = self.ui.volume_changed.is_some();
        let notice = self.ui.notice.clone();
        let raw_input = self.egui_state.take_egui_input(&self.window);
        // egui tells what is under the pointer from the previous frame, so a layer
        // that has just gone needs one more frame before the widgets under it hover.
        let layers_before = self.egui_ctx.memory(|memory| memory.layer_ids().collect::<Vec<_>>());
        let full_output = self.egui_ctx.run_ui(raw_input, |root_ui| {
            let ctx = root_ui.ctx().clone();
            if settings_open && ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
                self.ui.settings_open = false;
            }
            if !player_state.loaded {
                ui::overlay::ink_background(&ctx, &palette);
            }
            actions.extend(ui::shortcuts(&ctx, menu_open || settings_open));
            ui::titlebar::show(&ctx, &player_state, menu_open, fullscreen, &palette, lang, &mut actions);
            ui::controls::show(&ctx, &player_state, &mut self.ui, menu_open, &ui_settings, &mut actions);
            ui::overlay::volume(
                &ctx,
                &player_state,
                menu_open,
                &ui_settings,
                volume_hint,
                &mut actions,
            );
            ui::overlay::center_play(&ctx, &player_state, &ui_settings, &mut actions);
            ui::menu::show_context_menu(&ctx, &player_state, &mut self.ui, &mut actions);
            ui::settings::show(&ctx, &mut self.ui, &mut actions);
            if let Some((text, _)) = &notice {
                ui::overlay::notice(&ctx, text, &palette);
            }
            if let Some(changed) = self.ui.volume_changed {
                ctx.request_repaint_after(VOLUME_HINT.saturating_sub(changed.elapsed()));
            }
            if let Some((_, shown)) = &self.ui.notice {
                ctx.request_repaint_after(NOTICE_TIME.saturating_sub(shown.elapsed()));
            }
            if !fullscreen {
                let rect = ctx.content_rect();
                let painter = ctx.layer_painter(egui::LayerId::new(
                    egui::Order::Tooltip,
                    egui::Id::unique("window-border"),
                ));
                painter.rect_stroke(
                    rect.shrink(0.5),
                    2.0,
                    egui::Stroke::new(1.0, palette.border_outer),
                    egui::StrokeKind::Inside,
                );
                let (width, color) = if focused {
                    (2.0, palette.border_focused)
                } else {
                    (1.0, palette.border_unfocused)
                };
                painter.rect_stroke(
                    rect.shrink(1.5),
                    2.0,
                    egui::Stroke::new(width, color),
                    egui::StrokeKind::Inside,
                );
            }
            // Last, so egui's own scroll areas (menus) get the wheel before the volume does.
            // With the settings window open, or the pointer over a menu, leave volume alone.
            if !self.ui.settings_open && !(self.ui.menu_open && ctx.is_pointer_over_egui()) {
                actions.extend(ui::wheel(&ctx));
            }
        });
        if self.egui_ctx.memory(|memory| memory.layer_ids().ne(layers_before)) {
            self.egui_ctx.request_repaint();
        }
        let egui::FullOutput {
            platform_output,
            mut textures_delta,
            shapes,
            pixels_per_point,
            ..
        } = full_output;
        self.egui_state
            .handle_platform_output(&self.window, platform_output);
        let clipped = self.egui_ctx.tessellate(shapes, pixels_per_point);

        let size = self.window.inner_size();
        let (width, height) = (size.width.max(1), size.height.max(1));
        self.backend.set_viewport(width, height);
        unsafe {
            use glow::HasContext;
            self.gl.viewport(0, 0, width as i32, height as i32);
            if player_state.loaded {
                self.gl.clear_color(0.0, 0.0, 0.0, 1.0);
            } else {
                let bg = palette.bg_bottom;
                self.gl.clear_color(
                    bg.r() as f32 / 255.0,
                    bg.g() as f32 / 255.0,
                    bg.b() as f32 / 255.0,
                    1.0,
                );
            }
            self.gl.clear(glow::COLOR_BUFFER_BIT);
        }
        if let Err(error) = self.backend.render(RenderTarget {
            fbo: 0,
            width: width as i32,
            height: height as i32,
        }) {
            log::warn!("render failed: {error}");
        }
        self.painter.paint_and_update_textures(
            [width, height],
            pixels_per_point,
            &clipped,
            &mut textures_delta,
        );
        if let Err(error) = self.surface.swap_buffers(&self.context) {
            log::warn!("swap_buffers failed: {error}");
        }
        self.backend.report_swap();

        if !self.first_frame_reported {
            let state = self.backend.state();
            if state.loaded && state.width > 0 {
                self.first_frame_reported = true;
                if benchmark {
                    let elapsed = self.opened_at.elapsed().as_secs_f64() * 1000.0;
                    eprintln!(
                        "FIRST_FRAME_MS {elapsed:.1} size={}x{} hwdec={}",
                        state.width, state.height, state.hwdec
                    );
                    event_loop.exit();
                }
            }
        }
        actions
    }

    fn handle_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        event: &WindowEvent,
        benchmark: bool,
    ) -> Vec<UiAction> {
        if cfg!(target_os = "linux")
            && let WindowEvent::MouseWheel {
                delta: MouseScrollDelta::LineDelta(x, y),
                ..
            } = event
            && self.pointer.wheel_echo(*x, *y)
        {
            return Vec::new();
        }
        let egui_response = if matches!(event, WindowEvent::RedrawRequested) {
            None
        } else {
            Some(self.egui_state.on_window_event(&self.window, event))
        };
        if egui_response.as_ref().is_some_and(|response| response.repaint) {
            self.window.request_redraw();
        }
        let egui_consumed = egui_response
            .as_ref()
            .is_some_and(|response| response.consumed);
        let mut actions = Vec::new();
        match event {
            WindowEvent::CloseRequested => actions.push(UiAction::CloseWindow),
            WindowEvent::Resized(size) => {
                if let (Some(width), Some(height)) = (
                    NonZeroU32::new(size.width.max(1)),
                    NonZeroU32::new(size.height.max(1)),
                ) {
                    let _ = self.surface.resize(&self.context, width, height);
                    self.backend.set_viewport(width.get(), height.get());
                }
                self.window.request_redraw();
            }
            WindowEvent::ScaleFactorChanged { .. } => {
                self.window.request_redraw();
            }
            WindowEvent::Focused(focused) => {
                self.focused = *focused;
                if !*focused {
                    self.pointer.pressed = None;
                    self.pointer.dragged = false;
                    self.pointer.resizing = false;
                    self.ui.seek_target = None;
                }
                self.window.request_redraw();
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.pointer.cursor = Some(*position);
                if let Some(pressed) = self.pointer.pressed {
                    if !self.pointer.dragged
                        && !self.pointer.resizing
                        && self.window.fullscreen().is_none()
                    {
                        let scale = self.window.scale_factor();
                        let dx = position.x - pressed.x;
                        let dy = position.y - pressed.y;
                        if dx * dx + dy * dy > (4.0 * scale) * (4.0 * scale) {
                            // Clear press state immediately: the WM grabs the pointer and
                            // commonly swallows the matching ButtonRelease event.
                            self.pointer.pressed = None;
                            self.pointer.dragged = false;
                            let _ = self.window.drag_window();
                        }
                    }
                }
            }
            WindowEvent::MouseInput {
                state,
                button,
                ..
            } => {
                if *state == ElementState::Pressed {
                    match button {
                        MouseButton::Left if !egui_consumed => {
                            self.pointer.pressed = None;
                            self.pointer.dragged = false;
                            self.pointer.resizing = false;
                            // A click on the video only closes an open context
                            // menu; it must not pause the video as well.
                            let pos = self.pointer.cursor.filter(|_| !self.ui.menu_open);
                            if let Some(pos) = pos {
                                let size = self.window.inner_size();
                                let margin = 6.0 * self.window.scale_factor();
                                let direction = if self.window.fullscreen().is_none() {
                                    edge_direction(pos, size.width as f64, size.height as f64, margin)
                                } else {
                                    None
                                };
                                if let Some(direction) = direction {
                                    self.pointer.resizing = true;
                                    let _ = self.window.drag_resize_window(direction);
                                } else {
                                    self.pointer.pressed = Some(pos);
                                }
                            }
                        }
                        MouseButton::Middle => actions.push(UiAction::ToggleFullscreen),
                        MouseButton::Right
                            if !self.ui.settings_open
                                && (!egui_consumed || !self.ui.menu_open) =>
                        {
                            let scale = self.window.scale_factor();
                            let pos = self
                                .pointer
                                .cursor
                                .map(|p| egui::pos2((p.x / scale) as f32, (p.y / scale) as f32))
                                .unwrap_or(egui::Pos2::ZERO);
                            self.ui.open_menu(pos);
                            self.window.request_redraw();
                        }
                        _ => {}
                    }
                } else if *state == ElementState::Released {
                    match button {
                        MouseButton::Left => {
                            self.pointer.resizing = false;
                            if let Some(pressed) = self.pointer.pressed.take() {
                                let was_drag = self.pointer.dragged;
                                self.pointer.dragged = false;
                                if !was_drag {
                                    let now = Instant::now();
                                    let scale = self.window.scale_factor();
                                    let near = |last: PhysicalPosition<f64>| {
                                        let dx = pressed.x - last.x;
                                        let dy = pressed.y - last.y;
                                        dx * dx + dy * dy <= (8.0 * scale) * (8.0 * scale)
                                    };
                                    let double = self
                                        .pointer
                                        .last_release
                                        .is_some_and(|last| now.duration_since(last) < Duration::from_millis(350))
                                        && self.pointer.last_release_pos.is_some_and(|last| near(last));
                                    let loaded = self.backend.state().loaded;
                                    if double {
                                        if loaded && !self.pointer.last_click_replayed {
                                            actions.push(UiAction::Player(PlayerCommand::TogglePause));
                                        }
                                        actions.push(UiAction::ToggleFullscreen);
                                        self.pointer.last_release = None;
                                        self.pointer.last_release_pos = None;
                                        self.pointer.last_click_replayed = false;
                                    } else {
                                        self.pointer.last_click_replayed = loaded && self.backend.state().eof;
                                        if loaded {
                                            actions.push(UiAction::Player(PlayerCommand::TogglePause));
                                        }
                                        self.pointer.last_release = Some(now);
                                        self.pointer.last_release_pos = Some(pressed);
                                    }
                                }
                            }
                        }
                        MouseButton::Middle => {}
                        _ => {}
                    }
                }
            }
            WindowEvent::DroppedFile(path) => {
                // Files dropped together become one playlist; a separate drop replaces it.
                let append = self
                    .pointer
                    .last_drop
                    .is_some_and(|last| last.elapsed() < Duration::from_secs(1));
                self.pointer.last_drop = Some(Instant::now());
                let path = path.to_string_lossy().into_owned();
                let command = if append {
                    PlayerCommand::OpenAdd(path)
                } else {
                    PlayerCommand::Open(path)
                };
                self.backend.command(command);
                self.window.request_redraw();
            }
            WindowEvent::HoveredFileCancelled => self.pointer.last_drop = None,
            WindowEvent::RedrawRequested => {
                actions.extend(self.draw(event_loop, benchmark));
            }
            _ => {}
        }
        actions
    }
}

fn edge_direction(
    pos: PhysicalPosition<f64>,
    width: f64,
    height: f64,
    margin: f64,
) -> Option<ResizeDirection> {
    let left = pos.x <= margin;
    let right = pos.x >= width - margin;
    let top = pos.y <= margin;
    let bottom = pos.y >= height - margin;
    match (left, right, top, bottom) {
        (true, _, true, _) => Some(ResizeDirection::NorthWest),
        (_, true, true, _) => Some(ResizeDirection::NorthEast),
        (true, _, _, true) => Some(ResizeDirection::SouthWest),
        (_, true, _, true) => Some(ResizeDirection::SouthEast),
        (true, _, _, _) => Some(ResizeDirection::West),
        (_, true, _, _) => Some(ResizeDirection::East),
        (_, _, true, _) => Some(ResizeDirection::North),
        (_, _, _, true) => Some(ResizeDirection::South),
        _ => None,
    }
}

impl Drop for WindowState {
    fn drop(&mut self) {
        let _ = self.context.make_current(&self.surface);
        self.painter.destroy();
    }
}

struct App {
    windows: HashMap<WindowId, WindowState>,
    pending_paths: Vec<String>,
    benchmark: bool,
    proxy: EventLoopProxy<UserEvent>,
    start: Instant,
    hidden: bool,
    active_window: Option<WindowId>,
}

impl App {
    fn handle_actions(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: WindowId,
        actions: Vec<UiAction>,
    ) {
        for action in actions {
            match action {
                UiAction::Player(command) => {
                    if let Some(state) = self.windows.get_mut(&window_id) {
                        let shows_volume = matches!(
                            command,
                            PlayerCommand::AddVolume(_) | PlayerCommand::ToggleMute
                        );
                        let eof = state.backend.state().eof;
                        match command {
                            // At the end of a file, "play" starts it over instead of doing nothing.
                            PlayerCommand::TogglePause if eof => {
                                state.backend.command(PlayerCommand::SeekAbsolute(0.0));
                                state.backend.command(PlayerCommand::SetPaused(false));
                            }
                            command => state.backend.command(command),
                        }
                        if shows_volume {
                            state.ui.volume_changed = Some(Instant::now());
                        }
                        state.window.request_redraw();
                    }
                }
                UiAction::OpenFile => self.pick_file(window_id, false),
                UiAction::LoadSubtitle => self.pick_file(window_id, true),
                UiAction::NewWindow => {
                    match WindowState::new(event_loop, None, self.proxy.clone(), self.start, self.hidden) {
                        Ok(state) => {
                            let window_id = state.window.id();
                            self.windows.insert(window_id, state);
                            self.active_window = Some(window_id);
                            if let Some(state) = self.windows.get(&window_id) {
                                state.window.request_redraw();
                            }
                        }
                        Err(error) => eprintln!("新建窗口失败：{error}"),
                    }
                }
                UiAction::CloseWindow => {
                    self.windows.remove(&window_id);
                    if self.active_window == Some(window_id) {
                        self.active_window = self.windows.keys().next().copied();
                    }
                    if self.windows.is_empty() {
                        event_loop.exit();
                    }
                }
                UiAction::Minimize => {
                    if let Some(state) = self.windows.get(&window_id) {
                        state.window.set_minimized(true);
                    }
                }
                UiAction::ToggleMaximize => {
                    if let Some(state) = self.windows.get(&window_id) {
                        let maximized = state.window.is_maximized();
                        state.window.set_maximized(!maximized);
                    }
                }
                UiAction::ToggleFullscreen => {
                    if let Some(state) = self.windows.get(&window_id) {
                        if state.window.fullscreen().is_some() {
                            state.window.set_fullscreen(None);
                        } else {
                            state
                                .window
                                .set_fullscreen(Some(Fullscreen::Borderless(None)));
                        }
                        state.window.request_redraw();
                    }
                }
                UiAction::ExitFullscreen => {
                    if let Some(state) = self.windows.get(&window_id) {
                        state.window.set_fullscreen(None);
                        state.window.request_redraw();
                    }
                }
                UiAction::ToggleOnTop => {
                    if let Some(state) = self.windows.get_mut(&window_id) {
                        state.on_top = !state.on_top;
                        state.window.set_window_level(if state.on_top {
                            WindowLevel::AlwaysOnTop
                        } else {
                            WindowLevel::Normal
                        });
                        state.window.request_redraw();
                    }
                }
                UiAction::Screenshot => {
                    if let Some(state) = self.windows.get_mut(&window_id) {
                        if state.backend.state().loaded {
                            let path = screenshot_path();
                            state.backend.command(PlayerCommand::Screenshot(path));
                        } else {
                            // mpv would fail, so do not claim the file was written.
                            let msg = state.ui.settings.language.resolve().strings().no_video_playing.clone();
                            state.ui.notice = Some((msg, Instant::now()));
                        }
                        state.window.request_redraw();
                    }
                }
                UiAction::OpenSettings => {
                    if let Some(state) = self.windows.get_mut(&window_id) {
                        state.ui.settings_open = !state.ui.settings_open;
                        if state.ui.settings_open {
                            state.ui.menu_open = false;
                        }
                        state.window.request_redraw();
                    }
                }
                UiAction::SettingsChanged(settings) => {
                    for state in self.windows.values_mut() {
                        state.ui.settings = settings;
                        ui::apply_theme(&state.egui_ctx, settings.theme);
                        state.window.request_redraw();
                    }
                }
                UiAction::SetTheme(theme) => {
                    if let Some(state) = self.windows.get(&window_id) {
                        let mut updated = state.ui.settings;
                        updated.theme = theme;
                        ui::settings::save(&updated);
                        for state in self.windows.values_mut() {
                            state.ui.settings.theme = theme;
                            ui::apply_theme(&state.egui_ctx, theme);
                            state.window.request_redraw();
                        }
                    }
                }
                UiAction::SetLanguage(language) => {
                    if let Some(state) = self.windows.get(&window_id) {
                        let mut updated = state.ui.settings;
                        updated.language = language;
                        ui::settings::save(&updated);
                        for state in self.windows.values_mut() {
                            state.ui.settings.language = language;
                            state.window.request_redraw();
                        }
                    }
                }
                UiAction::DragWindow => {
                    if let Some(state) = self.windows.get(&window_id) {
                        let _ = state.window.drag_window();
                    }
                }
                UiAction::Quit => event_loop.exit(),
            }
        }
    }
}

fn screenshot_path() -> String {
    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .unwrap_or_else(|_| ".".to_owned());
    let dir = PathBuf::from(home).join("Pictures");
    let _ = fs::create_dir_all(&dir);
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or(0);
    dir.join(format!("soon-player-{stamp}.png"))
        .to_string_lossy()
        .into_owned()
}

fn resolve_cli_path(arg: &str) -> String {
    if arg.contains("://") {
        return arg.to_owned();
    }
    let path = PathBuf::from(arg);
    if path.is_absolute() {
        return arg.to_owned();
    }
    std::env::current_dir()
        .map(|cwd| cwd.join(&path).to_string_lossy().into_owned())
        .unwrap_or_else(|_| arg.to_owned())
}

impl App {
    fn pick_file(&mut self, window: WindowId, subtitle: bool) {
        let Some(state) = self.windows.get_mut(&window) else {
            return;
        };
        if state.picking_file {
            return;
        }
        state.picking_file = true;
        let strings = state.ui.settings.language.resolve().strings();
        // The dialog runs on its own thread, so video and UI keep going while it is open.
        let proxy = self.proxy.clone();
        std::thread::spawn(move || {
            let dialog = rfd::FileDialog::new();
            let path = if subtitle {
                dialog
                    .add_filter(&strings.filter_subtitle, &["ass", "ssa", "srt", "vtt", "sup"])
                    .pick_file()
            } else {
                dialog
                    .add_filter(&strings.filter_video, &["mp4", "mkv", "avi", "webm", "mov", "ts", "m2ts"])
                    .add_filter(&strings.filter_all, &["*"])
                    .pick_file()
            };
            let _ = proxy.send_event(UserEvent::FilePicked {
                window,
                subtitle,
                path,
            });
        });
    }

    fn handle_remote_open(&mut self, event_loop: &ActiveEventLoop, request: IpcRequest) {
        let target = if request.new_window {
            None
        } else {
            self.active_window
                .or_else(|| self.windows.keys().next().copied())
        };
        if let Some(window_id) = target {
            if let Some(state) = self.windows.get_mut(&window_id) {
                if let Some(first) = request.paths.first() {
                    state.backend.command(PlayerCommand::Open(first.clone()));
                    for path in request.paths.iter().skip(1) {
                        state.backend.command(PlayerCommand::OpenAdd(path.clone()));
                    }
                }
                state.window.focus_window();
                state.window.request_redraw();
                self.active_window = Some(window_id);
                return;
            }
        }
        match WindowState::new(
            event_loop,
            request.paths.first().cloned(),
            self.proxy.clone(),
            self.start,
            self.hidden,
        ) {
            Ok(mut state) => {
                for path in request.paths.iter().skip(1) {
                    state.backend.command(PlayerCommand::OpenAdd(path.clone()));
                }
                let window_id = state.window.id();
                state.window.focus_window();
                self.windows.insert(window_id, state);
                self.active_window = Some(window_id);
                if let Some(state) = self.windows.get(&window_id) {
                    state.window.request_redraw();
                }
            }
            Err(error) => eprintln!("远程打开窗口失败：{error}"),
        }
    }
}

impl ApplicationHandler<UserEvent> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if !self.windows.is_empty() {
            return;
        }
        let mut paths = std::mem::take(&mut self.pending_paths);
        let first = if paths.is_empty() { None } else { Some(paths.remove(0)) };
        match WindowState::new(event_loop, first, self.proxy.clone(), self.start, self.hidden) {
            Ok(state) => {
                let window_id = state.window.id();
                self.windows.insert(window_id, state);
                self.active_window = Some(window_id);
                if let Some(state) = self.windows.get(&window_id) {
                    state.window.request_redraw();
                }
            }
            Err(error) => {
                eprintln!("启动失败：{error}");
                if !self.hidden && !self.benchmark {
                    rfd::MessageDialog::new()
                        .set_level(rfd::MessageLevel::Error)
                        .set_title("Soon Player")
                        .set_description(&error)
                        .show();
                }
                event_loop.exit();
                return;
            }
        }
        for path in paths {
            if let Ok(state) =
                WindowState::new(event_loop, Some(path), self.proxy.clone(), self.start, self.hidden)
            {
                let window_id = state.window.id();
                self.windows.insert(window_id, state);
                self.active_window = Some(window_id);
                if let Some(state) = self.windows.get(&window_id) {
                    state.window.request_redraw();
                }
            }
        }
    }

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, event: UserEvent) {
        match event {
            UserEvent::Wake(window_id) => {
                if let Some(state) = self.windows.get(&window_id) {
                    state.window.request_redraw();
                }
            }
            UserEvent::RemoteOpen(request) => self.handle_remote_open(_event_loop, request),
            UserEvent::FilePicked {
                window,
                subtitle,
                path,
            } => {
                if let Some(state) = self.windows.get_mut(&window) {
                    state.picking_file = false;
                    if let Some(path) = path {
                        let path = path.to_string_lossy().into_owned();
                        let command = if subtitle {
                            PlayerCommand::AddSubtitle(path)
                        } else {
                            PlayerCommand::Open(path)
                        };
                        state.backend.command(command);
                        state.window.request_redraw();
                    }
                }
            }
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        if matches!(&event, WindowEvent::Focused(true)) {
            self.active_window = Some(window_id);
        }
        let Some(state) = self.windows.get_mut(&window_id) else {
            return;
        };
        let actions = state.handle_event(event_loop, &event, self.benchmark);
        self.handle_actions(event_loop, window_id, actions);
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        // Event-driven: video frames and input wake us through EventLoopProxy.
    }
}

pub fn run() {
    env_logger::init();
    let args: Vec<String> = std::env::args().collect();
    let benchmark = args.iter().any(|arg| arg == "--benchmark-first-frame");
    let hidden = args.iter().any(|arg| arg == "--hidden");
    let new_window = args.iter().any(|arg| arg == "--new-window");
    let no_single_instance = args.iter().any(|arg| arg == "--no-single-instance");
    let pending_paths: Vec<String> = args
        .iter()
        .skip(1)
        .filter(|arg| !arg.starts_with("--"))
        .map(|arg| resolve_cli_path(arg))
        .collect();
    let request = IpcRequest {
        paths: pending_paths.clone(),
        new_window: new_window || pending_paths.is_empty(),
    };
    if !no_single_instance {
        match ipc::send(&request) {
            Ok(true) => return,
            Ok(false) => {}
            Err(error) => eprintln!("单实例 IPC 不可用：{error}"),
        }
    }
    let event_loop = EventLoop::<UserEvent>::with_user_event()
        .build()
        .expect("create event loop");
    let proxy = event_loop.create_proxy();
    let mut is_server = false;
    if !no_single_instance {
        let handler = Arc::new({
            let proxy = proxy.clone();
            move |request| {
                let _ = proxy.send_event(UserEvent::RemoteOpen(request));
            }
        });
        match ipc::start_server(handler) {
            Ok(()) => is_server = true,
            Err(error) => {
                // Another process may have won the bind race; try handing the request to it.
                if matches!(ipc::send(&request), Ok(true)) {
                    return;
                }
                eprintln!("单实例监听失败：{error}");
            }
        }
    }
    event_loop.set_control_flow(ControlFlow::Wait);
    let mut app = App {
        windows: HashMap::new(),
        pending_paths,
        benchmark,
        proxy,
        start: Instant::now(),
        hidden,
        active_window: None,
    };
    let _ = event_loop.run_app(&mut app);
    if is_server {
        ipc::cleanup();
    }
}

#[cfg(test)]
mod tests {
    use super::{resolve_cli_path, PointerState};

    #[test]
    fn x11_wheel_release_is_an_echo_but_a_new_notch_is_not() {
        let mut pointer = PointerState::default();
        // The press, then the release of the same notch that X11 reports right after.
        assert!(!pointer.wheel_echo(0.0, 1.0));
        assert!(pointer.wheel_echo(0.0, 1.0));
        // A notch in the other direction, or a partial one, is always real.
        assert!(!pointer.wheel_echo(0.0, -1.0));
        assert!(!pointer.wheel_echo(0.0, 0.25));
        assert!(!pointer.wheel_echo(0.0, 0.25));
        std::thread::sleep(std::time::Duration::from_millis(20));
        // The next notch of a quick flick still counts.
        assert!(!pointer.wheel_echo(0.0, -1.0));
    }

    #[test]
    fn resolves_relative_cli_paths_but_keeps_urls_and_absolute_paths() {
        assert_eq!(resolve_cli_path("https://example.com/a.mp4"), "https://example.com/a.mp4");
        assert_eq!(resolve_cli_path("file:///tmp/a.mp4"), "file:///tmp/a.mp4");
        let absolute = if cfg!(windows) { r"C:\a\video.mp4" } else { "/tmp/a.mp4" };
        assert_eq!(resolve_cli_path(absolute), absolute);
        let resolved = resolve_cli_path("video.mp4");
        assert!(std::path::Path::new(&resolved).is_absolute());
        assert!(resolved.ends_with("video.mp4"));
    }
}
