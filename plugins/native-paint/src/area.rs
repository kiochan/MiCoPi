//! Scanline fill and premultiplied-alpha gradients on host-scoped pixels.
pub fn over(dst: u32, src: u32) -> u32 {
    let a = src >> 24;
    let da = dst >> 24;
    let oa = a + (da * (255 - a) + 127) / 255;
    if oa == 0 {
        return dst;
    }
    let mut out = oa << 24;
    for shift in [0, 8, 16] {
        let c =
            (((src >> shift) & 255) * a * 255 + ((dst >> shift) & 255) * da * (255 - a) + oa * 127)
                / (oa * 255);
        out |= c.min(255) << shift;
    }
    out
}
/// Place the bucket under the existing straight-alpha pixel. Preserve
/// hidden RGB on zero-strength fills and skip work on opaque foregrounds.
pub(super) fn behind(dst: u32, src: u32) -> u32 {
    if src >> 24 == 0 || dst >> 24 == 255 {
        dst
    } else if dst >> 24 == 0 {
        src
    } else {
        over(src, dst)
    }
}
pub fn atop(dst: u32, src: u32) -> u32 {
    if dst >> 24 == 0 {
        return dst;
    }
    let a = src >> 24;
    let mut out = dst & 0xff000000;
    for shift in [0, 8, 16] {
        out |= ((((src >> shift) & 255) * a + ((dst >> shift) & 255) * (255 - a) + 127) / 255)
            << shift;
    }
    out
}
pub(super) fn paint<const LOCKED: bool>(dst: u32, src: u32) -> u32 {
    if LOCKED {
        atop(dst, src)
    } else {
        over(dst, src)
    }
}
pub fn fill_color<const LOCKED: bool>(p: &mut [u32], color: u32) {
    for pixel in p {
        *pixel = paint::<LOCKED>(*pixel, color);
    }
}
pub(super) fn matches(a: u32, b: u32, t: u32) -> bool {
    let aa = a >> 24;
    let ba = b >> 24;
    aa.abs_diff(ba) <= t
        && [0, 8, 16]
            .into_iter()
            .all(|s| (((a >> s) & 255) * aa / 255).abs_diff(((b >> s) & 255) * ba / 255) <= t)
}
/// Match the seed across the whole active layer without a visited bitmap.
pub fn fill_all(p: &mut [u32], seed: usize, color: u32, tolerance: u32) {
    fill_all_mode(p, seed, color, tolerance, over)
}
pub fn fill_all_locked(p: &mut [u32], seed: usize, color: u32, tolerance: u32) {
    fill_all_mode(p, seed, color, tolerance, atop)
}
pub(super) fn fill_all_mode(
    p: &mut [u32],
    seed: usize,
    color: u32,
    tolerance: u32,
    blend: impl Fn(u32, u32) -> u32,
) {
    if color >> 24 == 0 {
        return;
    }
    let target = p[seed];
    if tolerance == 0 && target == color && color >> 24 == 255 {
        return;
    }
    for pixel in p {
        if matches(*pixel, target, tolerance) {
            *pixel = blend(*pixel, color);
        }
    }
}

