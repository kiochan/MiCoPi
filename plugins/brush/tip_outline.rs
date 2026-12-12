//! Nominal bitmap silhouettes. Trace once per shape change, then reuse the
//! normalized paths across pressure, zoom, symmetry and view reflections.
use super::*;
use crate::application::{Parameters, TipBitmap, TipShape};
use std::sync::Arc;
const SIDE: usize = micopi_plugin_api::TIP_BITMAP_SIDE;
const VERTICES: usize = 320;
const PATHS: usize = 20;
type Loops = Arc<[Vec<Vec2>]>;

#[derive(Clone, PartialEq)]
struct Key {
    bitmap: TipBitmap,
    shape: TipShape,
    roundness: f32,
    angle: f32,
}

#[derive(Clone)]
pub(crate) struct Outline(Loops);
impl Outline {
    pub(crate) fn cached(ctx: &Context, p: &Parameters) -> Option<Self> {
        if p.tip_bitmap.is_empty() {
            return None;
        }
        let key = Key {
            bitmap: p.tip_bitmap.clone(),
            shape: p.tip_shape,
            roundness: p.tip_roundness,
            angle: p.tip_angle,
        };
        let id = Id::new("brush-bitmap-outline");
        if let Some((old, result)) = ctx.data_mut(|d| d.get_temp::<(Key, Option<Self>)>(id)) {
            if old == key {
                return result;
            }
        }
        let result = key.trace().map(Self);
        ctx.data_mut(|d| d.insert_temp(id, (key, result.clone())));
        result
    }
    pub(crate) fn draw(&self, painter: &Painter, center: Pos2, radius: f32, axes: u32) {
        let scale = vec2(
            if axes & 1 == 0 { radius } else { -radius },
            if axes & 2 == 0 { radius } else { -radius },
        );
        for path in self.0.iter() {
            let points: Vec<_> = path.iter().map(|p| center + *p * scale).collect();
            painter.add(Shape::closed_line(
                points.clone(),
                Stroke::new(2.5, Color32::from_white_alpha(230)),
            ));
            painter.add(Shape::closed_line(
                points,
                Stroke::new(1., Color32::from_black_alpha(220)),
            ));
        }
    }
}

impl Key {
    fn trace(&self) -> Option<Loops> {
        let pixels = self.bitmap.pixels();
        let threshold = (*pixels.iter().max()? / 4).max(1);
        let mut grid = vec![false; SIDE * SIDE];
        for (i, &v) in pixels.iter().enumerate() {
            if v < threshold {
                continue;
            }
            let x = (2 * (i % SIDE) + 1) as i32 - SIDE as i32;
            let y = (2 * (i / SIDE) + 1) as i32 - SIDE as i32;
            grid[i] = self.shape == TipShape::Square || x * x + y * y <= (SIDE * SIDE) as i32;
        }
        let mut side = SIDE;
        loop {
            if let Some(mut paths) = trace_grid(&grid, side) {
                if paths.is_empty() {
                    return None;
                }
                let (s, c) = self.angle.to_radians().sin_cos();
                for p in paths.iter_mut().flatten() {
                    let (u, v) = (p.x, p.y * self.roundness);
                    *p = vec2(c * u - s * v, s * u + c * v);
                }
                return Some(paths.into());
            }
            // Dense speckled tips can contain thousands of islands. Pool only
            // the cursor grid and keep the actual stamp at full resolution.
            if side <= 4 {
                return None;
            }
            for y in 0..side / 2 {
                for x in 0..side / 2 {
                    let i = 2 * (y * side + x);
                    grid[y * (side / 2) + x] =
                        grid[i] || grid[i + 1] || grid[i + side] || grid[i + side + 1];
                }
            }
            side /= 2;
        }
    }
}

