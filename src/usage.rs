use super::*;
use std::{
    io::{BufRead, BufReader, Read, Write},
    os::windows::process::CommandExt,
    process::{Command, Stdio},
};

const INTERVAL: Duration = Duration::from_secs(300);
pub const WIDTH: f32 = 364.;
const SETUP: &str = "Install Codex CLI, sign in with ChatGPT, then select Refresh.";
const UNAVAILABLE: &str = "No allowance reported. Check your Codex sign-in and connection.";
const SIGN_IN: &str = "Codex could not read your limits. Check your ChatGPT sign-in.";

#[derive(Default)]
pub struct Usage {
    pub open: bool,
    login: Option<Receiver<bool>>,
    pending: Option<Receiver<Result<Report, &'static str>>>,
    checked: Option<Instant>,
    report: Option<Result<Report, &'static str>>,
}

struct Report {
    remaining: Option<u8>,
    details: String,
    periods: Vec<Period>,
    credits: Option<String>,
}

struct Period {
    label: String,
    left: u8,
    reset: Option<String>,
}

fn parse(data: &Value) -> Option<Report> {
    let limits = &data["rateLimits"];
    let mut lines = Vec::new();
    let mut periods = Vec::new();
    let mut first = None;
    for key in ["primary", "secondary"] {
        let window = &limits[key];
        let Some(used) = window["usedPercent"].as_u64().filter(|p| *p <= 100) else {
            continue;
        };
        let left = 100 - used as u8;
        first.get_or_insert(left);
        let period = match window["windowDurationMins"].as_u64() {
            Some(n) if n > 0 && n % 1440 == 0 => format!("{}d", n / 1440),
            Some(n) if n > 0 && n % 60 == 0 => format!("{}h", n / 60),
            Some(n) if n > 0 => format!("{n}m"),
            _ => key.to_owned(),
        };
        let mut text = format!("{period}: {left}% left");
        let mut reset = None;
        if let Some(time) = window["resetsAt"].as_i64().filter(|t| *t > 0) {
            let seconds = if time > 100_000_000_000 {
                time / 1000
            } else {
                time
            };
            if let Some(t) = chrono::DateTime::from_timestamp(seconds, 0) {
                let when = t.with_timezone(&Local).format("%d %b, %H:%M").to_string();
                text.push_str(&format!(" (resets {when})"));
                reset = Some(when);
            }
        }
        lines.push(text);
        periods.push(Period {
            label: match period.as_str() {
                "5h" => "5-hour limit".into(),
                "7d" => "Weekly limit".into(),
                "primary" => "Primary limit".into(),
                "secondary" => "Secondary limit".into(),
                _ => format!("{period} limit"),
            },
            left,
            reset,
        });
    }
    let credits = limits["credits"]["balance"]
        .as_str()
        .filter(|s| s.parse::<f64>().is_ok_and(|v| v.is_finite()))
        .map(str::to_owned);
    if let Some(balance) = &credits {
        lines.push(format!("Credits: {balance}"));
    }
    (!lines.is_empty()).then(|| Report {
        remaining: first,
        details: lines.join("   "),
        periods,
        credits,
    })
}

fn executable() -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let standalone = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join("Programs/OpenAI/Codex/bin/codex.exe"));
    let bundled = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.join("tools/codex.exe")));
    std::env::split_paths(&path)
        .filter(|p| p.is_absolute())
        .flat_map(|dir| {
            let npm = dir.join("node_modules/@openai");
            let vendor = "codex-win32-x64/vendor/x86_64-pc-windows-msvc";
            let nested = npm.join("codex/node_modules/@openai").join(vendor);
            [
                dir.join("codex.exe"),
                npm.join(vendor).join("bin/codex.exe"),
                nested.join("bin/codex.exe"),
                nested.join("codex/codex.exe"),
            ]
        })
        .chain(standalone)
        .chain(bundled)
        .find(|p| p.is_file())
}

fn exchange(mut input: impl Write, output: impl Read) -> Option<Result<Report, &'static str>> {
    writeln!(input, "{}", json!({"method":"initialize","id":1,"params":{"clientInfo":{"name":"ravenotch","title":"Ravenotch","version":env!("CARGO_PKG_VERSION")}}})).ok()?;
    input.flush().ok()?;
    let mut initialized = false;
    for line in BufReader::new(output.take(2_000_000)).lines() {
        let reply: Value = serde_json::from_str(&line.ok()?).ok()?;
        match reply["id"].as_u64() {
            Some(1) if !initialized && reply["result"].is_object() => {
                initialized = true;
                writeln!(input, "{}", json!({"method":"initialized","params":{}})).ok()?;
                writeln!(
                    input,
                    "{}",
                    json!({"method":"account/rateLimits/read","id":2,"params":{}})
                )
                .ok()?;
                input.flush().ok()?;
            }
            Some(2) if initialized && reply["error"].is_object() => return Some(Err(SIGN_IN)),
            Some(2) if initialized => return Some(parse(&reply["result"]).ok_or(UNAVAILABLE)),
            Some(1) => return None,
            _ => {}
        }
    }
    None
}

