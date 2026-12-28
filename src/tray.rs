use super::*;
use native::wide;
use std::{
    collections::HashMap,
    ptr::{null, null_mut},
};
use windows::Win32::UI::Accessibility::*;
use windows_sys::Win32::{
    Foundation::*,
    System::{Registry::*, Threading::*},
    UI::{Shell::*, WindowsAndMessaging::*},
};

const CELL: f32 = 32.;

struct Item<T> {
    name: String,
    tooltip: String,
    pid: u32,
    path: PathBuf,
    image: T,
}

#[derive(Default)]
struct Process {
    path: String,
    windows: Vec<usize>,
}
unsafe extern "system" fn collect(h: HWND, data: LPARAM) -> i32 {
    let processes = &mut *(data as *mut HashMap<u32, Process>);
    let mut pid = 0;
    GetWindowThreadProcessId(h, &mut pid);
    let process = processes.entry(pid).or_insert_with(|| {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return Process::default();
        }
        let mut buf = [0; 1024];
        let mut len = 1024;
        let ok = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len);
        CloseHandle(handle);
        if ok == 0 {
            return Process::default();
        }
        Process {
            path: String::from_utf16_lossy(&buf[..len as usize]),
            windows: Vec::new(),
        }
    });
    process.windows.push(h as usize);
    1
}
fn value(key: HKEY, sub: &[u16], name: &str, kind: u32) -> Option<Vec<u8>> {
    let name = wide(name);
    let mut size = 0;
    unsafe {
        if RegGetValueW(
            key,
            sub.as_ptr(),
            name.as_ptr(),
            kind,
            null_mut(),
            null_mut(),
            &mut size,
        ) != 0
            || size > 65536
        {
            return None;
        }
        let mut buf = vec![0; size as usize];
        if RegGetValueW(
            key,
            sub.as_ptr(),
            name.as_ptr(),
            kind,
            null_mut(),
            buf.as_mut_ptr().cast(),
            &mut size,
        ) != 0
        {
            return None;
        }
        buf.truncate(size as usize);
        Some(buf)
    }
}
fn text(key: HKEY, sub: &[u16], name: &str) -> Option<String> {
    let bytes = value(key, sub, name, RRF_RT_REG_SZ)?;
    let words = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&v| u16::from_le_bytes(v))
        .take_while(|&x| x != 0)
        .collect::<Vec<_>>();
    String::from_utf16(&words).ok()
}
fn read_icon(
    key: HKEY,
    sub: &[u16],
    processes: &HashMap<u32, Process>,
) -> Option<Item<ColorImage>> {
    let exe = text(key, sub, "ExecutablePath")?.to_lowercase();
    let suffix = exe
        .starts_with('{')
        .then(|| exe.split_once('}').map(|(_, s)| s))
        .flatten();
    let mut ident = NOTIFYICONIDENTIFIER {
        cbSize: std::mem::size_of::<NOTIFYICONIDENTIFIER>() as u32,
        ..Default::default()
    };
    let guid = if let Some(id) = text(key, sub, "IconGuid") {
        let hex = id.trim_matches(['{', '}']).replace('-', "");
        ident.guidItem = windows_sys::core::GUID::from_u128(u128::from_str_radix(&hex, 16).ok()?);
        true
    } else {
        ident.uID = u32::from_le_bytes(value(key, sub, "UID", RRF_RT_REG_DWORD)?.try_into().ok()?);
        false
    };
    // The registry also retains uninstalled apps. Require an active shell icon.
    let (&pid, process) = processes.iter().find(|(_, p)| {
        let path = p.path.to_lowercase();
        if !suffix.map_or(path == exe, |s| !s.is_empty() && path.ends_with(s)) {
            return false;
        }
        p.windows.iter().any(|&h| {
            if !guid {
                ident.hWnd = h as HWND;
            }
            unsafe { Shell_NotifyIconGetRect(&ident, &mut RECT::default()) >= 0 }
        })
    })?;
    let bytes = value(key, sub, "IconSnapshot", RRF_RT_REG_BINARY)?;
    if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") || bytes.len() < 24 {
        return None;
    }
    for &dim in bytes[16..24].as_chunks::<4>().0 {
        if u32::from_be_bytes(dim) > 256 {
            return None;
        }
    }
    let img = image::load_from_memory(&bytes).ok()?.to_rgba8();
    let path = PathBuf::from(&process.path);
    let name = path.file_stem()?.to_string_lossy().into_owned();
    Some(Item {
        name,
        tooltip: text(key, sub, "InitialTooltip").unwrap_or_default(),
        pid,
        path,
        image: ColorImage::from_rgba_unmultiplied(
            [img.width() as usize, img.height() as usize],
            &img,
        ),
    })
}
fn snapshot() -> Option<Vec<Item<ColorImage>>> {
    let mut processes = HashMap::<u32, Process>::new();
    let data = (&mut processes as *mut HashMap<_, _>) as isize;
    let mut items = Vec::new();
    unsafe {
        EnumWindows(Some(collect), data);
        let mut h = null_mut();
        for _ in 0..4096 {
            h = FindWindowExW(HWND_MESSAGE, h, null(), null());
            if h.is_null() {
                break;
            }
            collect(h, data);
        }
        let mut key = null_mut();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            wide(r"Control Panel\NotifyIconSettings").as_ptr(),
            0,
            KEY_READ,
            &mut key,
        ) != 0
        {
            return None;
        }
        for i in 0..4096 {
            let mut sub = [0; 256];
            let mut len = 256;
            if RegEnumKeyExW(
                key,
                i,
                sub.as_mut_ptr(),
                &mut len,
                null(),
                null_mut(),
                null_mut(),
                null_mut(),
            ) != 0
            {
                break;
            }
            if let Some(item) = read_icon(key, &sub, &processes) {
                items.push(item);
            }
        }
        RegCloseKey(key);
    }
    items.sort_by_key(|i| i.name.to_lowercase());
    Some(items)
}
#[test]
#[ignore = "Requires Explorer with active tray icons"]
fn live_tray() {
    let icons = snapshot().unwrap();
    eprintln!("{} active tray icons", icons.len());
    assert!(!icons.is_empty());
}

