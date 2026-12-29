use super::*;
use std::ptr::null_mut;
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::*};

type Pixel = [u8; 4];

pub struct DesktopFade {
    window: HWND,
    previous: Surface,
}

impl DesktopFade {
    pub fn capture() -> Option<Self> {
        use windows_sys::Win32::Storage::Xps::PrintWindow;
        unsafe {
            // Paint only the shell desktop. Foreground windows must stay live above the fade.
            let shell = GetShellWindow();
            let mut bounds = RECT::default();
            if shell.is_null() || GetWindowRect(shell, &mut bounds) == 0 {
                return None;
            }
            let (w, h) = (bounds.right - bounds.left, bounds.bottom - bounds.top);
            if w <= 0 || h <= 0 || w as i64 * h as i64 > 33_554_432 {
                return None;
            }
            let previous = Surface::new(w as usize, h as usize)?;
            if PrintWindow(shell, previous.dc, PW_RENDERFULLCONTENT) == 0 {
                return None;
            }
            GdiFlush();
            let pixels = std::slice::from_raw_parts_mut(previous.bits, w as usize * h as usize);
            if pixels.iter().step_by(97).all(|p| p[..3] == [0; 3]) {
                return None;
            }
            for pixel in pixels {
                pixel[3] = 255
            }
            let window = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT,
                windows_sys::core::w!("STATIC"),
                std::ptr::null(),
                WS_POPUP,
                bounds.left,
                bounds.top,
                w,
                h,
                null_mut(),
                null_mut(),
                null_mut(),
                std::ptr::null(),
            );
            if window.is_null() {
                return None;
            }
            let fade = Self { window, previous };
            native::disable_window_transitions(window);
            let above = GetWindow(shell, GW_HWNDPREV);
            if above.is_null()
                || !fade.previous.upload(window, 1.)
                || SetWindowPos(
                    window,
                    above,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
                ) == 0
            {
                return None;
            }
            Some(fade)
        }
    }

    pub fn reveal(self) -> usize {
        use windows_sys::Win32::Graphics::Dwm::DwmFlush;
        let start = Instant::now();
        let mut frames = 0;
        loop {
            let t = (start.elapsed().as_secs_f32() / 0.55).min(1.);
            if t >= 1.
                || !self
                    .previous
                    .upload(self.window, 1. - t * t * (3. - 2. * t))
            {
                break;
            }
            frames += 1;
            unsafe {
                let mut msg = MSG::default();
                while PeekMessageW(&mut msg, self.window, 0, 0, PM_REMOVE) != 0 {
                    DispatchMessageW(&msg);
                }
                if DwmFlush() < 0 {
                    std::thread::sleep(Duration::from_millis(12));
                }
            }
        }
        frames
    }
}

#[test]
#[ignore = "Requires an interactive Windows desktop"]
fn desktop_fade_stays_below_apps() {
    unsafe {
        let shell = GetShellWindow();
        let front = GetForegroundWindow();
        let fade = DesktopFade::capture().expect("Desktop unavailable");
        assert_eq!(GetWindow(fade.window, GW_HWNDNEXT), shell);
        assert_ne!(IsWindowVisible(fade.window), 0);
        assert_eq!(GetForegroundWindow(), front);
        let frames = fade.reveal();
        eprintln!("{frames} desktop fade frames");
        assert!(frames > 1);
    }
}

