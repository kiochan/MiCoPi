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

fn reviewed_target(app: &Studio, ctx: &Context, id: u64) -> Pos2 {
    ctx.data_mut(|d| {
        d.get_temp::<Rect>(Id::new((
            "adjustment-picked-layer",
            app.editor.session.doc.identity,
            id,
        )))
        .unwrap()
        .center()
    })
}
#[test]
fn creation_reviews_cross_folder_links_and_exact_ids_before_one_undoable_change() {
    let mut app = app();
    assert!(app.editor.core("layer.add", json!({})));
    assert!(app.editor.core(
        "group.create",
        json!({"members":[{"kind":"layer","id":1}],"name":"顔"})
    ));
    assert!(app
        .editor
        .core("layer.links.set", json!({"layer_ids":[1,3],"linked":true})));
    assert!(app.editor.core(
        "layer.selection.set",
        json!({"layer_ids":[1,2],"active_layer_id":2})
    ));
    let ctx = context(&app);
    let revision = app.editor.session.revision;
    let before = app.editor.session.doc.composition();
    app.editor.session.doc.compose();
    let original_pixels = app.editor.session.doc.composite.clone();
    let out = open_bound_menu(&mut app, &ctx);
    let out = hit(&mut app, &ctx, &out, "Review Layers", 7.);
    let out = hit(&mut app, &ctx, &out, "Add Linked Layers", 8.);
    assert!(out
        .shapes
        .iter()
        .any(|s| label(&s.shape, "Bind Layers (3)").is_some()));
    let point = reviewed_target(&app, &ctx, 2);
    let out = click(&mut app, &ctx, SIZE, point, 9.);
    assert_eq!(app.editor.session.revision, revision);
    assert_eq!(app.editor.session.doc.composition(), before);
    hit(&mut app, &ctx, &out, "Invert", 10.);
    assert_eq!(
        app.editor.session.doc.adjustments()[0].target_layer_ids,
        Some(vec![1, 3])
    );
    assert_eq!(app.editor.session.doc.selected_layer_ids(), [1, 2]);
    assert_eq!(app.editor.session.revision, revision + 1);
    let created = app.editor.session.doc.composition();
    assert_eq!(app.editor.session.doc.adjustments()[0].id, 1);
    // A committed controller ID stays reserved even when the last controller
    // is undone. This differs from rollback of an unpublished transaction.
    let mut expected = before;
    let tree = expected.groups.as_mut().unwrap();
    assert_eq!((tree.version, tree.next_adjustment_id), (1, 0));
    tree.version = 3;
    tree.next_adjustment_id = 2;
    assert!(app.editor.core("history.undo", json!({})));
    assert_eq!(app.editor.session.doc.composition(), expected);
    app.editor.session.doc.compose();
    assert_eq!(app.editor.session.doc.composite, original_pixels);
    assert!(app.editor.core("history.redo", json!({})));
    assert_eq!(app.editor.session.doc.composition(), created);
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
fn restored_membership_clears_the_draft_instead_of_reviving_old_checkboxes() {
    let mut app = app();
    let id = create(&mut app, false);
    assert!(app.editor.core(
        "adjustment.set",
        json!({"adjustment_id":id,"target_layer_ids":[1,2]})
    ));
    let ctx = context(&app);
    app.editor.focus_adjustment_ui(&ctx, Some(id));
    warm(&mut app, &ctx, SIZE);
    let rev = app.editor.session.revision;
    let key = draft_key(app.editor.session.doc.identity, id);
    let point = reviewed_target(&app, &ctx, 1);
    click(&mut app, &ctx, SIZE, point, 4.);
    assert_eq!(
        ctx.data_mut(|d| d.get_temp::<Draft>(key))
            .unwrap()
            .value
            .target_layer_ids,
        Some(vec![2])
    );
    let point = reviewed_target(&app, &ctx, 1);
    click(&mut app, &ctx, SIZE, point, 5.);
    frame(&mut app, &ctx, SIZE, vec![], 6.);
    assert!(ctx.data_mut(|d| d.get_temp::<Draft>(key)).is_none());
    assert!(!control(&ctx, &app, "adjustment-apply", id).1);
    assert!(app.editor.shared_adjustment_preview_texture(&ctx).is_none());
    assert_eq!(app.editor.session.revision, rev);
    assert_eq!(
        app.editor
            .session
            .doc
            .adjustment(id)
            .unwrap()
            .target_layer_ids,
        Some(vec![1, 2])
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
