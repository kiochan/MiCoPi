//! Test the real canvas, with no synthetic OS input.
use super::*;

fn ready() -> (Studio, Context, Pos2) {
    let mut app = fixture();
    let ctx = context(&app);
    assert!(app
        .editor
        .core("layer.fill_color", json!({"color":"#202020"})));
    assert!(app.editor.core("tool.select", json!({"tool":"pencil"})));
    assert!(app.editor.core(
        "brush.set",
        json!({
            "radius":1,"pressure_size":false,"pressure_opacity":false,
            "color":"#ff4455","stabilizer":0.2,"pressure_curve":[12,45,87]
        })
    ));
    app.editor.sync_from_session();
    for n in 0..3 {
        frame(&mut app, &ctx, vec![], n as f64);
    }
    let pos = app.editor.document_screen_position(pos2(2.5, 3.5));
    (app, ctx, pos)
}

fn backtick(pressed: bool) -> Event {
    Event::Key {
        key: Key::Backtick,
        physical_key: Some(Key::Backtick),
        pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

fn click(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

#[test]
fn erase_then_paint_on_the_next_pen_contact_without_switching_preset() {
    let (mut app, ctx, start) = ready();
    let end = app.editor.document_screen_position(pos2(8.5, 3.5));
    let before = app.editor.session.parameters.clone();
    let original = app.editor.session.doc.layers[0].pixels.clone();
    frame(&mut app, &ctx, vec![backtick(true)], 3.);
    pen(&mut app, &ctx, PenPhase::Down, start, 0.7, 3100);
    assert!(app.editor.session.stroke.erasing());
    frame(&mut app, &ctx, vec![backtick(false)], 3.11);
    pen(&mut app, &ctx, PenPhase::Move, end, 0.5, 3120);
    assert!(app.editor.session.stroke.erasing());
    pen(&mut app, &ctx, PenPhase::Up, end, 0., 3140);
    assert!(!app.editor.session.stroke.active());
    assert_eq!(app.editor.recent_inks, Default::default());
    let erased = app.editor.session.doc.layers[0].pixels.clone();
    for x in 2..=8 {
        assert!(erased[3 * 12 + x] >> 24 < 255, "{x}");
    }

    pen(&mut app, &ctx, PenPhase::Down, start, 0.6, 3150);
    frame(&mut app, &ctx, vec![backtick(true)], 3.16);
    assert!(!app.editor.session.stroke.erasing());
    pen(&mut app, &ctx, PenPhase::Up, start, 0., 3170);
    assert_ne!(app.editor.recent_inks, Default::default());
    assert_eq!(app.editor.session.selected_tool, "pencil");
    assert_eq!(app.editor.session.parameters, before);
    assert_eq!(
        app.editor.session.doc.layers[0].pixels[3 * 12 + 2],
        0xffff4455
    );
    assert!(app.editor.core("history.undo", json!({})));
    assert_eq!(app.editor.session.doc.layers[0].pixels, erased);
    assert!(app.editor.core("history.undo", json!({})));
    assert_eq!(app.editor.session.doc.layers[0].pixels, original);
}

#[test]
fn a_short_erase_and_a_regular_click_in_one_frame_use_their_own_keys() {
    let (mut app, ctx, at) = ready();
    let second = app.editor.document_screen_position(pos2(9.5, 3.5));
    frame(
        &mut app,
        &ctx,
        vec![
            backtick(true),
            click(at, true),
            backtick(false),
            click(at, false),
            click(second, true),
            click(second, false),
        ],
        3.,
    );
    let pixels = &app.editor.session.doc.layers[0].pixels;
    assert_eq!(pixels[3 * 12 + 2] >> 24, 0);
    assert_eq!(pixels[3 * 12 + 9], 0xffff4455);
    assert_eq!(app.editor.session.selected_tool, "pencil");
    assert!(!app.editor.session.stroke.active());
}

#[test]
fn a_locked_layer_rejects_temporary_erasing_before_opening_a_contact() {
    let (mut app, ctx, at) = ready();
    assert!(app.editor.core("layer.set", json!({"alpha_locked":true})));
    let old = app.editor.session.doc.history_bytes();
    let pixels = app.editor.session.doc.layers[0].pixels.clone();
    frame(&mut app, &ctx, vec![backtick(true), click(at, true)], 3.);
    assert!(!app.editor.session.stroke.active());
    assert!(!app.editor.input_owned);
    assert_eq!(app.editor.session.doc.history_bytes(), old);
    assert_eq!(app.editor.session.doc.layers[0].pixels, pixels);
    assert_eq!(app.editor.session.selected_tool, "pencil");
    assert_eq!(app.editor.recent_inks, Default::default());
}
