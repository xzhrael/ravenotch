use super::*;
use std::collections::VecDeque;
use windows::{
    core::{h, Result as WinResult},
    Foundation::TypedEventHandler,
    Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED},
    UI::Notifications::{
        Management::{
            UserNotificationListener as Listener, UserNotificationListenerAccessStatus as Access,
        },
        NotificationKinds, UserNotification, UserNotificationChangedEventArgs,
    },
};

mod reply;
const HISTORY_LIMIT: usize = 20;

#[derive(Clone, Copy, PartialEq)]
struct Policy {
    duration: Duration,
    history: usize,
    banners: bool,
    details: bool,
    replies: bool,
}
impl Default for Policy {
    fn default() -> Self {
        Self {
            duration: Duration::from_secs(10),
            history: HISTORY_LIMIT,
            banners: true,
            details: true,
            replies: true,
        }
    }
}
impl Policy {
    fn filter(self, m: &mut Message) {
        if !self.details {
            m.title = "New notification".into();
            m.body = String::new();
        }
        m.reply &= self.replies && self.details;
    }
}

#[derive(Default)]
pub struct Inbox {
    policy: Policy,
    worker: Option<Worker>,
    pending: VecDeque<Message>,
    history: VecDeque<Message>,
    current: Option<Banner>,
    pub error: Option<&'static str>,
}

#[derive(Default, Clone)]
struct Message {
    id: (u32, i64),
    app: String,
    title: String,
    body: String,
    reply: bool,
}

struct Banner {
    message: Message,
    until: Instant,
    draft: String,
    sending: bool,
    failed: bool,
    composing: bool,
    checking: bool,
    copied: bool,
    pointer_up: Option<Pos2>,
}

impl Banner {
    fn can_compose(&self, policy: Policy) -> bool {
        policy.replies
            && policy.details
            && !self.composing
            && (self.message.reply || self.message.id != (0, 0))
    }
    fn copy_only(&self) -> bool {
        !self.message.reply || self.failed
    }
}

enum Command {
    Refresh,
    Check(Message),
    Send((u32, i64), String),
    Stop,
}

enum Update {
    History(VecDeque<Message>),
    Incoming(Message),
    Checked((u32, i64), bool),
    Sent((u32, i64), bool),
    Unavailable,
}

struct Worker {
    tx: Sender<Command>,
    rx: Receiver<Update>,
}

impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.tx.send(Command::Stop);
    }
}

