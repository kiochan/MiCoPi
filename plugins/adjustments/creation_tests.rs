//! Source binding is explicit, guarded and local to one menu opening.
use super::*;

const SIZE: Vec2 = Vec2::new(420., 1200.);

fn hit(app: &mut Studio, ctx: &Context, out: &FullOutput, title: &str, time: f64) -> FullOutput {
    let point = out
        .shapes
        .iter()
        .find_map(|s| label(&s.shape, title))
        .unwrap_or_else(|| panic!("missing control {title}"));
    click(app, ctx, SIZE, point, time)
}

fn open_bound_menu(app: &mut Studio, ctx: &Context) -> FullOutput {
    warm(app, ctx, SIZE);
    let out = frame(app, ctx, SIZE, vec![], 4.);
    let out = hit(app, ctx, &out, "New Adjustment", 5.);
    assert!(out
        .shapes
        .iter()
        .any(|s| label(&s.shape, "Bind Selected Layers (2)").is_some()));
    let toggle = ctx.data_mut(|d| {
        d.get_temp::<Rect>(Id::new((
            "adjustment-create-bind",
            app.editor.session.doc.identity,
        )))
        .unwrap()
    });
    click(app, ctx, SIZE, toggle.center(), 6.)
}

#[test]
fn create_bound_filter_from_nested_layers_and_pixel_selection_in_one_undo() {
    let mut app = app();
    assert!(app.editor.core(
        "group.create",
        json!({
            "members":[{"kind":"layer","id":1}],"name":"Ink"
        })
    ));
    assert!(app.editor.core(
        "layer.selection.set",
        json!({"layer_ids":[1,2],"active_layer_id":1})
    ));
    assert!(app.editor.core(
        "selection.shape",
        json!({"kind":"rectangle","x":2,"y":1,"width":5,"height":4})
    ));
    let ctx = context(&app);
    app.editor.focus_group_ui(&ctx, Some(1));
    let before = app.editor.session.doc.composite.clone();
    let revision = app.editor.session.revision;
    let count = app
        .editor
        .session
        .replay_journal(false)
        .unwrap()
        .entries
        .len();
    let out = open_bound_menu(&mut app, &ctx);
    let out = hit(&mut app, &ctx, &out, "Create Mask from Selection", 7.);
    assert_eq!(app.editor.session.revision, revision);
    hit(&mut app, &ctx, &out, "Invert", 8.);
    let doc = &app.editor.session.doc;
    let item = doc.adjustments().first().unwrap();
    let id = item.id;
    assert_eq!(item.target_layer_ids, Some(vec![1, 2]));
    assert_eq!(doc.adjustment_parent_id(id).unwrap(), 0);
    assert_eq!(doc.selected_layer_ids(), [1, 2]);
    assert_eq!(doc.layer_id(doc.active), 1);
    assert_eq!(app.editor.focused_adjustment_ui(&ctx), Some(id));
    let mask = doc
        .mask_state()
        .items
        .iter()
        .find(|m| m.owner == MaskOwner::Adjustment { id })
        .unwrap()
        .id;
    let coverage = raw(&app, mask);
    assert_eq!(coverage.iter().filter(|&&c| c == 255).count(), 20);
    assert_ne!(doc.composite, before);
    assert_eq!(app.editor.session.revision, revision + 1);
    assert_eq!(
        app.editor
            .session
            .replay_journal(false)
            .unwrap()
            .entries
            .len(),
        count + 1
    );
    assert!(app.editor.core("history.undo", json!({})));
    assert!(app.editor.session.doc.adjustments().is_empty());
    assert!(app.editor.session.doc.mask_state().items.is_empty());
    assert_eq!(app.editor.session.doc.composite, before);
    assert!(app.editor.core("history.redo", json!({})));
    assert_eq!(
        app.editor
            .session
            .doc
            .adjustment(id)
            .unwrap()
            .target_layer_ids,
        Some(vec![1, 2])
    );
    assert_eq!(raw(&app, mask), coverage);
    assert_eq!(
        app.editor
            .session
            .replay_journal(false)
            .unwrap()
            .verify(None)
            .unwrap()["valid"],
        true
    );
}

#[test]
fn external_selection_change_requires_explicit_recapture_before_creation() {
    let mut app = app();
    assert!(app
        .editor
        .core("layer.selection.set", json!({"layer_ids":[1,2]})));
    let ctx = context(&app);
    open_bound_menu(&mut app, &ctx);
    assert!(app
        .editor
        .core("layer.selection.set", json!({"layer_ids":[2]})));
    let revision = app.editor.session.revision;
    let out = frame(&mut app, &ctx, SIZE, vec![], 7.);
    let out = hit(&mut app, &ctx, &out, "Invert", 8.);
    assert_eq!(app.editor.session.revision, revision);
    assert!(!app.editor.session.doc.has_adjustments());
    let out = hit(&mut app, &ctx, &out, "Refresh Layer Targets", 9.);
    hit(&mut app, &ctx, &out, "Invert", 10.);
    assert_eq!(
        app.editor.session.doc.adjustments()[0].target_layer_ids,
        Some(vec![2])
    );
    assert_eq!(app.editor.session.revision, revision + 1);
}

#[test]
fn reopening_after_cancellation_defaults_to_normal_adjustment_placement() {
    let mut app = app();
    assert!(app
        .editor
        .core("layer.selection.set", json!({"layer_ids":[1,2]})));
    let ctx = context(&app);
    let revision = app.editor.session.revision;
    open_bound_menu(&mut app, &ctx);
    let out = click(&mut app, &ctx, SIZE, pos2(410., 1180.), 7.);
    assert_eq!(app.editor.session.revision, revision);
    let out = hit(&mut app, &ctx, &out, "New Adjustment", 8.);
    hit(&mut app, &ctx, &out, "Invert", 9.);
    assert_eq!(
        app.editor.session.doc.adjustments()[0].target_layer_ids,
        None
    );
}
