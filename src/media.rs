use super::*;
use windows::{
    Foundation::TypedEventHandler,
    Media::Control::*,
    Storage::Streams::DataReader,
    Win32::{
        Media::Audio::*,
        System::{Com::*, WinRT::*},
    },
};
type Session = GlobalSystemMediaTransportControlsSession;
type Manager = GlobalSystemMediaTransportControlsSessionManager;
struct Subscription {
    session: Session,
    playback: Option<i64>,
    metadata: Option<i64>,
}
impl Drop for Subscription {
    fn drop(&mut self) {
        if let Some(token) = self.playback {
            let _ = self.session.RemovePlaybackInfoChanged(token);
        }
        if let Some(token) = self.metadata {
            let _ = self.session.RemoveMediaPropertiesChanged(token);
        }
    }
}

struct Watch {
    tx: std::sync::Weak<Sender<Command>>,
    active: Option<Subscription>,
}
impl Watch {
    fn follow(&mut self, session: &Session) {
        if self
            .active
            .as_ref()
            .is_some_and(|sub| &sub.session == session)
        {
            return;
        }
        let tx = self.tx.clone();
        let refresh = move || {
            if let Some(tx) = tx.upgrade() {
                let _ = tx.send(Command::Refresh);
            }
            Ok(())
        };
        let changed = refresh.clone();
        let playback = session
            .PlaybackInfoChanged(
                &TypedEventHandler::<Session, PlaybackInfoChangedEventArgs>::new(move |_, _| {
                    changed()
                }),
            )
            .ok();
        let metadata = session
            .MediaPropertiesChanged(
                &TypedEventHandler::<Session, MediaPropertiesChangedEventArgs>::new(move |_, _| {
                    refresh()
                }),
            )
            .ok();
        self.active = Some(Subscription {
            session: session.clone(),
            playback,
            metadata,
        });
    }
}
#[derive(Default, PartialEq, Clone)]
pub struct Track {
    pub apps: Vec<String>,
    pub source: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub playing: bool,
    pub position_ms: i64,
    pub duration: i64,
    pub controls: [bool; 4],
    pub error: String,
}
pub enum Command {
    Source(String),
    Previous,
    Next,
    Play,
    Seek(i64),
    Refresh,
}
impl App {
    pub fn playback_icon_state(&self) -> bool {
        self.pending_play
            .filter(|(_, deadline)| Instant::now() < *deadline)
            .map_or(self.track.playing, |(target, _)| target)
    }

