use crate::icons::{self, Icon};
use crate::theme::*;
use egui::*;

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0., 1.);
    let channel = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(
        channel(a.r(), b.r()),
        channel(a.g(), b.g()),
        channel(a.b(), b.b()),
    )
}

/// Pointer click, keyboard activation, or programmatic activation.
pub fn fired(resp: &Response) -> bool {
    resp.clicked() || resp.changed()
}

fn key_pressed(ui: &Ui, resp: &Response) -> bool {
    resp.has_focus() && ui.input(|i| i.key_pressed(Key::Space) || i.key_pressed(Key::Enter))
}

fn settle_focus(resp: &Response, key: bool) {
    if resp.clicked() && !key {
        resp.surrender_focus();
    }
}

pub fn fitted(
    painter: &Painter,
    text: &str,
    font: FontId,
    color: Color32,
    width: f32,
) -> std::sync::Arc<Galley> {
    let mut job = text::LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap.max_width = width.max(10.);
    job.wrap.max_rows = 1;
    job.wrap.overflow_character = Some('…');
    painter.layout_job(job)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Primary,
    Secondary,
    Tinted,
    Plain,
    Destructive,
    DestructivePlain,
}

pub fn button(ui: &mut Ui, text: &str, kind: Kind) -> Response {
    let enabled = ui.is_enabled();
    let ctx = ui.ctx().clone();
    let (pad, height) = match kind {
        Kind::Plain | Kind::DestructivePlain => (8., 28.),
        _ => (14., 34.),
    };
    let base_color = match kind {
        Kind::Primary | Kind::Secondary => TEXT,
        Kind::Tinted | Kind::Plain => ACCENT_TEXT,
        Kind::Destructive | Kind::DestructivePlain => RED,
    };
    let color = if enabled { base_color } else { TEXT_3 };
    let galley = ctx.fonts_mut(|f| f.layout_no_wrap(text.to_owned(), semi(13.), color));
    let width = (galley.size().x + pad * 2.).ceil().max(match kind {
        Kind::Plain | Kind::DestructivePlain => 0.,
        _ => 44.,
    });
    let (rect, mut resp) = ui.allocate_exact_size(
        vec2(width, height),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let key = enabled && key_pressed(ui, &resp);
    if enabled && (resp.clicked() || key) {
        resp.mark_changed();
    }
    settle_focus(&resp, key);
    resp = resp.on_hover_cursor(if enabled {
        CursorIcon::PointingHand
    } else {
        CursorIcon::Default
    });
    let p = ui.painter().clone();
    let hover = tween(&ctx, resp.id.with("hover"), resp.hovered() && enabled, 0.12);
    let pressed = enabled && resp.is_pointer_button_down_on();
    let paint = if pressed { rect.shrink(0.5) } else { rect };
    let radius = CornerRadius::same(RADIUS_BUTTON);
    if enabled {
        match kind {
            Kind::Primary => {
                let fill = if pressed {
                    BLUE_DOWN
                } else {
                    mix(BLUE_FILL, BLUE_HOVER, hover)
                };
                p.rect_filled(paint, radius, fill);
            }
            Kind::Secondary => {
                p.rect_filled(paint, radius, mix(CARD_HI, TRACK, hover * 0.7));
            }
            Kind::Tinted => {
                p.rect_filled(paint, radius, mix(TINT, TINT_HOVER, hover));
            }
            Kind::Plain => {
                if hover > 0.01 {
                    p.rect_filled(
                        rect,
                        CornerRadius::same(RADIUS_BUTTON),
                        Color32::from_white_alpha((hover * 20.) as u8),
                    );
                }
            }
            Kind::Destructive | Kind::DestructivePlain => {
                if kind == Kind::Destructive {
                    p.rect_filled(
                        paint,
                        radius,
                        mix(
                            Color32::from_rgb(58, 58, 60),
                            Color32::from_rgb(94, 40, 36),
                            hover,
                        ),
                    );
                } else if hover > 0.01 {
                    p.rect_filled(
                        rect,
                        CornerRadius::same(RADIUS_BUTTON),
                        Color32::from_rgba_unmultiplied(255, 69, 58, (hover * 24.) as u8),
                    );
                }
            }
        }
    } else {
        match kind {
            Kind::Plain | Kind::DestructivePlain => {}
            Kind::Tinted => {
                p.rect_filled(paint, radius, TINT);
            }
            _ => {
                p.rect_filled(paint, radius, Color32::from_rgb(44, 44, 48));
            }
        }
    }
    if resp.has_focus() {
        p.rect_stroke(
            rect.expand(2.5),
            CornerRadius::same(RADIUS_BUTTON + 2),
            Stroke::new(2_f32, ACCENT),
            StrokeKind::Inside,
        );
    }
    p.galley(
        rect.center() - galley.size() * 0.5 - if pressed { vec2(0., 0.5) } else { Vec2::ZERO },
        galley,
        color,
    );
    let name = text.to_owned();
    resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, &name));
    resp
}

