//! The actual Canvas outline follows nominal tip geometry and pressure in pixels.
use super::*;
use crate::application::TipShape;
use crate::desktop::tests::studio;
use crate::platform::windows::desktop_bridge::PenSample;
use serde_json::json;

#[path = "brush_adjust_tests.rs"]
mod brush_adjust_tests;
#[path = "eyedropper_preview_tests.rs"]
mod eyedropper_preview_tests;
#[path = "symmetry_placement_tests.rs"]
mod symmetry_placement_tests;
#[path = "temporary_eraser_tests.rs"]
mod temporary_eraser_tests;

fn fixture() -> Studio {
    let mut app = studio();
    app.editor.settings.ui.language = crate::i18n::Language::English;
    app.editor.session = crate::application::Session::new(
        crate::plugins::Registry::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("plugins"))
            .unwrap(),
    )
    .unwrap();
    app.editor.session.runtime = "desktop";
    assert!(app
        .editor
        .core("canvas.new", json!({"width":12,"height":8})));
    app.editor.sync_from_session();
    app.editor.fit = false;
    app.editor.zoom = 8.;
    app.editor.pan = Vec2::ZERO;
    app.editor.push_gui_view();
    app
}
fn context(app: &Studio) -> Context {
    let ctx = Context::default();
    theme::fonts(&ctx);
    theme::apply(&ctx, &app.editor.settings.ui);
    ctx
}
fn frame(app: &mut Studio, ctx: &Context, events: Vec<Event>, time: f64) -> FullOutput {
    frame_with_modifiers(app, ctx, events, time, Modifiers::NONE)
}
fn frame_with_modifiers(
    app: &mut Studio,
    ctx: &Context,
    events: Vec<Event>,
    time: f64,
    modifiers: Modifiers,
) -> FullOutput {
    ctx.run(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(640., 480.))),
            events,
            modifiers,
            time: Some(time),
            focused: true,
            ..Default::default()
        },
        |ctx| {
            CentralPanel::default().show(ctx, |ui| app.editor.canvas_ui(ui));
        },
    )
}
fn paths(output: &FullOutput) -> Vec<Vec<Pos2>> {
    fn visit(shape: &Shape, out: &mut Vec<Vec<Pos2>>) {
        match shape {
            Shape::Path(path)
                if path.stroke.width == 2.5
                    && path.stroke.color
                        == egui::epaint::ColorMode::Solid(Color32::from_white_alpha(230)) =>
            {
                out.push(path.points.clone())
            }
            Shape::Vec(shapes) => {
                for shape in shapes {
                    visit(shape, out);
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    for shape in &output.shapes {
        visit(&shape.shape, &mut out);
    }
    out
}
fn circles(output: &FullOutput) -> Vec<(Pos2, f32)> {
    fn visit(shape: &Shape, out: &mut Vec<(Pos2, f32)>) {
        match shape {
            Shape::Circle(circle)
                if circle.stroke.width == 2.5
                    && circle.stroke.color == Color32::from_white_alpha(230) =>
            {
                out.push((circle.center, circle.radius))
            }
            Shape::Vec(shapes) => {
                for shape in shapes {
                    visit(shape, out);
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    for shape in &output.shapes {
        visit(&shape.shape, &mut out);
    }
    out
}
fn pen(
    app: &mut Studio,
    ctx: &Context,
    phase: PenPhase,
    center: Pos2,
    pressure: f32,
    time: u32,
) -> FullOutput {
    let ppp = ctx.pixels_per_point();
    app.editor.packets = vec![PenSample {
        phase,
        x: center.x * ppp,
        y: center.y * ppp,
        pressure,
        eraser: false,
        time,
    }];
    frame(app, ctx, vec![], time as f64 / 1000.)
}

#[test]
fn a_pen_pick_between_two_strokes_samples_live_pixels_without_a_writer_barrier() {
    let mut app = fixture();
    let ctx = context(&app);
    assert!(app
        .editor
        .core("layer.fill_color", json!({"color":"#315D87"})));
    assert!(app.editor.core("layer.add", json!({})));
    assert!(app.editor.core(
        "brush.set",
        json!({
            "color":"#FF3355","radius":1,"hardness":1,"opacity":1,
            "stabilizer":0,"pressure_size":false,"pressure_opacity":false
        })
    ));
    app.editor.sync_from_session();
    for n in 0..3 {
        frame(&mut app, &ctx, vec![], n as f64);
    }
    let start = app.editor.document_screen_position(pos2(2.5, 3.5));
    let sample = app.editor.document_screen_position(pos2(10.5, 3.5));
    let end = app.editor.document_screen_position(pos2(7.5, 3.5));
    let release = app
        .editor
        .session
        .journal
        .as_mut()
        .unwrap()
        .pause_next_writer_job();
    pen(&mut app, &ctx, PenPhase::Down, start, 1., 3000);
    pen(&mut app, &ctx, PenPhase::Up, start, 0., 3010);
    let painted = app.editor.session.doc.layers[1].pixels.clone();
    let ppp = ctx.pixels_per_point();
    app.editor.packets = vec![PenSample {
        phase: PenPhase::Down,
        x: sample.x * ppp,
        y: sample.y * ppp,
        pressure: 0.7,
        eraser: false,
        time: 3020,
    }];
    frame_with_modifiers(&mut app, &ctx, vec![], 3.02, Modifiers::ALT);
    pen(&mut app, &ctx, PenPhase::Up, sample, 0., 3030);
    assert_eq!(app.editor.ink, [49, 93, 135]);
    assert_eq!(app.editor.tool, Tool::Brush);
    pen(&mut app, &ctx, PenPhase::Down, end, 1., 3040);
    pen(&mut app, &ctx, PenPhase::Up, end, 0., 3050);
    let s = &mut app.editor.session;
    assert_eq!(s.replay_worker_pending_samples(), 5);
    assert_eq!(s.doc.layers[1].pixels[3 * 12 + 7], 0xff315d87);
    release.send(()).unwrap();
    s.settle_submitted_replay().unwrap();
    assert!(app.editor.core("history.undo", json!({})));
    assert_eq!(app.editor.session.doc.layers[1].pixels, painted);
    assert!(app.editor.core("history.undo", json!({})));
    assert!(app.editor.session.doc.layers[1]
        .pixels
        .iter()
        .all(|&pixel| pixel == 0));
}

#[test]
fn pen_history_batch_keeps_each_sample_and_ignores_promoted_mouse_motion() {
    let mut app = fixture();
    let ctx = context(&app);
    for n in 0..3 {
        frame(&mut app, &ctx, vec![], n as f64);
    }
    let scale = ctx.pixels_per_point();
    let start = app.editor.document_screen_position(pos2(2., 3.));
    app.editor.packets = (0..=16)
        .map(|i| PenSample {
            phase: if i == 0 {
                PenPhase::Down
            } else {
                PenPhase::Move
            },
            x: (start.x + i as f32 * 2.) * scale,
            y: start.y * scale,
            pressure: (i + 1) as f32 / 32.,
            eraser: false,
            time: 3000 + i,
        })
        .collect();
    let synthetic = app.editor.document_screen_position(pos2(10., 7.));
    frame(&mut app, &ctx, vec![Event::PointerMoved(synthetic)], 3.02);
    let samples = &app.editor.session.replay_samples;
    assert_eq!(samples.len(), 17);
    for (i, sample) in samples.iter().enumerate() {
        assert!(sample.pen);
        assert_eq!(sample.time, 3000 + i as u32);
        assert_eq!(sample.pressure, (i + 1) as f32 / 32.);
        assert_eq!(sample.view_x, Some(start.x + i as f32 * 2.));
    }
    assert!(!app.editor.session.stroke.pointer_feedback_changed());
    assert_eq!(app.editor.pressure, 17. / 32.);
    pen(
        &mut app,
        &ctx,
        PenPhase::Up,
        start + vec2(32., 0.),
        0.,
        3030,
    );
    assert!(!app.editor.drawing);
}

#[test]
fn straight_stroke_keeps_pen_cursor_and_release_on_the_mirrored_document_axis() {
    let mut app = fixture();
    let ctx = context(&app);
    assert!(app.editor.core(
        "brush.set",
        json!({
            "radius":1,"hardness":1,"pressure_size":true,"minimum_radius":0,
            "pressure_gamma":1,"stabilizer":0,"tip_shape":"round","tip_roundness":1
        })
    ));
    assert!(app.editor.core("view.set", json!({"mirror_x":true})));
    app.editor.sync_from_session();
    for n in 0..3 {
        frame(&mut app, &ctx, vec![], n as f64);
    }
    let start = app.editor.document_screen_position(pos2(1.5, 2.5));
    let middle = app.editor.document_screen_position(pos2(6.5, 3.5));
    let projected = app.editor.document_screen_position(pos2(6.5, 2.5));
    let end = app.editor.document_screen_position(pos2(9.5, 6.5));
    let ppp = ctx.pixels_per_point();
    app.editor.packets = vec![PenSample {
        phase: PenPhase::Down,
        x: start.x * ppp,
        y: start.y * ppp,
        pressure: 0.5,
        eraser: false,
        time: 3000,
    }];
    frame_with_modifiers(&mut app, &ctx, vec![], 3., Modifiers::SHIFT);
    assert!(app.editor.straight_stroke.is_some());
    // Releasing Shift mid-contact must not introduce a kink.
    let feedback = pen(&mut app, &ctx, PenPhase::Move, middle, 0.75, 3100);
    assert_eq!(
        circles(&feedback),
        vec![(projected, 0.75 * app.editor.zoom)]
    );
    pen(&mut app, &ctx, PenPhase::Up, end, 1., 3200);
    assert!(app.editor.straight_stroke.is_none());
    let pixels = &app.editor.session.doc.layers[0].pixels;
    assert_ne!(pixels[2 * 12 + 9], 0);
    assert_eq!(pixels[6 * 12 + 9], 0);
    assert!(app.editor.core("history.undo", json!({})));
    assert!(app.editor.session.doc.layers[0]
        .pixels
        .iter()
        .all(|&p| p == 0));
    assert!(app.editor.core("history.redo", json!({})));
    assert_ne!(app.editor.session.doc.layers[0].pixels[2 * 12 + 9], 0);
}

#[test]
fn straight_eraser_uses_mouse_release_even_without_a_move_packet() {
    let mut app = fixture();
    let ctx = context(&app);
    assert!(app
        .editor
        .core("layer.fill_color", json!({"color":"#202020"})));
    assert!(app.editor.core("tool.select", json!({"tool":"eraser"})));
    assert!(app.editor.core(
        "brush.set",
        json!({
            "radius":0.5,"stabilizer":0,"hardness":1,"opacity":1
        })
    ));
    app.editor.sync_from_session();
    for n in 0..3 {
        frame(&mut app, &ctx, vec![], n as f64);
    }
    let start = app.editor.document_screen_position(pos2(2.5, 1.5));
    let end = app.editor.document_screen_position(pos2(3.5, 6.5));
    let button = |pos, pressed, modifiers| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers,
    };
    frame_with_modifiers(
        &mut app,
        &ctx,
        vec![button(start, true, Modifiers::SHIFT)],
        3.,
        Modifiers::SHIFT,
    );
    assert!(app.editor.straight_stroke.is_some());
    frame(
        &mut app,
        &ctx,
        vec![button(end, false, Modifiers::NONE)],
        3.2,
    );
    assert!(app.editor.straight_stroke.is_none());
    let pixels = &app.editor.session.doc.layers[0].pixels;
    assert_eq!(pixels[6 * 12 + 2] >> 24, 0);
    assert_eq!(pixels[6 * 12 + 3], 0xff202020);
    assert!(app.editor.core("history.undo", json!({})));
    assert!(app.editor.session.doc.layers[0]
        .pixels
        .iter()
        .all(|&p| p == 0xff202020));
}

#[test]
fn brush_tip_canvas_default_round_cursor_keeps_circle_path_and_clamps_before_zoom() {
    let mut app = fixture();
    let ctx = context(&app);
    assert!(app.editor.core("brush.set",json!({"radius":0.5,"pressure_size":true,"minimum_radius":0,"pressure_gamma":1,"stabilizer":0,"tip_shape":"round","tip_roundness":1,"tip_angle":137})));
    app.editor.sync_from_session();
    app.editor.fit = false;
    app.editor.zoom = 8.;
    for n in 0..3 {
        frame(&mut app, &ctx, vec![], n as f64);
    }
    let center = app.editor.image_rect.min + vec2(5.5, 4.5) * app.editor.zoom;
    let hover = frame(&mut app, &ctx, vec![Event::PointerMoved(center)], 3.);
    assert_eq!(circles(&hover), vec![(center, 4.)]);
    assert!(paths(&hover).is_empty());
    let down = pen(&mut app, &ctx, PenPhase::Down, center, 0.1, 4000);
    // Positive pressure scales0.5 to0.05, then native nominal major radius
    // remains0.5 document pixels; a screen-only clamp would incorrectly yield0.5.
    assert_eq!(circles(&down), vec![(center, 4.)]);
    assert!(paths(&down).is_empty());
    pen(&mut app, &ctx, PenPhase::Up, center, 0.1, 4100);
    assert!(!app.editor.session.stroke.active());
}

#[test]
fn brush_tip_canvas_rotated_rectangle_and_ellipse_follow_pressure_zoom_and_cached_axes() {
    for (shape, angle) in [(TipShape::Square, 90.), (TipShape::Round, -45.)] {
        let mut app = fixture();
        let ctx = context(&app);
        assert!(app.editor.core("brush.set",json!({"radius":4,"pressure_size":true,"minimum_radius":0,"pressure_gamma":1,"stabilizer":0,"tip_shape":shape,"tip_roundness":0.25,"tip_angle":angle})));
        app.editor.sync_from_session();
        app.editor.fit = false;
        app.editor.zoom = 3.;
        for n in 0..3 {
            frame(&mut app, &ctx, vec![], n as f64);
        }
        let center = app.editor.image_rect.min + vec2(5.5, 4.5) * app.editor.zoom;
        let output = pen(&mut app, &ctx, PenPhase::Down, center, 0.5, 4000);
        let outlines = paths(&output);
        assert_eq!(outlines.len(), 1);
        assert!(circles(&output).is_empty());
        let (sin, cos) = (angle as f32).to_radians().sin_cos();
        let radius = 6.;
        for point in &outlines[0] {
            let d = (*point - center) / radius;
            let x = cos * d.x + sin * d.y;
            let y = -sin * d.x + cos * d.y;
            if shape == TipShape::Square {
                assert!((x.abs() - 1.).abs() < 1e-5);
                assert!((y.abs() - 0.25).abs() < 1e-5);
            } else {
                assert!((x * x + (y / 0.25).powi(2) - 1.).abs() < 1e-4);
            }
        }
        if shape == TipShape::Square {
            assert_eq!(outlines[0].len(), 4);
        } else {
            assert!(outlines[0].len() >= 32 && outlines[0].len() <= 256);
        }
        let stationary = frame(&mut app, &ctx, vec![], 4.05);
        assert_eq!(paths(&stationary), outlines);
        pen(&mut app, &ctx, PenPhase::Up, center, 0.5, 4100);
    }
}

#[test]
fn mirrored_view_coordinates_zoom_and_rectangles_preserve_document_state() {
    for (x, y) in [(false, false), (true, false), (false, true), (true, true)] {
        let mut app = fixture();
        let ctx = context(&app);
        for i in 0..3 {
            frame(&mut app, &ctx, vec![], i as f64);
        }
        let raw = app.editor.session.doc.layers[0].pixels.clone();
        let composition = app.editor.session.doc.composition();
        let revision = app.editor.session.revision;
        assert!(app
            .editor
            .core("view.set", json!({"mirror_x":x,"mirror_y":y})));
        assert_eq!(app.editor.session.revision, revision + 1);
        for q in [pos2(0., 0.), pos2(3.25, 4.75), pos2(12., 8.), pos2(-2., 9.)] {
            let p = app.editor.document_screen_position(q);
            assert!(app.editor.document_position(p).distance(q) < 0.0001);
        }
        let rectangle = app
            .editor
            .document_screen_rect(Rect::from_min_max(pos2(1., 1.), pos2(5., 3.)));
        assert!((rectangle.width() - 4. * app.editor.zoom).abs() < 0.001);
        assert!((rectangle.height() - 2. * app.editor.zoom).abs() < 0.001);
        let left = if x { 7. } else { 1. };
        let top = if y { 5. } else { 1. };
        assert!(
            (rectangle.left() - (app.editor.image_rect.left() + left * app.editor.zoom)).abs()
                < 0.001
        );
        assert!(
            (rectangle.top() - (app.editor.image_rect.top() + top * app.editor.zoom)).abs() < 0.001
        );
        let u = if x { 1. } else { 0. };
        let v = if y { 1. } else { 0. };
        assert_eq!(
            app.editor.canvas_uv(),
            Rect::from_min_max(pos2(u, v), pos2(1. - u, 1. - v))
        );
        let anchor = app.editor.image_rect.center() + vec2(13., 17.);
        let before = app.editor.document_position(anchor);
        app.editor.zoom_at(anchor, 1.25);
        assert!(app.editor.document_position(anchor).distance(before) < 0.0001);
        assert_eq!(app.editor.session.doc.layers[0].pixels, raw);
        assert_eq!(app.editor.session.doc.composition(), composition);
    }
}
#[test]
fn mirrored_pen_input_matches_document_strokes_and_reflects_rotated_tip_feedback() {
    let mut pixels = None;
    let mut contour: Option<Vec<Vec2>> = None;
    for (mirrored, vertical) in [(false, false), (true, false), (false, true), (true, true)] {
        let mut app = fixture();
        let ctx = context(&app);
        assert!(app.editor.core("brush.set",json!({"radius":2,"pressure_size":false,"pressure_opacity":true,"pressure_gamma":1,"stabilizer":0.35,"tip_shape":"round","tip_roundness":0.25,"tip_angle":30})));
        assert!(app
            .editor
            .core("view.set", json!({"mirror_x":mirrored,"mirror_y":vertical})));
        app.editor.sync_from_session();
        for i in 0..3 {
            frame(&mut app, &ctx, vec![], i as f64);
        }
        let start = app.editor.document_screen_position(pos2(3.5, 4.5));
        let hover = frame(&mut app, &ctx, vec![Event::PointerMoved(start)], 3.);
        fn image_corner(
            shape: &Shape,
            texture: TextureId,
            corner: Pos2,
            u: f32,
            wanted_v: f32,
        ) -> bool {
            match shape {
                Shape::Mesh(mesh) if mesh.texture_id == texture => mesh.vertices.iter().any(|v| {
                    v.pos.distance(corner) < 0.001
                        && (v.uv.x - u).abs() < 0.0001
                        && v.uv.y == wanted_v
                }),
                Shape::Vec(shapes) => shapes
                    .iter()
                    .any(|s| image_corner(s, texture, corner, u, wanted_v)),
                _ => false,
            }
        }
        let texture = app.editor.texture.as_ref().unwrap().id();
        assert!(hover.shapes.iter().any(|shape| image_corner(
            &shape.shape,
            texture,
            app.editor.image_rect.left_top(),
            if mirrored { 1. } else { 0. },
            if vertical { 1. } else { 0. }
        )));
        let actual = paths(&hover)
            .into_iter()
            .next()
            .unwrap()
            .into_iter()
            .map(|p| p - start)
            .collect::<Vec<_>>();
        if let Some(original) = &contour {
            for p in original {
                assert!(actual.iter().any(|q| (*q
                    - vec2(
                        if mirrored { -p.x } else { p.x },
                        if vertical { -p.y } else { p.y }
                    ))
                .length()
                    < 0.02));
            }
        } else {
            contour = Some(actual);
        }
        let end = app.editor.document_screen_position(pos2(7.5, 2.5));
        pen(&mut app, &ctx, PenPhase::Down, start, 0.3, 4000);
        pen(&mut app, &ctx, PenPhase::Move, end, 0.8, 4016);
        pen(&mut app, &ctx, PenPhase::Up, end, 0.8, 4032);
        assert!(!app.editor.session.stroke.active());
        if let Some(original) = &pixels {
            assert_eq!(&app.editor.session.doc.layers[0].pixels, original);
        } else {
            pixels = Some(app.editor.session.doc.layers[0].pixels.clone());
        }
        assert!(app.editor.core("replay.verify", json!({})));
    }
}

#[test]
fn symmetry_cursor_feedback_and_typed_ink_follow_all_view_mirrors() {
    let mut reference = None;
    for (x, y) in [(false, false), (true, false), (false, true), (true, true)] {
        let mut app = fixture();
        let ctx = context(&app);
        assert!(app.editor.core("brush.set",json!({"symmetry":"both","radius":1.5,"tip_shape":"square","tip_roundness":0.5,"tip_angle":30,"stabilizer":0.35,"pressure_size":true,"pressure_opacity":true})));
        assert!(app
            .editor
            .core("view.set", json!({"mirror_x":x,"mirror_y":y})));
        app.editor.sync_from_session();
        for i in 0..3 {
            frame(&mut app, &ctx, vec![], i as f64);
        }
        let start = app.editor.document_screen_position(pos2(2.5, 2.5));
        let hover = frame(&mut app, &ctx, vec![Event::PointerMoved(start)], 3.);
        assert_eq!(paths(&hover).len(), 4);
        let (centers, count) = app.editor.symmetry_cursor_centers(start);
        assert_eq!(count, 4);
        for (arm, (q, angle, axes)) in centers[..count].iter().enumerate() {
            assert_eq!(*axes, arm as u32 ^ u32::from(x) ^ (u32::from(y) << 1));
            let doc = app.editor.document_position(*q);
            assert!([
                pos2(2.5, 2.5),
                pos2(9.5, 2.5),
                pos2(2.5, 5.5),
                pos2(9.5, 5.5)
            ]
            .iter()
            .any(|expected| expected.distance(doc) < 0.001));
            assert_eq!(angle.abs(), 30.);
        }
        pen(&mut app, &ctx, PenPhase::Down, start, 0.3, 4000);
        let end = app.editor.document_screen_position(pos2(4.5, 3.5));
        pen(&mut app, &ctx, PenPhase::Move, end, 0.8, 4016);
        pen(&mut app, &ctx, PenPhase::Up, end, 0.8, 4032);
        if let Some(reference) = &reference {
            assert_eq!(&app.editor.session.doc.layers[0].pixels, reference);
        } else {
            reference = Some(app.editor.session.doc.layers[0].pixels.clone());
        }
        assert!(app.editor.core("replay.verify", json!({})));
    }
}
