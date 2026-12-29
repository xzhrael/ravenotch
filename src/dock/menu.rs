use super::*;
use icons::Icon;
use std::ptr::null;

fn controls(h: usize) -> [Option<(&'static str, WindowAction)>; 3] {
    unsafe {
        let style = GetWindowLongW(h as HWND, GWL_STYLE) as u32;
        let minimized = IsIconic(h as HWND) != 0;
        [
            (!minimized && style & WS_MINIMIZEBOX != 0)
                .then_some(("Minimize", WindowAction::Minimize)),
            if minimized || IsZoomed(h as HWND) != 0 {
                Some(("Restore", WindowAction::Restore))
            } else {
                (style & WS_MAXIMIZEBOX != 0).then_some(("Maximize", WindowAction::Maximize))
            },
            Some(("Close window", WindowAction::Close)),
        ]
    }
}
pub(super) fn preview_controls(ui: &mut Ui, id: Id, tile: Rect, h: usize) -> Option<WindowAction> {
    for (index, (title, action)) in controls(h).into_iter().flatten().rev().enumerate() {
        let center = tile.right_top() + vec2(-18. - index as f32 * 29., 17.);
        let rect = Rect::from_center_size(center, Vec2::splat(28.));
        let r = ui
            .interact(rect, id.with(index as i32), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        r.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, title));
        let p = ui.painter();
        if r.hovered() {
            p.rect_filled(
                rect,
                8,
                if index == 0 {
                    Color32::from_rgb(180, 45, 44)
                } else {
                    CARD_HI
                },
            );
        }
        if r.has_focus() {
            p.rect_stroke(
                rect,
                8,
                Stroke::new(1.5_f32, ACCENT_TEXT),
                StrokeKind::Inside,
            );
        }
        match action {
            WindowAction::Minimize => {
                p.line_segment(
                    [center - vec2(5., 0.), center + vec2(5., 0.)],
                    Stroke::new(1.4_f32, TEXT),
                );
            }
            WindowAction::Maximize => {
                p.rect_stroke(
                    rect.shrink(8.),
                    2,
                    Stroke::new(1.4_f32, TEXT),
                    StrokeKind::Inside,
                );
            }
            WindowAction::Restore => icons::draw(p, Icon::Copy, center, 16., TEXT),
            WindowAction::Close => icons::draw(p, Icon::Close, center, 16., TEXT),
        }
        if r.clicked() {
            return Some(action);
        }
    }
    None
}

