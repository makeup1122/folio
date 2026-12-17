//! 工具栏和列表里用的小图标，全部用线条现画，不依赖字体里有没有对应字形。

use std::f32::consts::{PI, TAU};

use eframe::egui::{pos2, Color32, CornerRadius, Pos2, Rect, Shape, Stroke, StrokeKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Back,
    Forward,
    Up,
    Star,
    StarFilled,
    OtherPane,
    ViewList,
    ViewColumns,
    ViewNames,
    Terminal,
    Edit,
    Close,
    Plus,
    Gear,
    Sidebar,
    SinglePane,
    DualPane,
    Keyboard,
    Bell,
    Network,
    Home,
    Folder,
    File,
    Drive,
    Clock,
    Link,
    Open,
    AppGrid,
    Eye,
    Copy,
    Cut,
    Paste,
    Trash,
    Info,
    Refresh,
    Search,
    Undo,
    Archive,
    Download,
    Phone,
    FolderPlus,
    Note,
    Check,
    Image,
    Duplicate,
    Eject,
    Down,
    FilePlus,
    Menu,
    /// 栏顶分栏条已展开：点一下收起。
    StripCollapse,
    /// 栏顶分栏条已收起：点一下展开。
    StripExpand,
}

#[cfg(test)]
pub const ALL: &[Icon] = &[
    Icon::Back,
    Icon::Forward,
    Icon::Up,
    Icon::Star,
    Icon::StarFilled,
    Icon::OtherPane,
    Icon::ViewList,
    Icon::ViewColumns,
    Icon::ViewNames,
    Icon::Terminal,
    Icon::Edit,
    Icon::Close,
    Icon::Plus,
    Icon::Gear,
    Icon::Sidebar,
    Icon::SinglePane,
    Icon::DualPane,
    Icon::Keyboard,
    Icon::Bell,
    Icon::Network,
    Icon::Home,
    Icon::Folder,
    Icon::File,
    Icon::Drive,
    Icon::Clock,
    Icon::Link,
    Icon::Open,
    Icon::AppGrid,
    Icon::Eye,
    Icon::Copy,
    Icon::Cut,
    Icon::Paste,
    Icon::Trash,
    Icon::Info,
    Icon::Refresh,
    Icon::Search,
    Icon::Undo,
    Icon::Archive,
    Icon::Download,
    Icon::Phone,
    Icon::FolderPlus,
    Icon::Note,
    Icon::Check,
    Icon::Image,
    Icon::Duplicate,
    Icon::Eject,
    Icon::Down,
    Icon::FilePlus,
    Icon::Menu,
    Icon::StripCollapse,
    Icon::StripExpand,
];

