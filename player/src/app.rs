use std::collections::HashMap;
use std::fs;
use std::num::NonZeroU32;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use egui_glow::Painter;
use glutin::config::ConfigTemplateBuilder;
use glutin::context::{ContextApi, ContextAttributesBuilder, PossiblyCurrentContext, Version};
use glutin::display::{Display, GetGlDisplay, GlDisplay};
use glutin::prelude::*;
use glutin::surface::{Surface, SurfaceAttributesBuilder, SwapInterval, WindowSurface};
use glutin_winit::{DisplayBuilder, GlWindow};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
#[cfg(target_os = "linux")]
use winit::platform::x11::WindowAttributesExtX11;
use winit::raw_window_handle::HasWindowHandle;
use winit::window::{CursorIcon, Fullscreen, Icon, ResizeDirection, Window, WindowId, WindowLevel};

use crate::backend::libmpv::render::Notify;
use crate::backend::libmpv::LibmpvBackend;
use crate::ipc::{self, IpcRequest};
use crate::player::{is_audio_path, PlayerCommand, PlayerEvent, RenderTarget};
use crate::probe;
use crate::ui::{self, ControlSettings, ThemePalette, UiAction, UiState};

const WINDOW_ICON_RGBA: &[u8] = include_bytes!("../assets/icons/soon-player-64.rgba");
const RESIZE_MARGIN: f64 = 8.0;
const VOLUME_HINT: Duration = Duration::from_millis(1200);
const NOTICE_TIME: Duration = Duration::from_secs(5);

#[derive(Clone, Debug)]
enum UserEvent {
    Wake(WindowId),
    RemoteOpen(IpcRequest),
    FilePicked { window: WindowId, subtitle: bool, append: bool, paths: Vec<PathBuf> },
    DurationProbed { window: WindowId, path: String, duration: f64 },
}

#[derive(Default)]
struct PointerState {
    pressed: Option<PhysicalPosition<f64>>,
    dragged: bool,
    resizing: bool,
    resize_edge: Option<ResizeDirection>,
    last_release: Option<Instant>,
    last_release_pos: Option<PhysicalPosition<f64>>,
    last_click_replayed: bool,
    cursor: Option<PhysicalPosition<f64>>,
    last_drop: Option<Instant>,
    last_wheel: Option<(f32, f32, Instant)>,
}

impl PointerState {
    /// Filters X11's microsecond-after button 4/5 release echo for one wheel notch.
    fn wheel_echo(&mut self, x: f32, y: f32) -> bool {
        if x != 0.0 || y.abs() != 1.0 {
            return false;
        }
        let now = Instant::now();
        let echo = matches!(self.last_wheel, Some((lx, ly, at)) if lx == x && ly == y && at.elapsed() < Duration::from_millis(15));
        self.last_wheel = Some((x, y, now));
        echo
    }
}

struct LaunchSpec<'a> {
    paths: &'a [String],
    start_index: usize,
    restore_time: f64,
    playlist_open: bool,
    settings: ControlSettings,
}

struct WindowState {
    // Drop order matters: libmpv render context and egui painter before GL context.
    backend: LibmpvBackend,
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
    wake_pending: Arc<AtomicBool>,
    probe_tx: Sender<(WindowId, String)>,
    /// True once the previous frame rendered zero egui shapes during active video playback.
    pure_video_ready: bool,
    next_repaint: Option<Instant>,
    saved_video_size: Option<LogicalSize<f64>>,
    compact_music_active: bool,
    compact_playlist_open: bool,
    docked_playlist_w: f64,
    pending_restore_seek: Option<(String, f64)>,
}

