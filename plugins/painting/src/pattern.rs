//! Contact-frozen A8 nibs and document-locked paper grain. Allocation and
//! mip construction are confined to configure, never the typed point loop.
use micopi_plugin_api as abi;
use std::sync::Arc;

const SIDE: usize = abi::TIP_BITMAP_SIDE;
const AREA: usize = SIDE * SIDE;
const PYRAMID: usize = (4 * AREA - 1) / 3;

#[derive(Clone, Debug, Default)]
pub(super) struct Pattern {
    bitmap: Option<Arc<Vec<u8>>>,
    paper: Option<Arc<Paper>>,
}

#[derive(Debug)]
struct Paper {
    kind: u32,
    scale: usize,
    depth: f32,
    pixels: Vec<u8>,
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Level {
    offset: u16,
    side: u8,
    mix: f32,
}

impl Pattern {
    // The host guarantees a readable immutable loan until configure returns.
    pub unsafe fn prepare(&self, op: &abi::ToolOptionsPattern, enabled: bool) -> Option<Self> {
        if op.reserved != 0
            || (!enabled
                && (op.tip_bitmap.len != 0
                    || op.texture != 0
                    || op.texture_scale != 1
                    || op.texture_depth != 1.))
        {
            return None;
        }
        unsafe {
            self.source(
                op.tip_bitmap,
                op.texture,
                op.texture_scale,
                op.texture_depth,
            )
        }
    }

    /// The bitmap is borrowed only while building or comparing the fixed pyramid.
    pub unsafe fn source(
        &self,
        bytes: abi::Bytes,
        texture: u32,
        texture_scale: u32,
        texture_depth: f32,
    ) -> Option<Self> {
        if !matches!(
            texture,
            abi::TEXTURE_NONE | abi::TEXTURE_PAPER | abi::TEXTURE_CANVAS | abi::TEXTURE_DOTS
        ) || !(1..=8).contains(&texture_scale)
            || !(0. ..=1.).contains(&texture_depth)
        {
            return None;
        }
        let bitmap = if bytes.len == 0 && bytes.data.is_null() {
            None
        } else {
            if bytes.len != AREA
                || bytes.data.is_null()
                || (bytes.data as usize).checked_add(AREA).is_none()
            {
                return None;
            }
            let source = unsafe { std::slice::from_raw_parts(bytes.data, AREA) };
            if let Some(old) = self.bitmap.as_ref().filter(|b| &b[..AREA] == source) {
                Some(old.clone())
            } else {
                if source.iter().all(|&b| b == 0) {
                    return None;
                }
                Some(Arc::new(mip_chain(source)))
            }
        };
        let paper = if texture == abi::TEXTURE_NONE || texture_depth == 0. {
            None
        } else if let Some(old) = self.paper.as_ref().filter(|p| {
            p.kind == texture && p.scale == texture_scale as usize && p.depth == texture_depth
        }) {
            Some(old.clone())
        } else {
            let pixels = (0..AREA)
                .map(|i| {
                    let v = grain(texture, i % SIDE, i / SIDE);
                    (255. - (255 - v) as f32 * texture_depth).round() as u8
                })
                .collect();
            Some(Arc::new(Paper {
                kind: texture,
                scale: texture_scale as usize,
                depth: texture_depth,
                pixels,
            }))
        };
        Some(Self { bitmap, paper })
    }

    pub fn active(&self) -> bool {
        self.bitmap.is_some() || self.paper.is_some()
    }

    pub fn level(&self, minor_diameter: f32) -> Level {
        if self.bitmap.is_none() || minor_diameter >= SIDE as f32 {
            return Level {
                offset: 0,
                side: SIDE as u8,
                mix: 0.,
            };
        }
        let diameter = minor_diameter.max(1.);
        let mut side = SIDE;
        let mut offset = 0;
        while (side / 2) as f32 >= diameter {
            offset += side * side;
            side /= 2;
        }
        Level {
            offset: offset as u16,
            side: side as u8,
            mix: 2. * (1. - diameter / side as f32),
        }
    }

