//! Minimal vector icons painted with egui primitives. No icon font required.

use eframe::egui::{self, Color32, Pos2, Rect, Stroke};

/// Icon set used by the cockpit shell, sidebar and table toolbar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Pause,
    Play,
    Tray,
    Palette,
    Keyboard,
    MiniHud,
    Exit,
    Refresh,
    Search,
    List,
    Cpu,
    Memory,
    Disk,
    Network,
    Gpu,
}

impl Icon {
    /// All icons, useful for smoke tests and future icon pickers.
    pub const ALL: [Icon; 15] = [
        Icon::Pause,
        Icon::Play,
        Icon::Tray,
        Icon::Palette,
        Icon::Keyboard,
        Icon::MiniHud,
        Icon::Exit,
        Icon::Refresh,
        Icon::Search,
        Icon::List,
        Icon::Cpu,
        Icon::Memory,
        Icon::Disk,
        Icon::Network,
        Icon::Gpu,
    ];
}

fn p(rect: Rect, x: f32, y: f32) -> Pos2 {
    let s = rect.width().min(rect.height()).max(1.0) * 0.5;
    egui::pos2(rect.center().x + x * s, rect.center().y + y * s)
}

fn line(painter: &egui::Painter, rect: Rect, a: (f32, f32), b: (f32, f32), stroke: Stroke) {
    painter.line_segment([p(rect, a.0, a.1), p(rect, b.0, b.1)], stroke);
}

