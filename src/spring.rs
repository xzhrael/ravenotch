use std::{f64::consts::TAU, time::Instant};

#[derive(Clone, Copy, Default)]
struct Spring {
    position: f64,
    velocity: f64,
    target: f64,
}

impl Spring {
    fn advance(&mut self, dt: f64, opening: bool) {
        let x = self.position - self.target;
        let v = self.velocity;
        if x == 0. && v == 0. {
            return;
        }
        let (response, damping) = if opening { (0.40, 0.80) } else { (0.35, 1.0) };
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
        for ((axis, target), epsilon) in self
            .axes
            .iter_mut()
            .zip(targets)
            .zip([0.05, 0.05, 0.01, 0.001])
        {
            if let Some(last) = previous {
                // Time before the input belongs to the previous destination.
                axis.advance(now.duration_since(last).as_secs_f64(), self.opening);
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