pub fn icon_button(ui: &mut Ui, which: Icon, label: &str, diameter: f32) -> Response {
    icon_button_colored(ui, which, label, diameter, TEXT)
}

pub fn icon_button_state(
    ui: &mut Ui,
    which: Icon,
    label: &str,
    diameter: f32,
    active: bool,
) -> Response {
    let resp = icon_button_colored(ui, which, label, diameter, TEXT);
    if active {
        let p = ui.painter().clone();
        let r = Rect::from_center_size(resp.rect.center(), vec2(diameter - 2., diameter - 4.));
        p.rect_filled(r, 6, CARD_HI);
        icons::draw(
            &p,
            which,
            resp.rect.center(),
            (diameter * 0.64).round(),
            TEXT,
        );
    }
    resp
}

pub fn icon_button_colored(
    ui: &mut Ui,
    which: Icon,
    label: &str,
    diameter: f32,
    color: Color32,
) -> Response {
    let ctx = ui.ctx().clone();
    let enabled = ui.is_enabled();
    let (rect, mut resp) = ui.allocate_exact_size(
        Vec2::splat(diameter),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let key = enabled && key_pressed(ui, &resp);
    if enabled && (resp.clicked() || key) {
        resp.mark_changed();
    }
    settle_focus(&resp, key);
    resp = resp.on_hover_cursor(if enabled {
        CursorIcon::PointingHand
    } else {
        CursorIcon::Default
    });
    let p = ui.painter().clone();
    let hover = tween(&ctx, resp.id.with("hover"), resp.hovered() && enabled, 0.12);
    let pressed = enabled && resp.is_pointer_button_down_on();
    let fill = ((hover * 26.) + if pressed { 22. } else { 0. }).min(48.) as u8;
    if fill > 0 {
        p.rect_filled(rect.shrink(1.), 6, Color32::from_white_alpha(fill));
    }
    if resp.has_focus() {
        p.rect_stroke(
            rect.shrink(1.),
            6,
            Stroke::new(2_f32, ACCENT),
            StrokeKind::Inside,
        );
    }
    let tint = if !enabled {
        TEXT_3
    } else if hover > 0.01 {
        mix(color, Color32::WHITE, hover * 0.2)
    } else {
        color
    };
    icons::draw(&p, which, rect.center(), (diameter * 0.64).round(), tint);
    let name = label.to_owned();
    resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, &name));
    resp
}

/// Filled circular control, used for transport, timer and Control Center buttons.
pub fn round_button(
    ui: &mut Ui,
    which: Icon,
    label: &str,
    diameter: f32,
    fill: Color32,
    color: Color32,
) -> Response {
    let ctx = ui.ctx().clone();
    let enabled = ui.is_enabled();
    let (rect, mut resp) = ui.allocate_exact_size(
        Vec2::splat(diameter),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let key = enabled && key_pressed(ui, &resp);
    if enabled && (resp.clicked() || key) {
        resp.mark_changed();
    }
    settle_focus(&resp, key);
    resp = resp.on_hover_cursor(if enabled {
        CursorIcon::PointingHand
    } else {
        CursorIcon::Default
    });
    let p = ui.painter().clone();
    let hover = tween(&ctx, resp.id.with("hover"), resp.hovered() && enabled, 0.12);
    let pressed = enabled && resp.is_pointer_button_down_on();
    let paint = if pressed {
        Rect::from_center_size(rect.center(), Vec2::splat(diameter - 2.))
    } else {
        rect
    };
    let radius = CornerRadius::same((diameter * 0.5).min(120.) as u8);
    let bg = if !enabled {
        Color32::from_rgb(40, 40, 44)
    } else if pressed {
        mix(fill, Color32::BLACK, 0.22)
    } else {
        mix(fill, Color32::WHITE, hover * 0.12)
    };
    p.rect_filled(paint, radius, bg);
    if resp.has_focus() {
        p.rect_stroke(
            rect.expand(2.),
            CornerRadius::same((diameter * 0.5) as u8 + 2),
            Stroke::new(2_f32, ACCENT),
            StrokeKind::Inside,
        );
    }
    let tint = if enabled { color } else { TEXT_3 };
    let offset = if pressed { vec2(0., 0.5) } else { Vec2::ZERO };
    icons::draw(&p, which, rect.center() + offset, diameter * 0.46, tint);
    let name = label.to_owned();
    resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, &name));
    resp
}

