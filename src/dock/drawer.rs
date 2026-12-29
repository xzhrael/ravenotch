use super::*;
use folders::{Groups, Tile};
use launcher::Item;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

pub(super) struct Drawer {
    visibility: spring::Visibility,
    pub closing: bool,
    grid_since: Instant,
    apps: Vec<Item>,
    loading: bool,
    query: String,
    selected: usize,
    offset: f32,
    images: HashMap<String, Option<TextureHandle>>,
    catalog: Receiver<(Vec<Item>, Groups)>,
    defaults: Groups,
    folder: Option<String>,
    rename: Option<String>,
    name_error: bool,
    requests: Sender<String>,
    results: Receiver<(String, ColorImage)>,
    stop: Arc<AtomicBool>,
    pub drag: Option<Item>,
}

impl Drop for Drawer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
impl Drawer {
    pub fn new(ctx: Context) -> Self {
        let (apps, catalog) = channel();
        let (requests, jobs) = channel::<String>();
        let (images, results) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let done = stop.clone();
        let size = (64. * ctx.pixels_per_point()).round().clamp(64., 256.) as u32;
        std::thread::spawn(move || {
            let list = launcher::applications(&done);
            use windows::Win32::System::Com::*;
            unsafe {
                let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
                let groups = folders::defaults(&list);
                let _ = apps.send((list, groups));
                ctx.request_repaint();
                for target in jobs {
                    if done.load(Ordering::Relaxed) {
                        break;
                    }
                    if let Some(image) = file_icon(&target, 256)
                        .or_else(|| shell_image(&target))
                        .map(|img| resample(img, size))
                    {
                        if images.send((target, image)).is_err() {
                            break;
                        }
                        ctx.request_repaint_after(Duration::from_millis(28));
                    }
                }
                if com {
                    CoUninitialize();
                }
            }
        });
        let now = Instant::now();
        Self {
            visibility: spring::Visibility::revealing(now),
            closing: false,
            grid_since: now,
            apps: vec![],
            defaults: Groups::new(),
            folder: None,
            rename: None,
            name_error: false,
            loading: true,
            query: String::new(),
            selected: 0,
            offset: 0.,
            images: HashMap::new(),
            catalog,
            requests,
            results,
            stop,
            drag: None,
        }
    }
    pub fn set_closing(&mut self, closing: bool) {
        if self.closing != closing {
            self.drag = None;
            self.closing = closing;
            self.visibility.sample(Instant::now(), closing, true);
        }
    }
    pub fn sample(&mut self, ctx: &Context, motion: bool) -> f32 {
        let (progress, moving) = self.visibility.sample(Instant::now(), self.closing, motion);
        if moving {
            ctx.request_repaint();
        }
        progress
    }
    pub fn escape(&mut self) -> bool {
        if self.drag.take().is_some() || self.rename.take().is_some() {
            return false;
        }
        if self.query.is_empty() {
            if self.folder.is_none() {
                return true;
            }
            self.enter(None);
            return false;
        }
        self.query.clear();
        self.offset = 0.;
        self.selected = 0;
        false
    }
    fn enter(&mut self, name: Option<String>) {
        self.folder = name;
        self.rename = None;
        self.name_error = false;
        self.query.clear();
        self.selected = 0;
        self.offset = 0.;
        self.grid_since = Instant::now();
    }
    pub fn grouped(&self, item: &Item, state: &Value) -> bool {
        folders::group(&item.target, state, &self.defaults).is_some()
    }
    pub fn remove_from_folder(&mut self, item: &Item, state: &mut Value) {
        folders::move_to(state, &item.target, "");
        if let Some(name) = &self.folder {
            if !self
                .apps
                .iter()
                .any(|app| folders::group(&app.target, state, &self.defaults) == Some(name))
            {
                self.enter(None);
            }
        }
    }
    fn folder_header(&mut self, ui: &mut Ui, grid: Rect, state: &mut Value, blocked: bool) -> bool {
        let Some(name) = self.folder.clone() else {
            return false;
        };
        let rect = Rect::from_min_size(grid.min, vec2(grid.width(), 50.));
        let back = Rect::from_min_size(rect.min + vec2(6., 4.), vec2(118., 36.));
        let pointer = ui.input(|i| i.pointer.interact_pos());
        let drop = self.drag.is_some() && pointer.is_some_and(|p| back.contains(p));
        let p = ui.painter().clone();
        let resp = ui
            .interact(back, Id::new("all-apps"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, "All apps"));
        p.rect_filled(
            back,
            16,
            if drop {
                BLUE_FILL
            } else if resp.hovered() {
                CARD_HI
            } else {
                CARD
            },
        );
        icons::draw(
            &p,
            icons::Icon::ChevronLeft,
            back.left_center() + vec2(19., 0.),
            16.,
            TEXT,
        );
        p.text(
            back.center() + vec2(8., 0.),
            Align2::CENTER_CENTER,
            "All apps",
            semi(14.),
            TEXT,
        );
        if !blocked && (resp.clicked() || drop && !ui.input(|i| i.pointer.primary_down())) {
            if let Some(item) = self.drag.take() {
                folders::move_to(state, &item.target, "");
            }
            self.enter(None);
            ui.ctx().request_repaint();
            return true;
        }
        let width = (rect.width() - 146.).clamp(120., 320.);
        let title = Rect::from_center_size(
            pos2(
                rect.center().x.max(back.right() + width / 2. + 10.),
                back.center().y,
            ),
            vec2(width, 38.),
        );
        if let Some(draft) = &mut self.rename {
            p.rect_filled(title, 12, CARD);
            p.rect_stroke(
                title,
                12,
                Stroke::new(1_f32, ACCENT_TEXT),
                StrokeKind::Inside,
            );
            let mut header = ui.new_child(
                UiBuilder::new()
                    .max_rect(title.shrink2(vec2(12., 6.)))
                    .layout(Layout::left_to_right(Align::Center)),
            );
            let edit = header.add(
                TextEdit::singleline(draft)
                    .font(semi(16.))
                    .text_color(TEXT)
                    .hint_text(plain("Folder name", 16., TEXT_2))
                    .frame(false)
                    .desired_width(width - 65.)
                    .char_limit(36),
            );
            if !self.closing {
                edit.request_focus();
            }
            if edit.changed() {
                self.name_error = false;
            }
            let check =
                widgets::icon_button(&mut header, icons::Icon::Check, "Save folder name", 28.);
            if !blocked && (check.clicked() || ui.input(|i| i.key_pressed(Key::Enter))) {
                if folders::rename(state, &self.defaults, &name, draft) {
                    self.folder = Some(draft.trim().into());
                    self.rename = None;
                } else {
                    self.name_error = true;
                }
                ui.ctx().request_repaint();
            }
            if self.name_error {
                p.text(
                    title.center_bottom(),
                    Align2::CENTER_TOP,
                    "Choose a different folder name.",
                    regular(12.),
                    TEXT,
                );
            }
        } else {
            let r = ui
                .interact(title, Id::new("rename-folder"), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            r.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, "Rename folder"));
            let label = widgets::fitted(&p, &name, semi(19.), TEXT, width - 36.);
            let left = title.center() - label.size() / 2. - vec2(10., 0.);
            icons::draw(
                &p,
                icons::Icon::Pencil,
                pos2(left.x + label.size().x + 18., title.center().y),
                16.,
                TEXT_2,
            );
            p.galley(left, label, TEXT);
            if !blocked && (r.clicked() || ui.input(|i| i.key_pressed(Key::F2))) {
                self.rename = Some(name);
                self.name_error = false;
                ui.ctx().request_repaint();
            }
        }
        pointer.is_some_and(|p| rect.contains(p))
    }
    fn open_tile(&mut self, tile: &Tile, ctx: &Context) -> DrawerAction {
        match tile {
            Tile::App(i) => DrawerAction::Launch(self.apps[*i].target.clone()),
            Tile::Folder(name, _) => {
                self.enter(Some(name.clone()));
                ctx.request_repaint();
                DrawerAction::None
            }
        }
    }
    pub fn draw(
        &mut self,
        ui: &mut Ui,
        bar: Rect,
        reveal: f32,
        blocked: bool,
        state: &mut Value,
    ) -> DrawerAction {
        if !self.closing {
            if let Ok((list, defaults)) = self.catalog.try_recv() {
                self.apps = list;
                self.defaults = defaults;
                self.loading = false;
                self.grid_since = Instant::now();
            }
            for (target, image) in self.results.try_iter() {
                self.images.insert(
                    target,
                    Some(
                        ui.ctx()
                            .load_texture("app-icon", image, TextureOptions::LINEAR),
                    ),
                );
            }
        }
        let area = ui.max_rect();
        let ui = &mut ui.new_child(UiBuilder::new().id_salt("drawer").max_rect(area));
        ui.set_opacity(reveal);
        let blocked = blocked || self.closing;
        let p = ui.painter().clone();
        let center = area.center().x;
        let search = Rect::from_center_size(
            pos2(center, bar.top() - 67. + 12. * (1. - reveal)),
            vec2(432_f32.min(area.width() - 50.), 46.),
        );
        let width = (area.width() - 56.).min(1240.);
        let cols = ((width / 132.).floor() as usize).max(1);
        let stride = width / cols as f32;
        let progress = if ui.ctx().style().animation_time > 0. && !self.loading {
            spring::ease(self.grid_since.elapsed().as_secs_f32() / 0.24)
        } else {
            1.
        };
        if progress < 1. {
            ui.ctx().request_repaint();
        }
        let mut grid = Rect::from_min_max(
            pos2(center - width / 2., (area.height() * 0.08).clamp(56., 88.)),
            pos2(center + width / 2., bar.top() - 120.),
        );
        let step = 124.;
        let mut result = DrawerAction::None;
        let mut over = search.contains(ui.input(|i| i.pointer.interact_pos()).unwrap_or(area.min));
        let editing = self.rename.is_some();
        if self.folder.is_some() {
            over |= self.folder_header(ui, grid, state, blocked);
            grid.min.y += 64.;
        }
        let blocked = blocked || editing || self.rename.is_some();
        p.rect_filled(search, 23, Color32::from_black_alpha(185));
        p.rect_stroke(
            search,
            23,
            Stroke::new(
                1_f32,
                if blocked && !self.closing {
                    TEXT_3
                } else {
                    ACCENT_TEXT
                },
            ),
            StrokeKind::Inside,
        );
        icons::draw(
            &p,
            icons::Icon::Search,
            search.left_center() + vec2(24., 0.),
            21.,
            TEXT_2,
        );
        let mut field = ui.new_child(UiBuilder::new().id_salt("drawer-query").max_rect(
            Rect::from_min_max(search.min + vec2(43., 11.), search.max - vec2(42., 6.)),
        ));
        let hint = if self.folder.is_some() {
            "Search this folder"
        } else {
            "Search apps"
        };
        if !blocked {
            let edit = field.add(
                TextEdit::singleline(&mut self.query)
                    .font(regular(17.))
                    .text_color(TEXT)
                    .frame(false)
                    .hint_text(plain(hint, 17., TEXT_2))
                    .char_limit(128)
                    .desired_width(search.width() - 88.),
            );
            edit.request_focus();
            if edit.changed() {
                self.offset = 0.;
                self.selected = 0;
            }
            let rect =
                Rect::from_center_size(search.right_center() - vec2(24., 0.), Vec2::splat(32.));
            let r = ui
                .interact(rect, Id::new("exit-drawer"), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            r.widget_info(|| {
                WidgetInfo::labeled(
                    WidgetType::Button,
                    true,
                    if self.query.is_empty() {
                        "Close App Drawer"
                    } else {
                        "Clear search"
                    },
                )
            });
            if r.hovered() {
                p.rect_filled(rect, 16, CARD);
            }
            icons::draw(&p, icons::Icon::Close, rect.center(), 16., TEXT);
            if r.clicked() && self.escape() {
                result = DrawerAction::Close;
            }
        } else {
            field.painter().with_clip_rect(field.max_rect()).text(
                search.left_center() + vec2(43., 0.),
                Align2::LEFT_CENTER,
                if self.query.is_empty() {
                    hint
                } else {
                    &self.query
                },
                regular(17.),
                TEXT_2,
            );
            if self.closing {
                icons::draw(
                    &p,
                    icons::Icon::Close,
                    search.right_center() - vec2(24., 0.),
                    16.,
                    TEXT,
                );
            }
        }
        let items = folders::tiles(
            &self.apps,
            &self.defaults,
            state,
            self.folder.as_deref(),
            &self.query,
        );
        if items.is_empty() && (!self.loading || reveal > 0.95) {
            let message = if self.loading {
                "Loading apps…"
            } else if self.apps.is_empty() {
                "No apps found. Check your Start menu."
            } else {
                "No matching apps. Try another name."
            };
            p.text(
                grid.center(),
                Align2::CENTER_CENTER,
                message,
                semi(17.),
                TEXT,
            );
        }
        let count = items.len();
        let mut open = None;
        let height = count.div_ceil(cols) as f32 * step;
        let max_offset = (height - grid.height()).max(0.);
        if !blocked && count > 0 {
            let (delta, scroll, enter, actions) = ui.input_mut(|i| {
                let delta = if i.key_pressed(Key::ArrowDown) {
                    cols as isize
                } else if i.key_pressed(Key::ArrowUp) {
                    -(cols as isize)
                } else if i.key_pressed(Key::ArrowLeft) {
                    -1
                } else if i.key_pressed(Key::ArrowRight) {
                    1
                } else {
                    0
                };
                (
                    delta,
                    i.smooth_scroll_delta.y,
                    i.consume_key(Modifiers::NONE, Key::Enter),
                    i.modifiers.shift && i.key_pressed(Key::F10),
                )
            });
            self.selected = self.selected.saturating_add_signed(delta).min(count - 1);
            if delta != 0 {
                let y = (self.selected / cols) as f32 * step;
                self.offset = self.offset.min(y).max(y + step - grid.height());
            }
            self.offset = (self.offset - scroll).clamp(0., max_offset);
            if self.drag.is_some() {
                if let Some(pos) = ui
                    .input(|i| i.pointer.hover_pos())
                    .filter(|p| grid.contains(*p))
                {
                    let edge =
                        (pos.y - grid.top() < 28.) as i32 - (grid.bottom() - pos.y < 28.) as i32;
                    let next = (self.offset - edge as f32 * 9.).clamp(0., max_offset);
                    if next != self.offset {
                        self.offset = next;
                        ui.ctx().request_repaint();
                    }
                }
            }
            if enter {
                open = Some(self.selected);
            }
            if actions {
                if let Tile::App(i) = items[self.selected] {
                    return DrawerAction::Menu(self.apps[i].clone(), grid.center());
                }
            }
        }
        if max_offset > 0. {
            let length = (grid.height() * grid.height() / height).max(24.);
            let y = grid.top() + (grid.height() - length) * self.offset / max_offset;
            p.rect_filled(
                Rect::from_min_size(pos2(grid.right() + 6., y), vec2(4., length)),
                2,
                TEXT_2,
            );
        }
        let mut cells = ui.new_child(UiBuilder::new().id_salt("drawer-grid").max_rect(grid));
        cells.multiply_opacity(progress);
        cells.set_clip_rect(grid);
        let painter = cells.painter().clone();
        let scale = 1. - 0.06 * (1. - reveal.min(progress));
        let origin = grid.center() + vec2(0., grid.height() * 0.22);
        for (i, tile) in items.iter().enumerate() {
            let pos = grid.min
                + vec2(
                    (i % cols) as f32 * stride,
                    (i / cols) as f32 * step - self.offset,
                );
            let rect = Rect::from_min_size(pos, vec2(stride, step)).shrink(6.);
            if !rect.intersects(grid) {
                continue;
            }
            let rect = Rect::from_center_size(
                origin + (rect.center() - origin) * scale,
                rect.size() * scale,
            );
            let center = rect.center();
            let hit = rect.intersect(grid);
            let name = tile.name(&self.apps);
            let item = match tile {
                Tile::App(a) => Some(&self.apps[*a]),
                Tile::Folder(..) => None,
            };
            let key = item.map_or(name, |it| &it.target);
            let mut hover = false;
            if !blocked {
                let r = cells
                    .interact(
                        hit,
                        Id::new(("drawer-app", key)),
                        if item.is_some() {
                            Sense::click_and_drag()
                        } else {
                            Sense::click()
                        },
                    )
                    .on_hover_cursor(CursorIcon::PointingHand);
                r.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, name));
                hover = r.hovered();
                if hover && ui.input(|i| i.pointer.delta() != Vec2::ZERO) {
                    self.selected = i;
                }
                if let Some(item) = item {
                    if r.drag_started() {
                        self.drag = Some(item.clone());
                    }
                    if r.secondary_clicked() {
                        result = DrawerAction::Menu(item.clone(), center);
                    }
                }
                if r.clicked() {
                    open = Some(i);
                }
                if let Some(drag) = self.drag.as_ref().filter(|app| {
                    app.target != key
                        && self.folder.is_none()
                        && ui.input(|i| i.pointer.interact_pos().is_some_and(|p| hit.contains(p)))
                }) {
                    painter.rect_filled(rect, 17, BLUE_FILL);
                    if !ui.input(|i| i.pointer.primary_down()) {
                        let group = match tile {
                            Tile::Folder(name, _) => {
                                folders::move_to(state, &drag.target, name);
                                None
                            }
                            Tile::App(_) => {
                                Some(folders::create(state, &self.defaults, &drag.target, key))
                            }
                        };
                        self.drag = None;
                        if let Some(name) = group {
                            self.enter(Some(name));
                            self.rename = Some(String::new());
                        }
                        ui.ctx().request_repaint();
                        return DrawerAction::None;
                    }
                }
                over |= hover
                    || ui.input(|i| i.pointer.interact_pos().is_some_and(|v| hit.contains(v)));
            }
            if i == self.selected || hover {
                painter.rect_filled(rect, 17, Color32::from_black_alpha(120));
                if i == self.selected {
                    painter.rect_stroke(
                        rect,
                        17,
                        Stroke::new(1.6_f32, ACCENT_TEXT),
                        StrokeKind::Inside,
                    );
                }
            }
            let img =
                Rect::from_center_size(center - vec2(0., 13.) * scale, Vec2::splat(64. * scale));
            let ids = match tile {
                Tile::App(index) => std::slice::from_ref(index),
                Tile::Folder(_, ids) => {
                    painter.rect_filled(img, 16, CARD);
                    painter.rect_stroke(
                        img,
                        16,
                        Stroke::new(1_f32, Color32::from_white_alpha(68)),
                        StrokeKind::Inside,
                    );
                    ids.as_slice()
                }
            };
            for (n, index) in ids.iter().take(4).enumerate() {
                let app = &self.apps[*index];
                let target = if item.is_some() {
                    img
                } else {
                    Rect::from_min_size(
                        img.min
                            + vec2(7. + (n % 2) as f32 * 27., 7. + (n / 2) as f32 * 27.) * scale,
                        Vec2::splat(23. * scale),
                    )
                };
                let texture = self.images.entry(app.target.clone()).or_insert_with(|| {
                    let _ = self.requests.send(app.target.clone());
                    None
                });
                if let Some(handle) = texture {
                    Image::new(&*handle).paint_at(&cells, target);
                } else {
                    painter.rect_filled(target.shrink(2.), 10, CARD);
                    painter.text(
                        target.center(),
                        Align2::CENTER_CENTER,
                        app.name.chars().next().unwrap_or('?'),
                        semi(if item.is_some() { 23. } else { 13. }),
                        TEXT,
                    );
                }
            }
            let mut job = text::LayoutJob::simple(name.to_owned(), semi(13.), TEXT, stride - 20.);
            job.wrap.max_rows = 2;
            job.halign = Align::Center;
            let label = painter.layout_job(job);
            painter.galley(pos2(center.x, center.y + 22. * scale), label, TEXT);
        }
        if let Some(index) = open {
            return self.open_tile(&items[index], ui.ctx());
        }
        if !blocked
            && self.drag.is_none()
            && !over
            && ui.input(|i| {
                i.pointer.primary_clicked()
                    && i.pointer
                        .interact_pos()
                        .is_some_and(|p| !bar.expand(4.).contains(p))
            })
        {
            return DrawerAction::Close;
        }
        result
    }
    pub fn drag_icon(&self, ui: &Ui, pos: Pos2) {
        if let Some(Some(image)) = self
            .drag
            .as_ref()
            .and_then(|item| self.images.get(&item.target))
        {
            Image::new(image).paint_at(ui, Rect::from_center_size(pos, Vec2::splat(42.)));
        }
    }
}
pub(super) enum DrawerAction {
    None,
    Close,
    Launch(String),
    Menu(Item, Pos2),
}

