//! Pure Rust pressure mapping shared by tool implementations and previews.
//! The compiled coefficients never cross the C interface.

/// Four equally spaced monotone cubic Hermite segments. Prepare once at
/// contact start. Sampling uses one segment and no allocation or powers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PressureResponse {
    segments: [[f32; 4]; 4],
}

impl PressureResponse {
    /// Build a shape-preserving curve through three integer percentages.
    /// Equal outputs are valid and produce a flat interval.
    pub fn from_percent([light, middle, heavy]: [u32; 3]) -> Option<Self> {
        if light > middle || middle > heavy || heavy > 100 {
            return None;
        }
        let y = [0, light, middle, heavy, 100].map(|v| v as f32 / 100.);
        let d: [f32; 4] = std::array::from_fn(|i| y[i + 1] - y[i]);
        // PCHIP slopes in local segment coordinates. A flat interval must
        // have zero tangent at both ends, including the first and last.
        let end = |a: f32, b: f32| ((3. * a - b) * 0.5).clamp(0., 3. * a);
        let join = |a: f32, b: f32| {
            if a == 0. || b == 0. {
                0.
            } else {
                2. * a * b / (a + b)
            }
        };
        let m = [
            end(d[0], d[1]),
            join(d[0], d[1]),
            join(d[1], d[2]),
            join(d[2], d[3]),
            end(d[3], d[2]),
        ];
        let segments = std::array::from_fn(|i| {
            [
                y[i],
                m[i],
                3. * d[i] - 2. * m[i] - m[i + 1],
                m[i] + m[i + 1] - 2. * d[i],
            ]
        });
        Some(Self { segments })
    }

    #[inline]
    pub fn sample(&self, pressure: f32) -> f32 {
        if !pressure.is_finite() || pressure <= 0. {
            return 0.;
        }
        if pressure >= 1. {
            return 1.;
        }
        let x = pressure * 4.;
        let i = x as usize;
        let t = x - i as f32;
        let [a, b, c, d] = self.segments[i];
        (a + t * (b + t * (c + t * d))).clamp(0., 1.)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn response_hits_handles_is_monotone_and_stays_inside_each_interval() {
        for a in (0..=100).step_by(10) {
            for b in (a..=100).step_by(10) {
                for c in (b..=100).step_by(10) {
                    let response = PressureResponse::from_percent([a, b, c]).unwrap();
                    let expected = [0, a, b, c, 100].map(|v| v as f32 / 100.);
                    let mut last = 0.;
                    for (i, pair) in expected.windows(2).enumerate() {
                        assert_eq!(response.sample(i as f32 * 0.25), pair[0]);
                        for k in 0..=64 {
                            let p = response.sample((i * 64 + k) as f32 / 256.);
                            assert!(p + 1e-6 >= last && p >= pair[0] - 1e-6 && p <= pair[1] + 1e-6);
                            last = p;
                        }
                    }
                    assert_eq!(last, 1.);
                }
            }
        }
    }

    #[test]
    fn pressure_response_preserves_linear_samples_and_rejects_bad_handles() {
        let response = PressureResponse::from_percent([25, 50, 75]).unwrap();
        for i in 0..=1024 {
            let input = i as f32 / 1024.;
            assert_eq!(response.sample(input), input);
        }
        for points in [[25, 15, 100], [0, 60, 55], [1, 2, 101], [0, 0, u32::MAX]] {
            assert!(PressureResponse::from_percent(points).is_none());
        }
        assert_eq!(response.sample(-1.), 0.);
        assert_eq!(response.sample(f32::NAN), 0.);
        assert_eq!(response.sample(3.), 1.);
    }
}
