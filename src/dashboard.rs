use super::*;
use icons::Icon;

fn caption(ui: &Ui, rect: Rect, icon: Icon, label: &str) {
    let p = ui.painter();
    icons::draw(p, icon, rect.min + vec2(19., 18.), 14., TEXT_2);
    p.text(
        rect.min + vec2(32., 18.),
        Align2::LEFT_CENTER,
        label,
        semi(12.),
        TEXT_2,
    );
}

fn line(ui: &Ui, rect: Rect, y: f32, text: &str, font: FontId, color: Color32) {
    let g = widgets::fitted(ui.painter(), text, font, color, rect.width() - 24.);
    ui.painter()
        .galley(rect.min + vec2(12., y - g.size().y * 0.5), g, color);
}

fn link(ui: &mut Ui, rect: Rect, label: &str) -> bool {
    let r = ui
        .interact(rect, ui.id().with(label), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    r.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, label));
    let glow = tween(ui.ctx(), r.id, r.hovered(), 0.12);
    if glow > 0. {
        ui.painter()
            .rect_filled(rect, 15, Color32::from_white_alpha((glow * 14.) as u8));
    }
    if r.has_focus() {
        ui.painter()
            .rect_stroke(rect, 15, Stroke::new(1.5_f32, TEXT), StrokeKind::Inside);
    }
    r.clicked()
}