impl Drop for DesktopFade {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.window);
        }
    }
}
pub fn present_settings(hwnd: HWND, pixels: &[Pixel], w: usize, h: usize) {
    let mut info = BITMAPINFO::default();
    info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = w as i32;
    info.bmiHeader.biHeight = -(h as i32);
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    unsafe {
        let dc = GetDC(hwnd);
        if !dc.is_null() {
            SetDIBitsToDevice(
                dc,
                0,
                0,
                w as u32,
                h as u32,
                0,
                0,
                0,
                h as u32,
                pixels.as_ptr().cast(),
                &info,
                DIB_RGB_COLORS,
            );
            ReleaseDC(hwnd, dc);
        }
    }
}
pub struct Surface {
    dirty_rows: usize,
    backdrop: backdrop::Backdrop,
    pub size: (usize, usize),
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    bits: *mut Pixel,
}
impl Surface {
    pub fn icon(icon: HICON) -> Option<ColorImage> {
        Self::sized_icon(icon, 40)
    }
    pub fn sized_icon(icon: HICON, size: usize) -> Option<ColorImage> {
        let buf = Self::new(size, size)?;
        unsafe {
            let pixels = std::slice::from_raw_parts_mut(buf.bits, size * size);
            pixels.fill([0; 4]);
            if DrawIconEx(
                buf.dc,
                0,
                0,
                icon,
                size as i32,
                size as i32,
                0,
                null_mut(),
                DI_NORMAL,
            ) == 0
            {
                return None;
            }
            GdiFlush();
            let opaque = pixels.iter().all(|v| v[3] == 0);
            let data: Vec<u8> = pixels
                .iter()
                .flat_map(|&[b, g, r, a]| {
                    [r, g, b, if opaque && (r | g | b) != 0 { 255 } else { a }]
                })
                .collect();
            Some(ColorImage::from_rgba_premultiplied([size, size], &data))
        }
    }
    pub fn new(w: usize, h: usize) -> Option<Self> {
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            if dc.is_null() {
                return None;
            }
            let mut info = BITMAPINFO::default();
            info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = w as i32;
            info.bmiHeader.biHeight = -(h as i32);
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            let mut bits = null_mut();
            let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if bitmap.is_null() {
                DeleteDC(dc);
                return None;
            }
            let old = SelectObject(dc, bitmap);
            if old.is_null() || bits.is_null() {
                DeleteDC(dc);
                DeleteObject(bitmap);
                return None;
            }
            Some(Self {
                dirty_rows: h,
                backdrop: Default::default(),
                size: (w, h),
                dc,
                bitmap,
                old,
                bits: bits.cast(),
            })
        }
    }
    pub fn dock_pixels(&mut self) -> &mut [Pixel] {
        let (w, h) = self.size;
        // The DIB is top-down BGRA, the same format as the software renderer.
        unsafe { std::slice::from_raw_parts_mut(self.bits, w * h) }
    }
    pub fn dock(&mut self, hwnd: HWND, blur_rect: Option<Rect>, scale: f32, drawer: f32) -> bool {
        let (w, h) = self.size;
        if drawer > 0. {
            self.backdrop.fullscreen(hwnd, w, h, drawer);
        } else {
            self.backdrop.dock(hwnd, blur_rect, scale, w, h);
        }
        self.upload(hwnd, 1.)
    }
    pub fn present(
        &mut self,
        app: &App,
        src: &[Pixel],
        scale: f32,
        panes: &mut [backdrop::Backdrop; 2],
    ) -> bool {
        let hwnd = app.h;
        let (w, h) = self.size;
        let dst = unsafe { std::slice::from_raw_parts_mut(self.bits, w * h) };
        let [width, height, gap, progress] = app.island;
        let rows = panel_rows(app.shape.y, app.island, scale, h);
        // Include the previous extent once to erase pixels exposed by a collapse.
        let dirty = self.dirty_rows.max(rows).max(1).min(h);
        self.dirty_rows = rows;
        composite(
            &mut dst[..dirty * w],
            src,
            (w, 0),
            app.shape,
            scale,
            app.radius,
            app.floating,
        );
        if height > 0. && progress > 0. && app.shape.y > 0. {
            let start = app.shape.y.ceil() as usize;
            let top = ((COMPACT_HEIGHT + gap) * scale).round() as usize;
            let top = top.max(start);
            if top < rows && src.len() >= w * rows {
                let anchor = app.usage_anchor.map(|x| (x * scale).round() as usize);
                let shift = anchor.map_or(0, |x| x as isize - (w / 2) as isize);
                composite(
                    &mut dst[top * w..rows * w],
                    &src[top * w..],
                    (w, shift),
                    vec2(width, height) * scale,
                    scale,
                    26.,
                    true,
                );
                bridge(dst, (w, anchor), start, top, scale, progress, height);
            }
        }
        if let Some(pill) = app.usage_rect(w as f32 / scale, scale) {
            let center = pill.center().to_vec2() * scale;
            let radius = pill.height() * scale * 0.5;
            for y in 0..rows.min(src.len() / w) {
                let dy = y as f32 + 0.5 - center.y;
                if dy.abs() > radius + 0.5 {
                    continue;
                }
                for x in
                    (pill.left() * scale) as usize..((pill.right() * scale).ceil() as usize).min(w)
                {
                    let dx = x as f32 + 0.5 - center.x;
                    let alpha = (radius + 0.5 - dx.hypot(dy)).clamp(0., 1.);
                    if alpha == 0. {
                        continue;
                    }
                    let i = y * w + x;
                    dst[i] = src[i];
                    premultiply(&mut dst[i], alpha);
                }
            }
        }
        if app.reveal < 1. && app.shape.y > 0. {
            let shift = (1. - app.reveal) * 12. * scale;
            let offset = shift.floor() as usize * w;
            let fraction = (shift.fract() * 256.) as u32;
            for i in 0..rows * w {
                let a = dst.get(i + offset).copied().unwrap_or_default();
                let b = dst.get(i + offset + w).copied().unwrap_or_default();
                dst[i] = std::array::from_fn(|k| {
                    ((a[k] as u32 * (256 - fraction) + b[k] as u32 * fraction) >> 8) as u8
                });
            }
        }
        let mut material = backdrop::Material::read(&app.state, false);
        material.transparency = (material.transparency as f32 * (1. - app.opacity)).round() as u8;
        material.blur &= material.transparency > 0;
        material.blur &= app.reveal > 0.;
        let split = (app.shape.y.ceil() as usize).min(rows);
        let island_top = (((COMPACT_HEIGHT + gap) * scale).round() as usize).clamp(split, rows);
        panes[0].update(hwnd, material, &mut dst[..split * w], w, 0, app.reveal);
        panes[1].update(
            hwnd,
            material,
            &mut dst[island_top * w..rows * w],
            w,
            island_top,
            app.reveal * progress,
        );
        self.upload_rows(hwnd, app.reveal, dirty)
    }
    pub fn search(
        &mut self,
        hwnd: HWND,
        src: &[Pixel],
        scale: f32,
        (top, height): (f32, f32),
        progress: f32,
        material: backdrop::Material,
    ) -> bool {
        let (w, h) = self.size;
        let dst = unsafe { std::slice::from_raw_parts_mut(self.bits, w * h) };
        let inset = 1. - progress;
        let offset = (((top + height * 0.02 * inset) * scale).round() as usize).min(h) * w;
        let source = ((top * scale).round() as usize).min(h) * w;
        dst[..offset].fill([0; 4]);
        composite(
            &mut dst[offset..],
            &src[source..],
            (w, 0),
            vec2(
                w as f32 * (1. - 0.04 * inset) + 28. * scale,
                height * scale * (1. - 0.04 * inset),
            ),
            scale,
            launcher::RADIUS as f32,
            true,
        );
        self.backdrop
            .update(hwnd, material, &mut dst[offset..], w, offset / w, progress);
        self.upload(hwnd, progress)
    }
    fn upload(&self, hwnd: HWND, alpha: f32) -> bool {
        self.upload_rows(hwnd, alpha, self.size.1)
    }
    fn upload_rows(&self, hwnd: HWND, alpha: f32, rows: usize) -> bool {
        let (w, h) = self.size;
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: (alpha * 255.).round() as u8,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let size = SIZE {
            cx: w as i32,
            cy: h as i32,
        };
        unsafe {
            let flags = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            let desired =
                (flags | (WS_EX_LAYERED | WS_EX_TOOLWINDOW) as isize) & !(WS_EX_APPWINDOW as isize);
            if flags != desired {
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, desired);
            }
            let mut bounds = RECT::default();
            GetWindowRect(hwnd, &mut bounds);
            if rows < h && flags == desired {
                let dirty = RECT {
                    left: 0,
                    top: 0,
                    right: w as i32,
                    bottom: rows as i32,
                };
                let info = UPDATELAYEREDWINDOWINFO {
                    cbSize: size_of::<UPDATELAYEREDWINDOWINFO>() as u32,
                    hdcSrc: self.dc,
                    psize: &size,
                    pptSrc: &POINT::default(),
                    pblend: &blend,
                    dwFlags: ULW_ALPHA,
                    prcDirty: &dirty,
                    ..Default::default()
                };
                if UpdateLayeredWindowIndirect(hwnd, &info) != 0 {
                    return true;
                }
            }
            UpdateLayeredWindow(
                hwnd,
                null_mut(),
                &POINT {
                    x: bounds.left,
                    y: bounds.top,
                },
                &size,
                self.dc,
                &POINT::default(),
                0,
                &blend,
                ULW_ALPHA,
            ) != 0
        }
    }
}
pub(super) fn panel_rows(panel: f32, island: [f32; 4], scale: f32, h: usize) -> usize {
    let [_, height, gap, progress] = island;
    let main = panel.ceil() as usize;
    if height > 0. && progress > 0. {
        let top = main.max(((COMPACT_HEIGHT + gap) * scale).round() as usize);
        (top + (height * scale).ceil() as usize).min(h)
    } else {
        main.min(h)
    }
}

