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

use crate::player::{
    Chapter, LoopMode, PlayerBackend, PlayerCommand, PlayerEvent, PlayerState, PlaylistItem,
    RenderTarget, Track, TrackKind,
};

use self::ffi::*;
use self::render::{GlRenderContext, Notify};

/// State mirrored into `PlayerState`. mpv pushes changes for these, so nothing
/// ever has to poll the core with blocking calls.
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

/// What the client thread shares with the UI thread. libmpv requires that the
/// render thread never waits on the mpv core, so every client API call lives on
/// the client thread and the two only meet through these fields.
#[derive(Default)]
struct Shared {
    state: Mutex<PlayerState>,
    events: Mutex<Vec<PlayerEvent>>,
    commands: Mutex<Vec<PlayerCommand>>,
    /// Bumped whenever `state` changes, so the UI copies it at most once per change.
    revision: AtomicU64,
    stop: AtomicBool,
}

impl Shared {
    fn lock<T>(value: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
        value.lock().unwrap_or_else(|error| error.into_inner())
    }
}

pub struct LibmpvBackend {
    api: Api,
    _lib: Library,
    handle: *mut MpvHandle,
    render: Option<GlRenderContext>,
    notify: Notify,
    shared: Arc<Shared>,
    client: Option<JoinHandle<()>>,
    revision: u64,
    state: PlayerState,
}

impl LibmpvBackend {
    pub fn new_core(notify: Notify) -> Result<Self, String> {
        let start = Instant::now();
        let (api, lib) = unsafe { Api::load()? };
        let handle = unsafe { (api.create)() };
        if handle.is_null() {
            return Err("mpv_create() 返回空指针".to_owned());
        }

        let options = [
            ("config", "no"),
            ("load-scripts", "no"),
            ("input-default-bindings", "no"),
            ("osc", "no"),
            ("osd-level", "0"),
            ("terminal", "no"),
            ("vo", "libmpv"),
            ("hwdec", "auto-safe"),
            ("idle", "yes"),
            ("keep-open", "yes"),
            ("audio-display", "no"),
            ("sub-auto", "fuzzy"),
            // Matches the 0-200 range of the volume slider (mpv's default cap is 130).
            ("volume-max", "200"),
            ("msg-level", "all=warn"),
        ];
        for (name, value) in options {
            if let Err(error) = set_option(&api, handle, name, value) {
                unsafe { (api.terminate_destroy)(handle) };
                return Err(error);
            }
        }
        let code = unsafe { (api.initialize)(handle) };
        if code < 0 {
            let error = unsafe { api.error_text(code) };
            unsafe { (api.terminate_destroy)(handle) };
            return Err(format!("mpv_initialize 失败：{error}"));
        }
        for (name, format) in OBSERVED {
            let name = CString::new(*name).expect("static property name");
            let code = unsafe { (api.observe_property)(handle, 0, name.as_ptr(), *format) };
            if code < 0 {
                eprintln!(
                    "SOON-PLAYER: 无法监听属性 {}：{}",
                    name.to_string_lossy(),
                    unsafe { api.error_text(code) }
                );
            }
        }
        // Set (to the core's creation time) when SOON_MPV_LOG forwards the libmpv log.
        let mpv_log = std::env::var_os("SOON_MPV_LOG").map(|level| {
            let level = CString::new(level.to_string_lossy().to_string()).unwrap_or_default();
            unsafe { (api.request_log_messages)(handle, level.as_ptr()) };
            start
        });

        let initial_state = PlayerState {
            volume: 100.0,
            speed: 1.0,
            idle: true,
            ..Default::default()
        };
        let shared = Arc::new(Shared {
            state: Mutex::new(initial_state.clone()),
            ..Default::default()
        });
        let client = spawn_client_thread(api, handle, shared.clone(), notify.clone(), mpv_log);
        if std::env::var_os("SOON_TIMING").is_some() {
            eprintln!("TIMING mpv initialize {:.1} ms", start.elapsed().as_secs_f64() * 1000.0);
        }
        Ok(Self {
            api,
            _lib: lib,
            handle,
            render: None,
            notify,
            shared,
            client: Some(client),
            revision: 0,
            state: initial_state,
        })
    }

    pub fn attach_render(&mut self, display: Arc<Display>) -> Result<(), String> {
        let start = Instant::now();
        let render = unsafe { GlRenderContext::new(&self.api, self.handle, display, self.notify.clone()) }?;
        self.render = Some(render);
        if std::env::var_os("SOON_TIMING").is_some() {
            eprintln!(
                "TIMING mpv render context {:.1} ms",
                start.elapsed().as_secs_f64() * 1000.0
            );
        }
        Ok(())
    }
}

