use super::*;
use egui_software_backend::{BufferMutRef, ColorFieldOrder, EguiSoftwareRender};
use egui_winit::{
    accesskit_winit as access,
    winit::{
        application::ApplicationHandler,
        event::WindowEvent,
        event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy},
        platform::windows::WindowAttributesExtWindows,
        window::{Window, WindowId, WindowLevel},
    },
};
enum Wake {
    Frame(Instant),
    SettingsFrame(WindowId, Instant),
    Access(access::Event),
}
impl From<access::Event> for Wake {
    fn from(e: access::Event) -> Self {
        Self::Access(e)
    }
}
struct Desktop {
    dock: Option<AuxWindow>,
    dock_edge: Option<dock::RevealEdge>,
    edge_at: Instant,
    search: Option<AuxWindow>,
    settings: Option<AuxWindow>,
    proxy: EventLoopProxy<Wake>,
    view: Option<View>,
    deadline: Option<Instant>,
    check_at: Instant,
    visibility_at: Instant,
    fullscreen_at: Instant,
    date: NaiveDate,
    startup_trim: bool,
}
struct AuxWindow {
    dock: Option<dock::Dock>,
    search: Option<launcher::Search>,
    surface: Option<surface::Surface>,
    window: Window,
    ctx: Context,
    state: egui_winit::State,
    renderer: EguiSoftwareRender,
    pixels: Vec<[u8; 4]>,
    section: usize,
    deadline: Option<Instant>,
    last: Instant,
}

#[derive(Clone, Copy, PartialEq)]
enum KindOfWindow {
    Settings,
    Search,
    Dock,
}
impl AuxWindow {
    fn new(
        el: &ActiveEventLoop,
        proxy: EventLoopProxy<Wake>,
        app: &App,
        kind: KindOfWindow,
    ) -> Option<Self> {
        use egui_winit::winit::{dpi::LogicalSize, window::Theme};
        let ctx = Context::default();
        let search =
            (kind == KindOfWindow::Search).then(|| launcher::Search::new(ctx.clone(), &app.state));
        let dock = (kind == KindOfWindow::Dock).then(dock::Dock::default);
        let attrs = if dock.is_some() {
            Window::default_attributes()
                .with_title("Ravenotch Dock")
                .with_no_redirection_bitmap(true)
                .with_inner_size(LogicalSize::new(dock::WIDTH, dock::HEIGHT))
                .with_decorations(false)
                .with_skip_taskbar(true)
                .with_window_level(WindowLevel::AlwaysOnTop)
        } else if let Some(search) = &search {
            Window::default_attributes()
                .with_title("Ravenotch Search")
                .with_no_redirection_bitmap(true)
                .with_inner_size(LogicalSize::new(launcher::WIDTH, search.height()))
                .with_decorations(false)
                .with_skip_taskbar(true)
                .with_window_level(WindowLevel::AlwaysOnTop)
        } else {
            Window::default_attributes()
                .with_title("Ravenotch Settings")
                .with_theme(Some(Theme::Dark))
                .with_inner_size(LogicalSize::new(888., 600.))
                .with_min_inner_size(LogicalSize::new(808., 440.))
        };
        let window = el.create_window(attrs.with_visible(false)).ok()?;
        if let Ok(RawWindowHandle::Win32(handle)) = window.window_handle().map(|h| h.as_raw()) {
            native::set_icon(handle.hwnd.get() as native::Handle);
            if let Some(search) = &search {
                native::disable_window_transitions(handle.hwnd.get() as native::Handle);
                let mut r = app.display().rect;
                let scale = window.scale_factor() as f32;
                let width = ((launcher::WIDTH * scale).round() as i32).min(r.right - r.left);
                let height = ((search.height() * scale).round() as i32).min(r.bottom - r.top);
                r.top = ((r.top + r.bottom - height) / 2 - (2. * app.centimeter).round() as i32)
                    .max(r.top);
                native::place(handle.hwnd.get() as native::Handle, r, width, height);
            }
        }
        theme::install(&ctx, app.motion);
        if dock.is_some() {
            ctx.style_mut(|s| s.visuals.text_cursor.blink = false);
        }
        let mut state = egui_winit::State::new(
            ctx.clone(),
            ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            None,
            None,
        );
        state.init_accesskit(el, &window, proxy.clone());
        let id = window.id();
        ctx.set_request_repaint_callback(move |req| {
            if let Some(at) = Instant::now().checked_add(req.delay) {
                let _ = proxy.send_event(Wake::SettingsFrame(id, at));
            }
        });
        Some(Self {
            dock,
            search,
            surface: None,
            window,
            ctx,
            state,
            renderer: EguiSoftwareRender::new(ColorFieldOrder::Bgra).with_caching(false),
            pixels: Vec::new(),
            section: 0,
            deadline: None,
            last: Instant::now(),
        })
    }

