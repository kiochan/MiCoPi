use super::*;
use crate::desktop::tests::studio;

fn frame(app: &mut Studio, ctx: &Context, time: f64, events: Vec<Event>) {
    let _ = ctx.run(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 260.))),
            focused: true,
            time: Some(time),
            events,
            ..Default::default()
        },
        |ctx| {
            CentralPanel::default().show(ctx, |ui| app.editor.tool_options_ui(ui));
        },
    );
    app.editor.push_gui_parameters();
}

fn drag(app: &mut Studio, ctx: &Context, t: f64, id: Id) {
    for dt in [0., 0.1, 0.2] {
        frame(app, ctx, t + dt, vec![]);
    }
    let start = ctx.data_mut(|d| d.get_temp::<Rect>(id)).unwrap().center();
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    frame(
        app,
        ctx,
        t + 0.3,
        vec![Event::PointerMoved(start), button(start, true)],
    );
    frame(
        app,
        ctx,
        t + 0.4,
        vec![Event::PointerMoved(start + vec2(12., 0.))],
    );
    let end = start + vec2(24., 0.);
    frame(app, ctx, t + 0.5, vec![Event::PointerMoved(end)]);
    frame(app, ctx, t + 0.6, vec![button(end, false)]);
    let committed = app.editor.session.parameters.clone();
    let revision = app.editor.session.revision;
    frame(app, ctx, t + 0.7, vec![]);
    assert_eq!(app.editor.session.parameters, committed);
    assert_eq!(app.editor.session.revision, revision);
    assert!(app.editor.gui_parameter_patch().is_none());
}

#[test]
fn compact_controls_survive_end_of_frame_sync_for_brush_and_fill() {
    let mut app = studio();
    let ctx = Context::default();
    theme::fonts(&ctx);
    theme::apply(&ctx, &app.editor.settings.ui);
    assert!(app.editor.core(
        "brush.set",
        serde_json::json!({"radius":4,"opacity":0.2,"stabilizer":0.2})
    ));
    app.editor.sync_from_session();
    let history = app.editor.session.doc.history_bytes();
    drag(&mut app, &ctx, 1., Id::new("tool-options-diameter"));
    assert!(app.editor.session.parameters.radius > 4.);
    let opacity = Id::new(("tool-options", "Opacity"));
    drag(&mut app, &ctx, 2., opacity);
    assert!(app.editor.session.parameters.opacity > 0.2);
    drag(&mut app, &ctx, 3., Id::new(("tool-options", "Stabilizer")));
    assert!(app.editor.session.parameters.stabilizer > 0.2);
    app.editor.area_mode = 1;
    let before = app.editor.session.parameters.opacity;
    drag(&mut app, &ctx, 4., opacity);
    assert!(app.editor.session.parameters.opacity > before);
    assert_eq!(app.editor.session.doc.history_bytes(), history);
}
