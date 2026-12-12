use super::*;

fn parameters() -> abi::ToolParameters {
    abi::ToolParameters {
        radius: 8.,
        opacity: 1.,
        hardness: 1.,
        color: 0x806600,
        stabilizer: 0.,
        pressure_gamma: 1.,
        minimum_radius: 0.1,
        flags: abi::PRESSURE_SIZE,
    }
}
fn options() -> abi::ToolOptionsStroke {
    abi::ToolOptionsStroke {
        base: abi::ToolOptionsSelection {
            base: abi::ToolOptionsExt {
                base: abi::ToolOptions {
                    abi_version: 1,
                    struct_size: std::mem::size_of::<abi::ToolOptionsStroke>() as u32,
                    spacing: 0.11,
                    minimum_opacity: 0.,
                },
                flags: 0,
            },
            selection: Default::default(),
        },
        flow: 1.,
        reserved: 0,
    }
}
fn preview(id: u32, p: &abi::ToolParameters, op: &abi::ToolOptionsStroke) -> Vec<u8> {
    let mut dst = vec![42; W * H];
    let ptr = crate::tip_sources::micopi_tip_sources_v1();
    unsafe {
        assert_eq!(
            (*ptr).struct_size as usize,
            std::mem::size_of::<abi::TipSourcesApiStroke>()
        );
        let draw = (*ptr.cast::<abi::TipSourcesApiStroke>()).stroke.unwrap();
        assert_eq!(
            draw(id, p, &op.base.base.base, dst.as_mut_ptr(), dst.len()),
            abi::OK
        );
    }
    dst
}
fn strength(image: &[u8]) -> u32 {
    image.iter().map(|&v| v as u32).sum()
}

#[test]
fn preview_is_a_deterministic_pressure_sweep_with_spacing_and_stabilization() {
    let mut p = parameters();
    let mut op = options();
    let full = preview(1, &p, &op);
    assert_eq!(full, preview(1, &p, &op));
    assert_eq!(full[24 * W + 96], 255);
    assert_eq!(full[0], 0);
    for x in [63, 64, 127, 128] {
        assert!(full.chunks_exact(W).any(|row| row[x] == 255));
    }
    p.pressure_gamma = 2.5;
    assert!(strength(&preview(1, &p, &op)) < strength(&full));
    p.stabilizer = 0.9;
    assert_ne!(
        preview(1, &p, &op),
        preview(
            1,
            &abi::ToolParameters {
                stabilizer: 0.,
                ..p
            },
            &op
        )
    );
    op.base.base.base.spacing = 2.;
    assert!(strength(&preview(1, &p, &op)) < strength(&full) / 2);
}

#[test]
fn capped_coverage_crosses_two_tile_seams_for_both_paint_and_erase() {
    let mut p = parameters();
    p.opacity = 0.4;
    let mut op = options();
    op.base.base.flags = abi::TOOL_OPTION_STROKE_OPACITY;
    for id in [1, 2] {
        let capped = preview(id, &p, &op);
        assert_eq!(capped.iter().copied().max(), Some(102));
        for x in [63, 64, 127, 128] {
            assert!(capped.chunks_exact(W).any(|row| row[x] == 102));
        }
        op.flow = 0.04;
        assert!(strength(&preview(id, &p, &op)) < strength(&capped));
        op.flow = 1.;
    }
    op.base.base.flags = 0;
    for id in [1, 2] {
        assert!(preview(id, &p, &op).iter().copied().max().unwrap() > 102);
    }
}

#[test]
fn rejects_document_state_oversized_tips_and_malformed_requests_before_publication() {
    let mut p = parameters();
    let mut op = options();
    let mut dst = vec![94; W * H];
    let mut draw = |handler, p: &abi::ToolParameters, op: &abi::ToolOptionsStroke, len| {
        assert_eq!(
            unsafe { render(handler, p, &op.base.base.base, dst.as_mut_ptr(), len) },
            abi::ERROR
        );
        assert!(dst.iter().all(|&x| x == 94));
    };
    draw(3, &p, &op, W * H);
    draw(1, &p, &op, W * H - 1);
    for flags in [
        abi::TOOL_OPTION_SELECTION,
        abi::TOOL_OPTION_A8_TARGET,
        abi::TOOL_OPTION_ALPHA_LOCK,
        abi::TOOL_OPTION_SYMMETRY,
    ] {
        op.base.base.flags = flags;
        draw(1, &p, &op, W * H);
    }
    op.base.base.flags = 0;
    for radius in [f32::NAN, 0., 12.5] {
        p.radius = radius;
        draw(1, &p, &op, W * H);
    }
    p.radius = 4.;
    op.flow = f32::NAN;
    draw(1, &p, &op, W * H);
    op.flow = 0.;
    assert_eq!(preview(1, &p, &op), vec![0; W * H]);
}

#[test]
fn concurrent_previews_do_not_share_contact_or_coverage() {
    let mut op = options();
    op.base.base.flags = abi::TOOL_OPTION_STROKE_OPACITY;
    let mut p = parameters();
    p.opacity = 0.7;
    p.flags |= abi::PRESSURE_OPACITY;
    let expected = preview(2, &p, &op);
    let worker = std::thread::spawn(move || {
        let mut op = options();
        op.base.base.flags = abi::TOOL_OPTION_STROKE_OPACITY;
        preview(2, &p, &op)
    });
    let _ = preview(1, &parameters(), &options());
    assert_eq!(worker.join().unwrap(), expected);
}
