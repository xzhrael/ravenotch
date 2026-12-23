use super::*;
use std::ptr::null_mut;
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::*};

type Pixel = [u8; 4];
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
    pub size: (usize, usize),
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    bits: *mut Pixel,
}
impl Surface {
    pub fn icon(icon: HICON) -> Option<ColorImage> {
        let buf = Self::new(40, 40)?;
        unsafe {
            let pixels = std::slice::from_raw_parts_mut(buf.bits, 1600);
            pixels.fill([0; 4]);
            if DrawIconEx(buf.dc, 0, 0, icon, 40, 40, 0, null_mut(), DI_NORMAL) == 0 {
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
            Some(ColorImage::from_rgba_premultiplied([40, 40], &data))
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
                size: (w, h),
                dc,
                bitmap,
                old,
                bits: bits.cast(),
            })
        }
    }
    pub fn present(&mut self, app: &App, src: &[Pixel], scale: f32) -> bool {
        let hwnd = app.h;
        let (w, h) = self.size;
        let dst = unsafe { std::slice::from_raw_parts_mut(self.bits, w * h) };
        composite(dst, src, w, app.shape, scale, app.radius, app.floating);
        let [width, height, gap, progress] = app.island;
        if height > 0. && progress > 0. && app.shape.y > 0. {
            let start = app.shape.y.ceil() as usize;
            let top = ((COMPACT_HEIGHT + gap) * scale).round() as usize;
            let top = top.max(start);
            if top < h && src.len() >= w * h {
                composite(
                    &mut dst[top * w..],
                    &src[top * w..],
                    w,
                    vec2(width, height) * scale,
                    scale,
                    26.,
                    true,
                );
                bridge(dst, w, start, top, scale, progress);
            }
        }
        if app.reveal < 1. && app.shape.y > 0. {
            let shift = (1. - app.reveal) * 12. * scale;
            let rows = if height > 0. {
                h
            } else {
                (app.shape.y.ceil() as usize).min(h)
            };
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
        self.upload(hwnd, app.reveal)
    }
    pub fn search(
        &mut self,
        hwnd: HWND,
        src: &[Pixel],
        scale: f32,
        (top, height): (f32, f32),
        progress: f32,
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
            w,
            vec2(
                w as f32 * (1. - 0.04 * inset) + 28. * scale,
                height * scale * (1. - 0.04 * inset),
            ),
            scale,
            launcher::RADIUS as f32,
            true,
        );
        self.upload(hwnd, progress * 0.985)
    }
    fn upload(&self, hwnd: HWND, alpha: f32) -> bool {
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
fn bridge(dst: &mut [Pixel], w: usize, start: usize, top: usize, scale: f32, progress: f32) {
    let neck = (1. - progress / 0.82).clamp(0., 1.);
    if neck == 0. {
        return;
    }
    for y in start..top {
        let t = 2. * (y as f32 + 0.5 - start as f32) / (top - start) as f32 - 1.;
        let radius = ((52. * neck * neck + 16. * neck * t * t) * scale).min(w as f32 / 2.);
        for x in 0..radius.ceil() as usize {
            let alpha = ((radius - x as f32).clamp(0., 1.) * 255.) as u8;
            for i in [w / 2 + x, w / 2 - 1 - x] {
                dst[y * w + i] = [0, 0, 0, alpha];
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
fn composite(
    dst: &mut [Pixel],
    src: &[Pixel],
    width: usize,
    shape: Vec2,
    scale: f32,
    radius: f32,
    floating: bool,
) {
    let height = shape.y;
    let shoulder = (14. * scale).min(height * 0.43);
    let radius = (radius * scale).min(height - shoulder);
    let left = ((width as f32 - shape.x) * 0.5).max(if floating { -shoulder } else { 0. });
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
        row[..start].fill([0; 4]);
        row[width - start..].fill([0; 4]);
        row[stop..width - stop].copy_from_slice(&input[stop..width - stop]);
        let depth = bottom - top;
        if depth < 1. {
            for pixel in &mut row[stop..width - stop] {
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
            for col in [x, width - 1 - x] {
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
    bridge(&mut pixels, 200, 0, 8, 1., 0.4);
    assert_eq!(pixels[4 * 200 + 100][3], 255);
    assert_eq!(pixels[4 * 200][3], 0);
    pixels.fill([0; 4]);
    bridge(&mut pixels, 200, 0, 8, 1., 1.);
    assert!(pixels.iter().all(|p| p[3] == 0));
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
                    width,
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
