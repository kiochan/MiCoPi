//! Exercise actual panel hit regions and publication with the native renderer.
use super::{
    tests::{native_multi, panel_frame},
    *,
};
use crate::engine::groups::GroupItem;
use std::collections::BTreeMap;

fn frame(app: &mut Studio, ctx: &Context, events: Vec<Event>) {
    let time = ctx.input(|i| i.time) + 1. / 60.;
    panel_frame(app, ctx, vec2(440., 1800.), events, time);
}
fn button(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}
fn point(ctx: &Context, item: GroupItem, t: f32) -> Pos2 {
    let bounds = ctx
        .data_mut(|d| d.get_temp::<Rect>(Id::new(("stack-row", item.kind as u8, item.id))))
        .unwrap();
    bounds.min + vec2(bounds.width() * 0.66, bounds.height() * t)
}
fn begin(app: &mut Studio, ctx: &Context, item: GroupItem, target: GroupItem, zone: f32) -> Pos2 {
    for _ in 0..3 {
        frame(app, ctx, vec![]);
    }
    let start = point(ctx, item, 0.5);
    let end = point(ctx, target, zone);
    frame(
        app,
        ctx,
        vec![Event::PointerMoved(start), button(start, true)],
    );
    frame(app, ctx, vec![Event::PointerMoved(end)]);
    frame(app, ctx, vec![]);
    end
}
fn finish(app: &mut Studio, ctx: &Context, end: Pos2) {
    frame(app, ctx, vec![Event::PointerMoved(end), button(end, false)]);
}
fn pointers(app: &Studio) -> BTreeMap<u64, *const u32> {
    let doc = &app.editor.session.doc;
    doc.layers
        .iter()
        .enumerate()
        .map(|(i, l)| (doc.layer_id(i), l.pixels.as_ptr()))
        .collect()
}
fn order(app: &Studio) -> Vec<u64> {
    let doc = &app.editor.session.doc;
    (0..doc.layers.len()).map(|i| doc.layer_id(i)).collect()
}

#[test]
fn dragging_the_selection_into_a_folder_keeps_masks_links_and_one_undo() {
    let (mut app, ids) = native_multi();
    let ctx = Context::default();
    let l = GroupItem::layer;
    let g = GroupItem::group;
    assert!(app.editor.core(
        "group.create",
        json!({"members":[l(ids[3])],"name":"Flats"})
    ));
    assert!(app.editor.core(
        "layer.links.set",
        json!({"layer_ids":[ids[0],ids[1]],"linked":true})
    ));
    assert!(app
        .editor
        .core("mask.create", json!({"owner":g(1),"select":false})));
    assert!(app
        .editor
        .core("mask.create", json!({"owner":l(ids[2]),"select":true})));
    assert!(app.editor.core(
        "layer.selection.set",
        json!({"layer_ids":[ids[1],ids[2]],"active_layer_id":ids[2]})
    ));
    app.editor.sync_from_session();
    let buffers = pointers(&app);
    let doc = &app.editor.session.doc;
    let masks = doc.mask_state().clone();
    let links = doc.layer_link_sets();
    let before = doc.composition();
    let revision = app.editor.session.revision;
    let events = app
        .editor
        .session
        .replay_journal(false)
        .unwrap()
        .entries
        .len();
    let end = begin(&mut app, &ctx, l(ids[1]), g(1), 0.5);
    assert_eq!(app.editor.session.doc.composition(), before);
    assert_eq!(app.editor.session.revision, revision);
    finish(&mut app, &ctx, end);
    let doc = &app.editor.session.doc;
    assert_eq!(
        app.editor.session.revision,
        revision + 1,
        "{}",
        app.editor.status
    );
    assert_eq!(order(&app), [ids[0], ids[3], ids[1], ids[2]]);
    assert_eq!(doc.layer_id(doc.active), ids[2]);
    assert_eq!(doc.selected_layer_ids(), [ids[1], ids[2]]);
    assert_eq!(doc.mask_state(), &masks);
    assert_eq!(doc.layer_link_sets(), links);
    assert_eq!(pointers(&app), buffers);
    let after = doc.composition();
    assert_eq!(
        app.editor
            .session
            .replay_journal(false)
            .unwrap()
            .entries
            .len(),
        events + 1
    );
    assert!(app.editor.core("history.undo", json!({})));
    assert_eq!(app.editor.session.doc.composition(), before);
    assert!(app.editor.core("history.redo", json!({})));
    assert_eq!(app.editor.session.doc.composition(), after);
    assert_eq!(
        app.editor
            .session
            .apply(crate::application::Action::new("replay.verify", json!({})))
            .unwrap()["result"]["valid"],
        true
    );
}

