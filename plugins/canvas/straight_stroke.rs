//! A desktop input constraint. The native contact still owns painting,
//! pressure, stabilization and history, including on mirrored canvases.
use super::*;

pub(in crate::desktop) struct StraightStroke {
    origin: Pos2,
    threshold_sq: f32,
    axis: Option<Vec2>,
    pub(super) current: Pos2,
}

impl StraightStroke {
    pub(super) fn new(origin: Pos2, zoom: f32) -> Self {
        Self {
            origin,
            // Ignore small tablet jitter until the direction is intentional.
            threshold_sq: (3. / zoom).min(3.).powi(2),
            axis: None,
            current: origin,
        }
    }

    fn project(&mut self, point: Pos2, release: bool) -> Pos2 {
        let delta = point - self.origin;
        if self.axis.is_none() && !release && delta.length_sq() < self.threshold_sq {
            return self.origin;
        }
        let axis = *self.axis.get_or_insert_with(|| {
            // tan(22.5°) separates an axis from its nearest diagonal.
            let split = std::f32::consts::SQRT_2 - 1.;
            if delta.y.abs() <= split * delta.x.abs() {
                vec2(1., 0.)
            } else if delta.x.abs() <= split * delta.y.abs() {
                vec2(0., 1.)
            } else {
                vec2(1., (delta.x * delta.y).signum())
            }
        });
        self.current = self.origin + axis * (delta.dot(axis) / axis.length_sq());
        self.current
    }
}

impl Editor {
    pub(super) fn stroke_position(&mut self, p: Pos2, release: bool) -> Pos2 {
        let point = self.document_position(p);
        match self.straight_stroke.as_mut() {
            Some(guide) => guide.project(point, release),
            None => point,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direction_ignores_initial_jitter_and_stays_fixed_on_reversal_and_release() {
        let start = pos2(20., 30.);
        for (movement, end, expected) in [
            (vec2(8., 1.), vec2(-3., 12.), vec2(-3., 0.)),
            (vec2(1., -8.), vec2(12., -3.), vec2(0., -3.)),
            (vec2(-7., -8.), vec2(6., 2.), vec2(4., 4.)),
            (vec2(-7., 8.), vec2(2., -6.), vec2(4., -4.)),
        ] {
            let mut guide = StraightStroke::new(start, 2.);
            assert_eq!(guide.project(start + vec2(0., 1.), false), start);
            guide.project(start + movement, false);
            assert_eq!(guide.project(start + end, true), start + expected);
        }
        let mut tap = StraightStroke::new(start, 1.);
        assert_eq!(
            tap.project(start + vec2(1., 0.2), true),
            start + vec2(1., 0.)
        );
    }
}
