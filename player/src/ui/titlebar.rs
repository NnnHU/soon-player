use egui::{Align, Layout, PointerButton};

use crate::player::PlayerState;

use super::{icons, Lang, ThemePalette, UiAction};

/// Height of the title bar, which doubles as the window's drag handle.
const HEIGHT: f32 = 36.0;

pub fn show(
    ctx: &egui::Context,
    state: &PlayerState,
    always_show: bool,
    fullscreen: bool,
    maximized: bool,
    palette: &ThemePalette,
    lang: Lang,
    actions: &mut Vec<UiAction>,
) {
    let screen = ctx.content_rect();
    let pointer_near_top = ctx
        .input(|input| input.pointer.hover_pos())
        .is_some_and(|pos| pos.y < 52.0);
    if !(always_show || state.paused || !state.loaded || pointer_near_top) {
        return;
    }
    // Keep the outer 8px rim free when windowed so top/corner edge resizing works;
    // when maximized or fullscreen, flush the bar to the screen edges.
    let inset = if fullscreen || maximized { 0.0 } else { 8.0 };
    let bar_width = (screen.width() - inset * 2.0).max(1.0);
    let bar_height = (HEIGHT - inset).max(24.0);
    egui::Area::new(egui::Id::unique("titlebar"))
        .fixed_pos(egui::pos2(inset, inset))
        .order(egui::Order::Middle)
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(
                egui::vec2(bar_width, bar_height),
                egui::Sense::hover(),
            );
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
            // Lay out window buttons on the right first; only the remaining area to
            // their left acts as the drag handle so clicking Close/Max/Min never
            // triggers `drag_window()` underneath them.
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
                    let drag_rect = ui.available_rect_before_wrap();
                    if drag_rect.width() > 4.0 {
                        let drag = ui.interact(
                            drag_rect,
                            egui::Id::unique("titlebar-drag"),
                            egui::Sense::click_and_drag(),
                        );
                        if drag.double_clicked() && !fullscreen {
                            actions.push(UiAction::ToggleMaximize);
                        } else if !fullscreen
                            && drag.dragged_by(PointerButton::Primary)
                            && drag.drag_delta().length_sq() > 0.0
                        {
                            let moved = ctx.input(|input| {
                                match (input.pointer.press_origin(), input.pointer.interact_pos()) {
                                    (Some(start), Some(now)) => start.distance(now) > 4.0,
                                    _ => false,
                                }
                            });
                            if moved {
                                actions.push(UiAction::DragWindow);
                            }
                        }
                        ui.scope_builder(
                            egui::UiBuilder::new()
                                .max_rect(drag_rect)
                                .layout(Layout::left_to_right(Align::Center)),
                            |ui| {
                                super::title(ui, state);
                            },
                        );
                    }
                },
            );
        });
}
