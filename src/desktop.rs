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
    Access(access::Event),
}
impl From<access::Event> for Wake {
    fn from(e: access::Event) -> Self {
        Self::Access(e)
    }
}
struct Desktop {
    proxy: EventLoopProxy<Wake>,
    view: Option<View>,
    deadline: Option<Instant>,
    check_at: Instant,
    date: NaiveDate,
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
        let old = (self.app.open, self.app.page, self.app.picker);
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
        if self.app.hidden || (!old.0 && self.app.open) {
            self.outgoing = None;
        } else if self.app.motion
            && old.0
            && self.pixels.len() == w * h
            && old != (self.app.open, self.app.page, self.app.picker)
        {
            let direction = if self.app.open { self.app.dir } else { 0. };
            self.outgoing = Some((self.last, self.pixels.clone(), direction, old_opacity));
        }
        let rows = if !self.app.open && self.outgoing.is_none() {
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
                start.elapsed().as_secs_f32() / 0.135
            };
            if t >= 1. || previous.len() != w * h || !self.app.motion {
                self.outgoing = None;
            } else {
                let alpha = ((1. - t).powi(2) * 256.) as u32;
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
            if !surface.present(
                self.app.h,
                &self.pixels,
                self.app.shape,
                output.pixels_per_point,
                self.app.radius,
            ) {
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
            Wake::Frame(at) => at.max(v.last + v.app.frame_time),
            Wake::Access(e) => {
                match e.window_event {
                    access::WindowEvent::InitialTreeRequested => v.ctx.enable_accesskit(),
                    access::WindowEvent::ActionRequested(r) => {
                        v.state.on_accesskit_action_request(r)
                    }
                    access::WindowEvent::AccessibilityDeactivated => v.ctx.disable_accesskit(),
                }
                Instant::now()
            }
        };
        self.deadline = Some(self.deadline.map_or(deadline, |d| d.min(deadline)));
    }
    fn window_event(&mut self, el: &ActiveEventLoop, id: WindowId, e: WindowEvent) {
        let Some(v) = &mut self.view else { return };
        if v.window.id() != id {
            return;
        }
        let response = v.state.on_window_event(&v.window, &e);
        match e {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::RedrawRequested => {
                self.deadline = None;
                v.draw(el);
            }
            _ if response.repaint => v.window.request_redraw(),
            _ => {}
        }
    }
    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        let now = Instant::now();
        if now >= self.check_at {
            self.check_at = now + Duration::from_secs(2);
            let date = Local::now().date_naive();
            if let Some(v) = &mut self.view {
                let app = &v.app;
                let hidden = app.should_hide();
                if app.state["memorySaver"] != false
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
                if hidden != app.hidden
                    || app.motion != app.motion_enabled()
                    || (app.open && app.page == 0 && date != self.date)
                {
                    v.window.request_redraw();
                }
            }
            self.date = date;
        }
        if let Some(at) = self.deadline {
            if at <= Instant::now() {
                self.deadline = None;
                if let Some(v) = &self.view {
                    v.window.request_redraw();
                }
                el.set_control_flow(ControlFlow::Wait);
            } else {
                el.set_control_flow(ControlFlow::WaitUntil(at.min(self.check_at)));
            }
        } else {
            el.set_control_flow(ControlFlow::WaitUntil(self.check_at));
        }
    }
}
pub fn run() {
    let el = EventLoop::<Wake>::with_user_event().build().unwrap();
    let mut desktop = Desktop {
        proxy: el.create_proxy(),
        deadline: None,
        check_at: Instant::now() + Duration::from_secs(2),
        date: Local::now().date_naive(),
        view: None,
    };
    el.run_app(&mut desktop).unwrap();
}
