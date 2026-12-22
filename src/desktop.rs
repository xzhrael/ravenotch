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
    settings: Option<SettingsWindow>,
    proxy: EventLoopProxy<Wake>,
    view: Option<View>,
    deadline: Option<Instant>,
    check_at: Instant,
    visibility_at: Instant,
    fullscreen_at: Instant,
    date: NaiveDate,
}
struct SettingsWindow {
    window: Window,
    ctx: Context,
    state: egui_winit::State,
    renderer: EguiSoftwareRender,
    pixels: Vec<[u8; 4]>,
    section: usize,
    deadline: Option<Instant>,
    last: Instant,
}

impl SettingsWindow {
    fn new(el: &ActiveEventLoop, proxy: EventLoopProxy<Wake>, motion: bool) -> Option<Self> {
        use egui_winit::winit::{dpi::LogicalSize, window::Theme};
        let window = el
            .create_window(
                Window::default_attributes()
                    .with_title("Ravenotch Settings")
                    .with_theme(Some(Theme::Dark))
                    .with_inner_size(LogicalSize::new(888., 600.))
                    .with_min_inner_size(LogicalSize::new(808., 440.))
                    .with_visible(false),
            )
            .ok()?;
        let ctx = Context::default();
        if let Ok(RawWindowHandle::Win32(handle)) = window.window_handle().map(|h| h.as_raw()) {
            native::set_icon(handle.hwnd.get() as native::Handle);
        }
        theme::install(&ctx, motion);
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
            window,
            ctx,
            state,
            renderer: EguiSoftwareRender::new(ColorFieldOrder::Bgra),
            pixels: Vec::new(),
            section: 0,
            deadline: None,
            last: Instant::now(),
        })
    }

    fn draw(&mut self, v: &mut View) -> bool {
        self.deadline = None;
        let size = self.window.inner_size();
        let (w, h) = (size.width as usize, size.height as usize);
        if w == 0 || h == 0 {
            return true;
        }
        self.last = Instant::now();
        let raw = self.state.take_egui_input(&self.window);
        let mut close = false;
        let output = self.ctx.run(raw, |ctx| {
            close = ctx.input(|i| i.key_pressed(Key::Escape)) && !popup_open(ctx);
            v.app.settings_window(ctx, &v.ctx, &mut self.section);
        });
        self.state
            .handle_platform_output(&self.window, output.platform_output);
        let prim = self.ctx.tessellate(output.shapes, output.pixels_per_point);
        self.pixels.resize(w * h, [0; 4]);
        let mut buf = BufferMutRef::new(&mut self.pixels, w, h);
        self.renderer.render(
            &mut buf,
            &prim,
            &output.textures_delta,
            output.pixels_per_point,
        );
        if let Ok(RawWindowHandle::Win32(handle)) = self.window.window_handle().map(|h| h.as_raw())
        {
            surface::present_settings(handle.hwnd.get() as native::Handle, &self.pixels, w, h);
        }
        if v.app.state != v.app.last {
            if v.app.open && !v.app.pages().contains(&v.app.page) {
                v.app.go(&v.ctx, HOME, 1.);
            }
            v.app.persist();
            self.ctx
                .style_mut(|s| s.animation_time = if v.app.motion_enabled() { 0.2 } else { 0. });
            v.window.request_redraw();
        }
        !close
    }
}
struct View {
    ctx: Context,
    window: Window,
    state: egui_winit::State,
    app: App,
    renderer: EguiSoftwareRender,
    pixels: Vec<[u8; 4]>,
    surface: Option<surface::Surface>,
    outgoing: Option<(Instant, Vec<[u8; 4]>, f32, f32)>,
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
        let expanded = |app: &App| app.open || app.notifications.height().is_some();
        let old = (expanded(&self.app), self.app.page, self.app.picker);
        let old_opacity = self.app.opacity;
        let raw = self.state.take_egui_input(&self.window);
        let output = self.ctx.run(raw, |ctx| self.app.update(ctx));
        if self.app.open || self.app.opacity > 0. {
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
        if self.app.reveal == 0. || (!old.0 && expanded(&self.app)) {
            self.outgoing = None;
        } else if self.app.motion
            && old.0
            && self.pixels.len() == w * h
            && old != (expanded(&self.app), self.app.page, self.app.picker)
        {
            let direction = if self.app.open { self.app.dir } else { 0. };
            self.outgoing = Some((self.last, self.pixels.clone(), direction, old_opacity));
        }
        let rows = if !expanded(&self.app) && self.outgoing.is_none() {
            (self.app.shape.y.ceil() as usize).clamp(1, h)
        } else {
            h
        };
        self.pixels.resize(w * rows, [0; 4]);
        self.pixels.fill([0, 0, 0, 255]);
        let mut buf = BufferMutRef::new(&mut self.pixels, w, rows);
        self.renderer.render(
            &mut buf,
            &prim,
            &output.textures_delta,
            output.pixels_per_point,
        );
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
                let dx = (t * 8. * direction * output.pixels_per_point) as i32;
                let dy = if *direction == 0. {
                    (t * 8. * output.pixels_per_point) as usize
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
            if !surface.present(&self.app, &self.pixels, output.pixels_per_point) {
                eprintln!("Layered window: {}", std::io::Error::last_os_error());
                el.exit();
            }
        } else {
            eprintln!("Unable to allocate the notch bitmap.");
            el.exit();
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
            app,
            window,
            ctx,
            state,
            renderer: EguiSoftwareRender::new(ColorFieldOrder::Bgra),
            pixels: vec![],
            surface: None,
            outgoing: None,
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
                if let Some(s) = self.settings.as_mut().filter(|s| s.window.id() == id) {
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
                    .as_mut()
                    .filter(|s| s.window.id() == e.window_id)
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
        if let Some(s) = self.settings.as_mut().filter(|s| s.window.id() == id) {
            let response = s.state.on_window_event(&s.window, &e);
            match e {
                WindowEvent::CloseRequested => self.settings = None,
                WindowEvent::RedrawRequested => {
                    if !s.draw(v) {
                        self.settings = None;
                    }
                }
                _ if response.repaint => s.window.request_redraw(),
                _ => {}
            }
            return;
        }
        if v.window.id() != id {
            return;
        }
        let response = v.state.on_window_event(&v.window, &e);
        match e {
            WindowEvent::HoveredFile(_)
            | WindowEvent::HoveredFileCancelled
            | WindowEvent::DroppedFile(_) => v.window.request_redraw(),
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::RedrawRequested => {
                self.deadline = None;
                let error = v.app.notifications.error;
                let layout = v.app.layout;
                v.draw(el);
                if error != v.app.notifications.error || layout != v.app.layout {
                    if let Some(s) = &self.settings {
                        s.window.request_redraw();
                    }
                }
                if std::mem::take(&mut v.app.request_settings) {
                    if self.settings.is_none() {
                        self.settings = SettingsWindow::new(el, self.proxy.clone(), v.app.motion);
                    }
                    if let Some(s) = &self.settings {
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
        if now >= self.visibility_at {
            self.visibility_at = now + Duration::from_millis(250);
            if let Some(v) = &mut self.view {
                let app = &mut v.app;
                let old = app.fullscreen;
                if now >= self.fullscreen_at {
                    app.fullscreen = native::fullscreen(app.h, app.display().rect);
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
        if now >= self.check_at {
            self.check_at = now + Duration::from_secs(2);
            let date = Local::now().date_naive();
            if let Some(v) = &mut self.view {
                let app = &v.app;
                if app.state["memorySaver"] != false
                    && self.settings.is_none()
                    && v.outgoing.is_none()
                    && v.idle_since
                        .is_some_and(|t| t.elapsed() >= Duration::from_secs(8))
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
                if app.motion != app.motion_enabled()
                    || (app.open && app.page == 0 && date != self.date)
                {
                    v.window.request_redraw();
                }
            }
            self.date = date;
        }
        let mut check_at = self.check_at.min(self.visibility_at);
        if let Some(s) = &mut self.settings {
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
        settings: None,
        proxy: el.create_proxy(),
        deadline: None,
        check_at: Instant::now() + Duration::from_secs(2),
        visibility_at: Instant::now(),
        fullscreen_at: Instant::now(),
        date: Local::now().date_naive(),
        view: None,
    };
    el.run_app(&mut desktop).unwrap();
}
