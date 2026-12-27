use super::*;
use icons::Icon;

fn caption(ui: &Ui, rect: Rect, icon: Icon, label: &str) {
    let p = ui.painter();
    icons::draw(p, icon, rect.left_center() + vec2(16., 0.), 18., TEXT_2);
    p.text(
        rect.left_center() + vec2(34., 0.),
        Align2::LEFT_CENTER,
        label,
        semi(13.),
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
        ui.painter().rect_filled(
            rect,
            RADIUS_CARD,
            Color32::from_white_alpha((glow * 14.) as u8),
        );
    }
    if r.has_focus() {
        ui.painter().rect_stroke(
            rect,
            RADIUS_CARD,
            Stroke::new(2_f32, ACCENT),
            StrokeKind::Inside,
        );
    }
    widgets::fired(&r)
}

impl App {
    pub fn expanding_cover(&self) -> bool {
        self.open
            && self.opacity < 1.
            && self.page == HOME
            && self.compact_music()
            && self.cover.is_some()
            && self.notice.is_empty()
            && self.key_ok
            && self.state["homeDashboard"] != false
            && self.state["homeMedia"] != false
            && self.pages().contains(&2)
    }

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
                    area.width() * 0.46
                },
                area.height(),
            ),
        );
        let mut jump = None;
        let p = ui.painter().clone();
        let playing = spring::track(
            ui.ctx(),
            ui.id().with("cover-size"),
            if self.track.playing { 1. } else { 0. },
        );
        let art =
            Rect::from_center_size(player.min + vec2(38., 38.), Vec2::splat(48. + playing * 8.));
        if let Some(tex) = &self.cover {
            if !self.expanding_cover() {
                Image::new(tex).corner_radius(8).paint_at(ui, art);
            }
        } else {
            icons::draw(&p, Icon::Music, art.center(), 35., TEXT_2);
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
                        TEXT,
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

        let left = player.right() + 14.;
        let width = area.right() - left;
        let row_height = area.height() / tiles.len().max(1) as f32;
        for (i, &page) in tiles.iter().enumerate() {
            let reveal = ((self.opacity - 0.36 - i as f32 * 0.09) / 0.36).clamp(0., 1.);
            let rect = Rect::from_min_size(
                pos2(
                    left,
                    area.top() + i as f32 * row_height - (1. - reveal) * 10.,
                ),
                vec2(width, row_height),
            );
            let mut row = ui.new_child(UiBuilder::new().id_salt(page).max_rect(rect));
            row.multiply_opacity(reveal);
            let ui = &mut row;
            let value = Rect::from_min_max(rect.min + vec2(103., 0.), rect.max);
            let mid = row_height * 0.5;
            if i > 0 {
                ui.painter().line_segment(
                    [rect.min + vec2(34., 0.), rect.right_top()],
                    Stroke::new(1_f32, Color32::from_white_alpha(32)),
                );
            }
            match page {
                8 => {
                    let (detail, title) = self.weather_summary(ui);
                    self.weather_symbol(ui.painter(), rect.left_center() + vec2(17., 0.), 30.);
                    let label = ui.painter().text(
                        rect.left_center() + vec2(36., 0.),
                        Align2::LEFT_CENTER,
                        title,
                        semi(15.),
                        TEXT,
                    );
                    let mut location = value;
                    location.min.x = location.min.x.max(label.right());
                    line(ui, location, mid, &detail, regular(13.), TEXT_2);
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
                        value,
                        mid - if next.is_some() { 8. } else { 0. },
                        next.and_then(|v| v["name"].as_str()).unwrap_or("No tasks"),
                        semi(14.),
                        TEXT,
                    );
                    line(
                        ui,
                        value,
                        mid + 9.,
                        next.and_then(|v| v["date"].as_str())
                            .filter(|s| !s.is_empty())
                            .unwrap_or(""),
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
                    line(ui, value, mid, &clock(rem), semi(18.), TEXT);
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
                        value.left_center() + vec2(10., -11.),
                        rect.right_center() + vec2(-10., 12.),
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
                        value,
                        mid,
                        &Local::now().format("%H:%M  %a, %d %b").to_string(),
                        semi(13.),
                        TEXT,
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