#[derive(Default)]
pub struct Dropdown {
    pending: Option<Receiver<Option<Vec<Item<ColorImage>>>>>,
    icons: Vec<Item<TextureHandle>>,
    failed: bool,
    menu_requested: Option<Instant>,
}
impl Dropdown {
    pub fn cancel_handoff(&mut self) {
        self.menu_requested = None;
    }
    pub fn take_menu_focus(&mut self) -> bool {
        self.menu_requested
            .take()
            .is_some_and(|start| start.elapsed() < Duration::from_secs(3) || native::menu_active())
    }
    pub fn refresh(&mut self, ctx: &Context) {
        self.menu_requested = None;
        let (tx, rx) = channel();
        self.pending = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(snapshot());
            ctx.request_repaint();
        });
    }
    pub fn show(&mut self, ctx: &Context, button: &Response, open: &mut bool, owner: HWND) -> bool {
        if !*open || ctx.input(|i| i.pointer.any_pressed()) {
            self.menu_requested = None;
        }
        if let Some(items) = self.pending.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.pending = None;
            self.icons.clear();
            self.failed = items.is_none();
            for Item {
                name,
                tooltip,
                pid,
                path,
                image,
            } in items.unwrap_or_default()
            {
                self.icons.push(Item {
                    name,
                    tooltip,
                    pid,
                    path,
                    image: ctx.load_texture("tray", image, TextureOptions::LINEAR),
                });
            }
        }
        // Anchor the first visible frame to the measured icon grid, not a loading label.
        let ready = self.pending.is_none() || !self.icons.is_empty();
        let t = spring::track(
            ctx,
            button.id.with("dropdown"),
            if *open && ready { 1. } else { 0. },
        )
        .clamp(0., 1.);
        if !*open && t <= 0.001 {
            self.pending = None;
            self.icons.clear();
            return false;
        }
        if !ready {
            if ctx.input(|i| i.pointer.any_pressed()) && !button.hovered() {
                *open = false;
            }
            return false;
        }
        let width = CELL
            * if self.icons.is_empty() {
                5.
            } else {
                self.icons.len().min(5) as f32
            };
        let mut settings = false;
        let area = Area::new(Id::new("system-tray"))
            .order(Order::Foreground)
            .fade_in(false)
            .constrain(false)
            .fixed_pos(button.rect.right_bottom() + vec2(-width - 14., 6. * t))
            .show(ctx, |ui| {
                ui.set_opacity(t);
                Frame::NONE
                    .fill(MENU)
                    .corner_radius(RADIUS_CARD)
                    .inner_margin(6)
                    .stroke(Stroke::new(1_f32, Color32::from_white_alpha(28)))
                    .shadow(Shadow {
                        offset: [0, 8],
                        blur: 24,
                        spread: 0,
                        color: Color32::from_black_alpha(140),
                    })
                    .show(ui, |ui| {
                        ui.set_width(width);
                        ui.spacing_mut().item_spacing = Vec2::ZERO;
                        if self.icons.is_empty() {
                            let text = if self.failed {
                                "Tray icons unavailable"
                            } else {
                                "No active tray icons"
                            };
                            ui.label(plain(text, 13., TEXT_2));
                        } else {
                            ScrollArea::vertical().max_height(CELL * 2.).show(ui, |ui| {
                                for row in self.icons.chunks(5) {
                                    ui.horizontal(|ui| {
                                        for item in row {
                                            let (rect, r) = ui.allocate_exact_size(
                                                Vec2::splat(CELL),
                                                Sense::click(),
                                            );
                                            let r = r
                                                .on_hover_cursor(CursorIcon::PointingHand)
                                                .on_hover_text(&item.name);
                                            r.widget_info(|| {
                                                WidgetInfo::labeled(
                                                    WidgetType::Button,
                                                    true,
                                                    &item.name,
                                                )
                                            });
                                            if r.hovered() || r.has_focus() {
                                                ui.painter().rect_filled(
                                                    rect.shrink(2.),
                                                    7,
                                                    if r.has_focus() { BLUE_FILL } else { TRACK },
                                                );
                                            }
                                            let size = if r.is_pointer_button_down_on() {
                                                14.
                                            } else {
                                                16.
                                            };
                                            Image::new(&item.image).paint_at(
                                                ui,
                                                Rect::from_center_size(
                                                    rect.center(),
                                                    Vec2::splat(size),
                                                ),
                                            );
                                            if *open && r.secondary_clicked() {
                                                self.menu_requested = Some(Instant::now());
                                                item.action(owner, true);
                                                ctx.request_repaint();
                                            } else if *open && r.clicked() {
                                                settings = item.action(owner, false);
                                                *open = false;
                                                ctx.request_repaint();
                                            }
                                        }
                                    });
                                }
                            });
                        }
                    });
            });
        if area.response.clicked_elsewhere() && !button.clicked() && self.menu_requested.is_none() {
            *open = false;
            ctx.request_repaint();
        }
        settings
    }
}

