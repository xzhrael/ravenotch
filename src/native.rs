use super::*;
use std::{
    ptr::{null, null_mut},
    sync::Mutex,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{DataExchange::*, Memory::*, Power::*, Registry::*},
    UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};
pub type Handle = HWND;
pub fn disable_window_transitions(h: Handle) {
    use windows_sys::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_TRANSITIONS_FORCEDISABLED,
    };
    unsafe {
        let disable = 1i32;
        DwmSetWindowAttribute(
            h,
            DWMWA_TRANSITIONS_FORCEDISABLED as u32,
            std::ptr::addr_of!(disable).cast(),
            4,
        );
    }
}

pub fn show_search(h: Handle) {
    // winit's visibility setter rewrites GWL_EXSTYLE after showing the window,
    // dropping WS_EX_LAYERED until the next frame.
    unsafe {
        ShowWindow(h, SW_SHOW);
        SetForegroundWindow(h);
    }
}
pub fn centimeter(id: isize) -> f32 {
    use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_RAW_DPI};
    let (mut x, mut y) = (0, 0);
    if unsafe { GetDpiForMonitor(id as HMONITOR, MDT_RAW_DPI, &mut x, &mut y) } == 0 && x > 0 {
        x as f32 / 2.54
    } else {
        96. / 2.54
    }
}
pub fn release_idle_pages() {
    use windows_sys::Win32::System::{
        ProcessStatus::K32EmptyWorkingSet, Threading::GetCurrentProcess,
    };
    unsafe {
        K32EmptyWorkingSet(GetCurrentProcess());
    }
}
pub fn installed_memory() -> Option<f32> {
    let mut kb = 0;
    let ok = unsafe {
        windows_sys::Win32::System::SystemInformation::GetPhysicallyInstalledSystemMemory(&mut kb)
    };
    (ok != 0 && kb > 0).then_some(kb as f32 / 1048576.)
}
pub fn drag_file(h: HWND, path: &std::path::Path) -> windows::core::Result<()> {
    use windows::Win32::{
        System::{Com::IDataObject, Ole::DROPEFFECT_COPY},
        UI::Shell::{BHID_DataObject, IShellItem, SHCreateItemFromParsingName, SHDoDragDrop},
    };
    unsafe {
        let item: IShellItem =
            SHCreateItemFromParsingName(&windows::core::HSTRING::from(path.as_os_str()), None)?;
        let data: IDataObject = item.BindToHandler(None, &BHID_DataObject)?;
        SHDoDragDrop(
            Some(windows::Win32::Foundation::HWND(h)),
            &data,
            None,
            DROPEFFECT_COPY,
        )?;
    }
    Ok(())
}
static EVENTS: Mutex<Option<(Sender<Event>, Context)>> = Mutex::new(None);
const TRAY: u32 = WM_APP + 45;
const NOTCH_MENU: usize = 2;
const WORK_AREA: u32 = WM_APP + 46;
static REPOSITION: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
unsafe extern "system" fn bar_proc(
    h: HWND,
    msg: u32,
    w: usize,
    l: isize,
    _: usize,
    _: usize,
) -> isize {
    if msg == WORK_AREA && w == ABN_POSCHANGED as usize {
        REPOSITION.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    DefSubclassProc(h, msg, w, l)
}
#[derive(Default)]
pub struct WorkArea {
    hwnd: HWND,
    position: (isize, i32),
    registered: bool,
}
impl WorkArea {
    pub fn release(&mut self) -> bool {
        if !self.registered {
            return true;
        }
        let mut data = APPBARDATA {
            cbSize: std::mem::size_of::<APPBARDATA>() as u32,
            hWnd: self.hwnd,
            ..Default::default()
        };
        if unsafe { SHAppBarMessage(ABM_REMOVE, &mut data) } == 0 {
            return false;
        }
        self.registered = false;
        self.invalidate();
        true
    }
    pub fn reserve(&mut self, d: &Display, height: i32) -> bool {
        unsafe {
            let dirty = REPOSITION.swap(false, std::sync::atomic::Ordering::Relaxed);
            if !dirty && self.position == (d.id, height) && self.registered {
                return true;
            }
            if self.hwnd.is_null() {
                self.hwnd = CreateWindowExW(
                    WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT,
                    wide("STATIC").as_ptr(),
                    wide("Ravenotch work area").as_ptr(),
                    WS_POPUP,
                    d.rect.left,
                    d.rect.top,
                    1,
                    1,
                    null_mut(),
                    null_mut(),
                    null_mut(),
                    null(),
                );
                if self.hwnd.is_null() {
                    return false;
                }
                SetWindowSubclass(self.hwnd, Some(bar_proc), 2, 0);
            }
            let mut data = APPBARDATA {
                cbSize: std::mem::size_of::<APPBARDATA>() as u32,
                hWnd: self.hwnd,
                uCallbackMessage: WORK_AREA,
                uEdge: ABE_TOP,
                rc: d.rect,
                ..Default::default()
            };
            if !self.registered {
                self.registered = SHAppBarMessage(ABM_NEW, &mut data) != 0;
                if !self.registered {
                    return false;
                }
            }
            data.rc.bottom = d.rect.top + height;
            SHAppBarMessage(ABM_QUERYPOS, &mut data);
            data.rc.bottom = data.rc.top + height;
            if SHAppBarMessage(ABM_SETPOS, &mut data) == 0 {
                return false;
            }
            let r = data.rc;
            SetWindowPos(
                self.hwnd,
                null_mut(),
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                SWP_NOACTIVATE | SWP_NOZORDER,
            );
            self.position = (d.id, height);
            true
        }
    }
    pub fn invalidate(&mut self) {
        self.position = (0, 0);
    }
}
impl Drop for WorkArea {
    fn drop(&mut self) {
        self.release();
        unsafe {
            if !self.hwnd.is_null() {
                DestroyWindow(self.hwnd);
            }
        }
    }
}
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
pub fn first_instance() -> bool {
    unsafe {
        let lock = windows_sys::Win32::System::Threading::CreateMutexW(
            null(),
            0,
            wide(r"Local\Ravenotch.Instance").as_ptr(),
        );
        if !lock.is_null() && GetLastError() == ERROR_ALREADY_EXISTS {
            let h = FindWindowW(null(), wide("Ravenotch").as_ptr());
            if !h.is_null() {
                PostMessageW(h, TRAY, 1, WM_LBUTTONUP as isize);
            }
            return false;
        }
        true
    }
}
pub fn frame_time(name: &str) -> Duration {
    unsafe {
        let mut mode = DEVMODEW::default();
        mode.dmSize = std::mem::size_of_val(&mode) as u16;
        let display = wide(&format!(r"\\.\{name}"));
        let hz = if EnumDisplaySettingsW(display.as_ptr(), ENUM_CURRENT_SETTINGS, &mut mode) != 0
            && mode.dmDisplayFrequency > 1
        {
            mode.dmDisplayFrequency.min(240)
        } else {
            60
        };
        Duration::from_secs_f64(1. / hz as f64)
    }
}
fn emit(e: Event) {
    if let Some((s, c)) = &*EVENTS.lock().unwrap() {
        let _ = s.send(e);
        c.request_repaint();
    }
}
unsafe extern "system" fn proc(h: HWND, msg: u32, w: usize, l: isize, _: usize, _: usize) -> isize {
    match msg {
        WM_HOTKEY if w == 3 => emit(Event::Wallpaper),
        WM_HOTKEY if w == 2 => emit(Event::Search),
        WM_HOTKEY => emit(Event::Toggle),
        WM_LBUTTONUP => emit(Event::PointerUp(pos2(
            l as i16 as f32,
            (l >> 16) as i16 as f32,
        ))),
        WM_CLIPBOARDUPDATE => {
            if let Some(t) = clipboard(h) {
                emit(Event::Clip(t))
            }
        }
        WM_DISPLAYCHANGE => emit(Event::Displays),
        TRAY if l as u32 == WM_LBUTTONUP => emit(Event::Open),
        TRAY if l as u32 == WM_RBUTTONUP => {
            let menu = CreatePopupMenu();
            for (i, name) in ["Open", "Settings", "Quit"].iter().enumerate() {
                AppendMenuW(menu, MF_STRING, i + 1, wide(name).as_ptr());
            }
            let mut p = POINT::default();
            GetCursorPos(&mut p);
            SetForegroundWindow(h);
            let cmd = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_RIGHTBUTTON,
                p.x,
                p.y,
                0,
                h,
                null(),
            );
            DestroyMenu(menu);
            match cmd {
                1 => emit(Event::Open),
                2 => emit(Event::Settings),
                3 => emit(Event::Quit),
                _ if w != NOTCH_MENU => emit(Event::Dismiss),
                _ => {}
            }
        }
        WM_DESTROY => {
            tray(h, false);
            UnregisterHotKey(h, 1);
            UnregisterHotKey(h, 2);
            UnregisterHotKey(h, 3);
            RemoveClipboardFormatListener(h);
        }
        _ => {}
    }
    DefSubclassProc(h, msg, w, l)
}
unsafe fn icon(size: i32) -> HICON {
    LoadImageW(
        windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(null()),
        std::ptr::without_provenance(1),
        IMAGE_ICON,
        size,
        size,
        LR_SHARED,
    )
}
pub fn set_icon(h: HWND) {
    unsafe {
        SendMessageW(h, WM_SETICON, ICON_SMALL as usize, icon(16) as isize);
        SendMessageW(h, WM_SETICON, ICON_BIG as usize, icon(32) as isize);
    }
}
unsafe fn tray(h: HWND, add: bool) {
    let mut n = NOTIFYICONDATAW::default();
    n.cbSize = std::mem::size_of_val(&n) as u32;
    n.hWnd = h;
    n.uID = 1;
    n.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    n.uCallbackMessage = TRAY;
    n.szTip[..10].copy_from_slice(&wide("Ravenotch"));
    if add {
        n.hIcon = icon(16);
        Shell_NotifyIconW(NIM_ADD, &n);
    } else {
        Shell_NotifyIconW(NIM_DELETE, &n);
    }
}
pub fn init(h: HWND, s: Sender<Event>, ctx: Context) {
    set_icon(h);
    *EVENTS.lock().unwrap() = Some((s, ctx));
    unsafe {
        let flags = GetWindowLongPtrW(h, GWL_EXSTYLE);
        SetWindowLongPtrW(
            h,
            GWL_EXSTYLE,
            (flags | (WS_EX_TOOLWINDOW | WS_EX_LAYERED) as isize) & !(WS_EX_APPWINDOW as isize),
        );
        SetWindowSubclass(h, Some(proc), 1, 0);
        tray(h, true);
    }
}
pub fn listen(h: HWND, on: bool) -> bool {
    unsafe {
        if on {
            AddClipboardFormatListener(h) != 0
        } else {
            RemoveClipboardFormatListener(h);
            true
        }
    }
}
unsafe fn clipboard(h: HWND) -> Option<String> {
    if OpenClipboard(h) == 0 {
        return None;
    }
    let result = (|| {
        for key in [
            "ExcludeClipboardContentFromMonitorProcessing",
            "CanIncludeInClipboardHistory",
        ] {
            let f = RegisterClipboardFormatW(wide(key).as_ptr());
            if IsClipboardFormatAvailable(f) != 0 {
                return None;
            }
        }
        let mem = GetClipboardData(13);
        if mem.is_null() {
            return None;
        }
        let len = GlobalSize(mem) / 2;
        if len == 0 || len > 65536 {
            return None;
        }
        let ptr = GlobalLock(mem) as *const u16;
        if ptr.is_null() {
            return None;
        }
        let buf = std::slice::from_raw_parts(ptr, len);
        let text =
            String::from_utf16_lossy(&buf[..buf.iter().position(|v| *v == 0).unwrap_or(len)]);
        GlobalUnlock(mem);
        (!text.trim().is_empty()).then_some(text)
    })();
    CloseClipboard();
    result
}
pub fn wallpaper_key(h: HWND) -> bool {
    unsafe { RegisterHotKey(h, 3, MOD_ALT | MOD_NOREPEAT, b'W' as u32) != 0 }
}
pub fn tray_menu(h: HWND) {
    unsafe {
        PostMessageW(h, TRAY, NOTCH_MENU, WM_RBUTTONUP as isize);
    }
}
pub fn menu_active() -> bool {
    let mut info = GUITHREADINFO {
        cbSize: std::mem::size_of::<GUITHREADINFO>() as u32,
        ..Default::default()
    };
    unsafe {
        GetGUIThreadInfo(0, &mut info) != 0
            && info.flags & (GUI_INMENUMODE | GUI_POPUPMENUMODE) != 0
    }
}
pub fn tray_unavailable() {
    emit(Event::TrayUnavailable);
}
pub fn hotkey(h: HWND, key: u32) -> bool {
    unsafe {
        UnregisterHotKey(h, 1);
        RegisterHotKey(h, 1, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, key) != 0
    }
}
pub fn motion() -> bool {
    unsafe {
        let mut enabled = 1i32;
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            (&mut enabled as *mut i32).cast(),
            0,
        );
        enabled != 0
    }
}
pub fn power() -> String {
    unsafe {
        let mut p = SYSTEM_POWER_STATUS::default();
        if GetSystemPowerStatus(&mut p) == 0 || p.BatteryLifePercent > 100 {
            return "Power settings".into();
        }
        format!(
            "{}%  ·  {}",
            p.BatteryLifePercent,
            if p.BatteryFlag & 8 != 0 {
                "Charging"
            } else if p.ACLineStatus == 1 {
                "Plugged in"
            } else {
                "On battery"
            }
        )
    }
}
pub fn notify(text: &str) {
    unsafe {
        let mut n = NOTIFYICONDATAW::default();
        n.cbSize = std::mem::size_of_val(&n) as u32;
        n.hWnd = FindWindowW(null(), wide("Ravenotch").as_ptr());
        n.uID = 1;
        n.uFlags = NIF_INFO;
        n.szInfoTitle[..10].copy_from_slice(&wide("Ravenotch"));
        let msg = wide(text);
        n.szInfo[..msg.len()].copy_from_slice(&msg);
        Shell_NotifyIconW(NIM_MODIFY, &n);
    }
}
pub fn launch(url: &str) {
    unsafe {
        ShellExecuteW(
            null_mut(),
            null(),
            wide(url).as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        );
    }
}
pub fn login(enable: bool) -> bool {
    unsafe {
        let mut k = null_mut();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            wide(r"Software\Microsoft\Windows\CurrentVersion\Run").as_ptr(),
            0,
            KEY_SET_VALUE,
            &mut k,
        ) != 0
        {
            return false;
        }
        let name = wide("Ravenotch");
        let result = if enable {
            let path = wide(&format!(
                "\"{}\"",
                std::env::current_exe().unwrap().display()
            ));
            RegSetValueExW(
                k,
                name.as_ptr(),
                0,
                REG_SZ,
                path.as_ptr().cast(),
                (path.len() * 2) as u32,
            )
        } else {
            RegDeleteValueW(k, name.as_ptr())
        };
        RegCloseKey(k);
        result == 0 || !enable && result == 2
    }
}
#[derive(Clone, Default)]
pub struct Display {
    pub rect: RECT,
    pub name: String,
    pub primary: bool,
    pub id: isize,
}
pub fn displays() -> Vec<Display> {
    unsafe extern "system" fn collect(m: HMONITOR, _: HDC, _: *mut RECT, data: isize) -> i32 {
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = std::mem::size_of_val(&info) as u32;
        if GetMonitorInfoW(m, &mut info.monitorInfo) != 0 {
            let name = String::from_utf16_lossy(&info.szDevice)
                .trim_end_matches('\0')
                .trim_start_matches(r"\\.\")
                .to_owned();
            (*(data as *mut Vec<Display>)).push(Display {
                rect: info.monitorInfo.rcMonitor,
                name,
                primary: info.monitorInfo.dwFlags & 1 != 0,
                id: m as isize,
            });
        }
        1
    }
    let mut list = vec![];
    unsafe {
        EnumDisplayMonitors(
            null_mut(),
            null(),
            Some(collect),
            &mut list as *mut _ as isize,
        );
    }
    list.sort_by_key(|d: &Display| !d.primary);
    list
}
fn inside_hover(r: RECT, p: POINT, width: i32, bottom: i32, edge: i32) -> bool {
    p.x >= r.left
        && p.x < r.right
        && p.y >= r.top
        && (p.y < r.top + edge
            || (p.y < r.top + bottom && (p.x - (r.left + r.right) / 2).abs() <= width / 2))
}
pub fn hovering(r: RECT, width: i32, bottom: i32, edge: i32) -> bool {
    let mut p = POINT::default();
    (unsafe { GetCursorPos(&mut p) != 0 }) && inside_hover(r, p, width, bottom, edge)
}
pub fn clicked_outside(h: HWND) -> bool {
    unsafe {
        if GetAsyncKeyState(VK_LBUTTON as i32) >= 0 && GetAsyncKeyState(VK_RBUTTON as i32) >= 0 {
            return false;
        }
        let mut pt = POINT::default();
        GetCursorPos(&mut pt) != 0 && WindowFromPoint(pt) != h
    }
}
pub fn selecting_files() -> bool {
    unsafe {
        if GetAsyncKeyState(VK_LBUTTON as i32) < 0 || GetAsyncKeyState(VK_RBUTTON as i32) < 0 {
            return true;
        }
        let mut class = [0u16; 64];
        let n = GetClassNameW(GetForegroundWindow(), class.as_mut_ptr(), 64);
        matches!(
            String::from_utf16_lossy(&class[..n as usize]).as_str(),
            "CabinetWClass" | "ExploreWClass" | "Progman" | "WorkerW"
        )
    }
}

#[test]
fn hover_zones_cover_panel_center_and_top_edge() {
    let r = RECT {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1080,
    };
    assert!(inside_hover(r, POINT { x: 960, y: 20 }, 212, 42, 4));
    assert!(inside_hover(r, POINT { x: 100, y: 2 }, 212, 42, 4));
    assert!(inside_hover(r, POINT { x: 855, y: 20 }, 212, 42, 0));
    assert!(inside_hover(r, POINT { x: 1065, y: 20 }, 212, 42, 0));
    assert!(!inside_hover(r, POINT { x: 853, y: 20 }, 212, 42, 0));
    assert!(!inside_hover(r, POINT { x: 1068, y: 20 }, 212, 42, 0));
    assert!(!inside_hover(r, POINT { x: 100, y: 20 }, 212, 42, 4));
    assert!(!inside_hover(r, POINT { x: 960, y: 44 }, 212, 42, 4));
    assert!(!inside_hover(r, POINT { x: 1920, y: 2 }, 212, 42, 4));
}

fn covers(b: RECT, r: RECT) -> bool {
    b.left <= r.left + 2 && b.top <= r.top + 2 && b.right >= r.right - 2 && b.bottom >= r.bottom - 2
}

pub fn fullscreen(h: HWND, r: RECT) -> bool {
    struct Scan {
        panel: HWND,
        monitor: RECT,
        found: bool,
    }
    unsafe extern "system" fn visit(fg: HWND, data: isize) -> i32 {
        use windows_sys::Win32::Graphics::Dwm::*;
        let scan = &mut *(data as *mut Scan);
        let r = scan.monitor;
        let mut b = RECT::default();
        let mut pid = 0;
        GetWindowThreadProcessId(fg, &mut pid);
        if fg == scan.panel
            || pid == std::process::id()
            || IsWindowVisible(fg) == 0
            || IsIconic(fg) != 0
            || GetWindowRect(fg, &mut b) == 0
            || b.right <= r.left
            || b.left >= r.right
            || b.bottom <= r.top
            || b.top >= r.bottom
            || fg == GetShellWindow()
        {
            return 1;
        }
        let mut cloaked = 0u32;
        DwmGetWindowAttribute(
            fg,
            DWMWA_CLOAKED as u32,
            (&mut cloaked as *mut u32).cast(),
            4,
        );
        if cloaked != 0 {
            return 1;
        }
        let mut class = [0u16; 64];
        let n = GetClassNameW(fg, class.as_mut_ptr(), 64);
        if matches!(
            String::from_utf16_lossy(&class[..n as usize]).as_str(),
            "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
        ) {
            return 1;
        }
        let maximized =
            IsZoomed(fg) != 0 && GetWindowLongW(fg, GWL_STYLE) as u32 & WS_CAPTION == WS_CAPTION;
        if covers(b, r) && !maximized {
            let mut client = RECT::default();
            let mut origin = POINT::default();
            if GetClientRect(fg, &mut client) != 0 && ClientToScreen(fg, &mut origin) != 0 {
                client.left = origin.x;
                client.top = origin.y;
                client.right += origin.x;
                client.bottom += origin.y;
                if covers(client, r) {
                    scan.found = true;
                    return 0;
                }
            }
        }
        let style = GetWindowLongW(fg, GWL_EXSTYLE) as u32;
        i32::from(
            style & (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT) != 0
                || b.right - b.left < (r.right - r.left) / 3
                || b.bottom - b.top < (r.bottom - r.top) / 3,
        )
    }
    let mut scan = Scan {
        panel: h,
        monitor: r,
        found: false,
    };
    unsafe {
        EnumWindows(Some(visit), (&mut scan as *mut Scan) as isize);
    }
    scan.found
}
pub fn place(h: HWND, r: RECT, w: i32, height: i32) {
    unsafe {
        SetWindowPos(
            h,
            HWND_TOPMOST,
            (r.left + r.right - w) / 2,
            r.top,
            w,
            height,
            SWP_NOACTIVATE,
        );
    }
}
pub fn brightness(id: isize, value: Option<u32>) -> Option<u32> {
    use windows_sys::Win32::Devices::Display::*;
    unsafe {
        let mut m = PHYSICAL_MONITOR::default();
        if GetPhysicalMonitorsFromHMONITOR(id as _, 1, &mut m) == 0 {
            return None;
        }
        let h = m.hPhysicalMonitor;
        let (mut low, mut cur, mut high) = (0, 0, 0);
        let mut result = None;
        if GetMonitorBrightness(h, &mut low, &mut cur, &mut high) != 0 && high > low {
            if let Some(p) = value {
                if SetMonitorBrightness(h, low + (high - low) * p / 100) != 0 {
                    result = Some(p);
                }
            } else {
                result = Some((cur.saturating_sub(low)) * 100 / (high - low));
            }
        }
        DestroyPhysicalMonitor(h);
        result
    }
}
pub fn copy_file(h: HWND, path: &std::path::Path) -> bool {
    use std::os::windows::ffi::OsStrExt;
    let data = path
        .as_os_str()
        .encode_wide()
        .chain([0, 0])
        .collect::<Vec<_>>();
    unsafe {
        let header = DROPFILES {
            pFiles: std::mem::size_of::<DROPFILES>() as u32,
            fWide: 1,
            ..Default::default()
        };
        let mem = GlobalAlloc(GMEM_MOVEABLE, header.pFiles as usize + data.len() * 2);
        if mem.is_null() {
            return false;
        }
        let ptr = GlobalLock(mem).cast::<DROPFILES>();
        if !ptr.is_null() {
            ptr.write_unaligned(header);
            std::ptr::copy_nonoverlapping(data.as_ptr(), ptr.add(1).cast(), data.len());
            GlobalUnlock(mem);
            if OpenClipboard(h) != 0 {
                let ok = EmptyClipboard() != 0 && !SetClipboardData(15, mem).is_null();
                CloseClipboard();
                if ok {
                    return true;
                }
            }
        }
        GlobalFree(mem);
        false
    }
}
