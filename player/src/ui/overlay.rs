use std::f32::consts::PI;
use std::path::Path;
use std::sync::OnceLock;

use egui::epaint::{Mesh, Vertex, WHITE_UV};
use egui::{Align, Align2, Color32, FontId, Layout, Pos2, Rect, RichText, Sense, Shape, Slider, Stroke};

use crate::player::{PlayerCommand, PlayerState, PlaylistItem};

use super::{controls, icons, ControlSettings, InkTheme, ThemePalette, UiAction, UiState};

#[derive(Default)]
pub struct BgCache {
    key: (u32, u32, u8),
    /// Entire procedural ink-wash landscape baked into a single Arc-backed `Shape::Mesh`
    /// so redraws perform one `Arc::clone` with zero per-frame trig or tessellation.
    mesh: Option<Shape>,
}

fn push_quad(mesh: &mut Mesh, a: Pos2, b: Pos2, c: Pos2, d: Pos2, ca: Color32, cb: Color32) {
    let base = mesh.vertices.len() as u32;
    for (pos, color) in [(a, ca), (b, ca), (c, cb), (d, cb)] {
        mesh.vertices.push(Vertex { pos, uv: WHITE_UV, color });
    }
    mesh.add_triangle(base, base + 1, base + 2);
    mesh.add_triangle(base, base + 2, base + 3);
}

fn push_disc(mesh: &mut Mesh, center: Pos2, radius: f32, color: Color32) {
    const SEG: u32 = 32;
    let c_idx = mesh.vertices.len() as u32;
    mesh.vertices.push(Vertex { pos: center, uv: WHITE_UV, color });
    for i in 0..=SEG {
        let a = (i as f32 / SEG as f32) * 2.0 * PI;
        mesh.vertices.push(Vertex { pos: Pos2::new(center.x + a.cos() * radius, center.y + a.sin() * radius), uv: WHITE_UV, color });
    }
    for i in 0..SEG {
        mesh.add_triangle(c_idx, c_idx + 1 + i, c_idx + 2 + i);
    }
}

