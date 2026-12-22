use egui::{Align, Layout, RichText, Slider, Stroke};

use crate::player::{LoopMode, PlayerCommand, PlayerState, TrackKind};

use super::{menu, ControlSettings, UiAction, UiState};

pub(crate) fn timecode(seconds: f64) -> String {
    let s = seconds.max(0.0) as u64;
    if s >= 3600 {
        format!("{:02}:{:02}:{:02}", s / 3600, (s % 3600) / 60, s % 60)
    } else {
        format!("{:02}:{:02}", s / 60, s % 60)
    }
}

pub(crate) fn seek_bar(
    ui: &mut egui::Ui,
    state: &PlayerState,
    ui_state: &mut UiState,
    actions: &mut Vec<UiAction>,
) {
    let duration = state.duration.max(1.0);
    let mut time = ui_state.seek_target.unwrap_or(state.time).clamp(0.0, duration);
    let width = ui.available_width().max(40.0);
    ui.spacing_mut().slider_width = width;
    let response = ui.add_sized(
        [width, 18.0],
        Slider::new(&mut time, 0.0..=duration).show_value(false),
    );
    if !state.loaded {
        ui_state.seek_target = None;
    } else if response.drag_stopped() {
        if response.changed() {
            ui_state.seek_target = Some(time);
        }
        // Land exactly where the bar was let go, not on the keyframe the preview stopped at.
        if let Some(target) = ui_state.seek_target.take() {
            actions.push(UiAction::Player(PlayerCommand::SeekAbsolute(target)));
        }
    } else if response.dragged() {
        if response.changed() {
            ui_state.seek_target = Some(time);
            actions.push(UiAction::Player(PlayerCommand::SeekPreview(time)));
        }
    } else if response.changed() {
        ui_state.seek_target = None;
        actions.push(UiAction::Player(PlayerCommand::SeekAbsolute(time)));
    } else if ui_state.seek_target.is_some() {
        ui_state.seek_target = None;
    }
}

pub fn show(
    ctx: &egui::Context,
    state: &PlayerState,
    ui_state: &mut UiState,
    menu_open: bool,
    side_panel_w: f32,
    settings: &ControlSettings,
    actions: &mut Vec<UiAction>,
) {
    let screen = ctx.content_rect();
    let video_w = (screen.width() - side_panel_w).max(160.0);
    let pointer_near_bottom = ctx
        .input(|input| input.pointer.hover_pos())
        .is_some_and(|pos| pos.y > screen.height() - 120.0 && pos.x <= video_w);
    if !(menu_open || state.paused || !state.loaded || pointer_near_bottom) {
        return;
    }
    let p = settings.theme.palette();
    let lang = settings.language.resolve();
    let s = lang.strings();
    egui::Area::new(egui::Id::unique("controls"))
        .anchor(egui::Align2::LEFT_BOTTOM, egui::vec2(12.0, -10.0))
        .order(egui::Order::Middle)
        .show(ctx, |ui| {
            let bar_width = (video_w - 24.0).max(120.0);
            ui.set_width(bar_width);
            ui.set_max_width(bar_width);
            egui::Frame::new()
                .fill(p.bar_fill)
                .stroke(Stroke::new(1.0, p.menu_stroke))
                .corner_radius(4)
                .inner_margin(egui::Margin::symmetric(10, 5))
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            if settings.play_pause
                                && super::icons::button(
                                    ui,
                                    if state.paused || !state.loaded {
                                        super::icons::Icon::Play
                                    } else {
                                        super::icons::Icon::Pause
                                    },
                                    &s.tip_play_pause,
                                )
                                .clicked()
                            {
                                actions.push(UiAction::Player(PlayerCommand::TogglePause));
                            }
                            if settings.stop
                                && super::icons::button(ui, super::icons::Icon::Stop, &s.tip_stop).clicked()
                            {
                                actions.push(UiAction::Player(PlayerCommand::Stop));
                            }
                            if settings.prev
                                && super::icons::button(ui, super::icons::Icon::Prev, &s.tip_prev).clicked()
                            {
                                actions.push(UiAction::Player(PlayerCommand::Prev));
                            }
                            if settings.next
                                && super::icons::button(ui, super::icons::Icon::Next, &s.tip_next).clicked()
                            {
                                actions.push(UiAction::Player(PlayerCommand::Next));
                            }
                            if settings.time {
                                ui.label(
                                    RichText::new(format!(
                                        "{} / {}",
                                        timecode(state.time),
                                        timecode(state.duration)
                                    ))
                                    .size(12.0),
                                );
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if settings.fullscreen
                                    && super::icons::button(
                                        ui,
                                        super::icons::Icon::Fullscreen,
                                        &s.tip_fullscreen,
                                    )
                                    .clicked()
                                {
                                    actions.push(UiAction::ToggleFullscreen);
                                }
                                if ui.button(&s.btn_settings).clicked() {
                                    actions.push(UiAction::OpenSettings);
                                }
                                if settings.more {
                                    ui.menu_button("...", |ui| {
                                        menu::build_menu(ui, state, settings, ui_state.music_mode, actions);
                                    });
                                }
                                if settings.playlist {
                                    if ui.button(RichText::new(&s.music_mode).size(12.0)).clicked() {
                                        actions.push(UiAction::ToggleMusicMode);
                                    }
                                    let list_color = if ui_state.playlist_open { p.accent } else { p.ink_primary };
                                    if ui.button(RichText::new(&s.playlist).size(12.0).color(list_color)).clicked() {
                                        actions.push(UiAction::TogglePlaylist);
                                    }
                                    let loop_color = if state.loop_mode != LoopMode::Off { p.accent } else { p.ink_primary };
                                    if ui
                                        .button(RichText::new(lang.loop_label(state.loop_mode)).size(12.0).color(loop_color))
                                        .on_hover_text(&s.loop_mode)
                                        .clicked()
                                    {
                                        actions.push(UiAction::CycleLoopMode);
                                    }
                                }
                                if settings.tracks {
                                    ui.menu_button(&s.btn_tracks, |ui| {
                                        ui.menu_button(&s.track_video, |ui| {
                                            menu::track_items(ui, state, TrackKind::Video, lang, actions);
                                        });
                                        ui.menu_button(&s.track_audio, |ui| {
                                            menu::track_items(ui, state, TrackKind::Audio, lang, actions);
                                        });
                                        ui.menu_button(&s.track_sub, |ui| {
                                            menu::track_items(ui, state, TrackKind::Subtitle, lang, actions);
                                        });
                                        if ui.button(&s.load_subtitle).clicked() {
                                            actions.push(UiAction::LoadSubtitle);
                                            ui.close();
                                        }
                                    });
                                }
                                if settings.speed {
                                    ui.menu_button(
                                        RichText::new(format!("{:.2}x", state.speed)).size(12.0),
                                        |ui| {
                                            for (label, value) in [
                                                ("0.5x", 0.5),
                                                ("0.75x", 0.75),
                                                ("1.0x", 1.0),
                                                ("1.25x", 1.25),
                                                ("1.5x", 1.5),
                                                ("2.0x", 2.0),
                                                ("3.0x", 3.0),
                                            ] {
                                                if ui.button(label).clicked() {
                                                    actions.push(UiAction::Player(
                                                        PlayerCommand::SetSpeed(value),
                                                    ));
                                                    ui.close();
                                                }
                                            }
                                        },
                                    );
                                }
                            });
                        });
                        if settings.seek {
                            seek_bar(ui, state, ui_state, actions);
                        }
                    });
                });
        });
}