fn set_option(api: &Api, handle: *mut MpvHandle, name: &str, value: &str) -> Result<(), String> {
    let name = CString::new(name).map_err(|_| "选项名包含 NUL".to_owned())?;
    let value = CString::new(value).map_err(|_| "选项值包含 NUL".to_owned())?;
    let code = unsafe { (api.set_option_string)(handle, name.as_ptr(), value.as_ptr()) };
    if code < 0 {
        Err(unsafe { api.error_text(code) })
    } else {
        Ok(())
    }
}

/// Queues one command asynchronously so this never blocks on the core.
fn send(api: &Api, handle: *mut MpvHandle, reply_userdata: u64, args: &[String]) {
    let cstrings: Vec<CString> = args
        .iter()
        .filter_map(|arg| CString::new(arg.as_str()).ok())
        .collect();
    let mut ptrs: Vec<*const std::ffi::c_char> = cstrings.iter().map(|arg| arg.as_ptr()).collect();
    ptrs.push(std::ptr::null());
    unsafe { (api.command_async)(handle, reply_userdata, ptrs.as_ptr()) };
}

fn spawn_client_thread(
    api: Api,
    handle: *mut MpvHandle,
    shared: Arc<Shared>,
    notify: Notify,
    mpv_log: Option<Instant>,
) -> JoinHandle<()> {
    // libmpv's client API is thread safe. The handle is passed as an integer
    // because raw pointers are not `Send`.
    let address = handle as usize;
    std::thread::Builder::new()
        .name("soon-player-mpv".to_owned())
        .spawn(move || {
            let handle = address as *mut MpvHandle;
            let mut json = (String::new(), String::new(), String::new());
            let mut pending_screenshots: HashMap<u64, String> = HashMap::new();
            let mut next_reply_id: u64 = 1;
            let mut last_revision = 0;
            while !shared.stop.load(Ordering::Acquire) {
                // Wakes on every mpv event, and when the UI queues a command.
                let event = unsafe { (api.wait_event)(handle, -1.0) };
                let mut changed = false;
                match unsafe { (*event).event_id } {
                    MPV_EVENT_FILE_LOADED => {
                        Shared::lock(&shared.state).loaded = true;
                        Shared::lock(&shared.events).push(PlayerEvent::FileLoaded);
                        changed = true;
                    }
                    MPV_EVENT_END_FILE => {
                        let mut state = Shared::lock(&shared.state);
                        state.loaded = false;
                        let path = state.path.clone();
                        drop(state);
                        let mut events = Shared::lock(&shared.events);
                        events.push(PlayerEvent::EndFile);
                        if let Some((name, error)) = unsafe { end_file_error(event, &api, &path) } {
                            events.push(PlayerEvent::OpenFailed { name, error });
                        }
                        drop(events);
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
                // Commands are applied after the events of this round, so they see fresh state.
                let commands = std::mem::take(&mut *Shared::lock(&shared.commands));
                if !commands.is_empty() {
                    let mut state = Shared::lock(&shared.state);
                    for command in commands {
                        // Turning the volume while muted should make it audible again,
                        // like the system mixer does.
                        let unmute = state.muted
                            && matches!(
                                command,
                                PlayerCommand::AddVolume(_) | PlayerCommand::SetVolume(_)
                            );
                        if matches!(command, PlayerCommand::Open(_) | PlayerCommand::Stop) {
                            // Clear JSON caches so reopening the same file re-parses tracks/chapters.
                            json.0.clear();
                            json.1.clear();
                            json.2.clear();
                        }
                        if let PlayerCommand::SetLoopMode(mode) = command {
                            state.loop_mode = mode;
                            let (lf, lp) = match mode {
                                LoopMode::Off => ("no", "no"),
                                LoopMode::One => ("inf", "no"),
                                LoopMode::All => ("no", "inf"),
                            };
                            send(&api, handle, 0, &["set".into(), "loop-file".into(), lf.into()]);
                            send(&api, handle, 0, &["set".into(), "loop-playlist".into(), lp.into()]);
                            continue;
                        }
                        let reply_id = if let PlayerCommand::Screenshot(ref path) = command {
                            let id = next_reply_id;
                            next_reply_id = next_reply_id.wrapping_add(1).max(1);
                            pending_screenshots.insert(id, path.clone());
                            id
                        } else {
                            0
                        };
                        let args = command_args(command, &mut state);
                        send(&api, handle, reply_id, &args);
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

/// Copies one observed value out of the event; mpv owns the event memory
/// and keeps it valid until the next `mpv_wait_event` call.
/// Returns whether `state` changed.
unsafe fn apply_property(
    state: &mut PlayerState,
    json: &mut (String, String, String),
    event: *mut MpvEvent,
) -> bool {
    // SAFETY: PROPERTY_CHANGE events carry an `mpv_event_property`.
    let (name, format, data) = unsafe {
        let property = (*event).data.cast::<MpvEventProperty>();
        if property.is_null() || (*property).name.is_null() {
            return false;
        }
        (
            CStr::from_ptr((*property).name).to_bytes(),
            (*property).format,
            (*property).data,
        )
    };
    // SAFETY: `data` points at a value of the observed type, or is null when
    // the property is unavailable (format NONE).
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
            if let Some(value) = $value {
                if $target != value {
                    $target = value;
                    return true;
                }
            }
        }};
    }
    if matches!(name, b"track-list" | b"chapter-list" | b"playlist") {
        let Some(text) = text() else {
            return false;
        };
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
            b"track-list" => state.tracks = parse_tracks(cache),
            b"chapter-list" => state.chapters = parse_chapters(cache),
            _ => state.playlist = parse_playlist(cache),
        }
        return true;
    }
    match name {
        b"time-pos" => {
            if let Some(value) = number()
                && ((state.time - value).abs() >= 0.05 || (value == 0.0 && state.time != 0.0))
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
                // Stopped: mpv drops the file and its properties become unavailable,
                // so clear what was mirrored instead of leaving the last values.
                state.idle = true;
                state.loaded = false;
                state.time = 0.0;
                state.duration = 0.0;
                state.width = 0;
                state.height = 0;
                state.eof = false;
                state.title.clear();
                state.hwdec.clear();
                state.tracks.clear();
                state.chapters.clear();
                json.0.clear();
                json.1.clear();
                json.2.clear();
                return true;
            }
            set!(state.idle, Some(idle));
        }
        b"playlist-pos" => set!(state.playlist_pos, number().map(|v| v as i64)),
        b"width" => set!(state.width, number().map(|value| value.max(0.0) as u32)),
        b"height" => set!(state.height, number().map(|value| value.max(0.0) as u32)),
        b"hwdec-current" => set!(state.hwdec, text()),
        b"path" => set!(state.path, text()),
        b"media-title" => set!(state.title, text()),
        _ => {}
    }
    false
}

/// Prints one libmpv log line (enabled with SOON_MPV_LOG).
unsafe fn log_message(event: *mut MpvEvent, created: Instant) {
    let text = |ptr: *const std::ffi::c_char| {
        if ptr.is_null() {
            String::new()
        } else {
            unsafe { CStr::from_ptr(ptr) }.to_string_lossy().into_owned()
        }
    };
    let message = unsafe { (*event).data.cast::<MpvEventLogMessage>() };
    if message.is_null() {
        return;
    }
    let message = unsafe { &*message };
    eprintln!(
        "{:8.1} [mpv {}:{}] {}",
        created.elapsed().as_secs_f64() * 1000.0,
        text(message.level),
        text(message.prefix),
        text(message.text).trim_end()
    );
}

/// File name and mpv error text when a file could not be played.
unsafe fn end_file_error(event: *mut MpvEvent, api: &Api, path: &str) -> Option<(String, String)> {
    let end = unsafe { (*event).data.cast::<MpvEventEndFile>() };
    if end.is_null() || unsafe { (*end).reason } != MPV_END_FILE_REASON_ERROR {
        return None;
    }
    let error = unsafe { api.error_text((*end).error) };
    Some((file_name(path), error))
}

/// Maps a command to mpv command arguments. `state` is only touched for the
/// fields that must change before mpv reports back.
fn command_args(command: PlayerCommand, state: &mut PlayerState) -> Vec<String> {
    let arg = |values: &[&str]| values.iter().map(|value| (*value).to_owned()).collect::<Vec<_>>();
    match command {
        PlayerCommand::Open(path) => {
            state.path = path.clone();
            // Shown until mpv reports the real media title.
            state.title = file_name(&path);
            state.loaded = false;
            // Do not keep the previous file's numbers and lists on screen meanwhile.
            state.time = 0.0;
            state.duration = 0.0;
            state.tracks.clear();
            state.chapters.clear();
            state.eof = false;
            arg(&["loadfile", &path, "replace"])
        }
        PlayerCommand::OpenAdd(path) => arg(&["loadfile", &path, "append"]),
        PlayerCommand::TogglePause => {
            state.paused = !state.paused;
            arg(&["cycle", "pause"])
        }
        PlayerCommand::SetPaused(paused) => {
            state.paused = paused;
            arg(&["set", "pause", if paused { "yes" } else { "no" }])
        }
        PlayerCommand::SeekAbsolute(time) => {
            state.time = time.clamp(0.0, state.duration.max(0.0));
            arg(&["seek", &format!("{time:.3}"), "absolute+exact"])
        }
        // Keyframes only while the bar is dragged: an exact seek per frame would
        // decode from the previous keyframe dozens of times a second.
        PlayerCommand::SeekPreview(time) => {
            state.time = time.clamp(0.0, state.duration.max(0.0));
            arg(&["seek", &format!("{time:.3}"), "absolute"])
        }
        // Exact, or on a long-GOP file "5 seconds" can land 10 seconds away.
        PlayerCommand::SeekRelative(delta) => arg(&["seek", &format!("{delta:.3}"), "relative+exact"]),
        PlayerCommand::SetVolume(volume) => {
            let clamped = volume.clamp(0.0, 200.0);
            state.volume = clamped;
            state.muted = false;
            arg(&["set", "volume", &format!("{clamped:.1}")])
        }
        // mpv applies `add` itself, so fast repeated changes never start from a stale value.
        PlayerCommand::AddVolume(delta) => {
            state.volume = (state.volume + delta).clamp(0.0, 200.0);
            state.muted = false;
            arg(&["add", "volume", &format!("{delta:.1}")])
        }
        PlayerCommand::ToggleMute => {
            state.muted = !state.muted;
            arg(&["cycle", "mute"])
        }
        PlayerCommand::SetSpeed(speed) => {
            let speed = speed.clamp(0.1, 10.0);
            state.speed = speed;
            arg(&["set", "speed", &format!("{speed:.2}")])
        }
        PlayerCommand::AddSpeed(delta) => {
            let speed = (state.speed + delta).clamp(0.1, 10.0);
            state.speed = speed;
            arg(&["set", "speed", &format!("{speed:.2}")])
        }
        PlayerCommand::SetAspect(aspect) => arg(&["set", "video-aspect-override", &aspect]),
        PlayerCommand::SetRotation(degrees) => arg(&["set", "video-rotate", &degrees.to_string()]),
        PlayerCommand::SetAudioDelay(delay) => arg(&["set", "audio-delay", &format!("{delay:.3}")]),
        PlayerCommand::SetSubDelay(delay) => arg(&["set", "sub-delay", &format!("{delay:.3}")]),
        PlayerCommand::AddAudioDelay(delta) => arg(&["add", "audio-delay", &format!("{delta:.3}")]),
        PlayerCommand::AddSubDelay(delta) => arg(&["add", "sub-delay", &format!("{delta:.3}")]),
        PlayerCommand::AddSubtitle(path) => arg(&["sub-add", &path, "select"]),
        PlayerCommand::AddAudio(path) => arg(&["audio-add", &path, "select"]),
        PlayerCommand::SelectTrack(kind, id) => arg(&["set", kind.mpv_type(), &id.to_string()]),
        PlayerCommand::DisableTrack(kind) => arg(&["set", kind.mpv_type(), "no"]),
        PlayerCommand::Screenshot(path) => arg(&["screenshot-to-file", &path]),
        PlayerCommand::Next => arg(&["playlist-next"]),
        PlayerCommand::Prev => arg(&["playlist-prev"]),
        PlayerCommand::PlaylistPlay(index) => arg(&["set", "playlist-pos", &index.to_string()]),
        PlayerCommand::PlaylistRemove(index) => arg(&["playlist-remove", &index.to_string()]),
        PlayerCommand::PlaylistMove(from, dest) => {
            let mpv_to = if dest > from { dest + 1 } else { dest };
            arg(&["playlist-move", &from.to_string(), &mpv_to.to_string()])
        }
        PlayerCommand::PlaylistClear => arg(&["playlist-clear"]),
        PlayerCommand::SetLoopMode(_) => Vec::new(),
        PlayerCommand::Stop => {
            // mpv makes time-pos, duration and media-title unavailable after a
            // stop, so clear what was mirrored from the file that just closed.
            state.loaded = false;
            state.time = 0.0;
            state.duration = 0.0;
            state.title.clear();
            state.tracks.clear();
            state.chapters.clear();
            state.eof = false;
            arg(&["stop"])
        }
        PlayerCommand::SetProperty(name, value) => arg(&["set", &name, &value]),
        PlayerCommand::Command(args) => args,
        PlayerCommand::Quit => arg(&["quit"]),
    }
}

fn file_name(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_owned())
}

fn parse_playlist(json: &str) -> Vec<PlaylistItem> {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(json) else {
        return Vec::new();
    };
    let Some(items) = value.as_array() else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            let filename = item.get("filename")?.as_str()?.to_owned();
            let title = item
                .get("title")
                .and_then(|v| v.as_str())
                .filter(|t| !t.is_empty())
                .map(ToOwned::to_owned)
                .unwrap_or_else(|| file_name(&filename));
            let current = item.get("current").and_then(|v| v.as_bool()).unwrap_or(false);
            Some(PlaylistItem { filename, title, current })
        })
        .collect()
}

