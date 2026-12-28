use egui::{
    pos2, Color32, ColorImage, Context, Id, Painter, Pos2, Rect, TextureHandle, TextureOptions,
    Vec2,
};

// Row order matches the two Fluent sizes in packaging/icons.cjs.
#[derive(Clone, Copy)]
#[repr(u8)]
pub enum Icon {
    ChevronLeft,
    ChevronRight,
    ChevronUp,
    ChevronDown,
    Play,
    Pause,
    Previous,
    Next,
    Close,
    Check,
    Search,
    Speaker,
    Sun,
    Wifi,
    Bluetooth,
    Power,
    SignOut,
    Gear,
    Music,
    Timer,
    Folder,
    Doc,
    Calendar,
    List,
    Globe,
    CloudSun,
    Activity,
    Swap,
    Trash,
    Copy,
    Clock,
    Info,
    Lock,
    CheckCircle,
    Sliders,
    Home,
    Mic,
    MicOff,
    Reset,
    Monitor,
    Keyboard,
    Pencil,
    SpeakerSlash,
    Link,
}

pub fn app_logo(ctx: &Context) -> TextureHandle {
    let key = Id::new("ravenotch-app-logo");
    if let Some(handle) = ctx.data(|data| data.get_temp::<TextureHandle>(key)) {
        return handle;
    }
    let rgba = image::load_from_memory(include_bytes!("../assets/app-icon.png"))
        .expect("bundled app icon")
        .into_rgba8();
    let image = ColorImage::from_rgba_unmultiplied([64, 64], &rgba);
    let handle = ctx.load_texture("app-logo", image, TextureOptions::LINEAR);
    ctx.data_mut(|data| data.insert_temp(key, handle.clone()));
    handle
}

fn sheet(p: &Painter) -> TextureHandle {
    let key = Id::new("ravenotch-icons");
    if let Some(handle) = p.ctx().data(|data| data.get_temp::<TextureHandle>(key)) {
        return handle;
    }
    let rgba = image::load_from_memory(include_bytes!("../assets/icons.png"))
        .expect("bundled icon sheet")
        .into_rgba8();
    let image = ColorImage::from_rgba_unmultiplied([576, 576], &rgba);
    let handle = p.ctx().load_texture("icons", image, TextureOptions::LINEAR);
    p.ctx()
        .data_mut(|data| data.insert_temp(key, handle.clone()));
    handle
}

fn aligned(p: &Painter, center: Pos2, size: f32) -> Rect {
    let scale = p.pixels_per_point();
    let px = (size * scale).round();
    Rect::from_min_size(
        pos2(
            (center.x * scale - px / 2.).round() / scale,
            (center.y * scale - px / 2.).round() / scale,
        ),
        Vec2::splat(px / scale),
    )
}

fn paint(p: &Painter, center: Pos2, size: f32, color: Color32, index: u8, weather: bool) {
    let rect = aligned(p, center, size);
    if !p.is_visible() || !p.clip_rect().intersects(rect) {
        return;
    }
    let px = (size * p.pixels_per_point()).round();
    let (cell, top) = match weather {
        true if px > 36. => (72., 432.),
        true => (36., 360.),
        false if px > 22. => (40., 120.),
        false => (20., 0.),
    };
    let x = (index % 8) as f32 * cell;
    let y = top + (index / 8) as f32 * cell;
    let uv = Rect::from_min_size(pos2(x / 576., y / 576.), Vec2::splat(cell / 576.));
    p.image(sheet(p).id(), rect, uv, color);
}

pub fn draw(p: &Painter, icon: Icon, center: Pos2, size: f32, color: Color32) {
    paint(p, center, size, color, icon as u8, false);
}

pub fn release_weather(ctx: &Context) {
    ctx.data_mut(|data| {
        for index in 0..15u8 {
            let key = Id::new(("weather-frames", index));
            if data
                .get_temp::<Option<TextureHandle>>(key)
                .flatten()
                .is_some()
            {
                data.insert_temp(key, None::<TextureHandle>);
            }
        }
    });
}

pub fn weather(p: &Painter, center: Pos2, size: f32, code: Option<u64>, day: bool) {
    let index = match code {
        Some(0) => u8::from(!day),
        Some(1 | 2) => 2 + u8::from(!day),
        Some(3) => 5,
        Some(45 | 48) => 6,
        Some(51 | 53 | 55) => 7,
        Some(61 | 63 | 80 | 81) => 8,
        Some(65 | 82) => 9,
        Some(56 | 57 | 66 | 67) => 10,
        Some(71 | 73 | 77 | 85) => 11,
        Some(75 | 86) => 12,
        Some(95) => 13,
        Some(96 | 99) => 14,
        _ => u8::MAX,
    };
    if index == u8::MAX {
        p.text(
            center,
            egui::Align2::CENTER_CENTER,
            "N/A",
            crate::theme::regular(12.),
            crate::theme::TEXT_2,
        );
    } else if index < 15 && p.ctx().style().animation_time > 0. {
        let rect = aligned(p, center, size);
        if !p.is_visible() || !p.clip_rect().intersects(rect) {
            return;
        }
        let ctx = p.ctx();
        let key = Id::new(("weather-frames", index));
        const SIZE: usize = 576;
        const HEIGHT: usize = 864;
        let sheet = match ctx.data(|data| data.get_temp::<Option<TextureHandle>>(key).flatten()) {
            Some(handle) => handle,
            None => {
                const FRAMES: [&[u8]; 15] = [
                    include_bytes!("../assets/weather/0.png"),
                    include_bytes!("../assets/weather/1.png"),
                    include_bytes!("../assets/weather/2.png"),
                    include_bytes!("../assets/weather/3.png"),
                    include_bytes!("../assets/weather/4.png"),
                    include_bytes!("../assets/weather/5.png"),
                    include_bytes!("../assets/weather/6.png"),
                    include_bytes!("../assets/weather/7.png"),
                    include_bytes!("../assets/weather/8.png"),
                    include_bytes!("../assets/weather/9.png"),
                    include_bytes!("../assets/weather/10.png"),
                    include_bytes!("../assets/weather/11.png"),
                    include_bytes!("../assets/weather/12.png"),
                    include_bytes!("../assets/weather/13.png"),
                    include_bytes!("../assets/weather/14.png"),
                ];
                let decoded = image::load_from_memory(FRAMES[index as usize])
                    .expect("bundled weather animation")
                    .into_rgba8();
                let sheet = ctx.load_texture(
                    format!("weather-{index}"),
                    ColorImage::from_rgba_unmultiplied([SIZE, HEIGHT], decoded.as_raw()),
                    TextureOptions::LINEAR,
                );
                ctx.data_mut(|data| data.insert_temp(key, Some(sheet.clone())));
                sheet
            }
        };
        let frame = (ctx.input(|i| i.time) * 16.) as usize % 96;
        let uv = Rect::from_min_size(
            pos2(
                (frame % 8) as f32 * 72. / SIZE as f32,
                (frame / 8) as f32 * 72. / HEIGHT as f32,
            ),
            Vec2::new(72. / SIZE as f32, 72. / HEIGHT as f32),
        );
        p.image(sheet.id(), rect, uv, Color32::WHITE);
        ctx.request_repaint_after(std::time::Duration::from_millis(62));
    } else {
        paint(p, center, size, Color32::WHITE, index, true);
    }
}
