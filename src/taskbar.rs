use super::*;
use native::wide;
use std::{
    process::{Child, Command, Stdio},
    ptr::{null, null_mut},
};
use windows_sys::Win32::{Foundation::*, Graphics::Dwm::*, UI::WindowsAndMessaging::*};

pub fn menu(owner: HWND, labels: &[&str]) -> usize {
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return 0;
        }
        for (i, label) in labels.iter().enumerate() {
            AppendMenuW(menu, MF_STRING, i + 1, wide(label).as_ptr());
        }
        let mut point = POINT::default();
        GetCursorPos(&mut point);
        let action = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            point.x,
            point.y,
            0,
            owner,
            null(),
        );
        DestroyMenu(menu);
        action as usize
    }
}

fn bars() -> Vec<usize> {
    let mut bars = Vec::new();
    unsafe {
        for class in ["Shell_TrayWnd", "Shell_SecondaryTrayWnd"] {
            let mut h = null_mut();
            loop {
                h = FindWindowExW(null_mut(), h, wide(class).as_ptr(), null());
                if h.is_null() {
                    break;
                }
                bars.push(h as usize);
            }
        }
    }
    bars
}

fn restore(hidden: &[usize]) {
    for h in bars() {
        if hidden.contains(&h) {
            unsafe {
                ShowWindowAsync(h as HWND, SW_SHOWNOACTIVATE);
            }
        }
    }
}

// The write end belongs to the UI process. Windows closes it even after a crash.
pub fn guard() {
    use std::io::BufRead;
    let mut hidden = Vec::new();
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        let Ok(h) = line.parse::<usize>() else { break };
        let first = hidden.is_empty();
        if !hidden.contains(&h) {
            hidden.push(h);
        }
        if first {
            native::release_idle_pages();
        }
    }
    restore(&hidden);
}

