use super::{
    tests::{menu_choice_at, native_multi, panel_frame},
    *,
};

fn frame(app: &mut Studio, ctx: &Context, events: Vec<Event>) {
    let now = ctx.input(|i| i.time) + 1. / 60.;
    panel_frame(app, ctx, vec2(324., 1580.), events, now);
}
fn button(pos: Pos2, pressed: bool, modifiers: Modifiers) -> Event {
    Event::PointerButton {
        pos,
        pressed,
        button: PointerButton::Primary,
        modifiers,
    }
}
fn thumb(app: &mut Studio, ctx: &Context, id: u64) -> Pos2 {
    for _ in 0..3 {
        frame(app, ctx, vec![]);
    }
    ctx.data_mut(|d| {
        d.get_temp::<Rect>(Id::new((
            "layer-pixels-control",
            app.editor.session.doc.identity,
            id,
        )))
    })
    .unwrap()
    .center()
}

#[test]
fn shortcuts_take_the_clicked_silhouette_and_leave_the_mask_and_layer_selection_alone() {
    for same_frame in [true, false] {
        let (mut app, ids) = native_multi();
        app.editor.session.runtime = "desktop";
        let ctx = Context::default();
        assert!(app.editor.core(
            "layer.set",
            json!({"layer_id":ids[0],"visible":false,"pixel_locked":true})
        ));
        assert!(app
            .editor
            .core("mask.create", json!({"owner":{"kind":"layer","id":ids[2]}})));
        assert!(app
            .editor
            .core("mask.target", json!({"target":{"kind":"mask","id":1}})));
        let pos = thumb(&mut app, &ctx, ids[0]);
        let before = app.editor.session.doc.composition();
        let revision = app.editor.session.revision;
        let mut events = vec![Event::PointerMoved(pos), button(pos, true, Modifiers::CTRL)];
        if !same_frame {
            frame(&mut app, &ctx, events);
            events = vec![];
            assert_eq!(app.editor.session.revision, revision);
        }
        events.push(button(pos, false, Modifiers::NONE));
        frame(&mut app, &ctx, events);
        assert_eq!(
            app.editor.session.revision,
            revision + 1,
            "{}",
            app.editor.status
        );
        let doc = &app.editor.session.doc;
        assert_eq!(doc.layer_id(doc.active), ids[2]);
        assert_eq!(doc.selected_layer_ids(), ids[1..3]);
        assert!(!doc.mask_state().target.is_default());
        assert_eq!(
            doc.selection().current.as_ref().unwrap().coverage(),
            &[255; 96]
        );
        assert!(app.editor.core("history.undo", json!({})));
        assert_eq!(app.editor.session.doc.composition(), before);
    }
}

#[test]
fn drag_out_and_stale_press_do_not_select_pixels_or_activate_the_source() {
    for stale in [false, true] {
        let (mut app, ids) = native_multi();
        let ctx = Context::default();
        let pos = thumb(&mut app, &ctx, ids[0]);
        frame(
            &mut app,
            &ctx,
            vec![Event::PointerMoved(pos), button(pos, true, Modifiers::CTRL)],
        );
        if stale {
            assert!(app.editor.core(
                "layer.rename",
                json!({"layer_id":ids[0],"name":"Newer flats"})
            ));
        }
        let before = app.editor.session.doc.composition();
        let revision = app.editor.session.revision;
        let release = if stale { pos } else { pos + vec2(145., -57.) };
        frame(
            &mut app,
            &ctx,
            vec![
                Event::PointerMoved(release),
                button(release, false, Modifiers::CTRL),
            ],
        );
        assert_eq!(app.editor.session.revision, revision);
        assert_eq!(app.editor.session.doc.composition(), before);
        assert_eq!(
            app.editor
                .session
                .doc
                .layer_id(app.editor.session.doc.active),
            ids[2]
        );
    }
}

#[test]
fn menus_capture_only_the_named_sources_and_the_palette_uses_the_active_raster() {
    let (mut app, ids) = native_multi();
    assert!(app.editor.core(
        "layer.links.set",
        json!({"linked":true,"layer_ids":[ids[0],ids[1]]})
    ));
    for (index, title, expected) in [
        (0, "Select Painted Pixels", vec![ids[0]]),
        (1, "Select Pixels from Selected Layers", ids[1..3].to_vec()),
    ] {
        let action = menu_choice_at(&mut app, title, index).unwrap();
        assert_eq!(action.action, "selection.layer_alpha");
        assert_eq!(action.args, json!({"layer_ids":expected}));
    }
    app.editor.begin_plugin_command("selection.layer_alpha");
    assert!(app.editor.command_form.is_none());
    assert_eq!(
        app.editor
            .session
            .doc
            .selection()
            .current
            .as_ref()
            .unwrap()
            .coverage(),
        &[255; 96]
    );
    assert_eq!(app.editor.session.doc.selected_layer_ids(), ids[1..3]);
}
