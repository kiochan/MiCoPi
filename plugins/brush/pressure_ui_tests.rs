use super::*;
use crate::desktop::tests::studio;
use crate::i18n::{self, Language};

fn frame(app: &mut Studio, ctx: &Context, width: f32, time: f64, events: Vec<Event>) -> Rect {
    let _ = ctx.run(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 420.))),
            events,
            time: Some(time),
            focused: true,
            ..Default::default()
        },
        |ctx| {
            CentralPanel::default().show(ctx, |ui| app.editor.pressure_curve_ui(ui));
        },
    );
    app.run_actions(ctx);
    app.editor.push_gui_parameters();
    ctx.data_mut(|d| d.get_temp::<Rect>(Id::new("pressure-plot")))
        .unwrap()
}

fn pointer(pos: Pos2, pressed: bool) -> Vec<Event> {
    vec![
        Event::PointerMoved(pos),
        Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        },
    ]
}

#[test]
fn pressure_plot_inverts_the_editable_curve_and_handles_edges_and_floors() {
    let plot = Rect::from_min_size(pos2(43., 19.), vec2(200., 88.));
    for gamma in [0.25, 0.65, 1., 1.7, 4.] {
        let samples = curve(gamma);
        for i in [8, 16, 24] {
            let p = pos2(
                plot.left() + plot.width() * (i as f32 / STEPS as f32),
                plot.bottom() - samples[i] * plot.height(),
            );
            assert_eq!(gamma_at(plot, p), gamma);
        }
    }
    assert_eq!(gamma_at(plot, plot.left_top()), 0.25);
    assert_eq!(gamma_at(plot, plot.right_bottom()), 4.);
    assert_eq!(response_at(0.25, true, 0.5), 0.625);
    assert_eq!(response_at(0.25, false, 0.5), 1.);
}

#[test]
fn pressure_preview_reuses_the_mesh_and_tracks_both_floors() {
    let ctx = Context::default();
    let preview = Preview {
        plot: Rect::from_min_size(Pos2::ZERO, vec2(200., 100.)),
        gamma: 1.,
        points: None,
        size: true,
        minimum_size: 0.,
        opacity: true,
        minimum_opacity: 0.,
        brush_opacity: 1.,
        color: Color32::WHITE,
    };
    let (_, strip) = preview.cached(&ctx);
    assert!(Arc::ptr_eq(&strip, &preview.cached(&ctx).1));
    let (_, changed) = Preview {
        minimum_size: 0.6,
        minimum_opacity: 0.4,
        ..preview
    }
    .cached(&ctx);
    let mid = STEPS / 2 * 4 + 1;
    assert!(changed.vertices[mid].pos.y < strip.vertices[mid].pos.y);
    assert!(changed.vertices[mid].color.a() > strip.vertices[mid].color.a());
    assert_eq!(changed.vertices[1].color.a(), 0);
    assert_eq!(changed.vertices[STEPS * 4 + 1].color.a(), 255);
    let custom = Preview {
        points: Some([10, 70, 94]),
        ..preview
    };
    let (line, strip) = custom.cached(&ctx);
    assert_eq!(line[STEPS / 4].y, 90.);
    assert_eq!(line[STEPS / 2].y, 30.);
    assert!(Arc::ptr_eq(&strip, &custom.cached(&ctx).1));
}

