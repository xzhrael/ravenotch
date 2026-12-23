use egui::{pos2, Color32, Painter, Pos2, Shape, Stroke};

#[derive(Clone, Copy)]
pub enum Icon {
    ChevronLeft,
    ChevronRight,
    ChevronUp,
    ChevronDown,
    Play,
    Pause,
    Previous,
    Next,
    Close,
    Check,
    Search,
    Speaker,
    Sun,
    Wifi,
    Bluetooth,
    Power,
    SignOut,
    Gear,
    Music,
    Timer,
    Folder,
    Doc,
    Calendar,
    List,
    Globe,
    CloudSun,
    Activity,
    Swap,
    Trash,
    Copy,
    Clock,
    Info,
    Lock,
    CheckCircle,
    Sliders,
    Home,
    Mic,
    MicOff,
    Reset,
    Monitor,
    Keyboard,
    Pencil,
    SpeakerSlash,
    Drop,
    Link,
}

/// Draws a glyph in the style of filled system icons: rounded line caps, simple silhouettes.
pub fn draw(p: &Painter, icon: Icon, center: Pos2, size: f32, color: Color32) {
    let at = |x: f32, y: f32| pos2(center.x + x * size, center.y + y * size);
    let s = |k: f32| k * size;
    let line = |a: Pos2, b: Pos2, width: f32| {
        p.line_segment([a, b], Stroke::new(width, color));
        p.circle_filled(a, width * 0.5, color);
        p.circle_filled(b, width * 0.5, color);
    };
    let poly = |points: &[Pos2], width: f32| {
        for pair in points.windows(2) {
            p.line_segment([pair[0], pair[1]], Stroke::new(width, color));
        }
        for point in points {
            p.circle_filled(*point, width * 0.5, color);
        }
    };
    let arc = |cx: f32, cy: f32, rx: f32, ry: f32, from: f32, to: f32, width: f32| {
        let n = 20;
        let points: Vec<Pos2> = (0..=n)
            .map(|i| {
                let a = from + (to - from) * i as f32 / n as f32;
                at(cx + rx * a.cos(), cy + ry * a.sin())
            })
            .collect();
        poly(&points, width);
    };
    let triangle = |points: Vec<Pos2>| {
        p.add(Shape::convex_polygon(points, color, Stroke::NONE));
    };
    let stroke = s(0.105);
    let thin = s(0.085);
    match icon {
        Icon::ChevronLeft => poly(&[at(0.15, -0.3), at(-0.15, 0.), at(0.15, 0.3)], stroke),
        Icon::ChevronRight => poly(&[at(-0.15, -0.3), at(0.15, 0.), at(-0.15, 0.3)], stroke),
        Icon::ChevronUp => poly(&[at(-0.3, 0.15), at(0., -0.15), at(0.3, 0.15)], stroke),
        Icon::ChevronDown => poly(&[at(-0.3, -0.15), at(0., 0.15), at(0.3, -0.15)], stroke),
        Icon::Play => triangle(vec![at(-0.24, -0.34), at(0.36, 0.), at(-0.24, 0.34)]),
        Icon::Pause => {
            for x in [-0.17, 0.17] {
                p.rect_filled(
                    egui::Rect::from_center_size(at(x, 0.), egui::vec2(s(0.17), s(0.66))),
                    s(0.06),
                    color,
                );
            }
        }
        Icon::Previous => {
            p.rect_filled(
                egui::Rect::from_center_size(at(-0.34, 0.), egui::vec2(s(0.12), s(0.62))),
                s(0.05),
                color,
            );
            triangle(vec![at(0.32, -0.33), at(-0.16, 0.), at(0.32, 0.33)]);
        }
        Icon::Next => {
            triangle(vec![at(-0.32, -0.33), at(0.16, 0.), at(-0.32, 0.33)]);
            p.rect_filled(
                egui::Rect::from_center_size(at(0.34, 0.), egui::vec2(s(0.12), s(0.62))),
                s(0.05),
                color,
            );
        }
        Icon::Close => {
            line(at(-0.26, -0.26), at(0.26, 0.26), stroke);
            line(at(0.26, -0.26), at(-0.26, 0.26), stroke);
        }
        Icon::Check => poly(&[at(-0.32, 0.02), at(-0.1, 0.24), at(0.34, -0.25)], s(0.13)),
        Icon::Search => {
            p.circle_stroke(at(-0.08, -0.08), s(0.23), Stroke::new(stroke, color));
            line(at(0.09, 0.09), at(0.34, 0.34), stroke);
        }
        Icon::Speaker => {
            triangle(vec![
                at(-0.36, -0.13),
                at(-0.2, -0.13),
                at(-0.02, -0.3),
                at(-0.02, 0.3),
                at(-0.2, 0.13),
                at(-0.36, 0.13),
            ]);
            arc(-0.02, 0., 0.28, 0.28, -0.85, 0.85, thin);
            arc(-0.02, 0., 0.46, 0.46, -0.8, 0.8, thin);
        }
        Icon::Sun => {
            p.circle_filled(at(0., 0.), s(0.17), color);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8.;
                line(
                    at(0.29 * a.cos(), 0.29 * a.sin()),
                    at(0.42 * a.cos(), 0.42 * a.sin()),
                    s(0.095),
                );
            }
        }
        Icon::Wifi => {
            for r in [0.22, 0.44, 0.66] {
                arc(0., 0.34, r, r, -2.356, -0.785, stroke);
            }
            p.circle_filled(at(0., 0.32), s(0.075), color);
        }
        Icon::Bluetooth => poly(
            &[
                at(-0.26, -0.2),
                at(0.26, 0.22),
                at(0., 0.46),
                at(0., -0.46),
                at(0.26, -0.22),
                at(-0.26, 0.2),
            ],
            stroke,
        ),
        Icon::SignOut => {
            poly(
                &[
                    at(0., -0.39),
                    at(-0.36, -0.39),
                    at(-0.36, 0.39),
                    at(0., 0.39),
                ],
                thin,
            );
            line(at(-0.1, 0.), at(0.41, 0.), stroke);
            poly(&[at(0.22, -0.19), at(0.41, 0.), at(0.22, 0.19)], stroke);
        }
        Icon::Power => {
            arc(0., 0.04, 0.32, 0.32, -0.96, 4.1, stroke);
            line(at(0., -0.42), at(0., -0.04), stroke);
        }
        Icon::Gear => {
            p.circle_stroke(at(0., 0.), s(0.27), Stroke::new(stroke, color));
            p.circle_filled(at(0., 0.), s(0.1), color);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8. + 0.39;
                line(
                    at(0.33 * a.cos(), 0.33 * a.sin()),
                    at(0.45 * a.cos(), 0.45 * a.sin()),
                    s(0.12),
                );
            }
        }
        Icon::Music => {
            for (x, y) in [(-0.18, 0.31), (0.28, 0.24)] {
                p.circle_filled(at(x, y), s(0.135), color);
                line(at(x, y), at(x, y - 0.62), s(0.095));
            }
            line(at(-0.18, -0.31), at(0.28, -0.38), s(0.12));
        }
        Icon::Timer => {
            p.circle_stroke(at(0., 0.04), s(0.36), Stroke::new(stroke, color));
            line(at(0., -0.46), at(0., -0.36), stroke);
            line(at(-0.12, -0.45), at(0.12, -0.45), stroke);
            line(at(0., 0.04), at(0.14, -0.13), stroke);
        }
        Icon::Folder => {
            p.rect_filled(
                egui::Rect::from_min_max(at(-0.38, -0.26), at(-0.02, -0.1)),
                s(0.06),
                color,
            );
            p.rect_filled(
                egui::Rect::from_min_max(at(-0.38, -0.17), at(0.38, 0.3)),
                s(0.09),
                color,
            );
        }
        Icon::Doc => {
            p.rect_stroke(
                egui::Rect::from_center_size(at(0., 0.), egui::vec2(s(0.56), s(0.72))),
                s(0.09),
                Stroke::new(stroke, color),
                egui::StrokeKind::Inside,
            );
            for y in [-0.12, 0.02, 0.16] {
                line(at(-0.14, y), at(0.14, y), thin);
            }
        }
        Icon::Calendar => {
            p.rect_stroke(
                egui::Rect::from_center_size(at(0., 0.07), egui::vec2(s(0.68), s(0.62))),
                s(0.11),
                Stroke::new(stroke, color),
                egui::StrokeKind::Inside,
            );
            line(at(-0.34, -0.1), at(0.34, -0.1), stroke);
            line(at(-0.17, -0.43), at(-0.17, -0.23), stroke);
            line(at(0.17, -0.43), at(0.17, -0.23), stroke);
            for x in [-0.15, 0.15] {
                p.circle_filled(at(x, 0.17), s(0.06), color);
            }
        }
        Icon::List => {
            for y in [-0.26, 0., 0.26] {
                p.circle_filled(at(-0.3, y), s(0.07), color);
                line(at(-0.14, y), at(0.34, y), stroke);
            }
        }
        Icon::Globe => {
            p.circle_stroke(at(0., 0.), s(0.38), Stroke::new(stroke, color));
            arc(
                0.,
                0.,
                0.38,
                0.38,
                -std::f32::consts::FRAC_PI_2,
                std::f32::consts::FRAC_PI_2,
                thin,
            );
            arc(
                0.,
                0.,
                0.38,
                0.38,
                std::f32::consts::FRAC_PI_2,
                3. * std::f32::consts::FRAC_PI_2,
                thin,
            );
            arc(0., 0., 0.17, 0.38, 0., std::f32::consts::TAU, thin);
            line(at(-0.38, 0.), at(0.38, 0.), thin);
        }
        Icon::CloudSun => {
            p.circle_filled(at(-0.2, -0.17), s(0.14), color);
            p.circle_filled(at(-0.12, 0.06), s(0.17), color);
            p.circle_filled(at(0.09, -0.02), s(0.21), color);
            p.circle_filled(at(0.25, 0.11), s(0.14), color);
            p.rect_filled(
                egui::Rect::from_min_max(at(-0.16, 0.08), at(0.26, 0.26)),
                s(0.08),
                color,
            );
        }
        Icon::Activity => poly(
            &[
                at(-0.42, 0.08),
                at(-0.22, 0.08),
                at(-0.09, -0.27),
                at(0.07, 0.33),
                at(0.19, -0.1),
                at(0.29, 0.08),
                at(0.42, 0.08),
            ],
            stroke,
        ),
        Icon::Swap => {
            line(at(-0.34, -0.17), at(0.32, -0.17), stroke);
            poly(&[at(0.15, -0.32), at(0.32, -0.17), at(0.15, -0.02)], stroke);
            line(at(-0.32, 0.17), at(0.34, 0.17), stroke);
            poly(&[at(-0.15, 0.02), at(-0.32, 0.17), at(-0.15, 0.32)], stroke);
        }
        Icon::Trash => {
            line(at(-0.34, -0.26), at(0.34, -0.26), stroke);
            poly(
                &[
                    at(-0.15, -0.26),
                    at(-0.15, -0.36),
                    at(0.15, -0.36),
                    at(0.15, -0.26),
                ],
                thin,
            );
            poly(
                &[
                    at(-0.25, -0.26),
                    at(-0.19, 0.38),
                    at(0.19, 0.38),
                    at(0.25, -0.26),
                ],
                stroke,
            );
            line(at(-0.07, -0.08), at(-0.07, 0.24), thin);
            line(at(0.07, -0.08), at(0.07, 0.24), thin);
        }
        Icon::Copy => {
            p.rect_stroke(
                egui::Rect::from_center_size(at(-0.1, -0.1), egui::vec2(s(0.46), s(0.56))),
                s(0.08),
                Stroke::new(stroke, color),
                egui::StrokeKind::Inside,
            );
            p.rect_stroke(
                egui::Rect::from_center_size(at(0.1, 0.1), egui::vec2(s(0.46), s(0.56))),
                s(0.08),
                Stroke::new(stroke, color),
                egui::StrokeKind::Inside,
            );
        }
        Icon::Clock => {
            p.circle_stroke(at(0., 0.), s(0.38), Stroke::new(stroke, color));
            poly(&[at(0., -0.2), at(0., 0.02), at(0.14, 0.12)], stroke);
        }
        Icon::Info => {
            p.circle_stroke(at(0., 0.), s(0.38), Stroke::new(stroke, color));
            p.circle_filled(at(0., -0.17), s(0.06), color);
            line(at(0., -0.02), at(0., 0.2), stroke);
        }
        Icon::Lock => {
            p.rect_filled(
                egui::Rect::from_center_size(at(0., 0.14), egui::vec2(s(0.56), s(0.44))),
                s(0.09),
                color,
            );
            arc(
                0.,
                -0.1,
                0.2,
                0.26,
                std::f32::consts::PI,
                2. * std::f32::consts::PI,
                stroke,
            );
            line(at(-0.2, -0.1), at(-0.2, 0.0), thin);
            line(at(0.2, -0.1), at(0.2, 0.0), thin);
        }
        Icon::CheckCircle => {
            p.circle_stroke(at(0., 0.), s(0.4), Stroke::new(thin, color));
            poly(&[at(-0.2, 0.02), at(-0.05, 0.16), at(0.22, -0.13)], s(0.11));
        }
        Icon::Sliders => {
            for (y, knob) in [(-0.27, 0.16), (0., -0.14), (0.27, 0.08)] {
                line(at(-0.36, y), at(0.36, y), s(0.09));
                p.circle_filled(at(knob, y), s(0.115), color);
            }
        }
        Icon::Mic | Icon::MicOff => {
            p.rect_stroke(
                egui::Rect::from_center_size(at(0., -0.13), egui::vec2(s(0.34), s(0.56))),
                s(0.17),
                Stroke::new(stroke, color),
                egui::StrokeKind::Inside,
            );
            arc(0., -0.04, 0.3, 0.3, 0., std::f32::consts::PI, thin);
            line(at(0., 0.26), at(0., 0.42), thin);
            if matches!(icon, Icon::MicOff) {
                line(at(-0.39, -0.39), at(0.39, 0.39), stroke);
            }
        }
        Icon::Home => {
            poly(&[at(-0.43, 0.), at(0., -0.4), at(0.43, 0.)], stroke);
            poly(
                &[
                    at(-0.31, -0.07),
                    at(-0.31, 0.36),
                    at(0.31, 0.36),
                    at(0.31, -0.07),
                ],
                stroke,
            );
            line(at(0., 0.1), at(0., 0.36), stroke);
        }
        Icon::Reset => {
            let end = 5.3_f32;
            arc(0., 0., 0.33, 0.33, 0.15, end, stroke);
            let e = pos2(0.33 * end.cos(), 0.33 * end.sin());
            let back = egui::vec2(end.sin(), -end.cos()) * 0.17;
            let side = egui::vec2(-end.cos(), -end.sin()) * 0.11;
            let tip = at(e.x, e.y);
            line(
                tip,
                at(e.x + back.x + side.x, e.y + back.y + side.y),
                stroke,
            );
            line(
                tip,
                at(e.x + back.x - side.x, e.y + back.y - side.y),
                stroke,
            );
        }
        Icon::Monitor => {
            p.rect_stroke(
                egui::Rect::from_center_size(at(0., -0.07), egui::vec2(s(0.76), s(0.56))),
                s(0.09),
                Stroke::new(stroke, color),
                egui::StrokeKind::Inside,
            );
            line(at(0., 0.21), at(0., 0.34), stroke);
            line(at(-0.23, 0.36), at(0.23, 0.36), stroke);
        }
        Icon::Keyboard => {
            p.rect_stroke(
                egui::Rect::from_center_size(at(0., 0.), egui::vec2(s(0.82), s(0.56))),
                s(0.09),
                Stroke::new(stroke, color),
                egui::StrokeKind::Inside,
            );
            for x in [-0.26, -0.09, 0.09, 0.26] {
                p.circle_filled(at(x, -0.1), s(0.04), color);
            }
            for x in [-0.2, -0.02, 0.17] {
                p.circle_filled(at(x, 0.03), s(0.04), color);
            }
            line(at(-0.13, 0.14), at(0.13, 0.14), thin);
        }
        Icon::Pencil => {
            line(at(-0.16, 0.22), at(0.2, -0.16), s(0.13));
            poly(
                &[
                    at(-0.34, 0.35),
                    at(-0.24, 0.13),
                    at(-0.11, 0.27),
                    at(-0.34, 0.35),
                ],
                thin,
            );
            line(at(0.12, -0.26), at(0.3, -0.08), thin);
        }
        Icon::SpeakerSlash => {
            triangle(vec![
                at(-0.36, -0.13),
                at(-0.2, -0.13),
                at(-0.02, -0.3),
                at(-0.02, 0.3),
                at(-0.2, 0.13),
                at(-0.36, 0.13),
            ]);
            line(at(-0.34, -0.36), at(0.36, 0.36), stroke);
        }
        Icon::Drop => {
            triangle(vec![at(0., -0.42), at(-0.22, 0.08), at(0.22, 0.08)]);
            p.circle_filled(at(0., 0.13), s(0.24), color);
        }
        Icon::Link => {
            p.circle_stroke(at(-0.17, 0.), s(0.2), Stroke::new(stroke * 0.95, color));
            p.circle_stroke(at(0.17, 0.), s(0.2), Stroke::new(stroke * 0.95, color));
        }
    }
}