#[test]
fn banner_rows_cover_fractional_pixels_and_clip_to_surface() {
    assert_eq!(panel_rows(34., [440., 101., 8., 1.], 1., 464), 143);
    assert_eq!(panel_rows(42.5, [440., 101., 8., 1.], 1.25, 580), 180);
    assert_eq!(panel_rows(450., [440., 101., 8., 0.4], 1., 464), 464);
    assert_eq!(panel_rows(34., [28., 0., 0., 0.], 1., 464), 34);
}

pub fn liquid_width(width: f32, height: f32, progress: f32) -> f32 {
    // The compositor removes a shoulder on each side, even on floating surfaces.
    let shoulders = 2. * 14_f32.min(height * 0.43);
    let drop = (1.45 * height + shoulders).min(width);
    let t = ((progress - 0.06) / 0.84).clamp(0., 1.);
    drop + (width - drop) * t * t * (3. - 2. * t)
}

pub fn island_opacity(progress: f32) -> f32 {
    let t = ((progress - 0.72) / 0.28).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn bridge(
    dst: &mut [Pixel],
    (w, anchor): (usize, Option<usize>),
    start: usize,
    top: usize,
    scale: f32,
    progress: f32,
    height: f32,
) {
    let neck = (1. - progress / 0.82).clamp(0., 1.);
    if neck == 0. {
        return;
    }
    let center = anchor.unwrap_or(w / 2).min(w);
    let merge = ((0.42 - progress) / 0.26).clamp(0., 1.);
    let depth = merge * height * scale * 0.5;
    let end = (top + depth.ceil() as usize).min(dst.len() / w);
    for y in start..end {
        let dy = y as f32 + 0.5 - start as f32;
        let t = 2. * dy / ((top - start) as f32 + depth).max(1.) - 1.;
        let flare = (1. - dy / ((top - start) as f32 + depth).max(1.)).max(0.);
        let radius = ((52. * neck * neck + 24. * neck * t * t)
            .min(height * (0.62 + 0.48 * merge * flare * flare))
            * scale)
            .min(center.min(w - center) as f32);
        let radius = if anchor.is_some() {
            radius.min((7. + 12. * (1. - flare)) * scale)
        } else {
            radius
        };
        for x in 0..radius.ceil() as usize {
            let alpha = ((radius - x as f32).clamp(0., 1.) * 255.) as u8;
            for i in [center + x, center - 1 - x] {
                let pixel = &mut dst[y * w + i];
                pixel[3] = pixel[3].max(alpha);
            }
        }
    }
}
impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}
pub(super) fn shoulder(height: f32, scale: f32) -> f32 {
    (14. * scale).min(height * 0.43)
}