fn parse_chapters(json: &str) -> Vec<Chapter> {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(json) else {
        return Vec::new();
    };
    let Some(items) = value.as_array() else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            Some(Chapter {
                time: item.get("time")?.as_f64()?,
                title: item
                    .get("title")
                    .and_then(|value| value.as_str())
                    .unwrap_or_default()
                    .to_owned(),
            })
        })
        .collect()
}

fn parse_tracks(json: &str) -> Vec<Track> {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(json) else {
        return Vec::new();
    };
    let Some(items) = value.as_array() else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            let kind = match item.get("type")?.as_str()? {
                "video" => TrackKind::Video,
                "audio" => TrackKind::Audio,
                "sub" => TrackKind::Subtitle,
                _ => return None,
            };
            Some(Track {
                id: item.get("id")?.as_i64()?,
                kind,
                title: item
                    .get("title")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_owned(),
                lang: item
                    .get("lang")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_owned(),
                selected: item
                    .get("selected")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false),
                external: item
                    .get("external")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false),
            })
        })
        .collect()
}

impl PlayerBackend for LibmpvBackend {
    fn state(&self) -> &PlayerState {
        &self.state
    }

    fn command(&mut self, command: PlayerCommand) {
        // Optimistic UI feedback so clicks/keys/wheel reflect on the very next frame
        // instead of waiting for a 3-thread round trip through mpv core.
        match &command {
            PlayerCommand::Open(path) => {
                self.state.path = path.clone();
                self.state.title = file_name(path);
                self.state.loaded = false;
            }
            PlayerCommand::Stop => self.state.loaded = false,
            PlayerCommand::TogglePause => self.state.paused = !self.state.paused,
            PlayerCommand::SetPaused(paused) => self.state.paused = *paused,
            PlayerCommand::ToggleMute => self.state.muted = !self.state.muted,
            PlayerCommand::SetVolume(v) => {
                self.state.volume = v.clamp(0.0, 200.0);
                self.state.muted = false;
            }
            PlayerCommand::AddVolume(d) => {
                self.state.volume = (self.state.volume + d).clamp(0.0, 200.0);
                self.state.muted = false;
            }
            PlayerCommand::SetSpeed(s) => self.state.speed = s.clamp(0.1, 10.0),
            PlayerCommand::AddSpeed(d) => self.state.speed = (self.state.speed + d).clamp(0.1, 10.0),
            PlayerCommand::SeekAbsolute(t) | PlayerCommand::SeekPreview(t) => {
                self.state.time = t.clamp(0.0, self.state.duration.max(0.0));
            }
            PlayerCommand::SetLoopMode(mode) => self.state.loop_mode = *mode,
            PlayerCommand::PlaylistMove(from, dest)
                if *from < self.state.playlist.len()
                    && *dest < self.state.playlist.len()
                    && from != dest =>
            {
                let item = self.state.playlist.remove(*from);
                self.state.playlist.insert(*dest, item);
                if let Some(pos) = self.state.playlist.iter().position(|e| e.current) {
                    self.state.playlist_pos = pos as i64;
                }
            }
            _ => {}
        }
        Shared::lock(&self.shared.commands).push(command);
        unsafe { (self.api.wakeup)(self.handle) };
    }

