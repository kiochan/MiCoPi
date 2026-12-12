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
            time += 1.;
        }
    }
    i18n::set_language(Language::English);
}
