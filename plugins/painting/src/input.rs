//! Allocation-free, timestamp-based pen/mouse filtering, independent of Windows.
use crate::Brush;

#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub x: f32,
    pub y: f32,
    pub pressure: f32,
    pub time: u32,
}
#[derive(Clone, Copy)]
pub struct Dynamics {
    pub size: bool,
    pub opacity: bool,
    pub gamma: f32,
    pub minimum: f32,
    pub minimum_opacity: f32,
}
impl Default for Dynamics {
    fn default() -> Self {
        Self {
            size: true,
            opacity: false,
            gamma: 1.,
            minimum: 0.08,
            minimum_opacity: 0.,
        }
    }
}
impl Dynamics {
    #[cfg(test)]
    fn apply(self, brush: Brush, pressure: f32) -> Brush {
        self.apply_response(brush, pressure, None)
    }

    pub fn apply_response(
        self,
        mut brush: Brush,
        pressure: f32,
        response: Option<&micopi_plugin_api::PressureResponse>,
    ) -> Brush {
        let p = pressure.clamp(0., 1.);
        let p = if !self.size && !self.opacity {
            p
        } else if let Some(curve) = response {
            curve.sample(p)
        } else if self.gamma == 1. {
            p
        } else {
            p.powf(self.gamma.clamp(0.25, 4.))
        };
        if self.size {
            brush.radius *= self.minimum + (1. - self.minimum) * p;
        }
        if self.opacity {
            brush.opacity *= self.minimum_opacity + (1. - self.minimum_opacity) * p;
        }
        // A valid zero-pressure sample must never deposit paint.
        if pressure <= 0. {
            brush.opacity = 0.;
        }
        brush
    }
}

pub struct Stabilizer {
    filtered: Option<Sample>,
    raw: Option<Sample>,
    speed: f32,
    adaptive: bool,
    velocity: [f32; 2],
}
impl Default for Stabilizer {
    fn default() -> Self {
        Self {
            filtered: None,
            raw: None,
            speed: 0.,
            adaptive: false,
            velocity: [0.; 2],
        }
    }
}
fn alpha(cutoff: f32, dt: f32) -> f32 {
    let t = std::f32::consts::TAU * cutoff * dt;
    t / (1. + t)
}
impl Stabilizer {
    pub fn set_adaptive(&mut self, enabled: bool) {
        self.adaptive = enabled;
    }
    pub fn adaptive(&self) -> bool {
        self.adaptive
    }

