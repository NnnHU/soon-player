use egui::{Button, Key, RichText};
use crate::player::{LoopMode, PlayerCommand, PlayerState, TrackKind};

use super::{controls, ControlSettings, InkTheme, Lang, Language, UiAction, UiState};

fn item(ui: &mut egui::Ui, label: &str, shortcut: &str, enabled: bool, action: UiAction, actions: &mut Vec<UiAction>) {
    let btn = Button::new(RichText::new(label).size(14.0)).shortcut_text(shortcut).frame(false).min_size(egui::vec2(240.0, 27.0));
    if ui.add_enabled(enabled, btn).clicked() {
        actions.push(action);
        ui.close();
    }
}

fn radio_item(ui: &mut egui::Ui, label: &str, selected: bool, dot_color: egui::Color32, width: f32) -> bool {
    let btn = Button::new(RichText::new(label).size(13.0)).frame(false).min_size(egui::vec2(width, 25.0));
    let row = egui::Frame::new().inner_margin(egui::Margin::symmetric(16, 0)).show(ui, |ui| ui.add(btn));
    if selected {
        ui.painter().circle_filled(egui::pos2(row.response.rect.left() + 9.0, row.response.rect.center().y), 3.5, dot_color);
    }
    row.inner.clicked()
}

pub fn track_items(ui: &mut egui::Ui, state: &PlayerState, kind: TrackKind, lang: Lang, actions: &mut Vec<UiAction>) {
    let s = lang.strings();
    let tracks: Vec<_> = state.tracks.iter().filter(|t| t.kind == kind).collect();
    if tracks.is_empty() {
        ui.add_enabled(false, Button::new(RichText::new(&s.none).size(13.0)).frame(false).min_size(egui::vec2(220.0, 25.0)));
        return;
    }
    for track in tracks {
        let base = if !track.title.is_empty() {
            track.title.clone()
        } else if !track.lang.is_empty() {
            format!("#{} ({})", track.id, track.lang)
        } else {
            format!("#{}", track.id)
        };
        let title = if track.external { format!("{base}{}", s.external_suffix) } else { base };
        if radio_item(ui, &title, track.selected, ui.visuals().strong_text_color(), 220.0) {
            let cmd = if track.selected { PlayerCommand::DisableTrack(kind) } else { PlayerCommand::SelectTrack(kind, track.id) };
            actions.push(UiAction::Player(cmd));
            ui.close();
        }
    }
}

pub fn tracks_submenu(ui: &mut egui::Ui, state: &PlayerState, lang: Lang, compact_labels: bool, actions: &mut Vec<UiAction>) {
    let s = lang.strings();
    let (v, a, sub) = if compact_labels {
        (&s.track_video, &s.track_audio, &s.track_sub)
    } else {
        (&s.video_tracks, &s.audio_tracks, &s.sub_tracks)
    };
    ui.menu_button(v, |ui| track_items(ui, state, TrackKind::Video, lang, actions));
    ui.menu_button(a, |ui| track_items(ui, state, TrackKind::Audio, lang, actions));
    ui.menu_button(sub, |ui| track_items(ui, state, TrackKind::Subtitle, lang, actions));
    let load = if compact_labels {
        ui.button(&s.load_subtitle)
    } else {
        ui.add(Button::new(RichText::new(&s.load_subtitle).size(13.0)).frame(false).min_size(egui::vec2(220.0, 25.0)))
    };
    if load.clicked() {
        actions.push(UiAction::LoadSubtitle);
        ui.close();
    }
}

pub fn speed_items(ui: &mut egui::Ui, compact: bool, actions: &mut Vec<UiAction>) {
    for (label, value) in [("0.5x", 0.5), ("0.75x", 0.75), ("1.0x", 1.0), ("1.25x", 1.25), ("1.5x", 1.5), ("2.0x", 2.0), ("3.0x", 3.0)] {
        if compact {
            if ui.button(label).clicked() {
                actions.push(UiAction::Player(PlayerCommand::SetSpeed(value)));
                ui.close();
            }
        } else {
            item(ui, label, "", true, UiAction::Player(PlayerCommand::SetSpeed(value)), actions);
        }
    }
}