    pub fn send_transport(&mut self, ctx: &Context, cmd: Command) {
        let toggling = matches!(cmd, Command::Play);
        if self.player.send(cmd).is_ok() && toggling {
            let timeout = Duration::from_millis(900);
            self.pending_play = Some((!self.playback_icon_state(), Instant::now() + timeout));
            ctx.request_repaint();
            ctx.request_repaint_after(timeout);
        }
    }
}
pub fn radios() -> [String; 2] {
    use windows::Devices::Radios::{Radio, RadioKind, RadioState};
    let mut labels = [String::new(), String::new()];
    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
    }
    if let Ok(list) = Radio::GetRadiosAsync().and_then(|r| r.join()) {
        for radio in list {
            let i = match radio.Kind() {
                Ok(RadioKind::WiFi) => 0,
                Ok(RadioKind::Bluetooth) => 1,
                _ => continue,
            };
            labels[i] = match radio.State() {
                Ok(RadioState::On) => "On",
                Ok(RadioState::Off) => "Off",
                Ok(RadioState::Disabled) => "Disabled",
                _ => "",
            }
            .into();
        }
    }
    labels
}
fn source(s: &Session) -> String {
    s.SourceAppUserModelId().unwrap_or_default().to_string()
}
fn playing(s: &Session) -> bool {
    s.GetPlaybackInfo()
        .and_then(|info| info.PlaybackStatus())
        .is_ok_and(|status| {
            status == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing
        })
}
fn art(props: &GlobalSystemMediaTransportControlsSessionMediaProperties) -> Option<ColorImage> {
    let stream = props.Thumbnail().ok()?.OpenReadAsync().ok()?.join().ok()?;
    let size = stream.Size().ok()?;
    if size > 4_000_000 {
        return None;
    }
    let reader = DataReader::CreateDataReader(&stream).ok()?;
    let mut buf = vec![0; reader.LoadAsync(size as u32).ok()?.join().ok()? as usize];
    reader.ReadBytes(&mut buf).ok()?;
    let img = image::load_from_memory(&buf)
        .ok()?
        .thumbnail(160, 160)
        .to_rgba8();
    Some(ColorImage::from_rgba_unmultiplied(
        [img.width() as usize, img.height() as usize],
        &img,
    ))
}
fn read(
    m: &Manager,
    chosen: &str,
    old: &Track,
    cmd: Command,
    watch: &mut Watch,
) -> windows::core::Result<(Track, Option<ColorImage>)> {
    let mut tr = Track::default();
    let mut selected = if chosen.is_empty() {
        m.GetCurrentSession().ok()
    } else {
        None
    };
    let mut need_active = chosen.is_empty() && !selected.as_ref().is_some_and(playing);
    for s in m.GetSessions()? {
        let name = source(&s);
        if (!chosen.is_empty() && name == chosen) || (need_active && playing(&s)) {
            selected = Some(s);
            need_active = false;
        }
        tr.apps.push(name);
    }
    let Some(s) = selected else {
        watch.active = None;
        return Ok((tr, None));
    };
    watch.follow(&s);
    tr.source = source(&s);
    let done = match cmd {
        Command::Next => s.TrySkipNextAsync()?.join()?,
        Command::Previous => s.TrySkipPreviousAsync()?.join()?,
        Command::Play => s.TryTogglePlayPauseAsync()?.join()?,
        Command::Seek(t) => s.TryChangePlaybackPositionAsync(t * 10_000_000)?.join()?,
        _ => true,
    };
    if !done {
        tr.error = "Player declined the command. Try the player directly.".into()
    }
    let p = s.TryGetMediaPropertiesAsync()?.join()?;
    tr.title = p.Title()?.to_string();
    tr.artist = p.Artist()?.to_string();
    tr.album = p.AlbumTitle()?.to_string();
    let info = s.GetPlaybackInfo()?;
    tr.playing =
        info.PlaybackStatus()? == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
    let c = info.Controls()?;
    tr.controls = [
        c.IsPreviousEnabled()?,
        c.IsPlayPauseToggleEnabled()?,
        c.IsNextEnabled()?,
        c.IsPlaybackPositionEnabled()?,
    ];
    if let Ok(t) = s.GetTimelineProperties() {
        tr.duration = t.EndTime()?.Duration / 10_000_000;
        tr.position_ms = t.Position()?.Duration / 10_000;
        if tr.playing {
            let stamp = t.LastUpdatedTime()?.UniversalTime / 10_000 - 11644473600000;
            if stamp > 0 {
                tr.position_ms += (Local::now().timestamp_millis() - stamp).max(0);
            }
        }
        tr.position_ms = tr.position_ms.max(0);
        if tr.duration > 0 {
            tr.position_ms = tr.position_ms.min(tr.duration * 1000);
        }
    }
    let cover = if old.title != tr.title || old.artist != tr.artist || old.source != tr.source {
        art(&p)
    } else {
        None
    };
    Ok((tr, cover))
}
fn follows_clock(previous: &Track, current: &Track, elapsed: Duration) -> bool {
    if !previous.playing || !current.playing || previous.duration <= 0 {
        return false;
    }
    let expected =
        (previous.position_ms + elapsed.as_millis() as i64).min(previous.duration * 1000);
    if expected.abs_diff(current.position_ms) > 200 {
        return false;
    }
    let mut projected = previous.clone();
    projected.position_ms = current.position_ms;
    projected == *current
}

#[test]
fn only_ignore_predictable_playback_ticks() {
    let last = Track {
        playing: true,
        duration: 200,
        position_ms: 10_000,
        ..Default::default()
    };
    let mut next = last.clone();
    let dt = Duration::from_secs(2);
    next.position_ms = 12_015;
    assert!(follows_clock(&last, &next, dt));
    next.position_ms = 40_000;
    assert!(!follows_clock(&last, &next, dt));
    next.position_ms = 12_000;
    next.title = "New track".into();
    assert!(!follows_clock(&last, &next, dt));
}