    fn adaptive_alpha(
        &mut self,
        s: Sample,
        raw: Sample,
        old: Sample,
        dt: f32,
        strength: f32,
    ) -> f32 {
        if strength == 0. {
            return 1.;
        }
        // Alternating pen noise largely cancels in the signed velocity
        // estimate. Fast coherent motion raises the cutoff, while a bound on
        // trailing distance handles sudden starts, sharp turns and long gaps.
        let k = alpha(12., dt);
        self.velocity[0] += k * ((s.x - raw.x) / dt - self.velocity[0]);
        self.velocity[1] += k * ((s.y - raw.y) / dt - self.velocity[1]);
        let speed = self.velocity[0].hypot(self.velocity[1]);
        let cutoff =
            1.5 + (1. - strength) * 18. + (speed - 50.).max(0.) * 0.038 * (1. - 0.65 * strength);
        let distance = (s.x - old.x).hypot(s.y - old.y);
        let limit = strength * (2.2 + 0.003 * speed);
        if distance <= limit {
            alpha(cutoff, dt)
        } else {
            alpha(cutoff, dt).max(1. - limit / distance)
        }
    }
    pub fn reset(&mut self, s: Sample) -> Sample {
        self.filtered = Some(s);
        self.raw = Some(s);
        self.speed = 0.;
        self.velocity = [0.; 2];
        s
    }
    pub fn push(&mut self, s: Sample, strength: f32) -> Sample {
        let old = match self.filtered {
            Some(s) => s,
            None => return self.reset(s),
        };
        let raw = self.raw.unwrap();
        let dt = (s.time.wrapping_sub(raw.time) as f32 / 1000.)
            .max(0.001)
            .min(0.05);
        let strength = strength.max(0.).min(1.);
        let a = if self.adaptive {
            self.adaptive_alpha(s, raw, old, dt, strength)
        } else if strength == 0. {
            1.
        } else {
            let velocity = (s.x - raw.x).hypot(s.y - raw.y) / dt;
            self.speed += alpha(10., dt) * (velocity - self.speed);
            alpha(
                1.5 + (1. - strength) * 18. + self.speed * 0.035 * (1. - strength * 0.75),
                dt,
            )
        };
        // Preserve the first measured pressure after a tablet's empty Down.
        // Smooth small fluctuations, but don't carry a thick mark into a
        // light flick. Limit the excess to six points and half the new force.
        let pressure = if strength == 0. || raw.pressure == 0. || s.pressure == 0. {
            s.pressure
        } else {
            let smoothed = old.pressure + (s.pressure - old.pressure) * alpha(20., dt);
            smoothed.min(s.pressure + (0.5 * s.pressure).min(0.06))
        };
        let filtered = Sample {
            x: old.x + (s.x - old.x) * a,
            y: old.y + (s.y - old.y) * a,
            pressure,
            time: s.time,
        };
        self.filtered = Some(filtered);
        self.raw = Some(s);
        filtered
    }
    /// Reach the last actual contact on release, without a delayed drawing loop.
    pub fn finish(&mut self) -> Option<Sample> {
        let raw = self.raw.take();
        self.filtered = None;
        self.speed = 0.;
        raw
    }
    pub fn cancel(&mut self) {
        self.raw = None;
        self.filtered = None;
        self.speed = 0.;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn s(x: f32, y: f32, time: u32) -> Sample {
        Sample {
            x,
            y,
            pressure: 0.6,
            time,
        }
    }
    #[test]
    fn adaptive_response_limits_trailing_without_losing_slow_line_smoothing() {
        fn measure(adaptive: bool, dt: u32, strength: f32) -> (f32, f32) {
            let mut f = Stabilizer::default();
            f.set_adaptive(adaptive);
            let start = u32::MAX - 100;
            f.reset(s(0., 0., start));
            let mut slow = 0.;
            let mut fast = 0.;
            let mut previous = 0.;
            let mut last = s(0., 0., start);
            for i in 1..=192 {
                let speed = if i <= 96 { 18. } else { 1200. };
                let x = last.x + speed * dt as f32 * 0.001;
                let noise = if i > 96 {
                    0.
                } else if i % 2 == 0 {
                    0.55
                } else {
                    -0.55
                };
                last = s(x, noise, start.wrapping_add(i * dt));
                let filtered = f.push(last, strength);
                assert!(filtered.x >= previous && filtered.x <= x + 0.001);
                previous = filtered.x;
                if i > 32 && i <= 96 {
                    slow += filtered.y * filtered.y;
                }
                if i > 128 {
                    fast += x - filtered.x;
                }
            }
            let end = f.finish().unwrap();
            assert_eq!(
                (end.x, end.y, end.pressure),
                (last.x, last.y, last.pressure)
            );
            assert!(f.finish().is_none());
            ((slow / 64.).sqrt(), fast / 64.)
        }
        for dt in [1, 4, 8, 16] {
            for strength in [0.35, 0.75, 1.] {
                let (slow, fast) = measure(false, dt, strength);
                let (quiet, lag) = measure(true, dt, strength);
                println!("dt={dt}ms strength={strength} jitter RMS {slow:.4} -> {quiet:.4} px, trailing {fast:.3} -> {lag:.3} px");
                assert!(quiet <= slow + 0.001);
                assert!(lag < fast && lag <= strength * 5.81 + 0.01);
            }
        }
    }

    #[test]
    fn adaptive_response_preserves_pressure_across_wrap_pause_and_corner() {
        let mut a = Stabilizer::default();
        let mut b = Stabilizer::default();
        b.set_adaptive(true);
        for (i, t) in [u32::MAX - 5, 0, 0, 8, 68, 76, 88, 96]
            .into_iter()
            .enumerate()
        {
            let p = Sample {
                pressure: [0., 0.9, 0.95, 0.3, 0.01, 0., 0.8, 0.35][i],
                ..s(
                    if i < 4 { i as f32 * 18. } else { 54. },
                    if i >= 4 { 18. * (i - 3) as f32 } else { 0. },
                    t,
                )
            };
            let classic = a.push(p, 0.6);
            let filtered = b.push(p, 0.6);
            assert_eq!(filtered.pressure, classic.pressure);
            assert!(filtered.x <= 54.001 && filtered.y <= p.y + 0.001);
        }
        b.cancel();
        let first = b.push(s(1., 2., 100), 0.7);
        assert_eq!((first.x, first.y), (1., 2.));
        let raw = b.push(s(21., 15., 104), 0.);
        assert_eq!((raw.x, raw.y), (21., 15.));
    }

    #[test]
    fn pressure_onset_and_release_follow_the_tip_without_disabling_jitter_filtering() {
        let sample = |pressure, time| Sample {
            pressure,
            ..s(0., 0., time)
        };
        for strength in [0., 0.35, 1.] {
            for dt in [1, 4, 8, 16] {
                let mut filter = Stabilizer::default();
                filter.reset(sample(0., 0));
                assert_eq!(filter.push(sample(0.8, dt), strength).pressure, 0.8);
                let steady = filter.push(sample(0.78, dt * 2), strength).pressure;
                let falling = filter.push(sample(0.35, dt * 3), strength).pressure;
                let flick = filter.push(sample(0.04, dt * 4), strength).pressure;
                if strength == 0. {
                    assert_eq!((steady, falling, flick), (0.78, 0.35, 0.04));
                } else {
                    assert!(steady > 0.78 && steady < 0.8);
                    assert!((0.35..=0.41).contains(&falling));
                    assert!((0.04..=0.06).contains(&flick));
                }
                assert_eq!(filter.finish().unwrap().pressure, 0.04);
            }
        }
    }

    #[test]
    fn pressure_size_and_opacity_share_the_curve_but_keep_their_own_floors() {
        let b = Brush {
            radius: 16.,
            opacity: 0.8,
            hardness: 1.,
            color: 0,
            erase: false,
        };
        for gamma in [0.25, 0.65, 1., 1.7, 4.] {
            let d = Dynamics {
                size: true,
                opacity: true,
                gamma,
                minimum: 0.1,
                minimum_opacity: 0.3,
            };
            for p in [0.01_f32, 0.25, 0.75, 1.] {
                let mark = d.apply(b, p);
                let k = p.powf(gamma);
                assert_eq!(mark.radius, b.radius * (0.1 + 0.9 * k));
                assert_eq!(mark.opacity, b.opacity * (0.3 + 0.7 * k));
            }
            assert_eq!(d.apply(b, 0.).opacity, 0.);
        }
    }

    #[test]
    fn off_is_exact_and_endpoint_is_preserved() {
        let mut f = Stabilizer::default();
        f.reset(s(0., 0., 0));
        let q = f.push(s(10., 20., 8), 0.);
        assert_eq!((q.x, q.y), (10., 20.));
        let q = f.finish().unwrap();
        assert_eq!((q.x, q.y), (10., 20.));
        assert!(f.finish().is_none());
    }
    #[test]
    fn reduces_slow_jitter() {
        let mut f = Stabilizer::default();
        f.reset(s(0., 0., 0));
        let mut energy = 0.;
        for i in 1..200 {
            let q = f.push(
                s(i as f32 * 0.05, if i % 2 == 0 { 1. } else { -1. }, i * 4),
                0.8,
            );
            energy += q.y * q.y;
        }
        assert!(energy < 20., "{}", energy);
    }
    #[test]
    fn timestamps_wrap_and_cancel() {
        let mut f = Stabilizer::default();
        f.reset(s(0., 0., u32::MAX - 2));
        let q = f.push(s(1., 1., 2), 1.);
        assert!(q.x.is_finite());
        f.cancel();
        assert!(f.finish().is_none());
    }
    #[test]
    fn dynamics_endpoints() {
        let b = Brush {
            radius: 20.,
            opacity: 0.8,
            hardness: 1.,
            color: 0,
            erase: false,
        };
        let d = Dynamics::default();
        assert_eq!(d.apply(b, 1.).radius, 20.);
        assert!(d.apply(b, 0.1).radius < 5.);
        assert_eq!(d.apply(b, 0.).opacity, 0.);
        assert_eq!(
            Dynamics {
                size: false,
                opacity: true,
                ..d
            }
            .apply(b, 0.5)
            .opacity,
            0.4
        );
    }
}
