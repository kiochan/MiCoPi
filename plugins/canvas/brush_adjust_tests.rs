//! Exercise the real canvas and toolbar event routes without injecting OS input.
use super::*;

fn mouse(pos: Pos2, button: PointerButton, pressed: bool, modifiers: Modifiers) -> Event {
    Event::PointerButton {
        pos,
        button,
        pressed,
        modifiers,
    }
}

fn ready() -> (Studio, Context, Pos2) {
    let mut app = fixture();
    let ctx = context(&app);
    assert!(app.editor.core(
        "brush.set",
        json!({
            "radius":3.0,"hardness":0.5,"opacity":0.75,"stabilizer":0.25,
            "flow":0.25,"pressure_curve":[12,45,87], "texture":"paper",
            "tip_shape":"round","tip_roundness":1
        })
    ));
    app.editor.sync_from_session();
    for n in 0..3 {
        frame(&mut app, &ctx, vec![], n as f64);
    }
    let center = app.editor.image_rect.center();
    (app, ctx, center)
}

#[test]
fn secondary_drag_previews_the_nominal_tip_and_commits_only_on_its_own_release() {
    let (mut app, ctx, start) = ready();
    let initial = app.editor.session.parameters.clone();
    let revision = app.editor.session.revision;
    let history = app.editor.session.doc.history_bytes();
    let pixels = app.editor.session.doc.layers[0].pixels.clone();
    // The modifier is released before the frame ends. Use the press event.
    frame(
        &mut app,
        &ctx,
        vec![mouse(start, PointerButton::Secondary, true, Modifiers::ALT)],
        3.,
    );
    assert!(app.editor.brush_adjust.is_some());
    let end = start + vec2(60., -36.);
    let preview = frame(
        &mut app,
        &ctx,
        vec![
            Event::PointerMoved(end),
            mouse(end, PointerButton::Primary, false, Modifiers::NONE),
        ],
        3.1,
    );
    let cursors = circles(&preview);
    assert_eq!(cursors.len(), 1);
    assert_eq!(cursors[0].0, start);
    assert!(cursors[0].1 > initial.radius * app.editor.zoom);
    assert_eq!(app.editor.session.parameters, initial);
    assert_eq!(app.editor.session.revision, revision);
    assert!(!app.editor.input_owned && !app.editor.drawing);
    frame(
        &mut app,
        &ctx,
        vec![mouse(end, PointerButton::Secondary, false, Modifiers::NONE)],
        3.2,
    );
    app.editor.push_gui_parameters();
    assert!(app.editor.brush_adjust.is_none());
    assert_eq!(app.editor.session.revision, revision + 1);
    assert_eq!(app.editor.radius * app.editor.zoom, cursors[0].1);
    assert!(app.editor.hardness > initial.hardness);
    let mut expected = initial;
    expected.radius = app.editor.radius;
    expected.hardness = app.editor.hardness;
    assert_eq!(app.editor.session.parameters, expected);
    assert_eq!(app.editor.session.doc.history_bytes(), history);
    assert_eq!(app.editor.session.doc.layers[0].pixels, pixels);
    assert!(app.editor.session.last_pointer.is_none());
}

#[test]
fn press_cancel_stale_and_focus_loss_do_not_paint_or_overwrite_a_new_brush() {
    let (mut app, ctx, start) = ready();
    let key = Modifiers::CTRL | Modifiers::ALT;
    let end = start + vec2(65., 35.);
    let before = app.editor.session.revision;
    for n in 0..4 {
        let t = 3. + n as f64;
        frame_with_modifiers(
            &mut app,
            &ctx,
            vec![mouse(start, PointerButton::Primary, true, key)],
            t,
            key,
        );
        assert!(app.editor.brush_adjust.is_some());
        let release = match n {
            0 => start + vec2(0.5, 0.5),
            1 => {
                let _ = ctx.run(
                    RawInput {
                        time: Some(t + 0.12),
                        focused: true,
                        modifiers: key,
                        events: vec![Event::Key {
                            key: Key::Escape,
                            physical_key: Some(Key::Escape),
                            pressed: true,
                            repeat: false,
                            modifiers: key,
                        }],
                        ..Default::default()
                    },
                    |ctx| app.editor.shortcuts(ctx),
                );
                assert!(!app.editor.adjusting_brush());
                end
            }
            2 => {
                frame(&mut app, &ctx, vec![Event::WindowFocused(false)], t + 0.1);
                end
            }
            _ => {
                assert!(app.editor.core("brush.set", json!({"radius":11})));
                app.editor.sync_from_session();
                end
            }
        };
        frame(
            &mut app,
            &ctx,
            vec![mouse(
                release,
                PointerButton::Primary,
                false,
                Modifiers::NONE,
            )],
            t + 0.3,
        );
        assert!(app.editor.brush_adjust.is_none());
        assert_eq!(app.editor.radius, if n == 3 { 11. } else { 3. });
        assert_eq!(app.editor.hardness, 0.5);
        assert!(!app.editor.session.is_drawing());
    }
    assert_eq!(app.editor.session.revision, before + 1);
    assert!(app.editor.session.last_pointer.is_none());
    assert!(app.editor.session.doc.layers[0]
        .pixels
        .iter()
        .all(|p| *p == 0));
}

