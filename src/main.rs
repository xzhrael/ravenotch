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
mod backdrop;
mod dashboard;
mod devices;
mod dock;
mod home;
mod launcher;
mod media;
mod native;
mod notifications;
mod online;
mod pages;
mod power;
mod settings;
mod shelf;
mod spring;
mod strip;
mod surface;
mod taskbar;
mod theme;
mod tray;
mod usage;
mod wallpaper;
mod widgets;
use crate::theme::*;
use crate::widgets::Kind;

const COMPACT_HEIGHT: f32 = 34.;
const PANEL_WIDTH: f32 = 612.;
const PANEL_HEIGHT: f32 = 464.;
const ISLAND_PADDING: f32 = 11.;
const HOME: usize = 11;
const TASKBAR: usize = 12;
const NAMES: [&str; 13] = [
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
    "Taskbar",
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
    json!({"items":[],"durations":[25,5,15],"rounds":4,"pages":[11,0,1,2,3,4,5,6,7,8,9,10,12],"hidden":[],"key":32,"phase":0,"remaining":1500,"end":0,"completed":0,"searchFolders":true})
}
fn load(data: &[u8]) -> Option<Value> {
    let Value::Object(map) = serde_json::from_slice(data).ok()? else {
        return None;
    };
    let mut s = defaults();
    if !map.contains_key("searchFolders") && map.get("searchFiles") == Some(&Value::Bool(false)) {
        s["searchFolders"] = json!(false);
    }
    s.as_object_mut()?.extend(map);
    let pages = s["pages"].as_array_mut()?;
    if pages.len() == HOME && !pages.contains(&json!(HOME)) {
        pages.insert(0, json!(HOME));
    }
    if pages.len() == TASKBAR && !pages.contains(&json!(TASKBAR)) {
        pages.push(json!(TASKBAR));
    }
    if pages.len() != NAMES.len() || !(0..NAMES.len()).all(|i| pages.contains(&json!(i))) {
        return None;
    }
    s["hidden"]
        .as_array_mut()?
        .retain(|v| v.as_u64().is_some_and(|n| n < 10 || n == TASKBAR as u64));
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
    TrayUnavailable,
    Wallpaper,
    Search,
    PointerUp(Pos2),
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
    wallpaper: wallpaper::Picker,
    power: power::Menu,
    wallpaper_key_ok: bool,
    wallpaper_settings: bool,
    search_requested: bool,
    search_key_ok: bool,
    taskbar: taskbar::Taskbar,
    usage: usage::Usage,
    bubble: spring::Panel,
    island: [f32; 4],
    usage_anchor: Option<f32>,
    notifications: notifications::Inbox,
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
    visibility: spring::Visibility,
    reveal: f32,
    dragging_files: bool,
    radius: f32,
    floating: bool,
    opacity: f32,
    open: bool,
    focused: bool,
    picker: bool,
    tray: tray::Dropdown,
    ordering: bool,
    confirm_clear: bool,
    page: usize,
    dir: f32,
    motion: bool,
    fullscreen: bool,
    last_hover: Instant,
    compact_width: i32,
    hidden: bool,
    track: media::Track,
    player: std::sync::Arc<Sender<media::Command>>,
    pending_play: Option<(bool, Instant)>,
    cover: Option<TextureHandle>,
    source: String,
    shelf: shelf::Shelf,
    devices: devices::Panel,
    request_settings: bool,
    centimeter: f32,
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
    fn idle_width(&self, scale: f32) -> f32 {
        match (
            self.state["idleClock"] != false,
            self.state["idleDate"] != false,
        ) {
            (true, true) => 212.,
            (false, true) => 148.,
            (true, false) => 118. + self.centimeter / scale,
            _ => 96. + self.centimeter / scale,
        }
    }
    fn new(cc: &impl HasWindowHandle, ctx: Context) -> Self {
        let RawWindowHandle::Win32(win) = cc.window_handle().unwrap().as_raw() else {
            unreachable!()
        };
        let h = win.hwnd.get() as native::Handle;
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
        let motion = state["animations"] != false && native::motion();
        theme::install(&ctx, motion);
        let key_ok = native::hotkey(h, state["key"].as_u64().unwrap_or(32) as u32);
        if state["clipboard"] == true && !native::listen(h, true) {
            state["clipboard"] = json!(false);
        }
        let player = media::worker(tx.clone(), ctx);
        let page = HOME;
        let show_lyrics = state["autoLyrics"] == true;
        Self {
            search_requested: false,
            search_key_ok: launcher::register(h, &state),
            wallpaper_key_ok: native::wallpaper_key(h),
            wallpaper_settings: false,
            wallpaper: Default::default(),
            power: power::Menu::Closed,
            taskbar: Default::default(),
            usage: Default::default(),
            bubble: Default::default(),
            island: [0.; 4],
            usage_anchor: None,
            notifications: Default::default(),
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
            visibility: Default::default(),
            reveal: 1.,
            dragging_files: false,
            radius: 20.,
            floating: false,
            opacity: 0.,
            open: false,
            focused: false,
            picker: false,
            tray: Default::default(),
            ordering: false,
            confirm_clear: false,
            page,
            dir: 1.,
            motion,
            fullscreen: false,
            last_hover: Instant::now(),
            compact_width: 212,
            hidden: false,
            track: Default::default(),
            player,
            pending_play: None,
            cover: None,
            source: String::new(),
            shelf: shelf::Shelf::new(),
            devices: Default::default(),
            request_settings: false,
            centimeter: 96. / 2.54,
            clips: vec![],
            paused: false,
            brightness: None,
            brightness_id: 0,
            monitor: None,
            agenda: Default::default(),
            web: Default::default(),
            timer_note: String::new(),
            show_lyrics,
            lyric_lines: vec![],
            last_pos: Instant::now(),
            key_ok,
            heights: [
                291., 207., 172., 236., 294., 216., 218., 218., 283., 338., 451., 223., 260.,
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
    fn monitor<'a>(monitors: &'a [native::Display], state: &Value) -> Option<&'a native::Display> {
        monitors
            .iter()
            .find(|d| state["monitor"] == d.name)
            .or(monitors.first())
    }
    fn display(&self) -> native::Display {
        Self::monitor(&self.monitors, &self.state)
            .cloned()
            .unwrap_or_default()
    }
    fn refresh_motion(&mut self, ctx: &Context) {
        let motion = self.motion_enabled();
        if self.motion != motion {
            self.motion = motion;
            ctx.style_mut(|s| s.animation_time = if motion { 0.2 } else { 0. });
            ctx.request_repaint();
        }
    }
    fn set_open(&mut self, ctx: &Context, on: bool) {
        self.usage.open = false;
        if self.open && !on && self.state["memorySaver"] != false {
            icons::release_weather(ctx);
        }
        self.power = power::Menu::Closed;
        self.wallpaper.open = false;
        self.notifications.dismiss(ctx);
        self.open = on;
        self.devices.close();
        ctx.memory_mut(|m| m.data.insert_temp(popup_id().with("select"), Id::NULL));
        self.picker = false;
        self.confirm_clear = false;
        self.focused = false;
        self.last_hover = Instant::now();
        if on {
            self.go(ctx, HOME, 1.);
            ctx.animate_value_with_time("slide".into(), 1., 0.);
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
                    && n != 10
                    && (n == HOME
                        || (n == TASKBAR && self.state["hideTaskbar"] == true)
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
        self.devices.close();
        ctx.memory_mut(|m| m.data.insert_temp(popup_id().with("select"), Id::NULL));
        self.picker = false;
        self.confirm_clear = false;
        self.dir = d;
        set_popup_open(ctx, false);
        ctx.animate_value_with_time("slide".into(), 0., 0.);
        ctx.request_repaint();
    }
    fn step(&mut self, ctx: &Context, d: i32) {
        let pages = self.groups();
        let i = pages
            .iter()
            .position(|n| strip::group(*n) == strip::group(self.page))
            .unwrap_or(0);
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
                Event::TrayUnavailable => {
                    self.tray.cancel_handoff();
                    self.notice = "Couldn’t open this app’s tray menu.".into()
                }
                Event::Wallpaper => {
                    if self.wallpaper.open {
                        self.wallpaper.open = false;
                    } else {
                        self.set_open(ctx, false);
                        self.wallpaper.open(ctx, &self.state);
                        ctx.send_viewport_cmd(ViewportCommand::Focus);
                    }
                    ctx.request_repaint();
                }
                Event::Search => {
                    self.power = power::Menu::Closed;
                    self.wallpaper.open = false;
                    self.search_requested = true;
                }
                Event::Toggle => self.set_open(ctx, !self.open),
                Event::PointerUp(p) => self.notifications.pointer_up(p / ctx.pixels_per_point()),
                Event::Open => self.set_open(ctx, true),
                Event::Dismiss => self.set_open(ctx, false),
                Event::Settings => {
                    self.open_settings(ctx);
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
                    if t.source != self.track.source
                        || !t.error.is_empty()
                        || self
                            .pending_play
                            .is_some_and(|(target, _)| t.playing == target)
                    {
                        self.pending_play = None;
                    }
                    let changed = t.title != self.track.title
                        || t.artist != self.track.artist
                        || t.source != self.track.source;
                    if changed {
                        self.cover =
                            art.map(|a| ctx.load_texture("cover", a, TextureOptions::LINEAR));
                        ctx.animate_value_with_time("track".into(), 0., 0.);
                    }
                    if changed
                        || (!self.web.local_lyrics
                            && (t.album != self.track.album
                                || t.duration.abs_diff(self.track.duration) > 2))
                    {
                        self.web.reset(2);
                        self.web.local_lyrics = false;
                        self.lyric_lines.clear();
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
            TASKBAR => self.taskbar.show(ui, self.h),
            HOME => self.home(ui),
            _ => unreachable!(),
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
        self.group_navigation(ui);
        let slide =
            spring::ease(ctx.animate_value_with_time("slide".into(), 1., seconds(&ctx, 0.25)));
        let clip = ui.available_rect_before_wrap();
        let rect = clip.translate(vec2(self.dir * 36. * (1. - slide), 0.));
        let mut child = ui.new_child(UiBuilder::new().id_salt(self.page).max_rect(rect));
        child.set_clip_rect(clip);
        let content = ScrollArea::vertical()
            .scroll_bar_visibility(scroll_area::ScrollBarVisibility::AlwaysHidden)
            .id_salt(("page-scroll", self.page))
            .auto_shrink([false, false])
            .show(&mut child, |ui| {
                self.page_ui(ui);
            });
        let needed = (content.content_size.y + clip.top() + self.bottom_padding())
            .ceil()
            .clamp(138., PANEL_HEIGHT - 4.);
        if (self.heights[self.page] - needed).abs() > 1. {
            self.heights[self.page] = needed;
            ctx.request_repaint();
        }
    }
}
impl App {
    fn bottom_padding(&self) -> f32 {
        if self.floating {
            ISLAND_PADDING
        } else {
            15.
        }
    }

    fn update(&mut self, ctx: &Context) {
        self.usage.update(ctx, self.state["chatgptUsage"] == true);
        self.events(ctx);
        if !self.taskbar.sync(self.state["hideTaskbar"] == true) {
            self.state["hideTaskbar"] = json!(false);
            self.notice = "Could not hide the Windows taskbar safely.".into();
        }
        self.auto_lyrics(ctx);
        let fallback = native::Display::default();
        let d = Self::monitor(&self.monitors, &self.state).unwrap_or(&fallback);
        let mut r = d.rect;
        let scale = ctx.pixels_per_point();
        let floating = self.state["floating"] == true;
        let gap = if floating {
            (8. * scale).round() as i32
        } else {
            0
        };
        if floating != self.floating {
            self.floating = floating;
            self.layout = (0, 0, 0);
        }
        r.top += gap;
        let w = ((PANEL_WIDTH * scale) as i32).min(r.right - r.left);
        let h = ((PANEL_HEIGHT * scale) as i32).min(r.bottom - r.top);
        if self.layout != (d.id, w, h) {
            self.fullscreen = native::fullscreen(self.h, d.rect);
            self.last_hover = Instant::now();
            native::place(self.h, r, w, h);
            self.layout = (d.id, w, h);
            self.frame_time = native::frame_time(&d.name);
            self.centimeter = native::centimeter(d.id);
        }
        self.dragging_files =
            ctx.input(|i| !i.raw.hovered_files.is_empty() || !i.raw.dropped_files.is_empty());
        if self.open {
            if ctx.input(|i| i.focused) {
                self.focused = true
            } else if self.focused && self.state["collapseOutside"] != false {
                if self.picker && self.tray.take_menu_focus() {
                    self.focused = false;
                } else if self.dragging_files
                    || (self.page == 5 && (self.shelf.busy() || native::selecting_files()))
                {
                    ctx.request_repaint_after(Duration::from_millis(180));
                } else {
                    self.set_open(ctx, false);
                }
            }
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                if popup_open(ctx) {
                    // The open dropdown consumes this key press.
                } else if self.picker {
                    self.picker = false;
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
        let fullscreen = self.fullscreen && self.state["autoHide"] != false;
        if fullscreen && self.open {
            self.set_open(ctx, false);
        }
        self.wallpaper.update(ctx, fullscreen);
        self.usage.dismiss_on_exit(
            ctx,
            fullscreen
                || self.open
                || self.wallpaper.active
                || self.power.active()
                || self.search_requested,
            self.notifications.height().is_some(),
        );
        if self.power.active()
            && (fullscreen || ctx.input(|i| !i.focused || i.key_pressed(Key::Escape)))
        {
            self.power = power::Menu::Closed;
        }
        self.notifications.configure(&self.state);
        self.notifications.update(
            ctx,
            self.state["notifications"] == true,
            self.open
                || self.wallpaper.active
                || self.power.active()
                || (self.notifications.height().is_none() && self.opacity > 0.1),
            fullscreen || (self.fullscreen && self.state["muteFullscreen"] != false),
        );
        let mut dropped = false;
        for f in ctx.input(|i| i.raw.dropped_files.clone()) {
            if let Some(path) = f.path {
                self.shelf.enqueue(path, &self.tx, ctx);
                dropped = true;
            }
        }
        if dropped && !fullscreen {
            if !self.open {
                self.set_open(ctx, true);
            }
            if self.page != 5 || self.picker {
                self.go(ctx, 5, 1.);
            }
            self.focused = false;
            ctx.send_viewport_cmd(ViewportCommand::Focus);
        }
        self.hidden = self.should_hide(scale);
        self.tick(ctx);
        if self.page != 9 || !self.open {
            self.monitor = None
        }
        if self.page != 1 || !self.open {
            self.refresh_controls = true;
        }
        if self.page != 7 || !self.open {
            self.web.pending = None;
        }
        let size = vec2(w as f32, h as f32) / scale;
        let music = self.compact_music();
        let timer = self.compact_timer();
        let target = if self.open {
            self.heights[self.page]
        } else {
            COMPACT_HEIGHT
        };
        let idle = self.idle_width(scale);
        let compact = if music {
            let minimum = if timer { 230. } else { 194. };
            (idle + self.centimeter / scale).max(minimum)
        } else if timer {
            246. + if self.state["idleDate"] == false {
                self.centimeter / scale
            } else {
                0.
            }
        } else {
            idle
        };
        let banner = if self.power.active() {
            if self.opacity <= 0.01 || !self.motion {
                Some(power::HEIGHT)
            } else {
                ctx.request_repaint();
                None
            }
        } else if self.wallpaper.open {
            Some(wallpaper::HEIGHT)
        } else {
            self.notifications.height().or_else(|| self.usage.height())
        };
        self.compact_width = (compact.min(size.x) * scale).round() as i32;
        let (reveal, transitioning) =
            self.visibility
                .sample(Instant::now(), self.hidden, self.motion);
        self.reveal = reveal;
        if transitioning {
            ctx.request_repaint();
        }
        let fully_hidden = self.hidden && !transitioning && reveal == 0.;
        let positioned = if fully_hidden {
            self.work_area.release()
        } else {
            let height = gap + (COMPACT_HEIGHT * scale).round() as i32 + (gap - 4).max(2);
            let display = Self::monitor(&self.monitors, &self.state).unwrap_or(&fallback);
            self.work_area.reserve(display, height)
        };
        if !positioned {
            self.notice = "Windows could not update the top edge. Restart Ravenotch.".into();
        }
        if fully_hidden {
            self.shape = Vec2::ZERO;
            self.opacity = 0.;
            self.panel.sample(
                Instant::now(),
                [compact, COMPACT_HEIGHT, 20., 0.],
                false,
                false,
            );
            self.persist();
            return;
        }
        let show_usage = banner.is_some()
            && self.usage.open
            && self.notifications.height().is_none()
            && !self.wallpaper.active
            && !self.power.active();
        let (mut island, separating) = self.bubble.sample(
            Instant::now(),
            if let Some(height) = banner {
                [
                    if self.wallpaper.open {
                        size.x
                    } else if show_usage {
                        usage::WIDTH.min(size.x)
                    } else {
                        440_f32.min(size.x)
                    },
                    height,
                    8.,
                    1.,
                ]
            } else {
                [28., 0., 0., 0.]
            },
            banner.is_some(),
            self.motion && !fullscreen && !self.open,
        );
        let progress = island[3].clamp(0., 1.);
        island[0] = surface::liquid_width(island[0], island[1], progress);
        island[2] = progress * progress * (8. + 36. * (1. - progress));
        self.island = island;
        if self.wallpaper.active && !self.wallpaper.open && progress == 0. {
            self.wallpaper.release();
            ctx.request_repaint();
        }
        if separating {
            ctx.request_repaint();
        }
        let hover_width = if self.motion
            && !self.open
            && !self.hidden
            && banner.is_none()
            && native::hovering(
                self.display().rect,
                self.compact_width,
                ((COMPACT_HEIGHT + if self.floating { 8. } else { 0. }) * scale).round() as i32,
                0,
            ) {
            if ctx.input(|i| i.pointer.any_pressed()) {
                -4.
            } else {
                14.
            }
        } else {
            0.
        };
        let targets = if self.open {
            [
                size.x,
                target.min(size.y),
                if self.floating { 36. } else { 32. },
                1.,
            ]
        } else {
            [(compact + hover_width).min(size.x), COMPACT_HEIGHT, 20., 0.]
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
        if show_usage {
            self.usage_anchor = self.usage_rect(size.x, scale).map(|pill| pill.center().x);
        } else if banner.is_some() || progress <= 0. || self.open {
            self.usage_anchor = None;
        }
        CentralPanel::default()
            .frame(Frame::NONE.fill(Color32::BLACK))
            .show(ctx, |ui| {
                if let Some(pill) = self.usage_rect(size.x, scale) {
                    self.usage.draw(ui, pill);
                }
                if (banner.is_some() || self.wallpaper.active) && island[3] > 0.28 {
                    let top = COMPACT_HEIGHT + island[2];
                    let mut bounds = Rect::from_min_size(pos2(0., top), vec2(size.x, island[1]));
                    if let Some(x) = self.usage_anchor {
                        let w = usage::WIDTH.min(size.x);
                        bounds = Rect::from_min_size(
                            pos2((x - w / 2.).clamp(0., size.x - w), top),
                            vec2(w, island[1]),
                        );
                    }
                    let mut preview = ui.new_child(UiBuilder::new().max_rect(bounds));
                    if self.power.active() {
                        self.power.show(&mut preview, progress);
                    } else if self.wallpaper.active {
                        if self.wallpaper.show(&mut preview, island[3]) {
                            self.wallpaper_settings = true;
                            self.open_settings(ctx);
                        }
                    } else if self.notifications.height().is_none() && self.usage.open {
                        self.usage.island(&mut preview, progress);
                    } else {
                        self.notifications
                            .show(&mut preview, size.x, island[1], island[3]);
                    }
                }
                if self.expanding_cover() {
                    let top = if self.floating { ISLAND_PADDING } else { 7. };
                    let center = pos2(rect.left() + 42. + 21. * t, 17. + (top + 60.) * t);
                    if let Some(tex) = &self.cover {
                        Image::new(tex).corner_radius(8).paint_at(
                            ui,
                            Rect::from_center_size(center, Vec2::splat(24. + 32. * t)),
                        );
                    }
                }
                if self.open && t > 0.28 {
                    let inner = Rect::from_min_max(
                        pos2(
                            25.,
                            if self.floating { ISLAND_PADDING } else { 7. } - (1. - t) * 26.,
                        ),
                        pos2(size.x - 25., (height - self.bottom_padding()).max(70.)),
                    );
                    let mut content = ui.new_child(UiBuilder::new().max_rect(inner));
                    content.set_clip_rect(inner);
                    content.set_opacity(((t - 0.28) / 0.72).clamp(0., 1.));
                    self.body(&mut content);
                } else if self.open {
                    ui.multiply_opacity((1. - t / 0.28).max(0.));
                    self.compact_ui(ui, rect);
                } else if self.hidden {
                    ui.multiply_opacity((1. - t / 0.45).max(0.));
                    self.compact_ui(ui, rect);
                } else {
                    let resp = ui
                        .interact(rect, "compact-open".into(), Sense::click())
                        .on_hover_cursor(CursorIcon::PointingHand);
                    resp.widget_info(|| {
                        WidgetInfo::labeled(WidgetType::Button, true, "Open Ravenotch")
                    });
                    ui.multiply_opacity((1. - t / 0.45).max(0.));
                    self.compact_ui(ui, rect);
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
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--restore-taskbar")) {
        taskbar::guard();
        return;
    }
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
fn folder_search_preserves_previous_opt_out() {
    let legacy = load(br#"{"searchFiles":false}"#).unwrap();
    assert_eq!(legacy["searchFolders"], false);
    let separate = load(br#"{"searchFiles":false,"searchFolders":true}"#).unwrap();
    assert_eq!(separate["searchFolders"], true);
    assert_eq!(separate["searchFiles"], false);
}
#[test]
fn legacy_order() {
    let mut state = defaults();
    state["pages"] = json!([3, 0, 1, 2, 4, 5, 6, 7, 8, 9, 10]);
    state["hidden"] = json!([5]);
    let updated = load(state.to_string().as_bytes()).unwrap();
    assert_eq!(
        updated["pages"],
        json!([11, 3, 0, 1, 2, 4, 5, 6, 7, 8, 9, 10, 12])
    );
    assert_eq!(updated["hidden"], json!([5]));
}