#[derive(Clone)]
enum Command {
    Activate(Entry),
    AppActions(Entry),
    Window(usize, WindowAction),
    CloseAll,
    Admin,
    Browser(&'static str),
    Location,
    Pin(bool),
    SearchPin,
    RemoveFromFolder,
    ChooseProcess,
    Confirm(Target),
    End(Target),
    Empty,
    Cancel,
}

#[derive(Clone, Copy)]
pub(super) enum WindowAction {
    Minimize,
    Maximize,
    Restore,
    Close,
}

impl WindowAction {
    pub fn apply(self, h: usize) {
        let hwnd = h as HWND;
        unsafe {
            match self {
                Self::Minimize => {
                    ShowWindowAsync(hwnd, SW_MINIMIZE);
                }
                Self::Maximize => {
                    ShowWindowAsync(hwnd, SW_MAXIMIZE);
                }
                Self::Restore => {
                    ShowWindowAsync(hwnd, SW_RESTORE);
                }
                Self::Close => {
                    PostMessageW(hwnd, WM_CLOSE, 0, 0);
                }
            }
        }
    }
}

fn browser(id: &str) -> Option<(&'static str, &'static str)> {
    match std::path::Path::new(id)
        .file_name()?
        .to_str()?
        .to_ascii_lowercase()
        .as_str()
    {
        "chrome.exe" | "brave.exe" | "vivaldi.exe" | "chromium.exe" => {
            Some(("--new-window", "--incognito"))
        }
        "msedge.exe" => Some(("--new-window", "--inprivate")),
        "firefox.exe" | "librewolf.exe" => Some(("-new-window about:blank", "-private-window")),
        "opera.exe" => Some(("--new-window", "--private")),
        _ => None,
    }
}

#[derive(Clone)]
struct Target {
    window: usize,
    pid: u32,
    created: u64,
    path: String,
}

fn created(process: HANDLE) -> Option<u64> {
    let mut start = FILETIME::default();
    let mut exit = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    (unsafe { GetProcessTimes(process, &mut start, &mut exit, &mut kernel, &mut user) } != 0)
        .then_some((start.dwHighDateTime as u64) << 32 | start.dwLowDateTime as u64)
}

fn pid(h: usize) -> u32 {
    let mut id = 0;
    unsafe {
        GetWindowThreadProcessId(h as HWND, &mut id);
    }
    id
}
fn protected(path: &str) -> bool {
    let path = std::path::Path::new(path);
    let root = std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    !path.is_absolute()
        || PathBuf::from(path.to_string_lossy().to_lowercase())
            .starts_with(root.to_string_lossy().to_lowercase())
        || path.file_name().is_none_or(|s| {
            ["explorer.exe", "ravenotch.exe", "applicationframehost.exe"]
                .iter()
                .any(|n| s.eq_ignore_ascii_case(n))
        })
}
impl Target {
    fn new(h: usize, id: &str) -> Option<Self> {
        let pid = pid(h);
        if pid <= 4 || pid == std::process::id() || !path_for(h)?.eq_ignore_ascii_case(id) {
            return None;
        }
        unsafe {
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if process.is_null() {
                return None;
            }
            let mut buf = [0; 2048];
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(process, 0, buf.as_mut_ptr(), &mut len);
            let started = created(process);
            let mut critical = 1;
            let safe = IsProcessCritical(process, &mut critical) != 0 && critical == 0;
            CloseHandle(process);
            if ok == 0 || !safe {
                return None;
            }
            let path = String::from_utf16_lossy(&buf[..len as usize]);
            if protected(&path) {
                return None;
            }
            Some(Self {
                window: h,
                pid,
                created: started?,
                path,
            })
        }
    }
    fn end(&self) -> bool {
        unsafe {
            let process = OpenProcess(
                PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION,
                0,
                self.pid,
            );
            if process.is_null() {
                return false;
            }
            let mut critical = 1;
            let mut buf = [0; 2048];
            let mut len = buf.len() as u32;
            // Recheck the window and image on the same handle used for termination.
            let ok = pid(self.window) == self.pid
                && created(process) == Some(self.created)
                && IsProcessCritical(process, &mut critical) != 0
                && critical == 0
                && QueryFullProcessImageNameW(process, 0, buf.as_mut_ptr(), &mut len) != 0
                && String::from_utf16_lossy(&buf[..len as usize]) == self.path
                && TerminateProcess(process, 1) != 0;
            CloseHandle(process);
            ok
        }
    }
}

pub(super) struct Menu {
    overflow: bool,
    entry: Option<Entry>,
    app: Option<launcher::Item>,
    anchor: Pos2,
    title: String,
    rows: Vec<(String, Command)>,
    selected: usize,
    first: usize,
    warning: bool,
}
impl Menu {
    pub fn allow_remove(&mut self) {
        self.row("Remove from folder", Command::RemoveFromFolder);
    }
    fn list(title: &str, anchor: Pos2) -> Self {
        Self {
            overflow: false,
            title: title.into(),
            anchor,
            entry: None,
            app: None,
            rows: vec![],
            selected: 0,
            first: 0,
            warning: false,
        }
    }
    fn row(&mut self, label: &str, action: Command) {
        self.rows.push((label.to_owned(), action));
    }
    pub fn overflow(entries: &[Entry], anchor: Pos2) -> Self {
        let mut m = Self::list("More apps", anchor);
        m.overflow = true;
        for e in entries {
            m.row(&e.title, Command::Activate(e.clone()));
        }
        m
    }
    pub fn windows(e: &Entry, anchor: Pos2) -> Self {
        let mut m = Self::list("Open windows", anchor);
        for (h, title) in &e.members {
            let mut window = e.clone();
            window.handle = *h;
            window.members.clear();
            m.row(title, Command::Activate(window));
        }
        m
    }
    pub fn for_entry(
        e: &Entry,
        anchor: Pos2,
        app: Option<launcher::Item>,
        state: &Value,
        full: bool,
    ) -> Self {
        let mut m = Self::list(&e.title, anchor);
        m.row("Open", Command::Activate(e.clone()));
        if e.id == "bin" {
            if full {
                m.row("Empty Recycle Bin…", Command::Empty);
            }
        } else if let Some(path) = e.path.as_deref().filter(|s| pinnable(s)) {
            if let Some((new, private)) = browser(&e.id) {
                m.row("New window", Command::Browser(new));
                m.row("New private window", Command::Browser(private));
            }
            if !path.starts_with("shell:") {
                m.row("Run as administrator", Command::Admin);
                m.row("Open file location", Command::Location);
            }
            m.row(
                if e.pinned {
                    "Unpin from Dock"
                } else {
                    "Pin to Dock"
                },
                Command::Pin(!e.pinned),
            );
            if let Some(item) = &app {
                let pinned = state["searchPins"]
                    .as_array()
                    .is_some_and(|pins| pins.iter().any(|p| p["target"] == item.target));
                m.row(
                    if pinned {
                        "Unpin from Search"
                    } else {
                        "Pin to Search"
                    },
                    Command::SearchPin,
                );
            }
        }
        if e.members.len() == 1 {
            let h = e.handle;
            for (label, action) in controls(h).into_iter().flatten() {
                m.row(label, Command::Window(h, action));
            }
        } else if e.members.len() > 1 {
            m.row("Close all windows", Command::CloseAll);
        }
        if e.members
            .iter()
            .any(|(h, _)| Target::new(*h, &e.id).is_some())
        {
            m.row("End task…", Command::ChooseProcess);
        }
        m.entry = Some(e.clone());
        m.app = app;
        m
    }
    fn confirm(&mut self, target: Target) {
        self.title = format!(
            "End {}?",
            std::path::Path::new(&target.path)
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
        );
        self.rows.clear();
        self.warning = true;
        self.row("Cancel", Command::Cancel);
        self.row("End task", Command::End(target));
        self.selected = 0;
        self.first = 0;
    }
    fn choose(&mut self, e: &Entry) -> bool {
        let mut ids = Vec::new();
        self.title = "Choose a window’s process".into();
        self.rows.clear();
        self.selected = 0;
        self.first = 0;
        for (h, title) in &e.members {
            if let Some(target) = Target::new(*h, &e.id) {
                if !ids.contains(&target.pid) {
                    ids.push(target.pid);
                    self.row(
                        &format!("{}  ·  {}", target.pid, title),
                        Command::Confirm(target),
                    );
                }
            }
        }
        if let [(_, Command::Confirm(target))] = self.rows.as_slice() {
            self.confirm(target.clone());
        }
        !self.rows.is_empty()
    }
    fn draw(&mut self, ui: &mut Ui, opacity: f32) -> (Rect, Option<Command>) {
        let area = ui.max_rect();
        let width = if self.warning { 304. } else { 262. };
        let header = if self.warning { 92. } else { 41. };
        let n = self.rows.len();
        let visible = n.min(((area.height() - header - 20.) / 32.).floor().max(1.) as usize);
        let height = header + visible as f32 * 32. + 8.;
        let left = if self.app.is_some() {
            if self.anchor.x + width + 76. < area.right() {
                self.anchor.x + 72.
            } else {
                self.anchor.x - width - 72.
            }
        } else {
            self.anchor.x - width * 0.5
        }
        .clamp(6., (area.right() - width - 6.).max(6.));
        let top = (self.anchor.y - height - 8.).clamp(6., (area.bottom() - height - 6.).max(6.));
        let rect = Rect::from_min_size(pos2(left, top), vec2(width, height));
        let p = ui.painter().clone();
        p.rect_filled(
            rect,
            20,
            Color32::from_rgba_unmultiplied(14, 14, 17, opacity.max(212.) as u8),
        );
        p.rect_stroke(
            rect,
            20,
            Stroke::new(1_f32, Color32::from_white_alpha(72)),
            StrokeKind::Inside,
        );
        let label = widgets::fitted(&p, &self.title, semi(13.), TEXT, width - 32.);
        p.galley(rect.min + vec2(16., 12.), label, TEXT);
        if self.warning {
            p.text(
                rect.min + vec2(16., 37.),
                Align2::LEFT_TOP,
                "All windows in this process will close.\nUnsaved changes may be lost.",
                regular(13.),
                TEXT_2,
            );
        }
        p.line_segment(
            [
                rect.min + vec2(14., header - 5.),
                rect.min + vec2(width - 14., header - 5.),
            ],
            Stroke::new(1_f32, SEPARATOR),
        );
        let (prev, next, enter, scroll, click) = ui.input(|i| {
            (
                i.key_pressed(Key::ArrowUp) || i.key_pressed(Key::Tab) && i.modifiers.shift,
                i.key_pressed(Key::ArrowDown) || i.key_pressed(Key::Tab) && !i.modifiers.shift,
                i.key_pressed(Key::Enter) || i.key_pressed(Key::Space),
                i.smooth_scroll_delta.y,
                i.pointer.any_pressed()
                    && i.pointer.interact_pos().is_some_and(|p| !rect.contains(p)),
            )
        });
        if click {
            return (rect, Some(Command::Cancel));
        }
        if prev {
            self.selected = (self.selected + n - 1) % n;
        }
        if next {
            self.selected = (self.selected + 1) % n;
        }
        if scroll.abs() > 1. && n > visible {
            self.first = self
                .first
                .saturating_add_signed(if scroll > 0. { -1 } else { 1 })
                .min(n - visible);
            self.selected = self.selected.clamp(self.first, self.first + visible - 1);
        }
        self.first = self
            .first
            .min(self.selected)
            .max((self.selected + 1).saturating_sub(visible));
        let mut action = enter.then(|| self.rows[self.selected].1.clone());
        for (j, (title, cmd)) in self.rows.iter().enumerate().skip(self.first).take(visible) {
            let row = Rect::from_min_size(
                rect.min + vec2(7., header + (j - self.first) as f32 * 32.),
                vec2(width - 14., 32.),
            );
            let r = ui
                .interact(
                    row,
                    Id::new(("dock-action", &self.title, j)),
                    Sense::click(),
                )
                .on_hover_cursor(CursorIcon::PointingHand);
            r.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, title));
            if r.hovered() || self.selected == j {
                p.rect_filled(row, 10, if r.hovered() { CARD_HI } else { CARD });
                if self.selected == j {
                    p.rect_stroke(row, 10, Stroke::new(1_f32, ACCENT_TEXT), StrokeKind::Inside);
                }
            }
            let ink = if matches!(
                cmd,
                Command::End(_) | Command::ChooseProcess | Command::Empty
            ) {
                Color32::from_rgb(255, 163, 156)
            } else {
                TEXT
            };
            let icon = match cmd {
                Command::Activate(_) | Command::AppActions(_) => Icon::Monitor,
                Command::RemoveFromFolder => Icon::Folder,
                Command::Window(_, WindowAction::Minimize) => Icon::ChevronDown,
                Command::Window(_, WindowAction::Maximize) => Icon::ChevronUp,
                Command::Window(_, WindowAction::Restore) => Icon::Copy,
                Command::Window(_, WindowAction::Close) | Command::CloseAll | Command::Cancel => {
                    Icon::Close
                }
                Command::Admin => Icon::Lock,
                Command::Browser(_) => {
                    if title.contains("private") {
                        Icon::Lock
                    } else {
                        Icon::Globe
                    }
                }
                Command::Location => Icon::Folder,
                Command::Pin(_) => Icon::List,
                Command::SearchPin => Icon::Search,
                Command::ChooseProcess | Command::End(_) | Command::Confirm(_) => Icon::Activity,
                Command::Empty => Icon::Trash,
            };
            icons::draw(&p, icon, row.left_center() + vec2(19., 0.), 16., ink);
            let label = widgets::fitted(&p, title, regular(13.), ink, row.width() - 46.);
            p.galley(
                row.left_center() + vec2(36., -label.size().y / 2.),
                label,
                ink,
            );
            if r.clicked() && !enter {
                action = Some(cmd.clone());
            }
            if self.overflow
                && (r.secondary_clicked()
                    || j == self.selected
                        && ui.input(|i| i.modifiers.shift && i.key_pressed(Key::F10)))
            {
                if let Command::Activate(e) = cmd {
                    action = Some(Command::AppActions(e.clone()));
                }
            }
        }
        if n > visible {
            let step = (height - header - 8.) / n as f32;
            p.rect_filled(
                Rect::from_min_size(
                    pos2(rect.right() - 6., top + header + step * self.first as f32),
                    vec2(3., visible as f32 * step),
                ),
                2,
                TEXT_2,
            );
        }
        (rect, action)
    }
}

