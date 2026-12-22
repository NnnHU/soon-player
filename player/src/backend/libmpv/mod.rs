pub mod ffi;
pub mod render;

use std::collections::HashMap;
use std::ffi::{c_int, CStr, CString};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Instant;

use glutin::display::Display;
use libloading::Library;
use serde::Deserialize;

use crate::player::{
    Chapter, LoopMode, PlayerCommand, PlayerEvent, PlayerState, PlaylistItem, RenderTarget, Track,
    TrackKind,
};

use self::ffi::*;
use self::render::{GlRenderContext, Notify};

const OBSERVED: &[(&str, MpvFormat)] = &[
    ("time-pos", MPV_FORMAT_DOUBLE),
    ("duration", MPV_FORMAT_DOUBLE),
    ("volume", MPV_FORMAT_DOUBLE),
    ("speed", MPV_FORMAT_DOUBLE),
    ("pause", MPV_FORMAT_FLAG),
    ("mute", MPV_FORMAT_FLAG),
    ("eof-reached", MPV_FORMAT_FLAG),
    ("idle-active", MPV_FORMAT_FLAG),
    ("width", MPV_FORMAT_INT64),
    ("height", MPV_FORMAT_INT64),
    ("hwdec-current", MPV_FORMAT_STRING),
    ("path", MPV_FORMAT_STRING),
    ("media-title", MPV_FORMAT_STRING),
    ("track-list", MPV_FORMAT_STRING),
    ("chapter-list", MPV_FORMAT_STRING),
    ("playlist", MPV_FORMAT_STRING),
    ("playlist-pos", MPV_FORMAT_INT64),
];

#[derive(Default)]
struct Shared {
    state: Mutex<PlayerState>,
    events: Mutex<Vec<PlayerEvent>>,
    commands: Mutex<Vec<PlayerCommand>>,
    revision: AtomicU64,
    stop: AtomicBool,
}

impl Shared {
    fn lock<T>(value: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
        value.lock().unwrap_or_else(|e| e.into_inner())
    }
}

pub struct LibmpvBackend {
    api: Api,
    _lib: Library,
    handle: *mut MpvHandle,
    render: Option<GlRenderContext>,
    display: Option<Arc<Display>>,
    notify: Notify,
    shared: Arc<Shared>,
    client: Option<JoinHandle<()>>,
    revision: u64,
    state: PlayerState,
}

pub struct CoreHandle(LibmpvBackend);
// SAFETY: `CoreHandle` is only created before `GlRenderContext` or `Display` exists.
unsafe impl Send for CoreHandle {}

impl CoreHandle {
    pub fn into_backend(self) -> LibmpvBackend { self.0 }
}

impl LibmpvBackend {
    pub fn spawn_core_init(notify: Notify) -> JoinHandle<Result<CoreHandle, String>> {
        std::thread::Builder::new()
            .name("soon-player-mpv-init".to_owned())
            .spawn(move || Self::new_core(notify).map(CoreHandle))
            .expect("spawn mpv init thread")
    }

    pub fn new_core(notify: Notify) -> Result<Self, String> {
        let start = Instant::now();
        let (api, lib) = unsafe { Api::load()? };
        let handle = unsafe { (api.create)() };
        if handle.is_null() {
            return Err("mpv_create() 返回空指针".to_owned());
        }
        for (name, value) in [
            ("config", "no"), ("load-scripts", "no"), ("input-default-bindings", "no"),
            ("osc", "no"), ("osd-level", "0"), ("terminal", "no"), ("vo", "libmpv"),
            ("hwdec", "auto-safe"), ("idle", "yes"), ("keep-open", "yes"),
            ("audio-display", "no"), ("sub-auto", "fuzzy"), ("volume-max", "200"),
            ("msg-level", "all=warn"),
        ] {
            if let Err(error) = set_option(&api, handle, name, value) {
                unsafe { (api.terminate_destroy)(handle) };
                return Err(error);
            }
        }
        // Best-effort shader disk cache so subsequent launches reuse compiled GLSL shaders.
        let _ = set_option(&api, handle, "gpu-shader-cache", "yes");
        let code = unsafe { (api.initialize)(handle) };
        if code < 0 {
            let error = unsafe { api.error_text(code) };
            unsafe { (api.terminate_destroy)(handle) };
            return Err(format!("mpv_initialize 失败：{error}"));
        }
        for (name, format) in OBSERVED {
            let cname = CString::new(*name).expect("static property name");
            let code = unsafe { (api.observe_property)(handle, 0, cname.as_ptr(), *format) };
            if code < 0 {
                eprintln!("SOON-PLAYER: 无法监听属性 {name}：{}", unsafe { api.error_text(code) });
            }
        }
        let mpv_log = std::env::var_os("SOON_MPV_LOG").map(|level| {
            let level = CString::new(level.to_string_lossy().to_string()).unwrap_or_default();
            unsafe { (api.request_log_messages)(handle, level.as_ptr()) };
            start
        });
        let initial_state = PlayerState { volume: 100.0, speed: 1.0, idle: true, ..Default::default() };
        let shared = Arc::new(Shared { state: Mutex::new(initial_state.clone()), ..Default::default() });
        let client = spawn_client_thread(api, handle, shared.clone(), notify.clone(), mpv_log);
        if std::env::var_os("SOON_TIMING").is_some() {
            eprintln!("TIMING mpv initialize {:.1} ms", start.elapsed().as_secs_f64() * 1000.0);
        }
        Ok(Self {
            api, _lib: lib, handle, render: None, display: None, notify, shared,
            client: Some(client), revision: 0, state: initial_state,
        })
    }

