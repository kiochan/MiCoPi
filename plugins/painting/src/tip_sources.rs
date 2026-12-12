//! Explicit brush-authoring requests. No tool instance, history or document writes.
use crate::{pattern::Pattern, tip::Tip};
use micopi_plugin_api as abi;

const SIDE: usize = abi::TIP_BITMAP_SIDE;
const SWATCH: usize = abi::TIP_PREVIEW_SIDE;

// Check the SDK loader signature on every platform, including standalone DLL builds.
const _: abi::TipSourcesEntry = micopi_tip_sources_v1;
static API: abi::TipSourcesApiStroke = abi::TipSourcesApiStroke {
    base: abi::TipSourcesApi {
        abi_version: 1,
        struct_size: std::mem::size_of::<abi::TipSourcesApiStroke>() as u32,
        capture: Some(capture),
        preview: Some(preview),
    },
    stroke: Some(crate::stroke_preview::render),
};
#[no_mangle]
pub extern "C" fn micopi_tip_sources_v1() -> *const abi::TipSourcesApi {
    &API.base
}

struct Plane<'a, T> {
    rows: &'a [T],
    stride: usize,
}
impl<T> Plane<'_, T> {
    fn at(&self, x: usize, y: usize) -> &T {
        &self.rows[y * self.stride + x]
    }
}

// The ABI guarantees readable memory. Bound the exact row span before borrowing it.
unsafe fn plane<'a, T>(
    data: *const T,
    len: usize,
    stride: u32,
    width: u32,
    height: u32,
) -> Option<Plane<'a, T>> {
    if data.is_null()
        || !data.is_aligned()
        || stride < width
        || !(1..=4096).contains(&width)
        || !(1..=4096).contains(&height)
    {
        return None;
    }
    let stride = stride as usize;
    let used = stride
        .checked_mul(height as usize - 1)?
        .checked_add(width as usize)?;
    let bytes = used.checked_mul(std::mem::size_of::<T>())?;
    if used > len || bytes > isize::MAX as usize || (data as usize).checked_add(bytes).is_none() {
        return None;
    }
    Some(Plane {
        rows: unsafe { std::slice::from_raw_parts(data, used) },
        stride,
    })
}

struct Source<'a> {
    raster: Plane<'a, u32>,
    selection: Option<Plane<'a, u8>>,
    mode: u32,
}
impl Source<'_> {
    #[inline]
    fn sample(&self, x: usize, y: usize) -> u32 {
        let mask = self.selection.as_ref().map_or(255, |p| *p.at(x, y) as u32);
        if self.mode == abi::TIP_CAPTURE_SELECTION || mask == 0 {
            return mask;
        }
        let word = *self.raster.at(x, y);
        let alpha = word >> 24;
        if self.mode == abi::TIP_CAPTURE_ALPHA {
            return (alpha * mask + 127) / 255;
        }
        let gray =
            (54 * ((word >> 16) & 255) + 183 * ((word >> 8) & 255) + 19 * (word & 255) + 128) >> 8;
        (alpha * mask * (255 - gray) + 32512) / 65025
    }

    fn render(&self, w: usize, h: usize, out: &mut [u8]) {
        // An explicit selection defines the frame, including any intentional
        // whitespace. Without it, remove transparent or paper-white margins.
        let (mut left, mut top, mut right, mut bottom) = (w, h, 0, 0);
        for y in 0..h {
            for x in 0..w {
                let covered = match &self.selection {
                    Some(p) => *p.at(x, y) != 0,
                    None => self.sample(x, y) != 0,
                };
                if covered {
                    left = left.min(x);
                    top = top.min(y);
                    right = right.max(x + 1);
                    bottom = bottom.max(y + 1);
                }
            }
        }
        if left >= right || top >= bottom {
            return;
        }
        let width = right - left;
        let height = bottom - top;
        let side = width.max(height);
        let xs = spans(side, width);
        let ys = spans(side, height);
        let area = (2 * side) as u64 * (2 * side) as u64;
        for (oy, rows) in ys.iter().enumerate() {
            for (ox, cols) in xs.iter().enumerate() {
                let mut sum = 0u64;
                for y in rows.range() {
                    let mut line = 0u64;
                    for x in cols.range() {
                        line += self.sample(left + x, top + y) as u64 * cols.weight(x);
                    }
                    sum += line * rows.weight(y);
                }
                out[oy * SIDE + ox] = ((sum + area / 2) / area) as u8;
            }
        }
    }
}