#[derive(Default)]
pub struct Taskbar {
    icons: std::collections::HashMap<usize, Option<TextureHandle>>,
    offset: usize,
    helper: Option<Child>,
    hidden: Vec<usize>,
    checked: Option<Instant>,
    refreshed: Option<Instant>,
    windows: Vec<(usize, String)>,
    dragging: Option<usize>,
}
impl Drop for Taskbar {
    fn drop(&mut self) {
        self.release();
    }
}
impl Taskbar {
    fn release(&mut self) {
        if let Some(mut child) = self.helper.take() {
            drop(child.stdin.take());
            let _ = child.wait();
        }
        if !self.hidden.is_empty() {
            restore(&self.hidden);
        }
        self.hidden.clear();
        self.checked = None;
    }
    pub fn sync(&mut self, hide: bool) -> bool {
        if !hide {
            self.release();
            return true;
        }
        if self
            .checked
            .is_some_and(|t| t.elapsed() < Duration::from_millis(900))
        {
            return true;
        }
        self.checked = Some(Instant::now());
        if self.helper.is_none() {
            let Ok(exe) = std::env::current_exe() else {
                return false;
            };
            let Ok(child) = Command::new(exe)
                .arg("--restore-taskbar")
                .stdin(Stdio::piped())
                .spawn()
            else {
                return false;
            };
            self.helper = Some(child);
        }
        let helper = self.helper.as_mut().unwrap();
        if !matches!(helper.try_wait(), Ok(None)) {
            self.release();
            return false;
        }
        for h in bars() {
            if unsafe { IsWindowVisible(h as HWND) } == 0 {
                continue;
            }
            if !self.hidden.contains(&h) {
                use std::io::Write;
                if writeln!(helper.stdin.as_mut().unwrap(), "{h}").is_err() {
                    self.release();
                    return false;
                }
                self.hidden.push(h);
            }
            unsafe {
                ShowWindowAsync(h as HWND, SW_HIDE);
            }
        }
        true
    }
    pub fn show(&mut self, ui: &mut Ui, owner: HWND) {
        widgets::row(ui, 32., |ui| {
            ui.label(strong("Open windows", 14., TEXT));
        });
        if self.dragging.is_none()
            && self
                .refreshed
                .is_none_or(|t| t.elapsed() >= Duration::from_millis(800))
        {
            self.refreshed = Some(Instant::now());
            let mut found: Vec<(usize, String)> = vec![];
            unsafe {
                EnumWindows(Some(collect), &mut found as *mut _ as isize);
            }
            found.sort_by_key(|(id, _)| {
                self.windows
                    .iter()
                    .position(|(h, _)| h == id)
                    .unwrap_or(usize::MAX)
            });
            self.windows = found;
            self.icons
                .retain(|h, _| self.windows.iter().any(|(id, _)| id == h));
        }
        ui.ctx().request_repaint_after(Duration::from_millis(850));
        if self.windows.is_empty() {
            ui.label(plain("No other windows are open.", 14., TEXT_2));
            return;
        }
        let count = self.windows.len();
        let capacity = if count > 9 { 8 } else { count };
        let last = count - capacity;
        self.offset = self.offset.min(last);
        let mut caption = None;
        let mut target = None;
        widgets::row(ui, 60., |ui| {
            let total = capacity as f32 * 58. - 8. + if last > 0 { 80. } else { 0. };
            ui.add_space(((ui.available_width() - total) * 0.5).max(0.));
            if last > 0
                && ui
                    .add_enabled_ui(self.offset > 0, |ui| {
                        widgets::fired(&widgets::icon_button(
                            ui,
                            icons::Icon::ChevronLeft,
                            "Previous windows",
                            32.,
                        ))
                    })
                    .inner
            {
                self.offset = self.offset.saturating_sub(capacity);
            }
            for (index, (id, title)) in self
                .windows
                .iter()
                .enumerate()
                .skip(self.offset)
                .take(capacity)
            {
                let h = *id as HWND;
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(50.), Sense::hover());
                let r = ui
                    .interact(rect, ui.id().with(*id), Sense::click_and_drag())
                    .on_hover_cursor(CursorIcon::PointingHand);
                r.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, title));
                if r.drag_started() {
                    self.dragging = Some(*id);
                }
                let over = self.dragging.is_some()
                    && ui.input(|i| i.pointer.interact_pos().is_some_and(|p| rect.contains(p)));
                if over {
                    target = Some(index);
                }
                if r.hovered() || r.has_focus() || r.dragged() {
                    caption = Some(title.clone());
                }
                let p = ui.painter();
                p.rect_filled(
                    rect,
                    9,
                    if over || r.has_focus() {
                        TINT
                    } else if r.hovered() {
                        CARD_HI
                    } else {
                        CARD
                    },
                );
                if r.has_focus() || over {
                    p.rect_stroke(
                        rect,
                        9,
                        Stroke::new(1.5_f32, ACCENT_TEXT),
                        StrokeKind::Inside,
                    );
                }
                let texture = self.icons.entry(*id).or_insert_with(|| {
                    window_icon(h).map(|img| {
                        ui.ctx()
                            .load_texture("window icon", img, TextureOptions::LINEAR)
                    })
                });
                let size = spring::track(
                    ui.ctx(),
                    r.id.with("size"),
                    if r.hovered() { 36. } else { 31. },
                );
                if let Some(tex) = texture.as_ref() {
                    Image::new(tex)
                        .paint_at(ui, Rect::from_center_size(rect.center(), Vec2::splat(size)));
                } else {
                    p.text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        title.chars().next().unwrap_or('?'),
                        semi(20.),
                        TEXT,
                    );
                }
                if unsafe { IsIconic(h) } != 0 {
                    p.rect_filled(
                        Rect::from_center_size(rect.center_bottom() - vec2(0., 3.), vec2(12., 2.)),
                        1,
                        TEXT_2,
                    );
                }
                let action = if r.secondary_clicked() {
                    menu(
                        owner,
                        &[
                            "Switch to",
                            "Minimize",
                            "Maximize",
                            "Restore",
                            "Close window",
                            "Move left",
                            "Move right",
                        ],
                    )
                } else if widgets::fired(&r) {
                    1
                } else {
                    0
                };
                if action == 0 {
                    continue;
                }
                if action == 6 || action == 7 {
                    self.dragging = Some(*id);
                    target = Some(if action == 6 {
                        index.saturating_sub(1)
                    } else {
                        (index + 1).min(self.windows.len() - 1)
                    });
                    break;
                }
                unsafe {
                    if IsWindow(h) == 0 {
                        continue;
                    }
                    match action {
                        1 => {
                            if IsIconic(h) != 0 {
                                ShowWindowAsync(h, SW_RESTORE);
                            }
                            SetForegroundWindow(h);
                        }
                        2 => {
                            ShowWindowAsync(h, SW_MINIMIZE);
                        }
                        3 => {
                            ShowWindowAsync(h, SW_MAXIMIZE);
                            SetForegroundWindow(h);
                        }
                        4 => {
                            ShowWindowAsync(h, SW_RESTORE);
                            SetForegroundWindow(h);
                        }
                        5 => {
                            PostMessageW(h, WM_CLOSE, 0, 0);
                        }
                        _ => {}
                    }
                }
                self.refreshed = None;
            }
            if last > 0
                && ui
                    .add_enabled_ui(self.offset < last, |ui| {
                        widgets::fired(&widgets::icon_button(
                            ui,
                            icons::Icon::ChevronRight,
                            "More windows",
                            32.,
                        ))
                    })
                    .inner
            {
                self.offset = (self.offset + capacity).min(last);
            }
        });
        let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.), Sense::hover());
        if let Some(title) = caption {
            let text = widgets::fitted(ui.painter(), &title, regular(13.), TEXT_2, line.width());
            ui.painter()
                .galley(line.center() - text.size() / 2., text, TEXT_2);
        }
        if !ui.input(|i| i.pointer.primary_down()) {
            if let (Some(id), Some(to)) = (self.dragging.take(), target) {
                if let Some(from) = self.windows.iter().position(|(h, _)| *h == id) {
                    let item = self.windows.remove(from);
                    self.windows.insert(to, item);
                    ui.ctx().request_repaint();
                }
            }
        }
    }
}
pub(super) fn window_icon(h: HWND) -> Option<ColorImage> {
    use windows_sys::Win32::{System::Threading::*, UI::Shell::ExtractIconExW};
    unsafe {
        for (size, attr) in [(ICON_BIG, GCLP_HICON), (ICON_SMALL2, GCLP_HICONSM)] {
            let mut icon = 0;
            SendMessageTimeoutW(
                h,
                WM_GETICON,
                size as usize,
                0,
                SMTO_ABORTIFHUNG,
                25,
                &mut icon,
            );
            if icon == 0 {
                icon = GetClassLongPtrW(h, attr);
            }
            if icon != 0 {
                if let Some(img) = surface::Surface::icon(icon as HICON) {
                    return Some(img);
                }
            }
        }
        let mut pid = 0;
        GetWindowThreadProcessId(h, &mut pid);
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return None;
        }
        let mut path = [0; 1024];
        let mut len = 1023;
        let ok = QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &mut len);
        CloseHandle(process);
        if ok == 0 {
            return None;
        }
        let mut icon = null_mut();
        ExtractIconExW(path.as_ptr(), 0, &mut icon, null_mut(), 1);
        if icon.is_null() {
            return None;
        }
        let img = surface::Surface::icon(icon);
        DestroyIcon(icon);
        img
    }
}
pub(super) unsafe extern "system" fn collect(h: HWND, data: LPARAM) -> i32 {
    let mut pid = 0;
    GetWindowThreadProcessId(h, &mut pid);
    if pid == std::process::id() || IsWindowVisible(h) == 0 || h == GetShellWindow() {
        return 1;
    }
    let flags = GetWindowLongW(h, GWL_EXSTYLE) as u32;
    if flags & WS_EX_TOOLWINDOW != 0
        || (flags & WS_EX_APPWINDOW == 0 && !GetWindow(h, GW_OWNER).is_null())
    {
        return 1;
    }
    let mut cloaked = 0u32;
    DwmGetWindowAttribute(
        h,
        DWMWA_CLOAKED as u32,
        (&mut cloaked as *mut u32).cast(),
        4,
    );
    if cloaked != 0 {
        return 1;
    }
    let mut buf = [0u16; 512];
    let n = GetWindowTextW(h, buf.as_mut_ptr(), 512);
    if n > 0 {
        let list = &mut *(data as *mut Vec<(usize, String)>);
        list.push((h as usize, String::from_utf16_lossy(&buf[..n as usize])));
    }
    1
}
