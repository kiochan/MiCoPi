//! One bounded CPU display image; exact visible differences drive GPU uploads.
use eframe::egui::{Color32, ColorImage};
use std::sync::Arc;

const DISPLAY_LIMIT: usize = 64 * 1024 * 1024;
#[derive(Clone, Default)]
pub(super) struct DisplayCache {
    image: Option<Arc<ColorImage>>,
}
pub(super) enum Upload {
    Unchanged,
    Full(Arc<ColorImage>),
    Partial {
        origin: [usize; 2],
        image: ColorImage,
    },
}
#[inline]
pub(super) fn opaque(p: u32) -> Color32 {
    Color32::from_rgb((p >> 16) as u8, (p >> 8) as u8, p as u8)
}
#[inline]
fn displayed(word: u32, x: usize, y: usize) -> Color32 {
    opaque(crate::engine::display::checker(word, x, y))
}

/// Consume an owned preview in one pass. Keep the Vec iterator eligible for
/// allocation reuse and advance document coordinates without dividing by width.
pub(super) fn canvas_image(source: Vec<u32>, size: [usize; 2]) -> ColorImage {
    let (mut x, mut y) = (0, 0);
    let pixels = source
        .into_iter()
        .map(|word| {
            let color = displayed(word, x, y);
            x += 1;
            if x == size[0] {
                x = 0;
                y += 1;
            }
            color
        })
        .collect();
    ColorImage::new(size, pixels)
}
fn colors(
    source: &[u32],
    stride: usize,
    [left, top]: [usize; 2],
    bounds: [usize; 4],
) -> Result<ColorImage, String> {
    let [x0, y0, x1, y1] = bounds;
    let (w, h) = (x1 - x0, y1 - y0);
    let mut pixels = Vec::new();
    pixels
        .try_reserve_exact(w * h)
        .map_err(|_| "Cannot reserve preview display upload")?;
    for y in y0..y1 {
        for x in x0..x1 {
            let index = (y - top) * stride + (x - left);
            pixels.push(displayed(source[index], x, y));
        }
    }
    Ok(ColorImage::new([w, h], pixels))
}
impl DisplayCache {
    #[cfg(test)]
    pub(super) fn has_cpu_image(&self) -> bool {
        self.image.is_some()
    }
    fn full(&mut self, source: &[u32], size: [usize; 2]) -> Result<Upload, String> {
        let image = Arc::new(colors(source, size[0], [0, 0], [0, 0, size[0], size[1]])?);
        self.image = Some(Arc::clone(&image));
        Ok(Upload::Full(image))
    }
    /// Never copy-on-write an image retained by a pending upload.
    pub(super) fn can_patch(&self, size: [usize; 2]) -> bool {
        self.image.as_ref().is_some_and(|image| {
            image.size == size && Arc::strong_count(image) == 1 && Arc::weak_count(image) == 0
        })
    }
    pub(super) fn prepare(&mut self, source: &[u32], size: [usize; 2]) -> Result<Upload, String> {
        self.prepare_region(source, size, [0, 0, size[0], size[1]])
    }
    /// Input rows are tightly packed. Both comparison and checker conversion
    /// use document coordinates, even when the first row starts inside a cell.
    pub(super) fn prepare_region(
        &mut self,
        source: &[u32],
        size: [usize; 2],
        region: [usize; 4],
    ) -> Result<Upload, String> {
        let [width, height] = size;
        let [left, top, right, bottom] = region;
        let bytes = width
            .checked_mul(height)
            .and_then(|n| n.checked_mul(std::mem::size_of::<Color32>()))
            .ok_or("Preview display cost overflows")?;
        if left >= right
            || top >= bottom
            || right > width
            || bottom > height
            || bytes > DISPLAY_LIMIT
            || source.len() != (right - left) * (bottom - top)
        {
            return Err(
                "Preview CPU display image exceeds its 64 MiB limit or has invalid storage".into(),
            );
        }
        let full = region == [0, 0, width, height];
        if !full && !self.can_patch(size) {
            return Err("A partial preview needs a current, exclusive display image".into());
        }
        let Some(previous) = self.image.as_ref().filter(|image| image.size == size) else {
            return self.full(source, size);
        };
        let stride = right - left;
        let mut bounds = [right, bottom, left, top];
        for (dy, row) in source.chunks_exact(stride).enumerate() {
            let y = top + dy;
            let start = y * width + left;
            let old = &previous.pixels[start..start + stride];
            for (dx, (&word, &color)) in row.iter().zip(old).enumerate() {
                let x = left + dx;
                if color != displayed(word, x, y) {
                    bounds[0] = bounds[0].min(x);
                    bounds[1] = bounds[1].min(y);
                    bounds[2] = bounds[2].max(x + 1);
                    bounds[3] = bounds[3].max(y + 1);
                }
            }
        }
        if bounds[0] >= bounds[2] {
            return Ok(Upload::Unchanged);
        }
        if full && (bounds == region || !self.can_patch(size)) {
            return self.full(source, size);
        }
        let patch = colors(source, stride, [left, top], bounds)?;
        let cached = Arc::get_mut(self.image.as_mut().unwrap())
            .ok_or("Preview display image is still shared")?;
        for row in 0..patch.size[1] {
            let start = (bounds[1] + row) * width + bounds[0];
            cached.pixels[start..start + patch.size[0]]
                .copy_from_slice(&patch.pixels[row * patch.size[0]..(row + 1) * patch.size[0]]);
        }
        Ok(Upload::Partial {
            origin: [bounds[0], bounds[1]],
            image: patch,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn full_and_patched_previews_keep_checker_phase_across_row_and_cell_boundaries() {
        let size = [37, 25];
        let mut source = vec![0x802134ef; 37 * 25];
        let expected = canvas_image(source.clone(), size);
        for y in 0..25 {
            for x in 0..37 {
                let bg = if (x / 12 + y / 12) % 2 == 0 {
                    0xfffdfdfd
                } else {
                    0xfff3f5f7
                };
                assert_eq!(
                    expected.pixels[y * 37 + x],
                    opaque(crate::engine::over(bg, source[y * 37 + x]))
                );
            }
        }
        let mut cache = DisplayCache::default();
        let Upload::Full(image) = cache.prepare(&source, size).unwrap() else {
            panic!()
        };
        assert_eq!(image.pixels, expected.pixels);
        drop(image);
        source[11 * 37 + 10] = 0x11aaff22;
        source[24 * 37 + 24] = 0;
        let Upload::Partial { origin, image } = cache.prepare(&source, size).unwrap() else {
            panic!()
        };
        assert_eq!(origin, [10, 11]);
        assert_eq!(image.size, [15, 14]);
        assert_eq!(
            cache.image.as_ref().unwrap().pixels,
            canvas_image(source, size).pixels
        );
    }

    #[test]
    fn display_cache_shares_full_upload_skips_unchanged_and_patches_exact_bounds() {
        let mut cache = DisplayCache::default();
        let mut source = vec![0; 8 * 6];
        let Upload::Full(image) = cache.prepare(&source, [8, 6]).unwrap() else {
            panic!("Initial upload must be full")
        };
        assert_eq!(image.size, [8, 6]);
        assert_eq!(Arc::strong_count(&image), 2);
        assert!(Arc::ptr_eq(cache.image.as_ref().unwrap(), &image));
        drop(image);
        let address = Arc::as_ptr(cache.image.as_ref().unwrap());
        assert!(matches!(
            cache.prepare(&source, [8, 6]).unwrap(),
            Upload::Unchanged
        ));
        source[2 * 8 + 3] = 0xff123456;
        let Upload::Partial { origin, image } = cache.prepare(&source, [8, 6]).unwrap() else {
            panic!("One changed pixel must be partial")
        };
        assert_eq!(origin, [3, 2]);
        assert_eq!(image.size, [1, 1]);
        assert_eq!(image.pixels, [Color32::from_rgb(0x12, 0x34, 0x56)]);
        assert_eq!(Arc::as_ptr(cache.image.as_ref().unwrap()), address);
        assert_eq!(
            cache.image.as_ref().unwrap().pixels[2 * 8 + 3],
            image.pixels[0]
        );
        assert!(matches!(
            cache.prepare(&source, [8, 6]).unwrap(),
            Upload::Unchanged
        ));
        source[1 * 8 + 2] = 0xff456789;
        source[4 * 8 + 6] = 0xff987654;
        let Upload::Partial { origin, image } = cache.prepare(&source, [8, 6]).unwrap() else {
            panic!("Bounded patch expected")
        };
        assert_eq!(origin, [2, 1]);
        assert_eq!(image.size, [5, 4]);
        for y in 0..6 {
            for x in 0..8 {
                assert_eq!(
                    cache.image.as_ref().unwrap().pixels[y * 8 + x],
                    displayed(source[y * 8 + x], x, y)
                );
            }
        }
    }
    #[test]
    fn compact_rows_match_full_checker_and_reject_missing_or_shared_baselines() {
        let size = [91, 47];
        let mut source = vec![0x403845bd; 91 * 47];
        let mut cache = DisplayCache::default();
        let rect = [12, 5, 15, 7];
        assert!(cache.prepare_region(&[0; 6], size, rect).is_err());
        let Upload::Full(pending) = cache.prepare(&source, size).unwrap() else {
            panic!()
        };
        assert!(!cache.can_patch(size));
        assert!(cache.prepare_region(&[0; 6], size, rect).is_err());
        drop(pending);
        assert!(cache.can_patch(size));
        assert!(cache.prepare_region(&[0; 5], size, rect).is_err());
        assert!(cache.prepare_region(&[0; 6], size, [89, 1, 92, 3]).is_err());
        assert!(cache.prepare_region(&[], size, [0, 5, 0, 6]).is_err());
        assert!(matches!(
            cache.prepare(&source, size).unwrap(),
            Upload::Unchanged
        ));
        let address = Arc::as_ptr(cache.image.as_ref().unwrap());
        for i in 0..96usize {
            let left = i * 19 % 84;
            let top = i * 23 % 38;
            let rect = [left, top, left + 7, top + 9];
            let updated = (i * 13 + 1) % 63;
            let x = left + updated % 7;
            let y = top + updated / 7;
            source[y * 91 + x] = 0xaaff0000 | (i as u32 * 311);
            let mut rows = vec![];
            for iy in top..top + 9 {
                rows.extend_from_slice(&source[iy * 91 + left..iy * 91 + left + 7]);
            }
            let Upload::Partial { origin, image } =
                cache.prepare_region(&rows, size, rect).unwrap()
            else {
                panic!("patch {i}")
            };
            assert_eq!(origin, [x, y]);
            assert_eq!(image.size, [1, 1]);
            assert!(matches!(
                cache.prepare_region(&rows, size, rect).unwrap(),
                Upload::Unchanged
            ));
            assert_eq!(
                cache.image.as_ref().unwrap().pixels,
                canvas_image(source.clone(), size).pixels
            );
            assert_eq!(Arc::as_ptr(cache.image.as_ref().unwrap()), address);
        }
    }

    #[test]
    fn pending_shared_upload_is_immutable_and_forces_full_replacement() {
        let mut cache = DisplayCache::default();
        let mut source = vec![0; 8 * 6];
        let Upload::Full(pending) = cache.prepare(&source, [8, 6]).unwrap() else {
            panic!()
        };
        let old = pending.pixels.clone();
        source[3] = 0xff123456;
        let Upload::Full(next) = cache.prepare(&source, [8, 6]).unwrap() else {
            panic!("A still-shared CPU image must not be mutated")
        };
        assert_eq!(pending.pixels, old);
        assert!(!Arc::ptr_eq(&pending, &next));
        assert_eq!(next.pixels[3], Color32::from_rgb(0x12, 0x34, 0x56));
        assert!(matches!(
            cache.prepare(&source, [8, 6]).unwrap(),
            Upload::Unchanged
        ));
    }
    #[test]
    fn display_validation_and_hidden_rgb_changes_leave_published_cache_unchanged() {
        let mut cache = DisplayCache::default();
        let mut source = vec![0; 8 * 6];
        drop(cache.prepare(&source, [8, 6]).unwrap());
        let address = Arc::as_ptr(cache.image.as_ref().unwrap());
        source[0] = 0x00123456;
        assert!(matches!(
            cache.prepare(&source, [8, 6]).unwrap(),
            Upload::Unchanged
        ));
        assert!(cache.prepare(&source, [0, 6]).is_err());
        assert!(cache.prepare(&source, [9, 6]).is_err());
        assert!(cache.prepare(&[], [usize::MAX, 2]).is_err());
        assert_eq!(Arc::as_ptr(cache.image.as_ref().unwrap()), address);
        assert!(matches!(
            cache.prepare(&vec![0; 6 * 8], [6, 8]).unwrap(),
            Upload::Full(_)
        ));
    }
}