/// Capsule toggle used for secondary options such as Lyrics.
pub fn chip(ui: &mut Ui, text: &str, active: bool) -> Response {
    let ctx = ui.ctx().clone();
    let enabled = ui.is_enabled();
    let galley = ctx.fonts_mut(|f| f.layout_no_wrap(text.to_owned(), semi(12.5), TEXT));
    let width = (galley.size().x + 24.).ceil().max(46.);
    let (rect, mut resp) = ui.allocate_exact_size(
        vec2(width, 28.),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let key = enabled && key_pressed(ui, &resp);
    if enabled && (resp.clicked() || key) {
        resp.mark_changed();
    }
    settle_focus(&resp, key);
    resp = resp.on_hover_cursor(if enabled {
        CursorIcon::PointingHand
    } else {
        CursorIcon::Default
    });
    let p = ui.painter().clone();
    let hover = tween(&ctx, resp.id.with("hover"), resp.hovered() && enabled, 0.12);
    let radius = CornerRadius::same(RADIUS_BUTTON);
    let bg = if !enabled {
        Color32::from_rgb(40, 40, 44)
    } else if active {
        mix(BLUE_FILL, BLUE_HOVER, hover)
    } else {
        mix(CARD_HI, TRACK, hover)
    };
    p.rect_filled(rect, radius, bg);
    if resp.has_focus() {
        p.rect_stroke(
            rect.expand(1.5),
            CornerRadius::same(RADIUS_BUTTON + 1),
            Stroke::new(2_f32, ACCENT),
            StrokeKind::Inside,
        );
    }
    let color = if !enabled { TEXT_3 } else { TEXT };
    let galley = ctx.fonts_mut(|f| f.layout_no_wrap(text.to_owned(), semi(12.5), color));
    p.galley(rect.center() - galley.size() * 0.5, galley, color);
    let name = text.to_owned();
    resp.widget_info(|| WidgetInfo::selected(WidgetType::Button, enabled, active, &name));
    resp
}

fn segment_widths(ctx: &Context, labels: &[&str], padding: f32) -> Vec<f32> {
    let font = semi(12.5);
    labels
        .iter()
        .map(|l| {
            let g = ctx.fonts_mut(|f| f.layout_no_wrap((*l).to_owned(), font.clone(), TEXT));
            (g.size().x + padding).max(38.).round()
        })
        .collect()
}

/// Segmented control with a sliding selected pill. Returns the newly selected index.
pub fn segmented(
    ui: &mut Ui,
    id: impl std::hash::Hash,
    labels: &[&str],
    selected: &mut usize,
) -> Option<usize> {
    segments(ui, id, labels, selected, 22., 7)
}

pub fn segments(
    ui: &mut Ui,
    id: impl std::hash::Hash,
    labels: &[&str],
    selected: &mut usize,
    padding: f32,
    radius: u8,
) -> Option<usize> {
    let ctx = ui.ctx().clone();
    let font = semi(12.5);
    let height = 28.;
    let widths = segment_widths(&ctx, labels, padding);
    let total: f32 = widths.iter().sum::<f32>() + 4.;
    let (rect, _) = ui.allocate_exact_size(vec2(total, height), Sense::hover());
    let p = ui.painter().clone();
    p.rect_filled(rect, CornerRadius::same(radius), CARD);
    p.rect_stroke(
        rect,
        CornerRadius::same(radius),
        Stroke::new(1_f32, Color32::from_white_alpha(12)),
        StrokeKind::Inside,
    );
    let mut rects = Vec::with_capacity(labels.len());
    let mut x = rect.left() + 2.;
    for w in &widths {
        rects.push(Rect::from_min_size(
            pos2(x, rect.top() + 2.),
            vec2(*w, height - 4.),
        ));
        x += *w;
    }
    if labels.is_empty() {
        return None;
    }
    let id = Id::new(id).with(ui.id());
    let sel = (*selected).min(labels.len() - 1);
    let target = rects[sel];
    let px =
        rect.left() + crate::spring::track(&ctx, id.with("pill-x"), target.left() - rect.left());
    let pw = crate::spring::track(&ctx, id.with("pill-w"), target.width());
    let pill = Rect::from_min_size(pos2(px, target.top()), vec2(pw, target.height()));
    let pill = pill.intersect(rect.shrink(2.));
    p.rect_filled(
        pill.translate(vec2(0., 1.)),
        CornerRadius::same(radius - 2),
        Color32::from_black_alpha(55),
    );
    p.rect_filled(pill, CornerRadius::same(radius - 2), TRACK);
    let mut changed = None;
    for (i, label) in labels.iter().enumerate() {
        let r = ui.interact(rects[i], id.with(("segment", i)), Sense::click());
        let r = r.on_hover_cursor(CursorIcon::PointingHand);
        let active = i == sel;
        let halo = tween(&ctx, r.id.with("hover"), r.hovered() && !active, 0.1);
        if halo > 0.01 {
            p.rect_filled(
                rects[i].shrink(1.),
                CornerRadius::same(radius - 2),
                Color32::from_white_alpha((halo * 16.) as u8),
            );
        }
        let color = if active {
            TEXT
        } else {
            mix(TEXT_2, TEXT, halo)
        };
        let galley = ctx.fonts_mut(|f| f.layout_no_wrap((*label).to_owned(), font.clone(), color));
        p.galley(rects[i].center() - galley.size() * 0.5, galley, color);
        let key = key_pressed(ui, &r);
        if r.has_focus() {
            p.rect_stroke(
                rects[i],
                CornerRadius::same(radius - 2),
                Stroke::new(2_f32, ACCENT),
                StrokeKind::Inside,
            );
        }
        if (r.clicked() || key) && !active {
            *selected = i;
            changed = Some(i);
        }
        settle_focus(&r, key);
        let name = (*label).to_owned();
        r.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, active, &name));
    }
    changed
}