impl App {
    pub fn dashboard(&mut self, ui: &mut Ui, pages: &[usize]) {
        let mut tiles = Vec::new();
        for (key, page) in [
            ("homeWeather", 8),
            ("homeTasks", 3),
            ("homeFocus", 4),
            ("homeNote", HOME),
        ] {
            if self.state[key] != false && pages.contains(&page) {
                tiles.push(page)
            }
        }
        if tiles.len() < 4 && pages.contains(&0) {
            tiles.push(0)
        }
        let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), 178.), Sense::hover());
        let player = Rect::from_min_size(
            area.min,
            vec2(
                if tiles.is_empty() {
                    area.width()
                } else {
                    area.width() * 0.42
                },
                area.height(),
            ),
        );
        let mut jump = None;
        let p = ui.painter().clone();
        p.rect_filled(player, 17, Color32::from_rgb(31, 29, 37));
        let art = Rect::from_min_size(player.min + vec2(13., 13.), Vec2::splat(51.));
        if let Some(tex) = &self.cover {
            Image::new(tex).corner_radius(11).paint_at(ui, art);
        } else {
            p.rect_filled(art, 11, TRACK);
            icons::draw(&p, Icon::Music, art.center(), 23., TEXT_2);
        }
        let text = Rect::from_min_max(player.min + vec2(63., 0.), player.max);
        let track = &self.track;
        let title = if track.title.is_empty() {
            "Nothing playing"
        } else {
            &track.title
        };
        line(
            ui,
            text,
            if track.artist.is_empty() { 38. } else { 29. },
            title,
            semi(15.),
            TEXT,
        );
        line(ui, text, 49., &track.artist, regular(13.), TEXT_2);
        if link(
            ui,
            Rect::from_min_size(player.min, vec2(player.width(), 69.)),
            "Open Media",
        ) {
            jump = Some(2);
        }
        let mut controls = ui.new_child(UiBuilder::new().max_rect(player.shrink(12.)));
        if track.duration > 0 {
            let elapsed = if track.playing {
                ui.ctx().request_repaint_after(Duration::from_secs(1));
                self.last_pos.elapsed().as_millis() as i64
            } else {
                0
            };
            let mut pos =
                ((track.position_ms + elapsed) as f32 / 1000.).clamp(0., track.duration as f32);
            controls.add_space(61.);
            let seek = controls
                .add_enabled_ui(track.controls[3], |ui| {
                    widgets::slider_tinted(
                        ui,
                        &mut pos,
                        0.,
                        track.duration as f32,
                        player.width() - 24.,
                        Color32::from_rgb(184, 161, 216),
                    )
                })
                .inner;
            if (seek.changed() && !seek.dragged()) || seek.drag_stopped() {
                let _ = self.player.send(media::Command::Seek(pos.round() as i64));
            }
            p.text(
                player.min + vec2(15., 105.),
                Align2::LEFT_CENTER,
                clock(pos as i64),
                regular(11.),
                TEXT_2,
            );
            p.text(
                player.right_top() + vec2(-15., 105.),
                Align2::RIGHT_CENTER,
                format!("-{}", clock(track.duration - pos as i64)),
                regular(11.),
                TEXT_2,
            );
        } else {
            if link(
                ui,
                Rect::from_center_size(player.center(), vec2(130., 28.)),
                "Media details",
            ) {
                jump = Some(2);
            }
            p.text(
                player.center(),
                Align2::CENTER_CENTER,
                "Open Media",
                regular(12.),
                TEXT_2,
            );
        }
        let buttons = Rect::from_center_size(player.center() + vec2(0., 55.), vec2(156., 48.));
        let mut row = ui.new_child(
            UiBuilder::new()
                .max_rect(buttons)
                .layout(Layout::left_to_right(Align::Center)),
        );
        row.spacing_mut().item_spacing.x = 12.;
        self.transport(&mut row);

        let left = player.right() + 8.;
        let width = area.right() - left;
        for (i, &page) in tiles.iter().enumerate() {
            let cols = if tiles.len() == 1 || (tiles.len() == 3 && i == 2) {
                1
            } else {
                2
            };
            let size = vec2(
                (width + 8.) / cols as f32 - 8.,
                if tiles.len() > 2 { 85. } else { 178. },
            );
            let rect = Rect::from_min_size(
                pos2(
                    left + (i % 2) as f32 * (size.x + 8.),
                    area.top() + (i / 2) as f32 * 93.,
                ),
                size,
            );
            p.rect_filled(rect, 16, CARD);
            match page {
                8 => {
                    let (detail, title) = self.weather_summary(ui);
                    caption(ui, rect, Icon::CloudSun, "Weather");
                    if title == "Weather" {
                        line(ui, rect, 53., &detail, semi(14.), TEXT);
                    } else {
                        line(
                            ui,
                            rect,
                            44.,
                            &title,
                            semi(if title.contains('°') { 23. } else { 14. }),
                            TEXT,
                        );
                        line(ui, rect, 67., &detail, regular(12.), TEXT_2);
                    }
                    if link(ui, rect, "Weather") {
                        jump = Some(8);
                    }
                }
                3 => {
                    let today = Local::now().date_naive().to_string();
                    let next = self.state["items"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .filter(|v| {
                            v["done"] != true
                                && (v["event"] != true || v["date"].as_str() >= Some(&today))
                        })
                        .min_by_key(|v| v["date"] != today);
                    caption(ui, rect, Icon::Calendar, "Up next");
                    line(
                        ui,
                        rect,
                        45.,
                        next.and_then(|v| v["name"].as_str()).unwrap_or("No tasks"),
                        semi(14.),
                        TEXT,
                    );
                    line(
                        ui,
                        rect,
                        66.,
                        next.and_then(|v| v["date"].as_str())
                            .filter(|s| !s.is_empty())
                            .unwrap_or("View tasks"),
                        regular(12.),
                        TEXT_2,
                    );
                    if link(ui, rect, "Tasks and events") {
                        jump = Some(
                            if next.is_some_and(|v| v["event"] == true) && pages.contains(&0) {
                                0
                            } else {
                                3
                            },
                        );
                    }
                }
                4 => {
                    let running = self.timer_active() && self.state["paused"] != true;
                    let rem = self.remaining();
                    caption(
                        ui,
                        rect,
                        Icon::Timer,
                        if self.state["phase"] == 0 {
                            "Focus"
                        } else {
                            "Break"
                        },
                    );
                    line(ui, rect, 44., &clock(rem), semi(21.), TEXT);
                    line(
                        ui,
                        rect,
                        67.,
                        &format!(
                            "{} completed",
                            self.state["completed"].as_u64().unwrap_or(0)
                        ),
                        regular(12.),
                        TEXT_2,
                    );
                    if link(
                        ui,
                        Rect::from_min_max(rect.min, rect.max - vec2(42., 0.)),
                        "Open Focus",
                    ) {
                        jump = Some(4);
                    }
                    if widgets::round_button_at(
                        ui,
                        Rect::from_center_size(
                            rect.right_center() - vec2(25., 0.),
                            Vec2::splat(30.),
                        ),
                        if running { Icon::Pause } else { Icon::Play },
                        if running {
                            "Pause timer"
                        } else {
                            "Start timer"
                        },
                        TRACK,
                        TEXT,
                    ) {
                        self.state["remaining"] = json!(rem);
                        self.state["paused"] = json!(running);
                        self.state["end"] = json!(if running { 0 } else { now() + rem });
                        self.timer_note.clear();
                    }
                }
                HOME => {
                    caption(ui, rect, Icon::Pencil, "Notes");
                    let mut note = self.state["note"].as_str().unwrap_or("").to_owned();
                    let mut edit = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(
                        rect.min + vec2(11., 34.),
                        rect.max - vec2(10., 4.),
                    )));
                    edit.set_clip_rect(edit.max_rect().intersect(ui.clip_rect()));
                    if edit
                        .add(
                            TextEdit::singleline(&mut note)
                                .font(regular(14.))
                                .text_color(TEXT)
                                .frame(false)
                                .hint_text(plain("Quick note", 14., TEXT_2))
                                .char_limit(500),
                        )
                        .changed()
                    {
                        self.state["note"] = json!(note);
                    }
                }
                _ => {
                    caption(ui, rect, Icon::Clock, "Today");
                    line(
                        ui,
                        rect,
                        44.,
                        &Local::now().format("%H:%M").to_string(),
                        semi(21.),
                        TEXT,
                    );
                    line(
                        ui,
                        rect,
                        67.,
                        &Local::now().format("%a, %d %b").to_string(),
                        regular(12.),
                        TEXT_2,
                    );
                    if link(ui, rect, "Calendar") {
                        jump = Some(0);
                    }
                }
            }
        }
        if let Some(page) = jump {
            self.go(ui.ctx(), page, 1.);
        }
    }
}
