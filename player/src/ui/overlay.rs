use std::f32::consts::PI;

use egui::epaint::{Mesh, Vertex, WHITE_UV};
use egui::{Align2, Color32, FontId, Pos2, Rect, RichText, Sense, Shape, Slider, Stroke};

use crate::player::{PlayerCommand, PlayerState};

use super::{icons, ControlSettings, ThemePalette, UiAction};

/// Procedural Chinese ink-wash (水墨山水) background drawn when no video is loaded.
pub fn ink_background(ctx: &egui::Context, p: &ThemePalette) {
    let rect = ctx.content_rect();
    if rect.width() < 2.0 || rect.height() < 2.0 {
        return;
    }
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Background,
        egui::Id::unique("ink-background"),
    ));

    // 1. Vertical xuan-paper / deep-ink backdrop gradient.
    let mut bg = Mesh::default();
    let idx = |m: &mut Mesh, pos: Pos2, color: Color32| -> u32 {
        let i = m.vertices.len() as u32;
        m.vertices.push(Vertex { pos, uv: WHITE_UV, color });
        i
    };
    let tl = idx(&mut bg, rect.left_top(), p.bg_top);
    let tr = idx(&mut bg, rect.right_top(), p.bg_top);
    let br = idx(&mut bg, rect.right_bottom(), p.bg_bottom);
    let bl = idx(&mut bg, rect.left_bottom(), p.bg_bottom);
    bg.add_triangle(tl, tr, br);
    bg.add_triangle(tl, br, bl);
    painter.add(Shape::mesh(bg));

    // 2. Soft moon / misty sun halo in upper left.
    let moon_c = Pos2::new(rect.left() + rect.width() * 0.21, rect.top() + rect.height() * 0.25);
    let moon_r = rect.height().min(rect.width()) * 0.13;
    for (scale, alpha_mul) in [(2.1, 0.28_f32), (1.45, 0.55), (1.0, 1.0)] {
        let c = Color32::from_rgba_unmultiplied(
            p.moon.r(),
            p.moon.g(),
            p.moon.b(),
            (p.moon.a() as f32 * alpha_mul) as u8,
        );
        painter.circle_filled(moon_c, moon_r * scale, c);
    }

    // 3. Three layered ink-wash mountain ridges (远山 · 中峦 · 近岭).
    let draw_ridge = |base_y_frac: f32, amp: f32, phase: f32, color: Color32, top_alpha: u8, bot_alpha: u8| {
        let steps = 48usize;
        let mut mesh = Mesh::default();
        let top_c = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), top_alpha);
        let bot_c = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), bot_alpha);
        let bottom = rect.bottom();
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let x = rect.left() + rect.width() * t;
            let wave = (t * 6.2 + phase).sin() * 0.52
                + (t * 13.4 + phase * 1.7).sin() * 0.28
                + (t * 25.0 + phase * 0.6).cos() * 0.12;
            let peak_env = 1.0 - 0.35 * ((t - 0.5) * 2.0).powi(2);
            let y = rect.top() + rect.height() * (base_y_frac - amp * wave * peak_env);
            let y = y.clamp(rect.top() + 40.0, bottom);
            mesh.vertices.push(Vertex { pos: Pos2::new(x, y), uv: WHITE_UV, color: top_c });
            mesh.vertices.push(Vertex { pos: Pos2::new(x, bottom), uv: WHITE_UV, color: bot_c });
        }
        for i in 0..steps {
            let a = (i * 2) as u32;
            mesh.add_triangle(a, a + 2, a + 3);
            mesh.add_triangle(a, a + 3, a + 1);
        }
        painter.add(Shape::mesh(mesh));
    };

    draw_ridge(0.68, 0.125, 0.4, p.mountain_far, 215, 25);
    // Mist band drifting between far and mid mountains.
    let mist_top = rect.top() + rect.height() * 0.64;
    let mist_bot = rect.top() + rect.height() * 0.84;
    let mut mist = Mesh::default();
    let clear = Color32::from_rgba_unmultiplied(p.mist.r(), p.mist.g(), p.mist.b(), 0);
    let mid_y = (mist_top + mist_bot) * 0.5;
    for (y0, c0, y1, c1) in [(mist_top, clear, mid_y, p.mist), (mid_y, p.mist, mist_bot, clear)] {
        let base = mist.vertices.len() as u32;
        mist.vertices.push(Vertex { pos: Pos2::new(rect.left(), y0), uv: WHITE_UV, color: c0 });
        mist.vertices.push(Vertex { pos: Pos2::new(rect.right(), y0), uv: WHITE_UV, color: c0 });
        mist.vertices.push(Vertex { pos: Pos2::new(rect.right(), y1), uv: WHITE_UV, color: c1 });
        mist.vertices.push(Vertex { pos: Pos2::new(rect.left(), y1), uv: WHITE_UV, color: c1 });
        mist.add_triangle(base, base + 1, base + 2);
        mist.add_triangle(base, base + 2, base + 3);
    }
    painter.add(Shape::mesh(mist));

    draw_ridge(0.77, 0.088, 2.35, p.mountain_mid, 230, 65);
    draw_ridge(0.86, 0.055, 4.15, p.mountain_near, 240, 145);

    // 4. Delicate water ripple lines near bottom.
    let ripple_stroke = Stroke::new(1.0, p.water_line);
    for (x0, x1, yf) in [
        (0.14, 0.34, 0.895),
        (0.58, 0.82, 0.915),
        (0.28, 0.46, 0.935),
        (0.66, 0.80, 0.952),
    ] {
        let y = rect.top() + rect.height() * yf;
        painter.line_segment(
            [
                Pos2::new(rect.left() + rect.width() * x0, y),
                Pos2::new(rect.left() + rect.width() * x1, y),
            ],
            ripple_stroke,
        );
    }

    // 5. Restrained traditional vermilion chop seal ("瞬") at upper right.
    if rect.width() >= 360.0 && rect.height() >= 240.0 {
        let seal_size = 28.0;
        let seal_rect = Rect::from_min_size(
            Pos2::new(rect.right() - seal_size - 22.0, rect.top() + 50.0),
            egui::vec2(seal_size, seal_size),
        );
        painter.rect_filled(seal_rect, 4.0, p.accent);
        painter.rect_stroke(
            seal_rect.shrink(3.0),
            2.0,
            Stroke::new(1.1, p.accent_text),
            egui::StrokeKind::Inside,
        );
        painter.text(
            seal_rect.center(),
            Align2::CENTER_CENTER,
            "瞬",
            FontId::proportional(15.0),
            p.accent_text,
        );
    }
}