pub fn worker(out: Sender<Event>, ctx: Context) -> std::sync::Arc<Sender<Command>> {
    let (tx, rx) = channel();
    let tx = std::sync::Arc::new(tx);
    let mut watch = Watch {
        tx: std::sync::Arc::downgrade(&tx),
        active: None,
    };
    std::thread::spawn(move || {
        unsafe {
            let _ = RoInitialize(RO_INIT_MULTITHREADED);
        }
        let mut manager = None;
        let mut old = Track::default();
        let mut last_update = Instant::now();
        let mut chosen = String::new();
        let mut cmd = Command::Refresh;
        let mut rechecks = 0;
        loop {
            if matches!(cmd, Command::Play) {
                rechecks = 4;
            }
            if let Command::Source(ref s) = cmd {
                chosen = s.clone()
            }
            if manager.is_none() {
                manager = Manager::RequestAsync().and_then(|op| op.join()).ok();
            }
            let result = manager
                .as_ref()
                .and_then(|m| read(m, &chosen, &old, cmd, &mut watch).ok());
            let (track, cover) = result.unwrap_or_else(|| {
                manager = None;
                watch.active = None;
                (
                    Track {
                        error: "Cannot read playback. Check media permissions and retry.".into(),
                        ..Default::default()
                    },
                    None,
                )
            });
            // The player and synced lyrics already extrapolate from the last position.
            if old != track && !follows_clock(&old, &track, last_update.elapsed()) {
                old = track.clone();
                last_update = Instant::now();
                if out.send(Event::Media(track, cover)).is_err() {
                    break;
                }
                ctx.request_repaint()
            }
            let delay = if rechecks > 0 {
                rechecks -= 1;
                Duration::from_millis(60 << (3 - rechecks))
            } else {
                Duration::from_secs(if old.playing { 2 } else { 5 })
            };
            cmd = match rx.recv_timeout(delay) {
                Ok(c) => c,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => Command::Refresh,
                _ => break,
            };
        }
    });
    tx
}
fn audio(input: bool) -> windows::core::Result<(Endpoints::IAudioEndpointVolume, i32, bool)> {
    unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let endpoint: Endpoints::IAudioEndpointVolume = devices
            .GetDefaultAudioEndpoint(if input { eCapture } else { eRender }, eMultimedia)?
            .Activate(CLSCTX_ALL, None)?;
        let v = (endpoint.GetMasterVolumeLevelScalar()? * 100.).round() as i32;
        let muted = endpoint.GetMute()?.as_bool();
        Ok((endpoint, v, muted))
    }
}
pub fn volume(ui: &mut Ui, input: bool) -> windows::core::Result<()> {
    use crate::icons::Icon;
    unsafe {
        let (endpoint, v, muted) = audio(input)?;
        let mut v = v as f32;
        ui.horizontal(|ui| -> windows::core::Result<()> {
            ui.spacing_mut().item_spacing.x = 6.;
            ui.add_space(6.);
            let (icon, label, color) = match (input, muted) {
                (true, true) => (Icon::MicOff, "Unmute microphone", RED),
                (true, false) => (Icon::Mic, "Mute microphone", TEXT),
                (false, true) => (Icon::SpeakerSlash, "Unmute output", RED),
                (false, false) => (Icon::Speaker, "Mute output", TEXT),
            };
            if widgets::fired(
                &widgets::round_button(ui, icon, label, 34., CARD_HI, color).on_hover_text(label),
            ) {
                endpoint.SetMute(!muted, std::ptr::null())?;
                ui.ctx().request_repaint();
            }
            let (caption, _) = ui.allocate_exact_size(vec2(80., 22.), Sense::hover());
            ui.painter().text(
                caption.left_center(),
                Align2::LEFT_CENTER,
                if input { "Microphone" } else { "Output" },
                semi(13.),
                TEXT,
            );
            let sw = (ui.available_width() - 58.).max(60.);
            if widgets::slider(ui, &mut v, 0., 100., sw).changed() {
                endpoint.SetMasterVolumeLevelScalar(v / 100., std::ptr::null())?;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(12.);
                ui.label(plain(format!("{v:.0}%"), 13., TEXT_2));
            });
            Ok(())
        })
        .inner
    }
}
