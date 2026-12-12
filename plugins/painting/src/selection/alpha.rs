//! Read-only layer silhouettes. Output doubles as the row union scratch.
use micopi_plugin_api as abi;
use std::mem::size_of;

pub(super) unsafe extern "C" fn select(
    layers: *const abi::Pixels,
    count: usize,
    mode: u32,
    previous: *const abi::Coverage,
    output: *mut u8,
    len: usize,
) -> i32 {
    if layers.is_null()
        || !layers.is_aligned()
        || !(1..=16).contains(&count)
        || previous.is_null()
        || !previous.is_aligned()
        || mode > 3
        || output.is_null()
        || !(1..=4096 * 4096).contains(&len)
    {
        return abi::ERROR;
    }
    let start = output as usize;
    let Some(end) = start.checked_add(len) else {
        return abi::ERROR;
    };
    let disjoint = |address: usize, size: usize| {
        address
            .checked_add(size)
            .is_some_and(|stop| stop <= start || end <= address)
    };
    if !disjoint(layers as usize, count * size_of::<abi::Pixels>())
        || !disjoint(previous as usize, size_of::<abi::Coverage>())
    {
        return abi::ERROR;
    }
    let sources = std::slice::from_raw_parts(layers, count);
    let first = &sources[0];
    let dimensions = (first.width, first.height);
    let previous = &*previous;
    if !super::valid(previous)
        || (!previous.data.is_null()
            && ((previous.width, previous.height) != dimensions
                || !disjoint(previous.data as usize, previous.len)))
        || sources.iter().any(|source| {
            !super::transfer::valid(source)
                || !source.data.is_aligned()
                || (source.width, source.height) != dimensions
                || !disjoint(source.data as usize, source.len * size_of::<u32>())
        })
        || len != first.width as usize * first.height as usize
    {
        return abi::ERROR;
    }

    // The host can lend large canvases. Keep the union row hot even with
    // many sources, then subtract/intersect the combined silhouette once.
    let width = first.width as usize;
    let result = std::slice::from_raw_parts_mut(output, len);
    for (y, row) in result.chunks_exact_mut(width).enumerate() {
        for (i, source) in sources.iter().enumerate() {
            let rgba =
                std::slice::from_raw_parts(source.data.add(y * source.stride as usize), width);
            if i == 0 {
                for (value, pixel) in row.iter_mut().zip(rgba) {
                    *value = (pixel >> 24) as u8;
                }
            } else {
                for (value, pixel) in row.iter_mut().zip(rgba) {
                    *value = (*value).max((pixel >> 24) as u8);
                }
            }
        }
        if mode != 0 {
            if previous.data.is_null() {
                if mode >= 2 {
                    row.fill(0);
                }
            } else {
                let old = std::slice::from_raw_parts(
                    previous.data.add(y * previous.stride as usize),
                    width,
                );
                for (value, &old) in row.iter_mut().zip(old) {
                    *value = super::combine(mode, old, *value);
                }
            }
        }
    }
    abi::OK
}

#[cfg(test)]
mod tests {
    use super::*;
    fn pixels(bytes: &[u32], width: u32, height: u32, stride: u32) -> abi::Pixels {
        abi::Pixels {
            data: bytes.as_ptr().cast_mut(),
            len: bytes.len(),
            width,
            height,
            stride,
            origin_x: 0,
            origin_y: 0,
        }
    }
    fn run(sources: &[abi::Pixels], old: &abi::Coverage, mode: u32, out: &mut [u8]) -> i32 {
        unsafe {
            select(
                sources.as_ptr(),
                sources.len(),
                mode,
                old,
                out.as_mut_ptr(),
                out.len(),
            )
        }
    }