pub fn volume(
    ctx: &egui::Context,
    state: &PlayerState,
    menu_open: bool,
    settings: &ControlSettings,
    // Shown for a moment after the wheel or the keyboard changed the volume.
    hint: bool,
    actions: &mut Vec<UiAction>,
) {
    if !settings.volume {
        return;
    }
    let screen = ctx.content_rect();
    let pointer_near_right = ctx
        .input(|input| input.pointer.hover_pos())
        .is_some_and(|pos| pos.x > screen.width() - 64.0);
    if !(menu_open || hint || state.paused || !state.loaded || pointer_near_right) {
        return;
    }
    let p = settings.theme.palette();
    let s = settings.language.resolve().strings();
    egui::Area::new(egui::Id::unique("volume-overlay"))
        .anchor(Align2::RIGHT_CENTER, egui::vec2(-10.0, 0.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(p.bar_fill)
                .stroke(Stroke::new(1.0, p.menu_stroke))
                .corner_radius(4)
                .inner_margin(egui::Margin::symmetric(6, 8))
                .show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        if icons::button(
                            ui,
                            if state.muted {
                                icons::Icon::Muted
                            } else {
                                icons::Icon::Volume
                            },
                            &s.tip_mute,
                        )
                        .clicked()
                        {
                            actions.push(UiAction::Player(PlayerCommand::ToggleMute));
                        }
                        let mut volume = state.volume.clamp(0.0, 200.0);
                        if ui
                            .add_sized(
                                [24.0, 132.0],
                                Slider::new(&mut volume, 0.0..=200.0)
                                    .vertical()
                                    .show_value(false),
                            )
                            .changed()
                        {
                            actions.push(UiAction::Player(PlayerCommand::SetVolume(volume)));
                        }
                        // While muted mpv still reports the volume; showing it would be misleading.
                        ui.label(
                            RichText::new(if state.muted {
                                s.muted.clone()
                            } else {
                                format!("{:.0}", state.volume)
                            })
                            .size(11.0),
                        );
                    });
                });
        });
}