pub fn option(ui: &mut Ui, text: &str, selected: bool) -> bool {
    let ctx = ui.ctx().clone();
    let width = ui.available_width();
    let (rect, mut resp) = ui.allocate_exact_size(vec2(width, 30.), Sense::click());
    let key = key_pressed(ui, &resp);
    if resp.clicked() || key {
        resp.mark_changed();
    }
    settle_focus(&resp, key);
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    let p = ui.painter().clone();
    let hover = tween(&ctx, resp.id.with("hover"), resp.hovered(), 0.1);
    if hover > 0.01 {
        p.rect_filled(
            rect,
            CornerRadius::same(RADIUS_BUTTON),
            Color32::from_white_alpha((hover * 18.) as u8),
        );
    }
    if resp.has_focus() {
        p.rect_stroke(
            rect,
            CornerRadius::same(RADIUS_BUTTON),
            Stroke::new(2_f32, ACCENT),
            StrokeKind::Inside,
        );
    }
    let color = if selected {
        TEXT
    } else {
        Color32::from_rgb(230, 230, 235)
    };
    let galley = fitted(&p, text, regular(13.5), color, width - 42.);
    p.galley(
        pos2(rect.left() + 10., rect.center().y - galley.size().y * 0.5),
        galley,
        color,
    );
    if selected {
        icons::draw(
            &p,
            Icon::Check,
            pos2(rect.right() - 16., rect.center().y),
            13.,
            ACCENT,
        );
    }
    let name = text.to_owned();
    resp.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, selected, &name));
    fired(&resp)
}

fn popup_frame() -> Frame {
    Frame::new()
        .fill(MENU)
        .corner_radius(RADIUS_CARD)
        .inner_margin(Margin::same(5))
        .stroke(Stroke::new(1_f32, Color32::from_white_alpha(28)))
        .shadow(Shadow {
            offset: [0, 8],
            blur: 24,
            spread: 0,
            color: Color32::from_black_alpha(140),
        })
}

/// Open toward the larger visible space inside the notch.
pub fn select(
    ui: &mut Ui,
    id: impl std::hash::Hash,
    width: f32,
    preview: &str,
    count: usize,
    options: impl FnOnce(&mut Ui) -> bool,
) -> bool {
    select_list(ui, id, width, preview, count, false, options)
}