#[test]
fn pressure_plot_drag_reset_and_presets_use_session_without_touching_pixels_or_history() {
    i18n::set_language(Language::English);
    let mut app = studio();
    let ctx = Context::default();
    app.editor
        .core("canvas.new", serde_json::json!({"width":16, "height":16}));
    assert!(app.editor.core(
        "brush.set",
        serde_json::json!({
            "minimum_radius":0.1, "minimum_opacity":0.3, "pressure_opacity":true,
            "pressure_gamma":1.0, "flow":0.4,
        })
    ));
    app.editor.sync_from_session();
    let before = app.editor.session.doc.layers[0].pixels.clone();
    let history = app.editor.session.doc.history_bytes();
    let original = app.editor.session.parameters.clone();
    frame(&mut app, &ctx, 340., 0., vec![]);
    let plot = frame(&mut app, &ctx, 340., 0.1, vec![]);
    let point = plot.center() + vec2(0., plot.height() * 0.25);
    frame(&mut app, &ctx, 340., 0.2, pointer(plot.center(), true));
    frame(&mut app, &ctx, 340., 0.3, vec![Event::PointerMoved(point)]);
    frame(&mut app, &ctx, 340., 0.4, pointer(point, false));
    assert_eq!(app.editor.session.parameters.pressure_gamma, 2.);
    for t in [1., 1.15] {
        frame(&mut app, &ctx, 340., t, pointer(point, true));
        frame(&mut app, &ctx, 340., t + 0.02, pointer(point, false));
    }
    assert_eq!(app.editor.session.parameters, original);
    for (i, (id, _, value)) in PRESSURE_PRESETS.into_iter().enumerate() {
        let center = ctx
            .data_mut(|d| d.get_temp::<Rect>(Id::new(("pressure-preset", id))))
            .unwrap()
            .center();
        let time = 2. + i as f64;
        frame(&mut app, &ctx, 340., time, pointer(center, true));
        frame(&mut app, &ctx, 340., time + 0.02, pointer(center, false));
        let mut expected = original.clone();
        expected.pressure_gamma = value;
        assert_eq!(app.editor.session.parameters, expected);
    }
    assert_eq!(app.editor.session.doc.layers[0].pixels, before);
    assert_eq!(app.editor.session.doc.history_bytes(), history);
}

fn press_control(app: &mut Studio, ctx: &Context, id: Id, time: f64) {
    let pos = ctx.data_mut(|d| d.get_temp::<Rect>(id)).unwrap().center();
    frame(app, ctx, 340., time, pointer(pos, true));
    frame(app, ctx, 340., time + 0.03, pointer(pos, false));
}

#[test]
fn custom_points_lock_the_grabbed_input_and_publish_only_once_on_release() {
    let mut app = studio();
    let ctx = Context::default();
    assert!(app
        .editor
        .core("canvas.new", serde_json::json!({"width":16,"height":16})));
    assert!(app
        .editor
        .core("brush.set", serde_json::json!({"pressure_gamma":1.0})));
    app.editor.sync_from_session();
    frame(&mut app, &ctx, 340., 0., vec![]);
    frame(&mut app, &ctx, 340., 0.1, vec![]);
    press_control(&mut app, &ctx, Id::new("pressure-custom"), 0.3);
    assert_eq!(
        app.editor.session.parameters.pressure_curve.points(),
        Some([25, 50, 75])
    );
    let plot = frame(&mut app, &ctx, 340., 0.5, vec![]);
    let start = plot.center();
    let end = pos2(plot.right() - 4., plot.top() + plot.height() * 0.32);
    let revision = app.editor.session.revision;
    let history = app.editor.session.doc.history_bytes();
    frame(&mut app, &ctx, 340., 0.6, pointer(start, true));
    frame(&mut app, &ctx, 340., 0.7, vec![Event::PointerMoved(end)]);
    assert_eq!(app.editor.session.revision, revision);
    assert_eq!(
        app.editor.session.parameters.pressure_curve.points(),
        Some([25, 50, 75])
    );
    frame(&mut app, &ctx, 340., 0.8, pointer(end, false));
    assert_eq!(app.editor.session.revision, revision + 1);
    assert_eq!(
        app.editor.session.parameters.pressure_curve.points(),
        Some([25, 68, 75])
    );
    press_control(&mut app, &ctx, Id::new("brush.pressure.taper"), 1.1);
    assert_eq!(
        app.editor.session.parameters.pressure_curve.points(),
        Some([12, 45, 87])
    );
    press_control(&mut app, &ctx, Id::new("brush.pressure.light"), 1.5);
    assert_eq!(
        app.editor.session.parameters.pressure_curve.points(),
        Some([43, 69, 87])
    );
    press_control(&mut app, &ctx, Id::new(("pressure-preset", 74_u32)), 2.);
    assert!(app.editor.session.parameters.pressure_curve.is_empty());
    assert_eq!(app.editor.session.parameters.pressure_gamma, 1.7);
    assert_eq!(app.editor.session.doc.history_bytes(), history);
}