/// Procedural Chinese ink-wash (水墨山水) background drawn when no video is shown.
pub fn ink_background(ctx: &egui::Context, theme: InkTheme, p: &ThemePalette, cache: &mut BgCache) {
    let rect = ctx.content_rect();
    if rect.width() < 2.0 || rect.height() < 2.0 {
        return;
    }
    let key = (rect.width().to_bits(), rect.height().to_bits(), theme as u8);
    if cache.key != key || cache.mesh.is_none() {
        cache.key = key;
        let mut mesh = Mesh::default();
        // 1. Vertical xuan-paper / deep-ink backdrop gradient.
        push_quad(&mut mesh, rect.left_top(), rect.right_top(), rect.right_bottom(), rect.left_bottom(), p.bg_top, p.bg_bottom);
        // 2. Soft moon / misty sun halo in upper left.
        let moon_c = Pos2::new(rect.left() + rect.width() * 0.21, rect.top() + rect.height() * 0.25);
        let moon_r = rect.height().min(rect.width()) * 0.13;
        for (scale, alpha_mul) in [(2.1, 0.28_f32), (1.45, 0.55), (1.0, 1.0)] {
            let c = Color32::from_rgba_unmultiplied(p.moon.r(), p.moon.g(), p.moon.b(), (p.moon.a() as f32 * alpha_mul) as u8);
            push_disc(&mut mesh, moon_c, moon_r * scale, c);
        }
        // 3. Three layered ink-wash mountain ridges (远山 · 中峦 · 近岭) + mist band.
        fn push_ridge(mesh: &mut Mesh, rect: Rect, base_y_frac: f32, amp: f32, phase: f32, color: Color32, top_a: u8, bot_a: u8) {
            let steps = 40usize;
            let base = mesh.vertices.len() as u32;
            let top_c = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), top_a);
            let bot_c = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), bot_a);
            for i in 0..=steps {
                let t = i as f32 / steps as f32;
                let x = rect.left() + rect.width() * t;
                let wave = (t * 6.2 + phase).sin() * 0.52 + (t * 13.4 + phase * 1.7).sin() * 0.28 + (t * 25.0 + phase * 0.6).cos() * 0.12;
                let peak_env = 1.0 - 0.35 * ((t - 0.5) * 2.0).powi(2);
                let y = (rect.top() + rect.height() * (base_y_frac - amp * wave * peak_env)).clamp(rect.top() + 40.0, rect.bottom());
                mesh.vertices.push(Vertex { pos: Pos2::new(x, y), uv: WHITE_UV, color: top_c });
                mesh.vertices.push(Vertex { pos: Pos2::new(x, rect.bottom()), uv: WHITE_UV, color: bot_c });
            }
            for i in 0..steps {
                let a = base + (i * 2) as u32;
                mesh.add_triangle(a, a + 2, a + 3);
                mesh.add_triangle(a, a + 3, a + 1);
            }
        }
        push_ridge(&mut mesh, rect, 0.68, 0.125, 0.4, p.mountain_far, 215, 25);
        let (mist_top, mist_bot) = (rect.top() + rect.height() * 0.64, rect.top() + rect.height() * 0.84);
        let mid_y = (mist_top + mist_bot) * 0.5;
        let clear = Color32::from_rgba_unmultiplied(p.mist.r(), p.mist.g(), p.mist.b(), 0);
        for (y0, c0, y1, c1) in [(mist_top, clear, mid_y, p.mist), (mid_y, p.mist, mist_bot, clear)] {
            push_quad(&mut mesh, Pos2::new(rect.left(), y0), Pos2::new(rect.right(), y0), Pos2::new(rect.right(), y1), Pos2::new(rect.left(), y1), c0, c1);
        }
        push_ridge(&mut mesh, rect, 0.77, 0.088, 2.35, p.mountain_mid, 230, 65);
        push_ridge(&mut mesh, rect, 0.86, 0.055, 4.15, p.mountain_near, 240, 145);
        // 4. Delicate water ripple lines baked as 1px quads.
        for (x0, x1, yf) in [(0.14, 0.34, 0.895), (0.58, 0.82, 0.915), (0.28, 0.46, 0.935), (0.66, 0.80, 0.952)] {
            let (xa, xb, y) = (rect.left() + rect.width() * x0, rect.left() + rect.width() * x1, rect.top() + rect.height() * yf);
            push_quad(&mut mesh, Pos2::new(xa, y - 0.5), Pos2::new(xb, y - 0.5), Pos2::new(xb, y + 0.5), Pos2::new(xa, y + 0.5), p.water_line, p.water_line);
        }
        cache.mesh = Some(Shape::mesh(mesh));
    }
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::unique("ink-background")));
    if let Some(shape) = &cache.mesh {
        painter.add(shape.clone());
    }
    // 5. Restrained traditional vermilion chop seal ("瞬") at upper right.
    if rect.width() >= 360.0 && rect.height() >= 240.0 {
        let seal_rect = Rect::from_min_size(Pos2::new(rect.right() - 50.0, rect.top() + 50.0), egui::vec2(28.0, 28.0));
        painter.rect_filled(seal_rect, 4.0, p.accent);
        painter.rect_stroke(seal_rect.shrink(3.0), 2.0, Stroke::new(1.1, p.accent_text), egui::StrokeKind::Inside);
        painter.text(seal_rect.center(), Align2::CENTER_CENTER, "瞬", FontId::proportional(15.0), p.accent_text);
    }
}