/// Paints one icon centered in `rect`.
pub fn paint(painter: &egui::Painter, rect: Rect, icon: Icon, color: Color32, width: f32) {
    if rect.width() <= 2.0 || rect.height() <= 2.0 {
        return;
    }
    let stroke = Stroke::new(width.max(0.75), color);
    let poly = |pts: &[(f32, f32)]| {
        let points: Vec<Pos2> = pts.iter().map(|(x, y)| p(rect, *x, *y)).collect();
        painter.add(egui::Shape::line(points, stroke));
    };
    match icon {
        Icon::Pause => {
            line(painter, rect, (-0.35, -0.55), (-0.35, 0.55), stroke);
            line(painter, rect, (0.35, -0.55), (0.35, 0.55), stroke);
        }
        Icon::Play => {
            let pts = [p(rect, -0.25, -0.55), p(rect, 0.5, 0.0), p(rect, -0.25, 0.55)];
            painter.add(egui::Shape::convex_polygon(pts.to_vec(), color, Stroke::NONE));
        }
        Icon::Tray => {
            poly(&[(0.0, -0.6), (0.0, 0.1)]);
            poly(&[(-0.3, -0.15), (0.0, 0.15), (0.3, -0.15)]);
            poly(&[(-0.55, 0.4), (-0.55, 0.55), (0.55, 0.55), (0.55, 0.4)]);
        }
        Icon::Palette => {
            poly(&[(-0.55, -0.45), (0.1, -0.45)]);
            poly(&[(-0.55, -0.1), (0.35, -0.1)]);
            poly(&[(-0.55, 0.25), (0.0, 0.25)]);
            painter.circle_filled(
                p(rect, 0.38, 0.28),
                0.1 * rect.width().min(rect.height()),
                color,
            );
        }
        Icon::Keyboard => {
            let size = egui::vec2(rect.width() * 0.8, rect.height() * 0.55);
            painter.rect_stroke(
                Rect::from_center_size(rect.center(), size),
                egui::Rounding::same(2.0),
                stroke,
            );
            for x in [-0.3, 0.0, 0.3] {
                painter.circle_filled(p(rect, x, -0.1), 1.2, color);
            }
            poly(&[(-0.25, 0.18), (0.25, 0.18)]);
        }
        Icon::MiniHud => {
            let size = egui::vec2(rect.width() * 0.7, rect.height() * 0.58);
            painter.rect_stroke(
                Rect::from_center_size(rect.center(), size),
                egui::Rounding::same(2.0),
                stroke,
            );
            poly(&[(-0.35, 0.2), (0.35, 0.2)]);
        }
        Icon::Exit => {
            poly(&[(-0.55, -0.55), (-0.05, -0.55)]);
            poly(&[(-0.55, 0.55), (-0.05, 0.55)]);
            poly(&[(-0.55, -0.55), (-0.55, 0.55)]);
            poly(&[(-0.15, 0.0), (0.55, 0.0)]);
            poly(&[(0.25, -0.25), (0.55, 0.0), (0.25, 0.25)]);
        }
        Icon::Refresh => {
            painter.circle_stroke(rect.center(), rect.width() * 0.3, stroke);
            poly(&[(0.35, -0.45), (0.55, -0.2), (0.25, -0.15)]);
        }
        Icon::Search => {
            painter.circle_stroke(p(rect, -0.1, -0.1), rect.width() * 0.26, stroke);
            line(painter, rect, (0.15, 0.15), (0.55, 0.55), stroke);
        }
        Icon::List => {
            for y in [-0.4, 0.0, 0.4] {
                line(painter, rect, (-0.55, y), (0.55, y), stroke);
            }
        }
        Icon::Cpu => {
            let size = egui::vec2(rect.width() * 0.55, rect.height() * 0.55);
            painter.rect_stroke(
                Rect::from_center_size(rect.center(), size),
                egui::Rounding::same(2.0),
                stroke,
            );
            for d in [-0.4, 0.0, 0.4] {
                line(painter, rect, (d, -0.55), (d, -0.3), stroke);
                line(painter, rect, (d, 0.3), (d, 0.55), stroke);
                line(painter, rect, (-0.55, d), (-0.3, d), stroke);
                line(painter, rect, (0.3, d), (0.55, d), stroke);
            }
        }
        Icon::Memory => {
            let size = egui::vec2(rect.width() * 0.75, rect.height() * 0.5);
            painter.rect_stroke(
                Rect::from_center_size(rect.center(), size),
                egui::Rounding::same(2.0),
                stroke,
            );
            for x in [-0.2, 0.2] {
                line(painter, rect, (x, -0.25), (x, 0.25), stroke);
            }
        }
        Icon::Disk => {
            let size = egui::vec2(rect.width() * 0.7, rect.height() * 0.55);
            painter.rect_stroke(
                Rect::from_center_size(rect.center(), size),
                egui::Rounding::same(3.0),
                stroke,
            );
            painter.circle_filled(p(rect, 0.18, -0.1), 1.5, color);
        }
        Icon::Network => {
            painter.circle_stroke(p(rect, 0.0, -0.35), rect.width() * 0.12, stroke);
            painter.circle_stroke(p(rect, -0.4, 0.35), rect.width() * 0.12, stroke);
            painter.circle_stroke(p(rect, 0.4, 0.35), rect.width() * 0.12, stroke);
            poly(&[(0.0, -0.2), (-0.35, 0.25)]);
            poly(&[(0.0, -0.2), (0.35, 0.25)]);
            poly(&[(-0.3, 0.35), (0.3, 0.35)]);
        }
        Icon::Gpu => {
            let size = egui::vec2(rect.width() * 0.72, rect.height() * 0.55);
            painter.rect_stroke(
                Rect::from_center_size(rect.center(), size),
                egui::Rounding::same(2.0),
                stroke,
            );
            painter.circle_stroke(rect.center(), rect.width() * 0.18, stroke);
            for d in [-0.4, 0.0, 0.4] {
                line(painter, rect, (d, -0.55), (d, -0.3), stroke);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_set_is_complete() {
        assert_eq!(Icon::ALL.len(), 15);
        let mut seen = std::collections::HashSet::new();
        for icon in Icon::ALL {
            assert!(seen.insert(format!("{icon:?}")));
        }
    }
}