#[test]
fn context_menu_consumes_only_its_own_focus_loss() {
    let mut tray = Dropdown::default();
    assert!(!tray.take_menu_focus());
    tray.menu_requested = Some(Instant::now());
    assert!(tray.take_menu_focus());
    assert!(!tray.take_menu_focus());
    tray.menu_requested = Some(Instant::now());
    tray.cancel_handoff();
    assert!(!tray.take_menu_focus());
}
impl Item<TextureHandle> {
    fn action(&self, owner: HWND, menu: bool) -> bool {
        if menu {
            if self.pid == std::process::id() {
                native::tray_menu(owner);
            } else {
                let tooltip = self.tooltip.clone();
                let name = self.name.clone();
                std::thread::spawn(move || {
                    if !context_menu(&name, &tooltip) {
                        native::tray_unavailable();
                    }
                });
            }
            return false;
        }
        let mut list = Vec::<(usize, String)>::new();
        unsafe {
            EnumWindows(Some(taskbar::collect), (&mut list as *mut Vec<_>) as isize);
        }
        let window = list.iter().find(|(h, _)| {
            let mut pid = 0;
            unsafe {
                GetWindowThreadProcessId(*h as HWND, &mut pid);
            }
            pid == self.pid
        });
        let own = self.pid == std::process::id();
        let mut labels = vec!["Open file location", "Taskbar settings"];
        if own {
            labels.insert(0, "Ravenotch settings");
        } else if window.is_some() {
            labels.insert(0, "Switch to window");
        }
        let index = if labels.len() == 2 {
            taskbar::menu(owner, &labels).wrapping_sub(1)
        } else {
            0
        };
        match labels.get(index).copied() {
            Some("Ravenotch settings") => return true,
            Some("Switch to window") => {
                if let Some(&(h, _)) = window {
                    unsafe {
                        if IsIconic(h as HWND) != 0 {
                            ShowWindowAsync(h as HWND, SW_RESTORE);
                        }
                        SetForegroundWindow(h as HWND);
                    }
                }
            }
            Some("Open file location") => {
                if let Some(dir) = self.path.parent() {
                    native::launch(&dir.to_string_lossy());
                }
            }
            Some("Taskbar settings") => native::launch("ms-settings:taskbar"),
            _ => {}
        }
        false
    }
}

