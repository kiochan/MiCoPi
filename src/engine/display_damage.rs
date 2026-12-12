//! Bounded coverage, display and texture damage. Journal capture has its own lifetime.
type Rect = [usize; 4];
const MAX_REGIONS: usize = 8;
// A small amount of extra conversion is cheaper than an upload per brush dab.
const JOIN_COST: usize = 16 * 16;

#[derive(Clone, Default)]
pub(crate) struct DisplayDamage {
    rects: [Rect; MAX_REGIONS],
    len: usize,
}

fn union(a: Rect, b: Rect) -> Rect {
    [
        a[0].min(b[0]),
        a[1].min(b[1]),
        a[2].max(b[2]),
        a[3].max(b[3]),
    ]
}

fn area(r: Rect) -> usize {
    (r[2] - r[0]) * (r[3] - r[1])
}

impl DisplayDamage {
    pub(crate) fn full(width: usize, height: usize) -> Self {
        let mut damage = Self::default();
        damage.insert([0, 0, width, height]);
        damage
    }

    pub(crate) fn regions(&self) -> &[Rect] {
        &self.rects[..self.len]
    }

    pub(super) fn clear(&mut self) {
        self.len = 0;
    }

    pub(super) fn bounds(&self) -> Option<Rect> {
        self.regions().iter().copied().reduce(union)
    }

    pub(crate) fn insert(&mut self, r: Rect) {
        let mut best = (usize::MAX, 0);
        for (i, &old) in self.regions().iter().enumerate().rev() {
            let joined = union(old, r);
            if joined == old {
                return;
            }
            let extra = area(joined) - area(old);
            if extra < best.0 {
                best = (extra, i);
            }
        }
        if self.len < MAX_REGIONS && best.0 > area(r) + JOIN_COST {
            self.rects[self.len] = r;
            self.len += 1;
        } else {
            self.rects[best.1] = union(self.rects[best.1], r);
        }
    }

    pub(super) fn compact(&mut self) {
        self.compact_by(area);
    }

    /// Feather kernels read beyond the output. Count each call's clipped
    /// input halo before choosing separate calls over one bounding rectangle.
    pub(super) fn compact_by(&mut self, pixels: impl Fn(Rect) -> usize) {
        if self.len > 1 {
            let bounds = self.bounds().unwrap();
            let cost: usize = self.regions().iter().copied().map(&pixels).sum();
            if cost + JOIN_COST * (self.len - 1) >= pixels(bounds) {
                self.rects[0] = bounds;
                self.len = 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Document;

    #[test]
    fn distant_dabs_stay_sparse_across_composes_and_match_a_full_refresh() {
        let mut doc = Document::new(512, 384);
        let mut display = Vec::new();
        assert_eq!(doc.update_display(&mut display), Some([0, 0, 512, 384]));
        for i in 0..320 {
            let x = if i % 2 == 0 { 1 } else { 500 };
            let y = if i % 2 == 0 { 2 } else { 370 };
            doc.layers[0].pixels[y * doc.width + x] = 0x8088aaff;
            doc.damage([x, y, x + 8, y + 8]);
            if i == 300 {
                doc.compose();
            }
        }
        let changes = doc.update_display_regions(&mut display);
        assert_eq!(changes.bounds(), Some([1, 2, 508, 378]));
        assert_eq!(
            changes.regions().iter().copied().map(area).sum::<usize>(),
            128
        );
        assert!(doc
            .update_display_regions(&mut display)
            .regions()
            .is_empty());
        doc.invalidate();
        let mut expected = Vec::new();
        doc.display_pixels(&mut expected);
        assert_eq!(display, expected);
        display.clear();
        assert_eq!(doc.update_display(&mut display), Some([0, 0, 512, 384]));
        assert_eq!(display, expected);
    }

    #[test]
    fn saturated_regions_cover_every_input_without_exceeding_the_upload_budget() {
        let mut damage = DisplayDamage::default();
        let samples = (0..100).map(|i| (i * 193 % 1000, i * 139 % 1000));
        for (x, y) in samples.clone() {
            damage.insert([x, y, x + 7, y + 9]);
        }
        damage.compact();
        assert!(damage.regions().len() <= MAX_REGIONS);
        for (x, y) in samples {
            assert!(damage
                .regions()
                .iter()
                .any(|&[l, t, r, b]| { l <= x && t <= y && r >= x + 7 && b >= y + 9 }));
        }
    }
}
