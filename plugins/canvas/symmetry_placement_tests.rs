//! Exercise the real Canvas event loop and registered placement action.
use super::*;
use crate::application::SymmetryMode;

fn ready(mode: &str) -> (Studio, Context) {
    let mut app = fixture();
    app.editor.register_commands();
    assert!(app.editor.core(
        "brush.set",
        json!({
            "radius":0.5,"pressure_size":false,"pressure_opacity":false,"hardness":1.,
            "stabilizer":0,"symmetry":mode,"symmetry_x":0.75,"symmetry_y":0.25
        })
    ));
    assert!(app
        .editor
        .core("view.set", json!({"mirror_x":true, "mirror_y":true})));
    app.editor.sync_from_session();
    let ctx = context(&app);
    ctx.set_pixels_per_point(1.5);
    for n in 0..3 {
        frame(&mut app, &ctx, vec![], n as f64);
    }
    (app, ctx)
}

fn button(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

#[test]
fn palette_places_one_mirrored_axis_then_the_very_next_click_paints_a_pair() {
    let (mut app, ctx) = ready("off");
    let before = app.editor.session.revision;
    let history = app.editor.session.doc.history_bytes();
    app.editor.begin_plugin_command("brush.symmetry.place");
    assert!(app.editor.command_form.is_none() && app.editor.placing_symmetry());
    let from = app.editor.document_screen_position(pos2(7., 3.));
    let end = app.editor.document_screen_position(pos2(3., 6.));
    frame(
        &mut app,
        &ctx,
        vec![button(from, true), Event::PointerMoved(end)],
        3.,
    );
    assert_eq!(
        app.editor.symmetry_placement_position(),
        Some((SymmetryMode::Vertical, pos2(3., 2.), true))
    );
    assert_eq!(app.editor.session.revision, before);
    assert_eq!(app.editor.session.parameters.symmetry, SymmetryMode::Off);
    assert!(app.editor.session.last_pointer.is_none());
    frame(&mut app, &ctx, vec![button(end, false)], 3.05);
    app.editor.push_gui_parameters();
    assert!(!app.editor.placing_symmetry());
    let params = &app.editor.session.parameters;
    assert_eq!(
        (params.symmetry, params.symmetry_x, params.symmetry_y),
        (SymmetryMode::Vertical, 0.25, 0.25)
    );
    assert_eq!(app.editor.session.revision, before + 1);
    assert_eq!(app.editor.session.doc.history_bytes(), history);
    assert!(app.editor.session.doc.layers[0]
        .pixels
        .iter()
        .all(|&p| p == 0));
    let stroke = app.editor.document_screen_position(pos2(1.5, 3.5));
    frame(
        &mut app,
        &ctx,
        vec![button(stroke, true), button(stroke, false)],
        3.1,
    );
    let pixels = &app.editor.session.doc.layers[0].pixels;
    assert_ne!(pixels[3 * 12 + 1], 0);
    assert_ne!(pixels[3 * 12 + 4], 0);
    assert_eq!(pixels[3 * 12 + 10], 0);
    assert!(app.editor.core("history.undo", json!({})));
    assert!(app.editor.session.doc.layers[0]
        .pixels
        .iter()
        .all(|&p| p == 0));
    assert_eq!(app.editor.session.parameters.symmetry_x, 0.25);
    assert!(app.editor.core("replay.verify", json!({})));
}

#[test]
fn pen_places_both_axes_once_and_the_next_down_in_the_same_packet_batch_draws() {
    let (mut app, ctx) = ready("both");
    let before = app.editor.session.revision;
    assert!(app.editor.core("brush.symmetry.place", json!({})));
    let at = app.editor.document_screen_position(pos2(3., 6.));
    let mark = app.editor.document_screen_position(pos2(1.5, 4.5));
    let sample = |phase, p: Pos2, pressure, time| PenSample {
        phase,
        pressure,
        time,
        x: p.x * ctx.pixels_per_point(),
        y: p.y * ctx.pixels_per_point(),
        eraser: false,
    };
    app.editor.packets = vec![sample(PenPhase::Down, at, 0.12, 3000)];
    frame(&mut app, &ctx, vec![button(at, true)], 3.);
    assert_eq!(
        app.editor.symmetry_placement_position(),
        Some((SymmetryMode::Both, pos2(3., 6.), true))
    );
    assert!(!app.editor.pen_active && !app.editor.drawing);
    assert!(app.editor.session.last_pointer.is_none());
    assert_eq!(app.editor.session.revision, before);
    app.editor.packets = vec![
        sample(PenPhase::Up, at, 0., 3010),
        sample(PenPhase::Down, mark, 0.8, 3012),
    ];
    frame(&mut app, &ctx, vec![button(at, false)], 3.012);
    assert!(app.editor.pen_active && app.editor.drawing);
    assert!(!app.editor.placing_symmetry());
    let p = &app.editor.session.parameters;
    assert_eq!(
        (p.symmetry, p.symmetry_x, p.symmetry_y),
        (SymmetryMode::Both, 0.25, 0.75)
    );
    pen(&mut app, &ctx, PenPhase::Up, mark, 0., 3020);
    assert!(!app.editor.pen_active && !app.editor.drawing);
    for (x, y) in [(1, 4), (4, 4), (1, 7), (4, 7)] {
        assert_ne!(app.editor.session.doc.layers[0].pixels[12 * y + x], 0);
    }
    assert!(app.editor.core("history.undo", json!({})));
    assert!(app.editor.session.doc.layers[0]
        .pixels
        .iter()
        .all(|&p| p == 0));
}

#[test]
fn cancel_focus_view_change_and_stale_revision_leave_no_mark_or_stray_release() {
    let (mut app, ctx) = ready("horizontal");
    let before = app.editor.session.revision;
    let at = app.editor.document_screen_position(pos2(3., 6.));
    let saved = app.editor.session.parameters.clone();
    for n in 0..5 {
        let t = 3. + n as f64;
        assert!(app.editor.core("brush.symmetry.place", json!({})));
        frame(&mut app, &ctx, vec![button(at, true)], t);
        assert!(app.editor.placing_symmetry());
        match n {
            0 => {
                app.editor.actions.push(Action::Cancel);
                app.run_actions(&ctx);
                assert!(!app.editor.placing_symmetry());
            }
            1 => {
                frame(&mut app, &ctx, vec![Event::WindowFocused(false)], t + 0.01);
            }
            2 => {
                frame(
                    &mut app,
                    &ctx,
                    vec![Event::PointerButton {
                        pos: at,
                        button: PointerButton::Secondary,
                        pressed: true,
                        modifiers: Modifiers::NONE,
                    }],
                    t + 0.01,
                );
            }
            3 => {
                app.editor.pan.x += 1.;
            }
            _ => {
                assert!(app
                    .editor
                    .core("layer.rename", json!({"layer_id":1,"name":"Ink"})));
            }
        }
        frame(&mut app, &ctx, vec![button(at, false)], t + 0.02);
        assert!(app.editor.symmetry_placement.is_none());
        assert_eq!(app.editor.session.parameters, saved);
        assert!(app.editor.session.last_pointer.is_none());
    }
    assert_eq!(app.editor.session.revision, before + 1);
    assert!(app.editor.core("brush.symmetry.place", json!({})));
    pen(&mut app, &ctx, PenPhase::Down, at, 0.9, 8200);
    pen(&mut app, &ctx, PenPhase::Cancel, at, 0., 8210);
    assert!(!app.editor.placing_symmetry());
    assert_eq!(app.editor.session.parameters, saved);
    assert!(app.editor.session.doc.layers[0]
        .pixels
        .iter()
        .all(|&p| p == 0));
}
