use super::*;
use icons::Icon;
use native::wide;
use std::{
    os::windows::fs::MetadataExt,
    ptr::null,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};
use windows_sys::Win32::{
    Foundation::HWND,
    UI::{Input::KeyboardAndMouse::*, Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
};

pub const WIDTH: f32 = 480.;
pub const RADIUS: u8 = 18;
const BAR_HEIGHT: f32 = 56.;
const ROW_HEIGHT: f32 = 40.;
const HEADER_HEIGHT: f32 = BAR_HEIGHT + 26.;

pub const MODS: [(&str, u32); 4] = [
    ("Alt", MOD_ALT),
    ("Ctrl + Alt", MOD_CONTROL | MOD_ALT),
    ("Ctrl + Shift", MOD_CONTROL | MOD_SHIFT),
    ("Alt + Shift", MOD_ALT | MOD_SHIFT),
];
pub fn shortcut(state: &Value) -> (usize, u8) {
    let modifier = state["searchMod"].as_u64().unwrap_or_default() as usize;
    let key = state["searchKey"]
        .as_u64()
        .and_then(|v| u8::try_from(v).ok())
        .filter(u8::is_ascii_uppercase)
        .unwrap_or(b'S');
    (modifier.min(MODS.len() - 1), key)
}
pub fn register(h: HWND, state: &Value) -> bool {
    let (modifier, key) = shortcut(state);
    unsafe {
        UnregisterHotKey(h, 2);
        RegisterHotKey(h, 2, MODS[modifier].1 | MOD_NOREPEAT, key as u32) != 0
    }
}

const SETTINGS: &[(&str, &str)] = &[
    ("Windows Settings", ""),
    ("Display and brightness", "display"),
    ("Sound and volume", "sound"),
    ("Wi-Fi", "network-wifi"),
    ("Bluetooth and devices", "bluetooth"),
    ("Power and battery", "powersleep"),
    ("Windows Update", "windowsupdate"),
    ("Installed apps", "appsfeatures"),
    ("Startup apps", "startupapps"),
    ("Network and Internet", "network"),
    ("Notifications", "notifications"),
    ("Storage", "storagesense"),
    ("Personalization", "personalization"),
    ("Background wallpaper", "personalization-background"),
    ("Date and time", "dateandtime"),
    ("Taskbar", "taskbar"),
    ("Mouse", "mousetouchpad"),
    ("Accounts", "yourinfo"),
    ("Privacy", "privacy"),
    ("Accessibility", "easeofaccess"),
    ("System information", "about"),
    ("Default apps", "defaultapps"),
    ("Languages", "regionlanguage"),
];

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Source {
    App,
    Setting,
    Folder,
    File,
}
#[derive(Clone, Debug)]
pub(super) struct Item {
    pub name: String,
    pub target: String,
    source: Source,
}
impl Item {
    fn packaged(&self) -> bool {
        self.target.starts_with("shell:AppsFolder\\")
    }
    fn open(&self, h: HWND, admin: bool) -> bool {
        let verb = wide(if admin { "runas" } else { "open" });
        let target = wide(&self.target);
        unsafe {
            ShellExecuteW(
                h,
                verb.as_ptr(),
                target.as_ptr(),
                null(),
                null(),
                SW_SHOWNORMAL,
            ) as usize
                > 32
        }
    }
}

fn rank(name: &str, query: &str, words: &[&str]) -> Option<u8> {
    if !words.iter().all(|word| name.contains(word)) {
        return None;
    }
    Some(if name == query {
        0
    } else if name.starts_with(query) {
        1
    } else if words.iter().all(|w| {
        name.split(|c: char| !c.is_alphanumeric())
            .any(|part| part.starts_with(w))
    }) {
        2
    } else {
        3
    })
}
#[derive(Default)]
struct Index {
    apps: Vec<(String, Item)>,
    // Adjacent files share their directory. Only matching rows need full paths.
    directories: Vec<(PathBuf, String)>,
}
impl Index {
    fn add(&mut self, item: Item) {
        self.apps.push((item.name.to_lowercase(), item));
    }
    fn file(&mut self, item: Item) {
        let Some(parent) = std::path::Path::new(&item.target).parent() else {
            return;
        };
        if self.directories.last().is_none_or(|(p, _)| p != parent) {
            self.directories.push((parent.into(), String::new()));
        }
        let names = &mut self.directories.last_mut().unwrap().1;
        names.push(if item.source == Source::Folder {
            'd'
        } else {
            'f'
        });
        names.push_str(&item.name);
        names.push('\0');
        names.push_str(&item.name.to_lowercase());
        names.push('\0');
    }
    fn best(&self, query: &str, limit: usize) -> Vec<Item> {
        let folder_query = query.strip_prefix("folder:");
        let query = folder_query.unwrap_or(query).trim();
        let words: Vec<_> = query.split_whitespace().collect();
        let mut matches = Vec::with_capacity(limit + 1);
        let mut push = |name: &str, source: Source, make: &dyn Fn() -> Item| {
            if folder_query.is_some() && source != Source::Folder {
                return;
            }
            let Some(score) = rank(name, query, &words) else {
                return;
            };
            let order = (score, source, name.len());
            let index = matches.partition_point(|(other, _)| *other <= order);
            if index < limit {
                matches.insert(index, (order, make()));
                matches.truncate(limit);
            }
        };
        for (name, item) in &self.apps {
            push(name, item.source, &|| item.clone());
        }
        for (dir, names) in &self.directories {
            let mut entries = names.split_terminator('\0');
            while let (Some(original), Some(lower)) = (entries.next(), entries.next()) {
                let source = if original.starts_with('d') {
                    Source::Folder
                } else {
                    Source::File
                };
                push(lower, source, &|| Item {
                    name: original[1..].into(),
                    target: dir.join(&original[1..]).to_string_lossy().into_owned(),
                    source,
                });
            }
        }
        matches.into_iter().map(|(_, item)| item).collect()
    }
}

fn walk(roots: Vec<PathBuf>, apps: bool, stop: &AtomicBool, mut push: impl FnMut(Item)) {
    let mut roots_left = roots.len();
    let mut dirs = std::collections::VecDeque::from(roots);
    while let Some(dir) = dirs.pop_front() {
        if stop.load(Ordering::Relaxed) {
            return;
        }
        let root = roots_left > 0;
        roots_left = roots_left.saturating_sub(1);
        if root
            && !apps
            && !fs::symlink_metadata(&dir)
                .is_ok_and(|m| m.is_dir() && m.file_attributes() & (0x2 | 0x4 | 0x400) == 0)
        {
            continue;
        }
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        if root && !apps {
            if let Some(name) = dir.file_name() {
                push(Item {
                    name: name.to_string_lossy().into_owned(),
                    target: dir.to_string_lossy().into_owned(),
                    source: Source::Folder,
                });
            }
        }
        for e in entries.flatten() {
            if stop.load(Ordering::Relaxed) {
                return;
            }
            let Ok(meta) = e.metadata() else { continue };
            if meta.file_attributes() & (0x2 | 0x4 | 0x400) != 0 {
                continue;
            }
            let path = e.path();
            let folder = meta.is_dir();
            if folder {
                dirs.push_back(path.clone());
            }
            let source = if apps {
                if folder
                    || !path.extension().is_some_and(|x| {
                        x.eq_ignore_ascii_case("lnk") || x.eq_ignore_ascii_case("exe")
                    })
                {
                    continue;
                }
                Source::App
            } else if folder {
                Source::Folder
            } else {
                Source::File
            };
            let name = if apps {
                path.file_stem()
            } else {
                path.file_name()
            }
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
            push(Item {
                name,
                target: path.to_string_lossy().into_owned(),
                source,
            });
        }
    }
}
fn installed(stop: &AtomicBool, mut add: impl FnMut(Item)) -> windows::core::Result<()> {
    use windows::{
        core::w,
        Win32::{System::Com::*, UI::Shell::*},
    };
    unsafe fn name(item: &IShellItem, kind: SIGDN) -> Option<String> {
        let ptr = item.GetDisplayName(kind).ok()?;
        let value = ptr.to_string().ok();
        CoTaskMemFree(Some(ptr.0.cast()));
        value
    }
    unsafe {
        let folder: IShellItem = SHCreateItemFromParsingName(w!("shell:AppsFolder"), None)?;
        let iter: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
        let mut slot = [None];
        while !stop.load(Ordering::Relaxed) && iter.Next(&mut slot, None).is_ok() {
            let Some(item) = slot[0].take() else { break };
            if let (Some(name), Some(id)) = (
                name(&item, SIGDN_NORMALDISPLAY),
                name(&item, SIGDN_PARENTRELATIVEPARSING),
            ) {
                let target = format!("shell:AppsFolder\\{id}");
                if dock::pinnable(&target) {
                    add(Item {
                        name,
                        target,
                        source: Source::App,
                    });
                }
            }
        }
    }
    Ok(())
}

pub(super) fn applications(stop: &AtomicBool) -> Vec<Item> {
    use windows::Win32::System::Com::*;
    let paths = ["APPDATA", "ProgramData"]
        .into_iter()
        .filter_map(std::env::var_os)
        .map(|p| PathBuf::from(p).join(r"Microsoft\Windows\Start Menu\Programs"))
        .collect();
    let mut apps = std::collections::BTreeMap::new();
    let mut blocked = std::collections::HashSet::new();
    unsafe {
        let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        walk(paths, true, stop, |app| {
            let name = app.name.to_lowercase();
            if com && app.target.to_ascii_lowercase().ends_with(".lnk") {
                if let Some(target) = dock::shortcut_path(&app.target) {
                    if !application_target(&target) {
                        blocked.insert(name);
                        return;
                    }
                }
            }
            apps.entry(name).or_insert(app);
        });
        if com {
            let _ = installed(stop, |app| {
                let name = app.name.to_lowercase();
                if !blocked.contains(&name) {
                    apps.entry(name).or_insert(app);
                }
            });
            CoUninitialize();
        }
    }
    apps.into_values().collect()
}
fn application_target(target: &str) -> bool {
    std::path::Path::new(target).extension().is_some_and(|ext| {
        ["exe", "com", "msc", "cpl", "cmd", "bat", "appref-ms"]
            .iter()
            .any(|s| ext.eq_ignore_ascii_case(s))
    })
}

#[test]
fn drawer_excludes_document_and_folder_shortcuts() {
    assert!(application_target(r"C:\Tools\Editor.EXE"));
    assert!(!application_target(r"C:\Notes\private.docx"));
    assert!(!application_target(r"C:\Documents"));
    assert!(!application_target(r"C:\Tools\Help.chm"));
    assert!(dock::pinnable("shell:AppsFolder\\Vendor.DesktopApp"));
    assert!(!dock::pinnable("shell:AppsFolder\\..\\Downloads"));
}
fn file_roots(state: &Value) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    for key in ["USERPROFILE", "OneDrive", "PUBLIC"] {
        if let Some(root) = std::env::var_os(key) {
            for folder in [
                "Desktop",
                "Documents",
                "Downloads",
                "Pictures",
                "Music",
                "Videos",
            ] {
                let path = PathBuf::from(&root).join(folder);
                if !roots.contains(&path) {
                    roots.push(path);
                }
            }
        }
    }
    if let Some(path) = state["searchFolder"].as_str().filter(|s| !s.is_empty()) {
        let path = PathBuf::from(path);
        if !roots.iter().any(|r| path.starts_with(r)) {
            roots.retain(|r| !r.starts_with(&path));
            roots.push(path);
        }
    }
    roots
}

