use super::*;
mod drawer;
mod folders;
mod menu;
use drawer::{Drawer, DrawerAction};
use menu::Menu;
use std::collections::HashMap;
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::*, Gdi::*},
    System::Threading::*,
    UI::{Shell::*, WindowsAndMessaging::*},
};

pub const WIDTH: f32 = 1120.;
pub const HEIGHT: f32 = 456.;

struct OptionRow(&'static str, &'static str, i32, i32, i32, &'static str);
const SIZE: OptionRow = OptionRow("dockSize", "Icon size", 24, 72, 44, "pt");
const GAP: OptionRow = OptionRow("dockGap", "Icon spacing", 6, 24, 12, "pt");
const ZOOM: OptionRow = OptionRow("dockScale", "Extra magnification", 10, 75, 55, "%");
const DELAY: OptionRow = OptionRow("dockDelay", "Hide delay", 0, 2000, 500, "ms");
const PREVIEW: OptionRow = OptionRow("dockWidth", "Preview width", 140, 300, 218, "pt");
const WAIT: OptionRow = OptionRow("dockWait", "Preview delay", 0, 1200, 350, "ms");
fn transparency(state: &Value) -> f32 {
    state["dockTransparency"].as_u64().map_or_else(
        || 100 - state["dockOpacity"].as_u64().unwrap_or(67).clamp(20, 100),
        |n| n.min(80),
    ) as f32
}
impl OptionRow {
    fn get(&self, state: &Value) -> f32 {
        state[self.0]
            .as_i64()
            .unwrap_or(self.4 as i64)
            .clamp(self.2 as i64, self.3 as i64) as f32
    }
    fn show(&self, ui: &mut Ui, state: &mut Value) {
        let mut v = self.get(state);
        widgets::row(ui, 40., |ui| {
            ui.add_space(10.);
            ui.label(plain(self.1, 13., TEXT));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(10.);
                ui.label(plain(format!("{v:.0} {}", self.5), 13., TEXT_2));
                if widgets::slider(ui, &mut v, self.2 as f32, self.3 as f32, 190.).changed() {
                    state[self.0] = json!(v.round() as i32);
                }
            });
        });
    }
}
impl App {
    pub fn dock_settings(&mut self, ui: &mut Ui) {
        self.switches(
            ui,
            "Visibility",
            &[
                ("dock", "Show Dock"),
                ("dockAuto", "Automatically hide the Dock"),
            ],
        );
        if self.state["dockAuto"] == true {
            DELAY.show(ui, &mut self.state);
            ui.label(plain(
                "Move the pointer to the bottom center of the screen to reveal the Dock.",
                13.,
                TEXT_2,
            ));
        }
        self.switches(
            ui,
            "Appearance",
            &[
                ("dockDots", "Mark running apps with a dot"),
                ("dockLabels", "Show names on hover"),
            ],
        );
        for row in [SIZE, GAP] {
            row.show(ui, &mut self.state);
        }
        self.background_controls(
            ui,
            "Dock background",
            "dockTransparency",
            "dockBlur",
            transparency(&self.state),
            80.,
        );
        self.switches(
            ui,
            "Motion",
            &[
                ("dockZoom", "Magnify icons under the pointer"),
                ("dockBounce", "Bounce icons on click"),
            ],
        );
        if self.state["dockZoom"] != false {
            ZOOM.show(ui, &mut self.state);
        }
        self.switches(
            ui,
            "Windows",
            &[("dockPreview", "Show window previews on hover")],
        );
        if self.state["dockPreview"] != false {
            for row in [PREVIEW, WAIT] {
                row.show(ui, &mut self.state);
            }
        }
        if widgets::fired(&widgets::button(ui, "Reset icon order", Kind::Secondary)) {
            self.state["dockOrder"] = Value::Null;
        }
    }
}

#[derive(Default)]
struct Thumbs(HashMap<usize, isize>);
impl Thumbs {
    fn clear(&mut self) {
        for (_, id) in self.0.drain() {
            unsafe {
                DwmUnregisterThumbnail(id);
            }
        }
    }
    fn show(&mut self, owner: HWND, h: usize, r: Rect, scale: f32) {
        unsafe {
            let id = *self.0.entry(h).or_insert_with(|| {
                let mut id = 0;
                DwmRegisterThumbnail(owner, h as HWND, &mut id);
                id
            });
            let mut size = windows_sys::Win32::Foundation::SIZE::default();
            if id == 0
                || DwmQueryThumbnailSourceSize(id, &mut size) != 0
                || size.cx <= 0
                || size.cy <= 0
            {
                return;
            }
            let src = vec2(size.cx as f32, size.cy as f32);
            let rect = Rect::from_center_size(
                r.center(),
                src * (r.width() / src.x).min(r.height() / src.y),
            );
            let props = DWM_THUMBNAIL_PROPERTIES {
                dwFlags: DWM_TNP_VISIBLE | DWM_TNP_RECTDESTINATION,
                fVisible: 1,
                rcDestination: RECT {
                    left: (rect.left() * scale) as i32,
                    right: (rect.right() * scale) as i32,
                    top: (rect.top() * scale) as i32,
                    bottom: (rect.bottom() * scale) as i32,
                },
                ..Default::default()
            };
            DwmUpdateThumbnailProperties(id, &props);
        }
    }
}
impl Drop for Thumbs {
    fn drop(&mut self) {
        self.clear();
    }
}

