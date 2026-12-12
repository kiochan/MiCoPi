use super::*;
use crate::engine::{groups::GroupItem, raster_masks::MaskOwner};

fn consume_initial(doc: &mut Document) {
    doc.take_display_damage(false);
    assert!(doc.render_error.is_none(), "{:?}", doc.render_error);
    doc.replay_surface.clear();
    doc.replay_tiles.clear();
    doc.replay_mask_tiles.clear();
}

fn assert_no_image_work(doc: &mut Document) {
    assert_eq!(doc.replay_composite_tile_count(), 0);
    assert!(doc.replay_tiles.is_empty());
    assert!(doc.replay_mask_tiles.is_empty());
    assert!(doc.take_display_damage(false).regions().is_empty());
}

#[test]
fn metadata_undo_does_not_charge_a_live_selection_again_or_render_pixels() {
    let mut doc = Document::new(193, 129);
    doc.try_add_layer().unwrap();
    consume_initial(&mut doc);
    let initial = doc.composition();
    let mut selection = selection::SelectionState::default();
    selection.current = Some(selection::Mask::new(193, 129, vec![174; 193 * 129]).unwrap());
    doc.set_selection(selection).unwrap();
    let selected = doc.composition();
    let cost = doc.history_bytes();
    for index in 0..12 {
        doc.rename_layer(index % 2, format!("細部 {index}"))
            .unwrap();
    }
    doc.set_resolution(300).unwrap();
    assert!(doc.set_layer_links(&[1, 2], true).unwrap());
    doc.begin_history_group().unwrap();
    for index in 0..2 {
        doc.set_layer_properties_organized(
            index,
            true,
            255,
            BlendMode::Normal,
            true,
            false,
            true,
            LayerColor::Violet,
        )
        .unwrap();
    }
    doc.end_history_group().unwrap();
    let mut flow = workflow::Graph::default();
    flow.nodes.push(workflow::Node {
        id: 1,
        node_type: "action:layer.clear".into(),
        position: [10., 20.],
        parameters: serde_json::json!({}),
    });
    doc.set_workflow(flow).unwrap();
    let edited = doc.composition();
    assert!(doc.history_bytes() - cost < 193 * 129);
    assert_no_image_work(&mut doc);
    for _ in 0..16 {
        doc.undo();
    }
    assert_eq!(doc.composition(), selected);
    doc.undo();
    assert_eq!(doc.composition(), initial);
    assert_no_image_work(&mut doc);
    for _ in 0..17 {
        doc.redo();
    }
    assert_eq!(doc.composition(), edited);
    assert_no_image_work(&mut doc);
}

#[test]
fn metadata_preserves_uncomposed_marks_and_pending_display_and_journal_work() {
    let mut doc = Document::new(129, 129);
    consume_initial(&mut doc);
    assert!(doc.replace_layer_region(0, 94, 98, 1, 1, &[0xffaabbcc]));
    doc.rename_layer(0, "Ink".into()).unwrap();
    doc.undo();
    assert_eq!(doc.replay_composite_tile_count(), 1);
    doc.compose();
    doc.redo();
    assert_eq!(doc.composite[98 * 129 + 94], 0xffaabbcc);
    assert_eq!(
        doc.take_display_damage(false).regions(),
        &[[94, 98, 95, 99]]
    );
    assert_eq!(doc.replay_surface.take_tiles(129), [4]);
    assert_eq!(doc.replay_tiles.into_iter().collect::<Vec<_>>(), [(0, 4)]);
}

#[test]
fn metadata_cannot_acknowledge_a_failed_composition_or_hide_an_opacity_change() {
    let mut doc = Document::new(65, 65);
    consume_initial(&mut doc);
    doc.render_error = Some("failed output".into());
    doc.rename_layer(0, "Highlights".into()).unwrap();
    doc.undo();
    doc.redo();
    assert_eq!(doc.render_error.as_deref(), Some("failed output"));
    assert_no_image_work(&mut doc);
    doc.set_layer_properties_organized(
        0,
        true,
        128,
        BlendMode::Normal,
        true,
        false,
        false,
        LayerColor::Yellow,
    )
    .unwrap();
    assert_eq!(doc.take_display_damage(false).regions(), &[[0, 0, 65, 65]]);
    assert!(doc.render_error.is_none());
    doc.undo();
    assert!(!doc.alpha_locked(0));
    assert_eq!(doc.take_display_damage(false).regions(), &[[0, 0, 65, 65]]);
}

#[test]
fn group_labels_and_mask_links_restore_focus_and_preserve_pending_id_floors() {
    let mut doc = Document::new(65, 2);
    doc.renderer = Some(crate::plugins::Registry::bundled().renderer().unwrap());
    doc.try_add_layer().unwrap();
    let group = doc
        .group_create(&[GroupItem::layer(1)], Some("Sketch".into()), None)
        .unwrap();
    let mask = doc.create_mask(MaskOwner::Layer { id: 1 }, 192).unwrap();
    doc.set_layer_selection(&[1, 2], Some(1)).unwrap();
    doc.set_mask_target(PaintTarget::Mask { id: mask }).unwrap();
    consume_initial(&mut doc);
    let before = doc.composition();
    let generation = doc.groups_revision();
    doc.group_set(
        group,
        Some("衣装".into()),
        Some(true),
        Some(255),
        None,
        None,
    )
    .unwrap();
    assert_ne!(generation, doc.groups_revision());
    let mut item = doc.mask_state().items[0].clone();
    item.linked = false;
    assert!(doc.update_mask_metadata(item).unwrap());
    doc.select_layer(0);
    let after = doc.composition();
    doc.undo();
    assert_eq!(doc.mask_state().target, PaintTarget::Mask { id: mask });
    assert_eq!(doc.selected_layer_ids(), [1, 2]);
    doc.undo();
    assert_eq!(doc.composition(), before);
    doc.redo();
    doc.redo();
    assert_eq!(doc.composition(), after);
    assert_no_image_work(&mut doc);
    assert!(doc
        .group_set(group, Some(" ".into()), None, None, None, None)
        .is_err());
    assert_eq!(doc.composition(), after);
    doc.group_set(group, Some("Color".into()), None, Some(99), None, None)
        .unwrap();
    assert_eq!(doc.take_display_damage(false).regions(), &[[0, 0, 65, 2]]);
    assert!(doc.replay_tiles.is_empty());
    assert!(doc.replay_mask_tiles.is_empty());
}