pub fn select_list(
    ui: &mut Ui,
    id: impl std::hash::Hash,
    width: f32,
    preview: &str,
    count: usize,
    down: bool,
    options: impl FnOnce(&mut Ui) -> bool,
) -> bool {
    let ctx = ui.ctx().clone();
    let id = Id::new(("select", id)).with(ui.id());
    let key = popup_id().with("select");
    let mut open = ui.memory(|m| m.data.get_temp::<Id>(key)) == Some(id);
    let (rect, mut resp) = ui.allocate_exact_size(vec2(width, 34.), Sense::click());
    let keypress = key_pressed(ui, &resp);
    let toggle = resp.clicked() || keypress;
    if toggle {
        resp.mark_changed();
    }
    settle_focus(&resp, keypress);
    resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    let p = ui.painter().clone();
    let hover = tween(&ctx, id.with("hover"), resp.hovered(), 0.12);
    let radius = CornerRadius::same(RADIUS_BUTTON);
    p.rect_filled(rect, radius, mix(CARD_HI, TRACK, hover * 0.7));
    p.rect_stroke(
        rect,
        radius,
        Stroke::new(
            if resp.has_focus() { 1.5_f32 } else { 1_f32 },
            if resp.has_focus() {
                ACCENT
            } else {
                Color32::from_white_alpha(16)
            },
        ),
        StrokeKind::Inside,
    );
    let galley = fitted(&p, preview, regular(13.5), TEXT, width - 36.);
    p.galley(
        pos2(rect.left() + 11., rect.center().y - galley.size().y * 0.5),
        galley,
        TEXT,
    );
    icons::draw(
        &p,
        if open {
            Icon::ChevronUp
        } else {
            Icon::ChevronDown
        },
        pos2(rect.right() - 15., rect.center().y),
        13.,
        TEXT_2,
    );
    if toggle {
        open = !open;
    }
    resp.widget_info(|| WidgetInfo::labeled(WidgetType::ComboBox, true, preview));
    let mut chosen = false;
    if open {
        let bounds = ui.clip_rect();
        let above = !down && rect.top() - bounds.top() > bounds.bottom() - rect.bottom();
        let height = if above {
            rect.top() - bounds.top()
        } else {
            bounds.bottom() - rect.bottom()
        };
        let list_height = if down {
            30. * count.min(3) as f32
        } else {
            (height - 18.).clamp(30., 186.).min(30. * count as f32)
        };
        let y = if above {
            rect.top() - list_height - 16.
        } else {
            rect.bottom() + 6.
        };
        let pos = pos2(rect.left(), y);
        let area = Area::new(id.with("popup"))
            .order(Order::Foreground)
            .fixed_pos(pos)
            .show(&ctx, |ui| {
                popup_frame()
                    .show(ui, |ui| {
                        ui.set_width(if down {
                            (width - 12.).max(80.)
                        } else {
                            (width - 8.).max(80.)
                        });
                        ui.spacing_mut().item_spacing.y = 0.;
                        ScrollArea::vertical()
                            .scroll_bar_visibility(scroll_area::ScrollBarVisibility::AlwaysHidden)
                            .max_height(list_height)
                            .auto_shrink([false, true])
                            .show(ui, options)
                            .inner
                    })
                    .inner
            });
        let popup_rect = area.response.rect;
        chosen = area.inner;
        set_popup_open(&ctx, true);
        if ui.input(|i| i.key_pressed(Key::Escape)) {
            open = false;
        }
        if ui.input(|i| i.pointer.any_click()) {
            if let Some(click) = ui.input(|i| i.pointer.interact_pos()) {
                if !popup_rect.contains(click) && !rect.contains(click) {
                    open = false;
                }
            }
        }
        if chosen {
            open = false;
        }
    }
    if open {
        if down {
            ui.add_space(18. + 30. * count.min(3) as f32);
        }
        ui.memory_mut(|m| m.data.insert_temp(key, id));
    } else if ui.memory(|m| m.data.get_temp::<Id>(key)) == Some(id) {
        ui.memory_mut(|m| m.data.insert_temp(key, Id::NULL));
    }
    chosen
}