    pub fn set_display(&mut self, display: Arc<Display>) { self.display = Some(display); }

    pub fn attach_render(&mut self, display: Arc<Display>) -> Result<(), String> {
        let start = Instant::now();
        self.render = Some(unsafe { GlRenderContext::new(&self.api, self.handle, display, self.notify.clone()) }?);
        if std::env::var_os("SOON_TIMING").is_some() {
            eprintln!("TIMING mpv render context {:.1} ms", start.elapsed().as_secs_f64() * 1000.0);
        }
        Ok(())
    }

    pub fn state(&self) -> &PlayerState { &self.state }

    pub fn command(&mut self, command: PlayerCommand) {
        // Optimistic UI feedback so clicks/keys/wheel reflect on the very next frame.
        apply_local_command(&mut self.state, &command);
        Shared::lock(&self.shared.commands).push(command);
        unsafe { (self.api.wakeup)(self.handle) };
    }

    pub fn poll(&mut self) -> Vec<PlayerEvent> {
        let events = std::mem::take(&mut *Shared::lock(&self.shared.events));
        let revision = self.shared.revision.load(Ordering::Acquire);
        if revision != self.revision {
            self.revision = revision;
            self.state = Shared::lock(&self.shared.state).clone();
        }
        events
    }

    pub fn ensure_render(&mut self) -> Result<(), String> {
        if self.render.is_none() && let Some(display) = self.display.clone() {
            self.attach_render(display)?;
        }
        Ok(())
    }

    pub fn render(&mut self, target: RenderTarget) -> Result<(), String> {
        match self.render.as_ref() {
            Some(render) => unsafe { render.render(&self.api, target.fbo, target.width, target.height) },
            None => Ok(()),
        }
    }

    pub fn report_swap(&self) {
        if let Some(render) = self.render.as_ref() {
            unsafe { render.report_swap(&self.api) };
        }
    }
}

fn set_option(api: &Api, handle: *mut MpvHandle, name: &str, value: &str) -> Result<(), String> {
    let name = CString::new(name).map_err(|_| "选项名包含 NUL".to_owned())?;
    let value = CString::new(value).map_err(|_| "选项值包含 NUL".to_owned())?;
    let code = unsafe { (api.set_option_string)(handle, name.as_ptr(), value.as_ptr()) };
    if code < 0 { Err(unsafe { api.error_text(code) }) } else { Ok(()) }
}

fn send(api: &Api, handle: *mut MpvHandle, reply_userdata: u64, args: &[String]) {
    let cstrings: Vec<CString> = args.iter().filter_map(|a| CString::new(a.as_str()).ok()).collect();
    let mut ptrs: Vec<*const std::ffi::c_char> = cstrings.iter().map(|a| a.as_ptr()).collect();
    ptrs.push(std::ptr::null());
    unsafe { (api.command_async)(handle, reply_userdata, ptrs.as_ptr()) };
}

fn reset_media_state(state: &mut PlayerState, clear_playlist: bool) {
    state.loaded = false;
    state.time = 0.0;
    state.duration = 0.0;
    state.eof = false;
    state.tracks = Arc::default();
    state.chapters = Arc::default();
    if clear_playlist {
        state.title.clear();
        state.playlist = Arc::default();
        state.playlist_pos = -1;
    }
}

