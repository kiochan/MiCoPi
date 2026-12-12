//! Shared-owner Liquify drafts, publication and verified outcome regression gates.
use super::editing_tests::{call, check, session};
use super::*;
use crate::{
    engine::{
        raster_masks::SamplePlane,
        selection::{Mask, SelectionState},
    },
    plugins::liquify::{Draft, Push, Request},
};
use micopi_plugin_api as abi;
use serde_json::{json, Value};
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};

fn fixture() -> Session {
    let mut s = session();
    call(&mut s, "layer.add", json!({}));
    call(&mut s, "layer.add", json!({}));
    for (i, layer) in s.doc.layers.iter_mut().enumerate() {
        layer.pixels = (0..96)
            .map(|p| 0xff000000 | ((p * 3791 + i * 21761) as u32 & 0xffffff))
            .collect();
    }
    // Direct fixture writes bypass native dirty-tile publication. Seed the
    // journal with these source words before testing rollback or outcome restore.
    for index in 0..s.doc.layers.len() {
        s.doc.replay_tiles.insert((index, 0));
    }
    s.doc.invalidate();
    s.replay_boundary().unwrap();
    let id = call(
        &mut s,
        "mask.create",
        json!({"owner":{"kind":"layer","id":1},"select":false}),
    )["mask_id"]
        .as_u64()
        .unwrap();
    s.doc
        .replace_mask_plane(
            id,
            SamplePlane::Dense((0..96).map(|i| (i * 37) as u8).collect()),
        )
        .unwrap();
    call(
        &mut s,
        "mask.create",
        json!({"owner":{"kind":"layer","id":2},"select":false}),
    );
    call(&mut s, "mask.set", json!({"mask_id":2,"linked":false}));
    s.doc
        .set_selection(SelectionState {
            current: Some(Mask::new(12, 8, vec![0; 96]).unwrap()),
            previous: Some(Mask::new(12, 8, vec![79; 96]).unwrap()),
        })
        .unwrap();
    s.replay_boundary().unwrap();
    let last = s.replay_journal(false).unwrap().entries.len() - 1;
    assert!(s
        .replay_preview(last, false)
        .unwrap()
        .matches_document(&s.doc));
    s
}
fn request(s: &Session) -> Request {
    serde_json::from_value(json!({"document_identity":s.doc.identity,"document_revision":s.revision,"layer_ids":[2,1],"spacing":1,"method":"bilinear","steps":[[{"x":5.,"y":4.,"dx":1.2,"dy":0.4,"radius":4.,"strength":0.8}],[{"x":6.,"y":4.,"dx":-0.5,"dy":0.8,"radius":4.,"strength":0.7}]]})).unwrap()
}
fn raw(s: &Session) -> Value {
    json!({"layers":s.doc.layers.iter().map(|l|l.pixels.clone()).collect::<Vec<_>>(),"masks":s.doc.mask_state().items.iter().map(|m|(m.id,(0..96).map(|i|s.doc.mask_plane(m.id).unwrap().sample(i)).collect::<Vec<_>>())).collect::<Vec<_>>(),"selection":s.doc.selection(),"recipe":s.doc.last_transform(),"active":s.doc.active})
}