#[derive(Default)]
pub struct Dock {
    drawer: Option<Drawer>,
    pub drawer_progress: f32,
    menu: Option<Menu>,
    menu_blur: backdrop::Backdrop,
    locked: bool,
    preview_start: usize,
    feedback: Option<(&'static str, Instant)>,
    bin_checked: Option<Instant>,
    bin_full: bool,
    bin_result: Option<Receiver<Option<bool>>>,
    pub blur_rect: Option<Rect>,
    pub sleeping: Option<RevealEdge>,
    bounds: (i32, i32, i32, i32),
    refreshed: Option<Instant>,
    windows: Vec<(usize, String)>,
    paths: HashMap<usize, Option<String>>,
    icons: HashMap<String, Option<TextureHandle>>,
    bounce: Option<(String, Instant)>,
    appeared: Option<Instant>,
    dragging: Option<String>,
    hover: Option<(String, Instant)>,
    last_inside: Option<Instant>,
    concealed: bool,
    screen_bottom: i32,
    last_hover: Option<Instant>,
    thumbs: Thumbs,
}

#[derive(Clone, Copy)]
pub struct RevealEdge {
    half_width: f32,
}

fn work_area(display: &native::Display) -> RECT {
    let mut info = MONITORINFO::default();
    info.cbSize = std::mem::size_of_val(&info) as u32;
    if unsafe { GetMonitorInfoW(display.id as HMONITOR, &mut info) } != 0 {
        info.rcWork
    } else {
        display.rect
    }
}

impl RevealEdge {
    fn contains(&self, dx: f32, dy: f32, screen_dy: f32) -> bool {
        dx.abs() < self.half_width
            && screen_dy > 0.
            && (screen_dy <= 5. || (0. ..=5.).contains(&dy))
    }

    pub fn active(&self, display: &native::Display, scale: f32) -> bool {
        let mut cursor = POINT::default();
        if unsafe { GetCursorPos(&mut cursor) } == 0 {
            return false;
        }
        let area = work_area(display);
        self.contains(
            (cursor.x - (area.left + area.right) / 2) as f32 / scale,
            (area.bottom - cursor.y) as f32 / scale,
            (display.rect.bottom - cursor.y) as f32 / scale,
        )
    }
}

#[derive(Clone)]
struct Entry {
    members: Vec<(usize, String)>,
    id: String,
    title: String,
    handle: usize,
    path: Option<String>,
    pinned: bool,
}
impl Entry {
    fn owns(&self, h: usize) -> bool {
        self.members.iter().any(|(id, _)| *id == h)
            && path_for(h).is_some_and(|p| p.eq_ignore_ascii_case(&self.id))
    }
}

fn path_for(handle: usize) -> Option<String> {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(handle as HWND, &mut pid);
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if p.is_null() {
            return None;
        }
        let mut buf = [0; 1024];
        let mut len = buf.len() as u32;
        if windows_sys::Win32::Storage::Packaging::Appx::GetApplicationUserModelId(
            p,
            &mut len,
            buf.as_mut_ptr(),
        ) == 0
            && len > 1
        {
            CloseHandle(p);
            return Some(format!(
                "shell:AppsFolder\\{}",
                String::from_utf16_lossy(&buf[..len as usize - 1])
            ));
        }
        len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(p, 0, buf.as_mut_ptr(), &mut len);
        CloseHandle(p);
        (ok != 0).then(|| String::from_utf16_lossy(&buf[..len as usize]))
    }
}

fn bin_icon(full: bool) -> Option<ColorImage> {
    unsafe {
        let mut info = SHSTOCKICONINFO::default();
        info.cbSize = std::mem::size_of_val(&info) as u32;
        if SHGetStockIconInfo(
            if full {
                SIID_RECYCLERFULL
            } else {
                SIID_RECYCLER
            },
            SHGSI_ICON,
            &mut info,
        ) != 0
        {
            return None;
        }
        let img = surface::Surface::icon(info.hIcon);
        DestroyIcon(info.hIcon);
        img
    }
}
fn extract_icon(path: &str, index: i32, side: u32) -> Option<ColorImage> {
    unsafe {
        let mut large = std::ptr::null_mut();
        SHDefExtractIconW(
            native::wide(path).as_ptr(),
            index,
            0,
            &mut large,
            std::ptr::null_mut(),
            side,
        );
        if !large.is_null() {
            let image = surface::Surface::sized_icon(large, side as usize);
            DestroyIcon(large);
            return image;
        }
        None
    }
}
fn file_icon(path: &str, side: u32) -> Option<ColorImage> {
    if path.starts_with("shell:") {
        return drawer::shell_image(path);
    }
    if path.to_ascii_lowercase().ends_with(".lnk") {
        let link = shortcut(path)?;
        let mut icon = [0; 2048];
        let mut index = 0;
        if unsafe { link.GetIconLocation(&mut icon, &mut index) }.is_ok() && icon[0] != 0 {
            let source = String::from_utf16_lossy(&icon[..icon.iter().position(|&v| v == 0)?]);
            if let Some(img) = extract_icon(&source, index, side) {
                return Some(img);
            }
        }
        let target = shortcut_path(path)?;
        if target.to_ascii_lowercase().ends_with(".lnk") {
            return None;
        }
        return file_icon(&target, side);
    }
    if let Some(img) = extract_icon(path, 0, side) {
        return Some(img);
    }
    unsafe {
        let mut info = SHFILEINFOW::default();
        SHGetFileInfoW(
            native::wide(path).as_ptr(),
            0,
            &mut info,
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON,
        );
        if info.hIcon.is_null() {
            return None;
        }
        let image = surface::Surface::icon(info.hIcon);
        DestroyIcon(info.hIcon);
        image
    }
}

pub(super) fn pinnable(s: &str) -> bool {
    if let Some(id) = s.strip_prefix("shell:AppsFolder\\") {
        return !id.is_empty() && !id.contains(['\\', '/', ':', '\0']) && id != "." && id != "..";
    }
    let path = std::path::Path::new(s);
    path.is_absolute()
        && !s.starts_with('\\')
        && path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("exe") || ext.eq_ignore_ascii_case("lnk"))
}