    #[test]
    fn union_then_combine_handles_soft_coverage_padding_and_hidden_rgb() {
        let a = [
            0x00ffffff, 0x7f001122, 0xff445566, 0xffffeeee, 0x08000000, 0x42aabbcc, 0xc0ffffff,
        ];
        let b = [
            0x00000000, 0x7effffff, 0xc0000000, 0x40000000, 0x42000000, 0x80000000,
        ];
        let old = [255, 200, 100, 55, 255, 90, 64, 200];
        let previous = abi::Coverage {
            data: old.as_ptr(),
            len: old.len(),
            width: 3,
            height: 2,
            stride: 5,
        };
        let sources = [pixels(&a, 3, 2, 4), pixels(&b, 3, 2, 3)];
        for (mode, expected) in [
            (0, [0, 127, 255, 64, 66, 192]),
            (1, [255, 200, 255, 90, 66, 200]),
            (2, [255, 73, 0, 26, 0, 8]),
            (3, [0, 127, 100, 64, 64, 192]),
        ] {
            let mut out = [222; 8];
            assert_eq!(run(&sources, &previous, mode, &mut out[1..7]), abi::OK);
            assert_eq!(&out[1..7], &expected);
            assert_eq!((out[0], out[7]), (222, 222));
        }
    }

    #[test]
    fn all_alpha_pairs_and_sixteen_sources_match_an_independent_reference() {
        let image = (0..=65535u32)
            .map(|p| ((p & 255) << 24) | 0x00765432)
            .collect::<Vec<_>>();
        let old = (0..=65535u32).map(|p| (p >> 8) as u8).collect::<Vec<_>>();
        let mask = abi::Coverage {
            data: old.as_ptr(),
            len: old.len(),
            width: 256,
            height: 256,
            stride: 256,
        };
        let sources = (0..16)
            .map(|_| pixels(&image, 256, 256, 256))
            .collect::<Vec<_>>();
        let mut out = vec![0; image.len()];
        for mode in 0..4 {
            assert_eq!(run(&sources, &mask, mode, &mut out), abi::OK);
            for (p, value) in out.iter().enumerate() {
                let (a, b) = (p / 256, p % 256);
                let expected = match mode {
                    0 => b,
                    1 => a.max(b),
                    2 => a.saturating_sub(b),
                    _ => a.min(b),
                };
                assert_eq!(*value as usize, expected);
            }
            assert_eq!(
                run(&sources[..1], &abi::Coverage::default(), mode, &mut out),
                abi::OK
            );
            assert!(out
                .iter()
                .enumerate()
                .all(|(p, &n)| n == if mode < 2 { p as u8 } else { 0 }));
        }
    }

    #[test]
    fn rejects_all_bad_descriptors_before_touching_output() {
        let mut rgba = [0x12345678; 4];
        let mut out = [33; 4];
        let none = abi::Coverage::default();
        for n in [0, 17] {
            let bad = (0..n).map(|_| pixels(&rgba, 2, 2, 2)).collect::<Vec<_>>();
            assert_eq!(run(&bad, &none, 0, &mut out), abi::ERROR);
        }
        let mut layers = [pixels(&rgba, 2, 2, 2), pixels(&rgba, 2, 2, 2)];
        assert_eq!(run(&layers, &none, 4, &mut out), abi::ERROR);
        assert_eq!(run(&layers, &none, 0, &mut out[..3]), abi::ERROR);
        let overlap = abi::Coverage {
            data: out.as_ptr(),
            width: 2,
            height: 2,
            stride: 2,
            len: 4,
        };
        assert_eq!(run(&layers, &overlap, 1, &mut out), abi::ERROR);
        layers[1] = pixels(&rgba, 1, 4, 1);
        assert_eq!(run(&layers, &none, 0, &mut out), abi::ERROR);
        layers[1] = pixels(&rgba, 2, 2, 2);
        layers[1].len = 3;
        assert_eq!(run(&layers, &none, 0, &mut out), abi::ERROR);
        layers[1] = pixels(&rgba, 2, 2, 2);
        layers[1].origin_y = 1;
        assert_eq!(run(&layers, &none, 0, &mut out), abi::ERROR);
        layers[1] = pixels(&rgba, 2, 2, 2);
        assert_eq!(
            unsafe { select(layers.as_ptr(), 2, 0, &none, rgba.as_mut_ptr().cast(), 4) },
            abi::ERROR
        );
        layers[1].data = std::ptr::null_mut();
        assert_eq!(run(&layers, &none, 0, &mut out), abi::ERROR);
        assert_eq!(out, [33; 4]);
        assert_eq!(rgba, [0x12345678; 4]);
    }
}