#[test]
fn dragging_an_unselected_flat_layer_ignores_links_and_rejects_stale_or_cancelled_drops() {
    let (mut app, ids) = native_multi();
    let ctx = Context::default();
    let l = GroupItem::layer;
    assert!(app.editor.core(
        "layer.links.set",
        json!({"layer_ids":[ids[0],ids[3]],"linked":true})
    ));
    app.editor.sync_from_session();
    let end = begin(&mut app, &ctx, l(ids[0]), l(ids[3]), 0.1);
    frame(
        &mut app,
        &ctx,
        vec![Event::Key {
            key: Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }],
    );
    let rev = app.editor.session.revision;
    finish(&mut app, &ctx, end);
    assert_eq!(app.editor.session.revision, rev);
    assert_eq!(order(&app), ids);
    let end = begin(&mut app, &ctx, l(ids[0]), l(ids[3]), 0.1);
    assert!(app
        .editor
        .core("layer.rename", json!({"layer_id":ids[0],"name":"Paper"})));
    let rev = app.editor.session.revision;
    finish(&mut app, &ctx, end);
    assert_eq!(app.editor.session.revision, rev);
    assert_eq!(order(&app), ids);
    let end = begin(&mut app, &ctx, l(ids[0]), l(ids[3]), 0.1);
    finish(&mut app, &ctx, end);
    assert_eq!(
        order(&app),
        [ids[1], ids[2], ids[3], ids[0]],
        "{}",
        app.editor.status
    );
    assert_eq!(
        app.editor.session.doc.selected_layer_ids(),
        [ids[1], ids[2]]
    );
    assert!(app.editor.core("history.undo", json!({})));
    assert_eq!(order(&app), ids);
}

#[test]
fn folder_and_adjustment_drops_follow_hierarchy_and_root_controller_constraints() {
    let (mut app, ids) = native_multi();
    let ctx = Context::default();
    let l = GroupItem::layer;
    let g = GroupItem::group;
    let a = GroupItem::adjustment;
    for id in [ids[1], ids[3]] {
        assert!(app.editor.core("group.create", json!({"members":[l(id)]})));
    }
    assert!(app.editor.core("adjustment.create",json!({
        "node_type":"compositing.filter","parameters":{"filter":"invert","amount":0.5},"parent_id":0
    })));
    assert!(app.editor.core("adjustment.create",json!({
        "node_type":"compositing.filter","parameters":{"filter":"invert","amount":0.25},"target_layer_ids":[ids[1],ids[3]]
    })));
    app.editor.sync_from_session();
    let rev = app.editor.session.revision;
    let end = begin(&mut app, &ctx, g(1), g(2), 0.5);
    finish(&mut app, &ctx, end);
    let end = begin(&mut app, &ctx, a(1), g(1), 0.5);
    finish(&mut app, &ctx, end);
    assert_eq!(
        app.editor.session.revision,
        rev + 2,
        "{}",
        app.editor.status
    );
    let tree = app.editor.session.doc.composition().groups.unwrap();
    assert_eq!(tree.parent(g(1)).unwrap(), 2);
    assert_eq!(tree.parent(a(1)).unwrap(), 1);
    for (source, target) in [(g(2), g(1)), (a(2), g(2)), (g(1), l(ids[1]))] {
        let end = begin(&mut app, &ctx, source, target, 0.5);
        finish(&mut app, &ctx, end);
        assert_eq!(app.editor.session.revision, rev + 2);
        assert_eq!(
            app.editor.session.doc.composition().groups.as_ref(),
            Some(&tree)
        );
    }
}
