use super::*;
use crate::icons::{self, Icon};

pub fn group(page: usize) -> &'static str {
    match page {
        0 | 3 | 4 => "Planner",
        1 | 9 | TASKBAR => "System",
        5 | 6 => "Library",
        _ => NAMES[page],
    }
}

fn visible_groups(pages: Vec<usize>) -> Vec<usize> {
    let mut result = Vec::new();
    for page in pages {
        if !result.iter().any(|&p| group(p) == group(page)) {
            result.push(page);
        }
    }
    result
}

#[test]
fn first_visible_feature_selects_group_position() {
    assert_eq!(
        visible_groups(vec![HOME, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9]),
        [HOME, 0, 1, 2, 5, 7, 8]
    );
    assert_eq!(visible_groups(vec![4, 9, HOME, 3, 6, 1]), [4, 9, HOME, 6]);
    assert_eq!(visible_groups(vec![HOME]), [HOME]);
}

impl App {
    pub fn groups(&self) -> Vec<usize> {
        visible_groups(self.pages())
    }

    pub fn open_settings(&mut self, ctx: &Context) {
        self.set_open(ctx, false);
        self.request_settings = true;
    }

    pub fn group_navigation(&mut self, ui: &mut Ui) {
        let pages: Vec<_> = self
            .pages()
            .into_iter()
            .filter(|&n| group(n) == group(self.page))
            .collect();
        if pages.len() < 2 {
            return;
        }
        let widths: Vec<f32> = pages
            .iter()
            .map(|&n| {
                ui.ctx()
                    .fonts_mut(|f| f.layout_no_wrap(NAMES[n].into(), semi(13.), TEXT).size().x)
                    .ceil()
                    + 24.
            })
            .collect();
        let total: f32 = widths.iter().sum::<f32>() + 4.;
        let (rect, _) = ui.allocate_exact_size(vec2(total, 28.), Sense::hover());
        let p = ui.painter().clone();
        let selected = pages
            .iter()
            .position(|&page| page == self.page)
            .unwrap_or(0);
        let id = ui.id().with(("section", group(self.page)));
        let position = spring::track(ui.ctx(), id.with("x"), widths[..selected].iter().sum());
        let width = spring::track(ui.ctx(), id.with("width"), widths[selected]);
        p.rect_filled(
            Rect::from_min_size(rect.min + vec2(position + 2., 2.), vec2(width, 24.)),
            12,
            FIELD,
        );
        let mut x = rect.left() + 2.;
        for (i, &n) in pages.iter().enumerate() {
            let active = n == self.page;
            let text = NAMES[n];
            let tab = Rect::from_min_size(pos2(x, rect.top() + 2.), vec2(widths[i], 24.));
            x += widths[i];
            let r = ui
                .interact(tab, ui.id().with(("group-tab", text)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            r.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, active, text));
            let hover = tween(ui.ctx(), r.id.with("hover"), r.hovered() && !active, 0.12);
            if hover > 0.01 {
                p.rect_filled(tab, 12, Color32::from_white_alpha((hover * 16.) as u8));
            }
            p.text(
                tab.center(),
                Align2::CENTER_CENTER,
                text,
                semi(13.),
                if active || hover > 0.2 { TEXT } else { TEXT_2 },
            );
            if r.has_focus() {
                p.rect_stroke(tab, 5, Stroke::new(2_f32, ACCENT), StrokeKind::Inside);
            }
            if widgets::fired(&r) && !active {
                let current = pages.iter().position(|&p| p == self.page);
                let next = pages.iter().position(|&p| p == n);
                self.go(ui.ctx(), n, if next > current { 1. } else { -1. });
            }
        }
        ui.add_space(3.);
    }

