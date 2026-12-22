use super::*;
use std::ptr::{null, null_mut};
use windows::Devices::Radios::{Radio, RadioAccessStatus, RadioKind, RadioState};
use windows_sys::{
    core::GUID,
    Win32::{
        Devices::Bluetooth::*, Foundation::LocalFree, NetworkManagement::WiFi::*, System::Power::*,
    },
};

#[derive(Clone)]
enum Action {
    Refresh,
    Switch(bool),
    Wifi(GUID, Option<Vec<u16>>),
    Bluetooth(Box<BLUETOOTH_DEVICE_INFO>),
    Plan(GUID),
    Open(&'static str),
}
pub struct Entry {
    name: String,
    detail: String,
    button: &'static str,
    action: Action,
}
#[derive(Default)]
pub struct Panel {
    pub active: Option<usize>,
    generation: u64,
    entries: Vec<Entry>,
    busy: bool,
    error: String,
}
impl Panel {
    pub fn close(&mut self) {
        self.active = None;
        self.generation += 1;
        self.entries.clear();
        self.error.clear();
        self.busy = false;
    }
    pub fn receive(&mut self, id: u64, result: Result<Vec<Entry>, String>) {
        if self.generation != id {
            return;
        }
        self.busy = false;
        match result {
            Ok(list) => self.entries = list,
            Err(e) => self.error = e,
        }
    }
}
fn wide_text(buffer: &[u16]) -> String {
    String::from_utf16_lossy(&buffer[..buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len())])
}
fn check(code: u32) -> Result<(), String> {
    if code == 0 {
        Ok(())
    } else {
        Err(std::io::Error::from_raw_os_error(code as i32).to_string())
    }
}
fn wifi(request: Option<(GUID, Option<Vec<u16>>)>) -> Result<Vec<Entry>, String> {
    unsafe {
        let mut handle = null_mut();
        let mut version = 0;
        check(WlanOpenHandle(2, null(), &mut version, &mut handle))?;
        let result = (|| {
            if let Some((adapter, profile)) = request {
                if let Some(profile) = profile {
                    let params = WLAN_CONNECTION_PARAMETERS {
                        wlanConnectionMode: wlan_connection_mode_profile,
                        strProfile: profile.as_ptr(),
                        dot11BssType: dot11_BSS_type_any,
                        ..Default::default()
                    };
                    check(WlanConnect(handle, &adapter, &params, null()))?;
                } else {
                    check(WlanDisconnect(handle, &adapter, null()))?;
                }
                std::thread::sleep(Duration::from_millis(1300));
            }
            let mut adapters = null_mut();
            check(WlanEnumInterfaces(handle, null(), &mut adapters))?;
            let mut entries = Vec::new();
            let mut failure = 0;
            // Both lists are variable-length arrays owned by wlanapi.
            for i in 0..(*adapters).dwNumberOfItems as usize {
                let adapter = (*(*adapters).InterfaceInfo.as_ptr().add(i)).InterfaceGuid;
                let mut list = null_mut();
                let code = WlanGetAvailableNetworkList(handle, &adapter, 0, null(), &mut list);
                if code != 0 {
                    failure = code;
                    continue;
                }
                for j in 0..(*list).dwNumberOfItems as usize {
                    let network = &*(*list).Network.as_ptr().add(j);
                    let ssid = &network.dot11Ssid;
                    if ssid.uSSIDLength == 0 {
                        continue;
                    }
                    let name = String::from_utf8_lossy(
                        &ssid.ucSSID[..(ssid.uSSIDLength as usize).min(32)],
                    )
                    .into_owned();
                    let connected = network.dwFlags & WLAN_AVAILABLE_NETWORK_CONNECTED != 0;
                    let saved = network.dwFlags & WLAN_AVAILABLE_NETWORK_HAS_PROFILE != 0;
                    let (detail, button, action) = if connected {
                        ("Connected", "Disconnect", Action::Wifi(adapter, None))
                    } else if saved && network.bNetworkConnectable != 0 {
                        (
                            "Saved",
                            "Connect",
                            Action::Wifi(adapter, Some(network.strProfileName.to_vec())),
                        )
                    } else {
                        (
                            if network.bSecurityEnabled != 0 {
                                "Secured"
                            } else {
                                "Open"
                            },
                            "Set up",
                            Action::Open("ms-availablenetworks:"),
                        )
                    };
                    entries.push(Entry {
                        name,
                        detail: format!("{}%  ·  {detail}", network.wlanSignalQuality),
                        button,
                        action,
                    });
                }
                WlanFreeMemory(list.cast());
            }
            WlanFreeMemory(adapters.cast());
            if entries.is_empty() && failure != 0 {
                if failure == 5 {
                    return Err(
                        "Windows denied Wi-Fi access. Check Location permissions in Settings."
                            .into(),
                    );
                }
                check(failure)?;
            }
            entries.sort_by_key(|e| e.button != "Disconnect");
            Ok(entries)
        })();
        WlanCloseHandle(handle, null());
        result
    }
}
fn bluetooth(pair: Option<Box<BLUETOOTH_DEVICE_INFO>>) -> Result<Vec<Entry>, String> {
    unsafe {
        if let Some(mut info) = pair {
            check(BluetoothAuthenticateDeviceEx(
                null_mut(),
                null_mut(),
                &mut *info,
                null(),
                MITMProtectionRequiredBonding,
            ))?;
        }
        let params = BLUETOOTH_DEVICE_SEARCH_PARAMS {
            dwSize: size_of::<BLUETOOTH_DEVICE_SEARCH_PARAMS>() as u32,
            fReturnAuthenticated: 1,
            fReturnRemembered: 1,
            fReturnUnknown: 1,
            fReturnConnected: 1,
            fIssueInquiry: 1,
            cTimeoutMultiplier: 3,
            hRadio: null_mut(),
        };
        let mut info = BLUETOOTH_DEVICE_INFO {
            dwSize: size_of::<BLUETOOTH_DEVICE_INFO>() as u32,
            ..Default::default()
        };
        let search = BluetoothFindFirstDevice(&params, &mut info);
        let mut entries = Vec::new();
        if !search.is_null() {
            loop {
                let name = wide_text(&info.szName);
                let paired =
                    info.fAuthenticated != 0 || info.fRemembered != 0 || info.fConnected != 0;
                if !name.is_empty() {
                    let (detail, button, action) = if paired {
                        (
                            if info.fConnected != 0 {
                                "Connected"
                            } else {
                                "Paired"
                            },
                            "Manage",
                            Action::Open("ms-settings:bluetooth"),
                        )
                    } else {
                        ("Nearby", "Pair", Action::Bluetooth(Box::new(info)))
                    };
                    entries.push(Entry {
                        name,
                        detail: detail.into(),
                        button,
                        action,
                    });
                }
                if BluetoothFindNextDevice(search, &mut info) == 0 {
                    break;
                }
            }
            BluetoothFindDeviceClose(search);
        }
        Ok(entries)
    }
}
fn plans(change: Option<GUID>) -> Result<Vec<Entry>, String> {
    unsafe {
        if let Some(plan) = change {
            check(PowerSetActiveScheme(null_mut(), &plan))?;
        }
        let mut active = null_mut();
        check(PowerGetActiveScheme(null_mut(), &mut active))?;
        let current = *active;
        LocalFree(active.cast());
        let mut plans = Vec::new();
        for i in 0..128 {
            let mut id = GUID::from_u128(0);
            let mut size = size_of::<GUID>() as u32;
            let status = PowerEnumerate(
                null_mut(),
                null(),
                null(),
                ACCESS_SCHEME,
                i,
                (&mut id as *mut GUID).cast(),
                &mut size,
            );
            if status == 259 {
                break;
            }
            check(status)?;
            let mut label = [0u16; 512];
            let mut size = 1024;
            check(PowerReadFriendlyName(
                null_mut(),
                &id,
                null(),
                null(),
                label.as_mut_ptr().cast(),
                &mut size,
            ))?;
            let selected = current.data1 == id.data1
                && current.data2 == id.data2
                && current.data3 == id.data3
                && current.data4 == id.data4;
            plans.push(Entry {
                name: wide_text(&label),
                detail: if selected { "Active" } else { "" }.into(),
                button: if selected { "" } else { "Use plan" },
                action: Action::Plan(id),
            });
        }
        Ok(plans)
    }
}
fn switch(k: usize, on: bool) -> Result<(), String> {
    let radios = Radio::GetRadiosAsync()
        .and_then(|r| r.join())
        .map_err(|e| e.to_string())?;
    let kind = if k == 0 {
        RadioKind::WiFi
    } else {
        RadioKind::Bluetooth
    };
    for radio in radios {
        if radio.Kind().ok() == Some(kind) {
            let status = radio
                .SetStateAsync(if on { RadioState::On } else { RadioState::Off })
                .and_then(|r| r.join())
                .map_err(|e| e.to_string())?;
            return if status == RadioAccessStatus::Allowed {
                Ok(())
            } else {
                Err("Windows blocked the radio change.".into())
            };
        }
    }
    Err("Radio not found.".into())
}
impl App {
    pub fn expand_device(&mut self, ui: &Ui, k: usize) {
        let close = self.devices.active == Some(k);
        self.devices.close();
        if !close {
            self.devices.active = Some(k);
            self.device_request(ui, k, Action::Refresh);
        }
        ui.ctx().request_repaint();
    }
    fn device_request(&mut self, ui: &Ui, k: usize, action: Action) {
        if let Action::Open(url) = action {
            native::launch(url);
            return;
        }
        let access = matches!(action, Action::Switch(_)).then(Radio::RequestAccessAsync);
        self.devices.busy = true;
        self.devices.error.clear();
        self.devices.generation += 1;
        let id = self.devices.generation;
        let tx = self.tx.clone();
        let ctx = ui.ctx().clone();
        std::thread::spawn(move || {
            use windows::Win32::System::WinRT::*;
            let _ = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
            let result = (|| {
                if let Some(op) = access {
                    if op.and_then(|r| r.join()).ok() != Some(RadioAccessStatus::Allowed) {
                        return Err("Windows denied radio control. Use Windows Settings.".into());
                    }
                }
                if let Action::Switch(on) = action {
                    switch(k, on)?;
                    std::thread::sleep(Duration::from_millis(500));
                }
                if k < 2 {
                    let radios = media::radios();
                    let off = radios[k] == "Off";
                    let _ = tx.send(Event::Radios(radios));
                    ctx.request_repaint();
                    if off {
                        return Ok(Vec::new());
                    }
                }
                match action {
                    Action::Wifi(id, p) => wifi(Some((id, p))),
                    Action::Bluetooth(info) => bluetooth(Some(info)),
                    Action::Plan(id) => plans(Some(id)),
                    _ if k == 0 => wifi(None),
                    _ if k == 1 => bluetooth(None),
                    _ => plans(None),
                }
            })();
            let _ = tx.send(Event::Devices(id, result));
            ctx.request_repaint();
        });
    }
    pub fn device_detail(&mut self, ui: &mut Ui, k: usize) {
        let mut request = None;
        widgets::card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(strong(["Wi-Fi", "Bluetooth", "Power plans"][k], 16., TEXT));
                if k < 2 {
                    let mut on = self.radios[k] == "On";
                    let ready = matches!(self.radios[k].as_str(), "On" | "Off");
                    if ui
                        .add_enabled_ui(ready && !self.devices.busy, |ui| {
                            widgets::toggle(ui, &mut on, ["Wi-Fi", "Bluetooth"][k])
                        })
                        .inner
                        .changed()
                    {
                        request = Some(Action::Switch(on));
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if widgets::fired(&widgets::button(ui, "Done", Kind::Plain)) {
                        self.devices.close();
                        return;
                    }
                    if widgets::fired(&widgets::button(ui, "Windows Settings", Kind::Plain)) {
                        native::launch(
                            [
                                "ms-settings:network-wifi",
                                "ms-settings:bluetooth",
                                "ms-settings:powersleep",
                            ][k],
                        );
                    }
                    if !self.devices.busy
                        && widgets::fired(&widgets::icon_button(ui, Icon::Reset, "Refresh", 28.))
                    {
                        request = Some(Action::Refresh);
                    }
                });
            });
            if self.devices.busy {
                widgets::loading(
                    ui,
                    ["Checking networks…", "Checking devices…", "Reading plans…"][k],
                );
            } else if !self.devices.error.is_empty() {
                theme::notice_plain(ui, &self.devices.error);
            } else if self.devices.entries.is_empty() {
                let text = if k < 2 && self.radios[k] == "Off" {
                    "Turn it on to see available connections."
                } else {
                    ["No networks found.","No classic Bluetooth devices found. Use Windows Settings for Bluetooth LE.","No power plans available."][k]
                };
                ui.label(plain(text, 13., TEXT_2));
            } else {
                ScrollArea::vertical()
                    .scroll_bar_visibility(scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .id_salt(("device-list", k))
                    .max_height(220.)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for e in &self.devices.entries {
                            widgets::separator(ui, 0.);
                            widgets::row(ui, 37., |ui| {
                                let (r, _) = ui.allocate_exact_size(
                                    vec2(ui.available_width() - 250., 24.),
                                    Sense::hover(),
                                );
                                let g = widgets::fitted(
                                    ui.painter(),
                                    &e.name,
                                    regular(14.),
                                    TEXT,
                                    r.width(),
                                );
                                ui.painter().galley(
                                    r.left_center() - vec2(0., g.size().y * 0.5),
                                    g,
                                    TEXT,
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if !e.button.is_empty()
                                        && widgets::fired(&widgets::button(
                                            ui,
                                            e.button,
                                            Kind::Plain,
                                        ))
                                    {
                                        request = Some(e.action.clone());
                                    }
                                    ui.label(plain(e.detail.clone(), 12., TEXT_2));
                                });
                            });
                        }
                    });
            }
        });
        if let Some(a) = request {
            self.device_request(ui, k, a);
        }
    }
}
use crate::icons::Icon;