pub(super) fn shell_image(target: &str) -> Option<ColorImage> {
    use windows::{
        core::PCWSTR,
        Win32::UI::Shell::{
            IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_ICONONLY, SIIGBF_SCALEUP,
        },
    };
    unsafe {
        let factory: IShellItemImageFactory =
            SHCreateItemFromParsingName(PCWSTR(native::wide(target).as_ptr()), None).ok()?;
        let bmp = factory
            .GetImage(
                windows::Win32::Foundation::SIZE { cx: 256, cy: 256 },
                SIIGBF_ICONONLY | SIIGBF_SCALEUP,
            )
            .ok()?;
        let result = bitmap_image(bmp.0);
        DeleteObject(bmp.0);
        result
    }
}
fn resample(img: ColorImage, size: u32) -> ColorImage {
    use image::{
        imageops::{resize, FilterType},
        RgbaImage,
    };
    let data = img.pixels.iter().flat_map(|c| c.to_array()).collect();
    let Some(source) = RgbaImage::from_raw(img.width() as u32, img.height() as u32, data) else {
        return img;
    };
    let scaled = resize(&source, size, size, FilterType::Lanczos3);
    ColorImage::from_rgba_premultiplied([size as usize; 2], scaled.as_raw())
}
unsafe fn bitmap_image(bitmap: HBITMAP) -> Option<ColorImage> {
    let mut bm = BITMAP::default();
    if GetObjectW(
        bitmap,
        size_of::<BITMAP>() as i32,
        (&mut bm as *mut BITMAP).cast(),
    ) == 0
    {
        return None;
    }
    let (w, h) = (bm.bmWidth as usize, bm.bmHeight as usize);
    if !(1..=256).contains(&w) || !(1..=256).contains(&h) {
        return None;
    }
    let mut info = BITMAPINFO::default();
    info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = w as i32;
    info.bmiHeader.biHeight = -(h as i32);
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    let mut data = vec![0u8; w * h * 4];
    let dc = CreateCompatibleDC(std::ptr::null_mut());
    if dc.is_null() {
        return None;
    }
    let rows = GetDIBits(
        dc,
        bitmap,
        0,
        h as u32,
        data.as_mut_ptr().cast(),
        &mut info,
        DIB_RGB_COLORS,
    );
    DeleteDC(dc);
    if rows != h as i32 {
        return None;
    }
    for px in data.as_chunks_mut::<4>().0 {
        px.swap(0, 2);
    }
    Some(ColorImage::from_rgba_premultiplied([w, h], &data))
}