    pub fn navigation(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let pages = self.groups();
        let index = pages
            .iter()
            .position(|&n| group(n) == group(self.page))
            .unwrap_or(0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.;
            let width = ui.available_width();
            let stride = ((width - 216.) / pages.len() as f32).clamp(26., 35.);
            let side = (width - stride * pages.len() as f32 - 6.) * 0.5;
            let (title, _) = ui.allocate_exact_size(vec2(side - 4., 34.), Sense::hover());
            ui.painter().text(
                title.left_center() + vec2(3., 0.),
                Align2::LEFT_CENTER,
                group(self.page),
                semi(16.),
                TEXT,
            );
            let (bar, _) = ui.allocate_exact_size(vec2(width - side * 2., 34.), Sense::hover());
            let p = ui.painter().clone();
            let x = spring::track(&ctx, Id::new("nav-highlight"), index as f32);
            let center = |i: f32| bar.left_center() + vec2(3. + (i + 0.5) * stride, 0.);
            let stretch = (index as f32 - x).abs().min(1.);
            p.rect_filled(
                Rect::from_center_size(center(x) + vec2(0., 13.), vec2(5. + stretch * 17., 3.)),
                2,
                TEXT,
            );
            for (i, &page) in pages.iter().enumerate() {
                let c = center(i as f32);
                let rect = Rect::from_center_size(c, vec2(stride, 30.));
                let label = group(page);
                let button = ui
                    .interact(rect, ui.id().with(("nav", label)), Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text(label);
                button.widget_info(|| {
                    WidgetInfo::selected(WidgetType::Button, true, i == index, label)
                });
                let icon = match label {
                    "System" => Icon::Sliders,
                    "Planner" => Icon::Calendar,
                    "Library" => Icon::Folder,
                    _ => page_icon(page),
                };
                let hover = tween(&ctx, button.id, button.hovered(), 0.12);
                let pressed = spring::track(
                    &ctx,
                    button.id.with("press"),
                    if button.is_pointer_button_down_on() {
                        1.
                    } else {
                        0.
                    },
                );
                let proximity = (1. - (i as f32 - x).abs()).max(0.);
                icons::draw(
                    &p,
                    icon,
                    c - vec2(0., hover * 2. + proximity),
                    19. + hover * 3. + proximity * 2. - pressed * 4.,
                    if (i as f32 - x).abs() < 0.5 || (button.hovered() && hover > 0.2) {
                        TEXT
                    } else {
                        TEXT_2
                    },
                );
                if button.has_focus() {
                    p.rect_stroke(rect, 6, Stroke::new(2_f32, ACCENT), StrokeKind::Inside);
                }
                if widgets::fired(&button) && i != index {
                    self.go(&ctx, page, if i > index { 1. } else { -1. });
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::fired(
                    &widgets::icon_button(ui, Icon::Power, "Power menu", 30.)
                        .on_hover_text("Power menu"),
                ) {
                    self.set_open(&ctx, false);
                    self.power = power::Menu::Choose;
                    ctx.send_viewport_cmd(ViewportCommand::Focus);
                    return;
                }
                if widgets::fired(
                    &widgets::icon_button(ui, Icon::Gear, "Settings", 30.)
                        .on_hover_text("Settings"),
                ) {
                    self.open_settings(&ctx);
                }
                let btn = widgets::icon_button_state(
                    ui,
                    if self.picker {
                        Icon::ChevronUp
                    } else {
                        Icon::ChevronDown
                    },
                    "System tray",
                    30.,
                    self.picker,
                )
                .on_hover_text("System tray");
                if widgets::fired(&btn) {
                    self.picker = !self.picker;
                    if self.picker {
                        self.tray.refresh(&ctx);
                    }
                    ctx.request_repaint();
                }
                if self.tray.show(&ctx, &btn, &mut self.picker, self.h) {
                    self.open_settings(&ctx);
                }
            });
        });
    }