struct Results {
    query: String,
    rows: Vec<Item>,
    scanning: bool,
}
pub(super) fn toggle_search_pin(state: &mut Value, item: &Item) {
    let mut pins = state["searchPins"].as_array().cloned().unwrap_or_default();
    let count = pins.len();
    pins.retain(|p| p["target"] != item.target);
    if pins.len() == count {
        pins.insert(0, json!({"name":item.name,"target":item.target}));
    }
    state["searchPins"] = Value::Array(pins);
}
fn escape_key(ui: &mut Ui, label: &str) -> bool {
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        let (rect, r) = ui.allocate_exact_size(vec2(36., 30.), Sense::click());
        let r = r.on_hover_cursor(CursorIcon::PointingHand);
        r.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, label));
        let key = rect.shrink2(vec2(2., 4.));
        if r.hovered() {
            ui.painter().rect_filled(key, 7, TRACK);
        }
        let border = if r.has_focus() {
            ACCENT
        } else {
            Color32::from_gray(95)
        };
        ui.painter()
            .rect_stroke(key, 7, Stroke::new(1_f32, border), StrokeKind::Inside);
        ui.painter().text(
            key.center(),
            Align2::CENTER_CENTER,
            "esc",
            regular(12.),
            TEXT_2,
        );
        r.clicked()
    })
    .inner
}