pub fn build_menu(
    ui: &mut egui::Ui,
    state: &PlayerState,
    settings: &ControlSettings,
    music_mode: bool,
    actions: &mut Vec<UiAction>,
) {
    let lang = settings.language.resolve();
    let s = lang.strings();
    let accent = settings.theme.palette().accent;
    ui.set_min_width(240.0);
    item(ui, &s.open_file, "Ctrl+O", true, UiAction::OpenFile, actions);
    item(ui, &s.playlist_add, "", true, UiAction::AddFiles, actions);
    item(ui, &s.new_window, "Ctrl+N", true, UiAction::NewWindow, actions);
    item(ui, &s.settings_ellipsis, "Ctrl+,", true, UiAction::OpenSettings, actions);
    ui.separator();
    item(ui, if state.paused { &s.play } else { &s.pause }, "Space", state.loaded, UiAction::Player(PlayerCommand::TogglePause), actions);
    item(ui, &s.stop, "", state.loaded, UiAction::Player(PlayerCommand::Stop), actions);
    item(ui, &s.prev_file, "PgUp", true, UiAction::Player(PlayerCommand::Prev), actions);
    item(ui, &s.next_file, "PgDn", true, UiAction::Player(PlayerCommand::Next), actions);
    item(ui, &s.playlist, "L", true, UiAction::TogglePlaylist, actions);
    ui.menu_button(&s.loop_mode, |ui| {
        for mode in [LoopMode::Off, LoopMode::One, LoopMode::All] {
            if radio_item(ui, lang.loop_label(mode), mode == state.loop_mode, accent, 170.0) {
                actions.push(UiAction::SetLoopMode(mode));
                ui.close();
            }
        }
    });
    item(ui, if music_mode { &s.video_mode } else { &s.music_mode }, "Ctrl+M", true, UiAction::ToggleMusicMode, actions);
    ui.separator();
    ui.menu_button(&s.chapters, |ui| {
        if state.chapters.is_empty() {
            ui.add_enabled(false, Button::new(RichText::new(&s.no_chapters).size(13.0)).frame(false).min_size(egui::vec2(220.0, 25.0)));
        } else {
            for ch in state.chapters.iter() {
                let stamp = controls::timecode(ch.time);
                let label = if ch.title.is_empty() { stamp } else { format!("{stamp}  {}", ch.title) };
                item(ui, &label, "", true, UiAction::Player(PlayerCommand::SeekAbsolute(ch.time)), actions);
            }
        }
    });
    ui.menu_button(&s.btn_tracks, |ui| tracks_submenu(ui, state, lang, false, actions));
    ui.menu_button(&s.speed, |ui| speed_items(ui, false, actions));
    ui.menu_button(&s.aspect, |ui| {
        for (label, value) in [(s.aspect_default.as_str(), "no"), ("16:9", "16:9"), ("4:3", "4:3"), ("2.35:1", "2.35:1")] {
            item(ui, label, "", true, UiAction::Player(PlayerCommand::SetAspect(value.to_owned())), actions);
        }
    });
    ui.menu_button(&s.rotation, |ui| {
        for (label, value) in [("0°", 0), ("90°", 90), ("180°", 180), ("270°", 270)] {
            item(ui, label, "", true, UiAction::Player(PlayerCommand::SetRotation(value)), actions);
        }
    });
    ui.menu_button(&s.av_sync, |ui| {
        ui.menu_button(&s.sub_sync, |ui| {
            for (sign, delta) in [("+0.1", 0.1), ("-0.1", -0.1), ("+0.5", 0.5), ("-0.5", -0.5)] {
                item(ui, &format!("{sign} {}", s.sec_unit), "", true, UiAction::Player(PlayerCommand::AddSubDelay(delta)), actions);
            }
        });
        ui.menu_button(&s.audio_sync, |ui| {
            for (sign, delta) in [("+0.1", 0.1), ("-0.1", -0.1)] {
                item(ui, &format!("{sign} {}", s.sec_unit), "", true, UiAction::Player(PlayerCommand::AddAudioDelay(delta)), actions);
            }
        });
    });
    ui.menu_button(&s.ink_theme, |ui| {
        for theme in InkTheme::ALL {
            if radio_item(ui, lang.theme_label(theme), theme == settings.theme, theme.palette().accent, 200.0) {
                actions.push(UiAction::SetTheme(theme));
                ui.close();
            }
        }
    });
    ui.menu_button(&s.language, |ui| {
        egui::ScrollArea::vertical().max_height(320.0).auto_shrink([true, true]).show(ui, |ui| {
            for option in Language::ALL {
                if radio_item(ui, lang.language_label(option), option == settings.language, accent, 190.0) {
                    actions.push(UiAction::SetLanguage(option));
                    ui.close();
                }
            }
        });
    });
    ui.separator();
    item(ui, &s.fullscreen, "F / Enter", true, UiAction::ToggleFullscreen, actions);
    item(ui, &s.on_top, "Ctrl+T", true, UiAction::ToggleOnTop, actions);
    item(ui, &s.screenshot, "F5", true, UiAction::Screenshot, actions);
    item(ui, &s.close, "Ctrl+W", true, UiAction::CloseWindow, actions);
    item(ui, &s.quit, "Q", true, UiAction::Quit, actions);
}

