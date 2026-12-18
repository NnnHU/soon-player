use egui::{Color32, Pos2, Rect, Shape, Stroke, Vec2};

#[derive(Clone, Copy, Debug)]
pub enum Icon {
    Play,
    Pause,
    Stop,
    Prev,
    Next,
    Volume,
    Muted,
    Fullscreen,
    Minimize,
    Maximize,
    Close,
}

pub fn button(ui: &mut egui::Ui, icon: Icon, tooltip: &str) -> egui::Response {
    let response = ui
        .add_sized(
            Vec2::new(32.0, 24.0),
            egui::Button::new("").frame(true),
        )
        .on_hover_text(tooltip);
    let color = if response.hovered() {
        ui.visuals().strong_text_color()
    } else {
        ui.visuals().text_color()
    };
    draw(ui.painter(), icon, response.rect, color);
    response
}

pub fn draw(painter: &egui::Painter, icon: Icon, rect: Rect, color: Color32) {
    let c = rect.center();
    let stroke = Stroke::new(1.7, color);
    match icon {
        Icon::Play => {
            painter.add(Shape::convex_polygon(
                vec![
                    Pos2::new(c.x - 5.0, c.y - 7.0),
                    Pos2::new(c.x - 5.0, c.y + 7.0),
                    Pos2::new(c.x + 7.0, c.y),
                ],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Pause => {
            painter.rect_filled(
                Rect::from_min_size(Pos2::new(c.x - 6.0, c.y - 7.0), Vec2::new(4.0, 14.0)),
                1.0,
                color,
            );
            painter.rect_filled(
                Rect::from_min_size(Pos2::new(c.x + 2.0, c.y - 7.0), Vec2::new(4.0, 14.0)),
                1.0,
                color,
            );
        }
        Icon::Stop => {
            painter.rect_filled(
                Rect::from_center_size(c, Vec2::new(12.0, 12.0)),
                1.0,
                color,
            );
        }
        Icon::Prev | Icon::Next => {
            let dir = if matches!(icon, Icon::Next) { 1.0 } else { -1.0 };
            painter.add(Shape::convex_polygon(
                vec![
                    Pos2::new(c.x + dir * 3.0, c.y - 7.0),
                    Pos2::new(c.x + dir * 3.0, c.y + 7.0),
                    Pos2::new(c.x - dir * 7.0, c.y),
                ],
                color,
                Stroke::NONE,
            ));
            let x = c.x + dir * 8.0;
            painter.line_segment(
                [Pos2::new(x, c.y - 7.0), Pos2::new(x, c.y + 7.0)],
                stroke,
            );
        }
        Icon::Volume | Icon::Muted => {
            let speaker = vec![
                Pos2::new(c.x - 9.0, c.y - 3.0),
                Pos2::new(c.x - 4.0, c.y - 3.0),
                Pos2::new(c.x + 1.0, c.y - 8.0),
                Pos2::new(c.x + 1.0, c.y + 8.0),
                Pos2::new(c.x - 4.0, c.y + 3.0),
                Pos2::new(c.x - 9.0, c.y + 3.0),
            ];
            painter.add(Shape::convex_polygon(speaker, color, Stroke::NONE));
            if matches!(icon, Icon::Muted) {
                painter.line_segment(
                    [
                        Pos2::new(c.x + 4.0, c.y - 5.0),
                        Pos2::new(c.x + 10.0, c.y + 5.0),
                    ],
                    stroke,
                );
                painter.line_segment(
                    [
                        Pos2::new(c.x + 10.0, c.y - 5.0),
                        Pos2::new(c.x + 4.0, c.y + 5.0),
                    ],
                    stroke,
                );
            } else {
                painter.add(Shape::line(
                    vec![
                        Pos2::new(c.x + 4.0, c.y - 4.0),
                        Pos2::new(c.x + 8.0, c.y),
                        Pos2::new(c.x + 4.0, c.y + 4.0),
                    ],
                    stroke,
                ));
                painter.add(Shape::line(
                    vec![
                        Pos2::new(c.x + 6.0, c.y - 7.0),
                        Pos2::new(c.x + 11.0, c.y),
                        Pos2::new(c.x + 6.0, c.y + 7.0),
                    ],
                    stroke,
                ));
            }
        }
        // Window buttons. Drawn instead of using the □ glyph, which the
        // bundled fonts lack.
        Icon::Minimize => {
            painter.line_segment(
                [Pos2::new(c.x - 4.5, c.y + 4.0), Pos2::new(c.x + 4.5, c.y + 4.0)],
                stroke,
            );
        }
        Icon::Maximize => {
            painter.rect_stroke(
                Rect::from_center_size(c, Vec2::new(9.0, 8.0)),
                1.0,
                stroke,
                egui::StrokeKind::Inside,
            );
        }
        Icon::Close => {
            painter.line_segment(
                [Pos2::new(c.x - 4.5, c.y - 4.5), Pos2::new(c.x + 4.5, c.y + 4.5)],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(c.x + 4.5, c.y - 4.5), Pos2::new(c.x - 4.5, c.y + 4.5)],
                stroke,
            );
        }
        Icon::Fullscreen => {
            let r = 5.0;
            let corners = [
                (rect.min + Vec2::new(7.0, 7.0), 1.0, 1.0),
                (rect.min + Vec2::new(rect.width() - 7.0, 7.0), -1.0, 1.0),
                (rect.min + Vec2::new(7.0, rect.height() - 7.0), 1.0, -1.0),
                (
                    rect.min + Vec2::new(rect.width() - 7.0, rect.height() - 7.0),
                    -1.0,
                    -1.0,
                ),
            ];
            for (p, dx, dy) in corners {
                painter.line_segment([p, p + Vec2::new(dx * r, 0.0)], stroke);
                painter.line_segment([p, p + Vec2::new(0.0, dy * r)], stroke);
            }
        }
    }
}
