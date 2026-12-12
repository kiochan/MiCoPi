//! Counter-based brush variation. Only spaced, positive-pressure source dabs
//! consume a sequence number. Symmetry copies the resulting mark verbatim.
use crate::{tip::Tip, Brush};
use micopi_plugin_api as abi;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Variation {
    size: f32,
    opacity: f32,
    angle: f32,
    scatter: f32,
    color: f32,
    alternate: u32,
    seed: u32,
    start: Option<u32>,
    ordinal: u32,
}

impl Variation {
    pub fn from_options(p: &abi::ToolOptionsDynamics, enabled: bool) -> Result<Option<Self>, ()> {
        if !(0. ..=1.).contains(&p.size_jitter)
            || !(0. ..=1.).contains(&p.opacity_jitter)
            || !(0. ..=180.).contains(&p.angle_jitter)
            || !(0. ..=2.).contains(&p.scatter)
            || !(0. ..=1.).contains(&p.color_jitter)
            || p.alternate_rgb > 0x00ffffff
            || !matches!(
                p.stabilizer_mode,
                abi::STABILIZER_CLASSIC | abi::STABILIZER_ADAPTIVE
            )
        {
            return Err(());
        }
        let active = p.size_jitter != 0.
            || p.opacity_jitter != 0.
            || p.angle_jitter != 0.
            || p.scatter != 0.
            || p.color_jitter != 0.;
        if !enabled
            && (active
                || p.seed != 0
                || p.alternate_rgb != 0
                || p.stabilizer_mode != abi::STABILIZER_CLASSIC)
        {
            return Err(());
        }
        Ok(active.then_some(Self {
            size: p.size_jitter,
            opacity: p.opacity_jitter,
            angle: p.angle_jitter.to_radians(),
            scatter: p.scatter,
            color: p.color_jitter,
            alternate: p.alternate_rgb,
            seed: p.seed,
            start: None,
            ordinal: 0,
        }))
    }

    pub fn apply(
        &mut self,
        mut x: f32,
        mut y: f32,
        mut brush: Brush,
        mut tip: Tip,
        mask: bool,
        capped: bool,
    ) -> (f32, f32, Brush, Tip) {
        // Mix in the first position so neighboring strokes do not repeat the
        // same sequence. Do not depend on clock, frame cadence or host RNG.
        let start = *self.start.get_or_insert_with(|| {
            let q = |v: f32| ((v * 16.).round() as i32) as u32;
            mix(self.seed ^ mix(q(x)) ^ mix(q(y)).rotate_left(16))
        });
        let index = start.wrapping_add(self.ordinal.wrapping_mul(0x9e3779b9));
        self.ordinal = self.ordinal.wrapping_add(1);
        // Keep channels independent. Toggling tint cannot move any mark.
        if self.scatter != 0. {
            let radius = brush.radius * self.scatter * random(index, 0x68bc21eb).sqrt();
            let (sin, cos) = (random(index, 0x02e5be93) * std::f32::consts::TAU).sin_cos();
            x += cos * radius;
            y += sin * radius;
        }
        if self.size != 0. {
            brush.radius *= 1. - self.size * random(index, 0x967a889b);
        }
        if self.opacity != 0. {
            brush.opacity *= 1. - self.opacity * random(index, 0x368cc8b7);
        }
        if self.angle != 0. {
            tip = tip.rotated(self.angle * (2. * random(index, 0xb5297a4d) - 1.));
        }
        if self.color != 0. && !brush.erase && !mask {
            // Capped strokes recompose from the original tile, so they use
            // one tint throughout the contact to avoid recoloring overlaps.
            let tint = if capped { start } else { index };
            brush.color = blend(
                brush.color,
                self.alternate,
                self.color * random(tint, 0x1b56c4e9),
            );
        }
        (x, y, brush, tip)
    }
}

#[inline]
fn mix(mut value: u32) -> u32 {
    value ^= value >> 16;
    value = value.wrapping_mul(0x7feb352d);
    value ^= value >> 15;
    value = value.wrapping_mul(0x846ca68b);
    value ^ (value >> 16)
}

#[inline]
fn random(index: u32, salt: u32) -> f32 {
    (mix(index ^ salt) >> 8) as f32 * (1. / 16777216.)
}
fn blend(a: u32, b: u32, amount: f32) -> u32 {
    let t = (amount * 65535.).round() as u32;
    let channel = |shift: u32| {
        (((a >> shift) & 255) * (65535 - t) + ((b >> shift) & 255) * t + 32767) / 65535
    };
    (channel(16) << 16) | (channel(8) << 8) | channel(0)
}
