use super::Message;
use windows::{
    core::BSTR,
    Win32::{Foundation::HWND, System::Com::*, UI::Accessibility::*},
};
use windows_sys::Win32::{
    Foundation::CloseHandle, System::Threading::*, UI::WindowsAndMessaging::*,
};

pub(super) struct Target {
    input: IUIAutomationValuePattern,
    button: IUIAutomationInvokePattern,
    edit: IUIAutomationElement,
    send_button: IUIAutomationElement,
    labels: Vec<(IUIAutomationElement, String)>,
}

impl Target {
    pub(super) fn send(self, text: &str) -> bool {
        unsafe {
            let matches = || {
                self.labels
                    .iter()
                    .all(|(el, name)| el.CurrentName().is_ok_and(|s| s == name.as_str()))
                    && self.edit.CurrentIsOffscreen().is_ok_and(|v| !v.as_bool())
                    && self
                        .send_button
                        .CurrentIsOffscreen()
                        .is_ok_and(|v| !v.as_bool())
            };
            if text.trim().is_empty()
                || !matches()
                || !self.input.CurrentValue().is_ok_and(|v| v.is_empty())
                || self.input.SetValue(&BSTR::from(text)).is_err()
            {
                return false;
            }
            matches()
                && self.input.CurrentValue().is_ok_and(|s| s == text)
                && self.button.Invoke().is_ok()
        }
    }
}

unsafe fn shell_window(hwnd: windows_sys::Win32::Foundation::HWND) -> bool {
    let mut pid = 0;
    GetWindowThreadProcessId(hwnd, &mut pid);
    let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
    if process.is_null() {
        return false;
    }
    let mut path = [0u16; 512];
    let mut len = path.len() as u32;
    let ok = QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &mut len);
    CloseHandle(process);
    ok != 0
        && String::from_utf16_lossy(&path[..len as usize]).eq_ignore_ascii_case(&format!(
            r"{}\SystemApps\ShellExperienceHost_cw5n1h2txyewy\ShellExperienceHost.exe",
            std::env::var("SystemRoot").unwrap_or_default()
        ))
}

pub(super) fn find(message: &Message) -> Option<Target> {
    if message.body.is_empty() {
        return None;
    }
    unsafe {
        let mut hwnd = std::ptr::null_mut();
        let mut found = None;
        loop {
            hwnd = FindWindowExW(
                std::ptr::null_mut(),
                hwnd,
                windows::core::w!("Windows.UI.Core.CoreWindow").as_ptr(),
                std::ptr::null(),
            );
            if hwnd.is_null() {
                break;
            }
            if IsWindowVisible(hwnd) == 0 || !shell_window(hwnd) {
                continue;
            }
            let automation: IUIAutomation =
                CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
            let window = automation.ElementFromHandle(HWND(hwnd)).ok()?;
            let all = window
                .FindAll(
                    TreeScope_Descendants,
                    &automation.CreateTrueCondition().ok()?,
                )
                .ok()?;
            let mut labels = Vec::new();
            let mut edit = None;
            let mut send = None;
            let count = all.Length().ok()?;
            if count > 96 {
                continue;
            }
            for i in 0..count {
                let el = all.GetElement(i).ok()?;
                if el.CurrentIsOffscreen().ok()?.as_bool() {
                    continue;
                }
                let name = el.CurrentName().ok()?.to_string();
                match el.CurrentControlType().ok()? {
                    ty if ty == UIA_EditControlTypeId => {
                        if edit.replace(el).is_some() {
                            return None;
                        }
                    }
                    ty if ty == UIA_ButtonControlTypeId
                        && matches!(
                            name.to_lowercase().as_str(),
                            "send" | "reply" | "kirim" | "balas"
                        ) =>
                    {
                        if send.replace(el).is_some() {
                            return None;
                        }
                    }
                    ty if ty == UIA_TextControlTypeId => labels.push((el, name)),
                    _ => {}
                }
            }
            let (Some(edit), Some(send_button)) = (edit, send) else {
                continue;
            };
            if ![&message.app, &message.title, &message.body]
                .iter()
                .all(|s| labels.iter().filter(|(_, label)| label == *s).count() == 1)
            {
                continue;
            }
            if found.is_some() {
                return None;
            }
            let input: IUIAutomationValuePattern =
                edit.GetCurrentPatternAs(UIA_ValuePatternId).ok()?;
            if !input.CurrentValue().ok()?.is_empty() || input.CurrentIsReadOnly().ok()?.as_bool() {
                continue;
            }
            let button = send_button.GetCurrentPatternAs(UIA_InvokePatternId).ok()?;
            found = Some(Target {
                edit,
                send_button,
                input,
                button,
                labels,
            });
        }
        found
    }
}