impl WindowState {
    fn new(
        event_loop: &ActiveEventLoop,
        spec: LaunchSpec<'_>,
        proxy: EventLoopProxy<UserEvent>,
        probe_tx: Sender<(WindowId, String)>,
        opened_at: Instant,
        hidden: bool,
    ) -> Result<Self, String> {
        let timing = std::env::var_os("SOON_TIMING").is_some();
        let mark = |label: &str| {
            if timing {
                eprintln!("TIMING {label} {:.1} ms", opened_at.elapsed().as_secs_f64() * 1000.0);
            }
        };
        let initial_music = spec.settings.auto_music_mode
            && !spec.paths.is_empty()
            && spec.paths.iter().all(|p| is_audio_path(p));
        let (init_size, saved_video_size, docked_playlist_w) = if initial_music {
            (
                LogicalSize::new(540.0, if spec.playlist_open { 384.0 } else { 176.0 }),
                Some(LogicalSize::new(960.0, 540.0)),
                0.0,
            )
        } else if spec.playlist_open {
            (LogicalSize::new(960.0 + 260.0, 540.0), None, 260.0)
        } else {
            (LogicalSize::new(960.0, 540.0), None, 0.0)
        };
        let window_icon = Icon::from_rgba(WINDOW_ICON_RGBA.to_vec(), 64, 64).ok();
        let attrs = Window::default_attributes()
            .with_title("Soon Player")
            .with_window_icon(window_icon)
            .with_inner_size(init_size)
            .with_min_inner_size(LogicalSize::new(320.0, 150.0))
            .with_decorations(false)
            .with_visible(!hidden)
            .with_window_level(WindowLevel::Normal);
        #[cfg(target_os = "linux")]
        let attrs = attrs.with_name("soon-player", "soon-player");
        let (window, gl_config) = DisplayBuilder::new()
            .with_window_attributes(Some(attrs))
            .build(event_loop, ConfigTemplateBuilder::new(), |configs| {
                configs.reduce(|a, b| if b.num_samples() < a.num_samples() { b } else { a }).expect("no OpenGL config")
            })
            .map_err(|e| format!("创建 OpenGL 窗口失败：{e}"))?;
        let window = window.ok_or_else(|| "glutin 没有创建窗口".to_owned())?;
        mark("window+display");
        let window_id = window.id();
        let wake_pending = Arc::new(AtomicBool::new(false));
        let notify: Notify = {
            let (wake_pending, proxy) = (wake_pending.clone(), proxy.clone());
            Arc::new(move || {
                if !wake_pending.swap(true, Ordering::AcqRel) {
                    let _ = proxy.send_event(UserEvent::Wake(window_id));
                }
            })
        };
        let repaint = notify.clone();
        // Overlap libmpv core initialization (~90 ms) with OpenGL context setup (~150 ms).
        let core_init = LibmpvBackend::spawn_core_init(notify);
        let display = Arc::new(gl_config.display());
        let raw_handle = window.window_handle().ok().map(|h| h.as_raw());
        #[cfg(target_os = "macos")]
        let gl_version = Version::new(3, 2);
        #[cfg(not(target_os = "macos"))]
        let gl_version = Version::new(3, 3);
        let ctx_attrs = ContextAttributesBuilder::new().with_context_api(ContextApi::OpenGl(Some(gl_version))).build(raw_handle);
        let not_current = unsafe { display.create_context(&gl_config, &ctx_attrs).map_err(|e| format!("创建 OpenGL context 失败：{e}"))? };
        let surf_attrs = window.build_surface_attributes(SurfaceAttributesBuilder::<WindowSurface>::new())
            .map_err(|e| format!("创建窗口 surface 属性失败：{e}"))?;
        let surface = unsafe { display.create_window_surface(&gl_config, &surf_attrs).map_err(|e| format!("创建窗口 surface 失败：{e}"))? };
        let context = not_current.make_current(&surface).map_err(|e| format!("激活 OpenGL context 失败：{e}"))?;
        let _ = surface.set_swap_interval(&context, SwapInterval::Wait(NonZeroU32::new(1).unwrap()));
        mark("gl context");
        let gl = Arc::new(unsafe { glow::Context::from_loader_function_cstr(|name| display.get_proc_address(name)) });

        let mut ui_state = UiState {
            settings: spec.settings,
            music_mode: initial_music,
            playlist_open: spec.playlist_open,
            ..Default::default()
        };
        let egui_ctx = egui::Context::default();
        egui_ctx.set_request_repaint_callback(move |info| {
            if info.delay.is_zero() {
                repaint();
            }
        });
        ui::configure(&egui_ctx, ui_state.settings.theme);
        let egui_state = egui_winit::State::new(
            egui_ctx.clone(), egui::ViewportId::ROOT, &window, Some(window.scale_factor() as f32), None, None,
        );
        let painter = Painter::new(gl.clone(), "", None, false).map_err(|e| format!("创建 egui OpenGL painter 失败：{e}"))?;
        mark("egui painter");
        let mut backend = core_init.join().map_err(|_| "libmpv 初始化线程异常退出".to_owned())??.into_backend();
        backend.set_display(display.clone());
        mark("libmpv core");
        if spec.paths.iter().any(|p| !is_audio_path(p)) {
            backend.attach_render(display.clone())?;
            mark("mpv render context");
        }
        backend.command(PlayerCommand::SetLoopMode(ui_state.settings.loop_mode));
        let pending_restore_seek = if spec.restore_time > 1.0 {
            spec.paths.get(spec.start_index.min(spec.paths.len().saturating_sub(1)))
                .map(|target| (target.clone(), spec.restore_time))
        } else {
            None
        };
        if !spec.paths.is_empty() {
            ui_state.music_override = None;
            if spec.paths.len() == 1 {
                backend.command(PlayerCommand::Open(spec.paths[0].clone()));
            } else {
                backend.command(PlayerCommand::OpenPlaylist {
                    paths: spec.paths.to_vec(),
                    start_index: spec.start_index,
                });
            }
        }
        let state = Self {
            backend, painter, egui_state, egui_ctx, surface, context, _display: display, gl, window,
            ui: ui_state, pointer: PointerState::default(), focused: true, on_top: false,
            picking_file: false, first_frame_reported: false, last_title: String::new(), opened_at,
            wake_pending, probe_tx, pure_video_ready: false, next_repaint: None, saved_video_size,
            compact_music_active: initial_music, compact_playlist_open: spec.playlist_open,
            docked_playlist_w, pending_restore_seek,
        };
        state.window.request_redraw();
        mark("state");
        Ok(state)
    }

    fn open_paths(&mut self, paths: &[String], append: bool) {
        if paths.is_empty() {
            return;
        }
        let s = self.backend.state();
        let has_media = s.loaded || !s.path.is_empty() || !s.playlist.is_empty();
        if !append || !has_media {
            if !append {
                self.ui.music_override = None;
                self.pending_restore_seek = None;
            }
            if paths.len() == 1 {
                self.backend.command(PlayerCommand::Open(paths[0].clone()));
            } else {
                self.backend.command(PlayerCommand::OpenPlaylist { paths: paths.to_vec(), start_index: 0 });
            }
        } else {
            for path in paths {
                self.backend.command(PlayerCommand::OpenAdd(path.clone()));
            }
        }
    }

    fn save_session(&self) {
        if !self.ui.settings.remember_session {
            ui::settings::clear_session();
            return;
        }
        let s = self.backend.state();
        let paths: Vec<String> = if !s.playlist.is_empty() {
            s.playlist.iter().map(|e| e.filename.clone()).collect()
        } else if !s.path.is_empty() {
            vec![s.path.clone()]
        } else {
            Vec::new()
        };
        if paths.is_empty() {
            ui::settings::clear_session();
            return;
        }
        let index = usize::try_from(s.playlist_pos).unwrap_or(0).min(paths.len() - 1);
        let time = if s.eof || (s.duration > 0.0 && s.time >= s.duration - 1.0) { 0.0 } else { s.time.max(0.0) };
        ui::settings::save_session(&ui::settings::SavedSession { paths, index, time, playlist_open: self.ui.playlist_open });
    }

    fn sync_window_layout(&mut self, music_mode: bool, playlist_open: bool) {
        if self.window.fullscreen().is_some() || self.window.is_maximized() {
            return;
        }
        let logical = self.window.inner_size().to_logical::<f64>(self.window.scale_factor());
        let target_h = if playlist_open { 384.0 } else { 176.0 };
        let next = if music_mode && !self.compact_music_active {
            let video_w = (logical.width - self.docked_playlist_w).max(320.0);
            self.saved_video_size = Some(LogicalSize::new(video_w, logical.height));
            self.docked_playlist_w = 0.0;
            self.compact_music_active = true;
            self.compact_playlist_open = playlist_open;
            Some(LogicalSize::new(540.0, target_h))
        } else if !music_mode && self.compact_music_active {
            self.compact_music_active = false;
            let base = self.saved_video_size.take().unwrap_or(LogicalSize::new(960.0, 540.0));
            self.docked_playlist_w = if playlist_open { 260.0 } else { 0.0 };
            Some(LogicalSize::new(base.width + self.docked_playlist_w, base.height))
        } else if music_mode && self.compact_music_active && playlist_open != self.compact_playlist_open {
            self.compact_playlist_open = playlist_open;
            Some(LogicalSize::new(logical.width.max(420.0), target_h))
        } else if !music_mode && playlist_open && self.docked_playlist_w == 0.0 {
            self.docked_playlist_w = 260.0;
            Some(LogicalSize::new(logical.width + 260.0, logical.height))
        } else if !music_mode && !playlist_open && self.docked_playlist_w > 0.0 {
            let shrink = self.docked_playlist_w;
            self.docked_playlist_w = 0.0;
            Some(LogicalSize::new((logical.width - shrink).max(320.0), logical.height))
        } else {
            None
        };
        if let Some(size) = next {
            let _ = self.window.request_inner_size(size);
        }
    }

