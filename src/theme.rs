use crate::icons::{self, Icon};
use crate::HOME;
use egui::*;

pub const BG: Color32 = Color32::from_rgb(29, 29, 31);
pub const CARD: Color32 = Color32::from_rgb(45, 45, 48);
pub const CARD_HI: Color32 = Color32::from_rgb(60, 60, 64);
pub const TRACK: Color32 = Color32::from_rgb(83, 83, 88);
pub const SEPARATOR: Color32 = Color32::from_rgb(69, 69, 73);
pub const MENU: Color32 = Color32::from_rgb(44, 44, 46);
pub const TINT: Color32 = Color32::from_rgb(16, 42, 72);
pub const TINT_HOVER: Color32 = Color32::from_rgb(23, 54, 90);
pub const ACCENT: Color32 = Color32::from_rgb(10, 132, 255);
pub const ACCENT_TEXT: Color32 = Color32::from_rgb(112, 186, 255);
pub const BLUE_FILL: Color32 = Color32::from_rgb(10, 111, 216);
pub const BLUE_HOVER: Color32 = Color32::from_rgb(24, 125, 230);
pub const BLUE_DOWN: Color32 = Color32::from_rgb(8, 92, 180);
pub const FIELD: Color32 = Color32::from_rgb(32, 32, 34);
pub const SWITCH_OFF: Color32 = Color32::from_rgb(74, 74, 78);
pub const TEXT: Color32 = Color32::WHITE;
pub const TEXT_2: Color32 = Color32::from_rgb(202, 202, 207);
pub const TEXT_3: Color32 = Color32::from_rgb(174, 174, 180);
pub const RED: Color32 = Color32::from_rgb(255, 69, 58);
pub const GREEN: Color32 = Color32::from_rgb(48, 209, 88);
pub const ORANGE: Color32 = Color32::from_rgb(255, 159, 10);
pub const YELLOW: Color32 = Color32::from_rgb(255, 214, 10);
pub const INDIGO: Color32 = Color32::from_rgb(94, 92, 230);
pub const PURPLE: Color32 = Color32::from_rgb(175, 82, 222);
pub const PINK: Color32 = Color32::from_rgb(250, 44, 72);
pub const GRAY: Color32 = Color32::from_rgb(99, 99, 102);
pub const RADIUS_CARD: u8 = 10;
pub const RADIUS_BUTTON: u8 = 6;

pub const SIZE_LARGE_TITLE: f32 = 21.;
pub const SIZE_TITLE: f32 = 19.;
pub const SIZE_BODY: f32 = 14.;
pub const SIZE_SUB: f32 = 13.;
pub const SIZE_FOOT: f32 = 12.;