fn read(n: &UserNotification, id: (u32, i64)) -> WinResult<Message> {
    let visual = n.Notification()?.Visual()?;
    let binding = visual
        .GetBinding(h!("ToastGeneric"))
        .or_else(|_| visual.Bindings()?.GetAt(0))?;
    let mut lines = binding
        .GetTextElements()?
        .into_iter()
        .filter_map(|v| v.Text().ok())
        .map(|v| {
            v.to_string()
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        })
        .filter(|v| !v.is_empty());
    let info = n.AppInfo();
    let app_id = info
        .as_ref()
        .ok()
        .and_then(|a| a.AppUserModelId().ok())
        .unwrap_or_default();
    let app = if app_id
        .to_string()
        .eq_ignore_ascii_case("me.paolino.zapfast")
    {
        "ZapFast".to_owned()
    } else {
        info.and_then(|a| a.DisplayInfo()?.DisplayName())
            .ok()
            .map(|name| name.to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Windows".into())
    };
    Ok(Message {
        id,
        app,
        title: lines.next().unwrap_or_default(),
        body: lines.collect::<Vec<_>>().join(" "),
        reply: false,
    })
}

fn snapshot(listener: &Listener) -> WinResult<Vec<((u32, i64), UserNotification)>> {
    let mut items = Vec::new();
    for n in listener
        .GetNotificationsAsync(NotificationKinds::Toast)?
        .join()?
    {
        if let (Ok(id), Ok(time)) = (n.Id(), n.CreationTime()) {
            items.push(((id, time.UniversalTime), n));
        }
    }
    items.sort_by_key(|((_, time), _)| *time);
    Ok(items)
}

fn listen(tx: Sender<Command>, rx: Receiver<Command>, post: impl Fn(Update)) -> WinResult<()> {
    let listener = Listener::Current()?;
    if listener.GetAccessStatus()? != Access::Allowed {
        post(Update::Unavailable);
        return Ok(());
    }
    let initial = snapshot(&listener)?;
    let mut seen: Vec<_> = initial.iter().map(|v| v.0).collect();
    post(Update::History(
        initial
            .into_iter()
            .rev()
            .filter_map(|(id, n)| read(&n, id).ok())
            .filter(|m| !m.title.is_empty())
            .take(HISTORY_LIMIT)
            .collect(),
    ));
    let handler =
        TypedEventHandler::<Listener, UserNotificationChangedEventArgs>::new(move |_, _| {
            let _ = tx.send(Command::Refresh);
            Ok(())
        });
    let token = listener.NotificationChanged(&handler).ok();
    // Keep a slow reconciliation scan when Windows delivers changes directly.
    let interval = if token.is_some() {
        Duration::from_secs(15)
    } else {
        Duration::from_millis(900)
    };
    let mut targets = VecDeque::new();
    loop {
        match rx.recv_timeout(interval) {
            Ok(Command::Stop) | Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            Ok(Command::Check(message)) => {
                let id = message.id;
                let target = reply::find(&message);
                let available = target.is_some();
                if let Some(target) = target {
                    targets.retain(|(key, _)| *key != id);
                    targets.push_front((id, target));
                    targets.truncate(6);
                }
                post(Update::Checked(id, available));
            }
            Ok(Command::Send(id, text)) => {
                let result = targets
                    .iter()
                    .position(|(key, _)| *key == id)
                    .and_then(|i| targets.remove(i))
                    .is_some_and(|(_, target): (_, reply::Target)| {
                        listener
                            .GetNotification(id.0)
                            .and_then(|n| n.CreationTime())
                            .is_ok_and(|time| time.UniversalTime == id.1)
                            && target.send(&text)
                    });
                post(Update::Sent(id, result));
            }
            _ => {
                let Ok(items) = snapshot(&listener) else {
                    post(Update::Unavailable);
                    break;
                };
                let ids: Vec<_> = items.iter().map(|v| v.0).collect();
                targets.retain(|(id, _)| ids.contains(id));
                for (id, n) in items {
                    if seen.contains(&id) {
                        continue;
                    }
                    let Ok(mut message) = read(&n, id) else {
                        continue;
                    };
                    if message.title.is_empty() {
                        continue;
                    }
                    // The shell can publish the event before the banner has a UI Automation tree.
                    if token.is_some() && !message.body.is_empty() {
                        std::thread::sleep(Duration::from_millis(180));
                    }
                    if let Some(target) = reply::find(&message) {
                        message.reply = true;
                        targets.push_front((id, target));
                        targets.truncate(6);
                    }
                    post(Update::Incoming(message));
                }
                seen = ids;
            }
        }
    }
    if let Some(token) = token {
        let _ = listener.RemoveNotificationChanged(token);
    }
    Ok(())
}

impl Worker {
    fn start(ctx: Context) -> Self {
        let (tx, commands) = channel();
        let (updates, rx) = channel();
        let refresh = tx.clone();
        std::thread::spawn(move || {
            let post = |update| {
                let _ = updates.send(update);
                ctx.request_repaint();
            };
            if unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_err() {
                post(Update::Unavailable);
                return;
            }
            if listen(refresh, commands, post).is_err() {
                post(Update::Unavailable);
            }
            unsafe { RoUninitialize() };
        });
        Self { tx, rx }
    }
}

impl Inbox {
    pub fn pointer_up(&mut self, p: Pos2) {
        if let Some(b) = self.current.as_mut().filter(|b| b.can_compose(self.policy)) {
            b.pointer_up = Some(p);
        }
    }
    pub fn configure(&mut self, state: &Value) {
        let policy = Policy {
            duration: Duration::from_secs(
                state["bannerSeconds"].as_u64().unwrap_or(10).clamp(3, 30),
            ),
            history: state["historyLimit"].as_u64().unwrap_or(20).min(20) as usize,
            banners: state["showBanners"] != false,
            details: state["showDetails"] != false,
            replies: state["quickReplies"] != false,
        };
        if self.policy == policy {
            return;
        }
        self.policy = policy;
        self.history.truncate(policy.history);
        for m in &mut self.history {
            policy.filter(m);
        }
        self.pending.retain(|m| policy.banners || m.id == (0, 0));
        if let Some(b) = &mut self.current {
            if (!policy.banners && b.message.id != (0, 0))
                || !policy.details
                || (!policy.replies && b.composing)
            {
                self.current = None;
            } else {
                policy.filter(&mut b.message);
            }
        }
    }
    pub fn clear_history(&mut self) {
        self.history.clear();
    }
    pub fn history_ui(&mut self, ui: &mut Ui) {
        if self.history.is_empty() {
            return;
        }
        ui.add_space(6.);
        widgets::separator(ui, 0.);
        ui.horizontal(|ui| {
            ui.label(strong("Notifications", 14., TEXT));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::fired(&widgets::button(ui, "Clear list", Kind::Plain)) {
                    self.history.clear();
                    self.pending.clear();
                    ui.ctx().request_repaint();
                }
            });
        });
        let mut remove = None;
        for (i, message) in self.history.iter().enumerate() {
            if i > 0 {
                widgets::separator(ui, 0.);
            }
            ui.push_id(message.id, |ui| {
                widgets::row(ui, 47., |ui| {
                    let w = ui.available_width() - 38.;
                    ui.allocate_ui_with_layout(vec2(w, 40.), Layout::top_down(Align::Min), |ui| {
                        ui.set_width(w);
                        ui.spacing_mut().item_spacing.y = 3.;
                        ui.horizontal(|ui| {
                            ui.add(Label::new(strong(&message.app, 12., ACCENT_TEXT)).truncate());
                            ui.add(Label::new(strong(&message.title, 14., TEXT)).truncate());
                        });
                        if !message.body.is_empty() {
                            ui.add(Label::new(plain(&message.body, 13., TEXT_2)).truncate());
                        }
                    });
                    if widgets::fired(&widgets::icon_button(
                        ui,
                        icons::Icon::Close,
                        "Remove from list",
                        28.,
                    )) {
                        remove = Some(i);
                    }
                });
            });
        }
        if let Some(m) = remove.and_then(|i| self.history.remove(i)) {
            self.pending.retain(|p| p.id != m.id);
            ui.ctx().request_repaint();
        }
    }
    pub fn preview(&mut self) {
        self.pending.push_back(Message {
            app: "Ravenotch".into(),
            title: "Notification preview".into(),
            body: "Click to try a reply. It stays on this device.".into(),
            reply: true,
            ..Default::default()
        });
    }

    pub fn dismiss(&mut self, ctx: &Context) {
        if self.current.take().is_some() {
            ctx.request_repaint();
        }
    }

    pub fn height(&self) -> Option<f32> {
        self.current.as_ref().map(|b| {
            let base = if b.message.body.is_empty() { 75. } else { 101. };
            base + if b.composing {
                if b.copy_only() {
                    73.
                } else {
                    47.
                }
            } else {
                0.
            }
        })
    }

    pub fn update(&mut self, ctx: &Context, enabled: bool, open: bool, hidden: bool) {
        if enabled && self.worker.is_none() {
            self.worker = Some(Worker::start(ctx.clone()));
        } else if !enabled && self.worker.is_some() {
            *self = Self::default();
        }
        while let Some(event) = self.worker.as_ref().and_then(|w| w.rx.try_recv().ok()) {
            match event {
                Update::History(mut messages) => {
                    messages.truncate(self.policy.history);
                    for m in &mut messages {
                        self.policy.filter(m);
                    }
                    self.history = messages;
                }
                Update::Unavailable => {
                    self.error = Some("Windows notification access unavailable. Check privacy settings, then toggle again.");
                    self.pending.clear();
                    self.history.clear();
                    self.dismiss(ctx);
                }
                Update::Incoming(mut m) => {
                    self.policy.filter(&mut m);
                    self.history.push_front(m.clone());
                    self.history.truncate(self.policy.history);
                    if !self.policy.banners {
                        continue;
                    }
                    if self.pending.len() >= 5 {
                        self.pending.pop_front();
                    }
                    self.pending.push_back(m);
                }
                Update::Checked(id, available) => {
                    if let Some(b) = self
                        .current
                        .as_mut()
                        .filter(|b| b.message.id == id && b.checking)
                    {
                        b.checking = false;
                        b.message.reply = available;
                    }
                }
                Update::Sent(id, ok) => {
                    if let Some(b) = self.current.as_mut().filter(|b| b.message.id == id) {
                        if ok {
                            self.dismiss(ctx);
                        } else {
                            b.sending = false;
                            b.failed = true;
                        }
                    }
                }
            }
        }
        if hidden {
            self.pending.clear();
            self.dismiss(ctx);
            return;
        }
        if open {
            return;
        }
        let now = Instant::now();
        if let Some(b) = &self.current {
            if (now >= b.until && !b.composing) || ctx.input(|i| i.key_pressed(Key::Escape)) {
                self.dismiss(ctx);
            }
        }
        if self.current.is_none() {
            let Some(mut message) = self.pending.pop_front() else {
                return;
            };
            self.policy.filter(&mut message);
            if !message.reply && message.id == (0, 0) && self.policy.details {
                message.body = "This preview stays on this device.".into();
            }
            self.current = Some(Banner {
                message,
                until: now + self.policy.duration,
                composing: false,
                checking: false,
                copied: false,
                pointer_up: None,
                draft: String::new(),
                sending: false,
                failed: false,
            });
        }
        if let Some(b) = &self.current {
            if b.until > now {
                ctx.request_repaint_after(b.until - now);
            }
        }
    }

    pub fn show(&mut self, ui: &mut Ui, width: f32, height: f32, t: f32) {
        let Some(b) = &mut self.current else { return };
        let fade = surface::island_opacity(t);
        let inset = (width - 440.).max(0.) * 0.5 + 24.;
        let top = ui.max_rect().top();
        let rect = Rect::from_min_max(
            pos2(inset, top + 8. - 10. * (1. - fade)),
            pos2(width - inset, top + height),
        );
        let mut content = ui.new_child(
            UiBuilder::new()
                .id_salt(("notification", b.message.id))
                .max_rect(rect),
        );
        let ui = &mut content;
        ui.set_clip_rect(rect);
        ui.set_opacity(fade);
        ui.spacing_mut().item_spacing.y = 2.;
        let mut close = false;
        ui.horizontal(|ui| {
            let w = ui.available_width() - 40.;
            ui.allocate_ui_with_layout(vec2(w, 28.), Layout::left_to_right(Align::Center), |ui| {
                ui.set_min_width(w);
                ui.add(Label::new(strong(&b.message.app, 12., ACCENT_TEXT)).truncate());
            });
            close = widgets::fired(&widgets::icon_button(
                ui,
                icons::Icon::Close,
                "Dismiss notification",
                28.,
            ));
        });
        ui.add(Label::new(strong(&b.message.title, 16., TEXT)).truncate());
        if !b.message.body.is_empty() {
            ui.add(Label::new(plain(&b.message.body, 14., TEXT_2)).truncate());
        }
        let mut activate = false;
        if b.can_compose(self.policy) {
            let hit = Rect::from_min_max(
                pos2(inset - 10., top),
                pos2(width - inset + 10., top + height),
            );
            let reply = ui
                .interact(
                    Rect::from_min_max(hit.min, pos2(rect.right() - 36., hit.bottom())),
                    ui.id().with("compose"),
                    Sense::click(),
                )
                .on_hover_cursor(CursorIcon::PointingHand);
            reply.widget_info(|| {
                WidgetInfo::labeled(WidgetType::Button, true, "Reply to notification")
            });
            if reply.has_focus() {
                ui.painter().rect_stroke(
                    rect.shrink(2.),
                    10,
                    Stroke::new(1.5_f32, ACCENT),
                    StrokeKind::Inside,
                );
            }
            let in_body =
                |p: Pos2| hit.contains(p) && (p.x < rect.right() - 36. || p.y > rect.top() + 32.);
            let clicked = b.pointer_up.take().is_some_and(in_body)
                || ui.input(|i| {
                    i.pointer.primary_clicked() && i.pointer.interact_pos().is_some_and(in_body)
                });
            if !close && (clicked || widgets::fired(&reply)) {
                b.composing = true;
                if !b.message.reply {
                    b.checking = self
                        .worker
                        .as_ref()
                        .is_some_and(|w| w.tx.send(Command::Check(b.message.clone())).is_ok());
                }
                activate = true;
                ui.ctx().send_viewport_cmd(ViewportCommand::Focus);
                ui.ctx().request_repaint();
            }
        }
        if b.composing {
            ui.add_space(8.);
            let copy_only = b.copy_only();
            ui.horizontal(|ui| {
                let field = widgets::field(
                    ui,
                    "reply",
                    &mut b.draft,
                    if copy_only { "Draft reply" } else { "Reply" },
                    ui.available_width() - 77.,
                    1000,
                );
                if activate {
                    field.request_focus();
                }
                if field.changed() {
                    b.copied = false;
                }
                let enter = !copy_only
                    && !activate
                    && field.lost_focus()
                    && ui.input(|i| i.key_pressed(Key::Enter));
                let ready = !b.draft.trim().is_empty() && !b.sending && !b.checking;
                let send = ui
                    .add_enabled_ui(ready, |ui| {
                        widgets::fired(&widgets::button(
                            ui,
                            if copy_only { "Copy" } else { "Send" },
                            Kind::Primary,
                        ))
                    })
                    .inner;
                if ready && (send || enter) {
                    if copy_only {
                        ui.ctx().copy_text(b.draft.clone());
                        b.copied = true;
                        ui.ctx().request_repaint();
                        return;
                    }
                    if b.message.id == (0, 0) {
                        b.message.title = "Local reply preview".into();
                        b.message.body = std::mem::take(&mut b.draft);
                        b.message.reply = false;
                        b.composing = false;
                        b.until = Instant::now() + self.policy.duration;
                        ui.ctx().request_repaint();
                        return;
                    }
                    b.sending = self.worker.as_ref().is_some_and(|w| {
                        w.tx.send(Command::Send(b.message.id, b.draft.clone()))
                            .is_ok()
                    });
                    b.failed = !b.sending;
                }
            });
            if copy_only {
                ui.label(plain(
                    if b.checking {
                        "Checking for a reply action…"
                    } else if b.copied {
                        "Copied. Paste your reply in the app."
                    } else if b.failed {
                        "Send unconfirmed. Check the chat before pasting."
                    } else {
                        "Direct reply unavailable. Copy and paste into the app."
                    },
                    12.,
                    TEXT_2,
                ));
            }
        }
        if close {
            self.dismiss(ui.ctx());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn click_opens_and_focuses_replies_or_drafts_unless_disabled() {
        for (local, policy, opens) in [
            (true, json!({}), true),
            (false, json!({}), true),
            (false, json!({"quickReplies":false}), false),
            (false, json!({"showDetails":false}), false),
        ] {
            let mut inbox = Inbox::default();
            let ctx = Context::default();
            theme::install(&ctx, false);
            inbox.configure(&policy);
            if local {
                inbox.preview();
            } else {
                inbox.pending.push_back(Message {
                    id: (1, 1),
                    app: "Mail".into(),
                    title: "Test".into(),
                    body: "Example".into(),
                    ..Default::default()
                });
            }
            let pos = pos2(306., 55.);
            for press in [None, Some(true), Some(false), None] {
                let mut raw = RawInput::default();
                raw.events.push(egui::Event::PointerMoved(pos));
                if let Some(pressed) = press {
                    raw.events.push(egui::Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::default(),
                    });
                }
                let _ = ctx.run(raw, |ctx| {
                    inbox.update(ctx, false, false, false);
                    CentralPanel::default()
                        .show(ctx, |ui| inbox.show(ui, 612., inbox.height().unwrap(), 1.));
                });
            }
            let b = inbox.current.as_ref().unwrap();
            assert_eq!(b.composing, opens);
            assert_eq!(ctx.wants_keyboard_input(), opens);
            if opens {
                assert_eq!(b.copy_only(), !local);
            }
        }
    }

    #[test]
    fn privacy_applies_to_existing_history_and_previews() {
        let mut inbox = Inbox::default();
        let ctx = Context::default();
        inbox.preview();
        inbox.history.push_back(inbox.pending[0].clone());
        inbox.configure(&json!({"showDetails":false,"bannerSeconds":5}));
        inbox.update(&ctx, false, false, false);
        let b = inbox.current.unwrap();
        assert!(!b.message.reply && b.message.body.is_empty());
        assert!(b.until <= Instant::now() + Duration::from_secs(5));
        assert_eq!(inbox.history[0].title, "New notification");
    }

    #[test]
    fn usage_resumes_only_after_last_notification() {
        let mut inbox = Inbox::default();
        let ctx = Context::default();
        let mut usage = usage::Usage::default();
        usage.open = true;
        inbox.preview();
        inbox.preview();
        for expected in [101., 101., 104.] {
            inbox.update(&ctx, false, false, false);
            assert_eq!(inbox.height().or_else(|| usage.height()), Some(expected));
            if let Some(b) = inbox.current.as_mut() {
                b.until = Instant::now();
            }
        }
    }

    #[test]
    fn preview_waits_for_collapse_and_expires() {
        let mut inbox = Inbox::default();
        let ctx = Context::default();
        inbox.preview();
        inbox.update(&ctx, false, true, false);
        assert!(inbox.height().is_none());
        inbox.update(&ctx, false, false, false);
        assert_eq!(inbox.height(), Some(101.));
        assert!(
            inbox
                .current
                .as_ref()
                .unwrap()
                .until
                .duration_since(Instant::now())
                > Duration::from_secs(9)
        );
        inbox.current.as_mut().unwrap().until = Instant::now();
        inbox.update(&ctx, false, false, false);
        assert!(inbox.height().is_none());
    }

    #[test]
    #[ignore = "Requires a ZapFast notification in Windows Notification Center"]
    fn zapfast_history() {
        let worker = Worker::start(Context::default());
        let Update::History(items) = worker.rx.recv_timeout(Duration::from_secs(10)).unwrap()
        else {
            panic!("No Windows history");
        };
        assert!(items
            .iter()
            .any(|m| m.app == "ZapFast" && !m.title.is_empty()));
    }

    #[test]
    fn fullscreen_clears_messages() {
        let mut inbox = Inbox::default();
        let ctx = Context::default();
        inbox.preview();
        inbox.update(&ctx, false, false, false);
        inbox.preview();
        inbox.update(&ctx, false, false, true);
        assert!(inbox.current.is_none() && inbox.pending.is_empty());
    }

    #[test]
    fn history_limit_and_muted_previews() {
        let mut inbox = Inbox::default();
        let ctx = Context::default();
        let message = Message {
            id: (1, 1),
            app: "Mail".into(),
            title: "Private".into(),
            body: "Text".into(),
            ..Default::default()
        };
        inbox.history.push_front(message.clone());
        inbox.pending.push_back(message);
        inbox.configure(
            &json!({"historyLimit":0,"showBanners":false,"quickReplies":false,"showDetails":false}),
        );
        assert!(inbox.history.is_empty() && inbox.pending.is_empty());
        inbox.update(&ctx, false, false, false);
        assert!(inbox.current.is_none());
        inbox.preview();
        inbox.update(&ctx, false, false, false);
        let banner = inbox.current.as_ref().unwrap();
        assert!(!banner.message.reply);
        assert_eq!(banner.message.title, "New notification");
        assert!(banner.message.body.is_empty());
    }

    #[test]
    #[ignore = "Requires Windows notification access and a local test toast"]
    fn windows_delivery() {
        let worker = Worker::start(Context::default());
        for _ in 0..5 {
            match worker.rx.recv_timeout(Duration::from_secs(10)).unwrap() {
                Update::Incoming(m) if m.title == "Ravenotch test" => {
                    assert_eq!(m.body, "Preview and reply test");
                    println!("Native reply available: {}", m.reply);
                    return;
                }
                Update::Unavailable => panic!("Notification access unavailable"),
                _ => {}
            }
        }
        panic!("Test toast not received");
    }
}
