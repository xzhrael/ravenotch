use super::*;
use native::wide;
use std::{
    collections::HashMap,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*,
    System::{Registry::*, Threading::*},
    UI::{Shell::*, WindowsAndMessaging::*},
};

const CELL: f32 = 32.;

struct Item<T> {
    name: String,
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
}
impl Dropdown {
    pub fn refresh(&mut self, ctx: &Context) {
        let (tx, rx) = channel();
        self.pending = Some(rx);
        self.icons.clear();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(snapshot());
            ctx.request_repaint();
        });
    }
    pub fn show(&mut self, ctx: &Context, button: &Response, open: &mut bool, owner: HWND) -> bool {
        let t = spring::track(ctx, button.id.with("dropdown"), if *open { 1. } else { 0. })
            .clamp(0., 1.);
        if !*open && t <= 0.001 {
            self.icons.clear();
            return false;
        }
        if let Some(items) = self.pending.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.pending = None;
            self.failed = items.is_none();
            for Item {
                name,
                pid,
                path,
                image,
            } in items.unwrap_or_default()
            {
                self.icons.push(Item {
                    name,
                    pid,
                    path,
                    image: ctx.load_texture("tray", image, TextureOptions::LINEAR),
                });
            }
        }
        let mut settings = false;
        let area = Area::new(Id::new("system-tray"))
            .order(Order::Foreground)
            .pivot(Align2::RIGHT_TOP)
            .fixed_pos(button.rect.right_bottom() + vec2(0., 6. * t))
            .show(ctx, |ui| {
                ui.set_opacity(t);
                Frame::NONE
                    .fill(MENU)
                    .corner_radius(12)
                    .inner_margin(6)
                    .stroke(Stroke::new(1_f32, TRACK))
                    .show(ui, |ui| {
                        ui.set_width(if self.icons.is_empty() {
                            CELL * 5.
                        } else {
                            CELL * self.icons.len().min(5) as f32
                        });
                        ui.spacing_mut().item_spacing = Vec2::ZERO;
                        if self.icons.is_empty() {
                            let text = if self.pending.is_some() {
                                "Loading icons…"
                            } else if self.failed {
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
                                            if *open && (r.clicked() || r.secondary_clicked()) {
                                                settings =
                                                    item.action(owner, r.secondary_clicked());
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
        if area.response.clicked_elsewhere() && !button.clicked() {
            *open = false;
            ctx.request_repaint();
        }
        settings
    }
}
impl Item<TextureHandle> {
    fn action(&self, owner: HWND, menu: bool) -> bool {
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
        let index = if menu || labels.len() == 2 {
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
