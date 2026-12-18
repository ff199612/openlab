use egui::{Color32, CornerRadius, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum Icon {
    Plus,
    Compose,
    Image,
    Server,
    Spark,
    Users,
    Flask,
    Help,
    Search,
    Settings,
    Folder,
    Paperclip,
    ArrowUp,
    Stop,
    Sidebar,
    ChevronDown,
    ChevronLeft,
    ChevronRight,
    X,
    Trash,
    Copy,
    Check,
    Sun,
    Moon,
    Refresh,
    Cube,
    Wand,
    FileText,
    Key,
    Shield,
    Message,
    Clock,
    Info,
    Alert,
    Eye,
    EyeOff,
    Monitor,
    External,
    Sliders,
    Send,
    Pin,
    Globe,
    Database,
    Laptop,
    Star,
    Edit,
}

fn p(rect: Rect, x: f32, y: f32) -> Pos2 {
    Pos2::new(rect.left() + x * rect.width(), rect.top() + y * rect.height())
}

fn line(painter: &Painter, rect: Rect, pts: &[(f32, f32)], stroke: Stroke) {
    let points: Vec<Pos2> = pts.iter().map(|&(x, y)| p(rect, x, y)).collect();
    painter.add(Shape::line(points, stroke));
}

fn poly(painter: &Painter, rect: Rect, pts: &[(f32, f32)], stroke: Stroke) {
    let points: Vec<Pos2> = pts.iter().map(|&(x, y)| p(rect, x, y)).collect();
    painter.add(Shape::closed_line(points, stroke));
}

fn dot(painter: &Painter, rect: Rect, x: f32, y: f32, r: f32, color: Color32) {
    painter.circle_filled(p(rect, x, y), r * rect.width().min(rect.height()), color);
}

fn ring(painter: &Painter, rect: Rect, x: f32, y: f32, r: f32, stroke: Stroke) {
    painter.circle_stroke(p(rect, x, y), r * rect.width().min(rect.height()), stroke);
}

fn rrect(painter: &Painter, rect: Rect, x: f32, y: f32, w: f32, h: f32, radius: u8, stroke: Stroke) {
    let r = Rect::from_min_size(p(rect, x, y), Vec2::new(w * rect.width(), h * rect.height()));
    painter.rect_stroke(r, CornerRadius::same(radius), stroke, StrokeKind::Middle);
}

pub fn paint(painter: &Painter, rect: Rect, icon: Icon, color: Color32, width: f32) {
    let s = Stroke::new(width, color);
    let w = width;
    match icon {
        Icon::Plus => {
            line(painter, rect, &[(0.5, 0.17), (0.5, 0.83)], s);
            line(painter, rect, &[(0.17, 0.5), (0.83, 0.5)], s);
        }
        Icon::Compose => {
            poly(painter, rect, &[(0.18, 0.32), (0.18, 0.82), (0.68, 0.82), (0.82, 0.68), (0.82, 0.5)], s);
            line(painter, rect, &[(0.46, 0.54), (0.82, 0.18)], s);
            line(painter, rect, &[(0.68, 0.18), (0.82, 0.18), (0.82, 0.32)], s);
            line(painter, rect, &[(0.32, 0.6), (0.36, 0.68)], s);
        }
        Icon::Image => {
            rrect(painter, rect, 0.14, 0.18, 0.72, 0.64, 3, s);
            ring(painter, rect, 0.36, 0.4, 0.08, s);
            line(painter, rect, &[(0.2, 0.72), (0.42, 0.52), (0.55, 0.64), (0.68, 0.5), (0.82, 0.66)], s);
        }
        Icon::Server => {
            rrect(painter, rect, 0.15, 0.18, 0.7, 0.26, 2, s);
            rrect(painter, rect, 0.15, 0.56, 0.7, 0.26, 2, s);
            dot(painter, rect, 0.28, 0.31, 0.035, color);
            dot(painter, rect, 0.28, 0.69, 0.035, color);
            line(painter, rect, &[(0.42, 0.31), (0.72, 0.31)], s);
            line(painter, rect, &[(0.42, 0.69), (0.72, 0.69)], s);
        }
        Icon::Spark | Icon::Star => {
            line(painter, rect, &[(0.5, 0.12), (0.59, 0.41), (0.88, 0.5), (0.59, 0.59), (0.5, 0.88), (0.41, 0.59), (0.12, 0.5), (0.41, 0.41), (0.5, 0.12)], s);
            line(painter, rect, &[(0.78, 0.16), (0.84, 0.28)], Stroke::new(w * 0.8, color));
            line(painter, rect, &[(0.16, 0.78), (0.26, 0.84)], Stroke::new(w * 0.8, color));
        }
        Icon::Users => {
            ring(painter, rect, 0.38, 0.36, 0.14, s);
            line(painter, rect, &[(0.12, 0.84), (0.12, 0.72), (0.22, 0.6), (0.38, 0.56), (0.54, 0.6), (0.64, 0.72), (0.64, 0.84)], s);
            ring(painter, rect, 0.7, 0.42, 0.1, s);
            line(painter, rect, &[(0.66, 0.64), (0.78, 0.64), (0.88, 0.74), (0.88, 0.84)], s);
        }
        Icon::Flask => {
            line(painter, rect, &[(0.36, 0.14), (0.64, 0.14)], s);
            line(painter, rect, &[(0.42, 0.14), (0.42, 0.38), (0.17, 0.8), (0.23, 0.86), (0.77, 0.86), (0.83, 0.8), (0.58, 0.38), (0.58, 0.14)], s);
            line(painter, rect, &[(0.3, 0.64), (0.7, 0.64)], s);
            dot(painter, rect, 0.46, 0.72, 0.035, color);
            dot(painter, rect, 0.6, 0.78, 0.03, color);
        }
        Icon::Help => {
            ring(painter, rect, 0.5, 0.5, 0.36, s);
            line(painter, rect, &[(0.38, 0.39), (0.46, 0.3), (0.58, 0.31), (0.63, 0.42), (0.56, 0.52), (0.5, 0.57), (0.5, 0.64)], s);
            dot(painter, rect, 0.5, 0.74, 0.04, color);
        }
        Icon::Search => {
            ring(painter, rect, 0.43, 0.43, 0.26, s);
            line(painter, rect, &[(0.62, 0.62), (0.84, 0.84)], s);
        }
        Icon::Settings => {
            ring(painter, rect, 0.5, 0.5, 0.17, s);
            for a in 0..8 {
                let ang = a as f32 * std::f32::consts::PI / 4.0;
                let (sn, cs) = ang.sin_cos();
                line(
                    painter,
                    rect,
                    &[
                        (0.5 + 0.27 * cs, 0.5 + 0.27 * sn),
                        (0.5 + 0.38 * cs, 0.5 + 0.38 * sn),
                    ],
                    s,
                );
            }
        }
        Icon::Folder => {
            line(painter, rect, &[(0.14, 0.28), (0.42, 0.28), (0.5, 0.38), (0.86, 0.38), (0.86, 0.76), (0.14, 0.76), (0.14, 0.28)], s);
        }
        Icon::Paperclip => {
            line(painter, rect, &[(0.68, 0.3), (0.38, 0.62), (0.34, 0.72), (0.39, 0.82), (0.48, 0.82), (0.56, 0.74), (0.8, 0.46), (0.78, 0.28), (0.68, 0.18), (0.54, 0.17), (0.42, 0.26), (0.24, 0.46)], s);
        }
        Icon::ArrowUp => {
            line(painter, rect, &[(0.5, 0.84), (0.5, 0.18)], s);
            line(painter, rect, &[(0.26, 0.42), (0.5, 0.18), (0.74, 0.42)], s);
        }
        Icon::Stop => {
            let r = Rect::from_min_size(p(rect, 0.28, 0.28), Vec2::splat(0.44 * rect.width()));
            painter.rect_filled(r, CornerRadius::same(2), color);
        }
        Icon::Sidebar => {
            rrect(painter, rect, 0.14, 0.16, 0.72, 0.68, 3, s);
            line(painter, rect, &[(0.38, 0.16), (0.38, 0.84)], s);
            line(painter, rect, &[(0.2, 0.32), (0.3, 0.32)], Stroke::new(w * 0.85, color));
            line(painter, rect, &[(0.2, 0.46), (0.3, 0.46)], Stroke::new(w * 0.85, color));
        }
        Icon::ChevronDown => {
            line(painter, rect, &[(0.28, 0.4), (0.5, 0.62), (0.72, 0.4)], s);
        }
        Icon::ChevronLeft => {
            line(painter, rect, &[(0.6, 0.24), (0.36, 0.5), (0.6, 0.76)], s);
        }
        Icon::ChevronRight => {
            line(painter, rect, &[(0.4, 0.24), (0.64, 0.5), (0.4, 0.76)], s);
        }
        Icon::X => {
            line(painter, rect, &[(0.24, 0.24), (0.76, 0.76)], s);
            line(painter, rect, &[(0.76, 0.24), (0.24, 0.76)], s);
        }
        Icon::Trash => {
            line(painter, rect, &[(0.18, 0.28), (0.82, 0.28)], s);
            line(painter, rect, &[(0.38, 0.28), (0.42, 0.16), (0.58, 0.16), (0.62, 0.28)], s);
            line(painter, rect, &[(0.26, 0.28), (0.31, 0.84), (0.69, 0.84), (0.74, 0.28)], s);
            line(painter, rect, &[(0.42, 0.42), (0.44, 0.72)], s);
            line(painter, rect, &[(0.58, 0.42), (0.56, 0.72)], s);
        }
        Icon::Copy => {
            rrect(painter, rect, 0.32, 0.16, 0.5, 0.56, 2, s);
            line(painter, rect, &[(0.2, 0.32), (0.2, 0.82), (0.66, 0.82)], s);
        }
        Icon::Check => {
            line(painter, rect, &[(0.2, 0.52), (0.42, 0.74), (0.82, 0.28)], s);
        }
        Icon::Sun => {
            ring(painter, rect, 0.5, 0.5, 0.17, s);
            for a in 0..8 {
                let ang = a as f32 * std::f32::consts::PI / 4.0;
                let (sn, cs) = ang.sin_cos();
                line(painter, rect, &[(0.5 + 0.27 * cs, 0.5 + 0.27 * sn), (0.5 + 0.38 * cs, 0.5 + 0.38 * sn)], s);
            }
        }
        Icon::Moon => {
            line(painter, rect, &[(0.62, 0.16), (0.42, 0.2), (0.28, 0.36), (0.25, 0.56), (0.34, 0.73), (0.5, 0.82), (0.68, 0.79), (0.82, 0.67)], s);
            line(painter, rect, &[(0.58, 0.18), (0.75, 0.33), (0.8, 0.54), (0.72, 0.72)], Stroke::new(w * 0.85, color));
        }
        Icon::Refresh => {
            line(painter, rect, &[(0.78, 0.34), (0.69, 0.2), (0.5, 0.14), (0.3, 0.22), (0.18, 0.42), (0.2, 0.64), (0.36, 0.8), (0.58, 0.84), (0.76, 0.72)], s);
            line(painter, rect, &[(0.78, 0.16), (0.78, 0.36), (0.58, 0.34)], s);
        }
        Icon::Cube | Icon::Monitor | Icon::Laptop => {
            if icon == Icon::Laptop {
                rrect(painter, rect, 0.2, 0.2, 0.6, 0.42, 2, s);
                line(painter, rect, &[(0.1, 0.74), (0.9, 0.74), (0.82, 0.84), (0.18, 0.84), (0.1, 0.74)], s);
            } else {
                poly(painter, rect, &[(0.5, 0.14), (0.84, 0.32), (0.84, 0.68), (0.5, 0.86), (0.16, 0.68), (0.16, 0.32)], s);
                line(painter, rect, &[(0.16, 0.32), (0.5, 0.5), (0.84, 0.32)], s);
                line(painter, rect, &[(0.5, 0.5), (0.5, 0.86)], s);
            }
        }
        Icon::Wand => {
            line(painter, rect, &[(0.2, 0.82), (0.72, 0.3)], s);
            line(painter, rect, &[(0.62, 0.2), (0.7, 0.12), (0.82, 0.24), (0.9, 0.16)], Stroke::new(w * 0.85, color));
            dot(painter, rect, 0.32, 0.3, 0.035, color);
            dot(painter, rect, 0.24, 0.52, 0.03, color);
        }
        Icon::FileText => {
            poly(painter, rect, &[(0.24, 0.14), (0.6, 0.14), (0.78, 0.32), (0.78, 0.86), (0.24, 0.86)], s);
            line(painter, rect, &[(0.6, 0.14), (0.6, 0.32), (0.78, 0.32)], s);
            line(painter, rect, &[(0.36, 0.48), (0.66, 0.48)], s);
            line(painter, rect, &[(0.36, 0.62), (0.66, 0.62)], s);
            line(painter, rect, &[(0.36, 0.76), (0.54, 0.76)], s);
        }
        Icon::Key => {
            ring(painter, rect, 0.32, 0.42, 0.16, s);
            line(painter, rect, &[(0.44, 0.54), (0.84, 0.84)], s);
            line(painter, rect, &[(0.64, 0.72), (0.74, 0.62)], s);
            line(painter, rect, &[(0.74, 0.82), (0.84, 0.72)], s);
        }
        Icon::Shield => {
            line(painter, rect, &[(0.5, 0.12), (0.82, 0.24), (0.8, 0.56), (0.68, 0.76), (0.5, 0.88), (0.32, 0.76), (0.2, 0.56), (0.18, 0.24), (0.5, 0.12)], s);
            line(painter, rect, &[(0.36, 0.5), (0.47, 0.61), (0.66, 0.4)], s);
        }
        Icon::Message => {
            poly(painter, rect, &[(0.16, 0.2), (0.84, 0.2), (0.84, 0.68), (0.52, 0.68), (0.34, 0.84), (0.36, 0.68), (0.16, 0.68)], s);
            line(painter, rect, &[(0.3, 0.38), (0.7, 0.38)], s);
            line(painter, rect, &[(0.3, 0.52), (0.58, 0.52)], s);
        }
        Icon::Clock => {
            ring(painter, rect, 0.5, 0.5, 0.36, s);
            line(painter, rect, &[(0.5, 0.28), (0.5, 0.52), (0.68, 0.62)], s);
        }
        Icon::Info => {
            ring(painter, rect, 0.5, 0.5, 0.36, s);
            line(painter, rect, &[(0.5, 0.44), (0.5, 0.7)], s);
            dot(painter, rect, 0.5, 0.31, 0.04, color);
        }
        Icon::Alert => {
            line(painter, rect, &[(0.5, 0.14), (0.9, 0.82), (0.1, 0.82), (0.5, 0.14)], s);
            line(painter, rect, &[(0.5, 0.36), (0.5, 0.58)], s);
            dot(painter, rect, 0.5, 0.7, 0.04, color);
        }
        Icon::Eye => {
            line(painter, rect, &[(0.12, 0.5), (0.28, 0.32), (0.5, 0.24), (0.72, 0.32), (0.88, 0.5), (0.72, 0.68), (0.5, 0.76), (0.28, 0.68), (0.12, 0.5)], s);
            ring(painter, rect, 0.5, 0.5, 0.13, s);
        }
        Icon::EyeOff => {
            line(painter, rect, &[(0.12, 0.5), (0.28, 0.32), (0.5, 0.24), (0.72, 0.32), (0.88, 0.5)], s);
            line(painter, rect, &[(0.18, 0.82), (0.82, 0.18)], s);
        }
        Icon::External => {
            line(painter, rect, &[(0.32, 0.68), (0.68, 0.32)], s);
            line(painter, rect, &[(0.5, 0.28), (0.76, 0.24), (0.72, 0.5)], s);
            line(painter, rect, &[(0.5, 0.24), (0.24, 0.24), (0.24, 0.76), (0.76, 0.76), (0.76, 0.5)], s);
        }
        Icon::Sliders => {
            line(painter, rect, &[(0.18, 0.3), (0.82, 0.3)], s);
            line(painter, rect, &[(0.18, 0.5), (0.82, 0.5)], s);
            line(painter, rect, &[(0.18, 0.7), (0.82, 0.7)], s);
            dot(painter, rect, 0.36, 0.3, 0.07, color);
            dot(painter, rect, 0.64, 0.5, 0.07, color);
            dot(painter, rect, 0.42, 0.7, 0.07, color);
        }
        Icon::Send => {
            line(painter, rect, &[(0.18, 0.82), (0.82, 0.18)], s);
            line(painter, rect, &[(0.42, 0.2), (0.82, 0.18), (0.8, 0.58)], s);
        }
        Icon::Pin => {
            line(painter, rect, &[(0.38, 0.14), (0.62, 0.14), (0.6, 0.36), (0.74, 0.56), (0.26, 0.56), (0.4, 0.36), (0.38, 0.14)], s);
            line(painter, rect, &[(0.5, 0.56), (0.5, 0.86)], s);
        }
        Icon::Globe => {
            ring(painter, rect, 0.5, 0.5, 0.36, s);
            line(painter, rect, &[(0.14, 0.5), (0.86, 0.5)], s);
            line(painter, rect, &[(0.5, 0.14), (0.34, 0.38), (0.34, 0.62), (0.5, 0.86), (0.66, 0.62), (0.66, 0.38), (0.5, 0.14)], s);
        }
        Icon::Database => {
            ring(painter, rect, 0.5, 0.3, 0.3, s);
            line(painter, rect, &[(0.2, 0.3), (0.2, 0.68)], s);
            line(painter, rect, &[(0.8, 0.3), (0.8, 0.68)], s);
            line(painter, rect, &[(0.2, 0.68), (0.32, 0.8), (0.5, 0.84), (0.68, 0.8), (0.8, 0.68)], s);
            line(painter, rect, &[(0.2, 0.48), (0.32, 0.6), (0.5, 0.64), (0.68, 0.6), (0.8, 0.48)], s);
        }
        Icon::Edit => {
            line(painter, rect, &[(0.2, 0.8), (0.26, 0.6), (0.68, 0.18), (0.82, 0.32), (0.4, 0.74), (0.2, 0.8)], s);
            line(painter, rect, &[(0.58, 0.28), (0.72, 0.42)], s);
        }
    }
}
