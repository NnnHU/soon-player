use std::sync::Arc;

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

/// Snapshot of playback state mirrored from libmpv.
/// Collections use `Arc<[T]>` so high-frequency `time-pos` updates clone in O(1) with zero heap copies.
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
    pub tracks: Arc<[Track]>,
    pub chapters: Arc<[Chapter]>,
    pub playlist: Arc<[PlaylistItem]>,
    pub playlist_pos: i64,
    pub loop_mode: LoopMode,
    pub eof: bool,
    pub idle: bool,
    pub hwdec: String,
}

impl PlayerState {
    pub fn is_audio_only(&self) -> bool {
        self.loaded && !self.tracks.is_empty() && !self.tracks.iter().any(|t| t.kind == TrackKind::Video)
    }

    pub fn has_video(&self) -> bool {
        self.loaded && self.tracks.iter().any(|t| t.kind == TrackKind::Video)
    }

    pub fn playlist_has_video(&self) -> bool {
        self.has_video() || self.playlist.iter().any(|item| is_video_path(&item.filename))
    }
}

pub fn is_audio_path(path: &str) -> bool {
    let ext = path.rsplit('.').next().unwrap_or("");
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "mp3" | "flac" | "wav" | "ogg" | "m4a" | "aac" | "opus" | "wma" | "ape" | "alac" | "aiff"
    )
}

fn is_video_path(path: &str) -> bool {
    let ext = path.rsplit('.').next().unwrap_or("");
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "mp4" | "mkv" | "avi" | "webm" | "mov" | "ts" | "m2ts" | "flv" | "wmv"
            | "m4v" | "mpg" | "mpeg" | "3gp" | "ogv" | "rmvb" | "vob" | "asf"
    )
}

#[derive(Clone, Debug, PartialEq)]
pub enum PlayerCommand {
    Open(String),
    OpenAdd(String),
    /// Loads a playlist and starts directly at `start_index` without playing track 0 first.
    OpenPlaylist { paths: Vec<String>, start_index: usize },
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
    AddAudioDelay(f64),
    AddSubDelay(f64),
    AddSubtitle(String),
    SelectTrack(TrackKind, i64),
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
}

#[derive(Clone, Debug)]
pub enum PlayerEvent {
    FileLoaded,
    EndFile,
    Shutdown,
    ScreenshotSaved(String),
    ScreenshotFailed(String),
    OpenFailed { name: String, error: String },
}

#[derive(Clone, Copy, Debug, Default)]
pub struct RenderTarget {
    pub fbo: i32,
    pub width: i32,
    pub height: i32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_audio_video_playlists_and_clones_collections_zero_copy() {
        let mut s = PlayerState::default();
        s.playlist = Arc::from([PlaylistItem { filename: "a.mp3".into(), title: String::new(), current: true }]);
        assert!(!s.playlist_has_video());
        assert!(is_audio_path("Track.FLAC"));
        assert!(!is_audio_path("movie.mkv"));
        let cloned = s.clone();
        assert!(Arc::ptr_eq(&s.playlist, &cloned.playlist));
        s.playlist = Arc::from([
            PlaylistItem { filename: "a.mp3".into(), title: String::new(), current: true },
            PlaylistItem { filename: "b.MKV".into(), title: String::new(), current: false },
        ]);
        assert!(s.playlist_has_video());
    }
}