// Encode clockwise edges around each occupied cell. Opposing shared edges
// disappear. At diagonal contacts a right turn keeps separate islands apart.
fn trace_grid(grid: &[bool], side: usize) -> Option<Vec<Vec<Vec2>>> {
    let stride = side + 1;
    let mut edges = vec![0u8; stride * stride];
    for y in 0..side {
        for x in 0..side {
            let i = y * side + x;
            if !grid[i] {
                continue;
            }
            let origin = y * stride + x;
            if y == 0 || !grid[i - side] {
                edges[origin] |= 1;
            }
            if x + 1 == side || !grid[i + 1] {
                edges[origin + 1] |= 2;
            }
            if y + 1 == side || !grid[i + side] {
                edges[origin + 1 + stride] |= 4;
            }
            if x == 0 || !grid[i - 1] {
                edges[origin + stride] |= 8;
            }
        }
    }
    let mut paths = Vec::new();
    let mut count = 0;
    for start in 0..edges.len() {
        while edges[start] != 0 {
            if paths.len() >= PATHS {
                return None;
            }
            let mut path = Vec::new();
            let mut index = start;
            let mut dir = edges[index].trailing_zeros();
            let mut previous = 4;
            loop {
                if previous != dir {
                    count += 1;
                    if count > VERTICES {
                        return None;
                    }
                    path.push(
                        vec2((index % stride) as f32, (index / stride) as f32) * (2. / side as f32)
                            - Vec2::splat(1.),
                    );
                }
                edges[index] &= !(1 << dir);
                index = match dir {
                    0 => index + 1,
                    1 => index + stride,
                    2 => index - 1,
                    _ => index - stride,
                };
                if index == start {
                    break;
                }
                previous = dir;
                dir = [(dir + 1) % 4, dir, (dir + 3) % 4]
                    .into_iter()
                    .find(|&d| edges[index] & (1 << d) != 0)?;
            }
            paths.push(path);
        }
    }
    Some(paths)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn params(pixel: impl Fn(usize, usize) -> bool) -> Parameters {
        let tile = (0..SIDE * SIDE)
            .map(|i| if pixel(i % SIDE, i / SIDE) { 255 } else { 0 })
            .collect();
        Parameters {
            tip_shape: TipShape::Square,
            tip_bitmap: TipBitmap::from_pixels(tile).unwrap(),
            ..Default::default()
        }
    }
    #[test]
    fn asymmetric_bitmap_cursor_reuses_pressure_independent_storage_and_rotates() {
        let ctx = Context::default();
        let mut p = params(|x, _| x < 32);
        let original = Outline::cached(&ctx, &p).unwrap();
        assert_eq!(original.0[0].len(), 4);
        assert!(original.0[0].iter().all(|v| v.x <= 0.));
        p.radius = 100.;
        let same = Outline::cached(&ctx, &p).unwrap();
        assert!(Arc::ptr_eq(&original.0, &same.0));
        p.tip_angle = 90.;
        let rotated = Outline::cached(&ctx, &p).unwrap();
        assert!(rotated.0[0].iter().all(|v| v.y <= 0.00001));
    }
    #[test]
    fn holes_and_islands_survive_and_speckle_work_is_bounded() {
        let ctx = Context::default();
        let ring = params(|x, y| !(16..48).contains(&x) || !(16..48).contains(&y));
        assert_eq!(Outline::cached(&ctx, &ring).unwrap().0.len(), 2);
        let islands = params(|x, y| (x < 16 && y < 16) || (x >= 16 && y >= 16));
        assert_eq!(Outline::cached(&ctx, &islands).unwrap().0.len(), 2);
        let noisy = params(|x, y| (x + y) % 2 == 0);
        let paths = Outline::cached(&ctx, &noisy).unwrap();
        assert!(paths.0.len() <= PATHS && paths.0.iter().map(Vec::len).sum::<usize>() <= VERTICES);
        assert_eq!(
            noisy
                .tip_bitmap
                .pixels()
                .iter()
                .filter(|&&b| b != 0)
                .count(),
            2048
        );
    }
}