fn context_menu(name: &str, tooltip: &str) -> bool {
    use windows::Win32::System::Com::*;
    static REQUEST: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let Ok(_request) = REQUEST.try_lock() else {
        return true;
    };
    unsafe {
        if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
            return false;
        }
        let result = invoke_menu(name, tooltip);
        CoUninitialize();
        result.is_ok()
    }
}

const OVERFLOW: &str = "TopLevelWindowForOverflowXamlIsland";
const TASKBAR: &str = "Shell_TrayWnd";

unsafe fn tray_elements(
    automation: &IUIAutomation,
    class: &str,
    id: &str,
) -> windows::core::Result<Option<IUIAutomationElementArray>> {
    let root = FindWindowW(wide(class).as_ptr(), null());
    if root.is_null() {
        return Ok(None);
    }
    let bridge = FindWindowExW(
        root,
        null_mut(),
        wide("Windows.UI.Composition.DesktopWindowContentBridge").as_ptr(),
        null(),
    );
    if bridge.is_null() {
        return Ok(None);
    }
    let parent = automation.ElementFromHandle(windows::Win32::Foundation::HWND(bridge))?;
    let cond = automation.CreatePropertyCondition(
        UIA_AutomationIdPropertyId,
        &windows::Win32::System::Variant::VARIANT::from(id),
    )?;
    parent.FindAll(TreeScope_Descendants, &cond).map(Some)
}

fn is_chevron(class: &str, label: &str) -> bool {
    class == "SystemTray.AccentButton"
        && matches!(
            label.trim().to_lowercase().as_str(),
            "show hidden icons" | "tampilkan ikon tersembunyi" | "tampilkan ikon yang tersembunyi"
        )
}

unsafe fn load_overflow(automation: &IUIAutomation) -> windows::core::Result<()> {
    let buttons = tray_elements(automation, TASKBAR, "SystemTrayIcon")?
        .ok_or_else(windows::core::Error::empty)?;
    for i in 0..buttons.Length()? {
        let el = buttons.GetElement(i)?;
        if !is_chevron(
            &el.CurrentClassName()?.to_string(),
            &el.CurrentName()?.to_string(),
        ) {
            continue;
        }
        let button = el.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)?;
        let overflow = wide(OVERFLOW);
        let visible = || {
            let h = FindWindowW(overflow.as_ptr(), null());
            !h.is_null() && IsWindowVisible(h) != 0
        };
        // Explorer creates the overflow bridge on first use and retains it after dismissal.
        let already_open = visible();
        if !already_open {
            button.Invoke()?;
        }
        for _ in 0..40 {
            std::thread::sleep(Duration::from_millis(20));
            if visible()
                && tray_elements(automation, OVERFLOW, "NotifyItemIcon")
                    .is_ok_and(|icons| icons.is_some_and(|a| a.Length().unwrap_or(0) > 0))
            {
                break;
            }
        }
        if !already_open && visible() {
            button.Invoke()?;
            for _ in 0..20 {
                if !visible() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(15));
            }
        }
        return Ok(());
    }
    Err(windows::core::Error::empty())
}

