//! Take a soft silhouette from flats while shading on another layer.
use super::{
    editing_tests::{call, check, session},
    *,
};
use serde_json::json;

const SELECT: &str = "selection.layer_alpha";
fn layers() -> Session {
    let mut s = session();
    call(&mut s, "layer.fill_color", json!({"color":"#f0902080"}));
    call(&mut s, "layer.add", json!({}));
    call(&mut s, "layer.fill_color", json!({"color":"#c67e5540"}));
    call(&mut s, "layer.add", json!({}));
    s
}
fn expect(s: &Session, value: u8) {
    assert_eq!(
        s.doc.selection().current.as_ref().unwrap().coverage(),
        &[value; 96]
    );
}

#[test]
fn raw_sources_keep_the_paint_target_and_one_undo_even_under_masks_and_controllers() {
    let mut s = layers();
    let ink = call(
        &mut s,
        "mask.create",
        json!({"owner":{"kind":"layer","id":1}}),
    )["mask_id"]
        .as_u64()
        .unwrap();
    call(&mut s, "mask.fill", json!({"mask_id":ink,"value":0}));
    call(
        &mut s,
        "layer.set",
        json!({"layer_id":1,"visible":false,"pixel_locked":true,"opacity":0}),
    );
    call(
        &mut s,
        "adjustment.create",
        json!({
            "node_type":"compositing.filter","parameters":{"filter":"invert","amount":0.5},
            "target_layer_ids":[1,2]
        }),
    );
    call(
        &mut s,
        "layer.selection.set",
        json!({"layer_ids":[2,3],"active_layer_id":3}),
    );
    let target = call(
        &mut s,
        "mask.create",
        json!({"owner":{"kind":"layer","id":3}}),
    )["mask_id"]
        .as_u64()
        .unwrap();
    call(
        &mut s,
        "mask.target",
        json!({"target":{"kind":"mask","id":target}}),
    );
    let before = s.doc.composition();
    let active = s.doc.active;
    let painting = s.doc.mask_state().target;
    let revision = s.revision;
    let events = s.replay_journal(false).unwrap().entries.len();
    let original = s
        .doc
        .layers
        .iter()
        .map(|l| l.pixels.clone())
        .collect::<Vec<_>>();
    let result = call(&mut s, SELECT, json!({"layer_ids":[2,1]}));
    assert_eq!(
        result,
        json!({"layer_ids":[2,1],"mode":"replace","revision":revision+1})
    );
    assert_eq!(s.revision, revision + 1);
    assert_eq!(s.replay_journal(false).unwrap().entries.len(), events + 1);
    expect(&s, 128);
    assert_eq!(s.doc.active, active);
    assert_eq!(s.doc.mask_state().target, painting);
    assert_eq!(s.doc.selected_layer_ids(), [2, 3]);
    for (layer, before) in s.doc.layers.iter().zip(&original) {
        assert_eq!(&layer.pixels, before);
    }
    let after = s.doc.composition();
    let mut restored = crate::engine::Document::new(1, 1);
    s.replay_journal(false)
        .unwrap()
        .state
        .restore_document(&mut restored);
    assert_eq!(restored.composition(), after);
    assert!(restored.renderer.is_none());
    call(&mut s, "history.undo", json!({}));
    assert_eq!(s.doc.composition(), before);
    call(&mut s, "history.redo", json!({}));
    assert_eq!(s.doc.composition(), after);
    check(&mut s);
}

#[test]
fn use_the_soft_selection_once_for_shading_and_reselect_across_operations() {
    let mut s = layers();
    for (ids, mode, alpha) in [
        (vec![1, 2], "replace", 128),
        (vec![2], "subtract", 64),
        (vec![1], "add", 128),
        (vec![2], "intersect", 64),
    ] {
        call(&mut s, SELECT, json!({"layer_ids":ids,"mode":mode}));
        expect(&s, alpha);
    }
    call(&mut s, "layer.fill_color", json!({"color":"#295ea1"}));
    assert!(s.doc.layers[2].pixels.iter().all(|&p| p == 0x40295ea1));
    call(&mut s, "selection.deselect", json!({}));
    call(&mut s, "selection.reselect", json!({}));
    expect(&s, 64);
    assert_eq!(call(&mut s, SELECT, json!({}))["layer_ids"], json!([3]));
    check(&mut s);
}

#[test]
fn bad_sources_empty_results_and_live_contacts_preserve_the_old_selection() {
    let mut s = layers();
    call(&mut s, "selection.all", json!({}));
    let before = s.doc.composition();
    let revision = s.revision;
    let history = s.doc.history_bytes();
    for bad in [
        json!({}),
        json!({"layer_ids":[]}),
        json!({"layer_ids":[1,1]}),
        json!({"layer_ids":[0]}),
        json!({"layer_ids":[1,99]}),
        json!({"layer_ids":[1.25]}),
        json!({"layer_ids":[1],"mode":"multiply"}),
        json!({"layer_ids":[3],"mode":"intersect"}),
    ] {
        assert!(s.apply(Action::new(SELECT, bad)).is_err());
        assert_eq!(s.doc.composition(), before);
        assert_eq!(s.doc.history_bytes(), history);
        assert_eq!(s.revision, revision);
    }
    call(
        &mut s,
        "canvas.pointer",
        json!({"phase":"down","x":1,"y":1,"pressure":0.6,"pen":true,"time":1}),
    );
    let state = s.state();
    assert_eq!(
        s.apply(Action::new(SELECT, json!({"layer_ids":[1]})))
            .unwrap_err()
            .code,
        "stroke_active"
    );
    assert_eq!(s.state(), state);
    assert!(s.is_drawing());
    call(
        &mut s,
        "canvas.pointer",
        json!({"phase":"up","x":8,"y":2,"pressure":0.4,"pen":true,"time":12}),
    );
    check(&mut s);
}

#[test]
fn layer_alpha_is_an_atomic_workflow_node_and_restores_prior_state_on_failure() {
    let mut s = layers();
    let graph = json!({"version":1,"nodes":[
        {"id":1,"type":"action.selection.layer_alpha","position":[0,0],"parameters":{"layer_ids":[1,2]}}
    ],"edges":[]});
    call(&mut s, "workflow.set", json!({"graph":graph}));
    assert!(s.doc.selection().current.is_none());
    call(
        &mut s,
        "workflow.run",
        json!({"atomic":true,"dry_run":true}),
    );
    assert!(s.doc.selection().current.is_none());
    assert_eq!(
        call(&mut s, "workflow.run", json!({"atomic":true}))["ok"],
        true
    );
    expect(&s, 128);
    let before = s.doc.composition();
    let history = s.doc.history_bytes();
    let revision = s.revision;
    let report = call(
        &mut s,
        "pipeline.run",
        json!({"atomic":true,"steps":[
            {"id":"soften","action":SELECT,"args":{"layer_ids":[2],"mode":"subtract"}},
            {"id":"gone","action":SELECT,"args":{"layer_ids":[99]}}
        ]}),
    );
    assert_eq!(report["rolled_back"], true);
    assert_eq!(s.revision, revision);
    assert_eq!(s.doc.history_bytes(), history);
    assert_eq!(s.doc.composition(), before);
    check(&mut s);
}