#[test]
fn multi_owner_liquify_preview_apply_one_undo_redo_and_outcome_restore_exact_raw_owners() {
    let mut s = fixture();
    let r = request(&s);
    let before = raw(&s);
    let state = s.state();
    let history = s.doc.history_bytes();
    let entries = s.replay_journal(false).unwrap().entries.len();
    let untouched = s.doc.layers[2].pixels.as_ptr();
    let plan = call(&mut s, "canvas.liquify.plan", json!(r));
    assert_eq!(plan["layer_ids"], json!([2, 1]));
    assert_eq!(plan["mask_ids"], json!([1]));
    let draft = Draft::begin(&s, r.clone()).unwrap();
    let expected = draft.preview(&s).unwrap();
    drop(draft);
    let png = call(&mut s, "canvas.liquify.preview", json!(r));
    assert_eq!(raw(&s), before);
    assert_eq!(s.state(), state);
    assert_eq!(s.doc.history_bytes(), history);
    assert_eq!(s.replay_journal(false).unwrap().entries.len(), entries);
    let encoded =
        png_io::encode(12, 8, expected.into_iter(), s.doc.info().export_density()).unwrap();
    assert_eq!(png["data"], codec::base64(&encoded));
    let apply: Action = serde_json::from_value(png["apply"].clone()).unwrap();
    s.apply(apply).unwrap();
    let after = raw(&s);
    assert_ne!(after["layers"][0], before["layers"][0]);
    assert_ne!(after["layers"][1], before["layers"][1]);
    assert_eq!(after["layers"][2], before["layers"][2]);
    assert_eq!(s.doc.layers[2].pixels.as_ptr(), untouched);
    assert_eq!(after["selection"], before["selection"]);
    assert_eq!(after["recipe"], before["recipe"]);
    assert_eq!(after["masks"][1], before["masks"][1]);
    assert_eq!(s.revision, r.document_revision + 1);
    assert_eq!(s.replay_journal(false).unwrap().entries.len(), entries + 1);
    check(&mut s);
    let end = s.replay_journal(false).unwrap().entries.len() - 1;
    let outcome = s.replay_preview(end, false).unwrap();
    let mut restored = crate::engine::Document::new(1, 1);
    outcome.restore_document(&mut restored);
    assert!(restored.renderer.is_none());
    assert_eq!(restored.composition(), s.doc.composition());
    assert_eq!(restored.composite, s.doc.composite);
    for i in 0..restored.layers.len() {
        assert_eq!(restored.layers[i].pixels, s.doc.layers[i].pixels);
    }
    for m in &restored.mask_state().items {
        assert_eq!(
            (0..96)
                .map(|i| restored.mask_plane(m.id).unwrap().sample(i))
                .collect::<Vec<_>>(),
            (0..96)
                .map(|i| s.doc.mask_plane(m.id).unwrap().sample(i))
                .collect::<Vec<_>>()
        );
    }
    call(&mut s, "history.undo", json!({}));
    assert_eq!(raw(&s), before);
    check(&mut s);
    call(&mut s, "history.redo", json!({}));
    assert_eq!(raw(&s), after);
    check(&mut s);
}
#[test]
fn typed_liquify_draft_is_cancelable_and_stale_or_invalid_steps_preserve_source() {
    let mut s = fixture();
    let mut r = request(&s);
    r.steps.clear();
    let before = raw(&s);
    let history = s.doc.history_bytes();
    let mut draft = Draft::begin(&s, r.clone()).unwrap();
    let bad = Push {
        x: 5.,
        y: 4.,
        dx: 10.,
        dy: 0.,
        radius: 4.,
        strength: 1.,
    };
    assert!(draft.push(&s, &[bad]).is_err());
    let good = Push { dx: 1., ..bad };
    draft.push(&s, &[good]).unwrap();
    let _ = draft.preview(&s).unwrap();
    drop(draft);
    assert_eq!(raw(&s), before);
    assert_eq!(s.doc.history_bytes(), history);
    let mut stale = Draft::begin(&s, r.clone()).unwrap();
    call(
        &mut s,
        "layer.rename",
        json!({"layer_id":1,"name":"Changed source"}),
    );
    assert!(stale.push(&s, &[good]).is_err());
    assert!(stale.preview(&s).is_err());
    assert!(s.apply(r.apply_action()).is_err());
    let mut locked = request(&s);
    call(
        &mut s,
        "layer.set",
        json!({"layer_id":1,"position_locked":true}),
    );
    locked.document_revision = s.revision;
    assert!(s.apply(locked.apply_action()).is_err());
    assert_eq!(raw(&s), before);
}
static CALLS: AtomicUsize = AtomicUsize::new(0);
unsafe extern "C" fn fail_second(
    _: *const std::ffi::c_void,
    _: u32,
    _: *const abi::Pixels,
    out: *mut abi::Pixels,
) -> i32 {
    if CALLS.fetch_add(1, Ordering::SeqCst) == 0 {
        (*out).data.write(0xff123456);
        abi::OK
    } else {
        (*out).data.write(0xffabcdef);
        abi::ERROR
    }
}
#[test]
fn missing_capability_and_late_owner_sampling_failure_publish_nothing() {
    let mut s = fixture();
    let r = request(&s);
    let before = raw(&s);
    let public = s.state();
    let history = s.doc.history_bytes();
    let native = Arc::get_mut(s.registry.native_plugins.get_mut("painting").unwrap()).unwrap();
    let original = native.replace_liquify_for_test(None).unwrap();
    assert!(s.apply(r.apply_action()).is_err());
    assert_eq!(raw(&s), before);
    assert_eq!(s.state(), public);
    let mut broken = original;
    broken.pixels = Some(fail_second);
    Arc::get_mut(s.registry.native_plugins.get_mut("painting").unwrap())
        .unwrap()
        .replace_liquify_for_test(Some(broken));
    CALLS.store(0, Ordering::SeqCst);
    assert!(s.apply(r.apply_action()).is_err());
    assert_eq!(CALLS.load(Ordering::SeqCst), 2);
    assert_eq!(raw(&s), before);
    assert_eq!(s.state(), public);
    assert_eq!(s.doc.history_bytes(), history);
    Arc::get_mut(s.registry.native_plugins.get_mut("painting").unwrap())
        .unwrap()
        .replace_liquify_for_test(Some(original));
    check(&mut s);
}

#[test]
fn liquify_post_publication_render_failure_restores_raw_history_and_surface() {
    let mut s = fixture();
    let r = request(&s);
    let _ = codec::png(&mut s.doc).unwrap();
    let renderer = Arc::new(super::owner_affine_tests::FailRender {
        native: s.doc.renderer.as_ref().unwrap().clone(),
        armed: std::cell::Cell::new(true),
        failures: std::cell::Cell::new(0),
    });
    s.doc.renderer = Some(renderer.clone());
    let before = raw(&s);
    let public = s.state();
    let history = s.doc.history_bytes();
    let surface = s.doc.composite.clone();
    assert!(s.apply(r.apply_action()).is_err());
    assert_eq!(renderer.failures.get(), 1);
    assert_eq!(raw(&s), before);
    assert_eq!(s.state(), public);
    assert_eq!(s.doc.history_bytes(), history);
    assert_eq!(s.doc.composite, surface);
    check(&mut s);
}