    fn draw(&mut self, event_loop: &ActiveEventLoop, benchmark: bool) -> Vec<UiAction> {
        self.wake_pending.store(false, Ordering::Release);
        let lang = self.ui.settings.language.resolve();
        let strings = lang.strings();
        let mut file_loaded = false;
        for event in self.backend.poll() {
            let notice = match event {
                PlayerEvent::FileLoaded => { file_loaded = true; None }
                PlayerEvent::ScreenshotSaved(p) => Some(format!("{}{p}", strings.screenshot_saved)),
                PlayerEvent::ScreenshotFailed(e) => Some(format!("{}{e}", strings.screenshot_failed)),
                PlayerEvent::OpenFailed { name, error } => Some(format!("{}{name}: {error}", strings.cannot_play)),
                _ => None,
            };
            if let Some(msg) = notice {
                self.ui.notice = Some((msg, Instant::now()));
            }
        }
        if file_loaded
            && let Some((ref target, secs)) = self.pending_restore_seek
            && self.backend.state().path == *target
        {
            self.pending_restore_seek = None;
            if secs > 1.0 {
                self.backend.command(PlayerCommand::SeekAbsolute(secs));
            }
        }
        let (music_mode, playlist_open) = {
            let player_state = self.backend.state();
            if player_state.loaded && player_state.duration > 0.0 {
                let dur = Some(player_state.duration);
                if !player_state.path.is_empty() && self.ui.durations.get(&player_state.path) != Some(&dur) {
                    self.ui.durations.insert(player_state.path.clone(), dur);
                }
                if let Some(cur) = usize::try_from(player_state.playlist_pos).ok().and_then(|i| player_state.playlist.get(i))
                    && self.ui.durations.get(&cur.filename) != Some(&dur)
                {
                    self.ui.durations.insert(cur.filename.clone(), dur);
                }
            }
            if self.ui.durations.len() > 2048 {
                self.ui.durations.retain(|k, _| k == &player_state.path || player_state.playlist.iter().any(|e| &e.filename == k));
            }
            if self.ui.playlist_open {
                let win_id = self.window.id();
                for entry in player_state.playlist.iter() {
                    if !entry.filename.contains("://") && !self.ui.durations.contains_key(&entry.filename) {
                        self.ui.durations.insert(entry.filename.clone(), None);
                        let _ = self.probe_tx.send((win_id, entry.filename.clone()));
                    }
                }
            }
            if player_state.title != self.last_title {
                self.last_title = player_state.title.clone();
                let title = if self.last_title.is_empty() { "Soon Player".to_owned() } else { format!("{} - Soon Player", self.last_title) };
                self.window.set_title(&title);
            }
            if self.ui.volume_changed.is_some_and(|c| c.elapsed() >= VOLUME_HINT) {
                self.ui.volume_changed = None;
            }
            if self.ui.notice.as_ref().is_some_and(|(_, shown)| shown.elapsed() >= NOTICE_TIME) {
                self.ui.notice = None;
            }
            if let Some(manual) = self.ui.music_override {
                self.ui.music_mode = manual;
            } else if self.ui.settings.auto_music_mode {
                if player_state.playlist_has_video() {
                    self.ui.music_mode = false;
                } else if player_state.is_audio_only() {
                    self.ui.music_mode = true;
                }
            } else {
                self.ui.music_mode = false;
            }
            (self.ui.music_mode, self.ui.playlist_open)
        };
        self.sync_window_layout(music_mode, playlist_open);
        let player_state = self.backend.state();

        let mut actions = Vec::new();
        let (focused, fullscreen, maximized) = (self.focused, self.window.fullscreen().is_some(), self.window.is_maximized());
        let scale = self.window.scale_factor();
        let size = self.window.inner_size();
        let (width, height) = (size.width.max(1), size.height.max(1));
        let screen_w = width as f32 / scale as f32;
        let side_panel_w = if !music_mode && playlist_open { 260.0_f32.min((screen_w * 0.45).max(160.0)) } else { 0.0 };
        let show_video = !music_mode && (player_state.has_video() || player_state.width > 0);
        let needs_video_render = show_video || (!music_mode && !player_state.path.is_empty() && !is_audio_path(&player_state.path));
        let resize_edge = (!fullscreen && !maximized && !self.ui.menu_open && !self.ui.settings_open)
            .then_some(self.pointer.resize_edge).flatten();
        let (menu_open, settings_open, ui_settings) = (self.ui.menu_open, self.ui.settings_open, self.ui.settings);
        let palette = ui_settings.theme.palette();
        let volume_hint = self.ui.volume_changed.is_some();
        let notice = self.ui.notice.clone();
        let raw_input = self.egui_state.take_egui_input(&self.window);
        let cursor_near_edge = self.pointer.cursor.is_some_and(|p| {
            let (lx, ly, sh) = ((p.x / scale) as f32, (p.y / scale) as f32, height as f32 / scale as f32);
            ly < 52.0 || ly > sh - 120.0 || lx > screen_w - 64.0
        });
        // Windowed & fullscreen pure-video fast path: window borders are drawn via native GL
        // scissor clears, so active video playback with no visible UI completely skips egui.
        let skip_egui = self.pure_video_ready
            && show_video
            && player_state.loaded
            && !player_state.paused
            && !menu_open
            && !settings_open
            && !playlist_open
            && notice.is_none()
            && !volume_hint
            && self.ui.seek_target.is_none()
            && resize_edge.is_none()
            && !cursor_near_edge
            && self.next_repaint.is_none()
            && raw_input.events.is_empty();
        let egui_pass = if skip_egui {
            None
        } else {
            let layers_before = self.egui_ctx.memory(|m| m.layer_ids().collect::<Vec<_>>());
            let full_output = self.egui_ctx.run_ui(raw_input, |root_ui| {
                let ctx = root_ui.ctx().clone();
                let esc_closed_playlist = !menu_open && !settings_open && self.ui.playlist_open
                    && ctx.input(|i| i.key_pressed(egui::Key::Escape));
                if esc_closed_playlist {
                    self.ui.playlist_open = false;
                    ctx.request_repaint();
                }
                if !show_video {
                    ui::overlay::ink_background(&ctx, ui_settings.theme, &palette, &mut self.ui.bg_cache);
                }
                actions.extend(ui::shortcuts(&ctx, menu_open || settings_open || esc_closed_playlist));
                ui::titlebar::show(&ctx, player_state, menu_open || music_mode || playlist_open, fullscreen, maximized, &palette, lang, &mut actions);
                if music_mode {
                    ui::overlay::music_view(&ctx, player_state, &mut self.ui, &ui_settings, &mut actions);
                } else {
                    ui::controls::show(&ctx, player_state, &mut self.ui, menu_open, side_panel_w, &ui_settings, &mut actions);
                    ui::overlay::volume(&ctx, player_state, menu_open, side_panel_w, &ui_settings, volume_hint, &mut actions);
                    ui::overlay::center_play(&ctx, player_state, side_panel_w, &ui_settings, &mut actions);
                    ui::overlay::playlist_panel(&ctx, player_state, &mut self.ui, side_panel_w, &ui_settings, &mut actions);
                }
                if ui::menu::show_context_menu(&ctx, player_state, &mut self.ui, &mut actions) {
                    actions.clear();
                }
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
                if let Some(dir) = resize_edge {
                    ctx.set_cursor_icon(resize_cursors(dir).1);
                }
                if !self.ui.settings_open && !(self.ui.menu_open && ctx.is_pointer_over_egui()) {
                    actions.extend(ui::wheel(&ctx));
                }
            });
            if self.egui_ctx.memory(|m| m.layer_ids().ne(layers_before)) {
                self.egui_ctx.request_repaint();
            }
            if self.egui_ctx.egui_is_using_pointer() || !actions.is_empty() {
                self.pointer.pressed = None;
                self.pointer.dragged = false;
            }
            let egui::FullOutput { platform_output, textures_delta, shapes, pixels_per_point, viewport_output } = full_output;
            let delay = viewport_output.get(&egui::ViewportId::ROOT).map(|o| o.repaint_delay).unwrap_or(Duration::MAX);
            if delay.is_zero() {
                self.next_repaint = None;
                self.window.request_redraw();
            } else if delay < Duration::from_secs(3600) {
                self.next_repaint = Some(Instant::now() + delay);
            } else {
                self.next_repaint = None;
            }
            self.egui_state.handle_platform_output(&self.window, platform_output);
            self.pure_video_ready = show_video && player_state.loaded && !player_state.paused
                && shapes.is_empty() && !menu_open && !settings_open && !playlist_open
                && notice.is_none() && !volume_hint;
            if shapes.is_empty() && textures_delta.is_empty() {
                None
            } else {
                Some((self.egui_ctx.tessellate(shapes, pixels_per_point), pixels_per_point, textures_delta))
            }
        };

        let side_px = (side_panel_w as f64 * scale).round() as u32;
        let video_w = width.saturating_sub(side_px).max(1);
        if needs_video_render && let Err(e) = self.backend.ensure_render() {
            log::warn!("ensure_render failed: {e}");
        }
        unsafe {
            use glow::HasContext;
            self.gl.viewport(0, 0, width as i32, height as i32);
            if show_video {
                self.gl.clear_color(0.0, 0.0, 0.0, 1.0);
            } else {
                let bg = palette.bg_bottom;
                self.gl.clear_color(bg.r() as f32 / 255.0, bg.g() as f32 / 255.0, bg.b() as f32 / 255.0, 1.0);
            }
            self.gl.clear(glow::COLOR_BUFFER_BIT);
        }
        if show_video && let Err(e) = self.backend.render(RenderTarget { fbo: 0, width: video_w as i32, height: height as i32 }) {
            log::warn!("render failed: {e}");
        }
        if let Some((clipped, ppp, mut textures_delta)) = egui_pass {
            unsafe {
                use glow::HasContext;
                self.gl.disable(glow::STENCIL_TEST);
                self.gl.bind_sampler(0, None);
            }
            self.painter.paint_and_update_textures([width, height], ppp, &clipped, &mut textures_delta);
        }
        if !fullscreen {
            draw_gl_border(&self.gl, width, height, scale, focused, &palette);
        }
        if let Err(e) = self.surface.swap_buffers(&self.context) {
            log::warn!("swap_buffers failed: {e}");
        }
        if show_video {
            self.backend.report_swap();
        }
        if !self.first_frame_reported {
            let state = self.backend.state();
            if state.loaded && state.width > 0 {
                self.first_frame_reported = true;
                if benchmark {
                    let ms = self.opened_at.elapsed().as_secs_f64() * 1000.0;
                    eprintln!("FIRST_FRAME_MS {ms:.1} size={}x{} hwdec={}", state.width, state.height, state.hwdec);
                    event_loop.exit();
                }
            }
        }
        actions
    }