/// Shared optimistic/backend state update so UI and client thread never drift.
fn apply_local_command(state: &mut PlayerState, command: &PlayerCommand) {
    match command {
        PlayerCommand::Open(path) => {
            state.path = path.clone();
            state.title = file_name(path);
            reset_media_state(state, false);
        }
        PlayerCommand::OpenPlaylist { paths, start_index } if !paths.is_empty() => {
            let idx = (*start_index).min(paths.len() - 1);
            state.path = paths[idx].clone();
            state.title = file_name(&paths[idx]);
            reset_media_state(state, false);
            state.playlist = Arc::from(
                paths
                    .iter()
                    .enumerate()
                    .map(|(i, p)| PlaylistItem { filename: p.clone(), title: file_name(p), current: i == idx })
                    .collect::<Vec<_>>(),
            );
            state.playlist_pos = idx as i64;
        }
        PlayerCommand::Stop => reset_media_state(state, true),
        PlayerCommand::TogglePause => state.paused = !state.paused,
        PlayerCommand::SetPaused(p) => state.paused = *p,
        PlayerCommand::ToggleMute => state.muted = !state.muted,
        PlayerCommand::SetVolume(v) => {
            state.volume = v.clamp(0.0, 200.0);
            state.muted = false;
        }
        PlayerCommand::AddVolume(d) => {
            state.volume = (state.volume + d).clamp(0.0, 200.0);
            state.muted = false;
        }
        PlayerCommand::SetSpeed(s) => state.speed = s.clamp(0.1, 10.0),
        PlayerCommand::AddSpeed(d) => state.speed = (state.speed + d).clamp(0.1, 10.0),
        PlayerCommand::SeekAbsolute(t) | PlayerCommand::SeekPreview(t) => {
            state.time = t.clamp(0.0, state.duration.max(0.0));
        }
        PlayerCommand::SetLoopMode(mode) => state.loop_mode = *mode,
        PlayerCommand::PlaylistMove(from, dest)
            if *from < state.playlist.len() && *dest < state.playlist.len() && from != dest =>
        {
            let mut list = state.playlist.to_vec();
            let item = list.remove(*from);
            list.insert(*dest, item);
            if let Some(pos) = list.iter().position(|e| e.current) {
                state.playlist_pos = pos as i64;
            }
            state.playlist = Arc::from(list);
        }
        _ => {}
    }
}

