use super::*;
use icons::Icon;
use std::os::windows::{ffi::OsStringExt, process::CommandExt};
use windows_sys::Win32::System::{
    Shutdown::LockWorkStation, SystemInformation::GetSystemDirectoryW, Threading::CREATE_NO_WINDOW,
};

pub const HEIGHT: f32 = 96.;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Lock,
    SignOut,
    Restart,
    ShutDown,
}

impl Action {
    fn details(self) -> (Icon, &'static str, &'static str) {
        match self {
            Self::Lock => (Icon::Lock, "Lock", "Lock this PC?"),
            Self::SignOut => (Icon::SignOut, "Sign out", "Sign out of Windows?"),
            Self::Restart => (Icon::Reset, "Restart", "Restart this PC?"),
            Self::ShutDown => (Icon::Power, "Shut down", "Shut down this PC?"),
        }
    }

    fn args(self) -> Option<&'static [&'static str]> {
        match self {
            Self::Lock => None,
            Self::SignOut => Some(&["/l"]),
            Self::Restart => Some(&["/r", "/t", "0"]),
            Self::ShutDown => Some(&["/s", "/t", "0"]),
        }
    }

    fn run(self) -> bool {
        let Some(args) = self.args() else {
            return unsafe { LockWorkStation() != 0 };
        };
        let mut buf = [0u16; 260];
        let len = unsafe { GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as u32) } as usize;
        if len == 0 || len >= buf.len() {
            return false;
        }
        let dir = PathBuf::from(std::ffi::OsString::from_wide(&buf[..len]));
        std::process::Command::new(dir.join("shutdown.exe"))
            .args(args)
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .is_ok_and(|s| s.success())
    }
}

pub enum Menu {
    Closed,
    Choose,
    Confirm(Action, Instant),
    Failed,
}

impl Menu {
    pub fn active(&self) -> bool {
        !matches!(self, Self::Closed)
    }

    pub fn show(&mut self, ui: &mut Ui, progress: f32) {
        let center = ui.max_rect().center();
        ui.set_opacity(surface::island_opacity(progress));
        if progress < 0.98 {
            ui.disable();
        }
        match *self {
            Self::Closed => (),
            Self::Choose => {
                for (i, action) in [
                    Action::Lock,
                    Action::SignOut,
                    Action::Restart,
                    Action::ShutDown,
                ]
                .into_iter()
                .enumerate()
                {
                    let (icon, label, _) = action.details();
                    let c = center + vec2((i as f32 - 1.5) * 88. - 16., 0.);
                    if control(ui, c, vec2(82., 72.), Some(icon), label) {
                        *self = Self::Confirm(action, Instant::now());
                        return;
                    }
                }
                if control(
                    ui,
                    center + vec2(178., 0.),
                    vec2(34., 44.),
                    Some(Icon::Close),
                    "Close power menu",
                ) {
                    *self = Self::Closed;
                }
            }
            Self::Confirm(action, start) => {
                let (_, label, question) = action.details();
                ui.painter().text(
                    center - vec2(0., 26.),
                    Align2::CENTER_CENTER,
                    question,
                    semi(16.),
                    TEXT,
                );
                if control(
                    ui,
                    center + vec2(-61., 15.),
                    vec2(112., 40.),
                    None,
                    "Cancel",
                ) {
                    *self = Self::Choose;
                } else {
                    if let Some(wait) = Duration::from_millis(350).checked_sub(start.elapsed()) {
                        ui.disable();
                        ui.ctx().request_repaint_after(wait);
                    }
                    if control(ui, center + vec2(61., 15.), vec2(112., 40.), None, label)
                        && ui.input(|i| i.focused)
                    {
                        *self = if action.run() {
                            Self::Closed
                        } else {
                            Self::Failed
                        };
                    }
                }
            }
            Self::Failed => {
                ui.painter().text(
                    center - vec2(0., 22.),
                    Align2::CENTER_CENTER,
                    "Windows couldn't complete the action.",
                    semi(14.),
                    TEXT,
                );
                if control(ui, center + vec2(0., 18.), vec2(100., 36.), None, "Close") {
                    *self = Self::Closed;
                }
            }
        }
    }
}

fn control(ui: &Ui, c: Pos2, size: Vec2, icon: Option<Icon>, label: &str) -> bool {
    let rect = Rect::from_center_size(c, size);
    let response = ui
        .interact(rect, ui.id().with((label, icon.is_some())), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), label));
    if response.clicked() {
        ui.ctx().request_repaint();
    }
    let p = ui.painter();
    let down = response.is_pointer_button_down_on();
    let hover = response.hovered();
    if hover || down || icon.is_none() {
        p.rect_filled(
            rect,
            14,
            if down {
                TRACK
            } else if hover {
                CARD_HI
            } else {
                CARD
            },
        );
    }
    if response.has_focus() {
        p.rect_stroke(rect, 14, Stroke::new(2_f32, TEXT), StrokeKind::Inside);
    }
    let mut text = c;
    if let Some(icon) = icon {
        if matches!(icon, Icon::Close) {
            icons::draw(p, icon, c, 15., TEXT);
            return response.clicked();
        }
        icons::draw(
            p,
            icon,
            c - vec2(0., 11.),
            if hover { 25. } else { 23. },
            TEXT,
        );
        text.y += 17.;
    }
    p.text(text, Align2::CENTER_CENTER, label, semi(13.), TEXT);
    response.clicked()
}

#[test]
fn power_actions_never_force_apps_to_close() {
    assert_eq!(Action::Lock.args(), None);
    assert_eq!(Action::SignOut.args().unwrap(), ["/l"]);
    assert_eq!(Action::Restart.args().unwrap(), ["/r", "/t", "0"]);
    assert_eq!(Action::ShutDown.args().unwrap(), ["/s", "/t", "0"]);
}