pub fn volume(
    ctx: &egui::Context,
    state: &PlayerState,
    menu_open: bool,
    side_panel_w: f32,
    settings: &ControlSettings,
    hint: bool,
    actions: &mut Vec<UiAction>,
) {
    if !settings.volume {
        return;
    }
    let screen = ctx.content_rect();
    let video_w = (screen.width() - side_panel_w).max(120.0);
    let near_right = ctx.input(|i| i.pointer.hover_pos()).is_some_and(|pos| pos.x > video_w - 64.0 && pos.x <= video_w);
    if !(menu_open || hint || state.paused || !state.loaded || near_right) {
        return;
    }
    let p = settings.theme.palette();
    let s = settings.language.resolve().strings();
    egui::Area::new(egui::Id::unique("volume-overlay"))
        .anchor(Align2::RIGHT_CENTER, egui::vec2(-12.0 - side_panel_w, 0.0))
        .order(egui::Order::Middle)
        .show(ctx, |ui| {
            egui::Frame::new().fill(p.bar_fill).stroke(Stroke::new(1.0, p.menu_stroke)).corner_radius(4).inner_margin(egui::Margin::symmetric(6, 8)).show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    let icon = if state.muted { icons::Icon::Muted } else { icons::Icon::Volume };
                    if icons::button(ui, icon, &s.tip_mute).clicked() {
                        actions.push(UiAction::Player(PlayerCommand::ToggleMute));
                    }
                    let mut volume = state.volume.clamp(0.0, 200.0);
                    if ui.add_sized([24.0, 132.0], Slider::new(&mut volume, 0.0..=200.0).vertical().show_value(false)).changed() {
                        actions.push(UiAction::Player(PlayerCommand::SetVolume(volume)));
                    }
                    let label = if state.muted { s.muted.clone() } else { format!("{:.0}", state.volume) };
                    ui.label(RichText::new(label).size(11.0));
                });
            });
        });
}

fn enso_segments() -> &'static [(f32, f32, f32, f32, f32)] {
    static RING: OnceLock<Vec<(f32, f32, f32, f32, f32)>> = OnceLock::new();
    RING.get_or_init(|| {
        const STEPS: usize = 48;
        let (start_a, sweep) = (-PI * 0.66, PI * 1.84);
        (0..STEPS).map(|i| {
            let (t0, t1) = (i as f32 / STEPS as f32, (i + 1) as f32 / STEPS as f32);
            let (a0, a1) = (start_a + sweep * t0, start_a + sweep * t1);
            let pressure = if t0 < 0.08 {
                0.45 + 0.55 * (t0 / 0.08)
            } else if t0 < 0.68 {
                1.0 - 0.12 * (t0 * 7.0).sin()
            } else {
                ((1.0 - t0) / 0.32).max(0.08).powf(1.3)
            };
            (a0.cos(), a0.sin(), a1.cos(), a1.sin(), 5.4 * pressure)
        }).collect()
    })
}

pub fn center_play(ctx: &egui::Context, state: &PlayerState, side_panel_w: f32, settings: &ControlSettings, actions: &mut Vec<UiAction>) {
    if !settings.center_play || (state.loaded && !state.paused) {
        return;
    }
    let p = settings.theme.palette();
    egui::Area::new(egui::Id::unique("center-play"))
        .anchor(Align2::CENTER_CENTER, egui::vec2(-side_panel_w * 0.5, -18.0))
        .order(egui::Order::Middle)
        .show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                let (rect, response) = ui.allocate_exact_size(egui::vec2(122.0, 122.0), Sense::click());
                let (center, radius, hovered) = (rect.center(), 122.0 * 0.45, response.hovered());
                let disc_fill = Color32::from_rgba_unmultiplied(p.bar_fill.r(), p.bar_fill.g(), p.bar_fill.b(), if hovered { 238 } else { 204 });
                ui.painter().circle_filled(center, radius - 4.0, disc_fill);
                let ring_color = if hovered { p.accent } else { p.ink_primary };
                for &(c0, s0, c1, s1, w) in enso_segments() {
                    let p0 = Pos2::new(center.x + c0 * radius, center.y + s0 * radius);
                    let p1 = Pos2::new(center.x + c1 * radius, center.y + s1 * radius);
                    ui.painter().line_segment([p0, p1], Stroke::new(w, ring_color));
                }
                ui.painter().add(Shape::convex_polygon(
                    vec![egui::pos2(center.x - 10.0, center.y - 17.0), egui::pos2(center.x - 10.0, center.y + 17.0), egui::pos2(center.x + 18.0, center.y)],
                    ring_color, Stroke::NONE,
                ));
                if response.clicked() {
                    actions.push(if state.loaded { UiAction::Player(PlayerCommand::TogglePause) } else { UiAction::OpenFile });
                }
                if !state.loaded {
                    ui.add_space(6.0);
                    let s = settings.language.resolve().strings();
                    ui.label(RichText::new(if state.idle { &s.drop_hint } else { &s.loading }).size(15.0).color(p.ink_muted));
                }
            });
        });
}