fn shortcut(target: &str) -> Option<windows::Win32::UI::Shell::IShellLinkW> {
    use windows::{
        core::{Interface, PCWSTR},
        Win32::{System::Com::*, UI::Shell::*},
    };
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let file: IPersistFile = link.cast().ok()?;
        file.Load(PCWSTR(native::wide(target).as_ptr()), STGM_READ)
            .ok()?;
        Some(link)
    }
}
pub(super) fn shortcut_path(target: &str) -> Option<String> {
    let link = shortcut(target)?;
    unsafe {
        let mut buf = [0; 1024];
        link.GetPath(&mut buf, std::ptr::null_mut(), 0).ok()?;
        let exe = String::from_utf16_lossy(&buf[..buf.iter().position(|c| *c == 0)?]);
        (!exe.is_empty()).then_some(exe)
    }
}

pub(super) fn pin_id(target: &str) -> String {
    if target.to_ascii_lowercase().ends_with(".lnk") {
        if let Some(exe) = shortcut_path(target)
            .filter(|s| pinnable(s) && s.to_ascii_lowercase().ends_with(".exe"))
        {
            return exe;
        }
    }
    target.to_owned()
}

pub(super) fn pins(state: &Value) -> Vec<String> {
    if let Some(items) = state["dockPins"].as_array() {
        return items
            .iter()
            .filter_map(Value::as_str)
            .filter(|s| pinnable(s))
            .take(12)
            .map(str::to_owned)
            .collect();
    }
    vec![format!(
        r"{}\explorer.exe",
        std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into())
    )]
}

pub(super) fn set_pin(state: &mut Value, id: &str, target: &str, name: &str, enabled: bool) {
    let mut list = pins(state);
    list.retain(|s| !s.eq_ignore_ascii_case(id));
    if enabled {
        if list.len() >= 12 || !pinnable(id) || !pinnable(target) {
            return;
        }
        list.push(id.into());
        state["dockLaunch"][id] = json!({"target":target,"name":name});
        state["dock"] = json!(true);
    } else if let Some(meta) = state["dockLaunch"].as_object_mut() {
        meta.retain(|key, _| !key.eq_ignore_ascii_case(id));
    }
    state["dockPins"] = json!(list);
}

fn wave(distance: f32) -> f32 {
    0.5 + 0.5 * (std::f32::consts::PI * (distance.abs() / 2.45).min(1.)).cos()
}