pub fn semi_family() -> FontFamily {
    FontFamily::Name("Inter SemiBold".into())
}
pub fn semi(size: f32) -> FontId {
    FontId::new(size, semi_family())
}
pub fn regular(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn strong(text: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(text.into()).font(semi(size)).color(color)
}
pub fn plain(text: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(text.into()).font(regular(size)).color(color)
}

/// Duration that collapses to zero when Windows animation effects are off.
pub fn seconds(ctx: &Context, secs: f32) -> f32 {
    if ctx.style().animation_time > 0. {
        secs
    } else {
        0.
    }
}

pub fn tween(ctx: &Context, id: impl std::hash::Hash, on: bool, secs: f32) -> f32 {
    let t = ctx.animate_bool_with_time(Id::new(id), on, seconds(ctx, secs));
    t * t * (3. - 2. * t)
}

pub fn install(ctx: &Context, motion: bool) {
    // Every window only needs Inter, not egui's unused default font families.
    let mut fonts = FontDefinitions {
        font_data: Default::default(),
        families: Default::default(),
    };
    fonts.font_data.insert(
        "Inter".into(),
        FontData::from_static(include_bytes!("../assets/fonts/Inter-Regular.ttf")).into(),
    );
    fonts.font_data.insert(
        "Inter SemiBold".into(),
        FontData::from_static(include_bytes!("../assets/fonts/Inter-SemiBold.ttf")).into(),
    );
    fonts
        .families
        .insert(semi_family(), vec!["Inter SemiBold".into(), "Inter".into()]);
    let proportional = fonts.families.entry(FontFamily::Proportional).or_default();
    proportional.insert(0, "Inter".into());
    fonts
        .families
        .insert(FontFamily::Monospace, vec!["Inter".into()]);
    ctx.set_fonts(fonts);

    let mut style = Style {
        visuals: Visuals::dark(),
        ..Default::default()
    };
    style.visuals.panel_fill = BG;
    style.visuals.window_fill = CARD;
    style.visuals.extreme_bg_color = CARD;
    style.visuals.faint_bg_color = CARD;
    style.visuals.override_text_color = Some(TEXT);
    style.visuals.selection.bg_fill = Color32::from_rgb(10, 82, 168);
    style.visuals.selection.stroke = Stroke::new(1.0_f32, TEXT);
    style.visuals.hyperlink_color = ACCENT;
    style.visuals.text_cursor.stroke = Stroke::new(2.0_f32, ACCENT);
    style.visuals.interact_cursor = Some(CursorIcon::PointingHand);
    style.visuals.widgets.noninteractive.bg_stroke = Stroke::NONE;
    style.visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    for w in [
        &mut style.visuals.widgets.inactive,
        &mut style.visuals.widgets.hovered,
        &mut style.visuals.widgets.active,
        &mut style.visuals.widgets.open,
    ] {
        w.corner_radius = RADIUS_BUTTON.into();
        w.bg_stroke = Stroke::NONE;
        w.fg_stroke = Stroke::new(1.0_f32, TEXT);
        w.bg_fill = CARD;
        w.weak_bg_fill = CARD;
        w.expansion = 0.;
    }
    style.visuals.widgets.hovered.bg_fill = CARD_HI;
    style.visuals.widgets.hovered.weak_bg_fill = CARD_HI;
    style.visuals.widgets.active.bg_fill = TRACK;
    style.visuals.widgets.active.weak_bg_fill = TRACK;
    style.visuals.widgets.open.bg_fill = CARD_HI;
    style.visuals.widgets.open.weak_bg_fill = CARD_HI;
    style.spacing.item_spacing = vec2(7., 4.);
    style.spacing.button_padding = vec2(12., 6.);
    style.spacing.interact_size = vec2(34., 28.);
    style.spacing.scroll = egui::style::ScrollStyle::floating();
    style.spacing.scroll.bar_width = 3.;
    style.spacing.scroll.floating = true;
    style
        .text_styles
        .insert(TextStyle::Small, regular(SIZE_FOOT));
    style
        .text_styles
        .insert(TextStyle::Body, regular(SIZE_BODY));
    style.text_styles.insert(TextStyle::Button, semi(SIZE_SUB));
    style
        .text_styles
        .insert(TextStyle::Heading, semi(SIZE_TITLE));
    style
        .text_styles
        .insert(TextStyle::Monospace, regular(SIZE_FOOT));
    style.animation_time = if motion { 0.2 } else { 0. };
    ctx.set_style(style);
}

/// Page heading with an optional trailing control.
pub fn large_title(ui: &mut Ui, text: &str) {
    ui.label(strong(text, SIZE_LARGE_TITLE, TEXT));
}

pub fn section_label(ui: &mut Ui, text: &str) {
    ui.add_space(4.);
    ui.label(strong(text, SIZE_FOOT, TEXT_2));
}

pub fn icon(ui: &mut Ui, which: Icon, size: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size + 4.), Sense::hover());
    icons::draw(ui.painter(), which, rect.center(), size, color);
}

/// Centered empty or permission state.
pub fn empty_state(ui: &mut Ui, which: Icon, title: &str, body: &str, top: f32) {
    ui.add_space(top.min(4.));
    ui.vertical_centered(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(32., 32.), Sense::hover());
        icons::draw(ui.painter(), which, rect.center(), 24., TEXT_2);
        ui.label(strong(title, SIZE_TITLE, TEXT));
        ui.add_space(4.);
        ui.add(
            Label::new(plain(body, SIZE_SUB, TEXT_2))
                .wrap()
                .halign(Align::Center),
        );
    });
}