pub fn center_play(
    ctx: &egui::Context,
    state: &PlayerState,
    settings: &ControlSettings,
    actions: &mut Vec<UiAction>,
) {
    if !settings.center_play || (state.loaded && !state.paused) {
        return;
    }
    let p = settings.theme.palette();
    egui::Area::new(egui::Id::unique("center-play"))
        .anchor(Align2::CENTER_CENTER, egui::vec2(0.0, -18.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                let size = 122.0;
                let (rect, response) = ui.allocate_exact_size(
                    egui::vec2(size, size),
                    Sense::click(),
                );
                let center = rect.center();
                let radius = size * 0.45;
                let hovered = response.hovered();

                // Translucent disc so paused-over-video and empty-window both stay legible.
                let disc_fill = if hovered {
                    Color32::from_rgba_unmultiplied(
                        p.bar_fill.r(),
                        p.bar_fill.g(),
                        p.bar_fill.b(),
                        238,
                    )
                } else {
                    Color32::from_rgba_unmultiplied(
                        p.bar_fill.r(),
                        p.bar_fill.g(),
                        p.bar_fill.b(),
                        204,
                    )
                };
                ui.painter().circle_filled(center, radius - 4.0, disc_fill);

                // Calligraphic enso-style open ink brush ring around the center button.
                let ring_color = if hovered { p.accent } else { p.ink_primary };
                let steps = 48usize;
                let start_a = -PI * 0.66;
                let sweep = PI * 1.84;
                for i in 0..steps {
                    let t0 = i as f32 / steps as f32;
                    let t1 = (i + 1) as f32 / steps as f32;
                    let a0 = start_a + sweep * t0;
                    let a1 = start_a + sweep * t1;
                    let pressure = if t0 < 0.08 {
                        0.45 + 0.55 * (t0 / 0.08)
                    } else if t0 < 0.68 {
                        1.0 - 0.12 * (t0 * 7.0).sin()
                    } else {
                        ((1.0 - t0) / 0.32).max(0.08).powf(1.3)
                    };
                    let w = 5.4 * pressure;
                    let p0 = Pos2::new(center.x + a0.cos() * radius, center.y + a0.sin() * radius);
                    let p1 = Pos2::new(center.x + a1.cos() * radius, center.y + a1.sin() * radius);
                    ui.painter().line_segment([p0, p1], Stroke::new(w, ring_color));
                }

                // Crisp ink play triangle.
                let tri_color = if hovered { p.accent } else { p.ink_primary };
                ui.painter().add(Shape::convex_polygon(
                    vec![
                        egui::pos2(center.x - 10.0, center.y - 17.0),
                        egui::pos2(center.x - 10.0, center.y + 17.0),
                        egui::pos2(center.x + 18.0, center.y),
                    ],
                    tri_color,
                    Stroke::NONE,
                ));

                if response.clicked() {
                    actions.push(if state.loaded {
                        UiAction::Player(PlayerCommand::TogglePause)
                    } else {
                        UiAction::OpenFile
                    });
                }
                if !state.loaded {
                    ui.add_space(6.0);
                    let s = settings.language.resolve().strings();
                    // A file that is still loading is not idle yet, so the two can be told apart.
                    let hint = if state.idle {
                        &s.drop_hint
                    } else {
                        &s.loading
                    };
                    ui.label(
                        RichText::new(hint)
                            .size(15.0)
                            .color(p.ink_muted),
                    );
                }
            });
        });
}

/// Short-lived message just below the title bar (playback error, screenshot path).
pub fn notice(ctx: &egui::Context, text: &str, p: &ThemePalette) {
    egui::Area::new(egui::Id::unique("notice"))
        .anchor(Align2::CENTER_TOP, egui::vec2(0.0, 44.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            // A long path wraps instead of running off the sides of the window.
            ui.set_max_width((ctx.content_rect().width() - 48.0).max(80.0));
            egui::Frame::new()
                .fill(p.bar_fill)
                .stroke(Stroke::new(1.0, p.menu_stroke))
                .corner_radius(4)
                .inner_margin(egui::Margin::symmetric(12, 7))
                .show(ui, |ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(text)
                                .size(14.0)
                                .color(p.notice_text),
                        )
                        .wrap(),
                    );
                });
        });
}