struct Actions {
    item: Item,
    labels: Vec<&'static str>,
    dock_id: Option<String>,
    selected: usize,
}
impl Actions {
    fn new(item: &Item, state: &Value, pin: &'static str) -> Self {
        let mut labels = vec!["Open"];
        let mut dock_id = None;
        if matches!(item.source, Source::App | Source::File) && dock::pinnable(&item.target) {
            let id = dock::pin_id(&item.target);
            let list = dock::pins(state);
            if list.iter().any(|s| s.eq_ignore_ascii_case(&id)) {
                labels.push("Unpin from Dock");
            } else if list.len() < 12 {
                labels.push("Pin to Dock");
            }
            dock_id = Some(id);
        }
        if item.source == Source::App {
            labels.push(pin);
            if !item.packaged() {
                labels.push("Run as administrator");
            }
        }
        if item.source != Source::Setting && !item.packaged() {
            labels.extend(["Open file location", "Copy path"]);
        }
        Self {
            item: item.clone(),
            labels,
            dock_id,
            selected: 0,
        }
    }
    fn height(&self) -> f32 {
        BAR_HEIGHT + 6. + self.labels.len() as f32 * 36.
    }
    fn draw(&mut self, ui: &mut Ui, texture: Option<&TextureHandle>) -> Option<&'static str> {
        let ctx = ui.ctx().clone();
        let count = self.labels.len();
        let mut back = ctx.input(|i| i.key_pressed(Key::Escape) || i.key_pressed(Key::ArrowLeft));
        widgets::row(ui, BAR_HEIGHT - 16., |ui| {
            back |= widgets::fired(&widgets::icon_button(
                ui,
                Icon::ChevronLeft,
                "Back to results",
                30.,
            ));
            if let Some(tex) = texture {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(24.), Sense::hover());
                Image::new(tex).paint_at(ui, rect);
            }
            let title = widgets::fitted(
                ui.painter(),
                &self.item.name,
                semi(16.),
                TEXT,
                (ui.available_width() - 54.).max(40.),
            );
            let (rect, _) = ui.allocate_exact_size(title.size(), Sense::hover());
            ui.painter().galley(rect.min, title, TEXT);
            back |= escape_key(ui, "Back to results");
        });
        if back {
            return Some("");
        }
        widgets::separator(ui, 8.);
        ui.add_space(5.);
        let enter = ctx.input(|i| {
            if i.key_pressed(Key::ArrowDown) {
                self.selected = (self.selected + 1) % count;
            }
            if i.key_pressed(Key::ArrowUp) {
                self.selected = (self.selected + count - 1) % count;
            }
            i.key_pressed(Key::Enter)
        });
        let offset = spring::track(
            &ctx,
            Id::new(("action-row", &self.item.target)),
            self.selected as f32,
        ) * 36.;
        let size = vec2(ui.available_width(), 36.);
        ui.painter().rect_filled(
            Rect::from_min_size(ui.cursor().min + vec2(0., offset), size).shrink(1.),
            10,
            Color32::from_rgb(23, 84, 161),
        );
        for (index, &label) in self.labels.iter().enumerate() {
            let (rect, r) = ui.allocate_exact_size(size, Sense::click());
            let r = r.on_hover_cursor(CursorIcon::PointingHand);
            r.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, label));
            if r.hovered()
                && ctx.input(|i| i.pointer.delta() != Vec2::ZERO)
                && index != self.selected
            {
                self.selected = index;
                ctx.request_repaint();
            }
            let icon = match label {
                "Open" => Icon::Play,
                "Pin to Dock" | "Unpin from Dock" => Icon::Monitor,
                "Pin to Search" | "Unpin from Search" => Icon::Search,
                "Run as administrator" => Icon::Lock,
                "Open file location" => Icon::Folder,
                _ => Icon::Copy,
            };
            let p = ui.painter();
            if r.is_pointer_button_down_on() {
                p.rect_filled(rect.shrink(2.), 9, Color32::from_black_alpha(48));
            }
            if r.has_focus() {
                p.rect_stroke(
                    rect.shrink(1.),
                    10,
                    Stroke::new(1_f32, ACCENT_TEXT),
                    StrokeKind::Inside,
                );
            }
            let active = index == self.selected;
            icons::draw(
                p,
                icon,
                rect.left_center() + vec2(22., 0.),
                18.,
                if active { TEXT } else { TEXT_2 },
            );
            p.text(
                rect.left_center() + vec2(43., 0.),
                Align2::LEFT_CENTER,
                label,
                regular(14.),
                TEXT,
            );
            if active {
                p.text(
                    rect.right_center() - vec2(14., 0.),
                    Align2::RIGHT_CENTER,
                    "Enter",
                    regular(12.),
                    TEXT,
                );
            }
            if r.clicked()
                || (enter && active)
                || (r.has_focus() && ctx.input(|i| i.key_pressed(Key::Space)))
            {
                return Some(label);
            }
        }
        None
    }
}
pub struct Search {
    actions: Option<Actions>,
    pub closing: bool,
    pub visibility: spring::Visibility,
    icons: std::collections::HashMap<String, Option<TextureHandle>>,
    icon_tx: Sender<String>,
    icon_rx: Receiver<(String, ColorImage)>,
    query: String,
    selected: usize,
    rows: Vec<Item>,
    tx: Sender<String>,
    rx: Receiver<Results>,
    stop: Arc<AtomicBool>,
    scanning: bool,
    error: bool,
    limit: usize,
    pub bounds: (f32, f32),
}
impl Drop for Search {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
impl Search {
    pub fn new(ctx: Context, state: &Value) -> Self {
        let (tx, queries) = channel::<String>();
        let (results, rx) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let cancel = stop.clone();
        let limit = state["searchLimit"].as_u64().unwrap_or(5).clamp(1, 10) as usize;
        let apps = state["searchApps"] != false;
        let settings = state["searchSettings"] != false;
        let files = state["searchFiles"] != false;
        let folders = state["searchFolders"] != false;
        let roots = file_roots(state);
        let (icon_tx, requests) = channel::<String>();
        let (images, icon_rx) = channel();
        let wake = ctx.clone();
        let done = stop.clone();
        std::thread::spawn(move || unsafe {
            use windows::Win32::System::Com::*;
            use windows_sys::Win32::UI::{Shell::*, WindowsAndMessaging::DestroyIcon};
            if CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_err() {
                return;
            }
            for target in requests {
                if done.load(Ordering::Relaxed) {
                    break;
                }
                let mut info = SHFILEINFOW::default();
                SHGetFileInfoW(
                    wide(&target).as_ptr(),
                    0,
                    &mut info,
                    std::mem::size_of::<SHFILEINFOW>() as u32,
                    SHGFI_ICON,
                );
                let icon = info.hIcon;
                if !icon.is_null() {
                    let image = surface::Surface::icon(icon);
                    DestroyIcon(icon);
                    if let Some(image) = image {
                        if images.send((target, image)).is_err() {
                            break;
                        }
                        wake.request_repaint();
                    }
                }
            }
            CoUninitialize();
        });
        std::thread::spawn(move || {
            let mut items = Index::default();
            if settings {
                for &(name, uri) in SETTINGS {
                    items.add(Item {
                        name: name.into(),
                        target: format!("ms-settings:{uri}"),
                        source: Source::Setting,
                    });
                }
            }
            let mut query = String::new();
            let mut last = Instant::now();
            let update = |items: &Index, q: &mut String, scanning: bool| {
                if let Some(latest) = queries.try_iter().last() {
                    *q = latest;
                }
                if !q.is_empty() {
                    let _ = results.send(Results {
                        rows: items.best(q, limit),
                        query: q.clone(),
                        scanning,
                    });
                    ctx.request_repaint();
                }
            };
            if apps {
                for app in applications(&cancel) {
                    items.add(app);
                }
                update(&items, &mut query, true);
            }
            let mut indexed = !files && !folders;
            loop {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                update(&items, &mut query, !indexed);
                if !indexed && !query.is_empty() && (folders || !query.starts_with("folder:")) {
                    walk(roots.clone(), false, &cancel, |item| {
                        if (item.source == Source::Folder && folders)
                            || (item.source == Source::File && files)
                        {
                            items.file(item);
                        }
                        if last.elapsed() >= Duration::from_millis(120) {
                            update(&items, &mut query, true);
                            last = Instant::now();
                        }
                    });
                    indexed = true;
                    continue;
                }
                let Ok(q) = queries.recv() else { break };
                query = q;
            }
        });
        let mut visibility = spring::Visibility::default();
        visibility.sample(Instant::now(), true, false);
        Self {
            visibility,
            actions: None,
            closing: false,
            icons: Default::default(),
            icon_tx,
            icon_rx,
            query: String::new(),
            selected: 0,
            rows: Vec::new(),
            tx,
            rx,
            stop,
            scanning: false,
            error: false,
            limit,
            bounds: (0., BAR_HEIGHT),
        }
    }
    pub fn height(&self) -> f32 {
        (HEADER_HEIGHT + self.limit as f32 * ROW_HEIGHT).max(BAR_HEIGHT + 6. + 6. * 36.)
    }
    pub fn draw(&mut self, ctx: &Context, h: HWND, state: &mut Value) -> bool {
        let mut close = self.actions.is_none() && ctx.input(|i| i.key_pressed(Key::Escape));
        while let Ok((key, img)) = self.icon_rx.try_recv() {
            if let Some(icon) = self.icons.get_mut(&key) {
                *icon = Some(ctx.load_texture("launcher", img, TextureOptions::LINEAR));
            }
        }
        CentralPanel::default()
            .frame(Frame::NONE.fill(theme::BG).inner_margin(8))
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 0.;
                let display_height = ui.available_height() + 16.;
                let compact = self.query.trim().is_empty()
                    && self.rows.is_empty()
                    && !self.error
                    && [
                        "searchApps",
                        "searchFiles",
                        "searchFolders",
                        "searchSettings",
                    ]
                    .iter()
                    .any(|&k| state[k] != false);
                let desired = if let Some(actions) = &self.actions {
                    actions.height().min(display_height)
                } else if compact {
                    BAR_HEIGHT
                } else {
                    (HEADER_HEIGHT + self.rows.len() as f32 * ROW_HEIGHT).min(display_height)
                };
                let height =
                    spring::track(ctx, Id::new("search-height"), desired).clamp(0., display_height);
                let top = (display_height - height) * 0.5;
                self.bounds = (top, height);
                ui.add_space(top);
                if let Some(actions) = &mut self.actions {
                    let texture = self
                        .icons
                        .get(&actions.item.target)
                        .and_then(Option::as_ref);
                    if let Some(action) = actions.draw(ui, texture) {
                        let item = &actions.item;
                        match action {
                            "Pin to Dock" | "Unpin from Dock" => {
                                if let Some(id) = &actions.dock_id {
                                    dock::set_pin(
                                        state,
                                        id,
                                        &item.target,
                                        &item.name,
                                        action == "Pin to Dock",
                                    );
                                }
                            }
                            "Pin to Search" | "Unpin from Search" => toggle_search_pin(state, item),
                            "Copy path" => ctx.copy_text(item.target.clone()),
                            "Open file location" => {
                                if let Some(parent) = std::path::Path::new(&item.target).parent() {
                                    native::launch(&parent.to_string_lossy());
                                    close = true;
                                }
                            }
                            "Open" | "Run as administrator" => {
                                close = item.open(h, action != "Open");
                                self.error = !close;
                            }
                            _ => {}
                        }
                        self.actions = None;
                        ctx.request_repaint();
                    }
                    return;
                }
                let mut changed = false;
                widgets::row(ui, BAR_HEIGHT - 16., |ui| {
                    ui.add_space(6.);
                    theme::icon(
                        ui,
                        Icon::Search,
                        21.,
                        if self.query.is_empty() {
                            TEXT_2
                        } else {
                            ACCENT_TEXT
                        },
                    );
                    let field = ui.add(
                        TextEdit::singleline(&mut self.query)
                            .font(regular(20.))
                            .frame(false)
                            .text_color(TEXT)
                            .hint_text(plain("Search", 20., TEXT_2))
                            .char_limit(256)
                            .desired_width(ui.available_width() - 56.),
                    );
                    field.request_focus();
                    changed = field.changed();
                    close |= escape_key(ui, "Close search");
                });
                let query = self.query.trim().to_lowercase();
                if changed {
                    self.selected = 0;
                    self.error = false;
                    self.rows.clear();
                    self.scanning = !query.is_empty();
                    let _ = self.tx.send(query.clone());
                }
                while let Ok(result) = self.rx.try_recv() {
                    if result.query == query {
                        self.rows = result.rows;
                        self.scanning = result.scanning;
                    }
                }
                let pins = state["searchPins"].as_array().cloned().unwrap_or_default();
                if query.is_empty() {
                    self.rows = pins
                        .iter()
                        .filter_map(|p| {
                            let target = p["target"].as_str()?;
                            let name = p["name"].as_str()?;
                            (state["searchApps"] != false).then(|| Item {
                                name: name.into(),
                                target: target.into(),
                                source: Source::App,
                            })
                        })
                        .take(self.limit)
                        .collect();
                }
                if compact {
                    if !query.is_empty() || !self.rows.is_empty() {
                        ctx.request_repaint();
                    }
                    return;
                }
                if changed
                    || desired
                        != (HEADER_HEIGHT + self.rows.len() as f32 * ROW_HEIGHT).min(display_height)
                {
                    ctx.request_repaint();
                }
                widgets::separator(ui, 0.);
                let info = if self.error {
                    "Windows could not open this item."
                } else if state["searchApps"] == false
                    && state["searchFiles"] == false
                    && state["searchFolders"] == false
                    && state["searchSettings"] == false
                {
                    "Choose a search source in Settings > Search."
                } else if query.is_empty() {
                    "Pinned apps"
                } else if query.starts_with("folder:") && state["searchFolders"] == false {
                    "Enable Folders in Settings > Search."
                } else if self.scanning {
                    "Searching…"
                } else if self.rows.is_empty() {
                    "No matches. Try another name."
                } else if query.starts_with("folder:") {
                    "Folders"
                } else {
                    "Results"
                };
                widgets::row(ui, 24., |ui| {
                    ui.add_space(8.);
                    ui.label(plain(info, 12., TEXT_2));
                    if !self.rows.is_empty() && !self.error {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.add_space(10.);
                            ui.label(plain("Enter to open", 12., TEXT_2));
                        });
                    }
                });
                let count = self.rows.len();
                if count == 0 {
                    return;
                }
                self.selected = self.selected.min(count - 1);
                let enter = ctx.input(|i| {
                    if i.key_pressed(Key::ArrowDown) {
                        self.selected = (self.selected + 1) % count;
                    }
                    if i.key_pressed(Key::ArrowUp) {
                        self.selected = (self.selected + count - 1) % count;
                    }
                    i.key_pressed(Key::Enter)
                });
                let y = spring::track(
                    ctx,
                    Id::new("search-selection"),
                    self.selected as f32 * ROW_HEIGHT,
                );
                let highlight = Rect::from_min_size(
                    ui.cursor().min + vec2(0., y),
                    vec2(ui.available_width(), ROW_HEIGHT),
                );
                ui.painter()
                    .rect_filled(highlight.shrink(1.), 10, Color32::from_rgb(23, 84, 161));
                if self.icons.len() > 32 {
                    self.icons
                        .retain(|path, _| self.rows.iter().any(|r| r.target == *path));
                }
                for (i, item) in self.rows.iter().enumerate() {
                    let (rect, r) = ui.allocate_exact_size(
                        vec2(ui.available_width(), ROW_HEIGHT),
                        Sense::click(),
                    );
                    let r = r.on_hover_cursor(CursorIcon::PointingHand);
                    r.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, &item.name));
                    let p = ui.painter();
                    if r.hovered() && ctx.input(|i| i.pointer.delta() != Vec2::ZERO) {
                        self.selected = i;
                        ctx.request_repaint();
                    }
                    let (icon, kind) = match item.source {
                        Source::App => (Icon::Monitor, "App"),
                        Source::Setting => (Icon::Gear, "Settings"),
                        Source::Folder => (Icon::Folder, "Folder"),
                        Source::File => (Icon::Doc, "File"),
                    };
                    let origin = rect.left_center();
                    let center = origin + vec2(21., 0.);
                    let texture = if item.source == Source::App && !item.packaged() {
                        self.icons
                            .entry(item.target.clone())
                            .or_insert_with(|| {
                                let _ = self.icon_tx.send(item.target.clone());
                                None
                            })
                            .as_ref()
                    } else {
                        None
                    };
                    if let Some(tex) = texture {
                        Image::new(tex)
                            .paint_at(ui, Rect::from_center_size(center, Vec2::splat(24.)));
                    } else {
                        icons::draw(
                            p,
                            icon,
                            center,
                            19.,
                            if i == self.selected {
                                TEXT
                            } else {
                                ACCENT_TEXT
                            },
                        );
                    }
                    let pinned = pins.iter().any(|v| v["target"] == item.target);
                    let name = widgets::fitted(p, &item.name, semi(14.), TEXT, rect.width() - 120.);
                    let file = matches!(item.source, Source::File | Source::Folder);
                    p.galley(
                        origin + vec2(40., if file { -16. } else { -8. }),
                        name,
                        TEXT,
                    );
                    let muted =
                        if i == self.selected || (y - i as f32 * ROW_HEIGHT).abs() < ROW_HEIGHT {
                            TEXT
                        } else {
                            TEXT_2
                        };
                    if file {
                        let path = widgets::fitted(
                            p,
                            &item.target,
                            regular(11.5),
                            muted,
                            rect.width() - 135.,
                        );
                        p.galley(origin + vec2(40., 1.), path, muted);
                    }
                    p.text(
                        rect.right_center() - vec2(14., 0.),
                        Align2::RIGHT_CENTER,
                        if pinned { "Pinned" } else { kind },
                        regular(12.),
                        muted,
                    );
                    let pin = if pinned {
                        "Unpin from Search"
                    } else {
                        "Pin to Search"
                    };
                    if r.secondary_clicked()
                        || (i == self.selected
                            && ctx.input(|input| {
                                input.modifiers.shift && input.key_pressed(Key::F10)
                            }))
                    {
                        self.selected = i;
                        self.actions = Some(Actions::new(item, state, pin));
                    } else if r.clicked_by(PointerButton::Middle) && item.source == Source::App {
                        toggle_search_pin(state, item);
                    } else if r.clicked() || (enter && i == self.selected) {
                        close = item.open(h, false);
                        self.error = !close;
                    } else {
                        continue;
                    }
                    ctx.request_repaint();
                    break;
                }
            });
        !close
    }
}