/// 把图标画进 `rect`（取其中最大的正方形）。
pub fn shapes(icon: Icon, rect: Rect, color: Color32) -> Vec<Shape> {
    let side = rect.width().min(rect.height()).max(1.0);
    let square = Rect::from_center_size(rect.center(), eframe::egui::vec2(side, side));
    let p = |x: f32, y: f32| pos2(square.left() + x * side, square.top() + y * side);
    let width = (side * 0.085).clamp(1.2, 2.2);
    let stroke = Stroke::new(width, color);
    let soft = color.gamma_multiply(0.35);
    let r = |unit: f32| unit * side;
    let boxed = |x0: f32, y0: f32, x1: f32, y1: f32| Rect::from_min_max(p(x0, y0), p(x1, y1));
    let outline = |rect: Rect, radius: f32| {
        Shape::rect_stroke(rect, CornerRadius::same(radius.round() as u8), stroke, StrokeKind::Inside)
    };
    let line = |points: &[(f32, f32)]| Shape::line(points.iter().map(|(x, y)| p(*x, *y)).collect(), stroke);
    match icon {
        Icon::Back => vec![
            line(&[(0.78, 0.5), (0.24, 0.5)]),
            line(&[(0.46, 0.27), (0.23, 0.5), (0.46, 0.73)]),
        ],
        Icon::Forward => vec![
            line(&[(0.22, 0.5), (0.76, 0.5)]),
            line(&[(0.54, 0.27), (0.77, 0.5), (0.54, 0.73)]),
        ],
        Icon::Up => vec![
            line(&[(0.5, 0.78), (0.5, 0.24)]),
            line(&[(0.27, 0.46), (0.5, 0.23), (0.73, 0.46)]),
        ],
        Icon::Star | Icon::StarFilled => {
            let center = p(0.5, 0.53);
            let outer = r(0.4);
            let inner = r(0.17);
            let point = |k: usize, radius: f32| {
                let angle = -PI / 2.0 + k as f32 * PI / 5.0;
                pos2(center.x + radius * angle.cos(), center.y + radius * angle.sin())
            };
            let ring: Vec<Pos2> = (0..10)
                .map(|k| point(k, if k % 2 == 0 { outer } else { inner }))
                .collect();
            let mut out = Vec::new();
            if icon == Icon::StarFilled {
                let core: Vec<Pos2> = (0..5).map(|k| point(k * 2 + 1, inner)).collect();
                out.push(Shape::convex_polygon(core, color, Stroke::NONE));
                for k in 0..5 {
                    out.push(Shape::convex_polygon(
                        vec![point(k * 2 + 9, inner), point(k * 2, outer), point(k * 2 + 1, inner)],
                        color,
                        Stroke::NONE,
                    ));
                }
            }
            out.push(Shape::closed_line(ring, stroke));
            out
        }
        Icon::OtherPane => vec![
            outline(boxed(0.12, 0.22, 0.46, 0.78), r(0.06)),
            Shape::rect_filled(boxed(0.54, 0.22, 0.88, 0.78), CornerRadius::same(r(0.06).round() as u8), soft),
            outline(boxed(0.54, 0.22, 0.88, 0.78), r(0.06)),
        ],
        Icon::ViewList => {
            let mut out = Vec::new();
            for y in [0.3, 0.5, 0.7] {
                out.push(Shape::circle_filled(p(0.22, y), width * 0.9, color));
                out.push(line(&[(0.36, y), (0.82, y)]));
            }
            out
        }
        Icon::ViewColumns => vec![
            outline(boxed(0.14, 0.22, 0.86, 0.78), r(0.07)),
            line(&[(0.38, 0.24), (0.38, 0.76)]),
            line(&[(0.62, 0.24), (0.62, 0.76)]),
        ],
        Icon::ViewNames => vec![
            line(&[(0.2, 0.3), (0.8, 0.3)]),
            line(&[(0.2, 0.5), (0.68, 0.5)]),
            line(&[(0.2, 0.7), (0.74, 0.7)]),
        ],
        Icon::Terminal => vec![
            outline(boxed(0.12, 0.2, 0.88, 0.8), r(0.08)),
            line(&[(0.28, 0.4), (0.4, 0.5), (0.28, 0.6)]),
            line(&[(0.46, 0.62), (0.66, 0.62)]),
        ],
        Icon::Edit => vec![
            Shape::closed_line(
                [(0.22, 0.78), (0.28, 0.58), (0.64, 0.22), (0.78, 0.36), (0.42, 0.72)]
                    .iter()
                    .map(|(x, y)| p(*x, *y))
                    .collect(),
                stroke,
            ),
            line(&[(0.56, 0.3), (0.7, 0.44)]),
        ],
        Icon::Close => vec![
            line(&[(0.3, 0.3), (0.7, 0.7)]),
            line(&[(0.7, 0.3), (0.3, 0.7)]),
        ],
        Icon::Plus => vec![
            line(&[(0.5, 0.24), (0.5, 0.76)]),
            line(&[(0.24, 0.5), (0.76, 0.5)]),
        ],
        Icon::Gear => {
            let center = p(0.5, 0.5);
            let mut out = vec![
                Shape::circle_stroke(center, r(0.2), stroke),
                Shape::circle_filled(center, r(0.07), color),
            ];
            for step in 0..8 {
                let angle = step as f32 * TAU / 8.0;
                let dir = eframe::egui::vec2(angle.cos(), angle.sin());
                out.push(Shape::line_segment([center + dir * r(0.2), center + dir * r(0.36)], stroke));
            }
            out
        }
        Icon::Sidebar => vec![
            Shape::rect_filled(boxed(0.14, 0.22, 0.4, 0.78), CornerRadius::same(r(0.07).round() as u8), soft),
            outline(boxed(0.14, 0.22, 0.86, 0.78), r(0.07)),
            line(&[(0.4, 0.24), (0.4, 0.76)]),
        ],
        Icon::SinglePane => vec![outline(boxed(0.16, 0.22, 0.84, 0.78), r(0.07))],
        Icon::DualPane => vec![
            outline(boxed(0.14, 0.22, 0.86, 0.78), r(0.07)),
            line(&[(0.5, 0.24), (0.5, 0.76)]),
        ],
        Icon::Keyboard => {
            let mut out = vec![outline(boxed(0.1, 0.26, 0.9, 0.74), r(0.07))];
            for x in [0.26, 0.4, 0.54, 0.68] {
                out.push(line(&[(x, 0.42), (x + 0.06, 0.42)]));
            }
            out.push(line(&[(0.32, 0.58), (0.68, 0.58)]));
            out
        }
        Icon::Bell => {
            let center = p(0.5, 0.44);
            let radius = r(0.2);
            let mut points: Vec<Pos2> = vec![p(0.24, 0.68), p(0.3, 0.6)];
            for k in 0..=12 {
                let angle = PI + k as f32 * PI / 12.0;
                points.push(pos2(center.x + radius * angle.cos(), center.y + radius * angle.sin()));
            }
            points.push(p(0.7, 0.6));
            points.push(p(0.76, 0.68));
            points.push(p(0.24, 0.68));
            vec![
                Shape::line(points, stroke),
                Shape::circle_filled(p(0.5, 0.77), r(0.055), color),
            ]
        }
        Icon::Network => {
            let center = p(0.5, 0.5);
            let radius = r(0.34);
            let meridian: Vec<Pos2> = (0..=24)
                .map(|k| {
                    let angle = k as f32 * TAU / 24.0;
                    pos2(center.x + radius * 0.42 * angle.cos(), center.y + radius * angle.sin())
                })
                .collect();
            vec![
                Shape::circle_stroke(center, radius, stroke),
                Shape::line(meridian, stroke),
                line(&[(0.17, 0.5), (0.83, 0.5)]),
            ]
        }
        Icon::Home => vec![
            line(&[(0.14, 0.5), (0.5, 0.18), (0.86, 0.5)]),
            line(&[(0.26, 0.42), (0.26, 0.8), (0.74, 0.8), (0.74, 0.42)]),
            line(&[(0.44, 0.8), (0.44, 0.6), (0.56, 0.6), (0.56, 0.8)]),
        ],
        Icon::Folder => vec![
            Shape::convex_polygon(
                vec![p(0.1, 0.2), p(0.4, 0.2), p(0.48, 0.3), p(0.1, 0.3)],
                color.gamma_multiply(0.7),
                Stroke::NONE,
            ),
            Shape::rect_filled(boxed(0.1, 0.28, 0.9, 0.8), CornerRadius::same(r(0.07).round() as u8), color),
        ],
        Icon::File => vec![
            Shape::closed_line(
                [(0.24, 0.12), (0.58, 0.12), (0.78, 0.32), (0.78, 0.88), (0.24, 0.88)]
                    .iter()
                    .map(|(x, y)| p(*x, *y))
                    .collect(),
                stroke,
            ),
            line(&[(0.58, 0.13), (0.58, 0.32), (0.77, 0.32)]),
        ],
        Icon::Drive => vec![
            outline(boxed(0.12, 0.3, 0.88, 0.7), r(0.08)),
            Shape::circle_filled(p(0.72, 0.5), r(0.05), color),
            line(&[(0.24, 0.5), (0.5, 0.5)]),
        ],
        Icon::Clock => vec![
            Shape::circle_stroke(p(0.5, 0.5), r(0.34), stroke),
            line(&[(0.5, 0.28), (0.5, 0.5), (0.66, 0.6)]),
        ],
        Icon::Link => vec![
            line(&[(0.3, 0.7), (0.7, 0.3)]),
            line(&[(0.42, 0.3), (0.7, 0.3), (0.7, 0.58)]),
        ],
        Icon::Open => vec![
            line(&[(0.46, 0.2), (0.2, 0.2), (0.2, 0.8), (0.8, 0.8), (0.8, 0.54)]),
            line(&[(0.44, 0.56), (0.8, 0.2)]),
            line(&[(0.58, 0.2), (0.8, 0.2), (0.8, 0.42)]),
        ],
        Icon::AppGrid => vec![
            outline(boxed(0.16, 0.16, 0.44, 0.44), r(0.06)),
            outline(boxed(0.56, 0.16, 0.84, 0.44), r(0.06)),
            outline(boxed(0.16, 0.56, 0.44, 0.84), r(0.06)),
            outline(boxed(0.56, 0.56, 0.84, 0.84), r(0.06)),
        ],
        Icon::Eye => {
            let upper: Vec<Pos2> = (0..=16)
                .map(|k| {
                    let x = 0.12 + 0.76 * k as f32 / 16.0;
                    let y = 0.5 - 0.26 * (PI * k as f32 / 16.0).sin();
                    p(x, y)
                })
                .collect();
            let lower: Vec<Pos2> = (0..=16)
                .map(|k| {
                    let x = 0.12 + 0.76 * k as f32 / 16.0;
                    let y = 0.5 + 0.26 * (PI * k as f32 / 16.0).sin();
                    p(x, y)
                })
                .collect();
            vec![
                Shape::line(upper, stroke),
                Shape::line(lower, stroke),
                Shape::circle_stroke(p(0.5, 0.5), r(0.11), stroke),
            ]
        }
        Icon::Copy => vec![
            outline(boxed(0.32, 0.32, 0.82, 0.84), r(0.06)),
            line(&[(0.2, 0.66), (0.2, 0.16), (0.64, 0.16)]),
        ],
        Icon::Cut => vec![
            Shape::circle_stroke(p(0.3, 0.72), r(0.11), stroke),
            Shape::circle_stroke(p(0.7, 0.72), r(0.11), stroke),
            line(&[(0.37, 0.63), (0.72, 0.16)]),
            line(&[(0.63, 0.63), (0.28, 0.16)]),
        ],
        Icon::Paste => vec![
            outline(boxed(0.2, 0.22, 0.8, 0.86), r(0.06)),
            Shape::rect_filled(boxed(0.36, 0.14, 0.64, 0.3), CornerRadius::same(r(0.04).round() as u8), color),
            line(&[(0.34, 0.52), (0.66, 0.52)]),
            line(&[(0.34, 0.68), (0.58, 0.68)]),
        ],
        Icon::Trash => vec![
            line(&[(0.16, 0.26), (0.84, 0.26)]),
            line(&[(0.4, 0.26), (0.42, 0.16), (0.58, 0.16), (0.6, 0.26)]),
            line(&[(0.24, 0.26), (0.3, 0.86), (0.7, 0.86), (0.76, 0.26)]),
            line(&[(0.43, 0.4), (0.44, 0.72)]),
            line(&[(0.57, 0.4), (0.56, 0.72)]),
        ],
        Icon::Info => vec![
            Shape::circle_stroke(p(0.5, 0.5), r(0.36), stroke),
            Shape::circle_filled(p(0.5, 0.32), r(0.045), color),
            line(&[(0.5, 0.45), (0.5, 0.7)]),
        ],
        Icon::Refresh => {
            let center = p(0.5, 0.5);
            let radius = r(0.3);
            let arc: Vec<Pos2> = (0..=20)
                .map(|k| {
                    let angle = -PI * 0.35 + k as f32 * (PI * 1.55) / 20.0;
                    pos2(center.x + radius * angle.cos(), center.y + radius * angle.sin())
                })
                .collect();
            vec![
                Shape::line(arc, stroke),
                line(&[(0.62, 0.17), (0.73, 0.27), (0.6, 0.35)]),
            ]
        }
        Icon::Search => vec![
            Shape::circle_stroke(p(0.43, 0.43), r(0.24), stroke),
            line(&[(0.6, 0.6), (0.82, 0.82)]),
        ],
        Icon::Undo => {
            let center = p(0.52, 0.56);
            let radius = r(0.26);
            let arc: Vec<Pos2> = (0..=16)
                .map(|k| {
                    let angle = -PI + k as f32 * (PI * 1.5) / 16.0;
                    pos2(center.x + radius * angle.cos(), center.y + radius * angle.sin())
                })
                .collect();
            vec![
                Shape::line(arc, stroke),
                line(&[(0.14, 0.42), (0.26, 0.58), (0.4, 0.44)]),
            ]
        }
        Icon::Archive => vec![
            outline(boxed(0.14, 0.2, 0.86, 0.38), r(0.04)),
            line(&[(0.2, 0.38), (0.2, 0.82), (0.8, 0.82), (0.8, 0.38)]),
            line(&[(0.42, 0.52), (0.58, 0.52)]),
        ],
        Icon::Download => vec![
            line(&[(0.5, 0.14), (0.5, 0.62)]),
            line(&[(0.3, 0.44), (0.5, 0.64), (0.7, 0.44)]),
            line(&[(0.18, 0.66), (0.18, 0.84), (0.82, 0.84), (0.82, 0.66)]),
        ],
        Icon::Phone => vec![
            outline(boxed(0.3, 0.12, 0.7, 0.88), r(0.08)),
            line(&[(0.44, 0.76), (0.56, 0.76)]),
        ],
        Icon::FolderPlus => vec![
            line(&[(0.1, 0.8), (0.1, 0.2), (0.4, 0.2), (0.48, 0.3), (0.9, 0.3), (0.9, 0.8), (0.1, 0.8)]),
            line(&[(0.5, 0.42), (0.5, 0.7)]),
            line(&[(0.36, 0.56), (0.64, 0.56)]),
        ],
        Icon::FilePlus => vec![
            line(&[(0.5, 0.88), (0.2, 0.88), (0.2, 0.12), (0.54, 0.12), (0.74, 0.32), (0.74, 0.5)]),
            line(&[(0.54, 0.13), (0.54, 0.32), (0.73, 0.32)]),
            line(&[(0.72, 0.6), (0.72, 0.9)]),
            line(&[(0.57, 0.75), (0.87, 0.75)]),
        ],
        Icon::Menu => vec![
            line(&[(0.2, 0.3), (0.8, 0.3)]),
            line(&[(0.2, 0.5), (0.8, 0.5)]),
            line(&[(0.2, 0.7), (0.8, 0.7)]),
        ],
        Icon::Note => vec![
            outline(boxed(0.22, 0.12, 0.78, 0.88), r(0.06)),
            line(&[(0.34, 0.34), (0.66, 0.34)]),
            line(&[(0.34, 0.5), (0.66, 0.5)]),
            line(&[(0.34, 0.66), (0.54, 0.66)]),
        ],
        Icon::Check => vec![line(&[(0.2, 0.52), (0.42, 0.74), (0.82, 0.28)])],
        Icon::Image => vec![
            outline(boxed(0.12, 0.2, 0.88, 0.8), r(0.07)),
            Shape::circle_filled(p(0.34, 0.38), r(0.06), color),
            line(&[(0.16, 0.74), (0.42, 0.5), (0.58, 0.64), (0.68, 0.56), (0.84, 0.72)]),
        ],
        Icon::Duplicate => vec![
            outline(boxed(0.3, 0.3, 0.84, 0.84), r(0.06)),
            line(&[(0.18, 0.66), (0.18, 0.16), (0.66, 0.16)]),
            line(&[(0.57, 0.44), (0.57, 0.7)]),
            line(&[(0.44, 0.57), (0.7, 0.57)]),
        ],
        Icon::Eject => vec![
            Shape::convex_polygon(vec![p(0.5, 0.2), p(0.82, 0.58), p(0.18, 0.58)], color, Stroke::NONE),
            Shape::rect_filled(boxed(0.18, 0.7, 0.82, 0.8), CornerRadius::same(r(0.03).round() as u8), color),
        ],
        Icon::Down => vec![
            line(&[(0.5, 0.18), (0.5, 0.82)]),
            line(&[(0.26, 0.58), (0.5, 0.82), (0.74, 0.58)]),
        ],
        // 面板外形 + 顶部分栏带：展开时顶带实心，收起时顶带空心，一眼看出状态。
        Icon::StripCollapse => vec![
            outline(boxed(0.16, 0.18, 0.84, 0.82), r(0.07)),
            Shape::rect_filled(boxed(0.16, 0.18, 0.84, 0.4), CornerRadius::same(r(0.07).round() as u8), soft),
            line(&[(0.16, 0.4), (0.84, 0.4)]),
        ],
        Icon::StripExpand => vec![
            outline(boxed(0.16, 0.18, 0.84, 0.82), r(0.07)),
            line(&[(0.16, 0.34), (0.84, 0.34)]),
            line(&[(0.34, 0.56), (0.5, 0.72), (0.66, 0.56)]),
        ],
    }
}

pub fn paint(painter: &eframe::egui::Painter, rect: Rect, icon: Icon, color: Color32) {
    painter.extend(shapes(icon, rect, color));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_draws_inside_its_box() {
        let rect = Rect::from_min_size(pos2(10.0, 20.0), eframe::egui::vec2(18.0, 18.0));
        for icon in ALL {
            let shapes = shapes(*icon, rect, Color32::WHITE);
            assert!(!shapes.is_empty(), "{icon:?} draws nothing");
            for shape in &shapes {
                let bounds = shape.visual_bounding_rect();
                assert!(rect.expand(1.5).contains_rect(bounds), "{icon:?} spills out: {bounds:?}");
            }
        }
    }

    #[test]
    fn icons_follow_a_wide_box_by_centering() {
        let wide = Rect::from_min_size(pos2(0.0, 0.0), eframe::egui::vec2(60.0, 20.0));
        let bounds = shapes(Icon::SinglePane, wide, Color32::WHITE)[0].visual_bounding_rect();
        assert!((bounds.center().x - 30.0).abs() < 1.0);
    }
}