#[test]
fn liquify_dialog_defaults_to_selection_and_rejects_bad_explicit_targets() {
    let mut s = fixture();
    call(
        &mut s,
        "layer.selection.set",
        json!({"layer_ids":[1,3],"active_layer_id":3}),
    );
    let rev = s.revision;
    let before = s.doc.composition();
    s.runtime = "headless";
    assert_eq!(
        s.apply(Action::new("canvas.liquify.open", json!({"layer_ids":[2]})))
            .unwrap_err()
            .code,
        "ui_unavailable"
    );
    s.runtime = "desktop";
    let pending = s.ui_effects.len();
    for targets in [
        json!([]),
        json!(null),
        json!([1, 1]),
        json!([999]),
        json!([1, 2.5]),
    ] {
        assert!(s
            .apply(Action::new(
                "canvas.liquify.open",
                json!({"layer_ids":targets})
            ))
            .is_err());
        assert_eq!(s.ui_effects.len(), pending);
    }
    for (args, targets) in [
        (json!({}), json!([1, 3])),
        (json!({"layer_ids":[2]}), json!([2])),
    ] {
        assert_eq!(call(&mut s, "canvas.liquify.open", args)["queued"], true);
        let effect = s.ui_effects.pop_back().unwrap();
        assert_eq!(effect["request"]["layer_ids"], targets);
        assert_eq!(effect["request"]["document_revision"], rev);
    }
    assert_eq!(s.doc.composition(), before);
    assert_eq!(s.revision, rev);
    assert_eq!(s.doc.selected_layer_ids(), [1, 3]);
}

#[test]
fn liquify_plan_observes_live_contact_while_preview_apply_and_open_preserve_it() {
    let mut s = fixture();
    let p = Pointer {
        phase: PointerPhase::Down,
        x: 3.,
        y: 3.,
        pressure: 0.4,
        time: 100,
        pen: true,
        eraser: false,
        tool_override: Some(ToolKind::Brush),
        view_x: Some(30.),
        view_y: Some(30.),
    };
    s.pointer(p).unwrap();
    let r = request(&s);
    let before = raw(&s);
    let public = s.state();
    assert_eq!(
        call(&mut s, "canvas.liquify.plan", json!(r))["contact_active"],
        true
    );
    for (id, args) in [
        ("canvas.liquify", json!(r)),
        ("canvas.liquify.preview", json!(r)),
        ("canvas.liquify.open", json!({})),
        ("canvas.liquify.open", json!({"layer_ids":[2]})),
    ] {
        assert_eq!(
            s.apply(Action::new(id, args)).unwrap_err().code,
            "stroke_active"
        );
        assert!(s.stroke.active() && s.pointer_checkpoint.is_some());
        assert_eq!(raw(&s), before);
        assert_eq!(s.state(), public);
    }
    s.pointer(Pointer {
        phase: PointerPhase::Up,
        time: 116,
        ..p
    })
    .unwrap();
    check(&mut s);
}

#[test]
fn liquify_batch_and_incremental_sampling_match_with_reused_inline_transcript() {
    let s = fixture();
    let mut r = request(&s);
    r.steps.clear();
    let before = raw(&s);
    let mut batch = Draft::begin(&s, r.clone()).unwrap();
    let mut incremental = Draft::begin(&s, r.clone()).unwrap();
    let pointer = batch.request.steps.as_ptr();
    let capacity = batch.request.steps.capacity();
    assert!(capacity >= 8192);
    let arms = [
        Push {
            x: 3.,
            y: 3.,
            dx: 0.25,
            dy: 0.125,
            radius: 4.,
            strength: 0.1,
        },
        Push {
            x: 9.,
            y: 3.,
            dx: -0.25,
            dy: 0.125,
            radius: 4.,
            strength: 0.1,
        },
    ];
    for _ in 0..32 {
        batch.push_deferred(&s, &arms).unwrap();
        incremental.push(&s, &arms).unwrap();
        assert_eq!(batch.request.steps.as_ptr(), pointer);
        assert_eq!(batch.request.steps.capacity(), capacity);
    }
    assert!(batch.preview(&s).is_err());
    batch.flush(&s).unwrap();
    assert_eq!(batch.preview(&s).unwrap(), incremental.preview(&s).unwrap());
    assert_eq!(json!(batch.request.steps), json!(vec![arms.to_vec(); 32]));
    batch.reset(&s).unwrap();
    assert!(batch.request.steps.is_empty());
    assert_eq!(batch.request.steps.as_ptr(), pointer);
    assert_eq!(batch.request.steps.capacity(), capacity);
    assert_eq!(
        batch.preview(&s).unwrap(),
        Draft::begin(&s, r).unwrap().preview(&s).unwrap()
    );
    assert_eq!(raw(&s), before);
}

