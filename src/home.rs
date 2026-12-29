use super::*;
use crate::icons::Icon;

impl App {
    pub fn compact_music(&self) -> bool {
        self.track.playing && self.state["idleMedia"] != false
    }
    pub fn compact_timer(&self) -> bool {
        self.timer_active() && self.state["idleTimer"] != false
    }
    pub fn should_hide(&mut self, scale: f32) -> bool {
        if self.fullscreen && self.state["autoHide"] != false {
            self.last_hover = Instant::now();
            return true;
        }
        if self.state["idleHide"] != true
            || self.dragging_files
            || self.open
            || self.notifications.height().is_some()
            || self.usage.open
            || self.wallpaper.active
            || self.power.active()
            || (self.state["keepPlaying"] == true && (self.compact_music() || self.compact_timer()))
            || native::hovering(
                self.display().rect,
                self.compact_width,
                ((COMPACT_HEIGHT + if self.floating { 8. } else { 0. }) * scale).ceil() as i32,
                if self.state["edgeReveal"] != false {
                    (4. * scale).ceil() as i32
                } else {
                    0
                },
            )
        {
            self.last_hover = Instant::now();
            return false;
        }
        self.last_hover.elapsed()
            >= Duration::from_secs(self.state["idleSeconds"].as_u64().unwrap_or(5).clamp(2, 60))
    }
    pub fn motion_enabled(&self) -> bool {
        self.state["animations"] != false && native::motion()
    }
    pub fn appearance(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label(plain("Panel style", 14., TEXT));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let mut style = usize::from(self.state["floating"] == true);
                if let Some(i) = widgets::segmented(
                    ui,
                    "panel-style",
                    &["Attached notch", "Floating island"],
                    &mut style,
                ) {
                    self.state["floating"] = json!(i == 1);
                    ui.ctx().request_repaint();
                }
            });
        });
        self.material_controls(ui, "Notch and floating island", false);
        self.material_controls(ui, "Search bar", true);
        ui.add_space(6.);
        self.switches(ui, "Behavior", &[("animations", "Animation effects")]);
        if crate::pages::link_row(ui, Icon::Monitor, TRACK, "Windows visual effects") {
            native::launch("ms-settings:easeofaccess-visualeffects");
        }
    }
    fn material_controls(&mut self, ui: &mut Ui, label: &str, search: bool) {
        let (amount, blur) = if search {
            ("searchTransparency", "searchBlur")
        } else {
            ("notchTransparency", "notchBlur")
        };
        let value = backdrop::Material::read(&self.state, search).transparency as f32;
        self.background_controls(ui, label, amount, blur, value, backdrop::MAX);
    }
    pub(super) fn background_controls(
        &mut self,
        ui: &mut Ui,
        label: &str,
        amount: &str,
        blur: &str,
        mut value: f32,
        max: f32,
    ) {
        let mut on = if blur == "dockBlur" {
            self.state[blur] != false && value > 0.
        } else {
            self.state[blur] == true
        };
        section_label(ui, label);
        widgets::grouped(ui, |ui| {
            widgets::row(ui, 40., |ui| {
                ui.add_space(10.);
                ui.label(plain("Transparency", 13., TEXT));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_space(8.);
                    let (r, _) = ui.allocate_exact_size(vec2(40., 24.), Sense::hover());
                    let slider = widgets::slider_tinted(ui, &mut value, 0., max, 210., TEXT_2);
                    slider.widget_info(|| {
                        WidgetInfo::labeled(
                            WidgetType::Slider,
                            true,
                            format!("{label} transparency"),
                        )
                    });
                    if slider.changed() {
                        self.state[amount] = json!(value.round() as u8);
                        if value.round() == 0. {
                            on = false;
                            self.state[blur] = json!(false);
                        }
                    }
                    ui.painter().text(
                        r.right_center(),
                        Align2::RIGHT_CENTER,
                        format!("{value:.0}%"),
                        regular(13.),
                        TEXT_2,
                    );
                });
            });
            widgets::separator(ui, 12.);
            widgets::row(ui, 40., |ui| {
                ui.add_space(10.);
                ui.label(plain("Background blur", 13., TEXT));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_space(9.);
                    if widgets::toggle(ui, &mut on, &format!("{label} background blur")).changed() {
                        self.state[blur] = json!(on);
                        if on && value == 0. {
                            self.state[amount] = json!(25);
                        }
                    }
                });
            });
        });
    }
    pub fn home_settings(&mut self, ui: &mut Ui) {
        self.switches(
            ui,
            "Show on Home",
            &[
                ("homeDashboard", "Media dashboard with compact widgets"),
                ("homeFocus", "Focus timer on the dashboard"),
                ("homeWeather", "Weather"),
                ("homeTasks", "Tasks and events"),
                ("homeNote", "Quick note"),
                ("homeMedia", "Media controls"),
                ("homeNotifications", "Recent notifications"),
            ],
        );
    }
    pub fn compact_settings(&mut self, ui: &mut Ui) {
        self.switches(
            ui,
            "Clock and activities",
            &[
                ("idleClock", "24-hour clock"),
                ("idleDate", "Day and date"),
                ("idleMedia", "Playing media"),
                ("musicMotion", "Animate playback bars"),
                ("idleTimer", "Focus countdown"),
            ],
        );
    }
    pub fn switches(&mut self, ui: &mut Ui, title: &str, rows: &[(&str, &str)]) {
        section_label(ui, title);
        widgets::grouped(ui, |ui| {
            for (i, &(key, label)) in rows.iter().enumerate() {
                if i > 0 {
                    widgets::separator(ui, 12.);
                }
                widgets::row(ui, 46., |ui| {
                    ui.add_space(10.);
                    ui.label(plain(label, 13., TEXT));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_space(9.);
                        let mut enabled = match key {
                            "idleHide" | "keepPlaying" | "hideTaskbar" | "chatgptUsage"
                            | "usageLeft" | "dockAuto" => self.state[key] == true,
                            _ => self.state[key] != false,
                        };
                        if widgets::toggle(ui, &mut enabled, label).changed() {
                            self.state[key] = json!(enabled);
                            ui.ctx().request_repaint();
                        }
                    });
                });
            }
        });
    }
    pub fn home(&mut self, ui: &mut Ui) {
        let time = Local::now();
        let today = time.date_naive().to_string();
        ui.ctx().request_repaint_after(Duration::from_millis(
            60_000 - time.timestamp_millis().rem_euclid(60_000) as u64,
        ));
        let pages = self.pages();
        if self.state["homeDashboard"] != false
            && self.state["homeMedia"] != false
            && pages.contains(&2)
            && ui.available_width() >= 500.
        {
            self.dashboard(ui, &pages);
            if self.state["homeNotifications"] != false {
                self.notifications.history_ui(ui);
            }
            return;
        }
        let mut jump = None;
        ui.spacing_mut().item_spacing.x = 8.;
        let weather = self.state["homeWeather"] != false && pages.contains(&8);
        let note_enabled = self.state["homeNote"] != false;
        let calendar = pages.contains(&0);
        let width = ui.available_width();
        let left = if weather || note_enabled {
            width * 0.53
        } else {
            width
        };
        let (clock_rect, _) = ui.allocate_exact_size(
            vec2(
                width,
                if calendar || (weather && note_enabled) {
                    100.
                } else {
                    58.
                },
            ),
            Sense::hover(),
        );
        let p = ui.painter().clone();
        let origin = clock_rect.min;
        p.text(
            origin + vec2(2., 26.),
            Align2::LEFT_CENTER,
            time.format("%H:%M"),
            semi(44.),
            TEXT,
        );
        let date_x = origin.x + 145.;
        p.text(
            pos2(date_x, origin.y + 16.),
            Align2::LEFT_CENTER,
            time.format("%A"),
            semi(15.),
            ACCENT_TEXT,
        );
        p.text(
            pos2(date_x, origin.y + 36.),
            Align2::LEFT_CENTER,
            time.format("%d %B %Y"),
            regular(13.),
            TEXT_2,
        );
        if calendar {
            let date = time.date_naive();
            let monday = date
                .checked_sub_days(chrono::Days::new(
                    date.weekday().num_days_from_monday() as u64
                ))
                .unwrap();
            let step = left / 7.;
            for i in 0..7 {
                let d = monday.checked_add_days(chrono::Days::new(i)).unwrap();
                let center = origin + vec2((i as f32 + 0.5) * step, 77.);
                let hit = Rect::from_center_size(center, vec2(step - 2., 46.));
                let b = ui
                    .interact(hit, ui.id().with(("week", i)), Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand);
                b.widget_info(|| {
                    WidgetInfo::labeled(WidgetType::Button, true, d.format("%A %d %B").to_string())
                });
                if b.hovered() {
                    p.rect_filled(hit, RADIUS_BUTTON, CARD);
                }
                if b.has_focus() {
                    p.rect_stroke(
                        hit,
                        RADIUS_BUTTON,
                        Stroke::new(2_f32, ACCENT),
                        StrokeKind::Inside,
                    );
                }
                let day = center + vec2(0., 9.);
                if d == date {
                    p.circle_filled(day, 13., BLUE_FILL);
                }
                p.text(
                    center - vec2(0., 12.),
                    Align2::CENTER_CENTER,
                    d.format("%a"),
                    regular(11.),
                    if d == date { ACCENT_TEXT } else { TEXT_2 },
                );
                p.text(day, Align2::CENTER_CENTER, d.format("%-d"), semi(13.), TEXT);
                if widgets::fired(&b) {
                    self.agenda.select_date(d);
                    jump = Some(0);
                }
            }
        }
        let right = Rect::from_min_max(origin + vec2(left + 14., 0.), clock_rect.max);
        if weather {
            let (detail, title) = self.weather_summary(ui);
            let rect = Rect::from_min_size(
                right.min,
                vec2(
                    right.width(),
                    if note_enabled { 56. } else { right.height() },
                ),
            );
            let b = ui
                .interact(rect, ui.id().with("home-weather"), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            b.widget_info(|| {
                WidgetInfo::labeled(
                    WidgetType::Button,
                    true,
                    format!("Weather: {title}, {detail}"),
                )
            });
            let glow = tween(ui.ctx(), b.id.with("hover"), b.hovered(), 0.12);
            p.rect_filled(
                rect,
                RADIUS_CARD,
                Color32::from_white_alpha((glow * 20.) as u8),
            );
            if b.has_focus() {
                p.rect_stroke(
                    rect,
                    RADIUS_CARD,
                    Stroke::new(2_f32, ACCENT),
                    StrokeKind::Inside,
                );
            }
            let c = rect.left_center();
            self.weather_symbol(&p, c + vec2(30., 0.), 40.);
            p.text(
                c + vec2(58., -10.),
                Align2::LEFT_CENTER,
                title,
                semi(17.),
                TEXT,
            );
            let g = widgets::fitted(&p, &detail, regular(12.5), TEXT_2, rect.width() - 87.);
            p.galley(c + vec2(58., 3.), g, TEXT_2);
            icons::draw(
                &p,
                Icon::ChevronRight,
                rect.right_center() - vec2(16., 0.),
                13.,
                TEXT_2,
            );
            if widgets::fired(&b) {
                jump = Some(8);
            }
        }
        if note_enabled {
            let mut note = self.state["note"].as_str().unwrap_or("").to_owned();
            let field = Rect::from_min_size(
                pos2(
                    right.left(),
                    if weather {
                        right.bottom() - 36.
                    } else {
                        right.center().y - 18.
                    },
                ),
                vec2(right.width(), 36.),
            );
            let mut editor = ui.new_child(UiBuilder::new().id_salt("note").max_rect(field));
            if widgets::field(
                &mut editor,
                "home-note",
                &mut note,
                "Quick note",
                field.width(),
                500,
            )
            .changed()
            {
                self.state["note"] = json!(note);
            }
        }
        if self.state["homeTasks"] != false && pages.contains(&3) {
            let items = self.state["items"].as_array().unwrap();
            let mut tasks: Vec<_> = items
                .iter()
                .enumerate()
                .filter(|(_, v)| v["done"] != true && (v["event"] != true || v["date"] == today))
                .collect();
            tasks.sort_by_key(|(_, v)| v["date"] != today);
            let mut completed = None;
            if !tasks.is_empty() {
                ui.add_space(4.);
                widgets::grouped(ui, |ui| {
                    let mut task_row = |ui: &mut Ui, (i, item): &(usize, &Value)| {
                        widgets::row(ui, 32., |ui| {
                            ui.add_space(10.);
                            let name = item["name"].as_str().unwrap_or("");
                            if item["event"] == true {
                                theme::icon(ui, Icon::Calendar, 19., ORANGE);
                            } else if widgets::check(ui, &mut false, name).changed() {
                                completed = Some(*i);
                            }
                            let w = ui.available_width()
                                - if item["date"] == today {
                                    58.
                                } else if item["date"].as_str().unwrap_or("").is_empty() {
                                    14.
                                } else {
                                    92.
                                };
                            let (r, response) =
                                ui.allocate_exact_size(vec2(w, 22.), Sense::hover());
                            response.on_hover_text(name);
                            let text = widgets::fitted(ui.painter(), name, regular(14.), TEXT, w);
                            ui.painter().galley(
                                r.left_center() - vec2(0., text.size().y * 0.5),
                                text,
                                TEXT,
                            );
                            let date = if item["date"] == today {
                                "Today"
                            } else {
                                item["date"].as_str().unwrap_or("")
                            };
                            ui.label(plain(date, 12., TEXT_2));
                        });
                    };
                    if tasks.len() == 1 {
                        task_row(ui, &tasks[0]);
                    } else {
                        ui.columns(2, |cols| {
                            task_row(&mut cols[0], &tasks[0]);
                            task_row(&mut cols[1], &tasks[1]);
                        });
                        if tasks.len() > 2 {
                            widgets::separator(ui, 10.);
                            ui.columns(2, |cols| {
                                task_row(&mut cols[0], &tasks[2]);
                                if widgets::fired(&widgets::button(
                                    &mut cols[1],
                                    "All Tasks",
                                    Kind::Plain,
                                )) {
                                    jump = Some(3);
                                }
                            });
                        }
                    }
                });
            }
            if let Some(i) = completed {
                self.state["items"][i]["done"] = json!(true);
            }
        }
        if self.state["homeMedia"] != false && pages.contains(&2) {
            ui.add_space(5.);
            widgets::separator(ui, 0.);
            ui.add_space(4.);
            ui.scope(|ui| {
                ui.set_width(ui.available_width());
                widgets::row(ui, 40., |ui| {
                    if let Some(tex) = &self.cover {
                        let (art, _) = ui.allocate_exact_size(Vec2::splat(42.), Sense::hover());
                        Image::new(tex).corner_radius(8).paint_at(ui, art);
                    } else {
                        theme::tile(ui, Icon::Music, PINK, 40.);
                    }
                    let w = ui.available_width() - 132.;
                    let (r, response) = ui.allocate_exact_size(vec2(w, 40.), Sense::click());
                    response.widget_info(|| {
                        WidgetInfo::labeled(WidgetType::Button, true, "Open Media")
                    });
                    let response = response.on_hover_cursor(CursorIcon::PointingHand);
                    if response.has_focus() {
                        ui.painter().rect_stroke(
                            r,
                            6,
                            Stroke::new(1.5_f32, ACCENT),
                            StrokeKind::Inside,
                        );
                    }
                    if widgets::fired(&response) {
                        jump = Some(2);
                    }
                    let tr = &self.track;
                    let title = if tr.title.is_empty() {
                        "Nothing playing"
                    } else {
                        &tr.title
                    };
                    for (text, font, color, y) in [
                        (title, semi(14.), TEXT, 1.),
                        (tr.artist.as_str(), regular(12.), TEXT_2, 22.),
                    ] {
                        let galley = widgets::fitted(ui.painter(), text, font, color, w);
                        let offset = if tr.artist.is_empty() { 11. } else { y };
                        ui.painter().galley(r.min + vec2(0., offset), galley, color);
                    }
                    let controls = tr.controls;
                    let playing = self.playback_icon_state();
                    for (i, (icon, label, cmd)) in [
                        (Icon::Previous, "Previous", media::Command::Previous),
                        (
                            if playing { Icon::Pause } else { Icon::Play },
                            if playing { "Pause" } else { "Play" },
                            media::Command::Play,
                        ),
                        (Icon::Next, "Next", media::Command::Next),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        let b = ui
                            .add_enabled_ui(controls[i], |ui| {
                                if i == 1 {
                                    widgets::round_button(ui, icon, label, 36., CARD_HI, TEXT)
                                } else {
                                    widgets::icon_button(ui, icon, label, 36.)
                                }
                            })
                            .inner;
                        if widgets::fired(&b) {
                            self.send_transport(ui.ctx(), cmd);
                        }
                    }
                });
            });
        }
        if self.state["homeNotifications"] != false {
            self.notifications.history_ui(ui);
        }
        if let Some(n) = jump {
            self.go(ui.ctx(), n, 1.);
        }
    }
}
