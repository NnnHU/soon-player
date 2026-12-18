use egui::{Button, Key, RichText};
use crate::player::{PlayerCommand, PlayerState, TrackKind};

use super::{ControlSettings, InkTheme, Lang, Language, UiAction, UiState};

fn chapter_timestamp(seconds: f64) -> String {
    let secs = seconds.max(0.0) as u64;
    if secs >= 3600 {
        format!("{:02}:{:02}:{:02}", secs / 3600, (secs % 3600) / 60, secs % 60)
    } else {
        format!("{:02}:{:02}", secs / 60, secs % 60)
    }
}

fn item(
    ui: &mut egui::Ui,
    label: &str,
    shortcut: &str,
    enabled: bool,
    action: UiAction,
    actions: &mut Vec<UiAction>,
) {
    let button = Button::new(RichText::new(label).size(14.0))
        .shortcut_text(shortcut)
        .frame(false)
        .min_size(egui::vec2(240.0, 27.0));
    if ui.add_enabled(enabled, button).clicked() {
        actions.push(action);
        ui.close();
    }
}

pub fn track_items(
    ui: &mut egui::Ui,
    state: &PlayerState,
    kind: TrackKind,
    lang: Lang,
    actions: &mut Vec<UiAction>,
) {
    let s = lang.strings();
    let tracks: Vec<_> = state.tracks.iter().filter(|track| track.kind == kind).collect();
    if tracks.is_empty() {
        ui.add_enabled(
            false,
            Button::new(RichText::new(&s.none).size(13.0))
                .frame(false)
                .min_size(egui::vec2(220.0, 25.0)),
        );
        return;
    }
    for track in tracks {
        let title = if !track.title.is_empty() {
            track.title.clone()
        } else if !track.lang.is_empty() {
            format!("#{} ({})", track.id, track.lang)
        } else {
            format!("#{}", track.id)
        };
        let title = if track.external {
            format!("{title}{}", s.external_suffix)
        } else {
            title
        };
        let button = Button::new(RichText::new(title).size(13.0))
            .frame(false)
            .min_size(egui::vec2(220.0, 25.0));
        // A left margin leaves room for the marker of the track that is on.
        let row = egui::Frame::new()
            .inner_margin(egui::Margin::symmetric(16, 0))
            .show(ui, |ui| ui.add(button));
        if track.selected {
            // Painted, not written: the bundled fonts have no ● glyph.
            ui.painter().circle_filled(
                egui::pos2(row.response.rect.left() + 9.0, row.response.rect.center().y),
                3.5,
                ui.visuals().strong_text_color(),
            );
        }
        if row.inner.clicked() {
            // Clicking the track that is already on turns it off (hides subtitles).
            let command = if track.selected {
                PlayerCommand::DisableTrack(kind)
            } else {
                PlayerCommand::SelectTrack(kind, track.id)
            };
            actions.push(UiAction::Player(command));
            ui.close();
        }
    }
}

