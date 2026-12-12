use super::pattern_tests::options_for;
use super::*;

fn options_for_dabs(a8: bool, capped: bool) -> abi::ToolOptionsDynamics {
    let mut base = options_for(&[], a8, capped);
    base.base.axes = abi::SYMMETRY_X;
    let header = &mut base.base.base.base.base.base;
    header.flags |= abi::TOOL_OPTION_SYMMETRY | abi::TOOL_OPTION_DYNAMICS;
    header.flags &= !abi::TOOL_OPTION_PATTERN;
    header.base.struct_size = std::mem::size_of::<abi::ToolOptionsDynamics>() as u32;
    header.base.spacing = 0.5;
    base.base.base.roundness = 0.5;
    abi::ToolOptionsDynamics {
        base,
        size_jitter: 0.45,
        opacity_jitter: 0.3,
        angle_jitter: 105.,
        scatter: 0.55,
        color_jitter: 0.75,
        alternate_rgb: 0x00ff28,
        seed: 315,
        stabilizer_mode: abi::STABILIZER_CLASSIC,
    }
}
fn configure_dynamics(state: &mut State, op: &abi::ToolOptionsDynamics) -> i32 {
    unsafe {
        configure(
            (state as *mut State).cast(),
            &op.base.base.base.base.base.base.base,
        )
    }
}

#[test]
fn variation_options_have_checked_tails_and_legacy_prefixes_reset_every_field() {
    assert_ne!(crate::OPTIONS.features & abi::TOOL_OPTION_DYNAMICS, 0);
    let mut state = State::default();
    let mut op = options_for_dabs(false, false);
    op.stabilizer_mode = abi::STABILIZER_ADAPTIVE;
    assert_eq!(configure_dynamics(&mut state, &op), abi::OK);
    let old = state.variation;
    assert!(old.is_some() && state.filter.adaptive());
    for bytes in 128..160 {
        let mut bad = options_for_dabs(false, false);
        bad.base.base.base.base.base.base.base.struct_size = bytes;
        assert_eq!(configure_dynamics(&mut state, &bad), abi::ERROR);
    }
    for case in 0..10 {
        let mut bad = options_for_dabs(false, false);
        match case {
            0 => bad.angle_jitter = f32::NAN,
            1 => bad.size_jitter = 1.1,
            2 => bad.opacity_jitter = -0.1,
            3 => bad.angle_jitter = 180.1,
            4 => bad.scatter = 2.1,
            5 => bad.color_jitter = f32::INFINITY,
            6 => bad.alternate_rgb = 0x1000000,
            7 => bad.stabilizer_mode = 2,
            8 => bad.base.base.base.base.base.base.flags &= !abi::TOOL_OPTION_DYNAMICS,
            _ => bad.base.texture_scale = 0,
        }
        assert_eq!(configure_dynamics(&mut state, &bad), abi::ERROR);
        assert_eq!(state.variation, old);
        assert!(state.filter.adaptive());
    }
    let old = options(false, 1.);
    assert_eq!(
        unsafe { configure((&mut state as *mut State).cast(), &old.base.base.base) },
        abi::OK
    );
    assert!(state.variation.is_none() && !state.filter.adaptive());
}

fn paint(op: &abi::ToolOptionsDynamics, a8: bool, erase: bool, steps: u32) -> Host {
    paint_at(op, a8, erase, steps, 1., true)
}

