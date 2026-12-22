pub mod controls;
pub mod i18n;
pub mod icons;
pub mod menu;
pub mod overlay;
pub mod settings;
pub mod theme;
pub mod titlebar;

use std::collections::HashMap;
use std::time::Instant;

use crate::player::{LoopMode, PlayerCommand, PlayerState};
use egui::Key;
use serde::{Deserialize, Serialize};

pub use i18n::{Lang, Language};
pub use theme::{InkTheme, ThemePalette};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ControlSettings {
    pub language: Language,
    pub theme: InkTheme,
    pub play_pause: bool,
    pub stop: bool,
    pub prev: bool,
    pub next: bool,
    pub time: bool,
    pub seek: bool,
    pub volume: bool,
    pub speed: bool,
    pub tracks: bool,
    pub more: bool,
    pub fullscreen: bool,
    pub center_play: bool,
    pub auto_music_mode: bool,
    pub playlist: bool,
    pub loop_mode: LoopMode,
}

impl Default for ControlSettings {
    fn default() -> Self {
        Self {
            language: Language::default(),
            theme: InkTheme::default(),
            play_pause: true,
            stop: true,
            prev: true,
            next: true,
            time: true,
            seek: true,
            volume: true,
            speed: true,
            tracks: true,
            more: true,
            fullscreen: true,
            center_play: true,
            auto_music_mode: true,
            playlist: true,
            loop_mode: LoopMode::Off,
        }
    }
}

#[derive(Clone, Debug)]
pub enum UiAction {
    Player(PlayerCommand),
    OpenFile,
    AddFiles,
    LoadSubtitle,
    NewWindow,
    CloseWindow,
    Minimize,
    ToggleMaximize,
    ToggleFullscreen,
    ExitFullscreen,
    ToggleOnTop,
    ToggleMusicMode,
    TogglePlaylist,
    CycleLoopMode,
    SetLoopMode(LoopMode),
    Screenshot,
    OpenSettings,
    /// Hands the settings to every window so they stay in sync.
    SettingsChanged(ControlSettings),
    SetTheme(InkTheme),
    SetLanguage(Language),
    DragWindow,
    Quit,
}

#[derive(Default)]
pub struct UiState {
    pub menu_open: bool,
    pub menu_pos: egui::Pos2,
    pub menu_just_opened: bool,
    pub settings_open: bool,
    pub music_mode: bool,
    pub music_override: Option<bool>,
    pub playlist_open: bool,
    pub playlist_drag: Option<usize>,
    /// Cached track durations by playlist filename (`None` = probed/unavailable).
    pub durations: HashMap<String, Option<f64>>,
    pub settings: ControlSettings,
    /// When the volume was last changed by the wheel or the keyboard.
    pub volume_changed: Option<Instant>,
    /// Short-lived message (playback error, screenshot path) and when it appeared.
    pub notice: Option<(String, Instant)>,
    /// Where the seek bar was last dragged to, for the exact seek on release.
    pub seek_target: Option<f64>,
}

impl UiState {
    pub fn open_menu(&mut self, pos: egui::Pos2) {
        self.menu_open = true;
        self.menu_pos = pos;
        self.menu_just_opened = true;
    }
}

pub fn configure(ctx: &egui::Context, theme: InkTheme) {
    theme::configure(ctx, theme);
}

pub fn apply_theme(ctx: &egui::Context, theme: InkTheme) {
    theme::apply(ctx, theme);
}

pub fn shortcuts(ctx: &egui::Context, ui_blocked: bool) -> Vec<UiAction> {
    let mut actions = Vec::new();
    // The settings window can be closed with the same key that opened it.
    ctx.input(|input| {
        if input.key_pressed(Key::F10)
            || (input.modifiers.command && input.key_pressed(Key::Comma))
        {
            actions.push(UiAction::OpenSettings);
        }
    });
    if ui_blocked {
        return actions;
    }
    // Clicked buttons keep the keyboard focus, which would turn Space and Enter
    // into "press that button again". There are no text inputs, so take it back.
    if !ctx.text_edit_focused()
        && let Some(focused) = ctx.memory(|memory| memory.focused())
    {
        ctx.memory_mut(|memory| memory.surrender_focus(focused));
    }
    ctx.input(|input| {
        let m = input.modifiers;
        let pressed = |key| input.key_pressed(key);
        let no_mod = !m.ctrl && !m.alt && !m.command;
        if no_mod && pressed(Key::Space) {
            actions.push(UiAction::Player(PlayerCommand::TogglePause));
        }
        if (no_mod && (pressed(Key::F) || pressed(Key::Enter) || pressed(Key::F11)))
            || (m.alt && !m.ctrl && !m.command && pressed(Key::Enter))
        {
            actions.push(UiAction::ToggleFullscreen);
        }
        if no_mod && pressed(Key::Escape) {
            actions.push(UiAction::ExitFullscreen);
        }
        if !m.alt && pressed(Key::ArrowLeft) {
            let seconds = if m.command { 60.0 } else if m.shift { 1.0 } else { 5.0 };
            actions.push(UiAction::Player(PlayerCommand::SeekRelative(-seconds)));
        }
        if !m.alt && pressed(Key::ArrowRight) {
            let seconds = if m.command { 60.0 } else if m.shift { 1.0 } else { 5.0 };
            actions.push(UiAction::Player(PlayerCommand::SeekRelative(seconds)));
        }
        if no_mod && pressed(Key::ArrowUp) {
            actions.push(UiAction::Player(PlayerCommand::AddVolume(2.0)));
        }
        if no_mod && pressed(Key::ArrowDown) {
            actions.push(UiAction::Player(PlayerCommand::AddVolume(-2.0)));
        }
        if no_mod && pressed(Key::PageUp) {
            actions.push(UiAction::Player(PlayerCommand::Prev));
        }
        if no_mod && pressed(Key::PageDown) {
            actions.push(UiAction::Player(PlayerCommand::Next));
        }
        if no_mod && pressed(Key::M) {
            actions.push(UiAction::Player(PlayerCommand::ToggleMute));
        }
        if (no_mod || m.command) && !m.alt && pressed(Key::Q) {
            actions.push(UiAction::Quit);
        }
        if no_mod && pressed(Key::F5) {
            actions.push(UiAction::Screenshot);
        }
        if no_mod && pressed(Key::OpenBracket) {
            actions.push(UiAction::Player(PlayerCommand::AddSpeed(-0.1)));
        }
        if no_mod && pressed(Key::CloseBracket) {
            actions.push(UiAction::Player(PlayerCommand::AddSpeed(0.1)));
        }
        if no_mod && pressed(Key::Backspace) {
            actions.push(UiAction::Player(PlayerCommand::SetSpeed(1.0)));
        }
        if m.command && !m.alt && pressed(Key::O) {
            actions.push(UiAction::OpenFile);
        }
        if m.command && !m.alt && pressed(Key::N) {
            actions.push(UiAction::NewWindow);
        }
        if m.command && !m.alt && pressed(Key::W) {
            actions.push(UiAction::CloseWindow);
        }
        if m.command && !m.alt && pressed(Key::T) {
            actions.push(UiAction::ToggleOnTop);
        }
        if no_mod && pressed(Key::L) {
            actions.push(UiAction::TogglePlaylist);
        }
        if no_mod && pressed(Key::R) {
            actions.push(UiAction::CycleLoopMode);
        }
        if m.command && !m.alt && pressed(Key::M) {
            actions.push(UiAction::ToggleMusicMode);
        }
    });
    actions
}

