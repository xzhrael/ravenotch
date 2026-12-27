use super::*;
use icons::Icon;

pub const WALLPAPER: usize = 10;
const SECTIONS: [(&str, Icon); 12] = [
    ("General", Icon::Gear),
    ("Appearance", Icon::Monitor),
    ("Pages", Icon::List),
    ("Home", Icon::Home),
    ("Compact view", Icon::Clock),
    ("Notifications", Icon::Info),
    ("Focus", Icon::Timer),
    ("Clipboard", Icon::Copy),
    ("Online services", Icon::Globe),
    ("Search", Icon::Search),
    ("Wallpaper", Icon::Folder),
    ("Dock", Icon::Monitor),
];

impl App {
    pub fn settings_window(&mut self, ctx: &Context, panel: &Context, section: &mut usize) {
        set_popup_open(ctx, false);
        SidePanel::left("sections")
            .exact_width(216.)
            .resizable(false)
            .frame(
                Frame::NONE
                    .fill(Color32::from_rgb(36, 36, 38))
                    .inner_margin(12),
            )
            .show(ctx, |ui| {
                ui.add_space(9.);
                ui.horizontal(|ui| {
                    ui.add_space(8.);
                    let (logo, _) = ui.allocate_exact_size(Vec2::splat(24.), Sense::hover());
                    Image::new((icons::app_logo(ctx).id(), Vec2::splat(22.)))
                        .paint_at(ui, Rect::from_center_size(logo.center(), Vec2::splat(22.)));
                    ui.label(strong("Ravenotch", 16., TEXT));
                });
                ui.add_space(12.);
                let filter_id = Id::new("section-filter");
                let mut filter = ctx.data(|d| d.get_temp::<String>(filter_id).unwrap_or_default());
                if widgets::field(
                    ui,
                    "filter",
                    &mut filter,
                    "Find a section",
                    ui.available_width(),
                    48,
                )
                .changed()
                {
                    ctx.data_mut(|d| d.insert_temp(filter_id, filter.clone()));
                }
                let query = filter.trim().to_lowercase();
                ui.add_space(10.);
                ScrollArea::vertical().show(ui, |ui| {
                    let mut matches = 0;
                    for (i, &(name, icon)) in SECTIONS.iter().enumerate() {
                        if !name.to_lowercase().contains(&query) {
                            continue;
                        }
                        matches += 1;
                        if (i == 3 || i == 7) && query.is_empty() {
                            ui.add_space(4.);
                            widgets::separator(ui, 8.);
                            ui.add_space(4.);
                        }
                        let selected = *section == i;
                        let (rect, r) =
                            ui.allocate_exact_size(vec2(ui.available_width(), 34.), Sense::click());
                        let r = r.on_hover_cursor(CursorIcon::PointingHand);
                        r.widget_info(|| {
                            WidgetInfo::selected(WidgetType::Button, true, selected, name)
                        });
                        let p = ui.painter();
                        let pill = rect.shrink2(vec2(4., 1.));
                        let highlight = tween(ctx, ("section", i), selected, 0.15);
                        if highlight > 0.01 {
                            p.rect_filled(
                                pill,
                                RADIUS_BUTTON,
                                widgets::mix(CARD_HI, BLUE_FILL, highlight),
                            );
                        } else if r.hovered() {
                            p.rect_filled(pill, RADIUS_BUTTON, Color32::from_white_alpha(16));
                        }
                        if r.has_focus() {
                            p.rect_stroke(
                                pill,
                                RADIUS_BUTTON,
                                Stroke::new(2_f32, ACCENT),
                                StrokeKind::Inside,
                            );
                        }
                        let pos = rect.left_center();
                        icons::draw(
                            p,
                            icon,
                            pos + vec2(20., 0.),
                            16.,
                            if selected || r.hovered() {
                                TEXT
                            } else {
                                TEXT_2
                            },
                        );
                        p.text(
                            pos + vec2(38., 0.),
                            Align2::LEFT_CENTER,
                            name,
                            if selected { semi(14.) } else { regular(14.) },
                            if selected || r.hovered() {
                                TEXT
                            } else {
                                TEXT_2
                            },
                        );
                        if widgets::fired(&r) {
                            *section = i;
                            ctx.animate_value_with_time("settings-slide".into(), 0., 0.);
                            self.ordering = i == 2;
                            ctx.memory_mut(|m| {
                                m.data.insert_temp(popup_id().with("select"), Id::NULL)
                            });
                            ctx.request_repaint();
                        }
                    }
                    if matches == 0 {
                        ui.label(plain("No matching sections", 13., TEXT_2));
                    }
                });
                let edge = ui.clip_rect();
                ui.painter().vline(
                    edge.right() - 0.5,
                    edge.y_range(),
                    Stroke::new(1_f32, Color32::from_white_alpha(16)),
                );
            });
        CentralPanel::default()
            .frame(Frame::NONE.fill(theme::BG).inner_margin(26))
            .show(ctx, |ui| {
                ui.set_max_width(ui.available_width().min(740.));
                ui.label(strong(SECTIONS[*section].0,23.,TEXT));
                let progress=spring::ease(ctx.animate_value_with_time("settings-slide".into(),1.,seconds(ctx,0.22)));
                ui.add_space(14.+(1.-progress)*7.);
                ui.set_opacity(0.55+0.45*progress);
                ScrollArea::vertical().id_salt(("settings", *section)).auto_shrink([false,false]).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 8.;
                    if !self.notice.is_empty() && theme::notice(ui, &self.notice) {
                        self.notice.clear();
                    }
                    match *section {
                        11 => self.dock_settings(ui),
                        0 => {
                            self.general_settings(ui);
                            self.switches(ui,"Visibility",&[
                                ("hideTaskbar","Hide the Windows taskbar"),
                                ("autoHide","Hide in fullscreen"),
                                ("idleHide","Auto-hide when idle"),
                            ]);
                            if self.state["hideTaskbar"]==true{
                                ui.label(plain("Switch windows under System > Taskbar. Turn this off or quit Ravenotch to restore the Windows taskbar.",13.,TEXT_2));
                            }
                            if self.state["idleHide"]==true {
                                self.choice(ui,"idleSeconds","Hide after",&["2 s","5 s","10 s","30 s","1 min"],&[2,5,10,30,60],5);
                                self.switches(ui,"While idle",&[
                                    ("edgeReveal","Reveal anywhere along the top edge"),
                                    ("keepPlaying","Stay visible during playback or focus sessions"),
                                ]);
                                ui.label(plain("Hover over the compact panel’s usual position to reveal it. The panel stays visible while you use it. Fullscreen takes priority.",13.,TEXT_2));
                            }
                            self.switches(ui,"Panel and memory",&[
                                ("collapseOutside","Collapse on focus loss"),
                                ("memorySaver","Release idle memory"),
                            ]);
                            ui.add_space(12.);
                            if widgets::fired(&widgets::button(ui, "Quit Ravenotch", Kind::DestructivePlain)) {
                                let _ = self.tx.send(Event::Quit);
                                panel.request_repaint();
                            }
                        }
                        1 => {
                            self.panel_preview(ui);
                            self.appearance(ui);
                        }
                        2 => {
                            ui.label(plain("Drag features to change their order. The first visible feature in each group determines its position in the notch.", 13., TEXT_2));
                            self.page_order(ui);
                        }
                        3 => self.home_settings(ui),
                        4 => {
                            self.panel_preview(ui);
                            self.compact_settings(ui);
                        }
                        5 => {
                            self.notification_settings(ui, panel);
                            self.switches(ui,"Delivery",&[
                                ("showBanners","Show pop-up previews"),
                                ("muteFullscreen","Silence previews in fullscreen"),
                            ]);
                            self.choice(ui,"bannerSeconds","Preview duration",&["3 s","5 s","10 s","15 s","30 s"],&[3,5,10,15,30],10);
                            self.switches(ui,"Privacy",&[
                                ("showDetails","Show titles and text in previews and history"),
                                ("quickReplies","Allow reply drafts and supported direct replies"),
                            ]);
                            ui.label(plain("Turn off titles and text to show only the app name and disable replies. Windows controls its own banners separately.",13.,TEXT_2));
                            self.choice(ui,"historyLimit","History in memory",&["Off","5","10","20"],&[0,5,10,20],20);
                            if widgets::fired(&widgets::button(ui,"Clear Ravenotch history",Kind::DestructivePlain)) {
                                self.notifications.clear_history();
                                panel.request_repaint();
                            }
                        }
                        6 => {
                            let id = ui.make_persistent_id("session-lengths").with("open");
                            ui.memory_mut(|m| {
                                if m.data.get_temp::<bool>(id).is_none() { m.data.insert_temp(id, true); }
                            });
                            self.session_lengths(ui, self.timer_active(), self.state["phase"].as_u64().unwrap_or(0) as usize);
                        }
                        7 => {
                            let mut enabled = self.state["clipboard"] == true;
                            widgets::grouped(ui, |ui| widgets::row(ui, 46., |ui| {
                                ui.add_space(12.);
                                ui.label(plain("Clipboard history", 14., TEXT));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.add_space(12.);
                                    if widgets::toggle(ui, &mut enabled, "Clipboard history").changed() {
                                        if !enabled && self.paused || native::listen(self.h, enabled) {
                                            self.state["clipboard"] = json!(enabled);
                                            self.paused = false;
                                            if !enabled { self.clips.clear(); }
                                        } else { self.notice = "Windows could not change clipboard access.".into(); }
                                    }
                                });
                            }));
                            ui.label(plain("Keep up to 20 text copies in memory. Copies can include passwords. Turning history off clears the list.", 13., TEXT_2));
                        }
                        9=>self.search_settings(ui),
                        WALLPAPER => {
                            ui.label(plain("Press Alt+W to browse wallpapers. Select a picture to set it on all monitors.",14.,TEXT));
                            if !self.wallpaper_key_ok {
                                ui.label(plain("Alt+W is in use. Free the shortcut and restart Ravenotch.",13.,TEXT_2));
                            }
                            ui.add_space(12.);
                            if let Some(path) = self.state["wallpaperFolder"].as_str() {
                                ui.add(Label::new(plain(path,14.,TEXT)).truncate()).on_hover_text(path);
                            }
                            ui.horizontal(|ui| {
                                let set = self.state["wallpaperFolder"].is_string();
                                if widgets::fired(&widgets::button(ui,if set {"Change folder"} else {"Choose folder"},Kind::Plain)) {
                                    if let Some(path)=rfd::FileDialog::new().pick_folder() {
                                        self.state["wallpaperFolder"]=json!(path);
                                        self.wallpaper.open=false;
                                        panel.request_repaint();
                                    }
                                }
                                if set && widgets::fired(&widgets::button(ui,"Remove folder",Kind::Plain)) {
                                    self.state["wallpaperFolder"]=Value::Null;
                                    self.wallpaper.open=false;
                                    panel.request_repaint();
                                }
                            });
                            ui.label(plain("Only JPG and PNG images directly inside this folder appear in the picker.",13.,TEXT_2));
                        }
                        _ => {
                            self.online_settings(ui);
                            ui.label(plain("Enable a service from its feature page. Revoke access here to stop future requests.", 13., TEXT_2));
                        }
                    }
                });
            });
    }

    fn search_settings(&mut self, ui: &mut Ui) {
        let (modifier, key) = launcher::shortcut(&self.state);
        let mut new_key = key;
        let mut new_mod = modifier;
        widgets::grouped(ui, |ui| {
            widgets::row(ui, 46., |ui| {
                ui.add_space(10.);
                ui.label(plain("Search shortcut", 14., TEXT));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_space(10.);
                    widgets::select(
                        ui,
                        "search-key",
                        80.,
                        &(key as char).to_string(),
                        26,
                        |ui| {
                            for letter in b'A'..=b'Z' {
                                if widgets::option(ui, &(letter as char).to_string(), letter == key)
                                {
                                    new_key = letter;
                                    return true;
                                }
                            }
                            false
                        },
                    );
                    ui.label(plain("+", 14., TEXT_2));
                    widgets::select(
                        ui,
                        "search-mod",
                        146.,
                        launcher::MODS[modifier].0,
                        launcher::MODS.len(),
                        |ui| {
                            for (i, (label, _)) in launcher::MODS.iter().enumerate() {
                                if widgets::option(ui, label, modifier == i) {
                                    new_mod = i;
                                    return true;
                                }
                            }
                            false
                        },
                    );
                });
            })
        });
        if (modifier, key) != (new_mod, new_key) {
            self.state["searchMod"] = json!(new_mod);
            self.state["searchKey"] = json!(new_key);
            self.search_key_ok = launcher::register(self.h, &self.state);
            if !self.search_key_ok {
                self.state["searchMod"] = json!(modifier);
                self.state["searchKey"] = json!(key);
                self.search_key_ok = launcher::register(self.h, &self.state);
                self.notice = "That shortcut is already in use. Choose another combination.".into();
            } else if !self.wallpaper_key_ok {
                self.wallpaper_key_ok = native::wallpaper_key(self.h);
            }
        }
        if !self.search_key_ok {
            theme::notice_plain(
                ui,
                "Search shortcut unavailable. Choose another combination.",
            );
        }
        self.choice(
            ui,
            "searchLimit",
            "Maximum results",
            &["3", "5", "7", "10"],
            &[3, 5, 7, 10],
            5,
        );
        self.switches(
            ui,
            "Search in",
            &[
                ("searchApps", "Applications"),
                ("searchFiles", "Files"),
                ("searchFolders", "Folders"),
                ("searchSettings", "Windows Settings"),
            ],
        );
        if self.state["searchFiles"] != false || self.state["searchFolders"] != false {
            ui.label(plain("Search names in Desktop, Documents, Downloads, Pictures, Music and Videos. The index clears when Search closes.",13.,TEXT_2));
            if self.state["searchFolders"] != false {
                ui.label(plain(
                    "Type folder: followed by a name to find folders only.",
                    13.,
                    TEXT_2,
                ));
            }
            if let Some(folder) = self.state["searchFolder"].as_str() {
                ui.add(Label::new(plain(folder, 13., TEXT)).truncate())
                    .on_hover_text(folder);
            }
            ui.horizontal(|ui| {
                if widgets::fired(&widgets::button(
                    ui,
                    if self.state["searchFolder"].is_string() {
                        "Change folder"
                    } else {
                        "Add folder"
                    },
                    Kind::Secondary,
                )) {
                    if let Some(path) = rfd::FileDialog::new().pick_folder() {
                        self.state["searchFolder"] = json!(path);
                    }
                }
                if self.state["searchFolder"].is_string()
                    && widgets::fired(&widgets::button(ui, "Remove folder", Kind::Plain))
                {
                    self.state["searchFolder"] = Value::Null;
                }
            });
        }
        ui.label(plain(
            "Middle-click an app to pin or unpin it. Right-click a result for more actions.",
            13.,
            TEXT_2,
        ));
    }
    fn choice(
        &mut self,
        ui: &mut Ui,
        key: &str,
        label: &str,
        labels: &[&str],
        values: &[u64],
        default: u64,
    ) {
        widgets::grouped(ui, |ui| {
            widgets::row(ui, 46., |ui| {
                ui.add_space(10.);
                ui.label(plain(label, 13., TEXT));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_space(9.);
                    let value = self.state[key].as_u64().unwrap_or(default);
                    let mut idx = values.iter().position(|&v| v == value).unwrap_or_default();
                    if let Some(i) = widgets::segmented(ui, key, labels, &mut idx) {
                        self.state[key] = json!(values[i]);
                        if key == "idleSeconds" {
                            self.last_hover = Instant::now();
                        }
                    }
                });
            })
        });
    }

    fn panel_preview(&self, ui: &mut Ui) {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 90.), Sense::hover());
        let p = ui.painter();
        let floating = self.state["floating"] == true;
        let clock = self.state["idleClock"] != false;
        let date = self.state["idleDate"] != false;
        let w = self.idle_width(ui.ctx().pixels_per_point());
        let top = rect.top() + if floating { 8. } else { 0. };
        let panel = Rect::from_center_size(pos2(rect.center().x, top + 17.), vec2(w - 28., 34.));
        p.rect_filled(rect, RADIUS_CARD, Color32::from_rgb(52, 52, 55));
        p.rect_filled(
            panel,
            CornerRadius {
                nw: if floating { 17 } else { 0 },
                ne: if floating { 17 } else { 0 },
                sw: 17,
                se: 17,
            },
            BG,
        );
        if !floating {
            for (x, sign) in [(panel.left(), -1.), (panel.right(), 1.)] {
                for i in 0..14 {
                    let y = i as f32;
                    let length = 14. - (y * (28. - y)).sqrt();
                    p.rect_filled(
                        Rect::from_two_pos(pos2(x, top + y), pos2(x + sign * length, top + y + 1.)),
                        0,
                        BG,
                    );
                }
            }
        }
        let now = Local::now();
        if clock {
            p.text(
                if date {
                    panel.left_center() + vec2(16., 0.)
                } else {
                    panel.center()
                },
                if date {
                    Align2::LEFT_CENTER
                } else {
                    Align2::CENTER_CENTER
                },
                now.format("%H:%M"),
                semi(14.),
                TEXT,
            );
        }
        if date {
            p.text(
                if clock {
                    panel.right_center() - vec2(16., 0.)
                } else {
                    panel.center()
                },
                if clock {
                    Align2::RIGHT_CENTER
                } else {
                    Align2::CENTER_CENTER
                },
                now.format("%a, %d %b"),
                regular(13.),
                TEXT_2,
            );
        }
        p.text(
            rect.center_bottom() - vec2(0., 16.),
            Align2::CENTER_CENTER,
            "Idle preview",
            regular(12.),
            TEXT,
        );
        ui.ctx().request_repaint_after(Duration::from_millis(
            60_000 - now.timestamp_millis().rem_euclid(60_000) as u64,
        ));
    }
}
