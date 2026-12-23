use super::*;
use std::{collections::HashMap, path::Path};

pub const HEIGHT: f32 = 156.;
const COLS: usize = 6;
const ROWS: usize = 2;

fn pictures(dir: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut paths = Vec::new();
    for entry in fs::read_dir(dir)?.flatten() {
        let path = entry.path();
        if path.extension().is_some_and(|ext| {
            ["jpg", "jpeg", "png"]
                .iter()
                .any(|s| ext.eq_ignore_ascii_case(s))
        }) && entry.file_type().is_ok_and(|t| t.is_file())
        {
            paths.push(path);
        }
    }
    paths.sort();
    Ok(paths)
}

fn thumbnail(path: &Path) -> Option<ColorImage> {
    let mut reader = image::ImageReader::open(path).ok()?;
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(192 << 20);
    limits.max_image_width = Some(16384);
    limits.max_image_height = Some(16384);
    reader.limits(limits);
    let img = reader
        .decode()
        .ok()?
        .resize_to_fill(176, 100, image::imageops::FilterType::Triangle)
        .to_rgb8();
    Some(ColorImage::from_rgb([176, 100], &img))
}

fn apply(path: &Path, motion: bool) -> bool {
    use windows::{
        core::PCWSTR,
        Win32::{
            System::Com::*,
            UI::Shell::{DesktopWallpaper, IDesktopWallpaper},
        },
    };
    let Some(path) = path.to_str() else {
        return false;
    };
    let wide = native::wide(path);
    unsafe {
        if CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_err() {
            return false;
        }
        let fade = if motion {
            surface::DesktopFade::capture()
        } else {
            None
        };
        let result = CoCreateInstance::<_, IDesktopWallpaper>(
            &DesktopWallpaper,
            None,
            CLSCTX_INPROC_SERVER | CLSCTX_LOCAL_SERVER,
        )
        .and_then(|desktop| desktop.SetWallpaper(PCWSTR::null(), PCWSTR(wide.as_ptr())));
        CoUninitialize();
        if result.is_ok() {
            if let Some(fade) = fade {
                fade.reveal();
            }
        }
        result.is_ok()
    }
}

enum Loaded {
    List(std::io::Result<Vec<PathBuf>>),
    Preview(usize, Option<ColorImage>),
}

#[derive(Default)]
pub struct Picker {
    pub open: bool,
    pub active: bool,
    focused: bool,
    files: Vec<PathBuf>,
    cache: HashMap<usize, Option<TextureHandle>>,
    jobs: Option<Sender<(usize, PathBuf)>>,
    loaded: Option<Receiver<Loaded>>,
    pending: bool,
    column: usize,
    selected: usize,
    message: &'static str,
    applying: Option<Receiver<bool>>,
    zoom: Option<(usize, Instant)>,
}

impl Picker {
    pub fn release(&mut self) {
        let applying = self.applying.take();
        *self = Self {
            applying,
            ..Default::default()
        };
    }