#[test]
fn pen_drag_ignores_pressure_and_promoted_mouse_and_leaves_next_stroke_usable() {
    let (mut app, ctx, start) = ready();
    assert!(app.editor.core("tool.select", json!({"tool":"eraser"})));
    assert!(app
        .editor
        .core("brush.set", json!({"radius":3,"hardness":0.5})));
    app.editor.sync_from_session();
    let revision = app.editor.session.revision;
    let scale = ctx.pixels_per_point();
    let down = PenSample {
        phase: PenPhase::Down,
        x: start.x * scale,
        y: start.y * scale,
        pressure: 0.01,
        eraser: true,
        time: 3000,
    };
    app.editor.packets = vec![down];
    let mods = Modifiers::CTRL | Modifiers::ALT;
    frame_with_modifiers(
        &mut app,
        &ctx,
        vec![mouse(start, PointerButton::Primary, true, mods)],
        3.,
        mods,
    );
    assert!(app.editor.brush_adjust.is_some());
    let end = start + vec2(64., 48.);
    let preview = pen(&mut app, &ctx, PenPhase::Move, end, 0.8, 3100);
    assert_eq!(app.editor.session.revision, revision);
    assert!(!app.editor.pen_active && !app.editor.drawing);
    pen(&mut app, &ctx, PenPhase::Up, end, 0., 3150);
    assert_eq!(app.editor.session.revision, revision + 1);
    assert!(app.editor.radius > 3. && app.editor.hardness < 0.5);
    assert_eq!(
        circles(&preview),
        vec![(start, app.editor.radius * app.editor.zoom)]
    );
    assert!(app.editor.session.last_pointer.is_none());
    assert!(app.editor.session.replay_samples.is_empty());
    assert!(app.editor.brush_adjust.is_none());
    app.editor.packets = vec![down];
    frame_with_modifiers(&mut app, &ctx, vec![], 3.2, mods);
    pen(&mut app, &ctx, PenPhase::Cancel, start, 0., 3250);
    assert!(app.editor.brush_adjust.is_none());
    assert_eq!(app.editor.session.revision, revision + 1);
    assert!(app.editor.core("tool.select", json!({"tool":"brush"})));
    app.editor.sync_from_session();
    pen(&mut app, &ctx, PenPhase::Down, start, 0.75, 3300);
    assert!(app.editor.drawing);
    pen(&mut app, &ctx, PenPhase::Up, start, 0., 3400);
    assert!(!app.editor.drawing);
    assert!(app.editor.session.doc.layers[0]
        .pixels
        .iter()
        .any(|p| *p != 0));
    assert!(app.editor.core("history.undo", json!({})));
    assert!(app.editor.session.doc.layers[0]
        .pixels
        .iter()
        .all(|p| *p == 0));
}

#[test]
fn rebound_adjustment_does_not_intercept_a_normal_stroke_or_temporary_picker() {
    let (mut app, ctx, start) = ready();
    app.editor.settings.keys = Keymap::decode(
        r#"{"keybindings":{"hold.brush_adjust":"Ctrl+Shift","hold.brush_adjust_secondary":[]}}"#,
    )
    .unwrap();
    let end = start + vec2(-200., 200.);
    let chord = Modifiers::CTRL | Modifiers::SHIFT;
    frame_with_modifiers(
        &mut app,
        &ctx,
        vec![
            mouse(start, PointerButton::Primary, true, chord),
            mouse(end, PointerButton::Primary, false, chord),
        ],
        3.,
        chord,
    );
    assert_eq!((app.editor.radius, app.editor.hardness), (0.5, 0.));
    let before = app.editor.session.revision;
    frame_with_modifiers(
        &mut app,
        &ctx,
        vec![
            mouse(start, PointerButton::Secondary, true, Modifiers::ALT),
            mouse(end, PointerButton::Secondary, false, Modifiers::ALT),
        ],
        3.1,
        Modifiers::ALT,
    );
    assert!(app.editor.brush_adjust.is_none());
    assert_eq!(app.editor.session.revision, before);
    assert!(app
        .editor
        .core("layer.fill_color", json!({"color":"#3579AC"})));
    frame_with_modifiers(
        &mut app,
        &ctx,
        vec![
            mouse(start, PointerButton::Primary, true, Modifiers::ALT),
            mouse(start, PointerButton::Primary, false, Modifiers::ALT),
        ],
        3.2,
        Modifiers::ALT,
    );
    assert_eq!(app.editor.ink, [0x35, 0x79, 0xac]);
    assert!(app.editor.brush_adjust.is_none());
}
