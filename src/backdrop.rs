use super::*;
use windows::{
    core::Interface,
    System::DispatcherQueueController,
    Win32::System::WinRT::{Composition::ICompositorDesktopInterop, *},
    UI::Composition::{Compositor, Desktop::DesktopWindowTarget, SpriteVisual},
};
use windows_numerics::Vector2;
use windows_sys::Win32::{
    Foundation::{HWND, RECT},
    Graphics::{Dwm::*, Gdi::*},
    UI::WindowsAndMessaging::*,
};

pub const MAX: f32 = 40.;

#[derive(Clone, Copy)]
pub struct Material {
    pub transparency: u8,
    pub blur: bool,
}

impl Material {
    pub fn read(state: &Value, search: bool) -> Self {
        let (amount, blur) = if search {
            ("searchTransparency", "searchBlur")
        } else {
            ("notchTransparency", "notchBlur")
        };
        let transparency = state[amount].as_u64().unwrap_or_default().min(MAX as u64) as u8;
        Self {
            transparency,
            blur: transparency > 0 && state[blur] == true,
        }
    }

    pub fn blend(self, pixels: &mut [[u8; 4]]) {
        if self.transparency == 0 {
            return;
        }
        for [b, g, r, a] in pixels {
            if *a == 0 {
                continue;
            }
            let ink = (*b).max(*g).max(*r);
            let backing = a.saturating_sub(ink.saturating_mul(2));
            *a -= ((backing as u16 * self.transparency as u16 + 50) / 100) as u8;
        }
    }
}

// Clip one continuous backdrop to the same silhouette as the foreground.
fn bands(pixels: &[[u8; 4]], w: usize) -> Vec<[i32; 4]> {
    let mut result: Vec<[i32; 4]> = Vec::new();
    for (y, row) in pixels.chunks_exact(w).enumerate() {
        if row[w / 2][3] < 128 {
            continue;
        }
        let inset = row[..w / 2].partition_point(|p| p[3] < 128);
        let y = y as i32;
        if let Some([x, top, _, h]) = result.last_mut() {
            if *top + *h == y && *x == inset as i32 {
                *h += 1;
                continue;
            }
        }
        result.push([inset as i32, y, (w - 2 * inset) as i32, 1]);
    }
    result
}

#[derive(Default)]
pub struct Backdrop(Option<Pane>);

impl Backdrop {
    pub fn fullscreen(&mut self, window: HWND, width: usize, height: usize, opacity: f32) {
        self.show(
            window,
            width,
            height,
            0,
            opacity,
            vec![[0, 0, width as i32, height as i32]],
        );
    }
    pub fn dock(
        &mut self,
        window: HWND,
        bar: Option<Rect>,
        scale: f32,
        width: usize,
        height: usize,
    ) {
        let Some(rect) = bar else {
            self.0 = None;
            return;
        };
        let top = (rect.top() * scale).round() as usize;
        let bottom = ((rect.bottom() * scale).round() as usize).min(height);
        let radius = if rect.width() * scale >= width as f32 - 1. {
            0.
        } else {
            20. * scale
        };
        let mut region: Vec<[i32; 4]> = Vec::new();
        for y in top..bottom {
            let cy = y as f32 + 0.5;
            let d = (radius - (cy - rect.top() * scale).min(rect.bottom() * scale - cy))
                .clamp(0., radius);
            let inset = radius - (radius * radius - d * d).sqrt();
            let x = (rect.left() * scale + inset).round().max(0.) as i32;
            let right = (rect.right() * scale - inset).round().min(width as f32) as i32;
            if right <= x {
                continue;
            }
            if let Some(last) = region.last_mut().filter(|r| r[0] == x) {
                last[3] += 1;
            } else {
                region.push([x, (y - top) as i32, right - x, 1]);
            }
        }
        self.show(window, width, bottom.saturating_sub(top), top, 1., region);
    }
    fn show(
        &mut self,
        window: HWND,
        width: usize,
        height: usize,
        offset: usize,
        opacity: f32,
        region: Vec<[i32; 4]>,
    ) {
        if region.is_empty() {
            self.0 = None;
            return;
        }
        if self.0.is_none() {
            self.0 = Pane::new(unsafe { GetWindow(window, GW_OWNER) });
        }
        if self
            .0
            .as_mut()
            .is_some_and(|pane| !pane.place(window, width, height, offset, opacity, region))
        {
            self.0 = None;
        }
    }
    pub fn update(
        &mut self,
        window: HWND,
        material: Material,
        pixels: &mut [[u8; 4]],
        width: usize,
        offset: usize,
        opacity: f32,
    ) {
        let opacity = opacity.clamp(0., 1.);
        if material.blur && opacity > 0.02 && !pixels.is_empty() {
            self.show(
                window,
                width,
                pixels.len() / width,
                offset,
                opacity,
                bands(pixels, width),
            );
        } else {
            self.0 = None;
        }
        material.blend(pixels);
    }
}

thread_local! {
    static QUEUE: Option<DispatcherQueueController> = unsafe {
        CreateDispatcherQueueController(DispatcherQueueOptions {
            dwSize: size_of::<DispatcherQueueOptions>() as u32,
            threadType: DQTYPE_THREAD_CURRENT,
            apartmentType: DQTAT_COM_NONE,
        }).ok()
    };
    static COMPOSITOR: Option<Compositor> = QUEUE.with(|_| Compositor::new().ok());
}
struct Pane {
    hwnd: HWND,
    _target: DesktopWindowTarget,
    sprite: SpriteVisual,
    rects: Vec<[i32; 4]>,
    bounds: [i32; 4],
}