    pub fn open(&mut self, ctx: &Context, state: &Value) {
        self.open = true;
        self.focused = false;
        if self.active {
            return;
        }
        self.active = true;
        let Some(folder) = state["wallpaperFolder"].as_str().map(PathBuf::from) else {
            self.message = "Choose a wallpaper folder in Settings.";
            return;
        };
        self.message = "Loading wallpapers…";
        let (tx, rx) = channel();
        let (jobs, work) = channel::<(usize, PathBuf)>();
        self.jobs = Some(jobs);
        self.loaded = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            if tx.send(Loaded::List(pictures(&folder))).is_err() {
                return;
            }
            ctx.request_repaint();
            while let Ok((index, path)) = work.recv() {
                if tx.send(Loaded::Preview(index, thumbnail(&path))).is_err() {
                    break;
                }
                ctx.request_repaint();
            }
        });
    }

    pub fn update(&mut self, ctx: &Context, fullscreen: bool) {
        if let Some(done) = &self.applying {
            use std::sync::mpsc::TryRecvError;
            match done.try_recv() {
                Err(TryRecvError::Empty) => (),
                result => {
                    self.applying = None;
                    if result != Ok(true) {
                        self.zoom = None;
                        self.message = "Could not set wallpaper";
                    }
                }
            }
        }
        if !self.open {
            return;
        }
        let focused = ctx.input(|i| i.focused);
        if fullscreen {
            self.release();
            return;
        }
        if (self.focused && !focused) || ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.open = false;
        }
        self.focused |= focused;
        if let Some((_, start)) = self.zoom {
            if self.applying.is_none()
                && (ctx.style().animation_time == 0. || start.elapsed().as_millis() >= 480)
            {
                self.open = false;
            }
        }
        if let Some(msg) = self.loaded.as_ref().and_then(|rx| rx.try_recv().ok()) {
            match msg {
                Loaded::List(Ok(paths)) => {
                    self.message = if paths.is_empty() {
                        "No JPG or PNG images in this folder."
                    } else {
                        ""
                    };
                    self.files = paths;
                }
                Loaded::List(Err(_)) => self.message = "Could not open the wallpaper folder.",
                Loaded::Preview(i, img) => {
                    self.pending = false;
                    self.cache.insert(
                        i,
                        img.map(|img| ctx.load_texture("wallpaper", img, TextureOptions::LINEAR)),
                    );
                }
            }
        }
    }

    fn choose(&mut self, ctx: &Context, i: usize) {
        if self.applying.is_some() || self.zoom.is_some() {
            return;
        }
        let (tx, rx) = channel();
        self.applying = Some(rx);
        self.zoom = Some((i, Instant::now()));
        self.message = "";
        let path = self.files[i].clone();
        let ctx = ctx.clone();
        ctx.request_repaint();
        std::thread::spawn(move || {
            let _ = tx.send(apply(&path, ctx.style().animation_time > 0.));
            ctx.request_repaint();
        });
    }

    pub fn show(&mut self, ui: &mut Ui, progress: f32) -> bool {
        ui.set_opacity(surface::island_opacity(progress));
        let area = ui.max_rect().shrink2(vec2(28., 0.));
        let title = area.min + vec2(2., 18.);
        ui.painter()
            .text(title, Align2::LEFT_CENTER, "Wallpaper", semi(14.), TEXT);
        let settings = Rect::from_center_size(area.right_top() + vec2(-31., 18.), vec2(64., 28.));
        let r = ui
            .interact(settings, ui.id().with("wallpaper-settings"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        r.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, "Wallpaper settings"));
        if r.hovered() || r.has_focus() {
            ui.painter().rect_filled(settings, 8, TRACK);
        }
        ui.painter().text(
            settings.center(),
            Align2::CENTER_CENTER,
            "Settings",
            regular(13.),
            ACCENT_TEXT,
        );
        if r.clicked() && self.open {
            return true;
        }
        if self.files.is_empty() {
            ui.painter().text(
                area.center(),
                Align2::CENTER_CENTER,
                self.message,
                regular(14.),
                TEXT_2,
            );
            return false;
        }
        let columns = self.files.len().div_ceil(ROWS);
        let max = columns.saturating_sub(COLS);
        let step = (area.width() + 6.) / COLS as f32;
        let grid = Rect::from_min_size(area.min + vec2(0., 36.), vec2(area.width(), 104.));
        let ctx = ui.ctx().clone();
        if self.open && self.zoom.is_none() {
            let delta = ui.input(|i| i.raw_scroll_delta);
            if delta != Vec2::ZERO {
                let d = if delta.x.abs() > delta.y.abs() {
                    delta.x
                } else {
                    delta.y
                };
                self.column = self
                    .column
                    .saturating_add_signed(-d.signum() as isize)
                    .min(max);
                self.selected = self.selected.clamp(
                    self.column * ROWS,
                    ((self.column + COLS) * ROWS).min(self.files.len()) - 1,
                );
            }
            let old = self.selected;
            ui.input(|i| {
                if i.key_pressed(Key::ArrowLeft) {
                    self.selected = self.selected.saturating_sub(ROWS)
                }
                if i.key_pressed(Key::ArrowRight) {
                    self.selected = (self.selected + ROWS).min(self.files.len() - 1)
                }
                if i.key_pressed(Key::ArrowUp) {
                    self.selected &= !1
                }
                if i.key_pressed(Key::ArrowDown) {
                    self.selected = (self.selected | 1).min(self.files.len() - 1)
                }
            });
            if old != self.selected {
                let col = self.selected / ROWS;
                self.column = self.column.clamp((col + 1).saturating_sub(COLS), col);
            }
        }
        let offset = spring::track(&ctx, ui.id().with("wallpaper-scroll"), self.column as f32)
            .clamp(0., max as f32);
        let visible = offset.floor() as usize * ROWS
            ..((offset.ceil() as usize + COLS) * ROWS).min(self.files.len());
        self.cache
            .retain(|i, _| visible.contains(i) || self.zoom.is_some_and(|(n, _)| n == *i));
        if !self.pending && self.open {
            if let Some(i) = visible.clone().find(|i| !self.cache.contains_key(i)) {
                if let Some(jobs) = &self.jobs {
                    self.pending = jobs.send((i, self.files[i].clone())).is_ok();
                }
            }
        }
        let cell = |i: usize| {
            Rect::from_min_size(
                grid.min
                    + vec2(
                        (i as f32 / 2.).floor() * step - offset * step,
                        (i % 2) as f32 * 55.,
                    ),
                vec2(step - 6., 49.),
            )
        };
        let message = if self.applying.is_some() {
            "Applying…".into()
        } else if !self.message.is_empty() {
            self.message.into()
        } else if self.files.len() == 1 {
            "1 image".into()
        } else {
            format!("{} images", self.files.len())
        };
        ui.painter().text(
            title + vec2(89., 0.),
            Align2::LEFT_CENTER,
            message,
            regular(12.),
            TEXT_2,
        );
        if max > 0 {
            let width = grid.width() * COLS as f32 / columns as f32;
            ui.painter().rect_filled(
                Rect::from_min_size(
                    grid.left_bottom() + vec2(offset * step * COLS as f32 / columns as f32, 6.),
                    vec2(width, 3.),
                ),
                2,
                TRACK,
            );
        }
        ui.set_clip_rect(grid.intersect(ui.clip_rect()));
        let mut choose = None;
        let enter =
            ui.input(|i| i.key_pressed(Key::Enter)) && ctx.memory(|m| m.focused().is_none());
        for i in visible {
            let rect = cell(i);
            let Some(Some(tex)) = self.cache.get(&i) else {
                ui.painter().rect_filled(rect, 9, CARD);
                if self.cache.contains_key(&i) {
                    ui.painter().text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        "Unavailable",
                        regular(11.),
                        TEXT_2,
                    );
                }
                continue;
            };
            let name = self.files[i]
                .file_name()
                .unwrap_or_default()
                .to_string_lossy();
            let r = ui
                .interact(rect, ui.id().with(("wallpaper", i)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(name.as_ref());
            r.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, name.as_ref()));
            let selected = i == self.selected;
            let hover = r.hovered() || r.has_focus();
            let inset = if r.is_pointer_button_down_on() {
                3.
            } else if hover {
                0.
            } else {
                1.
            };
            Image::new(tex)
                .corner_radius(9)
                .paint_at(ui, rect.shrink(inset));
            if selected || hover {
                ui.painter().rect_stroke(
                    rect,
                    9,
                    Stroke::new(2_f32, if hover { TEXT } else { ACCENT }),
                    StrokeKind::Inside,
                );
            }
            if self.open && (r.clicked() || (selected && enter)) {
                choose = Some(i)
            }
        }
        if let Some(i) = choose {
            self.choose(&ctx, i)
        }
        if let Some((i, start)) = self.zoom {
            if let Some(Some(tex)) = self.cache.get(&i) {
                let t = if ctx.style().animation_time == 0. {
                    1.
                } else {
                    spring::ease(start.elapsed().as_secs_f32() / 0.36)
                };
                let from = cell(i);
                let to = Rect::from_center_size(grid.center(), vec2(183., 104.));
                ui.painter()
                    .rect_filled(grid, 0, Color32::from_black_alpha((210. * t) as u8));
                Image::new(tex).corner_radius(10).paint_at(
                    ui,
                    Rect::from_min_max(from.min.lerp(to.min, t), from.max.lerp(to.max, t)),
                );
                if t < 1. || (self.open && self.applying.is_none()) {
                    ctx.request_repaint()
                }
            }
        }
        false
    }
}

#[test]
fn list_only_supported_images_in_selected_folder() {
    let dir = std::env::temp_dir().join(format!("rn-wall-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    fs::create_dir(dir.join("skip.jpg")).unwrap();
    for name in ["b.jpeg", "a.JPG", "c.png", "x.txt", "skip.jpg/inner.jpg"] {
        fs::write(dir.join(name), b"invalid").unwrap();
    }
    let paths = pictures(&dir).unwrap();
    assert_eq!(
        paths,
        ["a.JPG", "b.jpeg", "c.png"].map(|file| dir.join(file))
    );
    assert!(thumbnail(&paths[0]).is_none());
    fs::remove_dir_all(dir).unwrap();
}