impl Dock {
    pub(super) fn show_menu(&mut self, ui: &mut Ui, owner: HWND, state: &mut Value) {
        let mut bounds = None;
        let amount = transparency(state);
        if let Some(mut m) = self.menu.take() {
            let (rect, action) = m.draw(
                ui,
                255. - amount * if self.drawer.is_some() { 0.14 } else { 0.5 },
            );
            let mut stay = action.is_none();
            if let Some(action) = action {
                ui.ctx().request_repaint();
                self.refreshed = None;
                let entry = m.entry.clone();
                let path = entry
                    .as_ref()
                    .and_then(|e| e.path.as_deref())
                    .unwrap_or_default();
                let mut failure = None;
                match action {
                    Command::AppActions(e) => {
                        self.menu = Some(Menu::for_entry(&e, m.anchor, None, state, self.bin_full));
                    }
                    Command::Activate(e) => {
                        if e.members.len() > 1 {
                            self.select_group(&e, m.anchor, state);
                        } else {
                            self.close_drawer();
                            activate(&e);
                        }
                    }
                    Command::Window(h, cmd) => {
                        if entry.as_ref().is_some_and(|e| e.owns(h)) {
                            cmd.apply(h);
                        }
                    }
                    Command::CloseAll => {
                        if let Some(e) = &entry {
                            for (h, _) in &e.members {
                                if e.owns(*h) {
                                    WindowAction::Close.apply(*h);
                                }
                            }
                        }
                    }
                    Command::ChooseProcess => {
                        if let Some(e) = &entry {
                            stay = m.choose(e);
                            if !stay {
                                failure = Some("This process is no longer available.");
                            }
                        }
                    }
                    Command::Confirm(target) => {
                        m.confirm(target);
                        stay = true;
                    }
                    Command::End(target) => {
                        if !target.end() {
                            failure = Some("Windows could not end this task.");
                        }
                    }
                    Command::Location => {
                        if let Some(dir) = std::path::Path::new(path).parent() {
                            self.close_drawer();
                            native::launch(&dir.to_string_lossy());
                        }
                    }
                    Command::Browser(arg) => {
                        if let Some(e) = &entry {
                            self.close_drawer();
                            if !launch(owner, &e.id, "open", Some(arg)) {
                                failure = Some("Could not open a browser window.");
                            }
                        }
                    }
                    Command::Admin => {
                        self.close_drawer();
                        if !launch(owner, path, "runas", None) {
                            failure = Some("The app did not start as administrator.");
                        }
                    }
                    Command::Pin(enabled) => {
                        if let Some(e) = &entry {
                            if enabled && pins(state).len() >= 12 {
                                failure = Some("Dock is full. Unpin an app first.");
                            } else {
                                set_pin(state, &e.id, path, &e.title, enabled);
                            }
                        }
                    }
                    Command::SearchPin => {
                        if let Some(item) = &m.app {
                            launcher::toggle_search_pin(state, item);
                        }
                    }
                    Command::RemoveFromFolder => {
                        if let (Some(drawer), Some(item)) = (&mut self.drawer, &m.app) {
                            drawer.remove_from_folder(item, state);
                        }
                    }
                    Command::Empty => unsafe {
                        SHEmptyRecycleBinW(owner, null(), 0);
                        self.bin_checked = None;
                    },
                    Command::Cancel => {}
                }
                if let Some(msg) = failure {
                    self.feedback = Some((msg, Instant::now()));
                }
            }
            if stay {
                if state["dockBlur"] != false && amount > 0. && self.drawer.is_none() {
                    bounds = Some(rect);
                }
                self.menu = Some(m);
            }
        }
        let scale = ui.ctx().pixels_per_point();
        self.menu_blur.dock(
            owner,
            bounds,
            scale,
            self.bounds.2 as usize,
            self.bounds.3 as usize,
        );
    }
}

