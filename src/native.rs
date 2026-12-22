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
        unsafe {
            if self.registered {
                let mut data = APPBARDATA {
                    cbSize: std::mem::size_of::<APPBARDATA>() as u32,
                    hWnd: self.hwnd,
                    ..Default::default()
                };
                SHAppBarMessage(ABM_REMOVE, &mut data);
            }
            if !self.hwnd.is_null() {
                DestroyWindow(self.hwnd);
            }
        }
    }
}
fn wide(s: &str) -> Vec<u16> {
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
        WM_HOTKEY => emit(Event::Toggle),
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
                _ => emit(Event::Dismiss),
            }
        }
        WM_DESTROY => {
            tray(h, false);
            UnregisterHotKey(h, 1);
            RemoveClipboardFormatListener(h);
        }
        _ => {}
    }
    DefSubclassProc(h, msg, w, l)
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
        let mut bits = [0u32; 256];
        for y in 2..13 {
            for x in 0..16 {
                if y == 2 || (2..14).contains(&x) && (y < 11 || (4..12).contains(&x)) {
                    bits[y * 16 + x] = 0xffffffff;
                }
            }
        }
        n.hIcon = CreateIcon(
            null_mut(),
            16,
            16,
            1,
            32,
            [0u8; 32].as_ptr(),
            bits.as_ptr().cast(),
        );
        Shell_NotifyIconW(NIM_ADD, &n);
        DestroyIcon(n.hIcon);
    } else {
        Shell_NotifyIconW(NIM_DELETE, &n);
    }
}
pub fn init(h: HWND, s: Sender<Event>, ctx: Context) {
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
pub fn fullscreen(h: HWND, r: RECT) -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        let mut b = RECT::default();
        if fg.is_null() || fg == h || fg == GetShellWindow() {
            return false;
        }
        let mut class = [0u16; 64];
        let n = GetClassNameW(fg, class.as_mut_ptr(), 64);
        if matches!(
            String::from_utf16_lossy(&class[..n as usize]).as_str(),
            "Progman" | "WorkerW"
        ) {
            return false;
        }
        GetWindowRect(fg, &mut b) != 0
            && b.left <= r.left
            && b.top <= r.top
            && b.right >= r.right
            && b.bottom >= r.bottom
            && IsZoomed(fg) == 0
    }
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