impl Dock {
    pub fn drawer_open(&self) -> bool {
        self.drawer.is_some()
    }
    fn close_drawer(&mut self) {
        if let Some(drawer) = &mut self.drawer {
            drawer.set_closing(true);
        }
    }
    fn clear_preview(&mut self) {
        self.hover = None;
        self.locked = false;
        self.preview_start = 0;
        self.thumbs.clear();
    }
    pub fn dismiss(&mut self) -> bool {
        let had = self.menu.is_some() || self.drawer.is_some() || self.locked;
        self.menu = None;
        self.close_drawer();
        self.dragging = None;
        self.clear_preview();
        had
    }
    fn select_group(&mut self, e: &Entry, anchor: Pos2, state: &Value) {
        self.clear_preview();
        if state["dockPreview"] == false {
            self.menu = Some(Menu::windows(e, anchor));
        } else {
            self.locked = true;
            self.hover = Some((e.id.clone(), Instant::now()));
        }
    }
    fn update_bin(&mut self, ctx: &Context) {
        if let Some(rx) = &self.bin_result {
            match rx.try_recv() {
                Ok(Some(full)) if self.bin_full != full => {
                    self.bin_full = full;
                    self.icons.remove("bin");
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => return,
                _ => {}
            }
            self.bin_result = None;
        }
        if self
            .bin_checked
            .is_some_and(|t| t.elapsed() < Duration::from_secs(2))
        {
            return;
        }
        self.bin_checked = Some(Instant::now());
        let (tx, rx) = channel();
        self.bin_result = Some(rx);
        let ctx = ctx.clone();
        let previous = self.bin_full;
        std::thread::spawn(move || {
            let mut info = SHQUERYRBINFO {
                cbSize: size_of::<SHQUERYRBINFO>() as u32,
                ..Default::default()
            };
            let result = unsafe { SHQueryRecycleBinW(std::ptr::null(), &mut info) };
            let full = (result >= 0).then_some(info.i64NumItems > 0);
            if tx.send(full).is_ok() && full.is_some_and(|v| v != previous) {
                ctx.request_repaint();
            }
        });
    }
    pub fn position(&mut self, owner: HWND, app: &App, scale: f32) {
        let display = app.display();
        let mut r = work_area(&display);
        self.screen_bottom = display.rect.bottom;
        let (w, h) = if self.drawer_open() {
            r = display.rect;
            (r.right - r.left, (r.bottom - r.top).max(1))
        } else {
            (
                (r.right - r.left).min((WIDTH * scale).round() as i32),
                ((HEIGHT * scale).round() as i32).min(r.bottom - r.top),
            )
        };
        r.top = r.bottom - h;
        let bounds = ((r.left + r.right - w) / 2, r.top, w, h);
        if self.bounds != bounds {
            self.bounds = bounds;
            native::place(owner, r, w, h);
            if self.drawer_open() {
                unsafe {
                    SetWindowPos(
                        app.h,
                        HWND_TOPMOST,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                    );
                }
            }
        }
    }

    fn entries(&mut self, ctx: &Context, pinned: &[String]) -> Vec<Entry> {
        if self
            .refreshed
            .is_none_or(|t| t.elapsed() >= Duration::from_millis(950))
        {
            let mut list: Vec<(usize, String)> = Vec::new();
            unsafe {
                EnumWindows(Some(taskbar::collect), &mut list as *mut _ as isize);
            }
            list.sort_by_key(|(h, _)| {
                self.windows
                    .iter()
                    .position(|(id, _)| id == h)
                    .unwrap_or(usize::MAX)
            });
            self.paths.retain(|id, _| list.iter().any(|(h, _)| h == id));
            self.windows = list;
            self.refreshed = Some(Instant::now());
        }
        ctx.request_repaint_after(Duration::from_secs(if self.drawer_open() && !self.locked {
            3
        } else {
            1
        }));
        let mut entries: Vec<_> = pinned
            .iter()
            .map(|path| {
                let name = std::path::Path::new(path)
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy();
                Entry {
                    members: vec![],
                    id: path.clone(),
                    title: if name.eq_ignore_ascii_case("explorer") {
                        "File Explorer".into()
                    } else {
                        name.into_owned()
                    },
                    handle: 0,
                    path: Some(path.clone()),
                    pinned: true,
                }
            })
            .collect();
        for (handle, title) in &self.windows {
            let path = self
                .paths
                .entry(*handle)
                .or_insert_with(|| path_for(*handle))
                .clone();
            if let Some(item) = entries
                .iter_mut()
                .find(|e| path.as_ref().is_some_and(|p| p.eq_ignore_ascii_case(&e.id)))
            {
                if item.handle == 0 {
                    item.handle = *handle;
                }
                item.members.push((*handle, title.clone()));
                continue;
            }
            entries.push(Entry {
                members: vec![(*handle, title.clone())],
                id: path.clone().unwrap_or_else(|| handle.to_string()),
                title: title.clone(),
                handle: *handle,
                path,
                pinned: false,
            });
        }
        self.icons
            .retain(|key, _| key == "bin" || entries.iter().any(|e| e.id == *key));
        entries
    }

    pub fn draw(&mut self, ctx: &Context, owner: HWND, app: &mut App) {
        self.update_bin(ctx);
        let pinned = pins(&app.state);
        let mut entries = self.entries(ctx, &pinned);
        for entry in entries.iter_mut().filter(|e| e.pinned) {
            let meta = &app.state["dockLaunch"][&entry.id];
            if let Some(name) = meta["name"].as_str() {
                entry.title = name.into();
            }
            if let Some(target) = meta["target"].as_str().filter(|s| pinnable(s)) {
                entry.path = Some(target.into());
            }
        }
        entries.push(Entry {
            id: "bin".into(),
            title: "Recycle Bin".into(),
            members: vec![],
            handle: 0,
            path: None,
            pinned: false,
        });
        let order: Vec<String> =
            serde_json::from_value(app.state["dockOrder"].clone()).unwrap_or_default();
        entries.sort_by_key(|e| {
            order
                .iter()
                .position(|id| id == &e.id)
                .unwrap_or(usize::MAX - usize::from(e.id != "bin"))
        });
        CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
            let area = ui.max_rect();
            let had_menu = self.menu.is_some();
            let escape = ctx.input(|i| i.key_pressed(Key::Escape));
            if escape {
                if self.menu.take().is_none() {
                    if self.hover.is_some() {
                        self.clear_preview();
                    } else if self
                        .drawer
                        .as_mut()
                        .is_some_and(|d| !d.closing && d.escape())
                    {
                        self.close_drawer();
                    }
                }
                ctx.request_repaint();
            }
            let blocked = had_menu || escape;
            if let Some(drawer) = &mut self.drawer {
                self.drawer_progress = drawer.sample(ctx, app.motion);
                if drawer.closing && self.drawer_progress == 0. {
                    self.drawer = None;
                }
            }
            let drawer_open = self.drawer_open();
            let closing = self.drawer.as_ref().is_some_and(|d| d.closing);
            let gap = GAP.get(&app.state);
            let stride = SIZE.get(&app.state) + gap;
            let capacity = ((area.width().min(WIDTH) - 200.) / stride).floor().max(3.) as usize - 1;
            let count = entries.len().min(capacity);
            let overflow = count < entries.len();
            let n = count + usize::from(overflow) + 1;
            let step = stride.min((area.width() - 50.) / (n as f32 + 1.9));
            let elapsed = self
                .appeared
                .get_or_insert_with(Instant::now)
                .elapsed()
                .as_secs_f32();
            let enter = if app.motion {
                spring::ease(elapsed / 0.36)
            } else {
                1.
            };
            if enter < 1. {
                ctx.request_repaint();
            }
            let now = Instant::now();
            let mut cursor = POINT::default();
            unsafe {
                GetCursorPos(&mut cursor);
            }
            let (left, top, w, h) = self.bounds;
            let dx = (cursor.x - left - w / 2).abs() as f32 / ctx.pixels_per_point();
            let dy = (top + h - cursor.y) as f32 / ctx.pixels_per_point();
            let trigger = RevealEdge {
                half_width: step * n as f32 * 0.5 + 32.,
            };
            let near = dx < trigger.half_width && cursor.y < self.screen_bottom;
            let edge = trigger.contains(
                dx,
                dy,
                (self.screen_bottom - cursor.y) as f32 / ctx.pixels_per_point(),
            );
            let auto = app.state["dockAuto"] == true;
            let last = self.last_inside.get_or_insert(now);
            let delay = Duration::from_millis(DELAY.get(&app.state) as u64);
            if !auto
                || drawer_open
                || had_menu
                || self.locked
                || self.feedback.is_some()
                || self.dragging.is_some()
                || self.hover.is_some()
                || (near && (edge || (dy < stride + 36. && !self.concealed)))
                || ctx.input(|i| i.pointer.hover_pos().is_some())
            {
                *last = now;
            }
            if auto && !drawer_open && !had_menu && !self.locked {
                ctx.request_repaint_after(Duration::from_millis(65));
            }
            let hide = auto && *last != now && last.elapsed() > delay;
            self.concealed = hide;
            let hidden = if app.motion {
                tween(ctx, "dock-hidden", hide, 0.22)
            } else {
                u8::from(hide) as f32
            };
            if hidden >= 1. {
                self.blur_rect = None;
                self.sleeping = Some(trigger);
                return;
            }
            let base = area.bottom() - 21. + (stride + 40.) * (1. - enter + hidden);
            let center = area.center().x;
            let mouse = ctx.input(|i| i.pointer.hover_pos());
            let magnify = app.motion
                && app.state["dockZoom"] != false
                && !blocked
                && !self.locked
                && !drawer_open;
            let mut widths = Vec::with_capacity(n);
            for i in 0..n {
                let origin = center + (i as f32 + 0.5 - n as f32 * 0.5) * step;
                let proximity = mouse
                    .filter(|p| magnify && p.y > base - 78.)
                    .map_or(0., |p| wave((p.x - origin) / step));
                widths.push(
                    step + spring::track(ctx, Id::new(("dock-wave", i)), proximity)
                        * step
                        * ZOOM.get(&app.state)
                        / 100.,
                );
            }
            let total: f32 = widths.iter().sum();
            let mut x = center - total * 0.5;
            let p = ui.painter().clone();
            let change = spring::track(ctx, Id::new("dock-count"), n as f32) - n as f32;
            let bar = Rect::from_center_size(
                pos2(center, base - (step - gap) * 0.5 + 2.),
                vec2((total + change * step).max(step) + 18., step - gap + 22.),
            );
            let amount = transparency(&app.state);
            self.blur_rect = (amount > 0. && app.state["dockBlur"] != false).then_some(bar);
            if let Some(drawer) = &mut self.drawer {
                match drawer.draw(
                    ui,
                    bar,
                    self.drawer_progress,
                    blocked || self.locked,
                    &mut app.state,
                ) {
                    DrawerAction::None => {}
                    DrawerAction::Close => self.close_drawer(),
                    DrawerAction::Launch(target) => {
                        self.close_drawer();
                        native::launch(&target);
                    }
                    DrawerAction::Menu(item, point) => {
                        let id = pin_id(&item.target);
                        let entry = Entry {
                            pinned: pinned.iter().any(|p| p.eq_ignore_ascii_case(&id)),
                            id,
                            title: item.name.clone(),
                            path: Some(item.target.clone()),
                            members: vec![],
                            handle: 0,
                        };
                        let grouped = drawer.grouped(&item, &app.state);
                        self.clear_preview();
                        let mut menu =
                            Menu::for_entry(&entry, point, Some(item), &app.state, false);
                        if grouped {
                            menu.allow_remove();
                        }
                        self.menu = Some(menu);
                        ctx.request_repaint();
                    }
                }
            }
            p.rect_filled(
                bar,
                20,
                Color32::from_rgba_unmultiplied(
                    theme::BG.r(),
                    theme::BG.g(),
                    theme::BG.b(),
                    ((100. - amount) * 2.55).round() as u8,
                ),
            );
            p.rect_stroke(
                bar,
                20,
                Stroke::new(1_f32, Color32::from_white_alpha(66)),
                StrokeKind::Inside,
            );
            let mut hovered = None;
            let mut anchor = center;
            let mut slots = Vec::new();
            let mut clicked_group = false;
            for (slot_index, width) in widths.into_iter().enumerate() {
                let i = slot_index.saturating_sub(1);
                let item = entries.get(i).filter(|_| slot_index != 0 && i < count);
                let more = slot_index > 0 && i == count && overflow;
                let (key, title) = match item {
                    Some(e) => (e.id.as_str(), e.title.as_str()),
                    None if more => ("more", "More windows"),
                    None => ("drawer", "App Drawer"),
                };
                let slot = slot_index as f32 - (n as f32 - 1.) * 0.5;
                let shift = (spring::track(ctx, Id::new(("dock-slot", key)), slot) - slot) * step;
                let cx = x + width * 0.5 + shift;
                if item.is_some() {
                    slots.push(cx);
                }
                let side = width - gap;
                let hit = Rect::from_min_max(
                    pos2(x, (base - side - 4.).min(bar.top())),
                    pos2(x + width, bar.bottom()),
                );
                x += width;
                let r = ui
                    .interact(
                        hit.translate(vec2(shift, 0.)),
                        Id::new(("dock", key)),
                        if item.is_some() {
                            Sense::click_and_drag()
                        } else {
                            Sense::click()
                        },
                    )
                    .on_hover_cursor(CursorIcon::PointingHand);
                r.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, title));
                if !blocked && !closing && r.drag_started() {
                    self.clear_preview();
                    self.dragging = Some(key.to_string());
                }
                if item.is_some()
                    && mouse.is_some_and(|pos| pos.x >= hit.left() && pos.x < hit.right())
                {
                    if let Some(from) = self
                        .dragging
                        .as_ref()
                        .and_then(|id| entries.iter().position(|e| &e.id == id))
                    {
                        if from != i {
                            let mut ids: Vec<_> = entries.iter().map(|e| e.id.clone()).collect();
                            let path = ids.remove(from);
                            ids.insert(i, path);
                            ids.extend(
                                order
                                    .iter()
                                    .filter(|id| !entries.iter().any(|e| e.id == **id))
                                    .take(64)
                                    .cloned(),
                            );
                            app.state["dockOrder"] = json!(ids);
                            ctx.request_repaint();
                        }
                    }
                }
                let mut lift = 0.;
                if let Some((_, start)) =
                    self.bounce.as_ref().filter(|(k, _)| k == key && app.motion)
                {
                    let t = start.elapsed().as_secs_f32() / 0.56;
                    if t < 1. {
                        lift = (t * std::f32::consts::TAU).sin().abs() * (1. - t) * 25.;
                        ctx.request_repaint();
                    }
                }
                let press = tween(ctx, r.id.with("press"), r.is_pointer_button_down_on(), 0.08);
                let icon = Rect::from_center_size(
                    pos2(
                        if r.dragged() {
                            mouse.map_or(cx, |p| p.x)
                        } else {
                            cx
                        },
                        base - side * 0.5 - lift,
                    ),
                    Vec2::splat(side - press * 4.),
                );
                if let Some(e) = item {
                    let tex = self.icons.entry(e.id.clone()).or_insert_with(|| {
                        let image = (if key == "bin" {
                            bin_icon(self.bin_full)
                        } else {
                            e.path.as_deref().and_then(|path| file_icon(path, 128))
                        })
                        .or_else(|| {
                            if e.handle != 0 {
                                taskbar::window_icon(e.handle as HWND)
                            } else {
                                None
                            }
                        });
                        image.map(|img| ctx.load_texture("dock-icon", img, TextureOptions::LINEAR))
                    });
                    if let Some(tex) = tex.as_ref() {
                        Image::new(tex).paint_at(ui, icon);
                    } else {
                        p.rect_filled(icon, 10, TRACK);
                        p.text(
                            icon.center(),
                            Align2::CENTER_CENTER,
                            title.chars().next().unwrap_or('?'),
                            semi(side * 0.5),
                            TEXT,
                        );
                    }
                    if e.handle != 0 && app.state["dockDots"] != false {
                        p.circle_filled(pos2(cx, base + 6.), 2., TEXT);
                    }
                } else if more {
                    p.rect_filled(icon, (side * 0.24) as u8, TRACK);
                    icons::draw(&p, icons::Icon::ChevronUp, icon.center(), side * 0.62, TEXT);
                } else {
                    p.rect_filled(
                        icon,
                        (side * 0.26) as u8,
                        if drawer_open { BLUE_FILL } else { CARD },
                    );
                    p.rect_stroke(
                        icon,
                        (side * 0.26) as u8,
                        Stroke::new(1_f32, Color32::from_white_alpha(65)),
                        StrokeKind::Inside,
                    );
                    for j in 0..9 {
                        let offset = vec2((j % 3) as f32 - 1., (j / 3) as f32 - 1.)
                            * side
                            * (0.214 + 0.035 * self.drawer_progress);
                        p.rect_filled(
                            Rect::from_center_size(
                                icon.center() + offset,
                                Vec2::splat(side * 0.147),
                            ),
                            (side * 0.046).round() as u8,
                            TEXT,
                        );
                    }
                }
                if blocked
                    || (closing && slot_index != 0)
                    || self.drawer.as_ref().is_some_and(|d| d.drag.is_some())
                {
                    continue;
                }
                if self.hover.as_ref().is_some_and(|(id, _)| id == key) {
                    anchor = cx;
                }
                if r.hovered()
                    && !self.locked
                    && !drawer_open
                    && self.dragging.is_none()
                    && app.state["dockPreview"] != false
                    && item.is_some_and(|e| e.handle != 0)
                {
                    hovered = Some(key.to_string());
                    anchor = cx;
                }
                if (r.hovered() || r.has_focus())
                    && !drawer_open
                    && !self.locked
                    && self.dragging.is_none()
                    && app.state["dockLabels"] != false
                    && self.thumbs.0.is_empty()
                {
                    let text = widgets::fitted(&p, title, semi(12.5), TEXT, 290.);
                    let half = text.size().x * 0.5 + 10.;
                    let label = Rect::from_center_size(
                        pos2(
                            cx.clamp(half, area.right() - half),
                            (icon.top() - 22.).max(15.),
                        ),
                        vec2(half * 2., 26.),
                    );
                    p.rect_filled(label, 8, MENU);
                    p.rect_stroke(label, 8, Stroke::new(1_f32, SEPARATOR), StrokeKind::Inside);
                    p.galley(label.center() - text.size() * 0.5, text, TEXT);
                    if r.has_focus() {
                        p.rect_stroke(
                            icon.expand(2.),
                            9,
                            Stroke::new(2_f32, ACCENT_TEXT),
                            StrokeKind::Outside,
                        );
                    }
                }
                let point = pos2(cx, bar.top());
                if r.secondary_clicked()
                    || r.has_focus() && ctx.input(|i| i.modifiers.shift && i.key_pressed(Key::F10))
                {
                    if let Some(e) = item {
                        self.clear_preview();
                        hovered = None;
                        self.menu =
                            Some(Menu::for_entry(e, point, None, &app.state, self.bin_full));
                        native::show_search(owner);
                        ctx.request_repaint();
                    }
                } else if widgets::fired(&r) {
                    r.surrender_focus();
                    hovered = None;
                    self.clear_preview();
                    if slot_index != 0 && app.state["dockBounce"] != false {
                        self.bounce = Some((key.into(), Instant::now()));
                    }
                    if let Some(e) = item {
                        if e.members.len() > 1 {
                            self.select_group(e, point, &app.state);
                            clicked_group = true;
                            anchor = cx;
                            native::show_search(owner);
                        } else {
                            self.close_drawer();
                            activate(e);
                        }
                    } else if more {
                        self.menu = Some(Menu::overflow(&entries[count..], point));
                        native::show_search(owner);
                    } else {
                        if let Some(drawer) = &mut self.drawer {
                            drawer.set_closing(!drawer.closing);
                        } else {
                            self.drawer = Some(Drawer::new(ctx.clone()));
                        }
                    }
                    ctx.request_repaint();
                }
            }
            if let Some(drawer) = &mut self.drawer {
                if drawer.drag.is_some() {
                    let drop = mouse
                        .filter(|pos| bar.expand(10.).contains(*pos))
                        .map(|pos| slots.partition_point(|x| *x < pos.x));
                    if let Some(i) = drop {
                        let x = slots.get(i).map_or_else(
                            || slots.last().copied().unwrap_or(center) + step / 2.,
                            |v| v - step / 2.,
                        );
                        p.rect_filled(
                            Rect::from_center_size(
                                pos2(x, bar.center().y),
                                vec2(3., bar.height() - 12.),
                            ),
                            2,
                            ACCENT_TEXT,
                        );
                    }
                    if let Some(pos) = mouse {
                        drawer.drag_icon(ui, pos);
                    }
                    if !ctx.input(|i| i.pointer.primary_down()) {
                        if let Some((item, i)) = drawer.drag.take().zip(drop) {
                            let id = pin_id(&item.target);
                            if !pin_at(
                                &mut app.state,
                                &entries,
                                &order,
                                i,
                                &id,
                                &item.target,
                                &item.name,
                            ) {
                                self.feedback = Some(("Dock is full. Unpin an app first.", now));
                            }
                        }
                        ctx.request_repaint();
                    }
                }
            }
            if let Some(key) = hovered {
                self.last_hover = Some(now);
                if self.hover.as_ref().is_none_or(|(id, _)| *id != key) {
                    self.thumbs.clear();
                    self.preview_start = 0;
                    self.hover = Some((key, now));
                }
            }
            let mut keep = false;
            if let Some((id, start)) = &self.hover {
                if !self.locked {
                    ctx.request_repaint_after(Duration::from_millis(40));
                }
                if let Some(e) = entries
                    .iter()
                    .find(|e| e.id == *id && !e.members.is_empty())
                {
                    keep = self.dragging.is_none() && app.state["dockPreview"] != false;
                    let ready = start.elapsed().as_millis() >= WAIT.get(&app.state) as u128;
                    if keep
                        && (self.locked
                            || ready && (self.last_hover == Some(now) || !self.thumbs.0.is_empty()))
                    {
                        let cols = e
                            .members
                            .len()
                            .min(((area.width() - 12.) / 140.) as usize)
                            .max(1);
                        let width = PREVIEW
                            .get(&app.state)
                            .min((area.width() - 12.) / cols as f32);
                        let left = (anchor - width * cols as f32 / 2.)
                            .clamp(6., (area.width() - 6. - width * cols as f32).max(6.));
                        let bottom = base - (stride * 1.75 - gap + 10.).min(158.);
                        let height = (width * 0.55 + 43.).min(bottom - 42.);
                        let panel = Rect::from_min_size(
                            pos2(left, bottom - height),
                            vec2(width * cols as f32, height),
                        );
                        let inside =
                            mouse.is_some_and(|pt| panel.expand2(vec2(0., 38.)).contains(pt));
                        if inside {
                            self.last_hover = Some(now);
                        }
                        if !clicked_group && ctx.input(|i| i.pointer.any_pressed()) && !inside {
                            keep = false;
                        }
                        let last = e.members.len() - cols;
                        self.preview_start = self.preview_start.min(last);
                        if last > 0 {
                            let mut pager =
                                ui.new_child(UiBuilder::new().max_rect(Rect::from_center_size(
                                    panel.center_top() - vec2(0., 19.),
                                    vec2(128., 34.),
                                )));
                            pager.painter().rect_filled(pager.max_rect(), 14, MENU);
                            pager.horizontal_centered(|ui| {
                                if widgets::fired(&widgets::icon_button(
                                    ui,
                                    icons::Icon::ChevronLeft,
                                    "Previous windows",
                                    30.,
                                )) {
                                    self.preview_start = self.preview_start.saturating_sub(cols);
                                }
                                ui.label(plain(
                                    format!("{} / {}", self.preview_start + 1, e.members.len()),
                                    12.,
                                    TEXT,
                                ));
                                if widgets::fired(&widgets::icon_button(
                                    ui,
                                    icons::Icon::ChevronRight,
                                    "Next windows",
                                    30.,
                                )) {
                                    self.preview_start = (self.preview_start + cols).min(last);
                                }
                            });
                        }
                        let visible = &e.members[self.preview_start..self.preview_start + cols];
                        if self
                            .thumbs
                            .0
                            .keys()
                            .any(|h| !visible.iter().any(|m| m.0 == *h))
                        {
                            self.thumbs.clear();
                        }
                        for (j, (h, title)) in visible.iter().enumerate() {
                            let tile = Rect::from_min_size(
                                panel.min + vec2(j as f32 * width, 0.),
                                vec2(width, height),
                            )
                            .shrink(2.);
                            let body = Rect::from_min_max(tile.min + vec2(0., 34.), tile.max);
                            let response = ui
                                .interact(body, Id::new(("preview", h)), Sense::click())
                                .on_hover_cursor(CursorIcon::PointingHand);
                            response.widget_info(|| {
                                WidgetInfo::labeled(WidgetType::Button, true, title)
                            });
                            if clicked_group && j == 0 {
                                response.request_focus();
                            }
                            let controls = mouse.is_some_and(|pt| tile.contains(pt))
                                || response.has_focus()
                                || ctx.memory(|m| {
                                    (0..3).any(|index| m.has_focus(response.id.with(index)))
                                });
                            p.rect_filled(tile, 12, if response.hovered() { TRACK } else { MENU });
                            if response.has_focus() {
                                p.rect_stroke(
                                    tile,
                                    12,
                                    Stroke::new(1.5_f32, ACCENT_TEXT),
                                    StrokeKind::Inside,
                                );
                            }
                            let label = widgets::fitted(
                                &p,
                                title,
                                semi(12.),
                                TEXT,
                                width - if controls { 110. } else { 24. },
                            );
                            p.galley(tile.min + vec2(9., 9.), label, TEXT);
                            if controls {
                                if let Some(action) =
                                    menu::preview_controls(ui, response.id, tile, *h)
                                {
                                    if e.owns(*h) {
                                        action.apply(*h);
                                        self.refreshed = None;
                                        ctx.request_repaint_after(Duration::from_millis(120));
                                    }
                                }
                            }
                            self.thumbs.show(
                                owner,
                                *h,
                                Rect::from_min_max(
                                    tile.min + vec2(7., 35.),
                                    tile.max - vec2(7., 7.),
                                ),
                                ctx.pixels_per_point(),
                            );
                            if widgets::fired(&response) {
                                self.close_drawer();
                                restore(*h);
                                keep = false;
                            }
                        }
                    }
                    keep &= self.locked
                        || self.last_hover.is_some_and(|t| {
                            t.elapsed()
                                < Duration::from_millis(if self.thumbs.0.is_empty() {
                                    1
                                } else {
                                    350
                                })
                        });
                }
            }
            if !keep {
                self.clear_preview();
            }
            if had_menu || self.menu.is_none() {
                self.show_menu(ui, owner, &mut app.state);
            }
            if let Some((text, start)) = self.feedback {
                let delay = Duration::from_secs(3);
                if start.elapsed() >= delay {
                    self.feedback = None;
                } else {
                    ctx.request_repaint_after(delay.saturating_sub(start.elapsed()));
                    let rect =
                        Rect::from_center_size(bar.center_top() - vec2(0., 26.), vec2(310., 34.));
                    p.rect_filled(rect, 14, MENU);
                    p.text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        text,
                        regular(13.),
                        TEXT,
                    );
                }
            }
            if !ctx.input(|i| i.pointer.primary_down()) {
                self.dragging = None;
            }
            if self.drawer.as_ref().is_some_and(|d| d.closing) {
                ctx.request_repaint();
            }
        });
    }
}

