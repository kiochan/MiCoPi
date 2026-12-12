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
        self.bounds.is_none()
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
        // Inclusive last tile, including bit 63 without shifting by 64.
        let columns = (u64::MAX << (x0 / TILE)) & (u64::MAX >> (63 - (x1 - 1) / TILE));
        for row in &mut self.rows[y0 / TILE..y1.div_ceil(TILE)] {
            *row |= columns;
        }
    }

    /// Retain the journal's row-major order. Native graphs still capture the
    /// whole bounding rectangle, even when only a few dabs touched it.
    pub(crate) fn take_tiles(&mut self, width: usize, sparse: bool) -> Vec<usize> {
        let Some([x0, y0, x1, y1]) = self.bounds.take() else {
            return Vec::new();
        };
        let cols = width.div_ceil(TILE);
        let first = y0 / TILE;
        let rows = &mut self.rows[first..y1.div_ceil(TILE)];
        let left = x0 / TILE;
        let right = x1.div_ceil(TILE);
        let count = if sparse {
            rows.iter().map(|row| row.count_ones() as usize).sum()
        } else {
            rows.len() * (right - left)
        };
        let mut ids = Vec::with_capacity(count);
        for (i, row) in rows.iter_mut().enumerate() {
            let base = (first + i) * cols;
            let mut bits = std::mem::take(row);
            if sparse {
                while bits != 0 {
                    ids.push(base + bits.trailing_zeros() as usize);
                    bits &= bits - 1;
                }
            } else {
                ids.extend(base + left..base + right);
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
        assert_eq!(
            damage.take_tiles(MAX_SIDE, true),
            (0..4096).collect::<Vec<_>>()
        );
        for i in 0..4096 {
            let p = if i % 2 == 0 { 0 } else { MAX_SIDE - 1 };
            damage.insert([p, p, p + 1, p + 1]);
        }
        assert_eq!(damage.bounds(), Some([0, 0, MAX_SIDE, MAX_SIDE]));
        assert_eq!(damage.take_tiles(MAX_SIDE, true), [0, 4095]);
        assert!(damage.is_empty());
        assert!(damage.take_tiles(MAX_SIDE, true).is_empty());
    }

    #[test]
    fn clipped_and_overlapping_tiles_are_ordered_and_reusable() {
        let mut damage = ReplayDamage::full(193, 130);
        damage.clear();
        for sparse in [true, false] {
            damage.insert([192, 129, 193, 130]);
            damage.insert([63, 63, 65, 65]);
            damage.insert([64, 64, 128, 128]);
            damage.insert([2, 1, 2, 5]);
            assert_eq!(damage.bounds(), Some([63, 63, 193, 130]));
            let expected = if sparse {
                vec![0, 1, 4, 5, 11]
            } else {
                (0..12).collect()
            };
            assert_eq!(damage.take_tiles(193, sparse), expected);
        }
        damage.insert([0, 0, 1, 1]);
        damage.invalidate(64, 65);
        assert_eq!(damage.take_tiles(64, true), [0, 1]);
    }
}
