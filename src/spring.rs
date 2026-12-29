use std::{f64::consts::TAU, time::Instant};

#[derive(Clone, Copy, Default)]
struct Spring {
    position: f64,
    velocity: f64,
    target: f64,
}

impl Spring {
    fn advance(&mut self, dt: f64, opening: bool) {
        let (response, damping) = if opening { (0.37, 0.84) } else { (0.30, 1.) };
        self.step(dt, response, damping);
    }

    fn step(&mut self, dt: f64, response: f64, damping: f64) {
        let x = self.position - self.target;
        let v = self.velocity;
        if x == 0. && v == 0. {
            return;
        }
        let omega = TAU / response;
        let decay = omega * damping;
        let envelope = (-decay * dt).exp();
        let (cos, sin_over_freq) = if damping == 1. {
            (1., dt)
        } else {
            let freq = omega * (1. - damping * damping).sqrt();
            let (sin, cos) = (freq * dt).sin_cos();
            (cos, sin / freq)
        };
        self.position = self.target + envelope * (x * cos + (v + decay * x) * sin_over_freq);
        self.velocity = envelope * (v * cos - (decay * v + omega * omega * x) * sin_over_freq);
    }
}

#[derive(Default)]
pub struct Visibility {
    axis: Spring,
    last: Option<Instant>,
}

impl Visibility {
    pub fn revealing(now: Instant) -> Self {
        Self {
            axis: Spring {
                target: 1.,
                ..Default::default()
            },
            last: Some(now),
        }
    }

    pub fn sample(&mut self, now: Instant, hidden: bool, motion: bool) -> (f32, bool) {
        let axis = &mut self.axis;
        let last = self.last.replace(now);
        if let Some(last) = last {
            let response = if axis.target == 0. { 0.19 } else { 0.29 };
            axis.step(now.duration_since(last).as_secs_f64(), response, 1.);
        }
        axis.target = if hidden { 0. } else { 1. };
        let moving = motion
            && last.is_some()
            && ((axis.position - axis.target).abs() > 0.002 || axis.velocity.abs() > 0.07);
        if !moving {
            axis.position = axis.target;
            axis.velocity = 0.;
        }
        (axis.position as f32, moving)
    }
}

pub fn ease(t: f32) -> f32 {
    1. - (1. - t.clamp(0., 1.)).powi(3)
}

pub fn track(ctx: &egui::Context, id: egui::Id, target: f32) -> f32 {
    let now = Instant::now();
    let motion = ctx.style().animation_time > 0.;
    let mut axis = ctx
        .memory(|m| m.data.get_temp::<(Spring, Instant)>(id))
        .map(|(mut axis, last)| {
            axis.step(now.duration_since(last).as_secs_f64(), 0.245, 0.87);
            axis
        })
        .unwrap_or(Spring {
            position: target.into(),
            ..Default::default()
        });
    axis.target = target.into();
    if !motion || ((axis.target - axis.position).abs() < 0.002 && axis.velocity.abs() < 0.05) {
        axis.position = axis.target;
        axis.velocity = 0.;
    } else {
        ctx.request_repaint();
    }
    ctx.memory_mut(|m| m.data.insert_temp(id, (axis, now)));
    axis.position as f32
}

#[derive(Default)]
pub struct Panel {
    axes: [Spring; 4],
    last: Option<Instant>,
    opening: bool,
}