fn command_batches(command: PlayerCommand, state: &mut PlayerState) -> Vec<Vec<String>> {
    let arg = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    apply_local_command(state, &command);
    match command {
        PlayerCommand::Open(path) => vec![arg(&["loadfile", &path, "replace"])],
        PlayerCommand::OpenAdd(path) => vec![arg(&["loadfile", &path, "append"])],
        PlayerCommand::OpenPlaylist { paths, start_index } => {
            if paths.is_empty() {
                return Vec::new();
            }
            let idx = start_index.min(paths.len() - 1);
            if idx > 0 && paths.iter().all(|p| !p.contains(['\n', '\r']) && !p.starts_with('#')) {
                let mut m3u = String::from("memory://#EXTM3U\n");
                for p in &paths {
                    m3u.push_str(p);
                    m3u.push('\n');
                }
                // Atomic playlist load directly at `idx` without ever loading track 0.
                vec![
                    arg(&["set", "playlist-start", &idx.to_string()]),
                    arg(&["loadlist", &m3u, "replace"]),
                ]
            } else {
                let mut cmds = Vec::with_capacity(paths.len() + 2);
                cmds.push(arg(&["set", "playlist-start", "auto"]));
                cmds.push(arg(&["loadfile", &paths[0], "replace"]));
                for p in &paths[1..] {
                    cmds.push(arg(&["loadfile", p, "append"]));
                }
                if idx > 0 {
                    cmds.push(arg(&["playlist-play-index", &idx.to_string()]));
                }
                cmds
            }
        }
        PlayerCommand::SetLoopMode(mode) => {
            let (lf, lp) = match mode {
                LoopMode::Off => ("no", "no"),
                LoopMode::One => ("inf", "no"),
                LoopMode::All => ("no", "inf"),
            };
            vec![arg(&["set", "loop-file", lf]), arg(&["set", "loop-playlist", lp])]
        }
        PlayerCommand::TogglePause => vec![arg(&["cycle", "pause"])],
        PlayerCommand::SetPaused(p) => vec![arg(&["set", "pause", if p { "yes" } else { "no" }])],
        PlayerCommand::SeekAbsolute(t) => vec![arg(&["seek", &format!("{t:.3}"), "absolute+exact"])],
        PlayerCommand::SeekPreview(t) => vec![arg(&["seek", &format!("{t:.3}"), "absolute"])],
        PlayerCommand::SeekRelative(d) => vec![arg(&["seek", &format!("{d:.3}"), "relative+exact"])],
        PlayerCommand::SetVolume(_) => vec![arg(&["set", "volume", &format!("{:.1}", state.volume)])],
        PlayerCommand::AddVolume(d) => vec![arg(&["add", "volume", &format!("{d:.1}")])],
        PlayerCommand::ToggleMute => vec![arg(&["cycle", "mute"])],
        PlayerCommand::SetSpeed(_) | PlayerCommand::AddSpeed(_) => {
            vec![arg(&["set", "speed", &format!("{:.2}", state.speed)])]
        }
        PlayerCommand::SetAspect(a) => vec![arg(&["set", "video-aspect-override", &a])],
        PlayerCommand::SetRotation(deg) => vec![arg(&["set", "video-rotate", &deg.to_string()])],
        PlayerCommand::AddAudioDelay(d) => vec![arg(&["add", "audio-delay", &format!("{d:.3}")])],
        PlayerCommand::AddSubDelay(d) => vec![arg(&["add", "sub-delay", &format!("{d:.3}")])],
        PlayerCommand::AddSubtitle(p) => vec![arg(&["sub-add", &p, "select"])],
        PlayerCommand::SelectTrack(k, id) => vec![arg(&["set", k.mpv_type(), &id.to_string()])],
        PlayerCommand::DisableTrack(k) => vec![arg(&["set", k.mpv_type(), "no"])],
        PlayerCommand::Screenshot(p) => vec![arg(&["screenshot-to-file", &p])],
        PlayerCommand::Next => vec![arg(&["playlist-next"])],
        PlayerCommand::Prev => vec![arg(&["playlist-prev"])],
        PlayerCommand::PlaylistPlay(i) => vec![arg(&["set", "playlist-pos", &i.to_string()])],
        PlayerCommand::PlaylistRemove(i) => vec![arg(&["playlist-remove", &i.to_string()])],
        PlayerCommand::PlaylistMove(from, dest) => {
            let mpv_to = if dest > from { dest + 1 } else { dest };
            vec![arg(&["playlist-move", &from.to_string(), &mpv_to.to_string()])]
        }
        PlayerCommand::PlaylistClear => vec![arg(&["playlist-clear"])],
        PlayerCommand::Stop => vec![arg(&["stop"])],
    }
}