    fn poll(&mut self) -> Vec<PlayerEvent> {
        let events = std::mem::take(&mut *Shared::lock(&self.shared.events));
        let revision = self.shared.revision.load(Ordering::Acquire);
        if revision != self.revision {
            self.revision = revision;
            self.state = Shared::lock(&self.shared.state).clone();
        }
        events
    }

    fn render(&mut self, target: RenderTarget) -> Result<(), String> {
        let Some(render) = self.render.as_ref() else {
            return Ok(());
        };
        unsafe { render.render(&self.api, target.fbo, target.width, target.height) }
    }

    fn set_viewport(&mut self, _width: u32, _height: u32) {}

    fn report_swap(&self) {
        if let Some(render) = self.render.as_ref() {
            unsafe { render.report_swap(&self.api) };
        }
    }
}

impl Drop for LibmpvBackend {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Release);
        unsafe { (self.api.wakeup)(self.handle) };
        if let Some(client) = self.client.take() {
            let _ = client.join();
        }
        drop(self.render.take());
        unsafe {
            (self.api.terminate_destroy)(self.handle);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_tracks() {
        let json = r#"[{"id":1,"type":"video","selected":true},{"id":2,"type":"audio","lang":"zh","title":"Chinese"}]"#;
        let tracks = parse_tracks(json);
        assert_eq!(tracks.len(), 2);
        assert_eq!(tracks[0].kind, TrackKind::Video);
        assert!(tracks[0].selected);
        assert_eq!(tracks[1].lang, "zh");
    }

    #[test]
    fn parses_chapters() {
        let json = r#"[{"time":0.0,"title":"Intro"},{"time":30.0,"title":"Main"}]"#;
        let chapters = parse_chapters(json);
        assert_eq!(chapters.len(), 2);
        assert_eq!(chapters[1].time, 30.0);
    }

    #[test]
    fn parses_playlist() {
        let json = r#"[{"filename":"/music/a.mp3","current":true},{"filename":"/music/b.flac","title":"Song B"}]"#;
        let list = parse_playlist(json);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].title, "a.mp3");
        assert!(list[0].current);
        assert_eq!(list[1].title, "Song B");
        assert!(!list[1].current);
    }

    #[test]
    fn commands_become_mpv_arguments() {
        let mut state = PlayerState { speed: 1.0, ..Default::default() };
        let open = command_args(PlayerCommand::Open("/tmp/a b/视频.mp4".to_owned()), &mut state);
        assert_eq!(open, ["loadfile", "/tmp/a b/视频.mp4", "replace"]);
        assert_eq!(state.title, "视频.mp4");
        assert!(!state.loaded);
        // Relative changes go through mpv's own `add` instead of a read-modify-write.
        let cases: [(PlayerCommand, &[&str]); 6] = [
            (PlayerCommand::AddVolume(-5.0), &["add", "volume", "-5.0"]),
            (PlayerCommand::AddVolume(2.0), &["add", "volume", "2.0"]),
            (PlayerCommand::SeekAbsolute(-3.0), &["seek", "-3.000", "absolute+exact"]),
            (PlayerCommand::DisableTrack(TrackKind::Subtitle), &["set", "sub", "no"]),
            (PlayerCommand::SelectTrack(TrackKind::Audio, 2), &["set", "audio", "2"]),
            (PlayerCommand::SetVolume(300.0), &["set", "volume", "200.0"]),
        ];
        for (command, expected) in cases {
            assert_eq!(command_args(command, &mut state), expected);
        }
        // Speed stays within 0.1-10 and updates locally so rapid key presses accumulate.
        assert_eq!(command_args(PlayerCommand::AddSpeed(0.1), &mut state), ["set", "speed", "1.10"]);
        assert_eq!(command_args(PlayerCommand::AddSpeed(0.1), &mut state), ["set", "speed", "1.20"]);
        assert_eq!(command_args(PlayerCommand::AddSpeed(20.0), &mut state), ["set", "speed", "10.00"]);
        assert_eq!(state.speed, 10.0);
        assert_eq!(command_args(PlayerCommand::SetSpeed(0.0), &mut state), ["set", "speed", "0.10"]);
        assert_eq!(state.speed, 0.1);
        assert_eq!(command_args(PlayerCommand::PlaylistMove(0, 2), &mut state), ["playlist-move", "0", "3"]);
        assert_eq!(command_args(PlayerCommand::PlaylistMove(3, 1), &mut state), ["playlist-move", "3", "1"]);
    }
}
