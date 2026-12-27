use super::*;
use crate::icons::Icon;

pub struct Agenda {
    date: NaiveDate,
    text: String,
    dated: bool,
    editing: Option<usize>,
    remove: Option<usize>,
    event: bool,
}
impl Default for Agenda {
    fn default() -> Self {
        Self {
            date: Local::now().date_naive(),
            text: String::new(),
            dated: false,
            editing: None,
            remove: None,
            event: false,
        }
    }
}
impl Agenda {
    pub fn select_date(&mut self, date: NaiveDate) {
        self.switch();
        self.date = date;
    }
    pub fn switch(&mut self) {
        self.editing = None;
        self.text.clear();
        self.remove = None;
        self.event = false;
        self.dated = false;
    }
}
fn advance(s: &mut Value, finished: bool) {
    let phase = s["phase"].as_u64().unwrap_or(0);
    let next = if phase == 0 {
        let mut count = s["completed"].as_u64().unwrap_or(0);
        if finished {
            count += 1;
        }
        let long = count >= s["rounds"].as_u64().unwrap_or(4);
        s["completed"] = json!(if long { 0 } else { count });
        if long {
            2
        } else {
            1
        }
    } else {
        0
    };
    s["phase"] = json!(next);
    s["remaining"] = json!(s["durations"][next].as_i64().unwrap_or(5) * 60);
    s["end"] = json!(0);
    s["paused"] = json!(false);
}

enum ItemAction {
    None,
    ToggleDone(bool),
    Edit,
    AskDelete,
    Keep,
    ConfirmDelete,
}

#[allow(clippy::too_many_arguments)]
fn draw_item_row(
    ui: &mut Ui,
    name: &str,
    is_event: bool,
    done: bool,
    due: Option<&str>,
    confirming: bool,
    actions: bool,
) -> ItemAction {
    let mut action = ItemAction::None;
    widgets::row(ui, 42., |ui| {
        ui.add_space(10.);
        if is_event {
            let (rect, _) = ui.allocate_exact_size(vec2(24., 24.), Sense::hover());
            ui.painter().rect_filled(
                Rect::from_center_size(rect.center(), vec2(3., 18.)),
                CornerRadius::same(2),
                ORANGE,
            );
        } else {
            let mut value = done;
            if widgets::check(ui, &mut value, name).changed() {
                action = ItemAction::ToggleDone(value);
            }
        }
        let color = if is_event {
            TEXT
        } else if done {
            TEXT_3
        } else {
            TEXT
        };
        let font = if is_event { semi(14.) } else { regular(14.) };
        if !actions {
            ui.add(Label::new(RichText::new(name.to_owned()).font(font).color(color)).truncate());
            return;
        }
        if confirming {
            let avail = ui.available_width();
            let text_w = (avail - 260.).max(48.);
            ui.allocate_ui_with_layout(
                vec2(text_w, 24.),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.add(
                        Label::new(RichText::new(name.to_owned()).font(font).color(color))
                            .truncate(),
                    )
                    .on_hover_text(name);
                },
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(10.);
                if widgets::fired(&widgets::button(ui, "Delete", Kind::DestructivePlain)) {
                    action = ItemAction::ConfirmDelete;
                }
                if widgets::fired(&widgets::button(ui, "Keep", Kind::Plain)) {
                    action = ItemAction::Keep;
                }
                if avail > 350. {
                    ui.label(plain("Delete this item?", 12.5, TEXT_2));
                }
            });
        } else {
            let avail = ui.available_width();
            let due_w = if due.is_some() { 82. } else { 0. };
            let text_w = (avail - 82. - due_w).max(48.);
            ui.allocate_ui_with_layout(
                vec2(text_w, 24.),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.add(
                        Label::new(RichText::new(name.to_owned()).font(font).color(color))
                            .truncate(),
                    )
                    .on_hover_text(name);
                },
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(10.);
                let del = widgets::icon_button_colored(ui, Icon::Trash, "Delete item", 28., RED)
                    .on_hover_text("Delete");
                if widgets::fired(&del) {
                    action = ItemAction::AskDelete;
                }
                let edit = widgets::icon_button_colored(ui, Icon::Pencil, "Edit item", 28., TEXT_2)
                    .on_hover_text("Edit");
                if widgets::fired(&edit) {
                    action = ItemAction::Edit;
                }
                if let Some(due) = due {
                    ui.add_space(2.);
                    ui.label(plain(due.to_owned(), 12., TEXT_3));
                }
            });
        }
    });
    action
}