fn finish_liquify_history(draft: &mut Draft, s: &Session) -> Result<(), String> {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(8);
    while draft.history_pending() {
        if draft.poll_history(s)? {
            break;
        }
        assert!(
            std::time::Instant::now() < end,
            "Liquify history did not finish"
        );
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    Ok(())
}

#[test]
fn sparse_liquify_previews_follow_batched_symmetry_masks_adjustments_and_history() {
    use crate::plugins::liquify::Direction::{Redo, Undo};
    const W: usize = 192;
    const H: usize = 96;
    let mut s = session();
    call(&mut s, "canvas.new", json!({"width":W,"height":H}));
    call(&mut s, "layer.add", json!({}));
    call(
        &mut s,
        "mask.create",
        json!({"owner":{"kind":"layer","id":2},"select":false}),
    );
    call(
        &mut s,
        "adjustment.create",
        json!({"node_type":"compositing.filter","parameters":{"filter":"invert","amount":1},"target_layer_ids":[1,2]}),
    );
    for (i, layer) in s.doc.layers.iter_mut().enumerate() {
        for (p, value) in layer.pixels.iter_mut().enumerate() {
            *value = 0xff000000 | ((p * 1307 + i * 71357) as u32 & 0xffffff);
        }
    }
    let mut metadata = s.doc.mask_state().items[0].clone();
    metadata.density = 215;
    metadata.feather_radius_px = 3;
    let mask_id = metadata.id;
    s.doc.update_mask_metadata(metadata).unwrap();
    s.doc
        .replace_mask_plane(
            mask_id,
            SamplePlane::Dense((0..W * H).map(|p| (p * 71) as u8).collect()),
        )
        .unwrap();
    s.doc.invalidate();
    s.doc.compose();
    let mut r = request(&s);
    r.steps.clear();
    let mut draft = Draft::begin(&s, r).unwrap().enable_history().unwrap();
    let mut actual = draft.preview_frame(&s, false).unwrap().pixels;
    assert_eq!(actual, s.doc.composite);
    let initial = actual.clone();
    draft.preview_presented();
    draft.start_gesture();
    for x in [10., 14., 19.] {
        let p = Push {
            x,
            y: 25.,
            dx: 2.,
            dy: -1.,
            radius: 5.,
            strength: 0.8,
        };
        draft
            .push(
                &s,
                &[
                    p,
                    Push {
                        x: W as f32 - x,
                        dx: -p.dx,
                        ..p
                    },
                ],
            )
            .unwrap();
    }
    let refresh = |draft: &mut Draft, actual: &mut Vec<u32>| {
        let frame = draft.preview_frame(&s, true).unwrap();
        assert!(frame.pixels.len() < W * H / 2);
        assert!(frame.patches().count() >= 2);
        for ([x, y, right, _], patch) in frame.patches() {
            for (dy, row) in patch.chunks_exact(right - x).enumerate() {
                let at = (y + dy) * W;
                actual[at + x..at + right].copy_from_slice(row);
            }
        }
        assert_eq!(*actual, draft.preview(&s).unwrap());
        draft.preview_presented();
    };
    refresh(&mut draft, &mut actual);
    assert_ne!(actual, initial);
    let changed = actual.clone();
    for (direction, expected) in [(Undo, &initial), (Redo, &changed)] {
        draft.start_history_step(&s, direction).unwrap();
        finish_liquify_history(&mut draft, &s).unwrap();
        refresh(&mut draft, &mut actual);
        assert_eq!(&actual, expected);
    }
    // Both removing the feathered owner and adding it back must include
    // its full halo without turning these distant arms into a full frame.
    for ids in [vec![1], vec![2, 1]] {
        assert!(draft.retarget_layers(&s, ids).unwrap());
        refresh(&mut draft, &mut actual);
        let cold = Draft::begin(&s, draft.request.clone()).unwrap();
        assert_eq!(cold.preview(&s).unwrap(), actual);
    }
    assert_eq!(actual, changed);
    draft.reset(&s).unwrap();
    assert_eq!(draft.preview_frame(&s, true).unwrap().pixels, initial);
    assert_eq!(s.doc.composite, initial);
}

#[test]
fn liquify_review_preserves_draft_history_and_commits_only_the_revised_set() {
    use crate::plugins::liquify::Direction::{Redo, Undo};
    let mut s = fixture();
    call(
        &mut s,
        "layer.links.set",
        json!({"layer_ids":[1,2],"linked":true}),
    );
    let before = raw(&s);
    let history = s.doc.history_bytes();
    let revision = s.revision;
    let entries = s.replay_journal(false).unwrap().entries.len();
    let mut r = request(&s);
    r.layer_ids = vec![2];
    let steps = std::mem::take(&mut r.steps);
    let mut draft = Draft::begin(&s, r).unwrap().enable_history().unwrap();
    let slot = draft.request.steps.as_ptr();
    for step in &steps {
        draft.start_gesture();
        draft.push(&s, step).unwrap();
    }
    draft.start_history_step(&s, Undo).unwrap();
    assert!(draft.retarget_layers(&s, vec![1, 3]).is_err());
    finish_liquify_history(&mut draft, &s).unwrap();
    let transcript = json!(draft.request.steps);
    for ids in [vec![2, 1, 3], vec![1, 3], vec![3, 1]] {
        assert!(draft.retarget_layers(&s, ids.clone()).unwrap());
        assert_eq!(draft.scope.layer_ids(), ids);
        assert_eq!(draft.scope.mask_ids(), &[1]);
        assert!(!draft.retarget_layers(&s, ids).unwrap());
        let cold = Draft::begin(&s, draft.request.clone()).unwrap();
        assert_eq!(draft.preview(&s).unwrap(), cold.preview(&s).unwrap());
        assert_eq!(draft.request.steps.as_ptr(), slot);
        assert_eq!(json!(draft.request.steps), transcript);
        assert!(draft.can_step(Undo) && draft.can_step(Redo));
    }
    draft.start_history_step(&s, Redo).unwrap();
    finish_liquify_history(&mut draft, &s).unwrap();
    assert_eq!(json!(draft.request.steps), json!(steps));
    let preview = draft.preview(&s).unwrap();
    assert_eq!(
        preview,
        Draft::begin(&s, draft.request.clone())
            .unwrap()
            .preview(&s)
            .unwrap()
    );
    assert_eq!(raw(&s), before);
    assert_eq!(s.doc.history_bytes(), history);
    assert_eq!(s.revision, revision);
    assert_eq!(s.replay_journal(false).unwrap().entries.len(), entries);
    let result = s.apply(draft.request.apply_action()).unwrap();
    assert_eq!(result["result"]["layer_ids"], json!([3, 1]));
    assert_eq!(s.revision, revision + 1);
    let after = raw(&s);
    assert_ne!(before["layers"][0], after["layers"][0]);
    assert_eq!(before["layers"][1], after["layers"][1]);
    assert_ne!(before["layers"][2], after["layers"][2]);
    assert_ne!(before["masks"][0], after["masks"][0]);
    assert_eq!(before["masks"][1], after["masks"][1]);
    assert_eq!(before["selection"], after["selection"]);
    assert_eq!(s.replay_journal(false).unwrap().entries.len(), entries + 1);
    call(&mut s, "history.undo", json!({}));
    assert_eq!(raw(&s), before);
    call(&mut s, "history.redo", json!({}));
    assert_eq!(raw(&s), after);
    check(&mut s);
}

#[test]
fn rejected_liquify_targets_keep_the_previous_pixels_and_exact_request() {
    let mut s = fixture();
    call(
        &mut s,
        "layer.set",
        json!({"layer_id":3,"position_locked":true}),
    );
    let r = request(&s);
    let mut draft = Draft::begin(&s, r.clone()).unwrap();
    let before = raw(&s);
    let preview = draft.preview(&s).unwrap();
    for ids in [vec![], vec![1, 1], vec![1, 999], vec![1, 3]] {
        assert!(draft.retarget_layers(&s, ids).is_err());
        assert_eq!(json!(draft.request), json!(r));
        assert_eq!(draft.preview(&s).unwrap(), preview);
        assert_eq!(raw(&s), before);
    }
    assert!(draft.push_deferred(&s, &r.steps[0]).unwrap());
    assert!(draft.retarget_layers(&s, vec![1]).is_err());
    draft.flush(&s).unwrap();
    assert!(draft.retarget_layers(&s, vec![1]).unwrap());
    call(&mut s, "layer.rename", json!({"layer_id":1,"name":"New"}));
    assert!(draft.retarget_layers(&s, vec![1, 2]).is_err());
    assert_eq!(draft.request.layer_ids, vec![1]);
    assert_eq!(draft.request.document_revision, r.document_revision);
}

#[test]
fn liquify_history_groups_joint_pushes_preserves_redo_on_taps_and_commits_only_the_chosen_prefix() {
    use crate::plugins::liquify::Direction::{Redo, Undo};
    let mut s = fixture();
    // Keep the unbound opaque top layer from hiding both sampled owners.
    call(&mut s, "layer.set", json!({"layer_id":3,"visible":false}));
    let mut r = request(&s);
    let moves = std::mem::take(&mut r.steps);
    let before = raw(&s);
    let history = s.doc.history_bytes();
    let revision = s.revision;
    let events = s.replay_journal(false).unwrap().entries.len();
    let mut d = Draft::begin(&s, r.clone())
        .unwrap()
        .enable_history()
        .unwrap();
    let storage = d.request.steps.as_ptr();
    let original = d.preview(&s).unwrap();
    assert!(!d.can_step(Undo) && !d.can_step(Redo));
    d.start_gesture();
    for step in &moves {
        d.push(&s, step).unwrap();
    }
    let first = d.preview(&s).unwrap();
    let first_steps = json!(d.request.steps);
    let expected_request = d.request.clone();
    d.start_gesture();
    let arm = moves[0][0];
    let mirrored = Push {
        x: 12. - arm.x,
        dx: -arm.dx,
        ..arm
    };
    d.push(&s, &[arm, mirrored]).unwrap();
    let second = d.preview(&s).unwrap();
    let second_steps = json!(d.request.steps);
    assert_ne!(first, second);
    for (direction, expected) in [
        (Undo, &first),
        (Undo, &original),
        (Redo, &first),
        (Redo, &second),
        (Undo, &first),
    ] {
        let saved = json!(d.request);
        assert!(d.can_step(direction));
        d.start_history_step(&s, direction).unwrap();
        assert_eq!(json!(d.request), saved);
        assert!(d.history_pending() && !d.is_released());
        assert!(!d.can_step(Undo) && !d.can_step(Redo));
        assert!(d.reset(&s).is_err());
        assert!(d.push(&s, &[arm]).is_err());
        assert!(d.preview(&s).is_err());
        finish_liquify_history(&mut d, &s).unwrap();
        assert_eq!(d.request.steps.as_ptr(), storage);
        assert_eq!(&d.preview(&s).unwrap(), expected);
        let rebuilt = Draft::begin(&s, d.request.clone()).unwrap();
        assert_eq!(d.preview(&s).unwrap(), rebuilt.preview(&s).unwrap());
        assert_eq!(raw(&s), before);
        if d.request.steps.len() == 2 {
            assert_eq!(json!(d.request.steps), first_steps);
        }
        if d.request.steps.len() == 3 {
            assert_eq!(json!(d.request.steps), second_steps);
        }
    }
    d.start_gesture();
    d.push(
        &s,
        &[Push {
            strength: 0.,
            ..arm
        }],
    )
    .unwrap();
    assert!(d.can_step(Redo));
    d.release_working_set();
    assert!(d.is_released());
    d.restore_working_set(&s).unwrap();
    assert!(d.can_step(Redo));
    d.start_gesture();
    d.push(&s, &[Push { dx: -0.8, ..arm }]).unwrap();
    assert!(!d.can_step(Redo));
    d.start_history_step(&s, Undo).unwrap();
    finish_liquify_history(&mut d, &s).unwrap();
    assert_eq!(json!(d.request), json!(expected_request));
    assert_eq!(s.doc.history_bytes(), history);
    assert_eq!(s.revision, revision);
    assert_eq!(s.replay_journal(false).unwrap().entries.len(), events);

    let action = d.request.apply_action();
    d.release_working_set();
    s.apply(action).unwrap();
    let after = raw(&s);
    assert_ne!(before, after);
    assert_eq!(s.doc.composite, first);
    assert_eq!(s.revision, revision + 1);
    assert_eq!(s.replay_journal(false).unwrap().entries.len(), events + 1);
    call(&mut s, "history.undo", json!({}));
    assert_eq!(raw(&s), before);
    call(&mut s, "history.redo", json!({}));
    assert_eq!(raw(&s), after);
    check(&mut s);
}

#[test]
fn liquify_history_rejects_stale_results_and_can_discard_a_running_field() {
    use crate::plugins::liquify::Direction::{Redo, Undo};
    let mut s = fixture();
    let mut r = request(&s);
    let steps = std::mem::take(&mut r.steps);
    let mut d = Draft::begin(&s, r).unwrap().enable_history().unwrap();
    for step in &steps {
        d.start_gesture();
        d.push(&s, step).unwrap();
    }
    let accepted = json!(d.request);
    d.start_history_step(&s, Undo).unwrap();
    let original = s.doc.mask_state().items[0].clone();
    let mut unlinked = original.clone();
    unlinked.linked = false;
    s.doc.update_mask_metadata(unlinked).unwrap();
    assert!(finish_liquify_history(&mut d, &s).is_err());
    assert_eq!(json!(d.request), accepted);
    assert!(d.is_released());
    s.doc.update_mask_metadata(original).unwrap();
    d.restore_working_set(&s).unwrap();
    d.start_history_step(&s, Undo).unwrap();
    d.release_working_set();
    assert!(!d.history_pending() && d.is_released());
    assert_eq!(json!(d.request), accepted);
    d.restore_working_set(&s).unwrap();
    d.reset(&s).unwrap();
    assert!(!d.can_step(Undo) && !d.can_step(Redo));
    for step in &steps {
        d.start_gesture();
        d.push(&s, step).unwrap();
    }
    d.start_history_step(&s, Undo).unwrap();
    call(
        &mut s,
        "layer.rename",
        json!({"layer_id":1,"name":"changed"}),
    );
    let before = raw(&s);
    assert!(d.poll_history(&s).is_err());
    assert!(d.is_released());
    assert_eq!(json!(d.request), accepted);
    assert!(d.restore_working_set(&s).is_err());
    assert_eq!(raw(&s), before);
}

#[test]
fn liquify_history_worker_error_keeps_the_accepted_transcript_for_preview_retry() {
    use crate::plugins::liquify::Direction::Undo;
    unsafe extern "C" fn fail_clear(_: *mut std::ffi::c_void) -> i32 {
        abi::ERROR
    }
    let mut s = fixture();
    let mut r = request(&s);
    let steps = std::mem::take(&mut r.steps);
    let plugin = Arc::get_mut(s.registry.native_plugins.get_mut("painting").unwrap()).unwrap();
    let original = plugin.replace_liquify_for_test(None).unwrap();
    let mut api = original;
    api.clear = Some(fail_clear);
    plugin.replace_liquify_for_test(Some(api));
    let before = raw(&s);
    let mut d = Draft::begin(&s, r).unwrap().enable_history().unwrap();
    for step in &steps {
        d.start_gesture();
        d.push(&s, step).unwrap();
    }
    let preview = d.preview(&s).unwrap();
    let intent = json!(d.request);
    d.start_history_step(&s, Undo).unwrap();
    assert!(finish_liquify_history(&mut d, &s).is_err());
    assert!(d.is_released());
    assert_eq!(json!(d.request), intent);
    assert_eq!(raw(&s), before);
    Arc::get_mut(s.registry.native_plugins.get_mut("painting").unwrap())
        .unwrap()
        .replace_liquify_for_test(Some(original));
    d.restore_working_set(&s).unwrap();
    assert_eq!(d.preview(&s).unwrap(), preview);
    d.start_history_step(&s, Undo).unwrap();
    finish_liquify_history(&mut d, &s).unwrap();
    assert_eq!(d.request.steps.len(), 1);
    assert_eq!(raw(&s), before);
}

#[test]
fn released_liquify_intent_restores_only_explicitly_and_rejects_stale_sources() {
    let mut s = fixture();
    let r = request(&s);
    let mut draft = Draft::begin(&s, r).unwrap();
    let expected = draft.preview(&s).unwrap();
    let intent = json!(draft.request);
    let scope = draft.scope;
    let before = raw(&s);
    let revision = s.revision;
    let history = s.doc.history_bytes();
    draft.release_working_set();
    assert!(draft.is_released());
    assert_eq!(json!(draft.request), intent);
    assert!(draft.preview(&s).is_err());
    assert!(draft
        .push_deferred(
            &s,
            &[Push {
                x: 4.,
                y: 3.,
                dx: 1.,
                dy: 0.,
                radius: 4.,
                strength: 0.5
            }]
        )
        .is_err());
    assert_eq!(json!(draft.request), intent);
    assert_eq!(raw(&s), before);
    draft.restore_working_set(&s).unwrap();
    assert!(!draft.is_released());
    assert_eq!(draft.scope, scope);
    assert_eq!(json!(draft.request), intent);
    assert_eq!(draft.preview(&s).unwrap(), expected);
    assert_eq!(s.revision, revision);
    assert_eq!(s.doc.history_bytes(), history);
    draft.release_working_set();
    draft.reset(&s).unwrap();
    assert!(!draft.is_released());
    assert!(draft.request.steps.is_empty());
    draft.release_working_set();
    call(
        &mut s,
        "layer.rename",
        json!({"layer_id":1,"name":"New source"}),
    );
    assert!(draft.restore_working_set(&s).is_err());
    assert!(draft.reset(&s).is_err());
    assert!(draft.is_released());
    check(&mut s);
}

#[test]
fn explicit_liquify_refresh_reuses_strokes_and_history_but_never_changes_selection_or_pixels() {
    use crate::plugins::liquify::Direction::{Redo, Undo};
    for released in [false, true] {
        let mut s = fixture();
        call(&mut s, "selection.deselect", json!({}));
        call(
            &mut s,
            "brush.set",
            json!({"radius":1.5,"color":"#806648","stabilizer":0}),
        );
        let mut r = request(&s);
        let steps = std::mem::take(&mut r.steps);
        let mut draft = Draft::begin(&s, r).unwrap().enable_history().unwrap();
        for step in &steps {
            draft.start_gesture();
            draft.push(&s, step).unwrap();
        }
        draft.retarget_layers(&s, vec![3, 1]).unwrap();
        draft.start_history_step(&s, Undo).unwrap();
        finish_liquify_history(&mut draft, &s).unwrap();
        let storage = draft.request.steps.as_ptr();
        let previous = json!(draft.request);
        if released {
            draft.release_working_set();
        }
        let down = Pointer {
            phase: PointerPhase::Down,
            x: 4.5,
            y: 4.5,
            pressure: 1.,
            time: 30,
            pen: true,
            eraser: false,
            tool_override: Some(ToolKind::Brush),
            view_x: None,
            view_y: None,
        };
        s.pointer(down).unwrap();
        assert!(draft.refresh_source(&s).is_err());
        assert!(s.stroke.active() && s.pointer_checkpoint.is_some());
        assert_eq!(json!(draft.request), previous);
        s.pointer(Pointer {
            phase: PointerPhase::Up,
            time: 40,
            ..down
        })
        .unwrap();
        call(
            &mut s,
            "layer.selection.set",
            json!({"layer_ids":[2],"active_layer_id":2}),
        );
        assert!(draft.restore_working_set(&s).is_err());
        let before = raw(&s);
        let revision = s.revision;
        let entries = s.replay_journal(false).unwrap().entries.len();
        let history = s.doc.history_bytes();
        draft.refresh_source(&s).unwrap();
        if !released {
            assert_eq!(draft.request.steps.as_ptr(), storage);
        }
        assert_eq!(draft.request.layer_ids, vec![3, 1]);
        assert_eq!(draft.request.document_revision, revision);
        assert_eq!(json!(draft.request.steps), previous["steps"]);
        assert!(draft.can_step(Undo) && draft.can_step(Redo));
        let cold = Draft::begin(&s, draft.request.clone()).unwrap();
        assert_eq!(
            draft.preview_frame(&s, true).unwrap().pixels,
            cold.preview(&s).unwrap()
        );
        draft.start_history_step(&s, Redo).unwrap();
        finish_liquify_history(&mut draft, &s).unwrap();
        assert_eq!(json!(draft.request.steps), json!(steps));
        let preview = draft.preview(&s).unwrap();
        assert_eq!(
            preview,
            Draft::begin(&s, draft.request.clone())
                .unwrap()
                .preview(&s)
                .unwrap()
        );
        assert_eq!(raw(&s), before);
        assert_eq!(s.revision, revision);
        assert_eq!(s.doc.history_bytes(), history);
        assert_eq!(s.replay_journal(false).unwrap().entries.len(), entries);
        s.apply(draft.request.apply_action()).unwrap();
        assert_eq!(s.revision, revision + 1);
        assert_eq!(s.doc.composite, preview);
        assert_eq!(s.doc.selected_layer_ids(), [2]);
        call(&mut s, "history.undo", json!({}));
        assert_eq!(raw(&s), before);
        check(&mut s);
    }
}

#[test]
fn liquify_refresh_rejects_another_document_resized_source_hidden_owner_and_mask_rebinding() {
    for released in [false, true] {
        let mut s = fixture();
        let mut d = Draft::begin(&s, request(&s)).unwrap();
        if released {
            d.release_working_set();
        }
        let initial = json!(d.request);
        call(&mut s, "mask.set", json!({"mask_id":1,"linked":false}));
        assert!(d.refresh_source(&s).is_err());
        assert_eq!(json!(d.request), initial);
        call(&mut s, "mask.set", json!({"mask_id":1,"linked":true}));
        call(&mut s, "layer.set", json!({"layer_id":1,"visible":false}));
        assert!(d.refresh_source(&s).is_err());
        assert_eq!(json!(d.request), initial);
        call(&mut s, "layer.set", json!({"layer_id":1,"visible":true}));
        d.refresh_source(&s).unwrap();
        let checked = json!(d.request);
        call(&mut s, "canvas.resize", json!({"width":14,"height":10}));
        assert!(!d.same_canvas(&s));
        assert!(d.refresh_source(&s).is_err());
        call(&mut s, "canvas.new", json!({"width":12,"height":8}));
        assert!(!d.same_canvas(&s));
        assert!(d.refresh_source(&s).is_err());
        assert_eq!(json!(d.request), checked);
    }
}

#[test]
fn released_liquify_recovery_rejects_changed_pairing_without_rebasing_session_revision() {
    let mut s = fixture();
    let mut draft = Draft::begin(&s, request(&s)).unwrap();
    let scope = draft.scope;
    let intent = json!(draft.request);
    let revision = s.revision;
    draft.release_working_set();
    let original = s.doc.mask_state().items[0].clone();
    assert!(original.linked);
    let mut unlinked = original.clone();
    unlinked.linked = false;
    // Use the existing engine boundary to model a changed pairing without
    // changing Session's revision; do not widen Document field visibility.
    s.doc.update_mask_metadata(unlinked).unwrap();
    assert_eq!(s.revision, revision);
    assert!(draft.restore_working_set(&s).is_err());
    assert!(draft.reset(&s).is_err());
    assert!(draft.is_released());
    assert_eq!(draft.scope, scope);
    assert_eq!(json!(draft.request), intent);
    s.doc.update_mask_metadata(original).unwrap();
    draft.restore_working_set(&s).unwrap();
    assert_eq!(draft.scope, scope);
    assert_eq!(json!(draft.request), intent);
}

#[test]
fn liquify_masked_group_project_and_imported_outcome_preserve_independent_raw_owners() {
    let mut s = fixture();
    call(
        &mut s,
        "group.create",
        json!({"name":"Ink and colors","members":[{"kind":"layer","id":1},{"kind":"layer","id":2}]}),
    );
    call(&mut s, "group.set", json!({"group_id":1,"opacity":0.75}));
    let r = request(&s);
    let before = raw(&s);
    s.apply(r.apply_action()).unwrap();
    let changed = raw(&s);
    call(&mut s, "history.undo", json!({}));
    assert_eq!(raw(&s), before);
    call(&mut s, "history.redo", json!({}));
    assert_eq!(raw(&s), changed);
    let directory = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!(
        "target/test-output/liquify-project/{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&directory).unwrap();
    let path = directory.join("raw-owners.mcp");
    call(&mut s, "document.save", json!({"path":path}));
    let composition = s.doc.composition();
    let expected = raw(&s);
    let archive = s.journal.as_mut().unwrap().bytes(None).unwrap();
    let mut opened = fixture();
    call(&mut opened, "document.open", json!({"path":path}));
    assert_eq!(raw(&opened), expected);
    assert_eq!(opened.doc.composition(), composition);
    let mut journal = crate::engine::replay::Journal::import(&archive).unwrap();
    assert_eq!(journal.verify(None).unwrap()["valid"], true);
    let state = journal.preview(journal.entries.len() - 1).unwrap();
    let mut restored = crate::engine::Document::new(1, 1);
    state.restore_document(&mut restored);
    assert!(restored.renderer.is_none());
    assert_eq!(restored.composition(), composition);
    assert_eq!(restored.composite, s.doc.composite);
    for i in 0..restored.layers.len() {
        assert_eq!(restored.layers[i].pixels, s.doc.layers[i].pixels);
    }
    for m in &restored.mask_state().items {
        assert_eq!(
            (0..96)
                .map(|i| restored.mask_plane(m.id).unwrap().sample(i))
                .collect::<Vec<_>>(),
            (0..96)
                .map(|i| s.doc.mask_plane(m.id).unwrap().sample(i))
                .collect::<Vec<_>>()
        );
    }
    check(&mut s);
    check(&mut opened);
}

#[test]
fn liquify_noop_records_and_locked_or_hidden_targets_preserve_all_sources() {
    let s = fixture();
    let mut r = request(&s);
    r.steps.clear();
    let before = raw(&s);
    let mut draft = Draft::begin(&s, r).unwrap();
    assert!(!draft
        .push_deferred(
            &s,
            &[Push {
                x: 3.,
                y: 3.,
                dx: 1.,
                dy: 0.,
                radius: 4.,
                strength: 0.
            }]
        )
        .unwrap());
    assert!(draft.request.steps.is_empty());
    assert!(draft.preview(&s).is_ok());
    assert_eq!(raw(&s), before);
    for property in ["pixel_locked", "position_locked", "alpha_locked", "visible"] {
        let mut s = fixture();
        let mut args = json!({"layer_id":1});
        args[property] = json!(property != "visible");
        call(&mut s, "layer.set", args);
        let mut r = request(&s);
        r.steps = serde_json::from_value(
            json!([[{"x":0.,"y":0.,"dx":2.,"dy":0.,"radius":4.,"strength":1.}]]),
        )
        .unwrap();
        let before = raw(&s);
        let public = s.state();
        let history = s.doc.history_bytes();
        assert!(s.apply(r.apply_action()).is_err(), "{property}");
        assert_eq!(raw(&s), before);
        assert_eq!(s.state(), public);
        assert_eq!(s.doc.history_bytes(), history);
        check(&mut s);
    }
}
