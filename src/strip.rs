use super::*;
use crate::icons::{self, Icon};

const SHORT: [&str; NAMES.len()] = [
    "Calendar",
    "Control",
    "Media",
    "Tasks",
    "Focus",
    "Shelf",
    "Clipboard",
    "Translate",
    "Weather",
    "System",
    "Settings",
    "Home",
];

impl App {
    pub fn navigation(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let pages = self.pages();
        let index = pages.iter().position(|&n| n == self.page).unwrap_or(0);
        let mut count = pages.len().min(6);
        let (tabs, labels, selected_idx) = loop {
            let first = index.saturating_sub(count / 2).min(pages.len() - count);
            let tabs = &pages[first..first + count];
            let labels: Vec<_> = tabs.iter().map(|&n| SHORT[n]).collect();
            if count == 1 || widgets::segmented_width(&ctx, &labels) <= ui.available_width() - 108.
            {
                break (tabs, labels, index - first);
            }
            count -= 1;
        };
        let mut selected = selected_idx;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.;
            if let Some(i) = widgets::segmented(ui, "nav-tabs", &labels, &mut selected) {
                let dir = if i > selected_idx { 1. } else { -1. };
                self.go(&ctx, tabs[i], dir);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let btn =
                    widgets::icon_button_state(ui, Icon::Ellipsis, "All Pages", 30., self.picker)
                        .on_hover_text("All Pages");
                if widgets::fired(&btn) {
                    self.picker = !self.picker;
                    ctx.request_repaint();
                }
                for (icon, label, dir) in [
                    (Icon::ChevronRight, "Next page (Alt + Right)", 1),
                    (Icon::ChevronLeft, "Previous page (Alt + Left)", -1),
                ] {
                    if widgets::fired(
                        &widgets::icon_button(ui, icon, label, 30.).on_hover_text(label),
                    ) {
                        self.step(&ctx, dir);
                    }
                }
            });
        });
    }

    pub fn picker_ui(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        theme::large_title(ui, "All Pages");
        let pages = self.pages();
        let mut chosen = None;
        ScrollArea::vertical()
            .id_salt("picker-scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.columns(2, |columns| {
                    for (idx, &n) in pages.iter().enumerate() {
                        let ui = &mut columns[idx % 2];
                        let selected = n == self.page;
                        let width = ui.available_width();
                        let (rect, resp) = ui.allocate_exact_size(vec2(width, 36.), Sense::click());
                        let key = resp.has_focus()
                            && ui.input(|i| i.key_pressed(Key::Space) || i.key_pressed(Key::Enter));
                        let clicked = widgets::fired(&resp);
                        if resp.clicked() && !key {
                            resp.surrender_focus();
                        }
                        let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                        let p = ui.painter().clone();
                        p.rect_filled(rect, 10, CARD);
                        let hover = tween(&ctx, resp.id.with("hover"), resp.hovered(), 0.1);
                        if hover > 0.01 {
                            p.rect_filled(
                                rect.shrink2(vec2(4., 1.)),
                                CornerRadius::same(8),
                                Color32::from_white_alpha((hover * 18.) as u8),
                            );
                        }
                        if resp.has_focus() {
                            p.rect_stroke(
                                rect.shrink2(vec2(4., 1.)),
                                CornerRadius::same(8),
                                Stroke::new(2_f32, ACCENT),
                                StrokeKind::Inside,
                            );
                        }
                        paint_tile(
                            &p,
                            Rect::from_center_size(
                                pos2(rect.left() + 24., rect.center().y),
                                Vec2::splat(25.),
                            ),
                            page_icon(n),
                            page_color(n),
                        );
                        let color = if selected {
                            TEXT
                        } else {
                            Color32::from_rgb(230, 230, 235)
                        };
                        let galley = ctx.fonts_mut(|f| {
                            f.layout_no_wrap(
                                NAMES[n].to_owned(),
                                if selected { semi(14.) } else { regular(14.) },
                                color,
                            )
                        });
                        p.galley(
                            pos2(rect.left() + 46., rect.center().y - galley.size().y * 0.5),
                            galley,
                            color,
                        );
                        if selected {
                            icons::draw(
                                &p,
                                Icon::Check,
                                pos2(rect.right() - 20., rect.center().y),
                                14.,
                                ACCENT,
                            );
                        }
                        let name = NAMES[n].to_owned();
                        resp.widget_info(|| {
                            WidgetInfo::selected(WidgetType::Button, true, selected, &name)
                        });
                        if clicked || key {
                            chosen = Some(n);
                        }
                    }
                });
            });
        if let Some(n) = chosen {
            let current = pages.iter().position(|&p| p == self.page);
            let target = pages.iter().position(|&p| p == n);
            let dir = if target > current { 1. } else { -1. };
            self.go(&ctx, n, dir);
        }
    }

    pub fn current_line(&self) -> Option<usize> {
        if !self.show_lyrics || !self.track.playing {
            return None;
        }
        let pos = self.track.position * 1000 + self.last_pos.elapsed().as_millis() as i64;
        self.lyric_lines
            .iter()
            .rposition(|(time, _)| *time >= 0 && *time <= pos)
    }

    pub fn compact_ui(&self, ui: &Ui, r: Rect, lyric: Option<usize>) {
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
            if let Some(tex) = &self.cover {
                Image::new(tex).corner_radius(7).paint_at(ui, art);
                p.rect_stroke(
                    art,
                    CornerRadius::same(7),
                    Stroke::new(0.6_f32, Color32::from_white_alpha(40)),
                    StrokeKind::Inside,
                );
            } else {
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
        self.compact_text(ui, r, lyric);
    }

    pub fn compact_text(&self, ui: &Ui, r: Rect, lyric: Option<usize>) {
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
        if let Some(i) = lyric {
            let text = &self.lyric_lines[i].1;
            let max = if self.compact_timer() {
                r.width() - 156.
            } else {
                r.width() - 136.
            };
            let mut job = text::LayoutJob::simple_singleline(text.clone(), regular(13.5), TEXT);
            job.wrap.max_width = max.max(10.);
            job.wrap.max_rows = 1;
            job.wrap.overflow_character = Some('…');
            let galley = p.layout_job(job);
            p.galley(
                pos2(
                    r.left() + 64. + (max - galley.size().x) * 0.5,
                    y - galley.size().y * 0.5,
                ),
                galley,
                TEXT,
            );
            ctx.request_repaint_after(Duration::from_millis(300));
        } else if self.compact_timer() {
            let x = r.left() + if self.compact_music() { 80. } else { 40. };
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