fn launch(owner: HWND, path: &str, verb: &str, args: Option<&str>) -> bool {
    let params = args.map(native::wide);
    unsafe {
        ShellExecuteW(
            owner,
            native::wide(verb).as_ptr(),
            native::wide(path).as_ptr(),
            params.as_ref().map_or(null(), |p| p.as_ptr()),
            null(),
            SW_SHOWNORMAL,
        ) as usize
            > 32
    }
}

#[test]
fn bin_commands_follow_contents() {
    let bin = Entry {
        id: "bin".into(),
        title: "Recycle Bin".into(),
        members: vec![],
        handle: 0,
        path: None,
        pinned: false,
    };
    for full in [true, false] {
        let menu = Menu::for_entry(&bin, Pos2::ZERO, None, &Value::Null, full);
        assert_eq!(menu.rows.len(), 1 + usize::from(full));
        assert_eq!(
            menu.rows
                .iter()
                .any(|(_, cmd)| matches!(cmd, Command::Empty)),
            full
        );
    }
}

#[test]
fn end_task_defaults_to_cancel_and_rejects_invalid_windows() {
    let mut m = Menu::list("Test", Pos2::ZERO);
    assert!(Target::new(0, "").is_none());
    m.confirm(Target {
        window: 0,
        pid: 0,
        created: 0,
        path: "test.exe".into(),
    });
    assert!(m.warning);
    assert!(matches!(m.rows[m.selected].1, Command::Cancel));
}

#[test]
fn browser_arguments_are_scoped_to_executables() {
    assert_eq!(browser(r"C:\Browser\msedge.exe").unwrap().1, "--inprivate");
    assert_eq!(browser("FIREFOX.EXE").unwrap().1, "-private-window");
    assert_eq!(browser("Brave.exe").unwrap().1, "--incognito");
    assert_eq!(browser("not-chrome.exe"), None);
    assert!(protected(r"C:\Windows\explorer.exe"));
    assert!(protected(r"c:\windows\system32\lsass.exe"));
}