fn composite(
    dst: &mut [Pixel],
    src: &[Pixel],
    (width, shift): (usize, isize),
    shape: Vec2,
    scale: f32,
    radius: f32,
    floating: bool,
) {
    let height = shape.y;
    let shoulder = shoulder(height, scale);
    let radius = (radius * scale).min(height - shoulder);
    let left = ((width as f32 - shape.x) * 0.5).max(if floating { -shoulder } else { 0. });
    let limit = left.max(0.).floor() as isize;
    let shift = shift.clamp(-limit, limit);
    let inset = |y: f32| {
        if floating {
            let radius = radius.min(height * 0.5);
            let d = y.min(height - y).clamp(0., radius);
            left + shoulder + radius - (d * (2. * radius - d)).sqrt()
        } else if y < shoulder {
            left + (y * (2. * shoulder - y)).max(0.).sqrt()
        } else if y > height - radius {
            let d = height - y;
            left + shoulder + radius - (d * (2. * radius - d)).max(0.).sqrt()
        } else {
            left + shoulder
        }
    };
    let rows = (height.ceil() as usize).min(dst.len() / width);
    dst[rows * width..].fill([0; 4]);
    for y in 0..rows {
        let row = &mut dst[y * width..(y + 1) * width];
        let input = &src[y * width..(y + 1) * width];
        let top = y as f32;
        let bottom = (top + 1.).min(height);
        let a = inset(top);
        let b = inset(bottom);
        let start = (a.min(b).floor() as usize).min(width / 2);
        let stop = (a.max(b).ceil() as usize).min(width / 2);
        let offset = |x: usize| x.saturating_add_signed(shift);
        row[..offset(start)].fill([0; 4]);
        row[offset(width - start)..].fill([0; 4]);
        let inner = offset(stop)..offset(width - stop);
        row[inner.clone()].copy_from_slice(&input[inner.clone()]);
        let depth = bottom - top;
        if depth < 1. {
            for pixel in &mut row[inner] {
                premultiply(pixel, depth);
            }
        }
        if start == stop {
            continue;
        }
        let edges: [f32; 16] = std::array::from_fn(|i| inset(top + depth * (i as f32 + 0.5) / 16.));
        for x in start..stop {
            let coverage = edges
                .iter()
                .map(|e| (x as f32 + 1. - e).clamp(0., 1.))
                .sum::<f32>()
                * depth
                / 16.;
            for col in [offset(x), offset(width - 1 - x)] {
                row[col] = input[col];
                premultiply(&mut row[col], coverage);
            }
        }
    }
}
fn premultiply(pixel: &mut Pixel, coverage: f32) {
    for channel in pixel {
        *channel = (*channel as f32 * coverage).round() as u8;
    }
}
#[test]
fn separation_clears_gap() {
    let mut pixels = vec![[0; 4]; 200 * 10];
    bridge(&mut pixels, (200, None), 0, 8, 1., 0.4, 40.);
    assert_eq!(pixels[4 * 200 + 100][3], 255);
    assert_eq!(pixels[4 * 200][3], 0);
    pixels.fill([0; 4]);
    bridge(&mut pixels, (200, None), 0, 8, 1., 1., 100.);
    assert!(pixels.iter().all(|p| p[3] == 0));
}

