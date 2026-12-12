//! Close small breaks between facing line ends using only the original ink.
//! Endpoints are paired once. No temporary bridge is evidence for another.
use super::{bit, mark};

const MAX_REACH: usize = 9; // eight missing pixels and the opposite endpoint
const ROWS: usize = MAX_REACH * 2 + 1;

#[derive(Clone, Copy, Default)]
struct End {
    x: u16,
    dx: i8,
    dy: i8,
    score: u16,
    peer: u32,
    forward: bool,
}

impl End {
    fn at(walls: &[u8], w: usize, h: usize, x: usize, y: usize) -> Option<Self> {
        // A single arc of at most three occupied neighbors points back into
        // the stroke. Opposing runs, isolated dots and junctions are excluded.
        const RING: [(i8, i8); 8] = [
            (0, -1),
            (1, -1),
            (1, 0),
            (1, 1),
            (0, 1),
            (-1, 1),
            (-1, 0),
            (-1, -1),
        ];
        let mut neighbors = 0u8;
        let (mut dx, mut dy) = (0, 0);
        for (k, (u, v)) in RING.into_iter().enumerate() {
            let xx = x.wrapping_add_signed(u as isize);
            let yy = y.wrapping_add_signed(v as isize);
            if xx < w && yy < h && bit(walls, yy * w + xx) {
                neighbors |= 1 << k;
                dx -= u;
                dy -= v;
            }
        }
        if neighbors.count_ones() > 3 || (neighbors & !neighbors.rotate_left(1)).count_ones() != 1 {
            return None;
        }
        if neighbors.count_ones() > 1 {
            // A corner on a wide pen cap points diagonally when only its
            // immediate neighbors are considered. Follow the longest ink
            // run back into the stroke to avoid joining parallel channels.
            let mut longest = 0;
            let mut tied = 0;
            for (k, (u, v)) in RING.into_iter().enumerate() {
                if neighbors & (1 << k) == 0 {
                    continue;
                }
                let mut run = 1;
                for n in 2..=MAX_REACH {
                    let xx = x.wrapping_add_signed(n as isize * u as isize);
                    let yy = y.wrapping_add_signed(n as isize * v as isize);
                    if xx >= w || yy >= h || !bit(walls, yy * w + xx) {
                        break;
                    }
                    run = n;
                }
                if run > longest {
                    longest = run;
                    (dx, dy) = (-u, -v);
                    tied = 1;
                } else if run == longest {
                    dx -= u;
                    dy -= v;
                    tied += 1;
                }
            }
            // Square blocks and solid corners have no unique stroke axis.
            if tied == 3 {
                return None;
            }
        }
        Some(Self {
            x: x as u16,
            dx,
            dy,
            ..Self::default()
        })
    }

    fn faces(self, u: i32, v: i32) -> bool {
        let (x, y) = (self.dx as i32, self.dy as i32);
        let dot = x * u + y * v;
        // A 45 degree cone lets a pair turn a corner, without connecting
        // two parallel ends pointing the same way.
        dot > 0 && dot >= (x * v - y * u).abs()
    }

    fn offer(&mut self, peer: usize, score: u16, forward: bool) {
        // Ties retain the first candidate in row-major order.
        if self.score == 0 || score < self.score {
            self.peer = peer as u32;
            self.score = score;
            self.forward = forward;
        }
    }
}

fn between(w: usize, a: (usize, usize), b: (usize, usize)) -> impl Iterator<Item = usize> {
    let n = a.0.abs_diff(b.0).max(a.1.abs_diff(b.1));
    (1..n).map(move |k| {
        let lerp = |u: usize, v: usize| (u * (n - k) + v * k + n / 2) / n;
        lerp(a.1, b.1) * w + lerp(a.0, b.0)
    })
}