/// Returns `true` if a click outside the menu just dismissed it on this frame.
pub fn show_context_menu(ctx: &egui::Context, state: &PlayerState, ui_state: &mut UiState, actions: &mut Vec<UiAction>) -> bool {
    if !ui_state.menu_open {
        return false;
    }
    let settings = ui_state.settings;
    let p = settings.theme.palette();
    let before = actions.len();
    let area = egui::Area::new(egui::Id::unique("context-menu"))
        .fixed_pos(ui_state.menu_pos)
        .order(egui::Order::Foreground)
        .constrain_to(ctx.content_rect())
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(p.menu_fill)
                .stroke(egui::Stroke::new(1.0, p.menu_stroke))
                .corner_radius(4)
                .inner_margin(6.0)
                .show(ui, |ui| {
                    let max_h = (ctx.content_rect().height() - 24.0).max(60.0);
                    ui.set_max_width(300.0);
                    egui::ScrollArea::vertical().max_height(max_h).max_width(300.0).auto_shrink([true, true])
                        .show(ui, |ui| build_menu(ui, state, &settings, ui_state.music_mode, actions));
                });
        });
    let over_menu = ctx.input(|i| i.pointer.interact_pos()).is_some_and(|pos| {
        area.response.rect.contains(pos) || ctx.layer_id_at(pos).is_some_and(|l| l.order == egui::Order::Foreground)
    });
    let clicked_outside = !ui_state.menu_just_opened
        && !over_menu
        && ctx.input(|i| i.pointer.primary_pressed() || i.pointer.button_pressed(egui::PointerButton::Middle));
    if actions.len() > before || clicked_outside || ctx.input(|i| i.key_pressed(Key::Escape)) {
        ui_state.menu_open = false;
        ctx.request_repaint();
    }
    ui_state.menu_just_opened = false;
    clicked_outside
}

#[cfg(test)]
mod tests {
    use super::controls::timecode;

    #[test]
    fn formats_chapter_timestamps_cleanly() {
        assert_eq!(timecode(-1.5), "00:00");
        assert_eq!(timecode(125.0), "02:05");
        assert_eq!(timecode(3661.0), "01:01:01");
    }
}
