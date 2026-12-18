use egui::{Align, Layout};

use crate::player::PlayerState;

use super::{icons, Lang, ThemePalette, UiAction};

/// Height of the title bar, which doubles as the window's drag handle.
const HEIGHT: f32 = 34.0;

pub fn show(
    ctx: &egui::Context,
    state: &PlayerState,
    menu_open: bool,
    fullscreen: bool,
    palette: &ThemePalette,
    lang: Lang,
    actions: &mut Vec<UiAction>,
) {
    let screen = ctx.content_rect();
    let pointer_near_top = ctx
        .input(|input| input.pointer.hover_pos())
        .is_some_and(|pos| pos.y < 42.0);
    if !(menu_open || state.paused || !state.loaded || pointer_near_top) {
        return;
    }
    // Keep the outer 6px rim free when windowed so top/corner edge resizing works.
    let inset = if fullscreen { 0.0 } else { 6.0 };
    let bar_width = (screen.width() - inset * 2.0).max(1.0);
    let bar_height = (HEIGHT - inset).max(24.0);
    egui::Area::new(egui::Id::unique("titlebar"))
        .fixed_pos(egui::pos2(inset, inset))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            // The whole bar drags the window; the title and buttons sit on top of it.
            let (rect, drag) = ui.allocate_exact_size(
                egui::vec2(bar_width, bar_height),
                egui::Sense::drag(),
            );
            if drag.drag_started() && !fullscreen {
                actions.push(UiAction::DragWindow);
            }
            // A backdrop flush with the window edges, so the title stays readable over bright video.
            let bg_rect = egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(screen.width(), HEIGHT),
            );
            ui.painter()
                .with_clip_rect(screen)
                .add(egui::Shape::Rect(egui::epaint::RectShape::filled(
                    bg_rect,
                    egui::epaint::CornerRadius {
                        nw: 2,
                        ne: 2,
                        sw: 0,
                        se: 0,
                    },
                    palette.titlebar_fill,
                )));
            ui.scope_builder(
                egui::UiBuilder::new()
                    .max_rect(rect.shrink2(egui::vec2(2.0, 2.0)))
                    .layout(Layout::right_to_left(Align::Center)),
                |ui| {
                let s = lang.strings();
                if icons::button(ui, icons::Icon::Close, &s.tip_close).clicked() {
                    actions.push(UiAction::CloseWindow);
                }
                if icons::button(ui, icons::Icon::Maximize, &s.tip_maximize).clicked() {
                    actions.push(UiAction::ToggleMaximize);
                }
                if icons::button(ui, icons::Icon::Minimize, &s.tip_minimize).clicked() {
                    actions.push(UiAction::Minimize);
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    super::title(ui, state);
                });
            });
        });
}