/// Rows are retired two search radii late. At retirement both endpoints
/// have seen all possible neighbors, so mutual choices are final.
pub(super) fn connect(walls: &[u8], bridges: &mut [u8], w: usize, h: usize, limit: usize) {
    let reach = limit + 1;
    debug_assert!((2..=MAX_REACH).contains(&reach));
    let rows = 2 * reach + 1;
    let mut ends = vec![End::default(); w * rows];
    let mut count = [0usize; ROWS];
    for y in 0..h + 2 * reach {
        let row = y % rows;
        count[row] = 0;
        if y < h {
            let mut first = [0usize; MAX_REACH + 1];
            for x in 0..w {
                let i = y * w + x;
                if !bit(walls, i) {
                    continue;
                }
                // Most solid areas and straight runs can skip the ring.
                if x > 0 && x + 1 < w && bit(walls, i - 1) && bit(walls, i + 1)
                    || y > 0 && y + 1 < h && bit(walls, i - w) && bit(walls, i + w)
                {
                    continue;
                }
                let Some(mut end) = End::at(walls, w, h, x, y) else {
                    continue;
                };
                let index = row * w + count[row];
                for yy in y.saturating_sub(reach)..=y {
                    let r = yy % rows;
                    let begin = &mut first[y - yy];
                    while *begin < count[r] && ends[r * w + *begin].x as usize + reach < x {
                        *begin += 1;
                    }
                    for k in *begin..count[r] {
                        let j = r * w + k;
                        let other = &mut ends[j];
                        let xx = other.x as usize;
                        if xx > x + reach {
                            break;
                        }
                        let u = x as i32 - xx as i32;
                        let v = (y - yy) as i32;
                        if u.abs().max(v) < 2 || !other.faces(u, v) || !end.faces(-u, -v) {
                            continue;
                        }
                        let score = (u * u + v * v) as u16;
                        if end.score != 0
                            && end.score <= score
                            && other.score != 0
                            && other.score <= score
                        {
                            continue;
                        }
                        if between(w, (xx, yy), (x, y)).any(|p| bit(walls, p)) {
                            continue;
                        }
                        end.offer(j, score, false);
                        other.offer(index, score, true);
                    }
                }
                ends[index] = end;
                count[row] += 1;
            }
        }
        if y < 2 * reach {
            continue;
        }
        let old_y = y - 2 * reach;
        let r = old_y % rows;
        for i in r * w..r * w + count[r] {
            let a = ends[i];
            if !a.forward {
                continue;
            }
            let j = a.peer as usize;
            let b = ends[j];
            if b.score == 0 || b.peer as usize != i || b.forward {
                continue;
            }
            let other_y = old_y + ((j / w + rows - r) % rows);
            for p in between(w, (a.x as usize, old_y), (b.x as usize, other_y)) {
                mark(bridges, p);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{apply_mode, closed_selection, Gaps};
    use super::*;

    fn gaps(limit: usize) -> Gaps {
        Gaps {
            limit,
            follow_ends: true,
        }
    }

    #[test]
    fn follows_offset_and_turning_ink_at_the_requested_distance() {
        const W: usize = 17;
        for shift in [-2i32, -1, 0, 1, 2] {
            for gap in 1..=8 {
                for rotated in [false, true] {
                    let mut ink = [0; W * W];
                    let at = |x: usize, y: usize| if rotated { x * W + y } else { y * W + x };
                    for y in 0..W {
                        let x = if y < 4 {
                            7
                        } else if y >= 4 + gap {
                            (7 + shift) as usize
                        } else {
                            continue;
                        };
                        ink[at(x, y)] = 0xff333333;
                    }
                    for limit in [gap - 1, gap] {
                        let mut dst = [0; W * W];
                        apply_mode::<false>(
                            &mut dst,
                            W,
                            W,
                            0,
                            0xff884455,
                            0,
                            true,
                            0,
                            0,
                            None,
                            Some(&ink),
                            gaps(limit),
                        );
                        assert_eq!(dst[0], 0xff884455);
                        assert_eq!(
                            dst[W * W - 1] == 0,
                            limit == gap,
                            "shift={shift},gap={gap},limit={limit},rotated={rotated}"
                        );
                        assert!(dst.iter().zip(ink).all(|(&v, i)| v == 0 || i == 0));
                    }
                }
            }
        }
        let mut ink = [0; W * W];
        for y in 0..=4 {
            ink[y * W + 4] = 0xff222222;
        }
        for x in 7..W {
            ink[7 * W + x] = 0xff222222;
        }
        let mask = closed_selection(&ink, W, W, 0, 0, None, gaps(2));
        assert!(!bit(&mask, W - 1));
        let open = closed_selection(
            &ink,
            W,
            W,
            0,
            0,
            None,
            Gaps {
                limit: 2,
                follow_ends: false,
            },
        );
        assert!(bit(&open, W - 1));
    }

    #[test]
    fn protects_parallel_channels_disconnected_selection_and_virtual_boundaries() {
        const W: usize = 19;
        let mut ink = [0; W * W];
        for thickness in 1..=5 {
            ink.fill(0);
            for row in ink.chunks_exact_mut(W) {
                row[5 - thickness..5].fill(0xff333333);
                row[6..6 + thickness].fill(0xff333333);
            }
            let mask = closed_selection(&ink, W, W, 5, 0, None, gaps(8));
            assert!(bit(&mask, (W - 1) * W + 5), "channel thickness={thickness}");
            for row in ink.chunks_exact_mut(W).skip(8).take(2) {
                row.fill(0);
            }
            let mask = closed_selection(&ink, W, W, 5, 0, None, gaps(2));
            assert!(bit(&mask, (W - 1) * W + 5));
            assert!(!bit(&mask, W - 1), "break thickness={thickness}");
        }
        ink.fill(0);
        for y in 0..W {
            if y < 4 {
                ink[y * W + 5] = 0xff111111;
            }
            if y >= 6 {
                ink[y * W + 6] = 0xff111111;
            }
        }
        let mut allowed = [255; W * W];
        for row in allowed.chunks_exact_mut(W) {
            row[2] = 0;
        }
        let mut dst = [0; W * W];
        apply_mode::<false>(
            &mut dst,
            W,
            W,
            4 * W + 5,
            0xff223344,
            0,
            true,
            1,
            1,
            None,
            Some(&ink),
            gaps(2),
        );
        assert!(dst.iter().all(|v| *v == 0));
        apply_mode::<false>(
            &mut dst,
            W,
            W,
            0,
            0xff223344,
            0,
            true,
            2,
            2,
            Some((&allowed, W)),
            Some(&ink),
            gaps(2),
        );
        assert_ne!(dst[0], 0);
        assert!(dst
            .chunks_exact(W)
            .all(|row| row[2..].iter().all(|v| *v == 0)));
    }

    // Independent whole-grid pairing checks eviction and tie breaking on
    // images taller than the rolling window, including both canvas edges.
    fn exhaustive(walls: &[u8], w: usize, h: usize, limit: usize) -> Vec<u8> {
        let mut tips = Vec::new();
        for i in 0..w * h {
            if bit(walls, i) {
                if let Some(end) = End::at(walls, w, h, i % w, i / w) {
                    tips.push((i, end));
                }
            }
        }
        let mut chosen = vec![None; w * h];
        for &(i, a) in &tips {
            let mut candidates = Vec::new();
            for &(j, b) in &tips {
                let dx = (j % w) as i32 - (i % w) as i32;
                let dy = (j / w) as i32 - (i / w) as i32;
                let span = dx.abs().max(dy.abs()) as usize;
                if !(2..=limit + 1).contains(&span) || !a.faces(dx, dy) || !b.faces(-dx, -dy) {
                    continue;
                }
                if between(w, (i % w, i / w), (j % w, j / w)).any(|p| bit(walls, p)) {
                    continue;
                }
                candidates.push((dx * dx + dy * dy, j));
            }
            chosen[i] = candidates.into_iter().min().map(|(_, j)| j);
        }
        let mut out = vec![0; walls.len()];
        for &(i, _) in &tips {
            if let Some(j) = chosen[i] {
                if i < j && chosen[j] == Some(i) {
                    for p in between(w, (i % w, i / w), (j % w, j / w)) {
                        mark(&mut out, p);
                    }
                }
            }
        }
        out
    }

    #[test]
    fn bounded_ring_matches_exhaustive_pairing_with_reused_rows() {
        assert!(std::mem::size_of::<End>() * 4096 * ROWS <= 1024 * 1024);
        let mut seed = 0x3422026u32;
        for (w, h) in [(1usize, 47usize), (2, 2), (47, 1), (8, 41), (17, 43)] {
            for threshold in [50, 108, 193] {
                let mut walls = vec![0; (w * h).div_ceil(8)];
                for i in 0..w * h {
                    seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                    if seed >> 24 < threshold {
                        mark(&mut walls, i);
                    }
                }
                for gap in 1..=8 {
                    let mut bridges = vec![0; walls.len()];
                    connect(&walls, &mut bridges, w, h, gap);
                    assert_eq!(
                        bridges,
                        exhaustive(&walls, w, h, gap),
                        "{w}x{h} threshold={threshold} gap={gap}"
                    );
                }
            }
        }
    }
}