    fn show_search(&self) {
        if let Ok(RawWindowHandle::Win32(handle)) = self.window.window_handle().map(|h| h.as_raw())
        {
            native::show_search(handle.hwnd.get() as native::Handle);
            self.window.request_redraw();
        }
    }
    fn draw(&mut self, v: &mut View) -> bool {
        self.deadline = None;
        let Ok(RawWindowHandle::Win32(handle)) = self.window.window_handle().map(|h| h.as_raw())
        else {
            return false;
        };
        let hwnd = handle.hwnd.get() as native::Handle;
        if let Some(dock) = &mut self.dock {
            dock.position(hwnd, &v.app, self.window.scale_factor() as f32);
            self.ctx
                .style_mut(|s| s.animation_time = if v.app.motion { 0.2 } else { 0. });
        }
        let size = self.window.inner_size();
        let (w, h) = (size.width as usize, size.height as usize);
        if w == 0 || h == 0 {
            return self.search.is_none();
        }
        self.last = Instant::now();
        let raw = self.state.take_egui_input(&self.window);
        if let Some(search) = self.search.as_mut().filter(|s| s.closing) {
            let (progress, moving) = search.visibility.sample(self.last, true, v.app.motion);
            if !moving || self.pixels.len() != w * h {
                return false;
            }
            self.deadline = Some(self.last + Duration::from_millis(8));
            return self.surface.as_mut().is_some_and(|s| {
                s.size == (w, h)
                    && s.search(
                        hwnd,
                        &self.pixels,
                        self.ctx.pixels_per_point(),
                        search.bounds,
                        progress,
                        backdrop::Material::read(&v.app.state, true),
                    )
            });
        }
        let mut close = false;
        let output = self.ctx.run(raw, |ctx| {
            if let Some(dock) = &mut self.dock {
                let was_open = dock.drawer_open();
                dock.draw(ctx, hwnd, &mut v.app);
                if was_open != dock.drawer_open() {
                    if !was_open {
                        v.app.set_open(&v.ctx, false);
                        native::show_search(hwnd);
                    } else {
                        v.trimmed = false;
                        v.idle_since = Some(Instant::now());
                    }
                    v.window.request_redraw();
                    self.window.request_redraw();
                }
                return;
            }
            if let Some(search) = &mut self.search {
                if !search.closing && !search.draw(ctx, hwnd, &mut v.app.state) {
                    search.closing = true;
                }
                return;
            }
            close = ctx.input(|i| i.key_pressed(Key::Escape)) && !popup_open(ctx);
            v.app.settings_window(ctx, &v.ctx, &mut self.section);
        });
        if self.dock.as_ref().is_some_and(|d| d.sleeping.is_some()) {
            return false;
        }
        self.state
            .handle_platform_output(&self.window, output.platform_output);
        let prim = self.ctx.tessellate(output.shapes, output.pixels_per_point);
        let pixels = if let Some(dock) = &self.dock {
            if self.surface.as_ref().map(|s| s.size) != Some((w, h)) {
                self.surface = surface::Surface::new(w, h);
            }
            let Some(surface) = self.surface.as_mut() else {
                return false;
            };
            let pixels = surface.dock_pixels();
            // Clear directly to the dimmed desktop color to avoid a full-screen blend.
            pixels.fill([0, 0, 0, (188. * dock.drawer_progress).round() as u8]);
            pixels
        } else {
            self.pixels.resize(w * h, [0; 4]);
            &mut self.pixels[..]
        };
        let mut buf = BufferMutRef::new(pixels, w, h);
        self.renderer.render(
            &mut buf,
            &prim,
            &output.textures_delta,
            output.pixels_per_point,
        );
        if let Some(dock) = &self.dock {
            if !self.surface.as_mut().is_some_and(|s| {
                s.dock(
                    hwnd,
                    dock.blur_rect,
                    output.pixels_per_point,
                    dock.drawer_progress,
                )
            }) {
                return false;
            }
        } else if let Some(search) = &mut self.search {
            let (progress, moving) =
                search
                    .visibility
                    .sample(self.last, search.closing, v.app.motion);
            if moving {
                self.deadline = Some(self.last + Duration::from_millis(8));
            }
            if search.closing && !moving {
                return false;
            }
            if self.surface.as_ref().map(|s| s.size) != Some((w, h)) {
                self.surface = surface::Surface::new(w, h);
            }
            if !self.surface.as_mut().is_some_and(|s| {
                s.search(
                    hwnd,
                    &self.pixels,
                    output.pixels_per_point,
                    search.bounds,
                    progress,
                    backdrop::Material::read(&v.app.state, true),
                )
            }) {
                return false;
            }
        } else {
            surface::present_settings(hwnd, &self.pixels, w, h);
        }
        if v.app.state != v.app.last {
            if v.app.open && !v.app.pages().contains(&v.app.page) {
                v.app.go(&v.ctx, HOME, 1.);
            }
            v.app.persist();
            v.app.refresh_motion(&v.ctx);
            self.ctx
                .style_mut(|s| s.animation_time = if v.app.motion { 0.2 } else { 0. });
            v.window.request_redraw();
        }
        !close
    }
}
struct View {
    panes: [backdrop::Backdrop; 2],
    ctx: Context,
    window: Window,
    state: egui_winit::State,
    app: App,
    renderer: EguiSoftwareRender,
    pixels: Vec<[u8; 4]>,
    surface: Option<surface::Surface>,
    outgoing: Option<(Instant, Vec<[u8; 4]>, f32, f32)>,
    closing_preview: Option<(usize, Vec<[u8; 4]>)>,
    idle_since: Option<Instant>,
    trimmed: bool,
    last: Instant,
}
impl View {
    fn draw(&mut self, el: &ActiveEventLoop) {
        let size = self.window.inner_size();
        self.last = Instant::now();
        if size.width == 0 || size.height == 0 {
            return;
        }
        let old = (self.app.open, self.app.page);
        let old_usage = self.app.usage.height();
        let old_preview = self.app.notifications.height().or(old_usage);
        let old_opacity = self.app.opacity;
        let raw = self.state.take_egui_input(&self.window);
        let output = self.ctx.run(raw, |ctx| self.app.update(ctx));
        if self.app.open || self.app.opacity > 0. || self.app.island[3] > 0. {
            self.idle_since = None;
            self.trimmed = false;
        } else {
            self.idle_since.get_or_insert(self.last);
        }
        self.state
            .handle_platform_output(&self.window, output.platform_output);
        for cmd in &output.viewport_output[&ViewportId::ROOT].commands {
            match cmd {
                ViewportCommand::Close => el.exit(),
                ViewportCommand::Focus => self.window.focus_window(),
                _ => {}
            }
        }
        let prim = self.ctx.tessellate(output.shapes, output.pixels_per_point);
        let (w, h) = (size.width as usize, size.height as usize);
        if self.app.reveal == 0. || (!old.0 && self.app.open) {
            self.outgoing = None;
        } else if self.app.motion
            && old.0
            && self.pixels.len() == w * h
            && old != (self.app.open, self.app.page)
        {
            let direction = if self.app.open { self.app.dir } else { 0. };
            self.outgoing = Some((self.last, self.pixels.clone(), direction, old_opacity));
        }
        let progress = self.app.island[3];
        if progress <= 0.28
            || self.app.usage.open
            || self.app.wallpaper.active
            || self.app.notifications.height().is_some()
            || self.app.fullscreen
            || (old_usage.is_none()
                && (self.app.state["showDetails"] == false
                    || self.app.state["showBanners"] == false
                    || self.app.state["notifications"] != true))
        {
            self.closing_preview = None;
        } else if let Some(height) =
            old_preview.filter(|_| self.surface.as_ref().is_some_and(|s| s.size == (w, h)))
        {
            let start = (((COMPACT_HEIGHT + 8.) * output.pixels_per_point).round() as usize).min(h);
            let end = (start
                + (height.min(old_usage.unwrap_or(75.)) * output.pixels_per_point) as usize)
                .min(self.pixels.len() / w);
            if start < end {
                self.closing_preview = Some((w, self.pixels[start * w..end * w].to_vec()));
            }
        }
        let rows = if !self.app.open && self.outgoing.is_none() {
            surface::panel_rows(
                self.app.shape.y,
                self.app.island,
                output.pixels_per_point,
                h,
            )
            .max(1)
        } else {
            h
        };
        self.pixels.clear();
        self.pixels.resize(w * rows, [0, 0, 0, 255]);
        let mut buf = BufferMutRef::new(&mut self.pixels, w, rows);
        self.renderer.render(
            &mut buf,
            &prim,
            &output.textures_delta,
            output.pixels_per_point,
        );
        if let Some((width, pixels)) = &self.closing_preview {
            if *width == w {
                let top = ((COMPACT_HEIGHT + self.app.island[2]) * output.pixels_per_point).round()
                    as usize;
                let opacity = surface::island_opacity(progress);
                for (dst, src) in self.pixels[top.min(rows) * w..].iter_mut().zip(pixels) {
                    for c in 0..3 {
                        dst[c] = (src[c] as f32 * opacity) as u8;
                    }
                }
            }
        }
        if let Some((start, previous, direction, initial)) = &self.outgoing {
            let t = if *direction == 0. {
                1. - (self.app.opacity / initial.max(0.001)).clamp(0., 1.)
            } else {
                spring::ease(start.elapsed().as_secs_f32() / 0.25)
            };
            if t >= 1. || previous.len() != w * h || !self.app.motion {
                self.outgoing = None;
            } else {
                let alpha = ((1. - t) * 256.) as u32;
                let dx = (t * 24. * direction * output.pixels_per_point) as i32;
                let dy = if *direction == 0. {
                    (t * 26. * output.pixels_per_point) as usize
                } else {
                    0
                };
                let top = if *direction == 0. {
                    0
                } else {
                    (50. * output.pixels_per_point) as usize
                };
                for y in top..h.saturating_sub(dy) {
                    let src = (y + dy) * w + dx.max(0) as usize;
                    let dst = y * w + (-dx).max(0) as usize;
                    let n = w.saturating_sub(dx.unsigned_abs() as usize);
                    if n == 0 {
                        continue;
                    }
                    for (new, old) in self.pixels[dst..dst + n]
                        .iter_mut()
                        .zip(&previous[src..src + n])
                    {
                        for k in 0..3 {
                            new[k] = ((old[k] as u32 * alpha + new[k] as u32 * (256 - alpha)) >> 8)
                                as u8;
                        }
                    }
                }
                self.ctx.request_repaint();
            }
        }
        if self.surface.as_ref().map(|s| s.size) != Some((w, h)) {
            self.surface = surface::Surface::new(w, h);
        }
        if let Some(surface) = &mut self.surface {
            if !surface.present(
                &self.app,
                &self.pixels,
                output.pixels_per_point,
                &mut self.panes,
            ) {
                eprintln!("Layered window: {}", std::io::Error::last_os_error());
                el.exit();
            }
        } else {
            eprintln!("Unable to allocate the notch bitmap.");
            el.exit();
        }
        // Windows retains the uploaded image between isolated clock and quota updates.
        if self.trimmed
            && self.app.state["memorySaver"] != false
            && !self.app.compact_music()
            && !self.app.compact_timer()
            && self.outgoing.is_none()
            && self.app.reveal == 1.
            && rows == (COMPACT_HEIGHT * output.pixels_per_point).round() as usize
            && self.ctx.input(|i| i.pointer.hover_pos().is_none())
        {
            self.surface = None;
            self.pixels = Vec::new();
        }
    }
}
impl ApplicationHandler<Wake> for Desktop {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.view.is_some() {
            return;
        }
        let window = el
            .create_window(
                Window::default_attributes()
                    .with_title("Ravenotch")
                    .with_visible(false)
                    .with_decorations(false)
                    .with_skip_taskbar(true)
                    .with_active(false)
                    .with_window_level(WindowLevel::AlwaysOnTop)
                    .with_inner_size(egui_winit::winit::dpi::LogicalSize::new(
                        super::PANEL_WIDTH,
                        super::PANEL_HEIGHT,
                    )),
            )
            .unwrap();
        let ctx = Context::default();
        let proxy = self.proxy.clone();
        ctx.set_request_repaint_callback(move |req| {
            if let Some(d) = Instant::now().checked_add(req.delay) {
                let _ = proxy.send_event(Wake::Frame(d));
            }
        });
        let mut state = egui_winit::State::new(
            ctx.clone(),
            ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            None,
            None,
        );
        state.init_accesskit(el, &window, self.proxy.clone());
        let app = App::new(&window, ctx.clone());
        let mut v = View {
            panes: Default::default(),
            app,
            window,
            ctx,
            state,
            renderer: EguiSoftwareRender::new(ColorFieldOrder::Bgra).with_caching(false),
            pixels: vec![],
            surface: None,
            outgoing: None,
            closing_preview: None,
            idle_since: None,
            trimmed: false,
            last: Instant::now(),
        };
        v.draw(el);
        v.window.set_visible(true);
        v.window.request_redraw();
        self.view = Some(v);
    }
    fn user_event(&mut self, _: &ActiveEventLoop, e: Wake) {
        let Some(v) = &mut self.view else { return };
        let deadline = match e {
            Wake::SettingsFrame(id, at) => {
                if let Some(s) = self
                    .settings
                    .iter_mut()
                    .chain(self.search.iter_mut())
                    .chain(self.dock.iter_mut())
                    .find(|s| s.window.id() == id)
                {
                    let at = at.max(s.last + v.app.frame_time);
                    s.deadline = Some(s.deadline.map_or(at, |old| old.min(at)));
                }
                return;
            }
            Wake::Frame(at) => at.max(v.last + v.app.frame_time),
            Wake::Access(e) => {
                let (ctx, state) = if e.window_id == v.window.id() {
                    (&v.ctx, &mut v.state)
                } else if let Some(s) = self
                    .settings
                    .iter_mut()
                    .chain(self.search.iter_mut())
                    .chain(self.dock.iter_mut())
                    .find(|s| s.window.id() == e.window_id)
                {
                    s.window.request_redraw();
                    (&s.ctx, &mut s.state)
                } else {
                    return;
                };
                match e.window_event {
                    access::WindowEvent::InitialTreeRequested => ctx.enable_accesskit(),
                    access::WindowEvent::ActionRequested(r) => state.on_accesskit_action_request(r),
                    access::WindowEvent::AccessibilityDeactivated => ctx.disable_accesskit(),
                }
                Instant::now()
            }
        };
        self.deadline = Some(self.deadline.map_or(deadline, |d| d.min(deadline)));
    }
    fn window_event(&mut self, el: &ActiveEventLoop, id: WindowId, e: WindowEvent) {
        let Some(v) = &mut self.view else { return };
        let aux = if self.dock.as_ref().is_some_and(|s| s.window.id() == id) {
            &mut self.dock
        } else if self.search.as_ref().is_some_and(|s| s.window.id() == id) {
            &mut self.search
        } else {
            &mut self.settings
        };
        if let Some(s) = aux.as_mut().filter(|s| s.window.id() == id) {
            let settings =
                s.dock.is_none() && s.search.is_none() && matches!(e, WindowEvent::RedrawRequested);
            let response = s.state.on_window_event(&s.window, &e);
            match e {
                WindowEvent::CloseRequested => {
                    if let Some(dock) = &mut s.dock {
                        if dock.dismiss() {
                            s.window.request_redraw();
                            return;
                        }
                        v.app.state["dock"] = json!(false);
                        v.app.persist();
                    }
                    *aux = None
                }
                WindowEvent::Focused(false) if s.dock.is_some() => {
                    if let Some(dock) = &mut s.dock {
                        if dock.drawer_open() {
                            v.trimmed = false;
                            v.idle_since = Some(Instant::now());
                        }
                        dock.dismiss();
                        s.window.request_redraw();
                    }
                }
                WindowEvent::Focused(false) if s.search.is_some() => {
                    if let Some(search) = &mut s.search {
                        search.closing = true;
                    }
                    s.window.request_redraw();
                }
                WindowEvent::RedrawRequested => {
                    if !s.draw(v) {
                        if let Some(dock) = &s.dock {
                            self.dock_edge = dock.sleeping;
                            self.edge_at = Instant::now();
                        }
                        *aux = None;
                    }
                }
                _ if response.repaint => s.window.request_redraw(),
                _ => {}
            }
            if aux.is_none() {
                v.trimmed = false;
                v.idle_since = Some(Instant::now());
            }
            if settings {
                if let Some(dock) = &self.dock {
                    dock.window.request_redraw();
                }
            }
            return;
        }
        if v.window.id() != id {
            return;
        }
        let response = v.state.on_window_event(&v.window, &e);
        if matches!(e, WindowEvent::Focused(false))
            && v.app.usage.open
            && native::clicked_outside(v.app.h)
        {
            v.app.usage.open = false;
            v.window.request_redraw();
        }
        match e {
            WindowEvent::HoveredFile(_)
            | WindowEvent::HoveredFileCancelled
            | WindowEvent::DroppedFile(_) => v.window.request_redraw(),
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::RedrawRequested => {
                self.deadline = None;
                let error = v.app.notifications.error;
                let layout = v.app.layout;
                let checking = v.app.usage.checking();
                v.draw(el);
                if checking && !v.app.usage.checking() && !v.app.open {
                    v.trimmed = false;
                    v.idle_since = Some(Instant::now());
                }
                if std::mem::take(&mut v.app.search_requested) {
                    if let Some(s) = &mut self.search {
                        if let Some(search) = &mut s.search {
                            search.closing = !search.closing;
                            if !search.closing {
                                s.show_search();
                            }
                            s.window.request_redraw();
                        }
                    } else {
                        self.search =
                            AuxWindow::new(el, self.proxy.clone(), &v.app, KindOfWindow::Search)
                                .and_then(|mut s| s.draw(v).then_some(s));
                        if let Some(s) = &self.search {
                            s.show_search();
                        } else {
                            v.app.notice = "Could not open Search.".into();
                        }
                    }
                }
                if error != v.app.notifications.error
                    || layout != v.app.layout
                    || checking != v.app.usage.checking()
                {
                    if let Some(s) = &self.settings {
                        s.window.request_redraw();
                    }
                }
                if std::mem::take(&mut v.app.request_settings) {
                    if self.settings.is_none() {
                        self.settings =
                            AuxWindow::new(el, self.proxy.clone(), &v.app, KindOfWindow::Settings);
                    }
                    if let Some(s) = &mut self.settings {
                        if std::mem::take(&mut v.app.wallpaper_settings) {
                            s.section = settings::WALLPAPER;
                        }
                        s.window.set_minimized(false);
                        s.window.set_visible(true);
                        s.window.focus_window();
                        s.window.request_redraw();
                    } else {
                        v.app.notice = "Could not open Settings.".into();
                    }
                }
            }
            _ if response.repaint => v.window.request_redraw(),
            _ => {}
        }
    }
    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        let now = Instant::now();
        if self.startup_trim {
            if let Some(v) = &self.view {
                self.startup_trim = false;
                if v.app.state["memorySaver"] != false
                    && !v.app.open
                    && v.app.opacity == 0.
                    && v.app.island[3] == 0.
                {
                    native::release_idle_pages();
                }
            }
        }
        if now >= self.visibility_at {
            self.visibility_at = now + Duration::from_millis(250);
            if let Some(v) = &mut self.view {
                let app = &mut v.app;
                if self
                    .dock
                    .as_ref()
                    .and_then(|s| s.dock.as_ref())
                    .is_some_and(dock::Dock::drawer_open)
                {
                    app.last_hover = now;
                }
                if app.usage.open {
                    if native::clicked_outside(app.h) {
                        app.usage.open = false;
                        v.window.request_redraw();
                    }
                    self.visibility_at = now + Duration::from_millis(45);
                }
                let old = app.fullscreen;
                if now >= self.fullscreen_at {
                    let rect = App::monitor(&app.monitors, &app.state)
                        .map(|m| m.rect)
                        .unwrap_or_default();
                    app.fullscreen = native::fullscreen(app.h, rect);
                    self.fullscreen_at = now + Duration::from_millis(240);
                }
                if app.should_hide(v.ctx.pixels_per_point()) != app.hidden || old != app.fullscreen
                {
                    v.window.request_redraw();
                }
                if app.hidden && !app.fullscreen {
                    self.visibility_at = now + Duration::from_millis(65);
                }
            }
        }
        if now >= self.edge_at {
            self.edge_at = now + Duration::from_millis(250);
            if let Some(v) = &self.view {
                let app = &v.app;
                if app.state["dockAuto"] != true || app.state["dock"] == false {
                    self.dock_edge = None;
                }
                if app.state["dock"] == false || app.fullscreen {
                    self.dock = None;
                } else if self.dock.is_none() {
                    if let Some(edge) = self.dock_edge {
                        self.edge_at = now + Duration::from_millis(65);
                        if App::monitor(&app.monitors, &app.state)
                            .is_some_and(|display| edge.active(display, v.ctx.pixels_per_point()))
                        {
                            self.dock_edge = None;
                        }
                    }
                    if self.dock_edge.is_none() {
                        self.dock = AuxWindow::new(el, self.proxy.clone(), app, KindOfWindow::Dock);
                        if let Some(s) = &self.dock {
                            s.window.request_redraw();
                            if let Ok(RawWindowHandle::Win32(handle)) =
                                s.window.window_handle().map(|h| h.as_raw())
                            {
                                unsafe {
                                    use windows_sys::Win32::UI::WindowsAndMessaging::*;
                                    ShowWindow(
                                        handle.hwnd.get() as native::Handle,
                                        SW_SHOWNOACTIVATE,
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }
        if now >= self.check_at {
            self.check_at = now + Duration::from_secs(2);
            let date = Local::now().date_naive();
            if let Some(v) = &mut self.view {
                let app = &mut v.app;
                if app.state["hideTaskbar"] == true && !app.taskbar.sync(true) {
                    app.state["hideTaskbar"] = json!(false);
                    app.notice = "Could not keep the Windows taskbar hidden safely.".into();
                    v.window.request_redraw();
                }
                if app.state["memorySaver"] != false
                    && self.settings.is_none()
                    && self.search.is_none()
                    && v.outgoing.is_none()
                    && v.idle_since
                        .is_some_and(|t| t.elapsed() >= Duration::from_secs(2))
                {
                    if v.last.elapsed() >= Duration::from_millis(750) {
                        v.pixels = Vec::new();
                        v.surface = None;
                    } else if !v.trimmed {
                        v.pixels.shrink_to_fit();
                    }
                    if !v.trimmed {
                        v.trimmed = true;
                        native::release_idle_pages();
                    }
                }
                app.refresh_motion(&v.ctx);
                if app.open && app.page == 0 && date != self.date {
                    v.window.request_redraw();
                }
            }
            self.date = date;
        }
        let mut check_at = self.check_at.min(self.visibility_at).min(self.edge_at);
        for s in self
            .settings
            .iter_mut()
            .chain(self.search.iter_mut())
            .chain(self.dock.iter_mut())
        {
            if let Some(at) = s.deadline {
                if at <= Instant::now() {
                    s.deadline = None;
                    s.window.request_redraw();
                } else {
                    check_at = check_at.min(at);
                }
            }
        }
        if let Some(at) = self.deadline {
            if at <= Instant::now() {
                self.deadline = None;
                if let Some(v) = &self.view {
                    v.window.request_redraw();
                }
                el.set_control_flow(ControlFlow::Wait);
            } else {
                el.set_control_flow(ControlFlow::WaitUntil(at.min(check_at)));
            }
        } else {
            el.set_control_flow(ControlFlow::WaitUntil(check_at));
        }
    }
}
pub fn run() {
    let el = EventLoop::<Wake>::with_user_event().build().unwrap();
    let mut desktop = Desktop {
        dock: None,
        dock_edge: None,
        edge_at: Instant::now(),
        search: None,
        settings: None,
        proxy: el.create_proxy(),
        deadline: None,
        check_at: Instant::now() + Duration::from_secs(2),
        visibility_at: Instant::now(),
        fullscreen_at: Instant::now(),
        date: Local::now().date_naive(),
        view: None,
        startup_trim: true,
    };
    el.run_app(&mut desktop).unwrap();
}