    pub fn compact_ui(&self, ui: &Ui, r: Rect) {
        let p = ui.painter();
        let y = r.center().y;
        let music = self.compact_music();
        let timer = self.compact_timer();
        if music {
            let animated = self.motion && self.state["musicMotion"] != false;
            let time = ui.input(|i| i.time);
            if animated {
                ui.ctx().request_repaint_after(Duration::from_millis(50));
            }
            let side = if timer && animated {
                23. + (time * 4.8).sin() as f32
            } else {
                24.
            };
            let art = Rect::from_center_size(pos2(r.left() + 42., y), Vec2::splat(side));
            if let Some(tex) = self.cover.as_ref().filter(|_| !self.expanding_cover()) {
                Image::new(tex).corner_radius(7).paint_at(ui, art);
                p.rect_stroke(
                    art,
                    CornerRadius::same(7),
                    Stroke::new(0.6_f32, Color32::from_white_alpha(40)),
                    StrokeKind::Inside,
                );
            } else if self.cover.is_none() {
                p.rect_filled(art, CornerRadius::same(7), CARD_HI);
                icons::draw(p, Icon::Music, art.center(), 13., TEXT);
            }
            if !timer {
                for (i, h) in [7., 14., 19., 10., 15., 6.].into_iter().enumerate() {
                    let h = if animated {
                        let phase = time * (5.4 + i as f64 * 0.42) + i as f64 * 1.7;
                        5. + (h * 0.5 + 5.) * (0.5 + 0.5 * phase.sin() as f32)
                    } else {
                        h
                    };
                    p.rect_filled(
                        Rect::from_center_size(
                            pos2(r.right() - 60. + 5. * i as f32, y),
                            vec2(3., h),
                        ),
                        CornerRadius::same(2),
                        ACCENT,
                    );
                }
            }
        }
        if timer {
            let text = clock(self.remaining());
            let galley = ui
                .ctx()
                .fonts_mut(|f| f.layout_no_wrap(text.clone(), semi(15.), ACCENT));
            p.galley(
                pos2(r.right() - 28. - galley.size().x, y - galley.size().y * 0.5),
                galley,
                ACCENT,
            );
        }
        self.compact_text(ui, r);
    }

    fn compact_text(&self, ui: &Ui, r: Rect) {
        let ctx = ui.ctx();
        let p = ui.painter();
        let y = r.center().y;
        if !self.compact_music() && !self.compact_timer() {
            let local = Local::now();
            let time = self.state["idleClock"] != false;
            let day = self.state["idleDate"] != false;
            if !time && !day {
                return;
            }
            let date = local.format("%a, %d %b").to_string();
            if time {
                p.text(
                    if day {
                        pos2(r.left() + 30., y)
                    } else {
                        r.center()
                    },
                    if day {
                        Align2::LEFT_CENTER
                    } else {
                        Align2::CENTER_CENTER
                    },
                    local.format("%H:%M"),
                    semi(14.),
                    TEXT,
                );
            }
            if day {
                p.text(
                    if time {
                        pos2(r.right() - 30., y)
                    } else {
                        r.center()
                    },
                    if time {
                        Align2::RIGHT_CENTER
                    } else {
                        Align2::CENTER_CENTER
                    },
                    date,
                    regular(13.),
                    TEXT_2,
                );
            }
            ctx.request_repaint_after(Duration::from_millis(
                60_000 - local.timestamp_millis().rem_euclid(60_000) as u64,
            ));
            return;
        }
        if self.compact_music() {
            let max = r.width() - if self.compact_timer() { 156. } else { 134. };
            let galley = widgets::fitted(p, &self.track.title, semi(13.), TEXT, max);
            p.galley(
                pos2(
                    r.left() + 64. + (max - galley.size().x) * 0.5,
                    y - galley.size().y * 0.5,
                ),
                galley,
                TEXT,
            );
        } else if self.compact_timer() {
            let x = r.left() + 40.;
            let c = pos2(x, y);
            let phase = self.state["phase"].as_u64().unwrap_or(0) as usize;
            let fraction = self.remaining() as f32
                / (self.state["durations"][phase].as_f64().unwrap_or(25.) as f32 * 60.);
            p.circle_stroke(c, 8., Stroke::new(2_f32, TRACK));
            p.add(Shape::line(
                (0..=40)
                    .map(|i| {
                        c + Vec2::angled(std::f32::consts::TAU * (i as f32 / 40. * fraction - 0.25))
                            * 8.
                    })
                    .collect(),
                Stroke::new(2_f32, ACCENT),
            ));
            p.text(
                c + vec2(16., 0.),
                Align2::LEFT_CENTER,
                if self.state["paused"] == true {
                    "Paused"
                } else if phase == 0 {
                    "Deep Work"
                } else {
                    "Break"
                },
                semi(13.5),
                TEXT,
            );
        }
    }
}