fn pin_at(
    state: &mut Value,
    entries: &[Entry],
    order: &[String],
    index: usize,
    id: &str,
    target: &str,
    name: &str,
) -> bool {
    let list = pins(state);
    if !list.iter().any(|p| p.eq_ignore_ascii_case(id)) {
        if list.len() >= 12 {
            return false;
        }
        set_pin(state, id, target, name, true);
    }
    let mut ids: Vec<_> = entries.iter().map(|e| e.id.clone()).collect();
    let mut index = index.min(ids.len());
    if let Some(from) = entries.iter().position(|e| e.id.eq_ignore_ascii_case(id)) {
        ids.remove(from);
        index -= usize::from(from < index);
    }
    ids.insert(index, id.into());
    ids.extend(
        order
            .iter()
            .filter(|key| !key.eq_ignore_ascii_case(id) && !entries.iter().any(|e| e.id == **key))
            .take(64)
            .cloned(),
    );
    state["dockOrder"] = json!(ids);
    true
}

fn activate(item: &Entry) {
    if item.id == "bin" {
        native::launch("shell:RecycleBinFolder");
        return;
    }
    if item.handle == 0 {
        if let Some(path) = &item.path {
            native::launch(path);
        }
        return;
    }
    restore(item.handle);
}
fn restore(handle: usize) {
    unsafe {
        let hwnd = handle as HWND;
        if IsIconic(hwnd) != 0 {
            ShowWindowAsync(hwnd, SW_RESTORE);
        }
        SetForegroundWindow(hwnd);
    }
}