fn spawn_client_thread(
    api: Api,
    handle: *mut MpvHandle,
    shared: Arc<Shared>,
    notify: Notify,
    mpv_log: Option<Instant>,
) -> JoinHandle<()> {
    let address = handle as usize;
    std::thread::Builder::new()
        .name("soon-player-mpv".to_owned())
        .spawn(move || {
            let handle = address as *mut MpvHandle;
            let mut json = (String::new(), String::new(), String::new());
            let mut pending_screenshots: HashMap<u64, String> = HashMap::new();
            let mut next_reply_id: u64 = 1;
            let mut last_revision = 0;
            let mut reset_playlist_start = false;
            while !shared.stop.load(Ordering::Acquire) {
                let event = unsafe { (api.wait_event)(handle, -1.0) };
                let mut changed = false;
                match unsafe { (*event).event_id } {
                    MPV_EVENT_FILE_LOADED => {
                        if reset_playlist_start {
                            reset_playlist_start = false;
                            send(&api, handle, 0, &["set".into(), "playlist-start".into(), "auto".into()]);
                        }
                        Shared::lock(&shared.state).loaded = true;
                        Shared::lock(&shared.events).push(PlayerEvent::FileLoaded);
                        changed = true;
                    }
                    MPV_EVENT_END_FILE => {
                        let path = {
                            let mut state = Shared::lock(&shared.state);
                            state.loaded = false;
                            state.path.clone()
                        };
                        let mut events = Shared::lock(&shared.events);
                        events.push(PlayerEvent::EndFile);
                        if let Some((name, error)) = unsafe { end_file_error(event, &api, &path) } {
                            events.push(PlayerEvent::OpenFailed { name, error });
                        }
                        changed = true;
                    }
                    MPV_EVENT_COMMAND_REPLY => {
                        let reply_id = unsafe { (*event).reply_userdata };
                        if let Some(path) = pending_screenshots.remove(&reply_id) {
                            let err = unsafe { (*event).error };
                            let ev = if err < 0 {
                                PlayerEvent::ScreenshotFailed(unsafe { api.error_text(err) })
                            } else {
                                PlayerEvent::ScreenshotSaved(path)
                            };
                            Shared::lock(&shared.events).push(ev);
                            changed = true;
                        }
                    }
                    MPV_EVENT_PROPERTY_CHANGE => {
                        let mut state = Shared::lock(&shared.state);
                        changed = unsafe { apply_property(&mut state, &mut json, event) };
                    }
                    MPV_EVENT_LOG_MESSAGE => {
                        if let Some(created) = mpv_log {
                            unsafe { log_message(event, created) };
                        }
                    }
                    MPV_EVENT_SHUTDOWN => {
                        Shared::lock(&shared.events).push(PlayerEvent::Shutdown);
                        break;
                    }
                    _ => {}
                }
                if changed {
                    shared.revision.fetch_add(1, Ordering::Release);
                }
                let commands = std::mem::take(&mut *Shared::lock(&shared.commands));
                if !commands.is_empty() {
                    let mut state = Shared::lock(&shared.state);
                    for command in commands {
                        let unmute = state.muted
                            && matches!(command, PlayerCommand::AddVolume(_) | PlayerCommand::SetVolume(_));
                        if matches!(
                            command,
                            PlayerCommand::Open(_) | PlayerCommand::OpenPlaylist { .. } | PlayerCommand::Stop
                        ) {
                            json.0.clear();
                            json.1.clear();
                            json.2.clear();
                        }
                        if matches!(command, PlayerCommand::OpenPlaylist { start_index, .. } if start_index > 0) {
                            reset_playlist_start = true;
                        } else if reset_playlist_start && matches!(command, PlayerCommand::Open(_)) {
                            reset_playlist_start = false;
                            send(&api, handle, 0, &["set".into(), "playlist-start".into(), "auto".into()]);
                        }
                        let reply_id = if let PlayerCommand::Screenshot(ref path) = command {
                            let id = next_reply_id;
                            next_reply_id = next_reply_id.wrapping_add(1).max(1);
                            pending_screenshots.insert(id, path.clone());
                            id
                        } else {
                            0
                        };
                        for args in command_batches(command, &mut state) {
                            send(&api, handle, reply_id, &args);
                        }
                        if unmute {
                            send(&api, handle, 0, &["set".to_owned(), "mute".to_owned(), "no".to_owned()]);
                        }
                    }
                    shared.revision.fetch_add(1, Ordering::Release);
                }
                let revision = shared.revision.load(Ordering::Acquire);
                if revision != last_revision {
                    last_revision = revision;
                    notify();
                }
            }
        })
        .expect("spawn soon-player-mpv thread")
}