// Exact box integration. In doubled grid coordinates one input pixel spans
// 128 units and an output pixel spans 2*side. Odd padding stays centered.
const PITCH: usize = 2 * SIDE;
struct Span {
    start: usize,
    end: usize,
}
impl Span {
    fn range(&self) -> std::ops::Range<usize> {
        self.start / PITCH..self.end.div_ceil(PITCH)
    }
    fn weight(&self, index: usize) -> u64 {
        (self.end.min((index + 1) * PITCH) - self.start.max(index * PITCH)) as u64
    }
}
fn spans(side: usize, len: usize) -> [Span; SIDE] {
    let edge = |i: usize| {
        (2 * i * side)
            .saturating_sub((side - len) * SIDE)
            .min(PITCH * len)
    };
    std::array::from_fn(|i| Span {
        start: edge(i),
        end: edge(i + 1),
    })
}

unsafe extern "C" fn capture(
    src: *const abi::OriginPixels,
    selection: *const abi::Coverage,
    mode: u32,
    dst: *mut u8,
    len: usize,
) -> i32 {
    if src.is_null()
        || selection.is_null()
        || dst.is_null()
        || len != SIDE * SIDE
        || (dst as usize).checked_add(len).is_none()
        || !matches!(
            mode,
            abi::TIP_CAPTURE_ALPHA | abi::TIP_CAPTURE_INK | abi::TIP_CAPTURE_SELECTION
        )
    {
        return abi::ERROR;
    }
    let src = unsafe { src.read_unaligned() };
    let mask = unsafe { selection.read_unaligned() };
    if src.origin_x != 0 || src.origin_y != 0 {
        return abi::ERROR;
    }
    let Some(raster) = (unsafe { plane(src.data, src.len, src.stride, src.width, src.height) })
    else {
        return abi::ERROR;
    };
    let selection = if mask.data.is_null() {
        if mode == abi::TIP_CAPTURE_SELECTION
            || (mask.len, mask.stride, mask.width, mask.height) != (0, 0, 0, 0)
        {
            return abi::ERROR;
        }
        None
    } else {
        if (mask.width, mask.height) != (src.width, src.height) {
            return abi::ERROR;
        }
        let Some(p) = (unsafe { plane(mask.data, mask.len, mask.stride, mask.width, mask.height) })
        else {
            return abi::ERROR;
        };
        Some(p)
    };
    let mut tile = [0; SIDE * SIDE];
    let source = Source {
        raster,
        selection,
        mode,
    };
    source.render(src.width as usize, src.height as usize, &mut tile);
    unsafe { std::ptr::copy_nonoverlapping(tile.as_ptr(), dst, len) };
    abi::OK
}

unsafe extern "C" fn preview(request: *const abi::TipPreview, dst: *mut u8, len: usize) -> i32 {
    if request.is_null()
        || dst.is_null()
        || len != SWATCH * SWATCH
        || (dst as usize).checked_add(len).is_none()
    {
        return abi::ERROR;
    }
    let p = unsafe { request.read_unaligned() };
    if p.reserved != 0 || !(0. ..=1.).contains(&p.hardness) {
        return abi::ERROR;
    }
    let Some(tip) = Tip::new(p.tip_shape, p.roundness, p.angle) else {
        return abi::ERROR;
    };
    let Some(pattern) = (unsafe {
        Pattern::default().source(p.tip_bitmap, p.texture, p.texture_scale, p.texture_depth)
    }) else {
        return abi::ERROR;
    };
    let geometry = tip.geometry(SIDE as f32 * 0.5).patterned(&pattern, tip, 0);
    let center = SWATCH as f32 * 0.5;
    let output = unsafe { std::slice::from_raw_parts_mut(dst, len) };
    for (i, pixel) in output.iter_mut().enumerate() {
        *pixel = (255. * geometry.coverage_at(i % SWATCH, i / SWATCH, center, center, p.hardness))
            .round() as u8;
    }
    abi::OK
}

#[cfg(test)]
#[path = "tip_sources_tests.rs"]
mod tests;