#[test]
fn drawer_drop_preserves_capacity_and_moves_existing_pin() {
    let paths: Vec<_> = (0..12).map(|i| format!(r"C:\Apps\{i}.exe")).collect();
    let entries: Vec<_> = paths
        .iter()
        .map(|s| Entry {
            id: s.clone(),
            title: String::new(),
            members: Vec::new(),
            pinned: true,
            handle: 0,
            path: Some(s.clone()),
        })
        .collect();
    let mut state = json!({"dockPins":paths,"searchPins":[]});
    let before = state.clone();
    let extra = r"C:\Apps\new.exe";
    assert!(!pin_at(&mut state, &entries, &[], 2, extra, extra, "New"));
    assert_eq!(state, before);
    assert!(pin_at(
        &mut state,
        &entries,
        &[],
        4,
        &paths[0],
        &paths[0],
        "App"
    ));
    assert_eq!(state["dockOrder"][3], paths[0]);
    assert_eq!(state["dockOrder"].as_array().unwrap().len(), 12);
    assert_eq!(state["dockPins"], before["dockPins"]);
    assert_eq!(state["searchPins"], before["searchPins"]);
}

#[test]
fn dock_wakes_at_work_area_and_screen_edges() {
    let edge = RevealEdge { half_width: 140. };
    assert!(edge.contains(-130., 3., 51.));
    assert!(edge.contains(50., -47., 1.));
    assert!(!edge.contains(200., 0., 1.));
    assert!(!edge.contains(0., -48., 0.));
    assert!(!edge.contains(0., 50., 98.));
}