    #[inline]
    pub fn coverage(&self, level: Level, u: f32, v: f32, x: usize, y: usize) -> f32 {
        let mut weight = 1.;
        if let Some(tile) = &self.paper {
            let i = ((y / tile.scale) & (SIDE - 1)) * SIDE + ((x / tile.scale) & (SIDE - 1));
            let amount = tile.pixels[i];
            if amount == 0 {
                return 0.;
            }
            weight = amount as f32 / 255.;
        }
        if let Some(bitmap) = &self.bitmap {
            let side = level.side as usize;
            let data = &bitmap[level.offset as usize..];
            let mut value = bilinear(data, side, u, v);
            if level.mix > 0. && side > 1 {
                let lower = bilinear(&data[side * side..], side / 2, u, v);
                value += (lower - value) * level.mix;
            }
            weight *= value / 255.;
        }
        weight
    }
}

fn mip_chain(source: &[u8]) -> Vec<u8> {
    let mut pixels = Vec::with_capacity(PYRAMID);
    pixels.extend_from_slice(source);
    let mut side = SIDE;
    while side > 1 {
        let start = pixels.len() - side * side;
        for y in (0..side).step_by(2) {
            for x in (0..side).step_by(2) {
                let i = start + y * side + x;
                let sum = pixels[i] as u16
                    + pixels[i + 1] as u16
                    + pixels[i + side] as u16
                    + pixels[i + side + 1] as u16;
                pixels.push(((sum + 2) / 4) as u8);
            }
        }
        side /= 2;
    }
    pixels
}

#[inline]
fn bilinear(data: &[u8], side: usize, u: f32, v: f32) -> f32 {
    let edge = side - 1;
    let coord = |value: f32| ((value + 1.) * (side as f32 * 0.5) - 0.5).clamp(0., edge as f32);
    let x = coord(u);
    let y = coord(v);
    let x0 = x as usize;
    let y0 = y as usize;
    let x1 = (x0 + 1).min(edge);
    let y1 = (y0 + 1).min(edge);
    let row = |r: usize| {
        let left = data[r * side + x0] as f32;
        left + (data[r * side + x1] as f32 - left) * (x - x0 as f32)
    };
    let top = row(y0);
    top + (row(y1) - top) * (y - y0 as f32)
}

fn grain(kind: u32, x: usize, y: usize) -> u8 {
    match kind {
        abi::TEXTURE_PAPER => {
            // Fixed integer hash gives the paper an irregular tooth without
            // an RNG, clock or dependence on viewport and callback order.
            let mut n = (y * SIDE + x + 1) as u32;
            n = n.wrapping_mul(0x9e3779b9);
            n ^= n >> 16;
            n = n.wrapping_mul(0x85ebca6b);
            let value = (n >> 24) as u8;
            if value < 42 {
                0
            } else {
                value
            }
        }
        abi::TEXTURE_CANVAS => {
            let warp = ((x / 4) ^ (y / 4)) & 1;
            let (a, b) = if warp == 0 { (x, y) } else { (y, x) };
            if b % 4 == 0 {
                44
            } else {
                [0, 164, 255, 202][a % 4]
            }
        }
        abi::TEXTURE_DOTS => {
            let dx = (x % 8) as i32 - 3;
            let dy = (y % 8) as i32 - 3;
            if dx * dx + dy * dy <= 6 {
                255
            } else {
                0
            }
        }
        _ => 255,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pattern_mips_preserve_mean_and_match_pixel_centers() {
        let input: Vec<u8> = (0..AREA)
            .map(|i| if i % 2 == 0 { 0 } else { 255 })
            .collect();
        let table = mip_chain(&input);
        assert_eq!(table.len(), 5461);
        assert!(table[AREA..].iter().all(|v| *v == 128));
        let p = Pattern {
            bitmap: Some(Arc::new(table)),
            paper: None,
        };
        for size in [0.5, 1., 1.99, 2., 4., 8., 16., 32.] {
            let actual = p.coverage(p.level(size), -0.75, 0.3, 0, 0);
            assert!((actual - 128. / 255.).abs() < 1e-6);
        }
        let high = p.level(64.);
        assert_eq!(p.coverage(high, -1. + 1. / 64., 0., 0, 0), 0.);
        assert_eq!(p.coverage(high, -1. + 3. / 64., 0., 0, 0), 1.);
        assert_eq!(p.coverage(high, -1. + 2. / 64., 0., 0, 0), 0.5);
        assert!(p.coverage(p.level(48.), -1., 0., 0, 0) > 0.24);
    }

    #[test]
    fn pattern_reuses_frozen_bitmap_and_texture_between_identical_contacts() {
        let mut bytes = vec![137; AREA];
        let op = abi::ToolOptionsPattern {
            base: unsafe { std::mem::zeroed() },
            tip_bitmap: abi::Bytes::borrowed(&bytes),
            texture: abi::TEXTURE_PAPER,
            texture_scale: 2,
            texture_depth: 0.75,
            reserved: 0,
        };
        let p = unsafe { Pattern::default().prepare(&op, true) }.unwrap();
        let same = unsafe { p.prepare(&op, true) }.unwrap();
        assert!(Arc::ptr_eq(
            p.bitmap.as_ref().unwrap(),
            same.bitmap.as_ref().unwrap()
        ));
        assert!(Arc::ptr_eq(
            p.paper.as_ref().unwrap(),
            same.paper.as_ref().unwrap()
        ));
        bytes.fill(81);
        let changed = unsafe { p.prepare(&op, true) }.unwrap();
        assert_eq!(p.bitmap.unwrap()[0], 137);
        assert_eq!(changed.bitmap.unwrap()[0], 81);
    }
}