fn fetch() -> Result<Report, &'static str> {
    let mut child = Command::new(executable().ok_or(SETUP)?)
        .arg("app-server")
        .current_dir(std::env::temp_dir())
        .creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| SETUP)?;
    let (tx, rx) = channel();
    let stdin = child.stdin.take();
    let stdout = child.stdout.take();
    std::thread::spawn(move || {
        let _ = tx.send(stdin.zip(stdout).and_then(|(i, o)| exchange(i, o)));
    });
    let result = rx.recv_timeout(Duration::from_secs(15));
    let _ = child.kill();
    let _ = child.wait();
    result.ok().flatten().unwrap_or(Err(UNAVAILABLE))
}

impl Usage {
    pub fn checking(&self) -> bool {
        self.pending.is_some() || self.login.is_some()
    }

    pub fn sign_in(&mut self) {
        let Some(exe) = executable() else {
            native::launch("https://developers.openai.com/codex/cli/");
            return;
        };
        match Command::new(exe)
            .arg("login")
            .current_dir(std::env::temp_dir())
            .creation_flags(windows_sys::Win32::System::Threading::CREATE_NEW_CONSOLE)
            .spawn()
        {
            Ok(mut login) => {
                self.report = None;
                let (tx, rx) = channel();
                self.login = Some(rx);
                std::thread::spawn(move || {
                    let _ = tx.send(login.wait().is_ok_and(|s| s.success()));
                });
            }
            Err(_) => self.report = Some(Err(SETUP)),
        }
    }
    pub fn update(&mut self, ctx: &Context, enabled: bool) {
        if !enabled {
            *self = Self::default();
            return;
        }
        if let Some(rx) = &self.login {
            match rx.try_recv() {
                Ok(true) => self.checked = None,
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_secs(1));
                    return;
                }
                _ => {
                    self.checked = Some(Instant::now());
                    self.report = Some(Err(SIGN_IN));
                }
            }
            self.login = None;
        }
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok(result) => self.report = Some(result),
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_secs(1));
                    return;
                }
                Err(_) => self.report = Some(Err(UNAVAILABLE)),
            }
            self.pending = None;
            self.checked = Some(Instant::now());
        }
        if let Some(wait) = self.checked.and_then(|t| INTERVAL.checked_sub(t.elapsed())) {
            ctx.request_repaint_after(wait);
            return;
        }
        let (tx, rx) = channel();
        self.pending = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(fetch());
            ctx.request_repaint();
        });
    }

    pub fn details(&self) -> &str {
        if self.login.is_some() {
            return "Finish signing in through Codex.";
        }
        match &self.report {
            Some(Ok(report)) => &report.details,
            Some(Err(message)) => message,
            None => "Checking ChatGPT allowance…",
        }
    }

    pub fn dismiss_on_exit(&mut self, ctx: &Context, other: bool, notification: bool) {
        if !self.open {
            return;
        }
        if other || (!notification && ctx.input(|i| i.key_pressed(Key::Escape))) {
            self.open = false;
        }
    }
    pub fn height(&self) -> Option<f32> {
        self.open.then(|| match &self.report {
            Some(Ok(r)) => {
                54. + r.periods.len() as f32 * 48. + if r.credits.is_some() { 26. } else { 0. }
            }
            _ => 104.,
        })
    }
    pub fn island(&mut self, ui: &mut Ui, t: f32) {
        let fade = surface::island_opacity(t);
        let bounds = ui.max_rect();
        let inset = (bounds.width() - 440.).max(0.) * 0.5 + 24.;
        let rect = Rect::from_min_max(
            bounds.min + vec2(inset, 8. - 10. * (1. - fade)),
            bounds.max - vec2(inset, 0.),
        );
        let mut content = ui.new_child(UiBuilder::new().id_salt("usage-details").max_rect(rect));
        let ui = &mut content;
        ui.set_clip_rect(rect);
        ui.set_opacity(fade);
        ui.spacing_mut().item_spacing.y = 2.;
        widgets::row(ui, 30., |ui| {
            ui.label(strong("Codex usage", 15., TEXT));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::fired(&widgets::icon_button(
                    ui,
                    icons::Icon::Close,
                    "Close usage",
                    28.,
                )) {
                    self.open = false;
                    ui.ctx().request_repaint();
                }
                if self.checking() {
                    widgets::icon_button(ui, icons::Icon::Clock, "Refreshing usage", 28.);
                } else if widgets::fired(&widgets::icon_button(
                    ui,
                    icons::Icon::Reset,
                    "Refresh usage",
                    28.,
                )) {
                    self.checked = None;
                    ui.ctx().request_repaint();
                }
            });
        });
        let Some(Ok(report)) = &self.report else {
            ui.label(plain(self.details(), 13., TEXT_2));
            return;
        };
        for period in &report.periods {
            let (row, _) = ui.allocate_exact_size(vec2(rect.width(), 46.), Sense::hover());
            let p = ui.painter();
            let left = period.left;
            let ink = level_color(left);
            p.text(
                row.min + vec2(0., 7.),
                Align2::LEFT_TOP,
                &period.label,
                semi(13.),
                TEXT,
            );
            if let Some(time) = &period.reset {
                p.text(
                    row.min + vec2(94., 7.),
                    Align2::LEFT_TOP,
                    format!("Resets {time}"),
                    regular(12.),
                    TEXT_2,
                );
            }
            p.text(
                row.right_top() + vec2(0., 7.),
                Align2::RIGHT_TOP,
                format!("{left}% left"),
                semi(13.),
                ink,
            );
            let bar = Rect::from_min_size(row.min + vec2(0., 31.), vec2(row.width(), 5.));
            p.rect_filled(bar, 3, CARD_HI);
            if left > 0 {
                p.rect_filled(
                    Rect::from_min_size(bar.min, vec2(bar.width() * left as f32 / 100., 5.)),
                    3,
                    ink,
                );
            }
        }
        if let Some(balance) = &report.credits {
            ui.add(Label::new(plain(format!("Credits: {balance}"), 13., TEXT_2)).truncate());
        }
    }

    pub fn draw(&mut self, ui: &mut Ui, rect: Rect) {
        let response = ui
            .interact(rect, Id::new("usage"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        let remaining = self
            .report
            .as_ref()
            .and_then(|r| r.as_ref().ok())
            .and_then(|r| r.remaining);
        response.widget_info(|| {
            WidgetInfo::labeled(
                WidgetType::Button,
                true,
                format!("Codex usage. {}", self.details()),
            )
        });
        let p = ui.painter();
        let center = rect.center();
        let hover = tween(
            ui.ctx(),
            response.id.with("hover"),
            response.hovered() || response.has_focus(),
            0.14,
        );
        let press = tween(
            ui.ctx(),
            response.id.with("press"),
            response.is_pointer_button_down_on(),
            0.08,
        );
        let radius = rect.height() * 0.5 - 2.7 + hover * 0.4 - press * 0.9;
        let weight = 2.1 + hover * 0.45;
        let point = |fraction: f32| {
            let (sin, cos) = (fraction * std::f32::consts::TAU).sin_cos();
            center + vec2(sin, -cos) * radius
        };
        let arc = |start: f32, end: f32, color: Color32| {
            let steps = ((end - start) * 72.).ceil().max(1.) as usize;
            let path = (0..=steps)
                .map(|i| point(start + (end - start) * i as f32 / steps as f32))
                .collect();
            p.add(Shape::line(path, Stroke::new(weight, color)));
        };
        p.circle_filled(center, radius, widgets::mix(Color32::BLACK, FIELD, hover));
        let level = spring::track(
            ui.ctx(),
            response.id.with("level"),
            remaining.unwrap_or(0) as f32 / 100.,
        )
        .clamp(0., 1.);
        if let Some(n) = remaining {
            let ink = level_color(n);
            arc(
                0.,
                1.,
                if n == 0 {
                    widgets::mix(FIELD, ink, 0.6)
                } else {
                    CARD_HI
                },
            );
            if level > 0. {
                arc(0., level, ink);
                p.circle_filled(point(0.), weight * 0.5, ink);
                if level < 0.995 {
                    p.circle_filled(point(level), 1.7, ink);
                    p.circle_filled(point(level), 0.9, TEXT);
                }
            }
            let font = semi(if n == 100 { 10. } else { 12. });
            let digits = p.layout_no_wrap(n.to_string(), font, TEXT);
            let percent = p.layout_no_wrap("%".into(), semi(8.), if n == 0 { ink } else { TEXT_2 });
            let left = center.x - (digits.size().x + percent.size().x) * 0.5;
            let top = center.y - digits.size().y * 0.5;
            p.galley(
                pos2(
                    left + digits.size().x,
                    center.y - percent.size().y * 0.5 + 1.,
                ),
                percent,
                TEXT,
            );
            p.galley(pos2(left, top), digits, TEXT);
        } else {
            for i in 0..12 {
                let start = i as f32 / 12.;
                arc(
                    start + 0.013,
                    start + 0.07,
                    if self.checking() && i < 3 {
                        ACCENT_TEXT
                    } else {
                        GRAY
                    },
                );
            }
            p.text(
                center,
                Align2::CENTER_CENTER,
                if self.checking() { "…" } else { "N/A" },
                semi(10.),
                TEXT,
            );
        }
        if response.has_focus() {
            p.circle_stroke(center, radius + 1.8, Stroke::new(1_f32, TEXT));
        }
        if widgets::fired(&response) {
            self.open = !self.open;
            if self.open {
                ui.ctx().send_viewport_cmd(ViewportCommand::Focus);
            }
            ui.ctx().request_repaint();
        }
    }
}

fn level_color(n: u8) -> Color32 {
    match n {
        0..=10 => Color32::from_rgb(255, 99, 91),
        11..=25 => Color32::from_rgb(255, 184, 62),
        _ => Color32::from_rgb(68, 229, 181),
    }
}

#[test]
fn island_uses_only_reported_periods() {
    let r=parse(&json!({"rateLimits":{"primary":{"usedPercent":100,"windowDurationMins":300},"secondary":{"usedPercent":20,"windowDurationMins":10080,"resetsAt":1800000000}}})).unwrap();
    assert_eq!(r.periods[0].label, "5-hour limit");
    assert_eq!(r.periods[0].left, 0);
    assert!(r.periods[0].reset.is_none());
    assert_eq!(r.periods[1].label, "Weekly limit");
    assert!(r.periods[1].reset.is_some());
    assert!(r.credits.is_none());
}

#[test]
#[ignore = "requires a signed-in ChatGPT account and network access"]
fn signed_in_protocol() {
    assert!(fetch().is_ok_and(|report| report.remaining.is_some()));
}

#[test]
#[ignore = "requires Codex CLI and an isolated signed-out CODEX_HOME"]
fn signed_out_protocol() {
    if std::env::var_os("CODEX_HOME").is_some() {
        assert_eq!(fetch().err(), Some(SIGN_IN));
    }
}

impl App {
    pub fn usage_rect(&self, width: f32, scale: f32) -> Option<Rect> {
        if self.state["chatgptUsage"] != true || self.opacity > 0.01 || self.shape.y <= 0. {
            return None;
        }
        let diameter = self.shape.y / scale;
        let radius = diameter * 0.5;
        let inset = surface::shoulder(self.shape.y, scale) / scale;
        let offset = self.shape.x / scale * 0.5 - inset + 3. + radius;
        if offset + radius > width * 0.5 {
            return None;
        }
        let side = if self.state["usageLeft"] == true {
            -1.
        } else {
            1.
        };
        Some(Rect::from_center_size(
            pos2(width * 0.5 + side * offset, radius),
            Vec2::splat(diameter),
        ))
    }
}

#[test]
fn reads_only_reported_limits() {
    let mut input = Vec::new();
    let replies = b"{\"id\":1,\"result\":{}}\n{\"id\":2,\"result\":{\"rateLimits\":{\"primary\":{\"usedPercent\":38,\"windowDurationMins\":300},\"secondary\":{\"usedPercent\":100},\"credits\":{\"balance\":\"7\"}}}}\n";
    let report = exchange(&mut input, &replies[..]).unwrap().unwrap();
    assert_eq!(report.remaining, Some(62));
    assert!(report.details.contains("5h: 62% left"));
    assert!(report.details.contains("0% left"));
    assert!(report.details.contains("Credits: 7"));
    assert!(String::from_utf8(input)
        .unwrap()
        .contains("account/rateLimits/read"));
    assert!(parse(&json!({"rateLimits":{"primary":{"usedPercent":101}}})).is_none());
    assert!(parse(&Value::Null).is_none());
    let credit = parse(&json!({"rateLimits":{"credits":{"balance":"3.25"}}})).unwrap();
    assert_eq!(credit.remaining, None);
    assert_eq!(credit.details, "Credits: 3.25");
}