#[test]
fn multi_word_order_and_limit() {
    let mut items = Index::default();
    for name in [
        "Screen Recorder",
        "Record the screen",
        "Screen",
        "Recorder settings",
    ] {
        items.add(Item {
            name: name.into(),
            target: String::new(),
            source: Source::App,
        });
    }
    assert_eq!(items.best("rec scr", 5).len(), 2);
    assert_eq!(items.best("screen", 1)[0].name, "Screen");
}

#[test]
fn folder_filter_excludes_apps_and_files() {
    let mut index = Index::default();
    index.add(Item {
        name: "Studio".into(),
        target: "Studio.lnk".into(),
        source: Source::App,
    });
    for (name, source) in [
        ("Studio.txt", Source::File),
        ("Studio Projects", Source::Folder),
    ] {
        index.file(Item {
            name: name.into(),
            target: format!(r"C:\Work\{name}"),
            source,
        });
    }
    assert_eq!(index.best("studio", 2)[1].source, Source::Folder);
    let rows = index.best("folder: studio", 5);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].name, "Studio Projects");
}

#[test]
fn folder_index_preserves_paths() {
    let root = std::env::temp_dir().join(format!("rn-search-{}", std::process::id()));
    let folder = root.join("Music tests");
    fs::create_dir(&root).unwrap();
    fs::create_dir(&folder).unwrap();
    let file = folder.join("Café Mix.txt");
    fs::write(&file, "never search contents").unwrap();
    let mut index = Index::default();
    walk(vec![root.clone()], false, &AtomicBool::new(false), |item| {
        index.file(item)
    });
    fs::remove_dir_all(root).unwrap();
    assert_eq!(index.best("mix café", 5)[0].target, file.to_string_lossy());
    assert_eq!(index.best("music", 5)[0].source, Source::Folder);
    assert_eq!(
        index.best("folder: tests mus", 5)[0].target,
        folder.to_string_lossy()
    );
    assert_eq!(index.best("folder: rn-search", 5)[0].source, Source::Folder);
    assert!(index.best("folder: mix", 5).is_empty());
    assert!(index.best("contents", 5).is_empty());
}
