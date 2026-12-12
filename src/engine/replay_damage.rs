//! Track surface damage until journal capture, independent of display refreshes.
use super::{MAX_SIDE, TILE};

const ROWS: usize = MAX_SIDE.div_ceil(TILE);
const _: () = assert!(ROWS <= u64::BITS as usize);

pub(crate) struct ReplayDamage {
    // Each bit represents one 64px tile. Keep the 512-byte buffer off the
    // document stack and reuse it across captures and full invalidations.
    rows: Box<[u64; ROWS]>,
    bounds: Option<[usize; 4]>,
}

impl ReplayDamage {
    pub(super) fn full(width: usize, height: usize) -> Self {
        let mut damage = Self {
            rows: Box::new([0; ROWS]),
            bounds: None,
        };
        damage.insert([0, 0, width, height]);
        damage
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.bounds().is_none()
    }

    pub(crate) fn bounds(&self) -> Option<[usize; 4]> {
        self.bounds
    }

    pub(super) fn invalidate(&mut self, width: usize, height: usize) {
        self.clear();
        self.insert([0, 0, width, height]);
    }

    pub(crate) fn clear(&mut self) {
        self.rows.fill(0);
        self.bounds = None;
    }

    pub(super) fn insert(&mut self, [x0, y0, x1, y1]: [usize; 4]) {
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        self.bounds = Some(match self.bounds {
            Some([l, t, r, b]) => [l.min(x0), t.min(y0), r.max(x1), b.max(y1)],
            None => [x0, y0, x1, y1],
        });
        Self::mark(&mut self.rows, [x0, y0, x1, y1]);
    }

    fn mark(rows: &mut [u64; ROWS], [x0, y0, x1, y1]: [usize; 4]) {
        // Inclusive last tile, including bit 63 without shifting by 64.
        let columns = (u64::MAX << (x0 / TILE)) & (u64::MAX >> (63 - (x1 - 1) / TILE));
        for row in &mut rows[y0 / TILE..y1.div_ceil(TILE)] {
            *row |= columns;
        }
    }

    /// Admission happens before compose. Include every pending native output
    /// region in the estimate, even a gap bridged by display coalescing.
    pub(super) fn count_with(&self, pending: &[[usize; 4]]) -> usize {
        let mut rows = *self.rows;
        for &r in pending {
            if r[0] < r[2] && r[1] < r[3] {
                Self::mark(&mut rows, r);
            }
        }
        rows.iter().map(|row| row.count_ones() as usize).sum()
    }

    /// Capture the union of edits and actual compositor writes in row-major order.
    pub(crate) fn take_tiles(&mut self, width: usize) -> Vec<usize> {
        let Some([_, y0, _, y1]) = self.bounds.take() else {
            return Vec::new();
        };
        let cols = width.div_ceil(TILE);
        let first = y0 / TILE;
        let rows = &mut self.rows[first..y1.div_ceil(TILE)];
        let count = rows.iter().map(|row| row.count_ones() as usize).sum();
        let mut ids = Vec::with_capacity(count);
        for (i, row) in rows.iter_mut().enumerate() {
            let base = (first + i) * cols;
            let mut bits = std::mem::take(row);
            while bits != 0 {
                ids.push(base + bits.trailing_zeros() as usize);
                bits &= bits - 1;
            }
        }
        ids
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alternating_distant_marks_stay_sparse_across_a_long_segment() {
        let mut damage = ReplayDamage::full(MAX_SIDE, MAX_SIDE);
        assert_eq!(damage.take_tiles(MAX_SIDE), (0..4096).collect::<Vec<_>>());
        for i in 0..4096 {
            let p = if i % 2 == 0 { 0 } else { MAX_SIDE - 1 };
            damage.insert([p, p, p + 1, p + 1]);
        }
        assert_eq!(damage.bounds(), Some([0, 0, MAX_SIDE, MAX_SIDE]));
        assert_eq!(damage.count_with(&[]), 2);
        assert_eq!(damage.count_with(&[[0; 4]]), 2);
        assert_eq!(
            damage.count_with(&[[0, 0, 1, 1], [MAX_SIDE - 1, 0, MAX_SIDE, 1]]),
            3
        );
        assert_eq!(damage.take_tiles(MAX_SIDE), [0, 4095]);
        assert!(damage.is_empty());
        assert!(damage.take_tiles(MAX_SIDE).is_empty());
    }

    #[test]
    fn preview_counts_include_joined_rectangles_without_consuming_the_previous_frame() {
        let mut damage = ReplayDamage::full(513, 195);
        damage.clear();
        let mut seen = [false; 36];
        let mut seed = 0x4ab1u32;
        for i in 0..1200 {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let x = seed as usize % 513;
            let y = (seed >> 10) as usize % 195;
            let r = [x, y, (x + 1 + i % 74).min(513), (y + 1 + i % 50).min(195)];
            for row in y / 64..=(r[3] - 1) / 64 {
                for col in x / 64..=(r[2] - 1) / 64 {
                    seen[row * 9 + col] = true;
                }
            }
            let ids: Vec<_> = (0..36).filter(|&id| seen[id]).collect();
            assert_eq!(damage.count_with(&[r, r]), ids.len());
            damage.insert(r);
            assert_eq!(damage.count_with(&[]), ids.len());
            if i % 17 == 16 {
                assert_eq!(damage.take_tiles(513), ids);
                assert_eq!(damage.count_with(&[]), 0);
                seen.fill(false);
            }
        }
    }

    #[test]
    fn clipped_and_overlapping_tiles_are_ordered_and_reusable() {
        let mut damage = ReplayDamage::full(193, 130);
        damage.clear();
        for joined in [false, true] {
            damage.insert([192, 129, 193, 130]);
            damage.insert([63, 63, 65, 65]);
            damage.insert([64, 64, 128, 128]);
            damage.insert([2, 1, 2, 5]);
            assert_eq!(damage.bounds(), Some([63, 63, 193, 130]));
            let expected = if joined {
                let region = damage.bounds().unwrap();
                assert_eq!(damage.count_with(&[region]), 12);
                damage.insert(region);
                (0..12).collect()
            } else {
                vec![0, 1, 4, 5, 11]
            };
            assert_eq!(damage.count_with(&[]), expected.len());
            assert_eq!(damage.take_tiles(193), expected);
        }
        damage.insert([0, 0, 1, 1]);
        damage.invalidate(64, 65);
        assert_eq!(damage.take_tiles(64), [0, 1]);
    }
}