unsafe fn invoke_menu(name: &str, tooltip: &str) -> windows::core::Result<()> {
    use windows::{core::Interface, Win32::System::Com::*};
    let automation: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
    let mut found = None;
    for class in [TASKBAR, OVERFLOW] {
        let mut icons = tray_elements(&automation, class, "NotifyItemIcon")?;
        if class == OVERFLOW
            && found.is_none()
            && icons.as_ref().is_none_or(|a| a.Length().unwrap_or(0) == 0)
        {
            load_overflow(&automation)?;
            icons = tray_elements(&automation, OVERFLOW, "NotifyItemIcon")?;
        }
        let Some(icons) = icons else { continue };
        for i in 0..icons.Length()? {
            let el = icons.GetElement(i)?;
            let label = el.CurrentName()?.to_string();
            if matches_icon(&label, tooltip, name) {
                if found.is_some() {
                    return Err(windows::core::Error::empty());
                }
                found = Some(el);
            }
        }
    }
    found
        .ok_or_else(windows::core::Error::empty)?
        .cast::<IUIAutomationElement3>()?
        .ShowContextMenu()
}

#[test]
fn only_invoke_the_hidden_icons_button() {
    assert!(is_chevron("SystemTray.AccentButton", "Show Hidden Icons"));
    assert!(is_chevron(
        "SystemTray.AccentButton",
        "Tampilkan ikon tersembunyi"
    ));
    assert!(!is_chevron("SystemTray.AccentButton", "Quick Settings"));
    assert!(!is_chevron("SystemTray.NormalButton", "Show hidden icons"));
}

#[test]
#[ignore = "Opens and dismisses Windows 11 hidden icons; requires a hidden taskbar"]
fn load_tray_with_hidden_taskbar() {
    use windows::Win32::System::Com::*;
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap();
        {
            let taskbar = FindWindowW(wide(TASKBAR).as_ptr(), null());
            assert!(!taskbar.is_null() && IsWindowVisible(taskbar) == 0);
            let automation: IUIAutomation =
                CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).unwrap();
            load_overflow(&automation).unwrap();
            let overflow = FindWindowW(wide(OVERFLOW).as_ptr(), null());
            assert!(!overflow.is_null() && IsWindowVisible(overflow) == 0);
            assert_eq!(IsWindowVisible(taskbar), 0);
            let icons = tray_elements(&automation, OVERFLOW, "NotifyItemIcon")
                .unwrap()
                .unwrap();
            assert!(icons.Length().unwrap() > 0);
        }
        CoUninitialize();
    }
}

fn matches_icon(label: &str, tooltip: &str, name: &str) -> bool {
    let first = |s: &str| s.lines().next().unwrap_or_default().trim().to_lowercase();
    let actual = first(label);
    if actual.is_empty() {
        return false;
    }
    if actual == first(tooltip) || actual == first(name) {
        return true;
    }
    let title = actual
        .rsplit_once(" v")
        .filter(|(_, version)| {
            version.starts_with(|c: char| c.is_ascii_digit())
                && version.chars().all(|c| c.is_ascii_digit() || c == '.')
        })
        .map_or(actual.as_str(), |(title, _)| title);
    title.split_whitespace().collect::<String>() == first(name)
}

#[test]
fn menu_identity() {
    assert!(matches_icon(
        "Example Manager\nIdle",
        "Example Manager",
        "Manager"
    ));
    assert!(matches_icon(
        " Example Tool v1.7\nRunning",
        "",
        "ExampleTool"
    ));
    assert!(!matches_icon(
        "Example Tool Plus",
        "Example Tool",
        "ExampleTool"
    ));
    assert!(!matches_icon("", "", "Widget"));
}