    fn pointer_over_egui_now(&self) -> bool {
        let Some(pos) = self.pointer.cursor else { return false };
        let scale = self.window.scale_factor();
        let logical = egui::pos2((pos.x / scale) as f32, (pos.y / scale) as f32);
        self.egui_ctx.layer_id_at(logical).is_some_and(|l| l.order != egui::Order::Background)
    }

    fn is_in_playlist_area(&self, pos: PhysicalPosition<f64>) -> bool {
        if !self.ui.playlist_open {
            return false;
        }
        let scale = self.window.scale_factor();
        let screen_w = self.window.inner_size().width as f32 / scale as f32;
        point_in_playlist((pos.x / scale) as f32, (pos.y / scale) as f32, screen_w, self.ui.music_mode)
    }

    fn current_resize_edge(&self, pos: PhysicalPosition<f64>) -> Option<ResizeDirection> {
        if self.window.fullscreen().is_some() || self.window.is_maximized() || self.ui.menu_open || self.ui.settings_open {
            return None;
        }
        let size = self.window.inner_size();
        edge_direction(pos, size.width as f64, size.height as f64, RESIZE_MARGIN * self.window.scale_factor())
    }

    fn handle_event(&mut self, event_loop: &ActiveEventLoop, event: &WindowEvent, benchmark: bool) -> Vec<UiAction> {
        if cfg!(target_os = "linux")
            && let WindowEvent::MouseWheel { delta: MouseScrollDelta::LineDelta(x, y), .. } = event
            && self.pointer.wheel_echo(*x, *y)
        {
            return Vec::new();
        }
        if let WindowEvent::MouseInput { state: ElementState::Pressed, button: MouseButton::Left, .. } = event
            && let Some(pos) = self.pointer.cursor
            && let Some(direction) = self.current_resize_edge(pos)
        {
            self.pointer.pressed = None;
            self.pointer.dragged = false;
            self.pointer.resizing = true;
            let _ = self.window.drag_resize_window(direction);
            return Vec::new();
        }
        let egui_response = (!matches!(event, WindowEvent::RedrawRequested))
            .then(|| self.egui_state.on_window_event(&self.window, event));
        if egui_response.as_ref().is_some_and(|r| r.repaint) {
            self.window.request_redraw();
        }
        let egui_consumed = egui_response.as_ref().is_some_and(|r| r.consumed);
        let over_egui_now = self.pointer_over_egui_now();
        let mut actions = Vec::new();
        match event {
            WindowEvent::CloseRequested => actions.push(UiAction::CloseWindow),
            WindowEvent::Resized(size) => {
                self.pure_video_ready = false;
                if let (Some(w), Some(h)) = (NonZeroU32::new(size.width.max(1)), NonZeroU32::new(size.height.max(1))) {
                    let _ = self.surface.resize(&self.context, w, h);
                }
                self.window.request_redraw();
            }
            WindowEvent::ScaleFactorChanged { .. } => {
                self.pure_video_ready = false;
                self.window.request_redraw();
            }
            WindowEvent::Focused(focused) => {
                self.focused = *focused;
                self.pure_video_ready = false;
                if !*focused {
                    self.pointer.pressed = None;
                    self.pointer.dragged = false;
                    self.pointer.resizing = false;
                    self.pointer.resize_edge = None;
                    self.ui.seek_target = None;
                    self.ui.playlist_drag = None;
                }
                self.window.request_redraw();
            }
            WindowEvent::CursorLeft { .. } => {
                self.pointer.cursor = None;
                self.pointer.resize_edge = None;
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.pointer.cursor = Some(*position);
                let edge = self.current_resize_edge(*position);
                if edge != self.pointer.resize_edge {
                    self.pointer.resize_edge = edge;
                    self.window.set_cursor(edge.map(|d| resize_cursors(d).0).unwrap_or(CursorIcon::Default));
                    self.window.request_redraw();
                }
                if let Some(pressed) = self.pointer.pressed
                    && !self.pointer.dragged && !self.pointer.resizing && self.window.fullscreen().is_none()
                {
                    let (scale, dx, dy) = (self.window.scale_factor(), position.x - pressed.x, position.y - pressed.y);
                    if dx * dx + dy * dy > (4.0 * scale) * (4.0 * scale) {
                        self.pointer.pressed = None;
                        self.pointer.dragged = false;
                        let _ = self.window.drag_window();
                    }
                }
            }
            WindowEvent::MouseInput { state: ElementState::Pressed, button, .. } => match button {
                MouseButton::Left if !egui_consumed && !over_egui_now => {
                    self.pointer.pressed = self.pointer.cursor.filter(|_| !self.ui.menu_open);
                    self.pointer.dragged = false;
                    self.pointer.resizing = false;
                }
                MouseButton::Middle => actions.push(UiAction::ToggleFullscreen),
                MouseButton::Right if !self.ui.settings_open => {
                    let scale = self.window.scale_factor();
                    let pos = self.pointer.cursor
                        .map(|p| egui::pos2((p.x / scale) as f32, (p.y / scale) as f32))
                        .unwrap_or(egui::Pos2::ZERO);
                    self.ui.open_menu(pos);
                    self.window.request_redraw();
                }
                _ => {}
            },
            WindowEvent::MouseInput { state: ElementState::Released, button: MouseButton::Left, .. } => {
                self.pointer.resizing = false;
                if let Some(pressed) = self.pointer.pressed.take() {
                    let was_drag = std::mem::take(&mut self.pointer.dragged);
                    if !was_drag && !egui_consumed && !over_egui_now {
                        let now = Instant::now();
                        let lim = (8.0 * self.window.scale_factor()).powi(2);
                        let double = self.pointer.last_release.is_some_and(|t| now.duration_since(t) < Duration::from_millis(350))
                            && self.pointer.last_release_pos.is_some_and(|p| (pressed.x - p.x).powi(2) + (pressed.y - p.y).powi(2) <= lim);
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
            WindowEvent::DroppedFile(path) => {
                let batch = self.pointer.last_drop.is_some_and(|t| t.elapsed() < Duration::from_millis(200));
                self.pointer.last_drop = Some(Instant::now());
                let in_list = live_cursor_pos(&self.window).or(self.pointer.cursor).is_some_and(|p| self.is_in_playlist_area(p));
                let s = self.backend.state();
                let path = path.to_string_lossy().into_owned();
                if should_append_drop(batch, in_list, s.loaded, !s.path.is_empty(), !s.playlist.is_empty()) {
                    self.backend.command(PlayerCommand::OpenAdd(path));
                } else {
                    self.ui.music_override = None;
                    self.pending_restore_seek = None;
                    self.backend.command(PlayerCommand::Open(path));
                }
                self.window.request_redraw();
            }
            WindowEvent::HoveredFileCancelled => self.pointer.last_drop = None,
            WindowEvent::RedrawRequested => actions.extend(self.draw(event_loop, benchmark)),
            _ => {}
        }
        actions
    }

    /// Handles window-local actions directly, returning app-level actions to `App`.
    fn apply_local_action(&mut self, action: UiAction) -> Option<UiAction> {
        match action {
            UiAction::Player(cmd) => {
                let shows_vol = matches!(cmd, PlayerCommand::AddVolume(_) | PlayerCommand::ToggleMute);
                match cmd {
                    PlayerCommand::TogglePause if self.backend.state().eof => {
                        self.backend.command(PlayerCommand::SeekAbsolute(0.0));
                        self.backend.command(PlayerCommand::SetPaused(false));
                    }
                    cmd => self.backend.command(cmd),
                }
                if shows_vol {
                    self.ui.volume_changed = Some(Instant::now());
                }
            }
            UiAction::Minimize => self.window.set_minimized(true),
            UiAction::ToggleMaximize => self.window.set_maximized(!self.window.is_maximized()),
            UiAction::ToggleFullscreen => {
                let next = self.window.fullscreen().is_none().then_some(Fullscreen::Borderless(None));
                self.window.set_fullscreen(next);
            }
            UiAction::ExitFullscreen => self.window.set_fullscreen(None),
            UiAction::ToggleOnTop => {
                self.on_top = !self.on_top;
                self.window.set_window_level(if self.on_top { WindowLevel::AlwaysOnTop } else { WindowLevel::Normal });
            }
            UiAction::ToggleMusicMode => {
                let next = !self.ui.music_mode;
                self.ui.music_mode = next;
                self.ui.music_override = Some(next);
            }
            UiAction::TogglePlaylist => self.ui.playlist_open = !self.ui.playlist_open,
            UiAction::Screenshot => {
                if self.backend.state().loaded {
                    self.backend.command(PlayerCommand::Screenshot(screenshot_path()));
                } else {
                    let msg = self.ui.settings.language.resolve().strings().no_video_playing.clone();
                    self.ui.notice = Some((msg, Instant::now()));
                }
            }
            UiAction::OpenSettings => {
                self.ui.settings_open = !self.ui.settings_open;
                if self.ui.settings_open {
                    self.ui.menu_open = false;
                }
            }
            UiAction::DragWindow => {
                let _ = self.window.drag_window();
                return None;
            }
            other => return Some(other),
        }
        self.window.request_redraw();
        None
    }
}

/// Draws the 2-layer crisp window border directly with GL scissor clears (0 shader/tessellation overhead).
fn draw_gl_border(gl: &glow::Context, width: u32, height: u32, scale: f64, focused: bool, p: &ThemePalette) {
    use glow::HasContext;
    let (w, h) = (width as i32, height as i32);
    let t1 = (1.0 * scale).round().max(1.0) as i32;
    let t2 = ((if focused { 2.0 } else { 1.0 }) * scale).round().max(1.0) as i32;
    let inner_c = if focused { p.border_focused } else { p.border_unfocused };
    unsafe {
        gl.enable(glow::SCISSOR_TEST);
        for (inset, t, c) in [(0, t1, p.border_outer), (t1, t2, inner_c)] {
            if w <= inset * 2 || h <= inset * 2 {
                continue;
            }
            gl.clear_color(c.r() as f32 / 255.0, c.g() as f32 / 255.0, c.b() as f32 / 255.0, 1.0);
            let (span_w, span_h) = (w - inset * 2, h - inset * 2);
            for (x, y, rw, rh) in [
                (inset, h - inset - t, span_w, t),
                (inset, inset, span_w, t),
                (inset, inset, t, span_h),
                (w - inset - t, inset, t, span_h),
            ] {
                gl.scissor(x, y, rw.max(0), rh.max(0));
                gl.clear(glow::COLOR_BUFFER_BIT);
            }
        }
        gl.disable(glow::SCISSOR_TEST);
    }
}

fn should_append_drop(batch_append: bool, in_playlist: bool, loaded: bool, has_path: bool, has_playlist: bool) -> bool {
    batch_append || (in_playlist && (loaded || has_path || has_playlist))
}

fn point_in_playlist(lx: f32, ly: f32, screen_w: f32, music_mode: bool) -> bool {
    if music_mode { ly >= 170.0 } else { lx >= screen_w - 260.0_f32.min((screen_w * 0.45).max(160.0)) && ly >= 36.0 }
}

#[cfg(target_os = "linux")]
fn live_cursor_pos(window: &Window) -> Option<PhysicalPosition<f64>> {
    use std::ffi::{c_int, c_uint, c_ulong, c_void};
    use std::sync::OnceLock;
    use winit::raw_window_handle::{HasDisplayHandle, RawDisplayHandle, RawWindowHandle};
    type QueryFn = unsafe extern "C" fn(*mut c_void, c_ulong, *mut c_ulong, *mut c_ulong, *mut c_int, *mut c_int, *mut c_int, *mut c_int, *mut c_uint) -> c_int;
    static FN: OnceLock<Option<QueryFn>> = OnceLock::new();
    let query = (*FN.get_or_init(|| unsafe {
        let lib = libloading::Library::new("libX11.so.6").ok()?;
        let sym = *lib.get::<QueryFn>(b"XQueryPointer\0").ok()?;
        std::mem::forget(lib);
        Some(sym)
    }))?;
    let RawDisplayHandle::Xlib(d) = window.display_handle().ok()?.as_raw() else { return None };
    let RawWindowHandle::Xlib(w) = window.window_handle().ok()?.as_raw() else { return None };
    let (mut r, mut c, mut rx, mut ry, mut wx, mut wy, mut m) = (0, 0, 0, 0, 0, 0, 0);
    let ok = unsafe { query(d.display?.as_ptr(), w.window, &mut r, &mut c, &mut rx, &mut ry, &mut wx, &mut wy, &mut m) };
    (ok != 0).then(|| PhysicalPosition::new(wx as f64, wy as f64))
}

#[cfg(windows)]
fn live_cursor_pos(window: &Window) -> Option<PhysicalPosition<f64>> {
    use winit::raw_window_handle::RawWindowHandle;
    #[repr(C)]
    struct Point { x: i32, y: i32 }
    unsafe extern "system" {
        fn GetCursorPos(pt: *mut Point) -> i32;
        fn ScreenToClient(hwnd: isize, pt: *mut Point) -> i32;
    }
    let RawWindowHandle::Win32(w) = window.window_handle().ok()?.as_raw() else { return None };
    let mut pt = Point { x: 0, y: 0 };
    unsafe { (GetCursorPos(&mut pt) != 0 && ScreenToClient(w.hwnd.get(), &mut pt) != 0).then(|| PhysicalPosition::new(pt.x as f64, pt.y as f64)) }
}

#[cfg(target_os = "macos")]
fn live_cursor_pos(_window: &Window) -> Option<PhysicalPosition<f64>> { None }

fn edge_direction(pos: PhysicalPosition<f64>, width: f64, height: f64, margin: f64) -> Option<ResizeDirection> {
    match (pos.x <= margin, pos.x >= width - margin, pos.y <= margin, pos.y >= height - margin) {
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

fn resize_cursors(direction: ResizeDirection) -> (CursorIcon, egui::CursorIcon) {
    match direction {
        ResizeDirection::North => (CursorIcon::NResize, egui::CursorIcon::ResizeNorth),
        ResizeDirection::South => (CursorIcon::SResize, egui::CursorIcon::ResizeSouth),
        ResizeDirection::East => (CursorIcon::EResize, egui::CursorIcon::ResizeEast),
        ResizeDirection::West => (CursorIcon::WResize, egui::CursorIcon::ResizeWest),
        ResizeDirection::NorthEast => (CursorIcon::NeResize, egui::CursorIcon::ResizeNorthEast),
        ResizeDirection::NorthWest => (CursorIcon::NwResize, egui::CursorIcon::ResizeNorthWest),
        ResizeDirection::SouthEast => (CursorIcon::SeResize, egui::CursorIcon::ResizeSouthEast),
        ResizeDirection::SouthWest => (CursorIcon::SwResize, egui::CursorIcon::ResizeSouthWest),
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
    probe_tx: Sender<(WindowId, String)>,
    start: Instant,
    hidden: bool,
    active_window: Option<WindowId>,
    /// Tracks which window's GL context is currently bound so single-window redraws skip `make_current`.
    current_gl_window: Option<WindowId>,
}

impl App {
    fn current_settings(&self) -> ControlSettings {
        self.windows.values().next().map(|w| w.ui.settings).unwrap_or_else(ui::settings::load)
    }

    fn ensure_gl_current(&mut self, window_id: WindowId) -> bool {
        if self.current_gl_window == Some(window_id) {
            return true;
        }
        let Some(state) = self.windows.get(&window_id) else { return false };
        match state.context.make_current(&state.surface) {
            Ok(()) => {
                self.current_gl_window = Some(window_id);
                true
            }
            Err(error) => {
                log::error!("make_current failed: {error}");
                self.current_gl_window = None;
                false
            }
        }
    }

    fn insert_window(&mut self, state: WindowState, focus: bool) {
        let id = state.window.id();
        if focus {
            state.window.focus_window();
        }
        state.window.request_redraw();
        self.windows.insert(id, state);
        self.active_window = Some(id);
        self.current_gl_window = Some(id);
    }

    fn sync_settings(&mut self, settings: ControlSettings, save: bool, reapply_theme: bool) {
        if save {
            ui::settings::save(&settings);
        }
        for win in self.windows.values_mut() {
            win.ui.settings = settings;
            if reapply_theme {
                ui::apply_theme(&win.egui_ctx, settings.theme);
            }
            win.window.request_redraw();
        }
    }

    fn handle_actions(&mut self, event_loop: &ActiveEventLoop, window_id: WindowId, actions: Vec<UiAction>) {
        for action in actions {
            let Some(action) = self.windows.get_mut(&window_id).and_then(|s| s.apply_local_action(action)) else {
                continue;
            };
            match action {
                UiAction::OpenFile => self.pick_file(window_id, false, false),
                UiAction::AddFiles => self.pick_file(window_id, false, true),
                UiAction::LoadSubtitle => self.pick_file(window_id, true, false),
                UiAction::NewWindow => {
                    let spec = LaunchSpec { paths: &[], start_index: 0, restore_time: 0.0, playlist_open: false, settings: self.current_settings() };
                    match WindowState::new(event_loop, spec, self.proxy.clone(), self.probe_tx.clone(), self.start, self.hidden) {
                        Ok(state) => self.insert_window(state, false),
                        Err(error) => {
                            self.current_gl_window = None;
                            eprintln!("新建窗口失败：{error}");
                        }
                    }
                }
                UiAction::CloseWindow => {
                    if !self.benchmark && !self.hidden && self.windows.len() == 1
                        && let Some(state) = self.windows.get(&window_id)
                    {
                        state.save_session();
                    }
                    self.windows.remove(&window_id);
                    self.current_gl_window = None;
                    if self.active_window == Some(window_id) {
                        self.active_window = self.windows.keys().next().copied();
                    }
                    if self.windows.is_empty() {
                        event_loop.exit();
                    }
                }
                UiAction::CycleLoopMode | UiAction::SetLoopMode(_) => {
                    if let Some(state) = self.windows.get(&window_id) {
                        let mode = match action {
                            UiAction::SetLoopMode(m) => m,
                            _ => state.backend.state().loop_mode.next(),
                        };
                        let mut updated = state.ui.settings;
                        updated.loop_mode = mode;
                        self.sync_settings(updated, true, false);
                        if let Some(win) = self.windows.get_mut(&window_id) {
                            win.backend.command(PlayerCommand::SetLoopMode(mode));
                        }
                    }
                }
                UiAction::SettingsChanged(settings) => self.sync_settings(settings, false, true),
                UiAction::SetTheme(theme) => {
                    if let Some(mut updated) = self.windows.get(&window_id).map(|s| s.ui.settings) {
                        updated.theme = theme;
                        self.sync_settings(updated, true, true);
                    }
                }
                UiAction::SetLanguage(language) => {
                    if let Some(mut updated) = self.windows.get(&window_id).map(|s| s.ui.settings) {
                        updated.language = language;
                        self.sync_settings(updated, true, false);
                    }
                }
                UiAction::Quit => {
                    if !self.benchmark && !self.hidden
                        && let Some(id) = self.active_window.or_else(|| self.windows.keys().next().copied())
                        && let Some(state) = self.windows.get(&id)
                    {
                        state.save_session();
                    }
                    event_loop.exit();
                }
                _ => {}
            }
        }
    }

    fn pick_file(&mut self, window: WindowId, subtitle: bool, append: bool) {
        let Some(state) = self.windows.get_mut(&window) else { return };
        if state.picking_file { return; }
        state.picking_file = true;
        let strings = state.ui.settings.language.resolve().strings();
        let proxy = self.proxy.clone();
        std::thread::spawn(move || {
            let dialog = rfd::FileDialog::new();
            let paths = if subtitle {
                dialog.add_filter(&strings.filter_subtitle, &["ass", "ssa", "srt", "vtt", "sup"]).pick_file().into_iter().collect()
            } else {
                dialog
                    .add_filter(&strings.filter_media, &[
                        "mp4", "mkv", "avi", "webm", "mov", "ts", "m2ts", "flv", "wmv",
                        "mp3", "flac", "wav", "ogg", "m4a", "aac", "opus", "wma", "ape", "alac", "aiff",
                    ])
                    .add_filter(&strings.filter_all, &["*"])
                    .pick_files()
                    .unwrap_or_default()
            };
            let _ = proxy.send_event(UserEvent::FilePicked { window, subtitle, append, paths });
        });
    }

    fn handle_remote_open(&mut self, event_loop: &ActiveEventLoop, request: IpcRequest) {
        let target = (!request.new_window).then(|| self.active_window.or_else(|| self.windows.keys().next().copied())).flatten();
        if let Some(id) = target && let Some(state) = self.windows.get_mut(&id) {
            state.open_paths(&request.paths, false);
            state.window.focus_window();
            state.window.request_redraw();
            self.active_window = Some(id);
            return;
        }
        let spec = LaunchSpec { paths: &request.paths, start_index: 0, restore_time: 0.0, playlist_open: false, settings: self.current_settings() };
        match WindowState::new(event_loop, spec, self.proxy.clone(), self.probe_tx.clone(), self.start, self.hidden) {
            Ok(state) => self.insert_window(state, true),
            Err(error) => {
                self.current_gl_window = None;
                eprintln!("远程打开窗口失败：{error}");
            }
        }
    }
}

fn screenshot_path() -> String {
    let home = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")).unwrap_or_else(|_| ".".to_owned());
    let dir = PathBuf::from(home).join("Pictures");
    let _ = fs::create_dir_all(&dir);
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    dir.join(format!("soon-player-{stamp}.png")).to_string_lossy().into_owned()
}

fn resolve_cli_path(arg: &str) -> String {
    if arg.contains("://") || PathBuf::from(arg).is_absolute() {
        return arg.to_owned();
    }
    std::env::current_dir().map(|cwd| cwd.join(arg).to_string_lossy().into_owned()).unwrap_or_else(|_| arg.to_owned())
}

impl ApplicationHandler<UserEvent> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if !self.windows.is_empty() {
            return;
        }
        let settings = ui::settings::load();
        let mut paths = std::mem::take(&mut self.pending_paths);
        let (mut start_index, mut restore_time, mut playlist_open) = (0usize, 0.0f64, false);
        if paths.is_empty() && !self.benchmark && !self.hidden && settings.remember_session {
            let session = ui::settings::load_session();
            for (i, p) in session.paths.into_iter().enumerate() {
                if p.contains("://") || std::path::Path::new(&p).exists() {
                    if i == session.index {
                        start_index = paths.len();
                    }
                    paths.push(p);
                }
            }
            if !paths.is_empty() {
                restore_time = session.time;
                playlist_open = session.playlist_open;
            }
        }
        let spec = LaunchSpec { paths: &paths, start_index, restore_time, playlist_open, settings };
        match WindowState::new(event_loop, spec, self.proxy.clone(), self.probe_tx.clone(), self.start, self.hidden) {
            Ok(state) => self.insert_window(state, false),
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
            }
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: UserEvent) {
        match event {
            UserEvent::Wake(id) => {
                if let Some(s) = self.windows.get(&id) { s.window.request_redraw(); }
            }
            UserEvent::RemoteOpen(req) => self.handle_remote_open(event_loop, req),
            UserEvent::DurationProbed { window, path, duration } => {
                if let Some(s) = self.windows.get_mut(&window) {
                    s.ui.durations.insert(path, Some(duration));
                    s.window.request_redraw();
                }
            }
            UserEvent::FilePicked { window, subtitle, append, paths } => {
                if let Some(s) = self.windows.get_mut(&window) {
                    s.picking_file = false;
                    if subtitle {
                        if let Some(p) = paths.into_iter().next() {
                            s.backend.command(PlayerCommand::AddSubtitle(p.to_string_lossy().into_owned()));
                            s.window.request_redraw();
                        }
                    } else if !paths.is_empty() {
                        let list: Vec<String> = paths.into_iter().map(|p| p.to_string_lossy().into_owned()).collect();
                        s.open_paths(&list, append);
                        s.window.request_redraw();
                    }
                }
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, window_id: WindowId, event: WindowEvent) {
        if matches!(&event, WindowEvent::Focused(true)) {
            self.active_window = Some(window_id);
        }
        if matches!(&event, WindowEvent::RedrawRequested | WindowEvent::Resized(_)) && !self.ensure_gl_current(window_id) {
            return;
        }
        let Some(state) = self.windows.get_mut(&window_id) else { return };
        let actions = state.handle_event(event_loop, &event, self.benchmark);
        self.handle_actions(event_loop, window_id, actions);
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let now = Instant::now();
        let mut earliest: Option<Instant> = None;
        for state in self.windows.values_mut() {
            if let Some(deadline) = state.next_repaint {
                if now >= deadline {
                    state.next_repaint = None;
                    state.window.request_redraw();
                } else {
                    earliest = Some(earliest.map_or(deadline, |best| best.min(deadline)));
                }
            }
        }
        event_loop.set_control_flow(earliest.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }
}

pub fn run() {
    env_logger::init();
    let args: Vec<String> = std::env::args().collect();
    let benchmark = args.iter().any(|a| a == "--benchmark-first-frame");
    let hidden = args.iter().any(|a| a == "--hidden");
    let new_window = args.iter().any(|a| a == "--new-window");
    let no_single_instance = args.iter().any(|a| a == "--no-single-instance");
    let pending_paths: Vec<String> = args.iter().skip(1).filter(|a| !a.starts_with("--")).map(|a| resolve_cli_path(a)).collect();
    let request = IpcRequest { paths: pending_paths.clone(), new_window: new_window || pending_paths.is_empty() };
    if !no_single_instance {
        match ipc::send(&request) {
            Ok(true) => return,
            Ok(false) => {}
            Err(error) => eprintln!("单实例 IPC 不可用：{error}"),
        }
    }
    let event_loop = EventLoop::<UserEvent>::with_user_event().build().expect("create event loop");
    let proxy = event_loop.create_proxy();
    let mut is_server = false;
    if !no_single_instance {
        let handler = Arc::new({
            let proxy = proxy.clone();
            move |req| { let _ = proxy.send_event(UserEvent::RemoteOpen(req)); }
        });
        match ipc::start_server(handler) {
            Ok(()) => is_server = true,
            Err(error) => {
                if matches!(ipc::send(&request), Ok(true)) { return; }
                eprintln!("单实例监听失败：{error}");
            }
        }
    }
    let probe_tx = {
        let proxy = proxy.clone();
        probe::spawn_worker(move |window, path, duration| {
            let _ = proxy.send_event(UserEvent::DurationProbed { window, path, duration });
        })
    };
    event_loop.set_control_flow(ControlFlow::Wait);
    let mut app = App {
        windows: HashMap::new(), pending_paths, benchmark, proxy, probe_tx,
        start: Instant::now(), hidden, active_window: None, current_gl_window: None,
    };
    let _ = event_loop.run_app(&mut app);
    if is_server {
        ipc::cleanup();
    }
}

#[cfg(test)]
mod tests {
    use super::{edge_direction, point_in_playlist, resolve_cli_path, should_append_drop, PointerState};
    use winit::dpi::PhysicalPosition;
    use winit::window::ResizeDirection;

    #[test]
    fn x11_wheel_release_is_an_echo_but_a_new_notch_is_not() {
        let mut p = PointerState::default();
        assert!(!p.wheel_echo(0.0, 1.0));
        assert!(p.wheel_echo(0.0, 1.0));
        assert!(!p.wheel_echo(0.0, -1.0));
        assert!(!p.wheel_echo(0.0, 0.25));
        assert!(!p.wheel_echo(0.0, 0.25));
        std::thread::sleep(std::time::Duration::from_millis(20));
        assert!(!p.wheel_echo(0.0, -1.0));
    }

    #[test]
    fn resolves_relative_cli_paths_but_keeps_urls_and_absolute_paths() {
        assert_eq!(resolve_cli_path("https://example.com/a.mp4"), "https://example.com/a.mp4");
        assert_eq!(resolve_cli_path("file:///tmp/a.mp4"), "file:///tmp/a.mp4");
        let abs = if cfg!(windows) { r"C:\a\video.mp4" } else { "/tmp/a.mp4" };
        assert_eq!(resolve_cli_path(abs), abs);
        let resolved = resolve_cli_path("video.mp4");
        assert!(std::path::Path::new(&resolved).is_absolute() && resolved.ends_with("video.mp4"));
    }

    #[test]
    fn detects_all_eight_resize_edges_and_drop_zones() {
        let at = |x, y| edge_direction(PhysicalPosition::new(x, y), 960.0, 540.0, 8.0);
        assert_eq!(at(2.0, 2.0), Some(ResizeDirection::NorthWest));
        assert_eq!(at(958.0, 2.0), Some(ResizeDirection::NorthEast));
        assert_eq!(at(2.0, 538.0), Some(ResizeDirection::SouthWest));
        assert_eq!(at(958.0, 538.0), Some(ResizeDirection::SouthEast));
        assert_eq!(at(480.0, 4.0), Some(ResizeDirection::North));
        assert_eq!(at(480.0, 536.0), Some(ResizeDirection::South));
        assert_eq!(at(4.0, 270.0), Some(ResizeDirection::West));
        assert_eq!(at(956.0, 270.0), Some(ResizeDirection::East));
        assert_eq!(at(480.0, 270.0), None);
        assert!(point_in_playlist(950.0, 200.0, 1100.0, false));
        assert!(!point_in_playlist(500.0, 200.0, 1100.0, false));
        assert!(point_in_playlist(200.0, 220.0, 540.0, true));
        assert!(!point_in_playlist(200.0, 100.0, 540.0, true));
        assert!(should_append_drop(false, true, false, true, false));
        assert!(!should_append_drop(false, true, false, false, false));
        assert!(!should_append_drop(false, false, true, true, true));
        assert!(should_append_drop(true, false, false, false, false));
    }
}
