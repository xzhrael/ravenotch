use super::*;
use crate::icons::{self, Icon};
use sysinfo::{Disks, Networks, System};
pub struct Stats {
    installed: Option<f32>,
    system: System,
    net: Networks,
    disks: Disks,
    last: Instant,
    values: Vec<[f32; 4]>,
}
impl Stats {
    fn new() -> Self {
        let mut system = System::new();
        system.refresh_cpu_usage();
        Self {
            installed: native::installed_memory(),
            system,
            net: Networks::new_with_refreshed_list(),
            disks: Disks::new_with_refreshed_list(),
            last: Instant::now(),
            values: vec![],
        }
    }
    fn refresh(&mut self) {
        let elapsed = self.last.elapsed().as_secs_f32();
        if elapsed < 1. {
            return;
        }
        self.last = Instant::now();
        self.system.refresh_cpu_usage();
        self.system.refresh_memory();
        self.net.refresh(true);
        self.disks.refresh(true);
        let traffic = self
            .net
            .values()
            .map(|v| v.received() + v.transmitted())
            .sum::<u64>();
        let disk = self
            .disks
            .iter()
            .map(|d| d.usage().read_bytes + d.usage().written_bytes)
            .sum::<u64>();
        self.values.push([
            self.system.global_cpu_usage(),
            self.system.used_memory() as f32 / 1073741824.,
            disk as f32 / elapsed / 1048576.,
            traffic as f32 / elapsed / 1048576.,
        ]);
        if self.values.len() > 60 {
            self.values.remove(0);
        }
    }
}
pub fn link_row(ui: &mut Ui, which: Icon, color: Color32, label: &str) -> bool {
    let ctx = ui.ctx().clone();
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 40.), Sense::click());
    let key =
        resp.has_focus() && ui.input(|i| i.key_pressed(Key::Space) || i.key_pressed(Key::Enter));
    let clicked = widgets::fired(&resp) || key;
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    if resp.clicked() && !key {
        resp.surrender_focus();
    }
    let p = ui.painter().clone();
    let hover = tween(&ctx, resp.id.with("hover"), resp.hovered(), 0.1);
    if hover > 0.01 {
        p.rect_filled(
            rect.shrink2(vec2(4., 1.)),
            CornerRadius::same(9),
            Color32::from_white_alpha((hover * 14.) as u8),
        );
    }
    if resp.has_focus() {
        p.rect_stroke(
            rect.shrink2(vec2(4., 1.)),
            CornerRadius::same(9),
            Stroke::new(2_f32, ACCENT),
            StrokeKind::Inside,
        );
    }
    paint_tile(
        &p,
        Rect::from_center_size(pos2(rect.left() + 25., rect.center().y), Vec2::splat(24.)),
        which,
        color,
    );
    let galley = ctx.fonts_mut(|f| f.layout_no_wrap(label.to_owned(), regular(14.), TEXT));
    p.galley(
        pos2(rect.left() + 46., rect.center().y - galley.size().y * 0.5),
        galley,
        TEXT,
    );
    icons::draw(
        &p,
        Icon::ChevronRight,
        pos2(rect.right() - 18., rect.center().y),
        12.,
        TEXT_3,
    );
    let name = label.to_owned();
    resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, &name));
    clicked
}
#[allow(clippy::too_many_arguments)]
fn control_tile(
    ui: &mut Ui,
    width: f32,
    height: f32,
    which: Icon,
    fill: Color32,
    icon_color: Color32,
    label: &str,
    detail: &str,
    tooltip: &str,
) -> bool {
    let (rect, tile) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    let tile = tile.on_hover_cursor(CursorIcon::PointingHand);
    tile.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, tooltip));
    let p = ui.painter().clone();
    p.rect_filled(
        rect,
        CornerRadius::same(RADIUS_CARD),
        widgets::mix(
            CARD,
            CARD_HI,
            tween(ui.ctx(), tile.id.with("hover"), tile.hovered(), 0.14),
        ),
    );
    let x = rect.left() + 57.;
    let btn = Rect::from_center_size(pos2(rect.left() + 29., rect.center().y), Vec2::splat(38.));
    p.circle_filled(btn.center(), 19., fill);
    icons::draw(&p, which, btn.center(), 20., icon_color);
    let clicked = widgets::fired(&tile);
    if clicked {
        tile.surrender_focus();
    }
    if tile.has_focus() {
        p.rect_stroke(
            rect,
            RADIUS_CARD,
            Stroke::new(2_f32, ACCENT),
            StrokeKind::Inside,
        );
    }
    p.text(
        pos2(x, rect.center().y - 9.),
        Align2::LEFT_CENTER,
        label,
        semi(13.),
        TEXT,
    );
    let sub = widgets::fitted(&p, detail, regular(11.5), TEXT_2, width - 64.);
    p.galley(pos2(x, rect.center().y + 1.), sub, TEXT_2);
    clicked
}
fn quick_tile(
    ui: &mut Ui,
    width: f32,
    height: f32,
    which: Icon,
    color: Color32,
    label: &str,
) -> bool {
    let ctx = ui.ctx().clone();
    let (rect, resp) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    let key =
        resp.has_focus() && ui.input(|i| i.key_pressed(Key::Space) || i.key_pressed(Key::Enter));
    let clicked = widgets::fired(&resp) || key;
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    if resp.clicked() && !key {
        resp.surrender_focus();
    }
    let p = ui.painter().clone();
    let hover = tween(&ctx, resp.id.with("hover"), resp.hovered(), 0.12);
    let paint = if resp.is_pointer_button_down_on() {
        rect.shrink(1.)
    } else {
        rect
    };
    p.rect_filled(
        paint,
        CornerRadius::same(RADIUS_CARD),
        widgets::mix(CARD, CARD_HI, hover),
    );
    if resp.has_focus() {
        p.rect_stroke(
            rect,
            CornerRadius::same(RADIUS_CARD),
            Stroke::new(2_f32, ACCENT),
            StrokeKind::Inside,
        );
    }
    let c = rect.center() - vec2(0., 10.);
    p.circle_filled(c, 15., color);
    icons::draw(&p, which, c, 17., tile_fg(color));
    p.text(
        rect.center() + vec2(0., 18.),
        Align2::CENTER_CENTER,
        label,
        regular(12.),
        TEXT,
    );
    let name = if label == "Settings" {
        "Windows Settings"
    } else {
        label
    };
    let resp = resp.on_hover_text(name);
    resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, name));
    clicked
}
impl App {
    pub fn stats(&mut self, ui: &mut Ui) {
        theme::large_title(ui, "System");
        let data = self.monitor.get_or_insert_with(Stats::new);
        data.refresh();
        ui.ctx()
            .request_repaint_after(Duration::from_secs(1).saturating_sub(data.last.elapsed()));
        let Some(last) = data.values.last().copied() else {
            ui.add_space(18.);
            widgets::loading(ui, "Collecting the first second of activity…");
            return;
        };
        ui.add_space(8.);
        let metrics = [
            ("CPU", 0usize, ACCENT),
            ("Memory", 1, GREEN),
            ("Disk I/O", 2, ORANGE),
            ("Network", 3, PURPLE),
        ];
        let gap = 10.;
        let width = ui.available_width();
        let card_w = ((width - gap) * 0.5).floor();
        let card_h = 96.;
        for (row, pair) in metrics.chunks(2).enumerate() {
            if row > 0 {
                ui.add_space(10.);
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for &(name, i, color) in pair {
                    let (rect, resp) = ui.allocate_exact_size(vec2(card_w, card_h), Sense::hover());
                    let value = if i == 1 {
                        format!(
                            "{:.1} / {:.1} GiB",
                            last[i],
                            data.installed
                                .unwrap_or(data.system.total_memory() as f32 / 1073741824.)
                        )
                    } else if i == 0 {
                        format!("{:.1}%", last[i])
                    } else {
                        format!("{:.2} MiB/s", last[i])
                    };
                    resp.widget_info(|| {
                        WidgetInfo::labeled(WidgetType::Label, true, format!("{name}: {value}"))
                    });
                    let p = ui.painter().clone();
                    p.text(
                        pos2(rect.left() + 14., rect.top() + 22.),
                        Align2::LEFT_CENTER,
                        name,
                        semi(12.),
                        TEXT_2,
                    );
                    p.text(
                        pos2(rect.left() + 14., rect.top() + 48.),
                        Align2::LEFT_CENTER,
                        &value,
                        semi(23.),
                        TEXT,
                    );
                    let chart = Rect::from_min_max(
                        pos2(rect.left() + 14., rect.top() + 68.),
                        pos2(rect.right() - 14., rect.bottom() - 11.),
                    );
                    let max = if i == 1 {
                        data.installed
                            .unwrap_or(data.system.total_memory() as f32 / 1073741824.)
                            .max(1.)
                    } else if i == 0 {
                        100.
                    } else {
                        data.values.iter().map(|v| v[i]).fold(0.1f32, f32::max)
                    };
                    let n = 59.;
                    let points: Vec<Pos2> = data
                        .values
                        .iter()
                        .rev()
                        .enumerate()
                        .map(|(k, v)| {
                            let x = chart.right() - k as f32 * chart.width() / n;
                            let y = chart.bottom() - chart.height() * (v[i] / max).clamp(0., 1.);
                            pos2(x, y)
                        })
                        .collect();
                    p.rect_filled(
                        Rect::from_min_max(
                            pos2(chart.left(), chart.bottom()),
                            pos2(chart.right(), chart.bottom() + 1.),
                        ),
                        CornerRadius::same(1),
                        SEPARATOR,
                    );
                    let area = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 28);
                    for pt in &points {
                        p.line_segment(
                            [pos2(pt.x, chart.bottom()), *pt],
                            Stroke::new(2.2_f32, area),
                        );
                    }
                    if points.len() >= 2 {
                        p.add(Shape::line(points.clone(), Stroke::new(2_f32, color)));
                    }
                    if let Some(head) = points.first() {
                        p.circle_filled(*head, 3., color);
                    }
                }
            });
        }
        ui.add_space(10.);
        ui.label(plain(
            "Last 60 samples  ·  Read + write  ·  Upload + download",
            12.,
            TEXT_3,
        ));
    }
    fn brightness(&mut self, ui: &Ui, value: Option<u32>) {
        let id = self.display().id;
        self.brightness_id = id;
        let tx = self.tx.clone();
        let ctx = ui.ctx().clone();
        std::thread::spawn(move || {
            let _ = tx.send(Event::Brightness(id, native::brightness(id, value)));
            ctx.request_repaint();
        });
    }
    pub fn controls(&mut self, ui: &mut Ui) {
        if self.refresh_controls {
            self.refresh_controls = false;
            let tx = self.tx.clone();
            let ctx = ui.ctx().clone();
            std::thread::spawn(move || {
                let _ = tx.send(Event::Radios(media::radios()));
                ctx.request_repaint();
            });
            self.brightness(ui, None);
        }
        let width = ui.available_width();
        let gap = 8.;
        let tile_w = ((width - gap * 2.) / 3.).floor();
        let expansion: [f32; 3] = std::array::from_fn(|i| {
            tween(
                ui.ctx(),
                ("control-width", i),
                self.devices.active == Some(i),
                0.18,
            )
        });
        let total = expansion.iter().sum::<f32>();
        let tile_size = |i: usize| tile_w + 20. * (3. * expansion[i] - total);
        let tile_h = 54. + 6. * total.min(1.);
        let wifi = self.radios[0].clone();
        let bt = self.radios[1].clone();
        let power = native::power();
        let mut selected = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            let wifi_on = wifi == "On";
            if control_tile(
                ui,
                tile_size(0),
                tile_h,
                Icon::Wifi,
                if wifi_on { ACCENT } else { CARD_HI },
                if wifi_on { TEXT } else { TEXT_2 },
                "Wi-Fi",
                if wifi.is_empty() {
                    "Not detected"
                } else {
                    &wifi
                },
                "Wi-Fi networks",
            ) {
                selected = Some(0);
            }
            let bt_on = bt == "On";
            if control_tile(
                ui,
                tile_size(1),
                tile_h,
                Icon::Bluetooth,
                if bt_on { ACCENT } else { CARD_HI },
                if bt_on { TEXT } else { TEXT_2 },
                "Bluetooth",
                if bt.is_empty() { "Not detected" } else { &bt },
                "Bluetooth devices",
            ) {
                selected = Some(1);
            }
            if control_tile(
                ui,
                tile_size(2),
                tile_h,
                Icon::Power,
                ORANGE,
                tile_fg(ORANGE),
                "Power",
                &power,
                "Power plans",
            ) {
                selected = Some(2);
            }
        });
        if let Some(k) = selected {
            self.expand_device(ui, k);
        }
        if let Some(k) = self.devices.active {
            ui.add_space(6.);
            self.device_detail(ui, k);
            return;
        }
        ui.add_space(4.);
        let quick = [
            ("Sound", Icon::Speaker, ACCENT, "ms-settings:sound"),
            ("Display", Icon::Monitor, INDIGO, "ms-settings:display"),
            ("Settings", Icon::Gear, GRAY, "ms-settings:"),
        ];
        widgets::row(ui, 82., |ui| {
            ui.allocate_ui_with_layout(
                vec2(width - 222., 82.),
                Layout::top_down(Align::Min),
                |ui| {
                    let sound_frame = Frame::new()
                        .fill(CARD)
                        .corner_radius(RADIUS_CARD)
                        .inner_margin(Margin::symmetric(0, 4));
                    sound_frame.show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = 0.;
                        for input in [false, true] {
                            if input {
                                ui.add_space(2.);
                                widgets::separator(ui, 56.);
                                ui.add_space(3.);
                            }
                            if media::volume(ui, input).is_err() {
                                widgets::row(ui, 34., |ui| {
                                    ui.add_space(12.);
                                    theme::icon(
                                        ui,
                                        if input {
                                            Icon::MicOff
                                        } else {
                                            Icon::SpeakerSlash
                                        },
                                        18.,
                                        TEXT_3,
                                    );
                                    ui.label(plain(
                                        if input {
                                            "Microphone unavailable. Check Sound."
                                        } else {
                                            "Output unavailable. Check Sound."
                                        },
                                        13.,
                                        TEXT_2,
                                    ));
                                });
                            }
                        }
                    });
                },
            );
            for (label, icon, color, path) in quick {
                if quick_tile(ui, 66., 82., icon, color, label) {
                    native::launch(path);
                }
            }
        });
        if self.brightness_id != self.display().id {
            self.brightness = None;
            self.brightness(ui, None);
        }
        if let Some(stored) = self.brightness {
            let mut v = stored as f32;
            ui.add_space(4.);
            Frame::new()
                .fill(CARD)
                .corner_radius(RADIUS_CARD)
                .inner_margin(Margin::symmetric(0, 9))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 0.;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.;
                        ui.add_space(12.);
                        let (r, _) = ui.allocate_exact_size(vec2(20., 20.), Sense::hover());
                        icons::draw(ui.painter(), Icon::Sun, r.center(), 18., TEXT_2);
                        let sw = (ui.available_width() - 54.).max(60.);
                        let s = widgets::slider(ui, &mut v, 0., 100., sw);
                        if s.changed() {
                            self.brightness = Some(v.round() as u32);
                        }
                        if s.drag_stopped() || (s.changed() && !s.dragged()) {
                            self.brightness(ui, Some(v.round() as u32));
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.add_space(12.);
                            ui.label(plain(format!("{v:.0}%"), 13., TEXT_2));
                        });
                    });
                });
        }
    }
    pub fn shelf(&mut self, ui: &mut Ui) {
        let mut add = false;
        let title = if self.dragging_files {
            "Drop files to save copies"
        } else {
            "File Shelf"
        };
        theme::title_row(ui, title, |ui| {
            if widgets::fired(&widgets::button(ui, "Add Files", Kind::Tinted)) {
                add = true;
            }
        });
        if add {
            self.focused = false;
            if let Some(paths) = rfd::FileDialog::new().pick_files() {
                for p in paths {
                    self.shelf.enqueue(p, &self.tx, ui.ctx());
                }
            }
        }
        if self.shelf.busy() {
            widgets::loading(ui, "Saving to disk…");
        }
        if let Some(file) = self.shelf.confirm.clone() {
            widgets::card(ui, |ui| {
                ui.add(
                    Label::new(plain(
                        format!(
                            "Delete the shelf copy of {}?",
                            file.file_name().unwrap_or_default().to_string_lossy()
                        ),
                        14.,
                        TEXT,
                    ))
                    .truncate(),
                );
                ui.horizontal(|ui| {
                    if widgets::fired(&widgets::button(ui, "Cancel", Kind::Plain)) {
                        self.shelf.confirm = None;
                    }
                    if widgets::fired(&widgets::button(ui, "Delete copy", Kind::DestructivePlain)) {
                        if let Err(e) = self.shelf.remove(&file) {
                            self.notice = format!("Could not delete the copy: {e}");
                        }
                        self.shelf.confirm = None;
                    }
                });
            });
        }
        if self.shelf.files.is_empty() {
            ui.add_space(10.);
            let width = ui.available_width();
            let (rect, _) = ui.allocate_exact_size(vec2(width, 106.), Sense::hover());
            let p = ui.painter().clone();
            p.rect_filled(rect, CornerRadius::same(RADIUS_CARD), CARD);
            p.rect_stroke(
                rect.shrink(1.),
                CornerRadius::same(RADIUS_CARD - 1),
                Stroke::new(1_f32, Color32::from_white_alpha(18)),
                StrokeKind::Inside,
            );
            paint_tile(
                &p,
                Rect::from_center_size(pos2(rect.center().x, rect.top() + 27.), Vec2::splat(32.)),
                Icon::Folder,
                YELLOW,
            );
            ui.put(
                Rect::from_center_size(
                    pos2(rect.center().x, rect.top() + 60.),
                    vec2(width - 48., 24.),
                ),
                Label::new(strong("Drop files here", 16., TEXT)),
            );
            ui.put(
                Rect::from_center_size(
                    pos2(rect.center().x, rect.top() + 82.),
                    vec2(width - 40., 20.),
                ),
                Label::new(plain(
                    "Copies stay on this PC until you remove them. Drag a file out to copy it.",
                    13.,
                    TEXT_2,
                ))
                .truncate(),
            );
            return;
        }
        ui.add_space(10.);
        let mut remove = None;
        widgets::grouped(ui, |ui| {
            for i in 0..self.shelf.files.len() {
                if i > 0 {
                    widgets::separator(ui, 56.);
                }
                let p = self.shelf.files[i].clone();
                ui.push_id(i, |ui| {
                    let name = p
                        .file_name()
                        .unwrap_or(p.as_os_str())
                        .to_string_lossy()
                        .into_owned();
                    let width = ui.available_width();
                    let (rect, _) = ui.allocate_exact_size(vec2(width, 56.), Sense::hover());
                    let painter = ui.painter().clone();
                    paint_tile(
                        &painter,
                        Rect::from_center_size(
                            pos2(rect.left() + 27., rect.center().y),
                            Vec2::splat(30.),
                        ),
                        Icon::Doc,
                        YELLOW,
                    );
                    let text_x = rect.left() + 52.;
                    let text_w = (width - 52. - 116.).max(80.);
                    let name_area =
                        Rect::from_min_size(pos2(text_x, rect.top() + 8.), vec2(text_w, 24.));
                    let galley = widgets::fitted(&painter, &name, regular(14.), TEXT, text_w);
                    painter.galley(pos2(name_area.left(), name_area.top()), galley, TEXT);
                    let drag = ui
                        .interact(
                            Rect::from_min_max(rect.min, pos2(name_area.right(), rect.bottom())),
                            ui.id().with("file-drag"),
                            Sense::drag(),
                        )
                        .on_hover_cursor(CursorIcon::Grab)
                        .on_hover_text(p.to_string_lossy().into_owned());
                    drag.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, &name));
                    if drag.drag_started() && native::drag_file(self.h, &p).is_err() {
                        self.notice = "Drag failed. Use Copy file instead.".into();
                    }
                    let (sub, sub_color) = if let Ok(meta) = p.metadata() {
                        (
                            format!(
                                "{:.1} KiB   ·   Saved locally   ·   Drag to copy",
                                meta.len() as f64 / 1024.
                            ),
                            TEXT_3,
                        )
                    } else {
                        ("File missing. Add it again.".to_owned(), RED)
                    };
                    let sg = widgets::fitted(&painter, &sub, regular(11.5), sub_color, text_w);
                    painter.galley(pos2(text_x, rect.top() + 32.), sg, sub_color);
                    let cy = rect.center().y;
                    let exists = p.exists();
                    if exists
                        && widgets::round_button_at(
                            ui,
                            Rect::from_center_size(pos2(rect.right() - 91., cy), Vec2::splat(28.)),
                            Icon::Copy,
                            "Copy file",
                            CARD_HI,
                            ACCENT,
                        )
                    {
                        self.notice = if native::copy_file(self.h, &p) {
                            "File copied. Paste it in the destination."
                        } else {
                            "Clipboard busy. Try copying again."
                        }
                        .into();
                    }
                    if exists
                        && widgets::round_button_at(
                            ui,
                            Rect::from_center_size(pos2(rect.right() - 59., cy), Vec2::splat(28.)),
                            Icon::Link,
                            "Copy path",
                            CARD_HI,
                            TEXT_2,
                        )
                    {
                        ui.ctx().copy_text(p.to_string_lossy().into_owned());
                    }
                    if widgets::round_button_at(
                        ui,
                        Rect::from_center_size(pos2(rect.right() - 27., cy), Vec2::splat(28.)),
                        Icon::Trash,
                        "Delete shelf copy",
                        CARD_HI,
                        RED,
                    ) {
                        remove = Some(i);
                    }
                });
            }
        });
        if let Some(i) = remove {
            self.shelf.confirm = Some(self.shelf.files[i].clone());
        }
    }
    pub fn clipboard(&mut self, ui: &mut Ui) {
        if self.state["clipboard"] != true {
            theme::empty_state(
                ui,
                Icon::Copy,
                "Keep recent text",
                "Save up to 20 copies in memory until you quit. Unmarked passwords and private text may be included. Pause before copying sensitive text.",
                8.,
            );
            ui.add_space(14.);
            ui.vertical_centered(|ui| {
                if widgets::fired(&widgets::button(ui, "Enable history", Kind::Primary)) {
                    if native::listen(self.h, true) {
                        self.state["clipboard"] = json!(true);
                    } else {
                        self.notice = "Windows could not enable history. Try again.".into();
                    }
                }
            });
            return;
        }
        let mut pause_toggle = false;
        let mut clear_all = false;
        let mut turn_off = false;
        theme::title_row(ui, "Clipboard", |ui| {
            if !self.clips.is_empty()
                && !self.confirm_clear
                && widgets::fired(&widgets::button(ui, "Clear", Kind::Plain))
            {
                clear_all = true;
            }
        });
        ui.add_space(4.);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.;
            if widgets::fired(&widgets::button(
                ui,
                if self.paused { "Resume" } else { "Pause" },
                Kind::Secondary,
            )) {
                pause_toggle = true;
            }
            ui.add_space(2.);
            let (rect, _) = ui.allocate_exact_size(vec2(8., 8.), Sense::hover());
            ui.painter().circle_filled(
                rect.center(),
                3.5,
                if self.paused { ORANGE } else { GREEN },
            );
            ui.label(plain(
                if self.paused {
                    "History paused"
                } else {
                    "Collecting copies"
                },
                12.5,
                TEXT_2,
            ));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::fired(&widgets::button(
                    ui,
                    "Turn off and clear",
                    Kind::DestructivePlain,
                )) {
                    turn_off = true;
                }
            });
        });
        if pause_toggle && native::listen(self.h, self.paused) {
            self.paused = !self.paused;
        }
        if turn_off {
            native::listen(self.h, false);
            self.clips.clear();
            self.state["clipboard"] = json!(false);
            self.paused = false;
            self.confirm_clear = false;
            return;
        }
        if clear_all {
            self.confirm_clear = true;
        }
        if self.confirm_clear {
            ui.add_space(8.);
            let mut confirm = false;
            let mut cancel = false;
            Frame::new()
                .fill(CARD)
                .corner_radius(CornerRadius::same(14))
                .inner_margin(Margin::symmetric(14, 9))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(plain("Clear all copied text?", 13.5, TEXT));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if widgets::fired(&widgets::button(
                                ui,
                                "Confirm clear",
                                Kind::Destructive,
                            )) {
                                confirm = true;
                            }
                            if widgets::fired(&widgets::button(ui, "Cancel", Kind::Plain)) {
                                cancel = true;
                            }
                        });
                    });
                });
            if confirm {
                self.clips.clear();
                self.confirm_clear = false;
            } else if cancel {
                self.confirm_clear = false;
            }
        }
        if self.clips.is_empty() {
            theme::empty_state(
                ui,
                Icon::Doc,
                "No copied text yet",
                if self.paused {
                    "History paused. Resume to collect new text."
                } else {
                    "Copy text to see it here."
                },
                22.,
            );
            return;
        }
        ui.add_space(10.);
        let width = ui.available_width();
        let mut delete = None;
        let mut copy: Option<String> = None;
        widgets::grouped(ui, |ui| {
            for (i, text) in self.clips.iter().enumerate() {
                if i > 0 {
                    widgets::separator(ui, 12.);
                }
                ui.push_id(i, |ui| {
                    let max_w = (width - 98.).max(80.);
                    let mut job = text::LayoutJob::simple(text.clone(), regular(13.5), TEXT, max_w);
                    job.wrap.max_rows = 3;
                    job.wrap.overflow_character = Some('…');
                    job.wrap.break_anywhere = true;
                    let galley = ui.painter().layout_job(job);
                    let row_h = (galley.size().y + 20.).max(52.);
                    let (rect, resp) = ui.allocate_exact_size(vec2(width, row_h), Sense::hover());
                    let snippet: String = text.chars().take(120).collect();
                    resp.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, &snippet));
                    let p = ui.painter().clone();
                    p.galley(
                        pos2(rect.left() + 14., rect.center().y - galley.size().y * 0.5),
                        galley,
                        TEXT,
                    );
                    let cy = rect.center().y;
                    if widgets::round_button_at(
                        ui,
                        Rect::from_center_size(pos2(rect.right() - 60., cy), Vec2::splat(28.)),
                        Icon::Copy,
                        "Copy",
                        CARD_HI,
                        ACCENT,
                    ) {
                        copy = Some(text.clone());
                    }
                    if widgets::round_button_at(
                        ui,
                        Rect::from_center_size(pos2(rect.right() - 26., cy), Vec2::splat(28.)),
                        Icon::Trash,
                        "Delete",
                        CARD_HI,
                        RED,
                    ) {
                        delete = Some(i);
                    }
                });
            }
        });
        if let Some(text) = copy {
            ui.ctx().copy_text(text);
        }
        if let Some(i) = delete {
            self.clips.remove(i);
        }
    }
    pub fn page_order(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let mut open = self.ordering;
        Frame::new()
            .fill(CARD)
            .corner_radius(CornerRadius::same(RADIUS_CARD))
            .inner_margin(Margin::symmetric(14, 0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 0.;
                let width = ui.available_width();
                let (rect, resp) = ui.allocate_exact_size(vec2(width, 36.), Sense::click());
                let key = resp.has_focus()
                    && ui.input(|i| i.key_pressed(Key::Space) || i.key_pressed(Key::Enter));
                let clicked = widgets::fired(&resp) || key;
                if resp.clicked() && !key {
                    resp.surrender_focus();
                }
                let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                let p = ui.painter().clone();
                let hover = tween(&ctx, resp.id.with("hover"), resp.hovered(), 0.1);
                if hover > 0.01 {
                    p.rect_filled(
                        rect.expand2(vec2(10., 0.)),
                        CornerRadius::same(8),
                        Color32::from_white_alpha((hover * 12.) as u8),
                    );
                }
                if resp.has_focus() {
                    p.rect_stroke(
                        rect.expand2(vec2(2., -3.)),
                        CornerRadius::same(9),
                        Stroke::new(2_f32, ACCENT),
                        StrokeKind::Inside,
                    );
                }
                paint_tile(
                    &p,
                    Rect::from_center_size(
                        pos2(rect.left() + 13., rect.center().y),
                        Vec2::splat(26.),
                    ),
                    Icon::List,
                    TRACK,
                );
                let title = ctx.fonts_mut(|f| {
                    f.layout_no_wrap("Page order and visibility".into(), semi(14.), TEXT)
                });
                p.galley(
                    pos2(rect.left() + 34., rect.center().y - title.size().y * 0.5),
                    title,
                    TEXT,
                );
                let shown = self.pages().len();
                let summary = ctx.fonts_mut(|f| {
                    f.layout_no_wrap(
                        if open {
                            "Drag to reorder".into()
                        } else {
                            format!("{shown} shown")
                        },
                        regular(12.5),
                        TEXT_3,
                    )
                });
                icons::draw(
                    &p,
                    if open {
                        Icon::ChevronUp
                    } else {
                        Icon::ChevronDown
                    },
                    pos2(rect.right() - 7., rect.center().y),
                    13.,
                    TEXT_2,
                );
                p.galley(
                    pos2(
                        rect.right() - 22. - summary.size().x,
                        rect.center().y - summary.size().y * 0.5,
                    ),
                    summary,
                    TEXT_3,
                );
                if clicked {
                    open = !open;
                }
                resp.widget_info(|| {
                    WidgetInfo::selected(
                        WidgetType::Button,
                        true,
                        open,
                        "Page order and visibility",
                    )
                });
                if self.ordering {
                    widgets::separator(ui, 0.);
                    let mut order = self.state["pages"].as_array().unwrap().clone();
                    order.retain(|p| *p != 10);
                    let top = ui.cursor().top();
                    let mut preview = None;
                    for (i, val) in order.iter().enumerate() {
                        let n = val.as_u64().unwrap_or(0) as usize;
                        if n >= NAMES.len() {
                            continue;
                        }
                        ui.push_id(n, |ui| {
                            let width = ui.available_width();
                            let (rect, _) =
                                ui.allocate_exact_size(vec2(width, 30.), Sense::hover());
                            let p = ui.painter().clone();
                            paint_tile(
                                &p,
                                Rect::from_center_size(
                                    pos2(rect.left() + 13., rect.center().y),
                                    Vec2::splat(21.),
                                ),
                                page_icon(n),
                                TRACK,
                            );
                            let name = if strip::group(n) == NAMES[n] {
                                NAMES[n].to_owned()
                            } else {
                                format!("{}   /   {}", strip::group(n), NAMES[n])
                            };
                            let galley = widgets::fitted(
                                &p,
                                &name,
                                regular(14.),
                                TEXT,
                                (width - 32. - 132.).max(80.),
                            );
                            p.galley(
                                pos2(rect.left() + 32., rect.center().y - galley.size().y * 0.5),
                                galley,
                                TEXT,
                            );
                            let hidden_val = json!(n);
                            let mut visible = !self.state["hidden"]
                                .as_array()
                                .unwrap()
                                .contains(&hidden_val);
                            let toggle_rect = Rect::from_center_size(
                                pos2(rect.right() - 34., rect.center().y),
                                vec2(46., 28.),
                            );
                            let changed = ui
                                .scope_builder(
                                    UiBuilder::new()
                                        .max_rect(toggle_rect)
                                        .layout(Layout::centered_and_justified(Direction::TopDown)),
                                    |ui| {
                                        ui.add_enabled_ui(
                                            n != 10
                                                && n != HOME
                                                && !(n == TASKBAR
                                                    && self.state["hideTaskbar"] == true),
                                            |ui| widgets::toggle(ui, &mut visible, NAMES[n]),
                                        )
                                        .inner
                                    },
                                )
                                .inner
                                .changed();
                            if changed {
                                let hidden = self.state["hidden"].as_array_mut().unwrap();
                                if visible {
                                    hidden.retain(|v| *v != hidden_val);
                                } else {
                                    hidden.push(hidden_val);
                                }
                            }
                            let mut zone = rect;
                            zone.max.x -= 67.;
                            let drag = ui
                                .interact(zone, ui.id().with("reorder"), Sense::drag())
                                .on_hover_cursor(CursorIcon::Grab);
                            let center = zone.right_center() - vec2(13., 0.);
                            for dy in [-4., 0., 4.] {
                                p.line_segment(
                                    [center + vec2(-8., dy), center + vec2(8., dy)],
                                    Stroke::new(1.6_f32, TEXT_2),
                                );
                            }
                            if drag.hovered() || drag.dragged() {
                                p.rect_filled(zone, 6, Color32::from_white_alpha(16));
                            }
                            if drag.dragged() || drag.drag_stopped() {
                                if let Some(pos) = ui.input(|input| input.pointer.interact_pos()) {
                                    let to = (((pos.y - top) / 31.).floor() as usize)
                                        .min(order.len() - 1);
                                    if drag.drag_stopped() {
                                        if to != i && ui.clip_rect().contains(pos) {
                                            let pages = self.state["pages"].as_array_mut().unwrap();
                                            pages.retain(|p| *p != 10);
                                            let moved = pages.remove(i);
                                            pages.insert(to, moved);
                                            pages.push(json!(10));
                                            ctx.request_repaint();
                                        }
                                    } else {
                                        preview = Some((
                                            n,
                                            pos,
                                            top + (to + usize::from(to > i)) as f32 * 31.,
                                        ));
                                    }
                                }
                            }
                        });
                        if i + 1 < order.len() {
                            widgets::separator(ui, 30.);
                        }
                    }
                    if let Some((n, pos, y)) = preview {
                        let p = ui.painter();
                        p.line_segment(
                            [pos2(rect.left(), y), pos2(rect.right(), y)],
                            Stroke::new(2_f32, ACCENT),
                        );
                        let center =
                            pos2(pos.x.clamp(rect.left() + 90., rect.right() - 90.), pos.y);
                        p.rect_filled(
                            Rect::from_center_size(center, vec2(180., 28.)),
                            9,
                            BLUE_FILL,
                        );
                        p.text(center, Align2::CENTER_CENTER, NAMES[n], semi(13.), TEXT);
                    }
                    ui.add_space(3.);
                }
            });
        if open != self.ordering {
            self.ordering = open;
            ui.ctx().request_repaint();
        }
    }
    pub fn notification_settings(&mut self, ui: &mut Ui, panel: &Context) {
        widgets::grouped(ui, |ui| {
            widgets::row(ui, 48., |ui| {
                ui.add_space(12.);
                theme::tile(ui, Icon::Info, TRACK, 26.);
                ui.allocate_ui_with_layout(vec2(300., 36.), Layout::top_down(Align::Min), |ui| {
                    ui.label(strong("Notifications", 14., TEXT));
                    ui.label(plain(
                        "Show Windows previews and supported replies.",
                        12.,
                        TEXT_2,
                    ));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_space(12.);
                    let mut on = self.state["notifications"] == true;
                    if widgets::toggle(ui, &mut on, "Show Windows notifications").changed() {
                        self.state["notifications"] = json!(on);
                    }
                    if widgets::fired(&widgets::button(ui, "Preview", Kind::Plain)) {
                        self.set_open(panel, false);
                        self.notifications.preview();
                        panel.request_repaint();
                    }
                });
            });
            if let Some(error) = self.notifications.error {
                theme::notice_plain(ui, error);
            }
        });
    }
    pub fn general_settings(&mut self, ui: &mut Ui) {
        let d = self.display();
        let mut chosen_monitor: Option<String> = None;
        widgets::grouped(ui, |ui| {
            widgets::row(ui, 44., |ui| {
                ui.add_space(12.);
                theme::tile(ui, Icon::Monitor, TRACK, 26.);
                ui.add_space(2.);
                ui.label(strong("Monitor", 14., TEXT));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_space(12.);
                    let current = self
                        .monitors
                        .iter()
                        .find(|m| m.id == d.id)
                        .map(|m| m.name.clone())
                        .unwrap_or_else(|| d.name.clone());
                    let mut picked: Option<String> = None;
                    widgets::select(
                        ui,
                        "monitor-select",
                        270.,
                        &current,
                        self.monitors.len(),
                        |ui| {
                            for m in &self.monitors {
                                if widgets::option(ui, &m.name, m.id == d.id) {
                                    picked = Some(m.name.clone());
                                    return true;
                                }
                            }
                            false
                        },
                    );
                    if let Some(name) = picked {
                        chosen_monitor = Some(name);
                    }
                });
            });
            widgets::separator(ui, 48.);
            widgets::row(ui, 44., |ui| {
                ui.add_space(12.);
                theme::tile(ui, Icon::Keyboard, TRACK, 26.);
                ui.add_space(2.);
                ui.label(strong("Global shortcut", 14., TEXT));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_space(12.);
                    let mut idx = match self.state["key"].as_u64().unwrap_or(32) {
                        78 => 1,
                        82 => 2,
                        73 => 3,
                        _ => 0,
                    };
                    if let Some(i) =
                        widgets::segmented(ui, "shortcut-keys", &["Space", "N", "R", "I"], &mut idx)
                    {
                        let code = [32u32, 78, 82, 73][i];
                        if native::hotkey(self.h, code) {
                            self.state["key"] = json!(code);
                            self.key_ok = true;
                        } else {
                            self.key_ok = native::hotkey(
                                self.h,
                                self.state["key"].as_u64().unwrap_or(32) as u32,
                            );
                            self.notice = "Shortcut in use. Choose another key.".into();
                        }
                    }
                    ui.label(plain("Ctrl + Alt +", 12.5, TEXT_2));
                });
            });
            widgets::separator(ui, 48.);
            widgets::row(ui, 44., |ui| {
                ui.add_space(12.);
                theme::tile(ui, Icon::Power, TRACK, 26.);
                ui.add_space(2.);
                ui.label(plain("Start Ravenotch when I sign in", 14., TEXT));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_space(12.);
                    let mut login = self.state["login"] == true;
                    if widgets::toggle(ui, &mut login, "Start Ravenotch when I sign in").changed() {
                        if native::login(login) {
                            self.state["login"] = json!(login);
                        } else {
                            self.notice =
                                "Windows blocked the change. Check startup permissions.".into();
                        }
                    }
                });
            });
        });
        if let Some(name) = chosen_monitor {
            self.state["monitor"] = json!(name);
            self.layout = (0, 0, 0);
        }
    }
    pub fn online_settings(&mut self, ui: &mut Ui) {
        self.switches(
            ui,
            "ChatGPT",
            &[
                ("chatgptUsage", "Show remaining allowance via Codex"),
                ("usageLeft", "Place the indicator on the left"),
            ],
        );
        ui.label(plain("Codex checks your limits every five minutes. Click the percentage to see reset times or refresh.", 13., TEXT_2));
        if self.state["chatgptUsage"] == true {
            ui.label(plain(self.usage.details(), 13., TEXT));
        }
        if self.state["chatgptUsage"] == true
            && !self.usage.checking()
            && widgets::fired(&widgets::button(
                ui,
                "Sign in with ChatGPT via Codex",
                Kind::Secondary,
            ))
        {
            self.usage.sign_in();
            ui.ctx().request_repaint_after(Duration::from_secs(1));
        }
        let mut revoke: Option<usize> = None;
        widgets::grouped(ui, |ui| {
            let entries = [
                (0usize, "translation", "MyMemory translation", Icon::Globe),
                (1, "weather", "Open-Meteo weather", Icon::CloudSun),
                (
                    2,
                    "lyrics",
                    if self.state["autoLyrics"] == true {
                        "LRCLIB · Automatic lyrics"
                    } else {
                        "LRCLIB lyrics"
                    },
                    Icon::Music,
                ),
            ];
            for (pos, (i, key, label, icon)) in entries.into_iter().enumerate() {
                if pos > 0 {
                    widgets::separator(ui, 50.);
                }
                let on = self.state[key] == true;
                widgets::row(ui, 40., |ui| {
                    ui.add_space(12.);
                    theme::tile(ui, icon, TRACK, 24.);
                    ui.add_space(6.);
                    ui.label(plain(label, 14., TEXT));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_space(10.);
                        if on {
                            if widgets::fired(&widgets::button(
                                ui,
                                "Revoke",
                                Kind::DestructivePlain,
                            )) {
                                revoke = Some(i);
                            }
                        } else {
                            ui.add_space(4.);
                            ui.label(plain("Off", 13., TEXT_3));
                        }
                    });
                });
            }
        });
        if self.state["autoLyrics"] != true {
            ui.add_space(8.);
            ui.label(plain("Auto lyrics sends titles and artists from Spotify and likely YouTube music sessions to LRCLIB. Browser detection can be imperfect.",13.,TEXT_2));
            if widgets::fired(&widgets::button(ui, "Enable auto lyrics", Kind::Tinted)) {
                self.enable_auto_lyrics();
            }
        }
        if let Some(i) = revoke {
            let keys = ["translation", "weather", "lyrics"];
            self.state[keys[i]] = json!(false);
            self.web.reset(i);
            if i == 2 {
                self.web.clear_lyric_cache();
                self.state["autoLyrics"] = json!(false);
                if !self.web.local_lyrics {
                    self.lyric_lines.clear();
                }
            }
        }
    }
}