fn paint_at(
    op: &abi::ToolOptionsDynamics,
    a8: bool,
    erase: bool,
    steps: u32,
    pressure: f32,
    pen: bool,
) -> Host {
    let mut state = State::default();
    assert_eq!(configure_dynamics(&mut state, op), abi::OK);
    let mut host = Host::new(
        64,
        64,
        if erase { 0xff123456 } else { 0 },
        if erase { 0 } else { 255 },
    );
    let mut table = host.table(a8);
    table.base.base.pixels = legacy_rgba;
    table.base.a8 = a8.then_some(legacy_a8);
    let params = abi::ToolParameters {
        radius: 4.,
        opacity: 0.9,
        hardness: 1.,
        color: 0x9a1840,
        stabilizer: 0.,
        pressure_gamma: 1.,
        minimum_radius: 0.,
        flags: abi::PRESSURE_SIZE | abi::PRESSURE_OPACITY,
    };
    for i in 0..=steps {
        let x = 8. + 12. * i as f32 / steps as f32;
        let sample = abi::ToolSample {
            phase: if i == 0 {
                abi::DOWN
            } else if i == steps {
                abi::UP
            } else {
                abi::MOVE
            },
            flags: if pen { abi::PEN } else { 0 },
            x,
            y: 32.,
            pressure,
            time: i * 4,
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
        if i == 0 {
            assert_eq!(configure_dynamics(&mut state, op), abi::ERROR);
        }
    }
    host.gaps_unchanged();
    host
}

fn pressure_options(a8: bool, capped: bool) -> abi::ToolOptionsPressureCurve {
    let mut op = abi::ToolOptionsPressureCurve {
        base: options_for_dabs(a8, capped),
        points: [35, 70, 95],
        reserved: 0,
    };
    let header = &mut op.base.base.base.base.base.base.base;
    header.base.struct_size = std::mem::size_of::<abi::ToolOptionsPressureCurve>() as u32;
    header.flags |= abi::TOOL_OPTION_PRESSURE_CURVE;
    op
}

#[test]
fn pressure_curve_tail_is_optional_checked_and_reset_on_old_contacts() {
    assert_ne!(crate::OPTIONS.features & abi::TOOL_OPTION_PRESSURE_CURVE, 0);
    let mut state = State::default();
    let op = pressure_options(false, false);
    assert_eq!(configure_dynamics(&mut state, &op.base), abi::OK);
    let original = state.pressure_curve.unwrap();
    assert_eq!(original.sample(0.5), 0.7);
    for bytes in 160..176 {
        let mut bad = pressure_options(false, false);
        bad.base.base.base.base.base.base.base.base.struct_size = bytes;
        assert_eq!(configure_dynamics(&mut state, &bad.base), abi::ERROR);
    }
    for case in 0..5 {
        let mut bad = pressure_options(false, false);
        match case {
            0 => bad.points = [30, 10, 95],
            1 => bad.points = [10, 20, 101],
            2 => bad.reserved = 1,
            3 => bad.base.base.base.base.base.base.base.flags &= !abi::TOOL_OPTION_PRESSURE_CURVE,
            _ => bad.base.scatter = f32::NAN,
        }
        assert_eq!(configure_dynamics(&mut state, &bad.base), abi::ERROR);
        assert_eq!(state.pressure_curve, Some(original));
    }
    let old = options_for_dabs(false, false);
    assert_eq!(configure_dynamics(&mut state, &old), abi::OK);
    assert!(state.pressure_curve.is_none());
}

#[test]
fn pressure_curve_matches_equivalent_pen_samples_on_rgba_and_a8_and_ignores_mouse() {
    for a8 in [false, true] {
        for erase in [false, true] {
            for capped in [false, true] {
                let op = pressure_options(a8, capped);
                let old = options_for_dabs(a8, capped);
                for (raw, mapped, pen) in [(0.5, 0.7, true), (0.5, 0.5, false), (0., 0., true)] {
                    let actual = paint_at(&op.base, a8, erase, 3, raw, pen);
                    let expected = paint_at(&old, a8, erase, 3, mapped, pen);
                    assert_eq!(actual.calls, expected.calls);
                    assert_eq!(actual.pixels, expected.pixels);
                    assert_eq!(actual.mask, expected.mask);
                    if raw == 0. {
                        assert_eq!(actual.calls, 0);
                    }
                }
            }
        }
    }
}

#[test]
fn variation_keeps_seed_and_dab_sequence_stable_over_symmetry_and_move_chunking() {
    for a8 in [false, true] {
        for erase in [false, true] {
            for capped in [false, true] {
                let mut op = options_for_dabs(a8, capped);
                let one = paint(&op, a8, erase, 1);
                let many = paint(&op, a8, erase, 12);
                // Minor diameter 4 × spacing 0.5 gives seven centers over
                // twelve pixels, each with a separate reflected impression.
                assert_eq!(one.calls, 14);
                assert_eq!(one.calls, many.calls);
                assert_eq!(one.pixels, many.pixels);
                assert_eq!(one.mask, many.mask);
                for y in 0..64 {
                    for x in 0..32 {
                        let left = y * one.stride + x;
                        let right = y * one.stride + 63 - x;
                        assert!((one.pixels[left] >> 24).abs_diff(one.pixels[right] >> 24) <= 1);
                        assert!(one.mask[left].abs_diff(one.mask[right]) <= 1);
                    }
                }
                op.seed += 1;
                let other = paint(&op, a8, erase, 1);
                assert!(one.pixels != other.pixels || one.mask != other.mask);
            }
        }
    }
}

#[test]
fn variation_tint_uses_the_second_swatch_without_touching_erase_or_mask_values() {
    for capped in [false, true] {
        let mut op = options_for_dabs(false, capped);
        op.color_jitter = 1.;
        let painted = paint(&op, false, false, 1);
        let erased = paint(&op, false, true, 1);
        let mut colors = std::collections::BTreeSet::new();
        for row in painted.pixels.chunks_exact(painted.stride) {
            for &word in &row[..64] {
                if word >> 24 != 0 {
                    colors.insert(word & 0xffffff);
                }
            }
        }
        if capped {
            assert_eq!(colors.len(), 1);
        } else {
            assert!(colors.len() > 1);
        }
        op.color_jitter = 0.;
        let plain = paint(&op, false, false, 1);
        assert_ne!(painted.pixels, plain.pixels);
        assert!(painted
            .pixels
            .iter()
            .zip(&plain.pixels)
            .all(|(&a, &b)| a >> 24 == b >> 24));
        assert_eq!(erased.pixels, paint(&op, false, true, 1).pixels);
        let mut mask = options_for_dabs(true, capped);
        let tinted = paint(&mask, true, false, 1);
        mask.color_jitter = 0.;
        assert_eq!(tinted.mask, paint(&mask, true, false, 1).mask);
    }
}
