use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::ui::{icons, ControlSettings, InkTheme, Language, UiAction, UiState};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedSession {
    pub paths: Vec<String>,
    pub index: usize,
    pub time: f64,
    pub playlist_open: bool,
}

fn config_file(name: &str) -> PathBuf {
    #[cfg(windows)]
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    #[cfg(not(windows))]
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("soon-player").join(name)
}

fn load_json<T: for<'de> Deserialize<'de> + Default>(path: &PathBuf) -> T {
    fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn save_json<T: Serialize>(path: &PathBuf, value: &T) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(text) = serde_json::to_string_pretty(value) {
        let tmp = path.with_extension(format!("json.tmp.{}", std::process::id()));
        if fs::write(&tmp, text).is_ok() && fs::rename(&tmp, path).is_err() {
            let _ = fs::remove_file(&tmp);
        }
    }
}

pub fn load() -> ControlSettings { load_json(&config_file("settings.json")) }
pub fn save(settings: &ControlSettings) { save_json(&config_file("settings.json"), settings); }
pub fn load_session() -> SavedSession { load_json(&config_file("session.json")) }
pub fn save_session(session: &SavedSession) { save_json(&config_file("session.json"), session); }
pub fn clear_session() { let _ = fs::remove_file(config_file("session.json")); }

pub fn show(ctx: &egui::Context, ui_state: &mut UiState, actions: &mut Vec<UiAction>) {
    if !ui_state.settings_open {
        return;
    }
    let mut open = ui_state.settings_open;
    let mut settings = ui_state.settings;
    let before = settings;
    let lang = settings.language.resolve();
    let s = lang.strings();
    let modal = egui::Modal::new(egui::Id::unique("settings-window"))
        .backdrop_color(egui::Color32::from_black_alpha(110))
        .show(ctx, |ui| {
            ui.set_width(300.0_f32.min((ctx.content_rect().width() - 32.0).max(200.0)));
            ui.horizontal(|ui| {
                ui.strong(&s.settings_title);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icons::button(ui, icons::Icon::Close, &s.tip_close).clicked() {
                        open = false;
                    }
                });
            });
            ui.separator();
            let max_h = (ctx.content_rect().height() - 88.0).max(80.0);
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
                    let (swatch, _) = ui.allocate_exact_size(egui::vec2(26.0, 14.0), egui::Sense::hover());
                    let half = egui::Rect::from_min_max(swatch.min, egui::pos2(swatch.center().x, swatch.max.y));
                    let right = egui::Rect::from_min_max(egui::pos2(swatch.center().x, swatch.min.y), swatch.max);
                    ui.painter().rect_filled(half, 2.0, p.bg_top);
                    ui.painter().rect_filled(right, 2.0, p.accent);
                    ui.painter().rect_stroke(swatch, 2.0, egui::Stroke::new(1.0, p.menu_stroke), egui::StrokeKind::Inside);
                    ui.radio_value(&mut settings.theme, theme, lang.theme_label(theme));
                });
            }
            ui.separator();
            ui.label(&s.visible_controls);
            for (flag, label) in [
                (&mut settings.play_pause, &s.ctrl_play_pause), (&mut settings.stop, &s.ctrl_stop),
                (&mut settings.prev, &s.ctrl_prev), (&mut settings.next, &s.ctrl_next),
                (&mut settings.time, &s.ctrl_time), (&mut settings.seek, &s.ctrl_seek),
                (&mut settings.volume, &s.ctrl_volume), (&mut settings.speed, &s.ctrl_speed),
                (&mut settings.tracks, &s.ctrl_tracks), (&mut settings.more, &s.ctrl_more),
                (&mut settings.fullscreen, &s.ctrl_fullscreen), (&mut settings.center_play, &s.ctrl_center_play),
                (&mut settings.playlist, &s.ctrl_playlist), (&mut settings.auto_music_mode, &s.auto_music_mode),
                (&mut settings.remember_session, &s.remember_session),
            ] {
                ui.checkbox(flag, label);
            }
            ui.separator();
            if ui.button(&s.reset_default).clicked() {
                settings = ControlSettings::default();
            }
            });
        });
    if modal.should_close() {
        open = false;
    }
    if !open {
        ctx.request_repaint();
    }
    if settings != before {
        save(&settings);
        if !settings.remember_session {
            clear_session();
        }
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
        save_json(&path, &custom);
        assert_eq!(load_json::<ControlSettings>(&path), custom);
        assert!(!path.with_extension(format!("json.tmp.{}", std::process::id())).exists());
        // Old settings files without new fields still load with defaults.
        let legacy: ControlSettings = serde_json::from_str(r#"{"stop":false}"#).unwrap();
        assert_eq!(legacy.theme, InkTheme::Songyan);
        assert!(!legacy.stop);
        assert!(legacy.remember_session);
        let sess_path = dir.join("session.json");
        let sess = SavedSession {
            paths: vec!["a.mp3".into(), "b.mp3".into()],
            index: 1,
            time: 42.5,
            playlist_open: true,
        };
        save_json(&sess_path, &sess);
        assert_eq!(load_json::<SavedSession>(&sess_path), sess);
        let _ = fs::remove_dir_all(&dir);
    }
}