/// Mouse wheel over the window: volume by default, seeking with Shift.
/// Input that egui used itself (a scrolling menu) is left alone.
pub fn wheel(ctx: &egui::Context) -> Vec<UiAction> {
    let (deltas, smooth, modifiers) = ctx.input(|input| {
        let deltas = input
            .events
            .iter()
            .filter_map(|event| match event {
                // macOS momentum: the volume should stop where the fingers did.
                egui::Event::MouseWheel {
                    source: egui::MouseWheelSource::Momentum,
                    ..
                } => None,
                egui::Event::MouseWheel { unit, delta, .. } => Some((*unit, *delta)),
                _ => None,
            })
            .collect::<Vec<_>>();
        (deltas, input.smooth_scroll_delta, input.modifiers)
    });
    if deltas.is_empty() {
        return Vec::new();
    }
    let scrolled = deltas.iter().any(|(_, delta)| delta.y != 0.0);
    // A ScrollArea under the pointer zeroes this. Ctrl and Shift reroute egui's
    // own scrolling, so then it says nothing about whether egui used the input.
    let used_by_egui = scrolled && smooth.y == 0.0 && !(modifiers.ctrl || modifiers.shift);
    let Some(command) = (!used_by_egui)
        .then(|| wheel_command(&deltas, modifiers.shift))
        .flatten()
    else {
        return Vec::new();
    };
    vec![UiAction::Player(command)]
}

/// What one frame of wheel input does. A wheel notch is one line, or 15 points
/// on a touchpad; each notch is worth 5 (volume percent, or seconds with Shift).
fn wheel_command(deltas: &[(egui::MouseWheelUnit, egui::Vec2)], shift: bool) -> Option<PlayerCommand> {
    let notches: f32 = deltas
        .iter()
        .map(|(unit, delta)| match unit {
            egui::MouseWheelUnit::Point => delta.y / 15.0,
            _ => delta.y,
        })
        .sum();
    if notches == 0.0 {
        return None;
    }
    let amount = (notches * 5.0) as f64;
    Some(if shift {
        PlayerCommand::SeekRelative(amount)
    } else {
        PlayerCommand::AddVolume(amount)
    })
}

pub fn title(ui: &mut egui::Ui, state: &PlayerState) {
    let label = if state.title.is_empty() {
        "Soon Player".to_owned()
    } else {
        state.title.clone()
    };
    // Long file names end in "…" instead of running under the window buttons.
    ui.add(egui::Label::new(egui::RichText::new(label).size(14.0)).truncate());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wheel_changes_volume_per_notch() {
        use egui::MouseWheelUnit::{Line, Point};
        let command = |deltas: &[(egui::MouseWheelUnit, egui::Vec2)], shift| {
            wheel_command(deltas, shift)
        };
        assert_eq!(command(&[(Line, egui::vec2(0.0, 1.0))], false), Some(PlayerCommand::AddVolume(5.0)));
        assert_eq!(command(&[(Line, egui::vec2(0.0, -1.0))], false), Some(PlayerCommand::AddVolume(-5.0)));
        // Two events in one frame add up, and touchpad points count as fractions of a notch.
        assert_eq!(
            command(&[(Line, egui::vec2(0.0, 1.0)), (Line, egui::vec2(0.0, -0.5))], false),
            Some(PlayerCommand::AddVolume(2.5))
        );
        assert_eq!(command(&[(Point, egui::vec2(0.0, 7.5))], false), Some(PlayerCommand::AddVolume(2.5)));
        // Shift turns the wheel into seeking; sideways scrolling does nothing.
        assert_eq!(command(&[(Line, egui::vec2(0.0, 2.0))], true), Some(PlayerCommand::SeekRelative(10.0)));
        assert_eq!(command(&[(Point, egui::vec2(30.0, 0.0))], false), None);
    }
}
