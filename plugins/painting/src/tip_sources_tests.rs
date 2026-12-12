use super::*;

fn image(pixels: &[u32], w: u32, h: u32, stride: u32) -> abi::OriginPixels {
    abi::OriginPixels {
        data: pixels.as_ptr(),
        len: pixels.len(),
        width: w,
        height: h,
        stride,
        origin_x: 0,
        origin_y: 0,
    }
}
fn sample(src: &abi::OriginPixels, mask: &abi::Coverage, mode: u32) -> Vec<u8> {
    let mut tile = vec![42; SIDE * SIDE];
    let api = unsafe { &*micopi_tip_sources_v1() };
    assert_eq!(
        unsafe { (api.capture.unwrap())(src, mask, mode, tile.as_mut_ptr(), tile.len()) },
        abi::OK
    );
    tile
}
#[test]
fn tight_alpha_crop_centers_an_odd_padded_row_and_preserves_partial_alpha() {
    let source = [
        0, 0, 0, 0, 0xff000000, 0, 0x80000000, 0xff000000, 0, 0xff000000, 0, 0, 0, 0,
    ];
    let src = image(&source, 4, 3, 5);
    let tile = sample(&src, &abi::Coverage::default(), abi::TIP_CAPTURE_ALPHA);
    for (i, p) in tile.iter().enumerate() {
        assert_eq!(
            *p,
            if !(16..48).contains(&(i / SIDE)) {
                0
            } else if i % SIDE < 32 {
                128
            } else {
                255
            }
        );
    }
}
#[test]
fn ink_and_shape_use_the_selection_frame_without_reading_padding_or_hidden_rgb() {
    let source = [0xffffffff, 0xff000000, 0xff000000, 0x00010203, 0xffff0000];
    let data = [255, 128, 255, 255, 255];
    let mask = abi::Coverage {
        data: data.as_ptr(),
        len: data.len(),
        width: 2,
        height: 2,
        stride: 3,
    };
    let src = image(&source, 2, 2, 3);
    for (mode, values) in [
        (abi::TIP_CAPTURE_ALPHA, [255, 128, 0, 255]),
        (abi::TIP_CAPTURE_INK, [0, 128, 0, 201]),
        (abi::TIP_CAPTURE_SELECTION, [255, 128, 255, 255]),
    ] {
        let tile = sample(&src, &mask, mode);
        for (i, p) in tile.iter().enumerate() {
            assert_eq!(*p, values[(i / SIDE / 32) * 2 + (i % SIDE) / 32]);
        }
    }
    let blank = sample(
        &image(&[0xffffffff], 1, 1, 1),
        &abi::Coverage::default(),
        abi::TIP_CAPTURE_INK,
    );
    assert!(blank.iter().all(|&b| b == 0));
}
#[test]
fn area_filter_keeps_hairlines_on_both_sides_of_sample_boundaries() {
    let source = vec![0xff000000; 128 * 128];
    let mut selection = vec![0; 128 * 128];
    for y in 0..128 {
        selection[y * 128 + 63] = 255;
        selection[y * 128 + 64] = 255;
    }
    selection[0] = 255;
    selection[128 * 128 - 1] = 255;
    let mask = abi::Coverage {
        data: selection.as_ptr(),
        len: selection.len(),
        width: 128,
        height: 128,
        stride: 128,
    };
    let tile = sample(
        &image(&source, 128, 128, 128),
        &mask,
        abi::TIP_CAPTURE_ALPHA,
    );
    assert_eq!(tile[0], 64);
    assert_eq!(tile[4095], 64);
    for row in tile.chunks_exact(64) {
        assert_eq!(&row[31..33], &[128, 128]);
    }
}
#[test]
fn capture_rejects_bad_loans_and_modes_without_touching_output() {
    let source = [0xff000000; 4];
    let mut src = image(&source, 2, 2, 2);
    let mut dst = [89; SIDE * SIDE];
    let mut mask = abi::Coverage::default();
    for mode in [abi::TIP_CAPTURE_SELECTION, 999] {
        assert_eq!(
            unsafe { capture(&src, &mask, mode, dst.as_mut_ptr(), dst.len()) },
            abi::ERROR
        );
    }
    assert_eq!(
        unsafe { capture(&src, &mask, 0, dst.as_mut_ptr(), dst.len() - 1) },
        abi::ERROR
    );
    mask.width = 2;
    assert_eq!(
        unsafe { capture(&src, &mask, 0, dst.as_mut_ptr(), dst.len()) },
        abi::ERROR
    );
    mask.width = 0;
    src.len = 3;
    assert_eq!(
        unsafe { capture(&src, &mask, 0, dst.as_mut_ptr(), dst.len()) },
        abi::ERROR
    );
    src.len = 4;
    src.width = 4097;
    src.stride = 4097;
    assert_eq!(
        unsafe { capture(&src, &mask, 0, dst.as_mut_ptr(), dst.len()) },
        abi::ERROR
    );
    assert_eq!(dst, [89; SIDE * SIDE]);
}
#[test]
fn swatch_uses_native_tip_rotation_and_paper_coverage_and_never_mutates_a_bad_request() {
    let bitmap: Vec<u8> = (0..SIDE * SIDE)
        .map(|i| if i % SIDE < SIDE / 2 { 128 } else { 0 })
        .collect();
    let mut spec = abi::TipPreview {
        tip_bitmap: abi::Bytes::borrowed(&bitmap),
        tip_shape: abi::TIP_SQUARE,
        roundness: 1.,
        angle: 90.,
        hardness: 1.,
        texture: abi::TEXTURE_NONE,
        texture_scale: 1,
        texture_depth: 1.,
        reserved: 0,
    };
    let mut tile = vec![7; SWATCH * SWATCH];
    assert_eq!(
        unsafe { preview(&spec, tile.as_mut_ptr(), tile.len()) },
        abi::OK
    );
    for (i, &v) in tile.iter().enumerate() {
        assert_eq!(
            v,
            if (16..80).contains(&(i % SWATCH)) && (16..48).contains(&(i / SWATCH)) {
                128
            } else {
                0
            }
        );
    }
    spec.texture = abi::TEXTURE_DOTS;
    assert_eq!(
        unsafe { preview(&spec, tile.as_mut_ptr(), tile.len()) },
        abi::OK
    );
    assert_eq!(tile[19 * SWATCH + 19], 128);
    assert_eq!(tile[16 * SWATCH + 16], 0);
    let previous = tile.clone();
    spec.hardness = f32::NAN;
    assert_eq!(
        unsafe { preview(&spec, tile.as_mut_ptr(), tile.len()) },
        abi::ERROR
    );
    assert_eq!(tile, previous);
}