/// Short-lived message just below the title bar (playback error, screenshot path).
pub fn notice(ctx: &egui::Context, text: &str, p: &ThemePalette) {
    egui::Area::new(egui::Id::unique("notice"))
        .anchor(Align2::CENTER_TOP, egui::vec2(0.0, 44.0))
        .order(egui::Order::Middle)
        .show(ctx, |ui| {
            ui.set_max_width((ctx.content_rect().width() - 48.0).max(80.0));
            egui::Frame::new().fill(p.bar_fill).stroke(Stroke::new(1.0, p.menu_stroke)).corner_radius(4).inner_margin(egui::Margin::symmetric(12, 7)).show(ui, |ui| {
                ui.add(egui::Label::new(RichText::new(text).size(14.0).color(p.notice_text)).wrap());
            });
        });
}

fn playlist_item_label(item: &PlaylistItem) -> &str {
    if !item.title.is_empty() {
        return &item.title;
    }
    Path::new(&item.filename).file_name().and_then(|n| n.to_str()).filter(|n| !n.is_empty()).unwrap_or(&item.filename)
}

fn playlist_ext(path: &str) -> Option<String> {
    let ext = Path::new(path).extension()?.to_str()?;
    (1..=4).contains(&ext.len()).then(|| ext.to_ascii_uppercase())
}

fn playlist_contents(ui: &mut egui::Ui, state: &PlayerState, ui_state: &mut UiState, settings: &ControlSettings, actions: &mut Vec<UiAction>) {
    let p = settings.theme.palette();
    let lang = settings.language.resolve();
    let s = lang.strings();
    ui.horizontal(|ui| {
        let total_secs: f64 = state.playlist.iter().filter_map(|e| ui_state.durations.get(&e.filename).copied().flatten()).sum();
        let heading = if state.playlist.is_empty() {
            s.playlist.clone()
        } else if total_secs > 0.0 {
            format!("{} ({} · {})", s.playlist, state.playlist.len(), controls::timecode(total_secs))
        } else {
            format!("{} ({})", s.playlist, state.playlist.len())
        };
        ui.label(RichText::new(heading).size(12.5).color(p.ink_primary));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if icons::button(ui, icons::Icon::Close, &s.tip_close).clicked() {
                actions.push(UiAction::TogglePlaylist);
            }
            if ui.add_enabled(!state.playlist.is_empty(), egui::Button::new(RichText::new(&s.playlist_clear).size(11.5))).clicked() {
                actions.push(UiAction::Player(PlayerCommand::PlaylistClear));
            }
            controls::loop_button(ui, state.loop_mode, 11.5, &p, lang, actions);
            if ui.button(RichText::new("+").size(12.5)).on_hover_text(&s.playlist_add).clicked() {
                actions.push(UiAction::AddFiles);
            }
        });
    });
    ui.separator();
    if state.playlist.is_empty() {
        ui.add_space(8.0);
        ui.label(RichText::new(&s.playlist_empty).size(12.5).color(p.ink_muted));
        return;
    }
    let (pointer_pos, primary_down) = ui.input(|i| (i.pointer.interact_pos(), i.pointer.primary_down()));
    let num_w = if state.playlist.len() >= 100 { 3 } else { 2 };
    let mut drop_target = None;
    // Virtualized scroll: only formats and lays out visible rows (~10-25) even with 1000+ tracks.
    egui::ScrollArea::vertical().id_salt("playlist-scroll").auto_shrink([false, false]).show_rows(
        ui, 22.0, state.playlist.len(), |ui, row_range| {
            for index in row_range {
                let entry = &state.playlist[index];
                let active = entry.current || state.playlist_pos == index as i64;
                let dragging = ui_state.playlist_drag == Some(index);
                let dur = ui_state.durations.get(&entry.filename).copied().flatten()
                    .or_else(|| (active && state.duration > 0.0).then_some(state.duration));
                let dur_text = dur.map(controls::timecode).unwrap_or_else(|| "--:--".to_owned());
                let ext = playlist_ext(&entry.filename);
                let title = playlist_item_label(entry);
                let row_resp = ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let rm = egui::Button::new(RichText::new("x").size(11.0).color(p.ink_muted)).frame(false);
                        if ui.add(rm).clicked() {
                            ui_state.playlist_drag = None;
                            actions.push(UiAction::Player(PlayerCommand::PlaylistRemove(index)));
                        }
                        ui.label(RichText::new(&dur_text).size(11.0).color(if active { p.accent } else { p.ink_muted }));
                        if let Some(ref tag) = ext {
                            ui.label(RichText::new(tag).size(10.0).color(p.ink_muted));
                        }
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            let color = if dragging { p.ink_muted } else if active { p.accent } else { p.ink_primary };
                            let num = format!("{:0width$}", index + 1, width = num_w);
                            let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width().max(40.0), 22.0), Sense::click_and_drag());
                            if resp.hovered() && !dragging {
                                ui.painter().rect_filled(rect, 3.0, p.faint_bg);
                            }
                            if active {
                                ui.painter().circle_filled(Pos2::new(rect.left() + 6.0, rect.center().y), 3.0, p.accent);
                            }
                            let text_rect = Rect::from_min_max(Pos2::new(rect.left() + 14.0, rect.top()), rect.max);
                            ui.scope_builder(egui::UiBuilder::new().max_rect(text_rect).layout(Layout::left_to_right(Align::Center)), |ui| {
                                ui.add(egui::Label::new(RichText::new(format!("{num}  {title}")).size(12.5).color(color)).truncate().selectable(false));
                            });
                            let resp = if resp.hovered() {
                                let tip = match &ext {
                                    Some(tag) => format!("{num}. {title}  [{tag} · {dur_text}]"),
                                    None => format!("{num}. {title}  [{dur_text}]"),
                                };
                                resp.on_hover_text(tip)
                            } else {
                                resp
                            };
                            if resp.drag_started_by(egui::PointerButton::Primary) {
                                ui_state.playlist_drag = Some(index);
                            } else if resp.double_clicked() {
                                actions.push(UiAction::Player(PlayerCommand::PlaylistPlay(index)));
                            }
                        });
                    });
                });
                if let (Some(from), Some(pos)) = (ui_state.playlist_drag, pointer_pos) {
                    let r = row_resp.response.rect;
                    if r.contains(pos) {
                        drop_target = Some(index);
                        if index != from {
                            let y = if index < from { r.top() } else { r.bottom() };
                            ui.painter().line_segment([Pos2::new(r.left(), y), Pos2::new(r.right(), y)], Stroke::new(2.0, p.accent));
                        }
                    }
                }
            }
        },
    );
    if let Some(from) = ui_state.playlist_drag {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        if !primary_down {
            ui_state.playlist_drag = None;
            if let Some(dest) = drop_target && dest != from {
                actions.push(UiAction::Player(PlayerCommand::PlaylistMove(from, dest)));
            }
        }
    }
}