unsafe fn apply_property(
    state: &mut PlayerState,
    json: &mut (String, String, String),
    event: *mut MpvEvent,
) -> bool {
    let (name, format, data) = unsafe {
        let property = (*event).data.cast::<MpvEventProperty>();
        if property.is_null() || (*property).name.is_null() {
            return false;
        }
        (CStr::from_ptr((*property).name).to_bytes(), (*property).format, (*property).data)
    };
    let number = || unsafe {
        if data.is_null() {
            return None;
        }
        match format {
            MPV_FORMAT_DOUBLE => Some(*(data as *const f64)),
            MPV_FORMAT_INT64 => Some(*(data as *const i64) as f64),
            _ => None,
        }
    };
    let flag = || unsafe {
        (format == MPV_FORMAT_FLAG && !data.is_null()).then(|| *(data as *const c_int) != 0)
    };
    let text = || unsafe {
        if format != MPV_FORMAT_STRING || data.is_null() {
            return None;
        }
        let ptr = *(data as *const *const std::ffi::c_char);
        (!ptr.is_null()).then(|| CStr::from_ptr(ptr).to_string_lossy().into_owned())
    };
    macro_rules! set {
        ($target:expr, $value:expr) => {{
            if let Some(value) = $value && $target != value {
                $target = value;
                return true;
            }
        }};
    }
    if matches!(name, b"track-list" | b"chapter-list" | b"playlist") {
        let Some(text) = text() else { return false };
        let cache = match name {
            b"track-list" => &mut json.0,
            b"chapter-list" => &mut json.1,
            _ => &mut json.2,
        };
        if *cache == text {
            return false;
        }
        *cache = text;
        match name {
            b"track-list" => state.tracks = parse_tracks(cache).into(),
            b"chapter-list" => state.chapters = parse_chapters(cache).into(),
            _ => state.playlist = parse_playlist(cache).into(),
        }
        return true;
    }
    match name {
        b"time-pos" => {
            let step = if state.is_audio_only() { 0.5 } else { 0.05 };
            if let Some(value) = number()
                && ((state.time - value).abs() >= step || (value == 0.0 && state.time != 0.0))
            {
                state.time = value;
                return true;
            }
        }
        b"duration" => set!(state.duration, number()),
        b"volume" => set!(state.volume, number()),
        b"speed" => set!(state.speed, number()),
        b"pause" => set!(state.paused, flag()),
        b"mute" => set!(state.muted, flag()),
        b"eof-reached" => set!(state.eof, flag()),
        b"idle-active" => {
            let Some(idle) = flag() else { return false };
            if idle && !state.idle {
                state.idle = true;
                state.width = 0;
                state.height = 0;
                state.hwdec.clear();
                reset_media_state(state, true);
                json.0.clear();
                json.1.clear();
                json.2.clear();
                return true;
            }
            set!(state.idle, Some(idle));
        }
        b"playlist-pos" => set!(state.playlist_pos, number().map(|v| v as i64)),
        b"width" => set!(state.width, number().map(|v| v.max(0.0) as u32)),
        b"height" => set!(state.height, number().map(|v| v.max(0.0) as u32)),
        b"hwdec-current" => set!(state.hwdec, text()),
        b"path" => set!(state.path, text()),
        b"media-title" => set!(state.title, text()),
        _ => {}
    }
    false
}

unsafe fn log_message(event: *mut MpvEvent, created: Instant) {
    let text = |ptr: *const std::ffi::c_char| {
        if ptr.is_null() { String::new() } else { unsafe { CStr::from_ptr(ptr) }.to_string_lossy().into_owned() }
    };
    let msg = unsafe { (*event).data.cast::<MpvEventLogMessage>() };
    if !msg.is_null() {
        let m = unsafe { &*msg };
        eprintln!(
            "{:8.1} [mpv {}:{}] {}",
            created.elapsed().as_secs_f64() * 1000.0,
            text(m.level), text(m.prefix), text(m.text).trim_end()
        );
    }
}

unsafe fn end_file_error(event: *mut MpvEvent, api: &Api, path: &str) -> Option<(String, String)> {
    let end = unsafe { (*event).data.cast::<MpvEventEndFile>() };
    if end.is_null() || unsafe { (*end).reason } != MPV_END_FILE_REASON_ERROR {
        return None;
    }
    Some((file_name(path), unsafe { api.error_text((*end).error) }))
}

fn file_name(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_owned())
}