impl Panel {
    pub fn sample(
        &mut self,
        now: Instant,
        targets: [f32; 4],
        open: bool,
        motion: bool,
    ) -> ([f32; 4], bool) {
        let previous = self.last.replace(now);
        let mut moving = false;
        for (i, ((axis, target), epsilon)) in self
            .axes
            .iter_mut()
            .zip(targets)
            .zip([0.05, 0.05, 0.01, 0.001])
            .enumerate()
        {
            if let Some(last) = previous {
                // Time before the input belongs to the previous destination.
                let dt = now.duration_since(last).as_secs_f64();
                match (i, self.opening) {
                    (0, true) => axis.step(dt, 0.29, 0.92),
                    (1, true) => axis.step(dt, 0.41, 0.76),
                    (2, true) => axis.step(dt, 0.32, 0.68),
                    (0, false) => axis.step(dt, 0.34, 0.91),
                    (1, false) => axis.step(dt, 0.26, 1.),
                    _ => axis.advance(dt, self.opening),
                }
            }
            axis.target = target.into();
            if !motion
                || previous.is_none()
                || ((axis.position - axis.target).abs() < epsilon
                    && axis.velocity.abs() < epsilon * 15.)
            {
                axis.position = axis.target;
                axis.velocity = 0.;
            } else {
                moving = true;
            }
        }
        self.opening = open;
        (self.axes.map(|axis| axis.position as f32), moving)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    const MINI: [f32; 4] = [166., 34., 20., 0.];
    const FULL: [f32; 4] = [558., 450., 32., 1.];

    #[test]
    fn expansion_leads_with_width_and_collapses_height_first() {
        let mut panel = Panel::default();
        let now = Instant::now();
        panel.sample(now, MINI, false, true);
        panel.sample(now, FULL, true, true);
        let (v, _) = panel.sample(now + Duration::from_millis(80), FULL, true, true);
        let fraction = |v: [f32; 4], i: usize| (v[i] - MINI[i]) / (FULL[i] - MINI[i]);
        assert!(fraction(v, 0) > fraction(v, 1));
        let end = now + Duration::from_secs(1);
        panel.sample(end, MINI, false, true);
        let (v, _) = panel.sample(end + Duration::from_millis(80), MINI, false, true);
        assert!(fraction(v, 1) < fraction(v, 0));
    }

    #[test]
    fn drawer_opens_from_rest_and_closes_faster() {
        let start = Instant::now();
        let mut v = Visibility::revealing(start);
        assert_eq!(v.sample(start, false, true), (0., true));
        let dt = Duration::from_millis(75);
        let (opening, moving) = v.sample(start + dt, false, true);
        assert!(moving && (0.1..0.9).contains(&opening));
        let end = start + Duration::from_millis(500);
        assert_eq!(v.sample(end, false, true), (1., false));
        v.sample(end, true, true);
        let (closing, moving) = v.sample(end + dt, true, true);
        assert!(moving && closing > 0. && closing < 1. - opening);
        assert_eq!(
            v.sample(end + Duration::from_millis(300), true, true),
            (0., false)
        );
        let mut reduced = Visibility::revealing(start);
        assert_eq!(reduced.sample(start, false, false), (1., false));
        assert_eq!(reduced.sample(start, true, false), (0., false));
    }

    #[test]
    fn visibility_reverses_without_jumping() {
        let mut v = Visibility::default();
        let now = Instant::now();
        assert_eq!(v.sample(now, false, true), (1., false));
        assert_eq!(v.sample(now, true, true), (1., true));
        let mid = now + Duration::from_millis(70);
        let (x, _) = v.sample(mid, true, true);
        assert!(x > 0. && x < 1.);
        assert_eq!(v.sample(mid, false, true), (x, true));
        assert_eq!(
            v.sample(mid + Duration::from_secs(1), false, true),
            (1., false)
        );
        assert_eq!(
            v.sample(mid + Duration::from_secs(1), true, false),
            (0., false)
        );
    }

    #[test]
    fn same_trajectory_at_different_frame_rates() {
        for open in [true, false] {
            let mut reference = Spring {
                position: 0.,
                velocity: 0.,
                target: 1.,
            };
            let start = reference;
            reference.advance(0.25, open);
            for fps in [24, 60, 120, 144, 240] {
                let mut sampled = start;
                for _ in 0..fps / 4 {
                    sampled.advance(1. / fps as f64, open);
                }
                assert!((reference.position - sampled.position).abs() < 1e-10);
                assert!((reference.velocity - sampled.velocity).abs() < 1e-10);
            }
        }
    }

    #[test]
    fn interruptions_preserve_velocity_and_settle() {
        let mut panel = Panel::default();
        let mut now = Instant::now();
        assert_eq!(panel.sample(now, MINI, false, true), (MINI, false));
        for i in 0..40 {
            let open = i % 2 == 0;
            let target = if open { FULL } else { MINI };
            let before = panel.axes;
            panel.sample(now, target, open, true);
            for (prev, axis) in before.iter().zip(panel.axes) {
                assert_eq!(prev.position, axis.position);
                assert_eq!(prev.velocity, axis.velocity);
            }
            now += Duration::from_millis(75);
            assert!(panel.sample(now, target, open, true).1);
        }
        now += Duration::from_secs(2);
        assert_eq!(panel.sample(now, MINI, false, true), (MINI, false));
        assert_eq!(panel.sample(now, FULL, true, true), (MINI, true));
        assert_eq!(panel.sample(now, FULL, true, false), (FULL, false));
    }
}
