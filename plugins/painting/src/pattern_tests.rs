use super::*;

pub(super) fn options_for(bytes: &[u8], a8: bool, capped: bool) -> abi::ToolOptionsPattern {
    let mut base = super::options(capped, 1.);
    base.base.base.base.struct_size = std::mem::size_of::<abi::ToolOptionsPattern>() as u32;
    base.base.base.flags |= abi::TOOL_OPTION_TIP_GEOMETRY | abi::TOOL_OPTION_PATTERN;
    if a8 {
        base.base.base.flags |= abi::TOOL_OPTION_A8_TARGET;
    }
    abi::ToolOptionsPattern {
        base: abi::ToolOptionsSymmetry {
            base: abi::ToolOptionsTip {
                base,
                tip_shape: abi::TIP_SQUARE,
                roundness: 1.,
                angle: 0.,
                reserved: 0,
            },
            axes: 0,
            anchor_x: 0.5,
            anchor_y: 0.5,
            reserved: 0,
        },
        tip_bitmap: if bytes.is_empty() {
            abi::Bytes {
                data: std::ptr::null(),
                len: 0,
            }
        } else {
            abi::Bytes::borrowed(bytes)
        },
        texture: 0,
        texture_scale: 1,
        texture_depth: 1.,
        reserved: 0,
    }
}
fn apply(state: &mut State, op: &abi::ToolOptionsPattern) -> i32 {
    unsafe {
        configure(
            (state as *mut State).cast(),
            &op.base.base.base.base.base.base,
        )
    }
}

#[test]
fn pattern_configuration_rejects_torn_and_invalid_tails_before_replacing_the_stamp() {
    assert_ne!(crate::OPTIONS.features & abi::TOOL_OPTION_PATTERN, 0);
    let mut state = State::default();
    let bytes = vec![255; 4096];
    let blank = vec![0; 4096];
    assert_eq!(
        apply(&mut state, &options_for(&bytes, false, false)),
        abi::OK
    );
    for size in 96..128 {
        let mut op = options_for(&bytes, false, false);
        op.base.base.base.base.base.base.struct_size = size;
        assert_eq!(apply(&mut state, &op), abi::ERROR);
    }
    for case in 0..11 {
        let mut op = options_for(&bytes, false, false);
        match case {
            0 => op.texture = 4,
            1 => op.texture_depth = f32::NAN,
            2 => op.texture_depth = 1.1,
            3 => op.texture_scale = 0,
            4 => op.texture_scale = 9,
            5 => op.reserved = 1,
            6 => op.tip_bitmap.len -= 1,
            7 => op.tip_bitmap.data = std::ptr::null(),
            8 => op.tip_bitmap = abi::Bytes::borrowed(&blank),
            9 => op.tip_bitmap.len = 0,
            _ => op.base.base.base.base.base.flags &= !abi::TOOL_OPTION_PATTERN,
        }
        assert_eq!(apply(&mut state, &op), abi::ERROR);
        assert!(state.pattern.active());
    }
    let old = super::options(false, 1.);
    assert_eq!(
        unsafe { configure((&mut state as *mut State).cast(), &old.base.base.base) },
        abi::OK
    );
    assert!(!state.pattern.active());
}

fn mark(op: &abi::ToolOptionsPattern, a8: bool, erase: bool, x: f32, radius: f32) -> Host {
    let mut state = State::default();
    assert_eq!(apply(&mut state, op), abi::OK);
    let mut host = Host::new(
        64,
        64,
        if erase { 0xffabcdef } else { 0 },
        if erase { 0 } else { 255 },
    );
    let mut table = host.table(a8);
    table.base.base.pixels = legacy_rgba;
    table.base.a8 = a8.then_some(legacy_a8);
    let params = abi::ToolParameters {
        radius,
        opacity: 1.,
        hardness: 1.,
        color: 0,
        stabilizer: 0.,
        pressure_gamma: 1.,
        minimum_radius: 0.,
        flags: 0,
    };
    for phase in [abi::DOWN, abi::UP] {
        let sample = abi::ToolSample {
            phase,
            flags: 0,
            x,
            y: 32.,
            pressure: 1.,
            time: 0,
            view_x: x,
            view_y: 32.,
            width: 64,
            height: 64,
            zoom: 1.,
        };
        assert_eq!(
            state.input(
                if erase { 2 } else { 1 },
                sample,
                Some(params),
                &table.base.base,
                &mut Default::default()
            ),
            abi::OK
        );
        if phase == abi::DOWN {
            assert_eq!(apply(&mut state, op), abi::ERROR);
        }
    }
    host.gaps_unchanged();
    host
}

#[test]
fn pattern_asymmetric_bitmap_rotates_and_mirrors_on_both_domains_and_opacity_modes() {
    let bytes: Vec<u8> = (0..4096)
        .map(|i| if i % 64 < 32 { 255 } else { 0 })
        .collect();
    for a8 in [false, true] {
        for capped in [false, true] {
            for erase in [false, true] {
                let mut op = options_for(&bytes, a8, capped);
                op.base.axes = abi::SYMMETRY_X;
                op.base.base.base.base.base.flags |= abi::TOOL_OPTION_SYMMETRY;
                let weight = |host: &Host, x: usize, y: usize| {
                    let i = y * host.stride + x;
                    match (a8, erase) {
                        (true, false) => 255 - host.mask[i],
                        (true, true) => host.mask[i],
                        (false, false) => (host.pixels[i] >> 24) as u8,
                        (false, true) => 255 - (host.pixels[i] >> 24) as u8,
                    }
                };
                let pair = mark(&op, a8, erase, 16., 8.);
                assert_eq!(weight(&pair, 12, 32), 255);
                assert_eq!(weight(&pair, 19, 32), 0);
                for y in 0..64 {
                    for x in 0..32 {
                        assert_eq!(weight(&pair, x, y), weight(&pair, 63 - x, y));
                    }
                }
                op.base.base.angle = 90.;
                let rotated = mark(&op, a8, erase, 16., 8.);
                assert_eq!(weight(&rotated, 16, 28), 255);
                assert_eq!(weight(&rotated, 16, 36), 0);
                assert_eq!(weight(&rotated, 48, 28), 255);
            }
        }
    }
}

#[test]
fn pattern_texture_stays_in_document_coordinates_and_respects_depth_and_pitch() {
    for kind in [abi::TEXTURE_PAPER, abi::TEXTURE_CANVAS, abi::TEXTURE_DOTS] {
        let mut op = options_for(&[], false, false);
        op.texture = kind;
        let a = mark(&op, false, false, 24., 16.);
        let b = mark(&op, false, false, 30., 16.);
        let value = |h: &Host, x: usize, y: usize| (h.pixels[y * h.stride + x] >> 24) as u8;
        let mut distinct = false;
        for y in 22..42 {
            for x in 16..38 {
                assert_eq!(value(&a, x, y), value(&b, x, y));
                distinct |= value(&a, x, y) != value(&a, 16, 22);
            }
        }
        assert!(distinct);
        op.texture_depth = 0.5;
        let softened = mark(&op, false, false, 24., 16.);
        for x in 16..38 {
            let full = value(&a, x, 32);
            assert_eq!(
                value(&softened, x, 32),
                ((255 + full as u16) as f32 * 0.5).round() as u8
            );
        }
        op.texture_scale = 2;
        let scaled = mark(&op, false, false, 24., 16.);
        for x in (16..38).step_by(2) {
            assert_eq!(value(&scaled, x, 32), value(&scaled, x + 1, 32));
        }
    }
}