fn short_date(s: &str) -> Option<String> {
    s.parse::<NaiveDate>()
        .ok()
        .map(|d| d.format("%a, %d %b").to_string())
}

impl App {
    pub fn agenda_ui(&mut self, ui: &mut Ui) {
        if self.page == 0 {
            ui.spacing_mut().item_spacing.x = 15.;
            ui.columns(2, |cols| {
                cols[0].spacing_mut().item_spacing.x = 5.;
                cols[1].spacing_mut().item_spacing.x = 6.;
                self.month_grid(&mut cols[0]);
                self.agenda_items(&mut cols[1], true);
            });
        } else {
            self.agenda_items(ui, false);
        }
    }
    fn month_grid(&mut self, ui: &mut Ui) {
        let a = &mut self.agenda;
        ui.horizontal(|ui| {
            ui.label(strong(a.date.format("%B %Y").to_string(), 17., TEXT));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.;
                if widgets::fired(&widgets::button(ui, "Today", Kind::Plain)) {
                    a.date = Local::now().date_naive();
                }
                if widgets::fired(
                    &widgets::icon_button(ui, Icon::ChevronRight, "Next month", 28.)
                        .on_hover_text("Next month"),
                ) {
                    a.date = a
                        .date
                        .checked_add_months(chrono::Months::new(1))
                        .unwrap_or(a.date);
                }
                if widgets::fired(
                    &widgets::icon_button(ui, Icon::ChevronLeft, "Previous month", 28.)
                        .on_hover_text("Previous month"),
                ) {
                    a.date = a
                        .date
                        .checked_sub_months(chrono::Months::new(1))
                        .unwrap_or(a.date);
                }
            });
        });
        ui.add_space(3.);
        widgets::card(ui, |ui| {
            let w = ui.available_width() / 7.;
            let (head, _) = ui.allocate_exact_size(vec2(w * 7., 16.), Sense::hover());
            for (i, name) in ["MON", "TUE", "WED", "THU", "FRI", "SAT", "SUN"]
                .iter()
                .enumerate()
            {
                let galley = ui
                    .ctx()
                    .fonts_mut(|f| f.layout_no_wrap((*name).to_owned(), semi(10.5), TEXT_3));
                let center = pos2(head.left() + (i as f32 + 0.5) * w, head.center().y);
                ui.painter()
                    .galley(center - galley.size() * 0.5, galley, TEXT_3);
            }
            let first = a.date.with_day(1).unwrap();
            let off = first.weekday().num_days_from_monday() as i32;
            let days = (28..=31)
                .rev()
                .find(|&d| first.with_day(d).is_some())
                .unwrap();
            let rows = ((off + days as i32 + 6) / 7) as f32;
            let cell_h = 29.;
            let (grid, _) = ui.allocate_exact_size(vec2(w * 7., rows * cell_h), Sense::hover());
            let today = Local::now().date_naive();
            let mut chosen: Option<NaiveDate> = None;
            for day in 1..=31u32 {
                let Some(date) = first.with_day(day) else {
                    break;
                };
                let idx = off + day as i32 - 1;
                let col = (idx % 7) as f32;
                let row = (idx / 7) as f32;
                let center = grid.min + vec2((col + 0.5) * w, row * cell_h + cell_h * 0.5);
                let hit = Rect::from_center_size(center, vec2(w.min(42.), cell_h));
                let id = ui.id().with(("cal-day", day));
                let resp = ui
                    .interact(hit, id, Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand);
                let key = resp.has_focus()
                    && ui.input(|i| i.key_pressed(Key::Space) || i.key_pressed(Key::Enter));
                let clicked = widgets::fired(&resp);
                if resp.clicked() && !key {
                    resp.surrender_focus();
                }
                let selected = a.date == date;
                let is_today = date == today;
                let p = ui.painter().clone();
                let hover = tween(&ctx_id(ui), resp.id.with("h"), resp.hovered(), 0.1);
                if !selected && hover > 0.01 {
                    p.circle_filled(center, 13., Color32::from_white_alpha((hover * 18.) as u8));
                }
                if selected {
                    p.circle_filled(center, 13., BLUE_FILL);
                }
                let color = if selected {
                    TEXT
                } else if is_today {
                    ACCENT
                } else {
                    TEXT
                };
                let font = if selected || is_today {
                    semi(13.5)
                } else {
                    regular(13.5)
                };
                let galley = p.layout_no_wrap(day.to_string(), font, color);
                p.galley(center - galley.size() * 0.5 + vec2(0., -0.5), galley, color);
                let key_date = date.to_string();
                if self.state["items"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|v| v["date"] == key_date && v["done"] != true)
                {
                    p.circle_filled(
                        center + vec2(0., 11.),
                        1.8,
                        if selected { TEXT } else { ACCENT },
                    );
                }
                if resp.has_focus() {
                    p.circle_stroke(
                        center,
                        14.,
                        Stroke::new(2_f32, if selected { TEXT } else { ACCENT }),
                    );
                }
                let label = date.format("%A, %d %B %Y").to_string();
                resp.widget_info(|| {
                    WidgetInfo::selected(WidgetType::Button, true, selected, &label)
                });
                if clicked || key {
                    chosen = Some(date);
                }
            }
            if let Some(date) = chosen {
                a.date = date;
            }
        });
    }
    fn agenda_items(&mut self, ui: &mut Ui, calendar: bool) {
        let a = &mut self.agenda;
        let day = a.date.to_string();
        if !calendar {
            theme::large_title(ui, "Tasks");
            ui.add_space(4.);
            let mut dated = a.dated;
            let date_text = short_date(&day).unwrap_or_else(|| day.clone());
            let mut toggled = false;
            let frame = Frame::new()
                .fill(CARD)
                .corner_radius(CornerRadius::same(RADIUS_CARD))
                .inner_margin(Margin::symmetric(0, 0));
            frame.show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 0.;
                widgets::row(ui, 44., |ui| {
                    ui.add_space(12.);
                    theme::tile(ui, Icon::Calendar, RED, 26.);
                    ui.add_space(4.);
                    ui.label(strong("Due date", 14., TEXT));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_space(12.);
                        if widgets::toggle(ui, &mut dated, "Due date").changed() {
                            toggled = true;
                        }
                        if dated {
                            ui.add_space(6.);
                            ui.label(plain(date_text.clone(), 13., TEXT_2));
                        }
                    });
                });
                if dated {
                    widgets::separator(ui, 50.);
                    widgets::row(ui, 40., |ui| {
                        ui.add_space(50.);
                        if widgets::fired(
                            &widgets::icon_button(ui, Icon::ChevronLeft, "Previous day", 28.)
                                .on_hover_text("Previous day"),
                        ) {
                            a.date = a.date.pred_opt().unwrap_or(a.date);
                        }
                        ui.label(strong(
                            a.date.format("%a, %d %b %Y").to_string(),
                            13.5,
                            TEXT,
                        ));
                        if widgets::fired(
                            &widgets::icon_button(ui, Icon::ChevronRight, "Next day", 28.)
                                .on_hover_text("Next day"),
                        ) {
                            a.date = a.date.succ_opt().unwrap_or(a.date);
                        }
                    });
                }
            });
            if toggled {
                a.dated = dated;
            }
            ui.add_space(8.);
        }
        if calendar {
            ui.horizontal(|ui| {
                ui.label(strong(a.date.format("%a, %d %b").to_string(), 15., TEXT));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if a.editing.is_none() {
                        let mut kind = usize::from(a.event);
                        if widgets::segmented(ui, "agenda-kind", &["Task", "Event"], &mut kind)
                            .is_some()
                        {
                            a.event = kind == 1;
                        }
                    }
                });
            });
            ui.add_space(8.);
        }
        let is_event = a.event;
        let action = if a.editing.is_some() { "Save" } else { "Add" };
        let label_width = ui
            .painter()
            .layout_no_wrap(action.into(), semi(13.), TEXT)
            .size()
            .x;
        let field_width = (ui.available_width() - label_width.ceil() - 36.).max(110.);
        let hint = match (calendar, a.editing.is_some(), is_event) {
            (true, false, true) => "New event",
            (true, false, false) => "New task",
            (_, _, true) => "Event title",
            _ => "New task",
        };
        let input = ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.;
            let response = widgets::field(ui, "agenda-title", &mut a.text, hint, field_width, 200);
            let enter = response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            let clicked = widgets::fired(&widgets::button(ui, action, Kind::Primary));
            clicked || enter
        });
        if input.inner && !a.text.trim().is_empty() {
            let items = self.state["items"].as_array_mut().unwrap();
            let mut item = json!({
                "name": a.text.trim(),
                "date": if calendar || a.dated { a.date.to_string() } else { String::new() },
                "event": is_event,
                "done": false,
                "id": Local::now().timestamp_micros()
            });
            if let Some(i) = a.editing.take() {
                if i < items.len() {
                    item["id"] = items[i]["id"].clone();
                    item["done"] = items[i]["done"].clone();
                    items[i] = item;
                }
            } else {
                items.push(item);
            }
            a.text.clear();
            if !calendar {
                a.event = false;
            }
        }
        if a.editing.is_some() {
            ui.add_space(4.);
            ui.horizontal(|ui| {
                ui.add_space(4.);
                ui.label(plain("Editing an existing item", 12., TEXT_3));
                if widgets::fired(&widgets::button(ui, "Cancel", Kind::Plain)) {
                    a.editing = None;
                    a.text.clear();
                    if !calendar {
                        a.event = false;
                    }
                }
            });
        }
        let items = self.state["items"].as_array_mut().unwrap();
        let mut remove = None;
        if calendar {
            let indices: Vec<usize> = items
                .iter()
                .enumerate()
                .filter(|(_, item)| item["date"] == day)
                .map(|(i, _)| i)
                .collect();
            if indices.is_empty() {
                ui.add_space(12.);
                ui.horizontal(|ui| {
                    ui.add_space(4.);
                    theme::icon(ui, Icon::Calendar, 15., TEXT_3);
                    ui.label(plain("No events or tasks for this day.", 13., TEXT_2));
                });
            } else {
                ui.add_space(10.);
                widgets::grouped(ui, |ui| {
                    for (pos, &i) in indices.iter().enumerate() {
                        if pos > 0 {
                            widgets::separator(ui, 44.);
                        }
                        ui.push_id(i, |ui| {
                            let item = &mut items[i];
                            let name = item["name"].as_str().unwrap_or("").to_owned();
                            let is_event = item["event"] == true;
                            let done = item["done"] == true;
                            let date = item["date"].as_str().unwrap_or("").to_owned();
                            let action = draw_item_row(
                                ui,
                                &name,
                                is_event,
                                done,
                                None,
                                a.remove == Some(i),
                                a.editing.is_none(),
                            );
                            match action {
                                ItemAction::ToggleDone(v) => item["done"] = json!(v),
                                ItemAction::AskDelete => a.remove = Some(i),
                                ItemAction::Keep => a.remove = None,
                                ItemAction::ConfirmDelete => remove = Some(i),
                                ItemAction::Edit => {
                                    a.text = name;
                                    a.event = is_event;
                                    a.editing = Some(i);
                                    if let Ok(d) = date.parse() {
                                        a.date = d;
                                    }
                                    a.remove = None;
                                }
                                ItemAction::None => {}
                            }
                        });
                    }
                });
            }
        } else {
            let open: Vec<usize> = items
                .iter()
                .enumerate()
                .filter(|(_, item)| item["event"] != true && item["done"] != true)
                .map(|(i, _)| i)
                .collect();
            let events: Vec<usize> = items
                .iter()
                .enumerate()
                .filter(|(_, item)| item["event"] == true)
                .map(|(i, _)| i)
                .collect();
            let completed: Vec<usize> = items
                .iter()
                .enumerate()
                .filter(|(_, item)| item["event"] != true && item["done"] == true)
                .map(|(i, _)| i)
                .collect();
            if open.is_empty() && events.is_empty() && completed.is_empty() {
                theme::empty_state(
                    ui,
                    Icon::CheckCircle,
                    "No tasks yet",
                    "Add a task above. Turn on Due date to pin it to a day.",
                    20.,
                );
            }
            let sections: [(&str, &Vec<usize>); 3] = [
                ("Tasks", &open),
                ("Events", &events),
                ("Completed", &completed),
            ];
            let many = sections.iter().filter(|(_, v)| !v.is_empty()).count() > 1;
            let mut first_section = true;
            for (title, list) in sections {
                if list.is_empty() {
                    continue;
                }
                if many {
                    if !first_section {
                        ui.add_space(4.);
                    }
                    theme::section_label(ui, title);
                    ui.add_space(4.);
                } else {
                    ui.add_space(10.);
                }
                first_section = false;
                widgets::grouped(ui, |ui| {
                    for (pos, &i) in list.iter().enumerate() {
                        if pos > 0 {
                            widgets::separator(ui, 44.);
                        }
                        ui.push_id(("task", i), |ui| {
                            let item = &mut items[i];
                            let name = item["name"].as_str().unwrap_or("").to_owned();
                            let is_event = item["event"] == true;
                            let done = item["done"] == true;
                            let date_raw = item["date"].as_str().unwrap_or("").to_owned();
                            let due = short_date(&date_raw);
                            let action = draw_item_row(
                                ui,
                                &name,
                                is_event,
                                done,
                                due.as_deref(),
                                a.remove == Some(i),
                                a.editing.is_none(),
                            );
                            match action {
                                ItemAction::ToggleDone(v) => item["done"] = json!(v),
                                ItemAction::AskDelete => a.remove = Some(i),
                                ItemAction::Keep => a.remove = None,
                                ItemAction::ConfirmDelete => remove = Some(i),
                                ItemAction::Edit => {
                                    a.text = name;
                                    a.event = is_event;
                                    a.editing = Some(i);
                                    a.dated = false;
                                    if let Ok(date) = date_raw.parse::<NaiveDate>() {
                                        a.date = date;
                                        a.dated = true;
                                    }
                                    a.remove = None;
                                }
                                ItemAction::None => {}
                            }
                        });
                    }
                });
            }
        }
        if let Some(i) = remove {
            if i < items.len() {
                items.remove(i);
            }
            a.remove = None;
            a.editing = None;
            a.text.clear();
            if !calendar {
                a.event = false;
            }
        }
    }
    pub fn timer_active(&self) -> bool {
        self.state["end"].as_i64().unwrap_or(0) > 0 || self.state["paused"] == true
    }
    pub fn remaining(&self) -> i64 {
        let end = self.state["end"].as_i64().unwrap_or(0);
        if end > 0 {
            (end - now()).max(0)
        } else {
            self.state["remaining"].as_i64().unwrap_or(0)
        }
    }
    pub fn tick(&mut self, ctx: &Context) {
        if self.state["end"].as_i64().unwrap_or(0) > 0 {
            if self.remaining() == 0 {
                self.timer_note = if self.state["phase"] == 0 {
                    "Focus complete. Start your break when ready."
                } else {
                    "Break complete. Ready to focus?"
                }
                .into();
                advance(&mut self.state, true);
                if !self.hidden {
                    native::notify(&self.timer_note);
                }
                ctx.request_repaint();
            } else {
                ctx.request_repaint_after(Duration::from_secs(1));
            }
        }
    }
    pub fn pomodoro(&mut self, ui: &mut Ui) {
        let phase = self.state["phase"].as_u64().unwrap_or(0) as usize;
        let active = self.timer_active();
        let running = active && self.state["paused"] != true;
        let rem = self.remaining();
        let total = self.state["durations"][phase].as_i64().unwrap_or(25) * 60;
        let phase_color = [ACCENT, GREEN, ORANGE][phase.min(2)];
        ui.columns(2, |cols| {
            let ui = &mut cols[0];
            let width = ui.available_width();
            let (rect, _) = ui.allocate_exact_size(vec2(width, 182.), Sense::hover());
            let c = rect.center();
            let ui = &mut cols[1];
            ui.horizontal(|ui| {
                ui.label(strong("Focus", SIZE_LARGE_TITLE, TEXT));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let (label, color) = if running {
                        ("In progress", GREEN)
                    } else if active {
                        ("Paused", ORANGE)
                    } else {
                        ("Ready", TEXT_3)
                    };
                    ui.label(plain(label, 12.5, TEXT_2));
                    let (rect, _) = ui.allocate_exact_size(vec2(9., 9.), Sense::hover());
                    ui.painter().circle_filled(rect.center(), 3.5, color);
                });
            });
            ui.add_space(2.);
            let painter = ui.painter();
            let emphasis = ui.ctx().animate_bool_with_time_and_easing(
                "focus-start".into(),
                running,
                seconds(ui.ctx(), 0.4),
                emath::easing::cubic_out,
            );
            let radius = 68. + emphasis * 1.5;
            painter.circle_stroke(c, radius, Stroke::new(9_f32, CARD));
            let fraction = ui
                .ctx()
                .animate_value_with_time(
                    "ring".into(),
                    rem as f32 / total.max(1) as f32,
                    seconds(ui.ctx(), 0.35),
                )
                .clamp(0., 1.);
            if fraction > 0.001 {
                let n = ((fraction * 120.).ceil() as usize).max(2);
                let path = (0..=n)
                    .map(|i| {
                        c + Vec2::angled(
                            std::f32::consts::TAU * (fraction * i as f32 / n as f32 - 0.25),
                        ) * radius
                    })
                    .collect::<Vec<_>>();
                let end = *path.last().unwrap();
                let start = path[0];
                painter.add(Shape::line(path, Stroke::new(9_f32, phase_color)));
                painter.circle_filled(start, 4.5, phase_color);
                painter.circle_filled(end, 4.5, phase_color);
            }
            painter.text(
                c + vec2(0., -5.),
                Align2::CENTER_CENTER,
                clock(rem),
                semi(39. + emphasis),
                TEXT,
            );
            painter.text(
                c + vec2(0., 31.),
                Align2::CENTER_CENTER,
                ["Focus", "Short Break", "Long Break"][phase.min(2)],
                regular(13.5),
                TEXT_2,
            );
            ui.add_space(8.);
            let width = ui.available_width();
            ui.allocate_ui_with_layout(
                vec2(width, 52.),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 16.;
                    let group = 40. + 16. + 48. + 16. + 40.;
                    ui.add_space(((width - group) * 0.5).max(0.));
                    if widgets::fired(
                        &widgets::round_button(ui, Icon::Reset, "Reset timer", 40., CARD_HI, TEXT)
                            .on_hover_text("Reset"),
                    ) {
                        self.state["end"] = json!(0);
                        self.state["paused"] = json!(false);
                        self.state["remaining"] = json!(total);
                        self.timer_note.clear();
                    }
                    let label = if running {
                        "Pause timer"
                    } else if active {
                        "Resume timer"
                    } else {
                        "Start timer"
                    };
                    let icon = if running { Icon::Pause } else { Icon::Play };
                    if widgets::fired(
                        &widgets::round_button(ui, icon, label, 48., BLUE_FILL, TEXT)
                            .on_hover_text(label),
                    ) {
                        self.state["remaining"] = json!(rem);
                        self.state["paused"] = json!(running);
                        self.state["end"] = json!(if running { 0 } else { now() + rem });
                        self.timer_note.clear();
                    }
                    if widgets::fired(
                        &widgets::round_button(ui, Icon::Next, "Skip session", 40., CARD_HI, TEXT)
                            .on_hover_text("Skip"),
                    ) {
                        advance(&mut self.state, false);
                        self.timer_note.clear();
                    }
                },
            );
            if !self.timer_note.is_empty() {
                ui.add_space(8.);
                theme::notice(ui, &self.timer_note.clone());
            }
            ui.add_space(4.);
            ui.label(strong("Focus Task", 12., TEXT_2));
            let current = self.state["task"].clone();
            let tasks = self.state["items"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|v| v["event"] != true && v["done"] != true)
                .cloned()
                .collect::<Vec<_>>();
            let name = tasks
                .iter()
                .find(|v| v["id"] == current)
                .and_then(|v| v["name"].as_str())
                .unwrap_or("No task")
                .to_owned();
            let mut chosen_task = current.clone();
            let width = ui.available_width();
            widgets::select_list(
                ui,
                "focus-task",
                width,
                &name,
                tasks.len() + 1,
                true,
                |ui| {
                    if widgets::option(ui, "No task", chosen_task == Value::Null) {
                        chosen_task = Value::Null;
                        return true;
                    }
                    for task in &tasks {
                        let label = task["name"].as_str().unwrap_or("");
                        if widgets::option(ui, label, chosen_task == task["id"]) {
                            chosen_task = task["id"].clone();
                            return true;
                        }
                    }
                    false
                },
            );
            if chosen_task != self.state["task"] {
                self.state["task"] = chosen_task;
            }
        });
        ui.add_space(3.);
        self.session_lengths(ui, active, phase);
    }

    pub fn session_lengths(&mut self, ui: &mut Ui, active: bool, phase: usize) {
        let ctx = ui.ctx().clone();
        let id = ui.make_persistent_id("session-lengths");
        let mut open = ui.memory(|m| m.data.get_temp::<bool>(id.with("open")).unwrap_or(false));
        let original = [
            self.state["durations"][0].as_i64().unwrap_or(25),
            self.state["durations"][1].as_i64().unwrap_or(5),
            self.state["durations"][2].as_i64().unwrap_or(15),
            self.state["rounds"].as_i64().unwrap_or(4),
        ];
        let mut nums = original;
        Frame::new()
            .fill(CARD)
            .corner_radius(CornerRadius::same(RADIUS_CARD))
            .inner_margin(Margin::symmetric(14, 0))
            .show(ui, |ui| {
                let width = ui.available_width();
                let (rect, resp) = ui.allocate_exact_size(vec2(width, 42.), Sense::click());
                let key = resp.has_focus()
                    && ui.input(|i| i.key_pressed(Key::Space) || i.key_pressed(Key::Enter));
                let clicked = widgets::fired(&resp);
                if resp.clicked() && !key {
                    resp.surrender_focus();
                }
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
                        rect.expand2(vec2(2., -2.)),
                        CornerRadius::same(10),
                        Stroke::new(2_f32, ACCENT),
                        StrokeKind::Inside,
                    );
                }
                icons::draw(
                    &p,
                    Icon::Clock,
                    pos2(rect.left() + 12., rect.center().y),
                    17.,
                    TEXT_2,
                );
                let title =
                    ctx.fonts_mut(|f| f.layout_no_wrap("Session lengths".into(), semi(14.), TEXT));
                p.galley(
                    pos2(rect.left() + 30., rect.center().y - title.size().y * 0.5),
                    title,
                    TEXT,
                );
                let summary = format!("{} · {} · {} min", nums[0], nums[1], nums[2]);
                let summary = ctx.fonts_mut(|f| f.layout_no_wrap(summary, regular(12.), TEXT_3));
                icons::draw(
                    &p,
                    if open {
                        Icon::ChevronUp
                    } else {
                        Icon::ChevronDown
                    },
                    pos2(rect.right() - 9., rect.center().y),
                    13.,
                    TEXT_2,
                );
                p.galley(
                    pos2(
                        rect.right() - 24. - summary.size().x,
                        rect.center().y - summary.size().y * 0.5,
                    ),
                    summary,
                    TEXT_3,
                );
                if clicked || key {
                    open = !open;
                }
                resp.widget_info(|| {
                    WidgetInfo::selected(WidgetType::Button, true, open, "Session lengths")
                });
                if open {
                    widgets::separator(ui, 0.);
                    ui.add_space(10.);
                    let col_w = (ui.available_width() - 18.) * 0.5;
                    for row in 0..2 {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 18.;
                            for col in 0..2 {
                                let i = row * 2 + col;
                                ui.allocate_ui_with_layout(
                                    vec2(col_w, 58.),
                                    Layout::top_down(Align::Min),
                                    |ui| {
                                        ui.set_width(col_w);
                                        ui.spacing_mut().item_spacing = vec2(4., 0.);
                                        let (label, value_text, max) = match i {
                                            0 => ("Focus", format!("{} min", nums[0]), 90),
                                            1 => ("Short break", format!("{} min", nums[1]), 90),
                                            2 => ("Long break", format!("{} min", nums[2]), 90),
                                            _ => (
                                                "Long break after",
                                                format!("{} sessions", nums[3]),
                                                12,
                                            ),
                                        };
                                        ui.allocate_ui_with_layout(
                                            vec2(col_w, 18.),
                                            Layout::left_to_right(Align::Center),
                                            |ui| {
                                                ui.label(plain(label, 12., TEXT_2));
                                                ui.with_layout(
                                                    Layout::right_to_left(Align::Center),
                                                    |ui| {
                                                        ui.label(strong(value_text, 12., TEXT));
                                                    },
                                                );
                                            },
                                        );
                                        let mut value = nums[i] as f32;
                                        let changed = ui
                                            .add_enabled_ui(!active, |ui| {
                                                let r = widgets::slider(
                                                    ui, &mut value, 1., max as f32, col_w,
                                                );
                                                r.changed()
                                            })
                                            .inner;
                                        if changed {
                                            let rounded = (value.round() as i64).clamp(1, max);
                                            if rounded != nums[i] {
                                                nums[i] = rounded;
                                            }
                                        }
                                    },
                                );
                            }
                        });
                        if row == 0 {
                            ui.add_space(4.);
                        }
                    }
                    if active {
                        ui.add_space(4.);
                        ui.label(plain("Reset the timer to change lengths.", 12., TEXT_3));
                    }
                    ui.add_space(12.);
                }
            });
        ui.memory_mut(|m| m.data.insert_temp(id.with("open"), open));
        let labels = ["durations", "durations", "durations", "rounds"];
        for i in 0..4 {
            if nums[i] != original[i] {
                if i < 3 {
                    self.state["durations"][i] = json!(nums[i]);
                    if phase == i {
                        self.state["remaining"] = json!(nums[i] * 60);
                    }
                } else {
                    self.state[labels[i]] = json!(nums[i]);
                }
            }
        }
    }
}

fn ctx_id(ui: &Ui) -> Context {
    ui.ctx().clone()
}

#[test]
fn breaks() {
    let mut s = defaults();
    for n in 1..=4 {
        advance(&mut s, true);
        assert_eq!(s["remaining"], if n == 4 { 900 } else { 300 });
        assert_eq!(s["end"], 0);
        advance(&mut s, true);
        assert_eq!(s["remaining"], 1500);
    }
    advance(&mut s, false);
    assert_eq!(s["completed"], 0);
}
