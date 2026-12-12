//! Real canvas paint output and picker dispatch, without OS input.
use super::*;

fn preview_fixture() -> (Studio, Context) {
    let mut app = fixture();
    let ctx = context(&app);
    let doc = &mut app.editor.session.doc;
    let center = 3 * 12 + 5;
    let row = &mut doc.layers[0].pixels;
    row[center] = 0x8065a321;
    row[center - 1] = 0xff112233;
    row[center + 1] = 0xff334455;
    row[center - 12] = 0xff991100;
    row[center + 12] = 0xff5500bb;
    doc.replay_tiles.insert((0, 0));
    doc.invalidate();
    app.editor.session.replay_boundary().unwrap();
    for index in 0..3 {
        frame(&mut app, &ctx, vec![], index as f64);
    }
    (app, ctx)
}

fn has_text(output: &FullOutput, label: &str) -> bool {
    output
        .shapes
        .iter()
        .any(|item| matches!(&item.shape, Shape::Text(text) if text.galley.text() == label))
}

#[test]
fn alt_hover_compares_the_real_pixel_and_orders_neighbors_like_the_mirrored_view() {
    let (mut app, ctx) = preview_fixture();
    for (index, (mx, my)) in [(false, false), (true, false), (false, true), (true, true)]
        .into_iter()
        .enumerate()
    {
        assert!(app
            .editor
            .core("view.set", json!({"mirror_x":mx,"mirror_y":my})));
        app.editor.sync_from_session();
        let revision = app.editor.session.revision;
        let history = app.editor.session.doc.history_bytes();
        let before = app.editor.session.replay_status();
        let color = app.editor.ink;
        let at = app.editor.document_screen_position(pos2(5.5, 3.5));
        let out = frame_with_modifiers(
            &mut app,
            &ctx,
            vec![Event::PointerMoved(at)],
            3. + index as f64,
            Modifiers::ALT,
        );
        assert!(has_text(&out, "#65A321"));
        let pixels = out
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                Shape::Mesh(mesh) if mesh.vertices.len() == 7 * 7 * 4 => Some(&mesh.vertices),
                _ => None,
            })
            .expect("seven by seven pixel loupe");
        assert_eq!(
            pixels[(3 * 7 + 2) * 4].color,
            theme::rgb(if mx { 0x334455 } else { 0x112233 })
        );
        assert_eq!(
            pixels[(2 * 7 + 3) * 4].color,
            theme::rgb(if my { 0x5500bb } else { 0x991100 })
        );
        assert_eq!(app.editor.ink, color);
        assert_eq!(app.editor.session.revision, revision);
        assert_eq!(app.editor.session.doc.history_bytes(), history);
        assert_eq!(app.editor.session.replay_status(), before);
        assert_eq!(
            app.editor.session.visible_rgb(5.5, 3.5).unwrap(),
            Some(0x65a321)
        );
    }
}

#[test]
fn pen_hover_respects_transparent_pixels_edges_and_preference_without_changing_clicks() {
    let (mut app, ctx) = preview_fixture();
    app.editor.select_tool("picker");
    let empty = app.editor.document_screen_position(pos2(0.5, 0.5));
    let sampled = app.editor.document_screen_position(pos2(5.5, 3.5));
    let old = app.editor.ink;
    let out = pen(&mut app, &ctx, PenPhase::Hover, empty, 0., 3000);
    assert!(has_text(&out, &localize("Transparent")));
    assert_eq!(app.editor.ink, old);
    let out = pen(&mut app, &ctx, PenPhase::Hover, sampled, 0., 3010);
    assert!(has_text(&out, "#65A321"));
    app.editor.settings.ui.eyedropper_preview = false;
    let out = pen(&mut app, &ctx, PenPhase::Hover, sampled, 0., 3020);
    assert!(!has_text(&out, "#65A321"));
    pen(&mut app, &ctx, PenPhase::Down, sampled, 0.6, 3030);
    assert_eq!(app.editor.ink, [0x65, 0xa3, 0x21]);
    pen(&mut app, &ctx, PenPhase::Up, sampled, 0., 3040);
    assert!(app.editor.session.settle_submitted_replay().is_ok());
    // Picking has no pixel edits, even over partial alpha.
    assert_eq!(app.editor.session.doc.layers[0].pixels[41], 0x8065a321);
}

#[test]
fn hover_and_down_agree_on_temporary_tool_priority() {
    use crate::ui::keymap::InputState;
    let mut app = fixture();
    let held = InputState {
        pick: true,
        zoom: true,
        erase: true,
        ..Default::default()
    };
    assert_eq!(app.editor.held_tool(held, false), Some(Tool::Picker));
    assert_eq!(app.editor.held_tool(held, true), Some(Tool::Hand));
    app.editor.area_mode = 3;
    assert_eq!(app.editor.held_tool(held, false), Some(Tool::Zoom));
}