pub fn field(
    ui: &mut Ui,
    id: impl std::hash::Hash,
    value: &mut String,
    hint: &str,
    width: f32,
    limit: usize,
) -> Response {
    let id = ui.make_persistent_id(("field", id));
    let focused = ui.memory(|m| m.has_focus(id));
    let (rect, _) = ui.allocate_exact_size(vec2(width, 36.), Sense::hover());
    let p = ui.painter().clone();
    p.rect_filled(rect, CornerRadius::same(RADIUS_BUTTON), FIELD);
    p.rect_stroke(
        rect,
        CornerRadius::same(RADIUS_BUTTON),
        Stroke::new(
            if focused { 1.5_f32 } else { 1.0_f32 },
            if focused { ACCENT } else { SEPARATOR },
        ),
        StrokeKind::Inside,
    );
    let inner = rect.shrink2(vec2(12., 0.));
    let hint = RichText::new(hint.to_owned())
        .font(regular(13.5))
        .color(TEXT_3);
    let edit = TextEdit::singleline(value)
        .id(id)
        .frame(false)
        .margin(Margin::same(0))
        .font(regular(13.5))
        .text_color(TEXT)
        .hint_text(hint)
        .char_limit(limit)
        .desired_width(inner.width());
    ui.new_child(
        UiBuilder::new()
            .max_rect(inner)
            .layout(Layout::left_to_right(Align::Center)),
    )
    .add(edit)
}

pub fn text_area(
    ui: &mut Ui,
    id: impl std::hash::Hash,
    value: &mut String,
    hint: &str,
    width: f32,
    rows: usize,
    limit: usize,
) -> Response {
    let id = ui.make_persistent_id(("area", id));
    let focused = ui.memory(|m| m.has_focus(id));
    let height = 24. + rows as f32 * 20.;
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let p = ui.painter().clone();
    p.rect_filled(rect, CornerRadius::same(RADIUS_BUTTON), FIELD);
    p.rect_stroke(
        rect,
        CornerRadius::same(RADIUS_BUTTON),
        Stroke::new(
            if focused { 1.5_f32 } else { 1.0_f32 },
            if focused { ACCENT } else { SEPARATOR },
        ),
        StrokeKind::Inside,
    );
    let inner = rect.shrink2(vec2(12., 9.));
    let hint = RichText::new(hint.to_owned())
        .font(regular(14.))
        .color(TEXT_3);
    let edit = TextEdit::multiline(value)
        .id(id)
        .frame(false)
        .margin(Margin::same(0))
        .font(regular(14.))
        .text_color(TEXT)
        .hint_text(hint)
        .char_limit(limit)
        .desired_width(inner.width())
        .desired_rows(rows);
    let mut area = ui.new_child(
        UiBuilder::new()
            .max_rect(inner)
            .layout(Layout::top_down(Align::Min)),
    );
    area.set_clip_rect(inner.intersect(ui.clip_rect()));
    ScrollArea::vertical()
        .id_salt(id.with("input-scroll"))
        .scroll_bar_visibility(scroll_area::ScrollBarVisibility::AlwaysHidden)
        .show(&mut area, |ui| ui.add(edit))
        .inner
}

pub fn toggle(ui: &mut Ui, on: &mut bool, label: &str) -> Response {
    let ctx = ui.ctx().clone();
    let enabled = ui.is_enabled();
    let (rect, mut resp) = ui.allocate_exact_size(
        vec2(46., 28.),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let key = enabled && key_pressed(ui, &resp);
    if enabled && (resp.clicked() || key) {
        *on = !*on;
        resp.mark_changed();
    }
    settle_focus(&resp, key);
    resp = resp.on_hover_cursor(if enabled {
        CursorIcon::PointingHand
    } else {
        CursorIcon::Default
    });
    let t = crate::spring::track(&ctx, resp.id.with("t"), if *on { 1. } else { 0. }).clamp(0., 1.);
    let p = ui.painter().clone();
    let track = rect.shrink2(vec2(1., 2.));
    let fill = if !enabled {
        mix(
            Color32::from_rgb(50, 50, 54),
            Color32::from_rgb(38, 94, 150),
            t,
        )
    } else {
        mix(SWITCH_OFF, ACCENT, t)
    };
    p.rect_filled(track, CornerRadius::same(12), fill);
    if resp.has_focus() {
        p.rect_stroke(
            rect.expand(1.5),
            CornerRadius::same(15),
            Stroke::new(2_f32, ACCENT),
            StrokeKind::Inside,
        );
    }
    let knob_x = track.left() + 13. + (track.width() - 26.) * t;
    let center = pos2(knob_x, track.center().y);
    let radius = 10.5;
    p.circle_filled(
        center + vec2(0., 1.),
        radius + 0.5,
        Color32::from_black_alpha(70),
    );
    let knob = if enabled {
        TEXT
    } else {
        Color32::from_rgb(142, 142, 148)
    };
    p.circle_filled(center, radius, knob);
    let state = *on;
    let name = label.to_owned();
    resp.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, enabled, state, &name));
    resp
}