#[derive(Deserialize)]
struct RawPlaylistItem { filename: Option<String>, #[serde(default)] title: String, #[serde(default)] current: bool }
#[derive(Deserialize)]
struct RawChapter { time: Option<f64>, #[serde(default)] title: String }
#[derive(Deserialize)]
struct RawTrack {
    id: Option<i64>, #[serde(rename = "type", default)] kind: String,
    #[serde(default)] title: String, #[serde(default)] lang: String,
    #[serde(default)] selected: bool, #[serde(default)] external: bool,
}

fn parse_playlist(json: &str) -> Vec<PlaylistItem> {
    serde_json::from_str::<Vec<RawPlaylistItem>>(json).unwrap_or_default().into_iter().filter_map(|i| {
        let filename = i.filename?;
        let title = if i.title.is_empty() { file_name(&filename) } else { i.title };
        Some(PlaylistItem { filename, title, current: i.current })
    }).collect()
}

fn parse_chapters(json: &str) -> Vec<Chapter> {
    serde_json::from_str::<Vec<RawChapter>>(json).unwrap_or_default().into_iter()
        .filter_map(|c| Some(Chapter { time: c.time?, title: c.title }))
        .collect()
}

fn parse_tracks(json: &str) -> Vec<Track> {
    serde_json::from_str::<Vec<RawTrack>>(json).unwrap_or_default().into_iter().filter_map(|t| {
        let kind = match t.kind.as_str() {
            "video" => TrackKind::Video, "audio" => TrackKind::Audio, "sub" => TrackKind::Subtitle, _ => return None,
        };
        Some(Track { id: t.id?, kind, title: t.title, lang: t.lang, selected: t.selected, external: t.external })
    }).collect()
}

impl Drop for LibmpvBackend {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Release);
        unsafe { (self.api.wakeup)(self.handle) };
        if let Some(client) = self.client.take() {
            let _ = client.join();
        }
        drop(self.render.take());
        unsafe { (self.api.terminate_destroy)(self.handle) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_tracks_chapters_and_playlist() {
        let tracks = parse_tracks(r#"[{"id":1,"type":"video","selected":true},{"id":2,"type":"audio","lang":"zh","title":"Chinese"}]"#);
        assert_eq!(tracks.len(), 2);
        assert_eq!(tracks[0].kind, TrackKind::Video);
        assert!(tracks[0].selected);
        assert_eq!(tracks[1].lang, "zh");
        let chapters = parse_chapters(r#"[{"time":0.0,"title":"Intro"},{"time":30.0,"title":"Main"}]"#);
        assert_eq!(chapters.len(), 2);
        assert_eq!(chapters[1].time, 30.0);
        let list = parse_playlist(r#"[{"filename":"/music/a.mp3","current":true},{"filename":"/music/b.flac","title":"Song B"}]"#);
        assert_eq!(list.len(), 2);
        assert_eq!((list[0].title.as_str(), list[0].current, list[1].title.as_str()), ("a.mp3", true, "Song B"));
    }

    #[test]
    fn commands_become_mpv_arguments_and_restore_playlist_without_playing_zero() {
        let mut state = PlayerState { speed: 1.0, ..Default::default() };
        let open = command_batches(PlayerCommand::Open("/tmp/a b/视频.mp4".into()), &mut state);
        assert_eq!(open, vec![vec!["loadfile", "/tmp/a b/视频.mp4", "replace"]]);
        assert_eq!((state.title.as_str(), state.loaded), ("视频.mp4", false));
        for (cmd, expected) in [
            (PlayerCommand::AddVolume(-5.0), vec!["add", "volume", "-5.0"]),
            (PlayerCommand::SeekAbsolute(-3.0), vec!["seek", "-3.000", "absolute+exact"]),
            (PlayerCommand::DisableTrack(TrackKind::Subtitle), vec!["set", "sub", "no"]),
            (PlayerCommand::SelectTrack(TrackKind::Audio, 2), vec!["set", "audio", "2"]),
            (PlayerCommand::SetVolume(300.0), vec!["set", "volume", "200.0"]),
            (PlayerCommand::AddSpeed(0.1), vec!["set", "speed", "1.10"]),
            (PlayerCommand::AddSpeed(20.0), vec!["set", "speed", "10.00"]),
            (PlayerCommand::SetSpeed(0.0), vec!["set", "speed", "0.10"]),
            (PlayerCommand::PlaylistMove(0, 2), vec!["playlist-move", "0", "3"]),
            (PlayerCommand::PlaylistMove(3, 1), vec!["playlist-move", "3", "1"]),
        ] {
            assert_eq!(command_batches(cmd, &mut state), vec![expected]);
        }
        // Restoring playlist at index > 0 uses atomic memory:// M3U + playlist-start so track 0 never loads.
        let restore = command_batches(
            PlayerCommand::OpenPlaylist { paths: vec!["a.mp3".into(), "b.mp3".into(), "c.mp3".into()], start_index: 2 },
            &mut state,
        );
        assert_eq!(
            restore,
            vec![
                vec!["set", "playlist-start", "2"],
                vec!["loadlist", "memory://#EXTM3U\na.mp3\nb.mp3\nc.mp3\n", "replace"],
            ]
        );
        assert_eq!((state.path.as_str(), state.playlist_pos, state.playlist.len()), ("c.mp3", 2, 3));
        assert_eq!(command_batches(PlayerCommand::Stop, &mut state), vec![vec!["stop"]]);
        assert!(state.playlist.is_empty() && state.playlist_pos == -1);
    }
}