#[test]
fn dock_transparency_preserves_opacity_and_ignores_search() {
    assert_eq!(transparency(&json!({"dockOpacity":35})), 65.);
    assert_eq!(transparency(&json!({"searchTransparency":5})), 33.);
    assert_eq!(
        transparency(&json!({"dockOpacity":35,"dockTransparency":0})),
        0.
    );
    assert_eq!(transparency(&json!({"dockTransparency":100})), 80.);
}

#[test]
fn search_pin_keeps_shortcut_and_search_order() {
    let mut state = json!({"dock":false,"searchPins":[{"name":"Editor"}]});
    let exe = r"C:\Apps\editor.exe";
    let shortcut = r"C:\Programs\Editor.lnk";
    set_pin(&mut state, exe, shortcut, "Editor", true);
    assert_eq!(state["dock"], true);
    assert_eq!(state["dockLaunch"][exe]["target"], shortcut);
    assert_eq!(pins(&state).len(), 2);
    set_pin(&mut state, exe, shortcut, "Editor", false);
    assert_eq!(pins(&state).len(), 1);
    assert_eq!(state["searchPins"][0]["name"], "Editor");
    assert!(pinnable(r"shell:AppsFolder\Publisher.App_123!App"));
    assert!(!pinnable(r"C:\Notes.txt"));
}

#[test]
fn magnification_has_symmetric_falloff() {
    assert_eq!(wave(0.), 1.);
    assert_eq!(wave(-1.), wave(1.));
    assert!(wave(1.) > wave(2.));
    assert_eq!(wave(3.), 0.);
}