impl Pane {
    fn new(owner: HWND) -> Option<Self> {
        let compositor = COMPOSITOR.with(Clone::clone)?;
        let interop = compositor.cast::<ICompositorDesktopInterop>().ok()?;
        let sprite = compositor.CreateSpriteVisual().ok()?;
        sprite
            .SetBrush(&compositor.CreateHostBackdropBrush().ok()?)
            .ok()?;
        unsafe {
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_NOREDIRECTIONBITMAP,
                windows_sys::core::w!("STATIC"),
                std::ptr::null(),
                WS_POPUP,
                0,
                0,
                1,
                1,
                owner,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null(),
            );
            if hwnd.is_null() {
                return None;
            }
            native::disable_window_transitions(hwnd);
            let enabled = 1i32;
            let Ok(target) =
                interop.CreateDesktopWindowTarget(windows::Win32::Foundation::HWND(hwnd), true)
            else {
                DestroyWindow(hwnd);
                return None;
            };
            if DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_HOSTBACKDROPBRUSH as u32,
                (&enabled as *const i32).cast(),
                4,
            ) < 0
                || target.SetRoot(&sprite).is_err()
            {
                DestroyWindow(hwnd);
                return None;
            }
            Some(Self {
                hwnd,
                _target: target,
                sprite,
                rects: vec![],
                bounds: [0; 4],
            })
        }
    }
    fn place(
        &mut self,
        window: HWND,
        width: usize,
        height: usize,
        offset: usize,
        opacity: f32,
        rects: Vec<[i32; 4]>,
    ) -> bool {
        let mut parent = RECT::default();
        if rects.is_empty() || unsafe { GetWindowRect(window, &mut parent) } == 0 {
            return false;
        }
        let w = width as i32;
        let h = height as i32;
        let bounds = [parent.left, parent.top + offset as i32, w, h];
        if self.sprite.SetOpacity(opacity).is_err() {
            return false;
        }
        unsafe {
            if self.rects != rects {
                let n = rects.len() as i32;
                let mut data = vec![
                    [
                        size_of::<RGNDATAHEADER>() as i32,
                        RDH_RECTANGLES as i32,
                        n,
                        n * 16,
                    ],
                    [0, 0, w, h],
                ];
                data.extend(rects.iter().map(|&[x, y, w, h]| [x, y, x + w, y + h]));
                let region = ExtCreateRegion(
                    std::ptr::null(),
                    (data.len() * 16) as u32,
                    data.as_ptr().cast(),
                );
                if region.is_null() {
                    return false;
                }
                if SetWindowRgn(self.hwnd, region, 0) == 0 {
                    DeleteObject(region);
                    return false;
                }
                self.rects = rects;
            }
            if self.bounds != bounds {
                if self
                    .sprite
                    .SetSize(Vector2 {
                        X: w as f32,
                        Y: h as f32,
                    })
                    .is_err()
                    || SetWindowPos(
                        self.hwnd,
                        window,
                        bounds[0],
                        bounds[1],
                        w,
                        h,
                        SWP_NOACTIVATE | SWP_SHOWWINDOW,
                    ) == 0
                {
                    return false;
                }
                self.bounds = bounds;
            }
        }
        true
    }
}

impl Drop for Pane {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.hwnd);
        }
    }
}

#[test]
fn rounded_edges_have_the_same_transparency_as_the_center() {
    let mut pixels = [[0; 4]; 16 * 9];
    for (row, inset) in pixels.chunks_exact_mut(16).zip([5, 2, 1, 0, 0, 0, 1, 2, 5]) {
        row[inset..16 - inset].fill([0, 0, 0, 255]);
    }
    let rects = bands(&pixels, 16);
    assert!(rects.contains(&[0, 3, 16, 3]));
    assert_eq!(rects.iter().map(|r| r[3]).sum::<i32>(), 9);
    for [x, y, w, h] in rects {
        assert_eq!(2 * x + w, 16);
        for line in y..y + h {
            assert_ne!(pixels[(line * 16 + x) as usize][3], 0);
        }
    }
    Material {
        transparency: 40,
        blur: true,
    }
    .blend(&mut pixels);
    assert_eq!(pixels[0][3], 0);
    assert_eq!(pixels[5][3], 153);
    assert!(pixels[64..80].iter().all(|p| p[3] == 153));
}

#[test]
fn independent_materials() {
    let state = json!({"notchBlur":true,"notchTransparency":80,"searchTransparency":15});
    let notch = Material::read(&state, false);
    let search = Material::read(&state, true);
    assert!(notch.blur && !search.blur);
    assert_eq!((notch.transparency, search.transparency), (40, 15));
    let mut pixels = [[0; 4]; 48];
    pixels[16..32].fill([0, 0, 0, 255]);
    pixels[21] = [255; 4];
    notch.blend(&mut pixels);
    assert_eq!(pixels[16][3], 153);
    assert_eq!(pixels[21], [255; 4]);
    assert_eq!(bands(&pixels, 8), vec![[0, 2, 8, 2]]);
}