#[derive(Clone, Copy)]
pub enum Spread {
    Pad,
    Repeat,
    Reflect,
}
impl Spread {
    fn amount(self, t: f32) -> f32 {
        match self {
            Self::Pad => t.clamp(0., 1.),
            Self::Repeat => t.rem_euclid(1.),
            Self::Reflect => {
                let phase = t.rem_euclid(2.);
                if phase > 1. {
                    2. - phase
                } else {
                    phase
                }
            }
        }
    }
}
pub fn fill(p: &mut [u32], w: usize, h: usize, x: usize, y: usize, color: u32, tolerance: u32) {
    fill_mode(p, w, h, x, y, color, tolerance, over)
}
pub fn fill_locked(
    p: &mut [u32],
    w: usize,
    h: usize,
    x: usize,
    y: usize,
    color: u32,
    tolerance: u32,
) {
    fill_mode(p, w, h, x, y, color, tolerance, atop)
}
pub(super) fn fill_mode(
    p: &mut [u32],
    w: usize,
    h: usize,
    x: usize,
    y: usize,
    color: u32,
    tolerance: u32,
    blend: impl Fn(u32, u32) -> u32 + Copy,
) {
    if color >> 24 == 0 {
        return;
    }
    let target = p[y * w + x];
    if tolerance == 0 && target == color && color >> 24 == 255 {
        return;
    }
    let mut seen = vec![0u8; (w * h).div_ceil(8)];
    let mut stack = Vec::<(u16, u16, u16)>::new();
    fn eligible(p: &[u32], seen: &[u8], i: usize, target: u32, t: u32) -> bool {
        seen[i / 8] & (1 << (i % 8)) == 0 && matches(p[i], target, t)
    }
    fn run(
        p: &mut [u32],
        seen: &mut [u8],
        w: usize,
        x: usize,
        y: usize,
        target: u32,
        t: u32,
        c: u32,
        blend: impl Fn(u32, u32) -> u32,
    ) -> (usize, usize) {
        let mut l = x;
        let mut r = x;
        while l > 0 && eligible(p, seen, y * w + l - 1, target, t) {
            l -= 1;
        }
        while r + 1 < w && eligible(p, seen, y * w + r + 1, target, t) {
            r += 1;
        }
        for x in l..=r {
            let i = y * w + x;
            seen[i / 8] |= 1 << (i % 8);
            p[i] = blend(p[i], c);
        }
        (l, r)
    }
    let (l, r) = run(p, &mut seen, w, x, y, target, tolerance, color, blend);
    stack.push((y as u16, l as u16, r as u16));
    while let Some((y, l, r)) = stack.pop() {
        for ny in [y as isize - 1, y as isize + 1] {
            if ny < 0 || ny >= h as isize {
                continue;
            }
            let ny = ny as usize;
            let mut x = l as usize;
            while x <= r as usize {
                if eligible(p, &seen, ny * w + x, target, tolerance) {
                    let (a, b) = run(p, &mut seen, w, x, ny, target, tolerance, color, blend);
                    stack.push((ny as u16, a as u16, b as u16));
                    x = b + 1;
                } else {
                    x += 1;
                }
            }
        }
    }
}
pub fn gradient(
    p: &mut [u32],
    w: usize,
    from: [f32; 2],
    to: [f32; 2],
    a: u32,
    b: u32,
    radial: bool,
    spread: Spread,
) {
    gradient_mode::<false>(p, w, from, to, a, b, radial, spread)
}
pub fn gradient_locked(
    p: &mut [u32],
    w: usize,
    from: [f32; 2],
    to: [f32; 2],
    a: u32,
    b: u32,
    radial: bool,
    spread: Spread,
) {
    gradient_mode::<true>(p, w, from, to, a, b, radial, spread)
}
fn gradient_mode<const LOCKED: bool>(
    p: &mut [u32],
    w: usize,
    from: [f32; 2],
    to: [f32; 2],
    a: u32,
    b: u32,
    radial: bool,
    spread: Spread,
) {
    let dx = to[0] - from[0];
    let dy = to[1] - from[1];
    let d = dx * dx + dy * dy;
    let aa = (a >> 24) as f32;
    let ba = (b >> 24) as f32;
    for (i, pixel) in p.iter_mut().enumerate() {
        let x = (i % w) as f32 + 0.5 - from[0];
        let y = (i / w) as f32 + 0.5 - from[1];
        let t = if radial {
            ((x * x + y * y) / d).sqrt()
        } else {
            (x * dx + y * dy) / d
        };
        let t = spread.amount(t);
        let alpha = aa + (ba - aa) * t;
        let mut c = (alpha.round() as u32) << 24;
        if alpha > 0. {
            for s in [0, 8, 16] {
                let ap = ((a >> s) & 255) as f32 * aa;
                let bp = ((b >> s) & 255) as f32 * ba;
                c |= (((ap + (bp - ap) * t) / alpha).round() as u32).min(255) << s;
            }
        }
        *pixel = paint::<LOCKED>(*pixel, c);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn locked_color_fill_gradient_and_edge_masks_preserve_coverage() {
        let original = vec![0x00abcdef, 0x40112233, 0x80112233, 0xff112233];
        let mut p = original.clone();
        fill_color::<true>(&mut p, 0xff00ff00);
        assert_eq!(p, vec![0x00abcdef, 0x4000ff00, 0x8000ff00, 0xff00ff00]);
        let mut p = original.clone();
        gradient_locked(
            &mut p,
            4,
            [0.5, 0.5],
            [3.5, 0.5],
            0xffff0000,
            0x000000ff,
            false,
            Spread::Pad,
        );
        assert_eq!(p[0], original[0]);
        assert!(p.iter().zip(&original).all(|(a, b)| a >> 24 == b >> 24));
        let mut p = original.clone();
        super::super::fill_mask::apply_locked(&mut p, 4, 1, 1, 0xffff0000, 255, false, 1, 2);
        assert_eq!(p[0], original[0]);
        assert!(p.iter().zip(&original).all(|(a, b)| a >> 24 == b >> 24));
        assert_eq!(atop(0x80112233, 0x8000ff00), 0x80089119);
    }
    #[test]
    fn behind_preserves_hidden_opaque_and_soft_pixels_on_all_bucket_paths() {
        use super::super::fill_mask::{apply_with, Gaps};
        let pixels = [0x00aabbcc, 0x800000ff, 0xff012345, 0x40404040, 0];
        let red = 0xffff0000;
        assert_eq!(behind(0x800000ff, red), 0xff7f0080);
        assert_eq!(behind(0x00ba1234, 0x00122233), 0x00ba1234);
        for alpha in 0..=255 {
            let color = (alpha << 24) | 0x3344ff;
            let expected = pixels.map(|dst| {
                if alpha == 0 || dst >> 24 == 255 {
                    dst
                } else {
                    over(color, dst)
                }
            });
            let mut scanned = pixels;
            fill_mode(&mut scanned, 5, 1, 1, 0, color, 255, behind);
            assert_eq!(scanned, expected);
            let mut global = pixels;
            fill_all_mode(&mut global, 2, color, 255, behind);
            assert_eq!(global, expected);
            let mut masked = pixels;
            apply_with(
                &mut masked,
                5,
                1,
                0,
                color,
                255,
                true,
                0,
                0,
                None,
                None,
                Gaps::default(),
                behind,
            );
            assert_eq!(masked, expected);
        }
    }

    #[test]
    fn behind_composes_after_reference_matching_growth_and_feather() {
        use super::super::fill_mask::{apply_mode, apply_with, Gaps};
        let (w, h) = (13, 9);
        let mut ink = vec![0; w * h];
        for y in 0..h {
            if y != 3 {
                ink[y * w + 6] = 0xff000000;
            }
        }
        let selection: Vec<_> = (0..w * h)
            .map(|i| if i % w == 9 { 0u8 } else { 255 })
            .collect();
        let original: Vec<_> = (0..w * h)
            .map(|i| [0, 0x00123456, 0xff556677, 0x40445588, 0xbb348abd][i % 5])
            .collect();
        let gaps = Gaps {
            limit: 1,
            follow_ends: true,
        };
        for expansion in [-1, 0, 1, 3] {
            for feather in [0, 1, 2] {
                let mut foreground = vec![0; w * h];
                let allowed = Some((selection.as_slice(), w));
                apply_mode::<false>(
                    &mut foreground,
                    w,
                    h,
                    0,
                    0xbbe32050,
                    0,
                    true,
                    expansion,
                    feather,
                    allowed,
                    Some(&ink),
                    gaps,
                );
                let mut result = original.clone();
                apply_with(
                    &mut result,
                    w,
                    h,
                    0,
                    0xbbe32050,
                    0,
                    true,
                    expansion,
                    feather,
                    allowed,
                    Some(&ink),
                    gaps,
                    behind,
                );
                for i in 0..w * h {
                    let expected = if foreground[i] >> 24 == 0 {
                        original[i]
                    } else {
                        over(foreground[i], original[i])
                    };
                    assert_eq!(
                        result[i], expected,
                        "expand={expansion}, feather={feather}, index={i}"
                    );
                    if i % w >= 9 {
                        assert_eq!(result[i], original[i]);
                    }
                }
            }
        }
    }

    #[test]
    fn fill_obeys_connectivity_tolerance_alpha_and_transparent_rgb() {
        let mut p = vec![0, 0x00ffffff, 0xff000000, 0, 0xff000000, 0];
        fill(&mut p, 3, 2, 0, 0, 0x80ff0000, 0);
        assert_eq!(
            p,
            vec![0x80ff0000, 0x80ff0000, 0xff000000, 0x80ff0000, 0xff000000, 0]
        );
        let mut p = vec![0xff202020, 0xff252525, 0xff404040];
        fill(&mut p, 3, 1, 0, 0, 0xffabcdef, 5);
        assert_eq!(p, vec![0xffabcdef, 0xffabcdef, 0xff404040]);
    }
    #[test]
    fn scanline_matches_independent_breadth_first_reference() {
        for seed in 0..40u32 {
            let mut rng = seed + 1;
            let original: Vec<u32> = (0..117)
                .map(|_| {
                    rng = rng.wrapping_mul(1664525).wrapping_add(1013904223);
                    if rng >> 30 == 0 {
                        0xff000000
                    } else {
                        0
                    }
                })
                .collect();
            let (x, y) = (seed as usize % 13, seed as usize % 9);
            let mut expected = original.clone();
            let mut seen = vec![false; 117];
            let mut queue = std::collections::VecDeque::from([(x, y)]);
            while let Some((x, y)) = queue.pop_front() {
                let i = y * 13 + x;
                if seen[i] || original[i] != original[(seed as usize % 9) * 13 + seed as usize % 13]
                {
                    continue;
                }
                seen[i] = true;
                expected[i] = over(expected[i], 0x804488ff);
                for (nx, ny) in [
                    (x as isize - 1, y as isize),
                    (x as isize + 1, y as isize),
                    (x as isize, y as isize - 1),
                    (x as isize, y as isize + 1),
                ] {
                    if (0..13).contains(&nx) && (0..9).contains(&ny) {
                        queue.push_back((nx as usize, ny as usize));
                    }
                }
            }
            let mut actual = original;
            fill(&mut actual, 13, 9, x, y, 0x804488ff, 0);
            assert_eq!(actual, expected);
        }
    }
    #[test]
    fn gradients_have_exact_endpoints_and_no_transparent_color_fringe() {
        let mut p = vec![0; 3];
        gradient(
            &mut p,
            3,
            [0.5, 0.5],
            [2.5, 0.5],
            0xffff0000,
            0xff0000ff,
            false,
            Spread::Pad,
        );
        assert_eq!(p, vec![0xffff0000, 0xff800080, 0xff0000ff]);
        let mut p = vec![0; 3];
        gradient(
            &mut p,
            3,
            [0.5, 0.5],
            [2.5, 0.5],
            0xffff0000,
            0x000000ff,
            false,
            Spread::Pad,
        );
        assert_eq!(p, vec![0xffff0000, 0x80ff0000, 0]);
        let mut p = vec![0; 9];
        gradient(
            &mut p,
            3,
            [1.5, 1.5],
            [2.5, 1.5],
            0xffffffff,
            0xff000000,
            true,
            Spread::Pad,
        );
        assert_eq!(p[4], 0xffffffff);
        assert_eq!(p[1], 0xff000000);
    }
    #[test]
    fn global_fill_crosses_barriers_and_uses_seed_tolerance() {
        let original = vec![0xff202020, 0xff000000, 0xff252525, 0xff000000, 0xff282828];
        let mut connected = original.clone();
        fill(&mut connected, 5, 1, 0, 0, 0xffff0000, 5);
        assert_eq!(
            connected,
            vec![0xffff0000, 0xff000000, 0xff252525, 0xff000000, 0xff282828]
        );
        let mut all = original;
        fill_all(&mut all, 0, 0xffff0000, 5);
        assert_eq!(
            all,
            vec![0xffff0000, 0xff000000, 0xffff0000, 0xff000000, 0xff282828]
        );
        let mut alpha = vec![0x00ffffff, 0xff000000, 0x0000ff00];
        fill_all(&mut alpha, 0, 0x80ff0000, 0);
        assert_eq!(alpha, vec![0x80ff0000, 0xff000000, 0x80ff0000]);
    }
    #[test]
    fn identical_translucent_fill_still_accumulates_alpha() {
        let mut connected = vec![0x80ff0000; 4];
        fill(&mut connected, 2, 2, 0, 0, 0x80ff0000, 0);
        assert_eq!(connected, vec![0xc0ff0000; 4]);
        let mut all = vec![0x80ff0000; 4];
        fill_all(&mut all, 0, 0x80ff0000, 0);
        assert_eq!(all, connected);
        let mut masked = vec![0x80ff0000; 4];
        super::super::fill_mask::apply(&mut masked, 2, 2, 0, 0x80ff0000, 0, true, 0, 0);
        assert_eq!(masked, connected);
    }
    #[test]
    fn gradient_spreads_handle_negative_phase_and_period_boundaries() {
        for (spread, expected) in [
            (
                Spread::Pad,
                vec![0xffff0000, 0xffff0000, 0xff800080, 0xff0000ff, 0xff0000ff],
            ),
            (
                Spread::Repeat,
                vec![0xff800080, 0xffff0000, 0xff800080, 0xffff0000, 0xff800080],
            ),
            (
                Spread::Reflect,
                vec![0xff800080, 0xffff0000, 0xff800080, 0xff0000ff, 0xff800080],
            ),
        ] {
            let mut p = vec![0; 5];
            gradient(
                &mut p,
                5,
                [1.5, 0.5],
                [3.5, 0.5],
                0xffff0000,
                0xff0000ff,
                false,
                spread,
            );
            assert_eq!(p, expected);
        }
        let mut p = vec![0; 5];
        gradient(
            &mut p,
            5,
            [0.5, 0.5],
            [2.5, 0.5],
            0xffffffff,
            0xff000000,
            true,
            Spread::Repeat,
        );
        assert_eq!(
            p,
            vec![0xffffffff, 0xff808080, 0xffffffff, 0xff808080, 0xffffffff]
        );
    }
}