#[test]
fn pressure_point_cancellation_does_not_restore_stale_session_state() {
    let mut app = studio();
    let ctx = Context::default();
    for interrupted in 0..3 {
        assert!(app
            .editor
            .core("brush.set", serde_json::json!({"pressure_curve":[8,41,83]})));
        app.editor.sync_from_session();
        let time = interrupted as f64;
        frame(&mut app, &ctx, 340., time, vec![]);
        let plot = frame(&mut app, &ctx, 340., time + 0.1, vec![]);
        let pos = plot.center() + vec2(0., plot.height() * 0.09);
        let end = pos2(plot.left() + 5., plot.top() + 8.);
        frame(&mut app, &ctx, 340., time + 0.2, pointer(pos, true));
        frame(
            &mut app,
            &ctx,
            340.,
            time + 0.3,
            vec![Event::PointerMoved(end)],
        );
        match interrupted {
            0 => {
                frame(
                    &mut app,
                    &ctx,
                    340.,
                    time + 0.4,
                    vec![Event::Key {
                        key: Key::Escape,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: Modifiers::NONE,
                    }],
                );
            }
            1 => assert!(app.editor.core(
                "brush.set",
                serde_json::json!({"pressure_curve":[18,62,90]})
            )),
            _ => assert!(app
                .editor
                .core("canvas.new", serde_json::json!({"width":12,"height":9}))),
        }
        app.editor.sync_from_session();
        let before = app.editor.session.parameters.clone();
        let revision = app.editor.session.revision;
        frame(&mut app, &ctx, 340., time + 0.5, pointer(end, false));
        assert_eq!(app.editor.session.parameters, before);
        assert_eq!(app.editor.session.revision, revision);
    }
}

#[test]
fn custom_output_is_clamped_between_neighbours_even_outside_the_plot() {
    let plot = Rect::from_min_size(Pos2::ZERO, vec2(180., 100.));
    for (i, (lower, upper)) in [(0, 40), (10, 95), (40, 100)].into_iter().enumerate() {
        let mut draft =
            CurveDraft::new((1, 1), [10, 40, 95], plot, pos2((i + 1) as f32 * 45., 50.));
        draft.adjust(plot, pos2(190., -20.));
        assert_eq!(draft.points[i], upper);
        draft.adjust(plot, pos2(-40., 210.));
        assert_eq!(draft.points[i], lower);
    }
}

#[test]
fn pressure_controls_fit_narrow_and_wide_panels_in_each_language() {
    i18n::load_test_catalogs();
    let mut app = studio();
    let ctx = Context::default();
    theme::fonts(&ctx);
    theme::apply(&ctx, &app.editor.settings.ui);
    let mut time = 0.;
    for language in Language::ALL {
        i18n::set_language(language);
        for width in [244., 680.] {
            frame(&mut app, &ctx, width, time, vec![]);
            let plot = frame(&mut app, &ctx, width, time + 0.1, vec![]);
            assert!(plot.is_positive() && plot.right() <= width && plot.bottom() < 420.);
            for (id, _, _) in PRESSURE_PRESETS {
                let button = ctx
                    .data_mut(|d| d.get_temp::<Rect>(Id::new(("pressure-preset", id))))
                    .unwrap();
                assert!(
                    button.right() <= width && button.bottom() <= plot.top(),
                    "{language:?} {id} {button:?}"
                );
            }
            assert!(app.editor.core(
                "brush.set",
                serde_json::json!({"pressure_curve":[15,65,90]})
            ));
            let custom = frame(&mut app, &ctx, width, time + 0.3, vec![]);
            assert!(custom.height() > plot.height() && custom.right() <= width);
            for name in ["brush.pressure.taper", "brush.pressure.light"] {
                let button = ctx.data_mut(|d| d.get_temp::<Rect>(Id::new(name))).unwrap();
                assert!(
                    button.right() <= width && button.bottom() < 420.,
                    "{language:?} {name} {button:?}"
                );
            }
            assert!(app
                .editor
                .core("brush.set", serde_json::json!({"pressure_curve":[]})));
            time += 1.;
        }
    }
    i18n::set_language(Language::English);
}