#[test]
fn quota_drop_follows_usage_pill_on_either_side() {
    for center in [45, 155] {
        let mut pixels = vec![[0; 4]; 200 * 48];
        let src = vec![[0, 0, 0, 255]; 200 * 48];
        composite(
            &mut pixels[1600..],
            &src,
            (200, center as isize - 100),
            vec2(60., 40.),
            1.,
            26.,
            true,
        );
        bridge(&mut pixels, (200, Some(center)), 0, 8, 1., 0.4, 40.);
        for y in [4, 28] {
            assert_eq!(pixels[y * 200 + center][3], 255);
            assert_eq!(pixels[y * 200 + 100][3], 0);
        }
    }
}

#[test]
fn island_contracts_to_a_drop() {
    for (width, height) in [(612., 156.), (440., 75.), (440., 101.)] {
        let mut last = 0.;
        for n in 0..=100 {
            let t = n as f32 / 100.;
            let h = height * t;
            let w = liquid_width(28. + (width - 28.) * t, h, t);
            assert!(w >= last);
            if h < 5. {
                assert!(w <= 2.5 * h);
            }
            last = w;
        }
        assert_eq!(last, width);
    }
}

#[test]
fn smooth_edges() {
    for floating in [false, true] {
        for scale in [1., 1.25, 1.5, 1.75, 2.] {
            let width = (crate::PANEL_WIDTH * scale) as usize;
            for (w, h) in [
                (212., 34.),
                (246., 34.),
                (431.7, 157.35),
                (crate::PANEL_WIDTH, 460.),
            ] {
                let shape = vec2(w, h) * scale;
                let src = vec![[255, 127, 56, 255]; width * (shape.y.ceil() as usize + 2)];
                let mut dst = src.clone();
                composite(
                    &mut dst,
                    &src,
                    (width, 0),
                    shape,
                    scale,
                    if h == 34. { 20. } else { 32. },
                    floating,
                );
                let mut fades = [0; 2];
                for (y, row) in dst.chunks_exact(width).enumerate() {
                    for (a, b) in row.iter().zip(row.iter().rev()).take(width / 2) {
                        assert_eq!(a, b);
                        assert_eq!(a[0], a[3]);
                        assert!(a[1] <= a[3]);
                        if (1..255).contains(&a[3]) {
                            fades[(y as f32 > shape.y / 2.) as usize] += 1;
                        }
                    }
                }
                assert!(fades[0] > 8 && fades[1] > 8);
                assert_eq!(dst[width / 2][3], 255);
                let edge = ((width as f32 - shape.x) * 0.5 + 8. * scale) as usize;
                assert_eq!(dst[edge][3], if floating { 0 } else { 255 });
                assert_eq!(dst.last().unwrap()[3], 0);
            }
        }
    }
}