fn show_playlist_area(
    ctx: &egui::Context,
    id: &'static str,
    pos: Pos2,
    size: egui::Vec2,
    radius: u8,
    state: &PlayerState,
    ui_state: &mut UiState,
    settings: &ControlSettings,
    actions: &mut Vec<UiAction>,
) {
    let p = settings.theme.palette();
    egui::Area::new(egui::Id::unique(id)).fixed_pos(pos).order(egui::Order::Middle).show(ctx, |ui| {
        ui.set_min_size(size);
        ui.set_max_size(size);
        egui::Frame::new().fill(p.menu_fill).stroke(Stroke::new(1.0, p.menu_stroke)).corner_radius(radius).inner_margin(egui::Margin::symmetric(10, 8)).show(ui, |ui| {
            ui.set_width((size.x - 20.0).max(100.0));
            playlist_contents(ui, state, ui_state, settings, actions);
        });
    });
}

/// Clean ink-wash audio player (top card) with optional docked playlist below it.
pub fn music_view(ctx: &egui::Context, state: &PlayerState, ui_state: &mut UiState, settings: &ControlSettings, actions: &mut Vec<UiAction>) {
    let screen = ctx.content_rect();
    let p = settings.theme.palette();
    let lang = settings.language.resolve();
    let s = lang.strings();
    let width = (screen.width() - 16.0).max(160.0);
    let card_h = if ui_state.playlist_open { 130.0 } else { (screen.height() - 46.0).max(100.0) };
    egui::Area::new(egui::Id::unique("music-view")).fixed_pos(Pos2::new(8.0, 38.0)).order(egui::Order::Middle).show(ctx, |ui| {
        ui.set_min_size(egui::vec2(width, card_h));
        ui.set_max_size(egui::vec2(width, card_h));
        egui::Frame::new().fill(p.bar_fill).stroke(Stroke::new(1.0, p.menu_stroke)).corner_radius(6).inner_margin(egui::Margin::symmetric(12, 8)).show(ui, |ui| {
            ui.set_width((width - 24.0).max(120.0));
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button(RichText::new(&s.video_mode).size(11.5)).clicked() {
                            actions.push(UiAction::ToggleMusicMode);
                        }
                        if state.playlist.len() > 1 && state.playlist_pos >= 0 {
                            ui.label(RichText::new(format!("{}/{}", state.playlist_pos + 1, state.playlist.len())).size(11.5).color(p.ink_muted));
                        }
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            let heading = if !state.title.is_empty() { state.title.as_str() } else if state.idle { s.drop_hint.as_str() } else { s.loading.as_str() };
                            ui.add(egui::Label::new(RichText::new(heading).size(14.5).color(p.ink_primary)).truncate());
                        });
                    });
                });
                ui.add_space(4.0);
                controls::seek_bar(ui, state, ui_state, actions);
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    let play_icon = if state.paused || !state.loaded { icons::Icon::Play } else { icons::Icon::Pause };
                    for (icon, tip, cmd) in [
                        (play_icon, &s.tip_play_pause, PlayerCommand::TogglePause),
                        (icons::Icon::Prev, &s.tip_prev, PlayerCommand::Prev),
                        (icons::Icon::Next, &s.tip_next, PlayerCommand::Next),
                        (icons::Icon::Stop, &s.tip_stop, PlayerCommand::Stop),
                    ] {
                        if icons::button(ui, icon, tip).clicked() {
                            actions.push(UiAction::Player(cmd));
                        }
                    }
                    ui.label(RichText::new(format!("{} / {}", controls::timecode(state.time), controls::timecode(state.duration))).size(11.5).color(p.ink_muted));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let mut vol = state.volume.clamp(0.0, 200.0);
                        ui.spacing_mut().slider_width = 56.0;
                        if ui.add_sized([56.0, 16.0], Slider::new(&mut vol, 0.0..=200.0).show_value(false)).changed() {
                            actions.push(UiAction::Player(PlayerCommand::SetVolume(vol)));
                        }
                        if icons::button(ui, if state.muted { icons::Icon::Muted } else { icons::Icon::Volume }, &s.tip_mute).clicked() {
                            actions.push(UiAction::Player(PlayerCommand::ToggleMute));
                        }
                        let list_color = if ui_state.playlist_open { p.accent } else { p.ink_primary };
                        if ui.button(RichText::new(&s.playlist).size(11.5).color(list_color)).clicked() {
                            actions.push(UiAction::TogglePlaylist);
                        }
                        controls::loop_button(ui, state.loop_mode, 11.5, &p, lang, actions);
                    });
                });
            });
        });
    });
    if ui_state.playlist_open {
        let list_y = 38.0 + card_h + 6.0;
        let list_h = (screen.height() - list_y - 8.0).max(80.0);
        show_playlist_area(ctx, "music-playlist-drawer", Pos2::new(8.0, list_y), egui::vec2(width, list_h), 6, state, ui_state, settings, actions);
    }
}

/// Docked right-hand playlist panel in Video Mode (sits outside the video viewport).
pub fn playlist_panel(ctx: &egui::Context, state: &PlayerState, ui_state: &mut UiState, side_panel_w: f32, settings: &ControlSettings, actions: &mut Vec<UiAction>) {
    if !ui_state.playlist_open || side_panel_w <= 0.0 {
        return;
    }
    let screen = ctx.content_rect();
    let size = egui::vec2((side_panel_w - 2.0).max(120.0), (screen.height() - 38.0).max(80.0));
    show_playlist_area(ctx, "playlist-panel", Pos2::new(screen.width() - side_panel_w, 36.0), size, 0, state, ui_state, settings, actions);
}
