#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use chrono::{Datelike, Local, NaiveDate};
use egui::*;
mod desktop;
mod icons;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use serde_json::{json, Value};
use std::{
    fs,
    path::PathBuf,
    sync::mpsc::{channel, Receiver, Sender},
    time::{Duration, Instant},
};
mod agenda;
mod devices;
mod home;
mod media;
mod native;
mod online;
mod pages;
mod shelf;
mod spring;
mod strip;
mod surface;
mod theme;
mod widgets;
use crate::theme::*;
use crate::widgets::Kind;

const COMPACT_HEIGHT: f32 = 34.;
const PANEL_WIDTH: f32 = 612.;
const PANEL_HEIGHT: f32 = 464.;
const HOME: usize = 11;
const NAMES: [&str; 12] = [
    "Calendar",
    "Control Center",
    "Media",
    "Tasks",
    "Focus",
    "File Shelf",
    "Clipboard History",
    "Translate",
    "Weather",
    "System Monitor",
    "Settings",
    "Home",
];
fn now() -> i64 {
    Local::now().timestamp()
}
fn clock(secs: i64) -> String {
    format!("{:02}:{:02}", secs / 60, secs % 60)
}
fn file() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default())
        .join("Ravenotch")
        .join("state.json")
}
fn defaults() -> Value {
    json!({"items":[],"durations":[25,5,15],"rounds":4,"pages":[11,0,1,2,3,4,5,6,7,8,9,10],"hidden":[],"key":32,"phase":0,"remaining":1500,"end":0,"completed":0})
}
fn load(data: &[u8]) -> Option<Value> {
    let Value::Object(map) = serde_json::from_slice(data).ok()? else {
        return None;
    };
    let mut s = defaults();
    s.as_object_mut()?.extend(map);
    let pages = s["pages"].as_array_mut()?;
    if pages.len() == HOME && !pages.contains(&json!(HOME)) {
        pages.insert(0, json!(HOME));
    }
    if pages.len() != NAMES.len() || !(0..NAMES.len()).all(|i| pages.contains(&json!(i))) {
        return None;
    }
    s["hidden"]
        .as_array_mut()?
        .retain(|v| v.as_u64().is_some_and(|n| n < 10));
    if !s["items"].as_array()?.iter().all(Value::is_object) {
        return None;
    }
    let lengths = s["durations"].as_array()?;
    if lengths.len() != 3
        || lengths
            .iter()
            .any(|n| !(1..=90).contains(&n.as_i64().unwrap_or(0)))
    {
        return None;
    }
    if s["phase"].as_u64()? > 2 || !(1..=12).contains(&s["rounds"].as_u64()?) {
        return None;
    }
    if !matches!(s["key"].as_u64()?, 32 | 78 | 82 | 73) {
        return None;
    }
    Some(s)
}
enum Event {
    Toggle,
    Open,
    Settings,
    Quit,
    Dismiss,
    Displays,
    Clip(String),
    Media(media::Track, Option<ColorImage>),
    Web(usize, u64, Result<Value, String>),
    Brightness(isize, Option<u32>),
    Radios([String; 2]),
    Devices(u64, Result<Vec<devices::Entry>, String>),
    Stored(Result<PathBuf, String>),
}
struct App {
    h: native::Handle,
    tx: Sender<Event>,
    rx: Receiver<Event>,
    state: Value,
    last: Value,
    notice: String,
    monitors: Vec<native::Display>,
    layout: (isize, i32, i32),
    shape: Vec2,
    panel: spring::Panel,
    radius: f32,
    opacity: f32,
    open: bool,
    focused: bool,
    picker: bool,
    ordering: bool,
    confirm_clear: bool,
    page: usize,
    dir: f32,
    motion: bool,
    forced: bool,
    hidden: bool,
    track: media::Track,
    player: Sender<media::Command>,
    cover: Option<TextureHandle>,
    source: String,
    shelf: shelf::Shelf,
    devices: devices::Panel,
    preferences: bool,
    clips: Vec<String>,
    paused: bool,
    brightness: Option<u32>,
    brightness_id: isize,
    monitor: Option<pages::Stats>,
    agenda: agenda::Agenda,
    web: online::Online,
    timer_note: String,
    show_lyrics: bool,
    lyric_lines: Vec<(i64, String)>,
    last_pos: Instant,
    key_ok: bool,
    heights: [f32; NAMES.len()],
    radios: [String; 2],
    refresh_controls: bool,
    frame_time: Duration,
    work_area: native::WorkArea,
}
impl App {
    fn new(cc: &impl HasWindowHandle, ctx: Context) -> Self {
        let RawWindowHandle::Win32(win) = cc.window_handle().unwrap().as_raw() else {
            unreachable!()
        };
        let h = win.hwnd.get() as native::Handle;
        let motion = native::motion();
        theme::install(&ctx, motion);
        let (tx, rx) = channel();
        native::init(h, tx.clone(), ctx.clone());
        let mut state = defaults();
        let mut notice = String::new();
        if let Ok(data) = fs::read(file()) {
            if let Some(saved) = load(&data) {
                state = saved;
            } else {
                let _ = fs::copy(file(), file().with_extension("bak"));
                notice = "Saved data could not be read. Check the backup in LocalAppData.".into();
            }
        }
        let key_ok = native::hotkey(h, state["key"].as_u64().unwrap_or(32) as u32);
        if state["clipboard"] == true && !native::listen(h, true) {
            state["clipboard"] = json!(false);
        }
        let player = media::worker(tx.clone(), ctx);
        let page = HOME;
        Self {
            h,
            state: state.clone(),
            last: state,
            notice,
            tx,
            rx,
            monitors: native::displays(),
            layout: (0, 0, 0),
            shape: Vec2::ZERO,
            panel: Default::default(),
            radius: 20.,
            opacity: 0.,
            open: false,
            focused: false,
            picker: false,
            ordering: false,
            confirm_clear: false,
            page,
            dir: 1.,
            motion,
            forced: false,
            hidden: false,
            track: Default::default(),
            player,
            cover: None,
            source: String::new(),
            shelf: shelf::Shelf::new(),
            devices: Default::default(),
            preferences: false,
            clips: vec![],
            paused: false,
            brightness: None,
            brightness_id: 0,
            monitor: None,
            agenda: Default::default(),
            web: Default::default(),
            timer_note: String::new(),
            show_lyrics: false,
            lyric_lines: vec![],
            last_pos: Instant::now(),
            key_ok,
            heights: [
                291., 207., 172., 236., 294., 216., 218., 218., 283., 338., 451., 223.,
            ],
            radios: Default::default(),
            refresh_controls: true,
            frame_time: Duration::from_millis(16),
            work_area: Default::default(),
        }
    }
    fn persist(&mut self) {
        if self.last == self.state {
            return;
        }
        let p = file();
        let tmp = p.with_extension("tmp");
        if fs::create_dir_all(p.parent().unwrap())
            .and_then(|_| fs::write(&tmp, self.state.to_string()))
            .and_then(|_| fs::rename(tmp, p))
            .is_ok()
        {
            self.last = self.state.clone();
        } else {
            self.notice = "Could not save changes. Check disk space and folder permissions.".into();
        }
    }
    fn display(&self) -> native::Display {
        self.monitors
            .iter()
            .find(|d| self.state["monitor"] == d.name)
            .or(self.monitors.first())
            .cloned()
            .unwrap_or_default()
    }
    fn set_open(&mut self, ctx: &Context, on: bool) {
        self.open = on;
        self.preferences = false;
        self.devices.close();
        ctx.memory_mut(|m| m.data.insert_temp(popup_id().with("select"), Id::NULL));
        self.picker = false;
        self.ordering = false;
        self.confirm_clear = false;
        self.focused = false;
        self.forced = on;
        if on {
            self.go(ctx, HOME, 1.);
            ctx.send_viewport_cmd(ViewportCommand::Focus);
        }
        ctx.request_repaint();
    }
    fn pages(&self) -> Vec<usize> {
        self.state["pages"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|p| p.as_u64().map(|n| n as usize))
            .filter(|&n| {
                n < NAMES.len()
                    && (n == HOME
                        || n == 10
                        || !self.state["hidden"].as_array().unwrap().contains(&json!(n)))
            })
            .collect()
    }
    fn go(&mut self, ctx: &Context, n: usize, d: f32) {
        if self.page == 8 && n != 8 {
            self.web.cancel_city_search();
        }
        if matches!(self.page, 0 | 3) && n != self.page {
            self.agenda.switch();
        }
        if self.page == 7 && n != 7 {
            self.web.reset(0);
        }
        self.page = n;
        self.preferences = false;
        self.devices.close();
        ctx.memory_mut(|m| m.data.insert_temp(popup_id().with("select"), Id::NULL));
        self.picker = false;
        self.ordering = false;
        self.confirm_clear = false;
        self.dir = d;
        set_popup_open(ctx, false);
        ctx.animate_value_with_time("slide".into(), 0., 0.);
        ctx.request_repaint();
    }
    fn step(&mut self, ctx: &Context, d: i32) {
        let pages = self.pages();
        let i = pages.iter().position(|n| *n == self.page).unwrap_or(0);
        if !pages.is_empty() {
            self.go(
                ctx,
                pages[(i as i32 + d).rem_euclid(pages.len() as i32) as usize],
                d as f32,
            );
        }
    }
    fn events(&mut self, ctx: &Context) {
        while let Ok(evt) = self.rx.try_recv() {
            match evt {
                Event::Toggle => self.set_open(ctx, !self.open),
                Event::Open => self.set_open(ctx, true),
                Event::Dismiss => self.set_open(ctx, false),
                Event::Settings => {
                    self.set_open(ctx, true);
                    self.go(ctx, 10, 1.);
                }
                Event::Quit => ctx.send_viewport_cmd(ViewportCommand::Close),
                Event::Displays => {
                    self.work_area.invalidate();
                    self.monitors = native::displays();
                    self.layout = (0, 0, 0);
                }
                Event::Clip(s) => {
                    if !self.paused && self.state["clipboard"] == true {
                        self.clips.retain(|t| *t != s);
                        self.clips.insert(0, s);
                        self.clips.truncate(20);
                    }
                }
                Event::Media(t, art) => {
                    if t.title != self.track.title
                        || t.artist != self.track.artist
                        || t.source != self.track.source
                    {
                        self.cover =
                            art.map(|a| ctx.load_texture("cover", a, TextureOptions::LINEAR));
                        self.web.reset(2);
                        self.lyric_lines.clear();
                        ctx.animate_value_with_time("track".into(), 0., 0.);
                    }
                    self.track = t;
                    self.last_pos = Instant::now();
                }
                Event::Web(n, id, result) => self.received(n, id, result),
                Event::Brightness(id, value) => {
                    if id == self.brightness_id {
                        self.brightness = value
                    }
                }
                Event::Radios(radios) => self.radios = radios,
                Event::Devices(id, result) => self.devices.receive(id, result),
                Event::Stored(result) => {
                    if let Err(message) = self.shelf.finish(result, &self.tx, ctx) {
                        self.notice = message;
                    }
                }
            }
        }
    }
    fn page_ui(&mut self, ui: &mut Ui) {
        match self.page {
            0 | 3 => self.agenda_ui(ui),
            1 => self.controls(ui),
            2 => self.playing(ui),
            4 => self.pomodoro(ui),
            5 => self.shelf(ui),
            6 => self.clipboard(ui),
            7 => self.translate(ui),
            8 => self.weather(ui),
            9 => self.stats(ui),
            HOME => self.home(ui),
            _ => self.settings(ui),
        }
    }
    fn body(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        set_popup_open(&ctx, false);
        self.navigation(ui);
        ui.add_space(5.);
        if !self.notice.is_empty() {
            if theme::notice(ui, &self.notice) {
                self.notice.clear();
            }
            ui.add_space(8.);
        }
        if !self.key_ok {
            theme::notice_plain(ui, "Shortcut unavailable. Choose another key in Settings.");
            ui.add_space(8.);
        }
        if self.picker {
            self.picker_ui(ui);
            return;
        }
        let slide = ctx.animate_value_with_time("slide".into(), 1., seconds(&ctx, 0.22));
        let clip = ui.available_rect_before_wrap();
        let rect = clip.translate(vec2(self.dir * 8. * (1. - slide).powi(3), 0.));
        let mut child = ui.new_child(UiBuilder::new().id_salt(self.page).max_rect(rect));
        child.set_clip_rect(clip);
        child.multiply_opacity(0.2 + 0.8 * slide);
        let content = ScrollArea::vertical()
            .id_salt(("page-scroll", self.page))
            .auto_shrink([false, false])
            .show(&mut child, |ui| {
                self.page_ui(ui);
            });
        let needed = (content.content_size.y + clip.top() + 15.)
            .ceil()
            .clamp(138., PANEL_HEIGHT - 4.);
        if (self.heights[self.page] - needed).abs() > 1. {
            self.heights[self.page] = needed;
            ctx.request_repaint();
        }
    }
}
impl App {
    fn update(&mut self, ctx: &Context) {
        self.events(ctx);
        let motion = self.motion_enabled();
        if motion != self.motion {
            self.motion = motion;
            ctx.style_mut(|s| s.animation_time = if motion { 0.2 } else { 0. });
        }
        let d = self.display();
        let r = d.rect;
        let scale = ctx.pixels_per_point();
        if !self
            .work_area
            .reserve(&d, (COMPACT_HEIGHT * scale).round() as i32 + 2)
        {
            self.notice = "Windows could not reserve the top edge. Restart Ravenotch.".into();
        }
        let w = ((PANEL_WIDTH * scale) as i32).min(r.right - r.left);
        let h = ((PANEL_HEIGHT * scale) as i32).min(r.bottom - r.top);
        if self.layout != (d.id, w, h) {
            native::place(self.h, r, w, h);
            self.layout = (d.id, w, h);
            self.frame_time = native::frame_time(&d.name);
        }
        if self.open {
            if ctx.input(|i| i.focused) {
                self.focused = true
            } else if self.focused && self.state["collapseOutside"] != false {
                self.set_open(ctx, false);
            }
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                if popup_open(ctx) {
                    // The open dropdown consumes this key press.
                } else if self.picker {
                    self.picker = false;
                } else if self.ordering {
                    self.ordering = false;
                } else if self.preferences {
                    self.preferences = false;
                } else if self.devices.active.is_some() {
                    self.devices.close();
                } else if self.page == 8 && self.web.cancel_city_search() {
                    ctx.request_repaint();
                } else {
                    self.set_open(ctx, false);
                }
            }
            if !ctx.wants_keyboard_input() || ctx.input(|i| i.modifiers.alt) {
                if ctx.input(|i| i.key_pressed(Key::ArrowLeft)) {
                    self.step(ctx, -1);
                }
                if ctx.input(|i| i.key_pressed(Key::ArrowRight)) {
                    self.step(ctx, 1);
                }
            }
        }
        self.hidden = self.should_hide();
        self.tick(ctx);
        for f in ctx.input(|i| i.raw.dropped_files.clone()) {
            if let Some(path) = f.path {
                self.shelf.enqueue(path, &self.tx, ctx);
                self.set_open(ctx, true);
                self.go(ctx, 5, 1.);
            }
        }
        if self.page != 9 || !self.open || self.picker {
            self.monitor = None
        }
        if self.page != 1 || !self.open || self.picker {
            self.refresh_controls = true;
        }
        if self.page != 7 || !self.open || self.picker {
            self.web.pending = None;
        }
        if self.hidden {
            self.shape = Vec2::ZERO;
            self.persist();
            return;
        }
        let size = vec2(w as f32, h as f32) / scale;
        let music = self.compact_music();
        let timer = self.compact_timer();
        let target = if self.open {
            if self.picker {
                334.
            } else {
                self.heights[self.page]
            }
        } else {
            COMPACT_HEIGHT
        };
        let lyric = self
            .current_line()
            .filter(|_| music && self.state["idleLyrics"] != false);
        let compact = if lyric.is_some() {
            454_f32.min(size.x)
        } else if music && timer {
            302.
        } else if music || timer {
            246.
        } else {
            match (
                self.state["idleClock"] != false,
                self.state["idleDate"] != false,
            ) {
                (true, true) => 212.,
                (false, true) => 148.,
                (true, false) => 118.,
                _ => 96.,
            }
        };
        let targets = if self.open {
            [size.x, target.min(size.y), 32., 1.]
        } else {
            [compact.min(size.x), COMPACT_HEIGHT, 20., 0.]
        };
        let ([width, height, radius, opacity], moving) =
            self.panel
                .sample(Instant::now(), targets, self.open, self.motion);
        if moving {
            ctx.request_repaint();
        }
        let width = width.min(size.x);
        let height = height.min(size.y);
        let t = opacity.clamp(0., 1.);
        self.radius = radius;
        self.opacity = t;
        let rect = Rect::from_min_size(pos2((size.x - width) * 0.5, 0.), vec2(width, height));
        self.shape = vec2(
            width * scale,
            if !self.open && height == COMPACT_HEIGHT {
                (height * scale).round()
            } else {
                height * scale
            },
        );
        CentralPanel::default()
            .frame(Frame::NONE.fill(theme::BG))
            .show(ctx, |ui| {
                if self.open && t > 0.38 {
                    let inner = Rect::from_min_max(
                        pos2(25., 7. - (1. - t) * 12.),
                        pos2(size.x - 25., (height - 15.).max(70.)),
                    );
                    let mut content = ui.new_child(UiBuilder::new().max_rect(inner));
                    content.set_clip_rect(inner);
                    content.set_opacity(((t - 0.38) / 0.62).clamp(0., 1.));
                    self.body(&mut content);
                } else if !self.open {
                    let resp = ui
                        .interact(rect, "compact-open".into(), Sense::click())
                        .on_hover_cursor(CursorIcon::PointingHand);
                    resp.widget_info(|| {
                        WidgetInfo::labeled(WidgetType::Button, true, "Open Ravenotch")
                    });
                    ui.multiply_opacity((1. - t / 0.45).max(0.));
                    self.compact_ui(ui, rect, lyric);
                    if resp.has_focus() {
                        ui.painter().rect_stroke(
                            rect.shrink(1.5),
                            CornerRadius::same((self.radius - 1.5).max(1.) as u8),
                            Stroke::new(1.5_f32, ACCENT),
                            StrokeKind::Inside,
                        );
                    }
                    if resp.clicked() {
                        self.set_open(ctx, true);
                        if resp.has_focus() {
                            resp.surrender_focus();
                        }
                    }
                }
            });
        self.persist();
    }
}
fn main() {
    if native::first_instance() {
        desktop::run();
    }
}
#[test]
fn settings_validation() {
    let mut state = defaults();
    assert_eq!(load(state.to_string().as_bytes()), Some(state.clone()));
    state["pages"][0] = json!(12);
    assert!(load(state.to_string().as_bytes()).is_none());
    assert!(load(br#"{"phase":90}"#).is_none());
    assert!(load(br#"{"durations":[0,0,0]}"#).is_none());
}
#[test]
fn legacy_order() {
    let mut state = defaults();
    state["pages"] = json!([3, 0, 1, 2, 4, 5, 6, 7, 8, 9, 10]);
    state["hidden"] = json!([5]);
    let updated = load(state.to_string().as_bytes()).unwrap();
    assert_eq!(
        updated["pages"],
        json!([11, 3, 0, 1, 2, 4, 5, 6, 7, 8, 9, 10])
    );
    assert_eq!(updated["hidden"], json!([5]));
}
