use std::fmt;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LoopMode {
    #[default]
    Off,
    One,
    All,
}

impl LoopMode {
    pub fn next(self) -> Self {
        match self {
            Self::Off => Self::All,
            Self::All => Self::One,
            Self::One => Self::Off,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlaylistItem {
    pub filename: String,
    pub title: String,
    pub current: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrackKind {
    Video,
    Audio,
    Subtitle,
}

impl TrackKind {
    pub fn mpv_type(self) -> &'static str {
        match self {
            Self::Video => "video",
            Self::Audio => "audio",
            Self::Subtitle => "sub",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Chapter {
    pub time: f64,
    pub title: String,
}

#[derive(Clone, Debug)]
pub struct Track {
    pub id: i64,
    pub kind: TrackKind,
    pub title: String,
    pub lang: String,
    pub selected: bool,
    pub external: bool,
}

#[derive(Clone, Debug, Default)]
pub struct PlayerState {
    pub path: String,
    pub title: String,
    pub loaded: bool,
    pub paused: bool,
    pub time: f64,
    pub duration: f64,
    pub volume: f64,
    pub muted: bool,
    pub speed: f64,
    pub width: u32,
    pub height: u32,
    pub tracks: Vec<Track>,
    pub chapters: Vec<Chapter>,
    pub playlist: Vec<PlaylistItem>,
    pub playlist_pos: i64,
    pub loop_mode: LoopMode,
    pub eof: bool,
    pub idle: bool,
    pub hwdec: String,
}

impl PlayerState {
    pub fn is_audio_only(&self) -> bool {
        self.loaded
            && !self.tracks.is_empty()
            && !self.tracks.iter().any(|t| t.kind == TrackKind::Video)
    }

    pub fn has_video(&self) -> bool {
        self.loaded && self.tracks.iter().any(|t| t.kind == TrackKind::Video)
    }

    pub fn playlist_has_video(&self) -> bool {
        self.has_video() || self.playlist.iter().any(|item| is_video_path(&item.filename))
    }
}

fn is_video_path(path: &str) -> bool {
    let ext = path.rsplit('.').next().unwrap_or("");
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "mp4" | "mkv" | "avi" | "webm" | "mov" | "ts" | "m2ts" | "flv" | "wmv"
            | "m4v" | "mpg" | "mpeg" | "3gp" | "ogv" | "rmvb" | "vob" | "asf"
    )
}

#[allow(dead_code)]
#[derive(Clone, Debug, PartialEq)]
pub enum PlayerCommand {
    Open(String),
    OpenAdd(String),
    TogglePause,
    SetPaused(bool),
    SeekAbsolute(f64),
    /// Approximate seek while the bar is dragged: keyframes only, cheap.
    SeekPreview(f64),
    SeekRelative(f64),
    SetVolume(f64),
    AddVolume(f64),
    ToggleMute,
    SetSpeed(f64),
    AddSpeed(f64),
    SetAspect(String),
    SetRotation(i32),
    SetAudioDelay(f64),
    SetSubDelay(f64),
    AddAudioDelay(f64),
    AddSubDelay(f64),
    AddSubtitle(String),
    AddAudio(String),
    SelectTrack(TrackKind, i64),
    /// Turns a track kind off (for example hiding subtitles).
    DisableTrack(TrackKind),
    Screenshot(String),
    Next,
    Prev,
    PlaylistPlay(usize),
    PlaylistRemove(usize),
    PlaylistMove(usize, usize),
    PlaylistClear,
    SetLoopMode(LoopMode),
    Stop,
    SetProperty(String, String),
    Command(Vec<String>),
    Quit,
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub enum PlayerEvent {
    FileLoaded,
    EndFile,
    Shutdown,
    ScreenshotSaved(String),
    ScreenshotFailed(String),
    OpenFailed { name: String, error: String },
    Error(String),
}

#[derive(Clone, Copy, Debug, Default)]
pub struct RenderTarget {
    pub fbo: i32,
    pub width: i32,
    pub height: i32,
}

impl fmt::Display for TrackKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.mpv_type())
    }
}

/// UI only talks to this trait. libmpv types stay inside backend implementations.
pub trait PlayerBackend {
    fn state(&self) -> &PlayerState;
    fn command(&mut self, command: PlayerCommand);
    fn poll(&mut self) -> Vec<PlayerEvent>;
    fn render(&mut self, target: RenderTarget) -> Result<(), String>;
    fn set_viewport(&mut self, width: u32, height: u32);
    fn report_swap(&self) {}
}

/// A backend for tests and for proving the UI does not depend on libmpv.
#[allow(dead_code)]
#[derive(Default)]
pub struct MockBackend {
    state: PlayerState,
    events: Vec<PlayerEvent>,
}

#[allow(dead_code)]
impl MockBackend {
    pub fn new() -> Self {
        Self::default()
    }
}

impl PlayerBackend for MockBackend {
    fn state(&self) -> &PlayerState {
        &self.state
    }

    fn command(&mut self, command: PlayerCommand) {
        match command {
            PlayerCommand::Open(path) => {
                self.state.path = path;
                self.state.loaded = true;
                self.state.duration = 60.0;
                self.state.volume = 100.0;
                self.state.speed = 1.0;
                self.events.push(PlayerEvent::FileLoaded);
            }
            PlayerCommand::TogglePause => self.state.paused = !self.state.paused,
            PlayerCommand::SetPaused(paused) => self.state.paused = paused,
            PlayerCommand::SeekAbsolute(time) => self.state.time = time.clamp(0.0, self.state.duration),
            PlayerCommand::SeekRelative(delta) => {
                self.state.time = (self.state.time + delta).clamp(0.0, self.state.duration);
            }
            PlayerCommand::SetVolume(volume) => self.state.volume = volume.clamp(0.0, 200.0),
            PlayerCommand::AddAudioDelay(_) | PlayerCommand::AddSubDelay(_) => {}
            PlayerCommand::AddVolume(delta) => {
                self.state.volume = (self.state.volume + delta).clamp(0.0, 200.0)
            }
            PlayerCommand::ToggleMute => self.state.muted = !self.state.muted,
            PlayerCommand::SetSpeed(speed) => self.state.speed = speed,
            PlayerCommand::AddSpeed(delta) => self.state.speed = (self.state.speed + delta).clamp(0.1, 10.0),
            PlayerCommand::Stop => self.state.loaded = false,
            _ => {}
        }
    }

    fn poll(&mut self) -> Vec<PlayerEvent> {
        std::mem::take(&mut self.events)
    }

    fn render(&mut self, _target: RenderTarget) -> Result<(), String> {
        Ok(())
    }

    fn set_viewport(&mut self, width: u32, height: u32) {
        self.state.width = width;
        self.state.height = height;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mock_backend_playback_flow() {
        let mut backend = MockBackend::new();
        backend.command(PlayerCommand::Open("demo.mp4".to_owned()));
        assert!(backend.state().loaded);
        assert_eq!(backend.state().duration, 60.0);
        backend.command(PlayerCommand::TogglePause);
        assert!(backend.state().paused);
        backend.command(PlayerCommand::SeekAbsolute(15.0));
        assert_eq!(backend.state().time, 15.0);
        backend.command(PlayerCommand::SeekRelative(-5.0));
        assert_eq!(backend.state().time, 10.0);
        backend.command(PlayerCommand::SetVolume(120.0));
        assert_eq!(backend.state().volume, 120.0);
        assert!(matches!(backend.poll().as_slice(), [PlayerEvent::FileLoaded]));
        let mut s = PlayerState::default();
        s.playlist = vec![PlaylistItem { filename: "a.mp3".into(), title: String::new(), current: true }];
        assert!(!s.playlist_has_video());
        s.playlist.push(PlaylistItem { filename: "b.MKV".into(), title: String::new(), current: false });
        assert!(s.playlist_has_video());
    }
}