pub fn build_menu(
    ui: &mut egui::Ui,
    state: &PlayerState,
    settings: &ControlSettings,
    actions: &mut Vec<UiAction>,
) {
    let lang = settings.language.resolve();
    let s = lang.strings();
    ui.set_min_width(240.0);
    item(ui, &s.open_file, "Ctrl+O", true, UiAction::OpenFile, actions);
    item(ui, &s.new_window, "Ctrl+N", true, UiAction::NewWindow, actions);
    item(ui, &s.settings_ellipsis, "Ctrl+,", true, UiAction::OpenSettings, actions);
    ui.separator();
    item(
        ui,
        if state.paused { &s.play } else { &s.pause },
        "Space",
        state.loaded,
        UiAction::Player(PlayerCommand::TogglePause),
        actions,
    );
    item(ui, &s.stop, "", state.loaded, UiAction::Player(PlayerCommand::Stop), actions);
    item(ui, &s.prev_file, "PgUp", true, UiAction::Player(PlayerCommand::Prev), actions);
    item(ui, &s.next_file, "PgDn", true, UiAction::Player(PlayerCommand::Next), actions);
    ui.separator();
    ui.menu_button(&s.chapters, |ui| {
        if state.chapters.is_empty() {
            ui.add_enabled(
                false,
                Button::new(RichText::new(&s.no_chapters).size(13.0))
                    .frame(false)
                    .min_size(egui::vec2(220.0, 25.0)),
            );
        } else {
            for chapter in &state.chapters {
                let stamp = chapter_timestamp(chapter.time);
                let label = if chapter.title.is_empty() {
                    stamp
                } else {
                    format!("{stamp}  {}", chapter.title)
                };
                item(
                    ui,
                    &label,
                    "",
                    true,
                    UiAction::Player(PlayerCommand::SeekAbsolute(chapter.time)),
                    actions,
                );
            }
        }
    });
    ui.menu_button(&s.btn_tracks, |ui| {
        ui.menu_button(&s.video_tracks, |ui| track_items(ui, state, TrackKind::Video, lang, actions));
        ui.menu_button(&s.audio_tracks, |ui| track_items(ui, state, TrackKind::Audio, lang, actions));
        ui.menu_button(&s.sub_tracks, |ui| track_items(ui, state, TrackKind::Subtitle, lang, actions));
        let load = Button::new(RichText::new(&s.load_subtitle).size(13.0))
            .frame(false)
            .min_size(egui::vec2(220.0, 25.0));
        if ui.add(load).clicked() {
            actions.push(UiAction::LoadSubtitle);
            ui.close();
        }
    });
    ui.menu_button(&s.speed, |ui| {
        for (label, value) in [
            ("0.5x", 0.5),
            ("0.75x", 0.75),
            ("1.0x", 1.0),
            ("1.25x", 1.25),
            ("1.5x", 1.5),
            ("2.0x", 2.0),
            ("3.0x", 3.0),
        ] {
            item(
                ui,
                label,
                "",
                true,
                UiAction::Player(PlayerCommand::SetSpeed(value)),
                actions,
            );
        }
    });
    ui.menu_button(&s.aspect, |ui| {
        for (label, value) in [
            (s.aspect_default.as_str(), "no"),
            ("16:9", "16:9"),
            ("4:3", "4:3"),
            ("2.35:1", "2.35:1"),
        ] {
            item(
                ui,
                label,
                "",
                true,
                UiAction::Player(PlayerCommand::SetAspect(value.to_owned())),
                actions,
            );
        }
    });
    ui.menu_button(&s.rotation, |ui| {
        for (label, value) in [("0°", 0), ("90°", 90), ("180°", 180), ("270°", 270)] {
            item(
                ui,
                label,
                "",
                true,
                UiAction::Player(PlayerCommand::SetRotation(value)),
                actions,
            );
        }
    });
    ui.menu_button(&s.av_sync, |ui| {
        ui.menu_button(&s.sub_sync, |ui| {
            for (sign, delta) in [("+0.1", 0.1), ("-0.1", -0.1), ("+0.5", 0.5), ("-0.5", -0.5)] {
                let label = format!("{sign} {}", s.sec_unit);
                item(
                    ui,
                    &label,
                    "",
                    true,
                    UiAction::Player(PlayerCommand::AddSubDelay(delta)),
                    actions,
                );
            }
        });
        ui.menu_button(&s.audio_sync, |ui| {
            for (sign, delta) in [("+0.1", 0.1), ("-0.1", -0.1)] {
                let label = format!("{sign} {}", s.sec_unit);
                item(
                    ui,
                    &label,
                    "",
                    true,
                    UiAction::Player(PlayerCommand::AddAudioDelay(delta)),
                    actions,
                );
            }
        });
    });
    ui.menu_button(&s.ink_theme, |ui| {
        for theme in InkTheme::ALL {
            let button = Button::new(RichText::new(lang.theme_label(theme)).size(13.0))
                .frame(false)
                .min_size(egui::vec2(200.0, 25.0));
            let row = egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(16, 0))
                .show(ui, |ui| ui.add(button));
            if theme == settings.theme {
                ui.painter().circle_filled(
                    egui::pos2(row.response.rect.left() + 9.0, row.response.rect.center().y),
                    3.5,
                    theme.palette().accent,
                );
            }
            if row.inner.clicked() {
                actions.push(UiAction::SetTheme(theme));
                ui.close();
            }
        }
    });
    ui.menu_button(&s.language, |ui| {
        egui::ScrollArea::vertical()
            .max_height(320.0)
            .auto_shrink([true, true])
            .show(ui, |ui| {
                for option in Language::ALL {
                    let button = Button::new(RichText::new(lang.language_label(option)).size(13.0))
                        .frame(false)
                        .min_size(egui::vec2(190.0, 25.0));
                    let row = egui::Frame::new()
                        .inner_margin(egui::Margin::symmetric(16, 0))
                        .show(ui, |ui| ui.add(button));
                    if option == settings.language {
                        ui.painter().circle_filled(
                            egui::pos2(row.response.rect.left() + 9.0, row.response.rect.center().y),
                            3.5,
                            settings.theme.palette().accent,
                        );
                    }
                    if row.inner.clicked() {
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

pub fn show_context_menu(
    ctx: &egui::Context,
    state: &PlayerState,
    ui_state: &mut UiState,
    actions: &mut Vec<UiAction>,
) {
    if !ui_state.menu_open {
        return;
    }
    let settings = ui_state.settings;
    let p = settings.theme.palette();
    let before = actions.len();
    egui::Area::new(egui::Id::unique("context-menu"))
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
                    let max_height = (ctx.content_rect().height() - 24.0).max(60.0);
                    ui.set_max_width(300.0);
                    egui::ScrollArea::vertical()
                        .max_height(max_height)
                        .max_width(300.0)
                        .auto_shrink([true, true])
                        .show(ui, |ui| build_menu(ui, state, &settings, actions));
                });
        });
    if actions.len() > before || ctx.input(|input| input.key_pressed(Key::Escape)) {
        ui_state.menu_open = false;
    } else if !ui_state.menu_just_opened
        // Only primary/middle press outside dismisses the menu; never close on
        // the right-button release of the very click that opened it.
        && ctx.input(|input| {
            input.pointer.primary_pressed()
                || input.pointer.button_pressed(egui::PointerButton::Middle)
        })
        && !ctx.is_pointer_over_egui()
    {
        ui_state.menu_open = false;
    }
    // The area only knows its own size one frame later; egui asks for that frame
    // itself, which is also when it moves the menu inside the window.
    ui_state.menu_just_opened = false;
}

#[cfg(test)]
mod tests {
    use super::chapter_timestamp;

    #[test]
    fn formats_chapter_timestamps_cleanly() {
        assert_eq!(chapter_timestamp(-1.5), "00:00");
        assert_eq!(chapter_timestamp(125.0), "02:05");
        assert_eq!(chapter_timestamp(3661.0), "01:01:01");
    }
}
