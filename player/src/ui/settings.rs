use std::fs;
use std::path::PathBuf;

use crate::ui::{ControlSettings, InkTheme, Language, UiAction, UiState};

fn settings_path() -> PathBuf {
    #[cfg(windows)]
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    #[cfg(not(windows))]
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("soon-player").join("settings.json")
}

pub fn load() -> ControlSettings {
    load_from(&settings_path())
}

fn load_from(path: &PathBuf) -> ControlSettings {
    fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub fn save(settings: &ControlSettings) {
    save_to(&settings_path(), settings);
}

fn save_to(path: &PathBuf, settings: &ControlSettings) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(text) = serde_json::to_string_pretty(settings) {
        let tmp = path.with_extension(format!("json.tmp.{}", std::process::id()));
        if fs::write(&tmp, text).is_ok() && fs::rename(&tmp, path).is_err() {
            let _ = fs::remove_file(&tmp);
        }
    }
}

pub fn show(ctx: &egui::Context, ui_state: &mut UiState, actions: &mut Vec<UiAction>) {
    if !ui_state.settings_open {
        return;
    }
    let mut open = ui_state.settings_open;
    let mut settings = ui_state.settings;
    let before = settings;
    let lang = settings.language.resolve();
    let s = lang.strings();
    egui::Window::new(&s.settings_title)
        .id(egui::Id::unique("settings-window"))
        .open(&mut open)
        .resizable(false)
        .collapsible(false)
        .default_width(300.0)
        .pivot(egui::Align2::CENTER_CENTER)
        .default_pos(ctx.content_rect().center())
        .show(ctx, |ui| {
            let max_h = (ctx.content_rect().height() - 56.0).max(80.0);
            egui::ScrollArea::vertical().max_height(max_h).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(&s.language);
                egui::ComboBox::from_id_salt("language-select")
                    .selected_text(lang.language_label(settings.language))
                    .show_ui(ui, |ui| {
                        for option in Language::ALL {
                            ui.selectable_value(
                                &mut settings.language,
                                option,
                                lang.language_label(option),
                            );
                        }
                    });
            });
            ui.separator();
            ui.label(&s.ink_theme);
            for theme in InkTheme::ALL {
                let p = theme.palette();
                ui.horizontal(|ui| {
                    let (swatch, _) = ui.allocate_exact_size(
                        egui::vec2(26.0, 14.0),
                        egui::Sense::hover(),
                    );
                    let half = egui::Rect::from_min_max(
                        swatch.min,
                        egui::pos2(swatch.center().x, swatch.max.y),
                    );
                    let right = egui::Rect::from_min_max(
                        egui::pos2(swatch.center().x, swatch.min.y),
                        swatch.max,
                    );
                    ui.painter().rect_filled(half, 2.0, p.bg_top);
                    ui.painter().rect_filled(right, 2.0, p.accent);
                    ui.painter().rect_stroke(
                        swatch,
                        2.0,
                        egui::Stroke::new(1.0, p.menu_stroke),
                        egui::StrokeKind::Inside,
                    );
                    ui.radio_value(&mut settings.theme, theme, lang.theme_label(theme));
                });
            }
            ui.separator();
            ui.label(&s.visible_controls);
            ui.checkbox(&mut settings.play_pause, &s.ctrl_play_pause);
            ui.checkbox(&mut settings.stop, &s.ctrl_stop);
            ui.checkbox(&mut settings.prev, &s.ctrl_prev);
            ui.checkbox(&mut settings.next, &s.ctrl_next);
            ui.checkbox(&mut settings.time, &s.ctrl_time);
            ui.checkbox(&mut settings.seek, &s.ctrl_seek);
            ui.checkbox(&mut settings.volume, &s.ctrl_volume);
            ui.checkbox(&mut settings.speed, &s.ctrl_speed);
            ui.checkbox(&mut settings.tracks, &s.ctrl_tracks);
            ui.checkbox(&mut settings.more, &s.ctrl_more);
            ui.checkbox(&mut settings.fullscreen, &s.ctrl_fullscreen);
            ui.checkbox(&mut settings.center_play, &s.ctrl_center_play);
            ui.checkbox(&mut settings.playlist, &s.ctrl_playlist);
            ui.checkbox(&mut settings.auto_music_mode, &s.auto_music_mode);
            ui.separator();
            if ui.button(&s.reset_default).clicked() {
                settings = ControlSettings::default();
            }
            });
        });
    if settings != before {
        save(&settings);
        actions.push(UiAction::SettingsChanged(settings));
    }
    ui_state.settings_open = open;
    ui_state.settings = settings;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_and_loads_atomically_without_leaving_temp_files() {
        let dir = std::env::temp_dir().join(format!("soon-player-test-{}", std::process::id()));
        let path = dir.join("settings.json");
        let custom = ControlSettings {
            theme: InkTheme::Xuanzhi,
            stop: false,
            volume: false,
            ..ControlSettings::default()
        };
        save_to(&path, &custom);
        assert_eq!(load_from(&path), custom);
        assert!(!path.with_extension(format!("json.tmp.{}", std::process::id())).exists());
        // Old settings files without a `theme` field still load with the default theme.
        let legacy: ControlSettings = serde_json::from_str(r#"{"stop":false}"#).unwrap();
        assert_eq!(legacy.theme, InkTheme::Songyan);
        assert!(!legacy.stop);
        let _ = fs::remove_dir_all(&dir);
    }
}