pub fn check(ui: &mut Ui, checked: &mut bool, label: &str) -> Response {
    let ctx = ui.ctx().clone();
    let enabled = ui.is_enabled();
    let (rect, mut resp) = ui.allocate_exact_size(
        vec2(24., 24.),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let key = enabled && key_pressed(ui, &resp);
    if enabled && (resp.clicked() || key) {
        *checked = !*checked;
        resp.mark_changed();
    }
    settle_focus(&resp, key);
    resp = resp.on_hover_cursor(if enabled {
        CursorIcon::PointingHand
    } else {
        CursorIcon::Default
    });
    let t = tween(&ctx, resp.id.with("t"), *checked, 0.18);
    let hover = tween(&ctx, resp.id.with("hover"), resp.hovered() && enabled, 0.12);
    let p = ui.painter().clone();
    let center = rect.center();
    let r = 9.5;
    if t > 0.01 {
        p.circle_filled(
            center,
            r + 0.5,
            Color32::from_rgba_unmultiplied(
                BLUE_FILL.r(),
                BLUE_FILL.g(),
                BLUE_FILL.b(),
                (t * 255.) as u8,
            ),
        );
        if t > 0.25 {
            icons::draw(
                &p,
                Icon::Check,
                center,
                14.,
                Color32::from_rgba_unmultiplied(255, 255, 255, ((t - 0.25) / 0.75 * 255.) as u8),
            );
        }
    }
    if t < 1. {
        let ring = mix(TEXT_3, TEXT_2, hover.max(1. - t));
        p.circle_stroke(
            center,
            r + t * 2.,
            Stroke::new(
                1.6_f32,
                Color32::from_rgba_unmultiplied(
                    ring.r(),
                    ring.g(),
                    ring.b(),
                    ((1. - t) * 255.) as u8,
                ),
            ),
        );
    }
    if resp.has_focus() {
        p.circle_stroke(center, 13., Stroke::new(2_f32, ACCENT));
    }
    let state = *checked;
    let name = label.to_owned();
    resp.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, enabled, state, &name));
    resp
}

/// Thin capsule slider. Inspect `.changed()`, `.dragged()` and `.drag_stopped()`.
pub fn slider(ui: &mut Ui, value: &mut f32, min: f32, max: f32, width: f32) -> Response {
    slider_tinted(ui, value, min, max, width, ACCENT)
}

pub fn slider_tinted(
    ui: &mut Ui,
    value: &mut f32,
    min: f32,
    max: f32,
    width: f32,
    tint: Color32,
) -> Response {
    let ctx = ui.ctx().clone();
    let enabled = ui.is_enabled();
    let (rect, mut resp) = ui.allocate_exact_size(
        vec2(width.max(40.), 26.),
        if enabled {
            Sense::click_and_drag()
        } else {
            Sense::hover()
        },
    );
    resp = resp.on_hover_cursor(if enabled {
        CursorIcon::PointingHand
    } else {
        CursorIcon::Default
    });
    let thumb_pad = 9.;
    let track_left = rect.left() + thumb_pad;
    let track_right = rect.right() - thumb_pad;
    let mut changed = false;
    if enabled {
        if let Some(pos) = resp.interact_pointer_pos() {
            if resp.dragged() || resp.clicked() || resp.drag_stopped() {
                let t = ((pos.x - track_left) / (track_right - track_left)).clamp(0., 1.);
                let next = min + t * (max - min);
                if (next - *value).abs() > (max - min) * 1e-5 {
                    *value = next;
                    changed = true;
                }
            }
        }
        if resp.has_focus() {
            let step = (max - min) / 100.;
            let (left, right) = ui.input(|i| {
                (
                    i.key_pressed(Key::ArrowLeft) || i.key_pressed(Key::ArrowDown),
                    i.key_pressed(Key::ArrowRight) || i.key_pressed(Key::ArrowUp),
                )
            });
            if left && !right {
                *value = (*value - step).clamp(min, max);
                changed = true;
            } else if right && !left {
                *value = (*value + step).clamp(min, max);
                changed = true;
            }
        }
    }
    if resp.clicked() && !key_pressed(ui, &resp) {
        resp.surrender_focus();
    }
    if changed {
        resp.mark_changed();
    }
    let t = ((*value - min) / (max - min).max(f32::EPSILON)).clamp(0., 1.);
    let hover = tween(
        &ctx,
        resp.id.with("hover"),
        (resp.hovered() || resp.dragged()) && enabled,
        0.14,
    );
    let p = ui.painter().clone();
    let y = rect.center().y;
    let track = Rect::from_min_max(pos2(track_left, y - 2.), pos2(track_right, y + 2.));
    let track_color = if enabled {
        TRACK
    } else {
        Color32::from_rgb(40, 40, 44)
    };
    p.rect_filled(
        track.expand2(vec2(0., 0.5)),
        CornerRadius::same(3),
        track_color,
    );
    let knob_x = track_left + (track_right - track_left) * t;
    if knob_x > track_left + 1. {
        p.rect_filled(
            Rect::from_min_max(pos2(track_left, y - 2.), pos2(knob_x, y + 2.))
                .expand2(vec2(0., 0.5)),
            CornerRadius::same(3),
            if enabled {
                tint
            } else {
                Color32::from_rgb(52, 70, 92)
            },
        );
    }
    let r = 8. + hover * 1.2;
    let knob = if enabled {
        TEXT
    } else {
        Color32::from_rgb(126, 126, 132)
    };
    p.circle_filled(pos2(knob_x, y + 1.), r + 0.5, Color32::from_black_alpha(80));
    p.circle_filled(pos2(knob_x, y), r, knob);
    if resp.has_focus() {
        p.circle_stroke(pos2(knob_x, y), r + 3., Stroke::new(2_f32, ACCENT));
    }
    resp.widget_info(|| WidgetInfo::labeled(WidgetType::Slider, enabled, format!("{:.0}", *value)));
    resp
}

pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new()
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

/// Inset grouped list container with zero horizontal padding.
pub fn grouped<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new()
        .fill(CARD)
        .corner_radius(CornerRadius::same(RADIUS_CARD))
        .inner_margin(Margin::symmetric(0, 4))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.;
            add(ui)
        })
        .inner
}

pub fn row(ui: &mut Ui, height: f32, add: impl FnOnce(&mut Ui)) {
    let width = ui.available_width();
    ui.allocate_ui_with_layout(
        vec2(width, height),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing = vec2(8., 0.);
            add(ui);
        },
    );
}

pub fn separator(ui: &mut Ui, inset: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.), Sense::hover());
    ui.painter().rect_filled(
        Rect::from_min_max(pos2(rect.left() + inset, rect.top()), rect.max),
        CornerRadius::ZERO,
        SEPARATOR,
    );
}

pub fn spinner(ui: &mut Ui, size: f32) {
    if seconds(ui.ctx(), 1.) == 0. {
        return;
    }
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size + 4.), Sense::hover());
    let time = ui.input(|i| i.time);
    let p = ui.painter();
    let n = 8;
    let step = std::f32::consts::TAU / n as f32;
    for i in 0..n {
        let a = step * i as f32 + time as f32 * 2.4;
        let dir = vec2(a.cos(), a.sin());
        let phase = (time as f32 * 1.5 + i as f32 / n as f32) % 1.;
        let alpha = (40. + phase * 200.) as u8;
        p.circle_filled(
            rect.center() + dir * size * 0.36,
            size * 0.075,
            Color32::from_white_alpha(alpha),
        );
    }
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(80));
}

pub fn loading(ui: &mut Ui, text: &str) {
    ui.horizontal(|ui| {
        spinner(ui, 14.);
        ui.label(plain(text.to_owned(), SIZE_SUB, TEXT_2));
    });
}

fn at(ui: &mut Ui, rect: Rect, add: impl FnOnce(&mut Ui) -> Response) -> Response {
    add(&mut ui.new_child(
        UiBuilder::new()
            .max_rect(rect)
            .layout(Layout::centered_and_justified(Direction::TopDown)),
    ))
}

/// Places a filled circular button centred in `rect`.
pub fn round_button_at(
    ui: &mut Ui,
    rect: Rect,
    which: Icon,
    label: &str,
    fill: Color32,
    color: Color32,
) -> bool {
    let d = rect.width().min(rect.height());
    let area = Rect::from_center_size(rect.center(), Vec2::splat(d));
    let resp = at(ui, area, |ui| {
        round_button(ui, which, label, d, fill, color)
    })
    .on_hover_text(label);
    fired(&resp)
}