pub fn page_icon(n: usize) -> Icon {
    match n {
        0 => Icon::Calendar,
        1 => Icon::Sliders,
        2 => Icon::Music,
        3 => Icon::CheckCircle,
        4 => Icon::Timer,
        5 => Icon::Folder,
        6 => Icon::Copy,
        7 => Icon::Globe,
        8 => Icon::CloudSun,
        9 => Icon::Activity,
        super::TASKBAR => Icon::Monitor,
        HOME => Icon::Home,
        _ => Icon::Gear,
    }
}

/// Glyph colour with the strongest contrast on a coloured app tile.
pub fn tile_fg(fill: Color32) -> Color32 {
    let linear = |v: u8| {
        let s = v as f32 / 255.;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    let lum = 0.2126 * linear(fill.r()) + 0.7152 * linear(fill.g()) + 0.0722 * linear(fill.b());
    if lum > 0.42 {
        Color32::from_rgb(20, 20, 22)
    } else {
        Color32::WHITE
    }
}

pub fn paint_tile(painter: &Painter, rect: Rect, which: Icon, fill: Color32) {
    let radius = ((rect.width().min(rect.height()) * 0.28).round() as u8).max(4);
    painter.rect_filled(rect, CornerRadius::same(radius), fill);
    icons::draw(
        painter,
        which,
        rect.center(),
        rect.width().min(rect.height()) * 0.58,
        tile_fg(fill),
    );
}

pub fn tile(ui: &mut Ui, which: Icon, fill: Color32, size: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint_tile(ui.painter(), rect, which, fill);
    resp
}

/// Shared memory key telling the window handler that a popup is open.
pub fn popup_id() -> Id {
    Id::new("ravenotch.popup")
}

pub fn set_popup_open(ctx: &Context, open: bool) {
    ctx.memory_mut(|m| m.data.insert_temp(popup_id(), open));
}

pub fn popup_open(ctx: &Context) -> bool {
    ctx.memory(|m| m.data.get_temp::<bool>(popup_id()).unwrap_or(false))
}

/// Inline notice with a dismiss control. Returns true when dismissed.
pub fn notice(ui: &mut Ui, text: &str) -> bool {
    notice_impl(ui, text, true)
}

/// Inline, non-dismissible notice for persistent warnings.
pub fn notice_plain(ui: &mut Ui, text: &str) {
    let _ = notice_impl(ui, text, false);
}

fn notice_impl(ui: &mut Ui, text: &str, closable: bool) -> bool {
    let width = ui.available_width();
    let p = ui.painter().clone();
    let trailing = if closable { 24. } else { 0. };
    let inner = (width - 20. - 18. - 8. - trailing).max(80.);
    let galley = p.layout(text.to_owned(), regular(13.), TEXT, inner);
    let height = (galley.size().y + 18.).max(40.).ceil();
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    p.rect_filled(rect, RADIUS_CARD, CARD);
    p.rect_stroke(
        rect,
        RADIUS_CARD,
        Stroke::new(1_f32, Color32::from_white_alpha(18)),
        StrokeKind::Inside,
    );
    icons::draw(
        &p,
        Icon::Info,
        pos2(rect.left() + 18., rect.center().y),
        18.,
        ACCENT,
    );
    p.galley(
        pos2(rect.left() + 32., rect.center().y - galley.size().y * 0.5),
        galley,
        TEXT,
    );
    if !closable {
        return false;
    }
    let close = Rect::from_center_size(pos2(rect.right() - 17., rect.center().y), Vec2::splat(24.));
    let resp = ui
        .interact(
            close,
            ui.id().with(("notice-close", text.len())),
            Sense::click(),
        )
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text("Dismiss");
    if resp.hovered() {
        p.rect_filled(close, 6, CARD_HI);
    }
    icons::draw(&p, Icon::Close, close.center(), 11., TEXT_2);
    resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, "Dismiss"));
    resp.clicked()
}

/// Single-line heading with a small action on the trailing edge.
pub fn title_row(ui: &mut Ui, text: &str, add: impl FnOnce(&mut Ui)) {
    let width = ui.available_width();
    ui.allocate_ui_with_layout(
        vec2(width, 32.),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.label(strong(text, SIZE_LARGE_TITLE, TEXT));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| add(ui));
        },
    );
}
