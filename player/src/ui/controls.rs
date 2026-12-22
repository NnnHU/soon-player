use egui::{Align, Layout, RichText, Slider, Stroke};

use crate::player::{LoopMode, PlayerCommand, PlayerState};

use super::{icons, menu, ControlSettings, Lang, ThemePalette, UiAction, UiState};

pub(crate) fn timecode(seconds: f64) -> String {
    let s = seconds.max(0.0) as u64;
    if s >= 3600 {
        format!("{:02}:{:02}:{:02}", s / 3600, (s % 3600) / 60, s % 60)
    } else {
        format!("{:02}:{:02}", s / 60, s % 60)
    }
}

pub(crate) fn loop_button(
    ui: &mut egui::Ui,
    mode: LoopMode,
    size: f32,
    p: &ThemePalette,
    lang: Lang,
    actions: &mut Vec<UiAction>,
) {
    let color = if mode != LoopMode::Off { p.accent } else { p.ink_primary };
    if ui.button(RichText::new(lang.loop_label(mode)).size(size).color(color))
        .on_hover_text(&lang.strings().loop_mode)
        .clicked()
    {
        actions.push(UiAction::CycleLoopMode);
    }
}

pub(crate) fn seek_bar(ui: &mut egui::Ui, state: &PlayerState, ui_state: &mut UiState, actions: &mut Vec<UiAction>) {
    let duration = state.duration.max(1.0);
    let mut time = ui_state.seek_target.unwrap_or(state.time).clamp(0.0, duration);
    let width = ui.available_width().max(40.0);
    ui.spacing_mut().slider_width = width;
    let response = ui.add_sized([width, 18.0], Slider::new(&mut time, 0.0..=duration).show_value(false));
    if !state.loaded {
        ui_state.seek_target = None;
    } else if response.drag_stopped() {
        if response.changed() {
            ui_state.seek_target = Some(time);
        }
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
        .input(|i| i.pointer.hover_pos())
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
                            let play_icon = if state.paused || !state.loaded { icons::Icon::Play } else { icons::Icon::Pause };
                            for (enabled, icon, tip, cmd) in [
                                (settings.play_pause, play_icon, &s.tip_play_pause, PlayerCommand::TogglePause),
                                (settings.stop, icons::Icon::Stop, &s.tip_stop, PlayerCommand::Stop),
                                (settings.prev, icons::Icon::Prev, &s.tip_prev, PlayerCommand::Prev),
                                (settings.next, icons::Icon::Next, &s.tip_next, PlayerCommand::Next),
                            ] {
                                if enabled && icons::button(ui, icon, tip).clicked() {
                                    actions.push(UiAction::Player(cmd));
                                }
                            }
                            if settings.time {
                                ui.label(RichText::new(format!("{} / {}", timecode(state.time), timecode(state.duration))).size(12.0));
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if settings.fullscreen && icons::button(ui, icons::Icon::Fullscreen, &s.tip_fullscreen).clicked() {
                                    actions.push(UiAction::ToggleFullscreen);
                                }
                                if ui.button(&s.btn_settings).clicked() {
                                    actions.push(UiAction::OpenSettings);
                                }
                                if settings.more {
                                    ui.menu_button("...", |ui| menu::build_menu(ui, state, settings, ui_state.music_mode, actions));
                                }
                                if settings.playlist {
                                    if ui.button(RichText::new(&s.music_mode).size(12.0)).clicked() {
                                        actions.push(UiAction::ToggleMusicMode);
                                    }
                                    let list_color = if ui_state.playlist_open { p.accent } else { p.ink_primary };
                                    if ui.button(RichText::new(&s.playlist).size(12.0).color(list_color)).clicked() {
                                        actions.push(UiAction::TogglePlaylist);
                                    }
                                    loop_button(ui, state.loop_mode, 12.0, &p, lang, actions);
                                }
                                if settings.tracks {
                                    ui.menu_button(&s.btn_tracks, |ui| menu::tracks_submenu(ui, state, lang, true, actions));
                                }
                                if settings.speed {
                                    ui.menu_button(RichText::new(format!("{:.2}x", state.speed)).size(12.0), |ui| {
                                        menu::speed_items(ui, true, actions);
                                    });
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
