use super::*;
use std::{hint::black_box, time::Instant};

fn legacy_digest(pixels: &[u32]) -> Hash {
    let mut h = Sha256::new();
    for p in pixels {
        h.update(p.to_le_bytes());
    }
    h.finalize().into()
}

#[test]
fn batched_tile_hash_and_borrowed_wire_preserve_recording_bytes() {
    for len in [1, 2, 63, 64, 65, TILE * TILE] {
        let block = Block {
            pixels: (0..len)
                .map(|i| (i as u32).wrapping_mul(0x9713_6ab5))
                .collect(),
        };
        let bytes: Vec<_> = block.pixels.iter().flat_map(|p| p.to_le_bytes()).collect();
        assert_eq!(pixel_bytes(&block.pixels).as_ref(), bytes);
        #[cfg(target_endian = "little")]
        assert!(matches!(
            pixel_bytes(&block.pixels),
            std::borrow::Cow::Borrowed(_)
        ));
        assert_eq!(block.digest(), legacy_digest(&block.pixels));
        let encoded = serde_json::to_value(&block).unwrap();
        assert_eq!(encoded["pixels"], crate::application::codec::base64(&bytes));
        let decoded: Block = serde_json::from_value(encoded).unwrap();
        assert_eq!(decoded.pixels, block.pixels);
    }
}

#[test]
fn distant_feathered_mask_edits_under_an_adjustment_encode_like_a_full_refresh() {
    use crate::application::{Action, Session};
    use crate::plugins::Registry;
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("plugins");
    let mut s = Session::new(Registry::load(&root).unwrap()).unwrap();
    let mut call = |id: &str, args| s.apply(Action::new(id, args)).unwrap()["result"].clone();
    call("canvas.new", json!({"width":259,"height":195}));
    call("layer.fill_color", json!({"color":"#315D87"}));
    let mask = call("mask.create", json!({"owner":{"kind":"layer","id":1}}))["mask_id"]
        .as_u64()
        .unwrap();
    call(
        "mask.set",
        json!({"mask_id":mask,"density":177,"feather_radius_px":2}),
    );
    call(
        "adjustment.create",
        json!({
            "node_type":"compositing.filter","parameters":{"filter":"invert","amount":1}
        }),
    );
    let mut journal = s.journal.take().unwrap();
    assert!(s.doc.requires_renderer());
    let lease = s.doc.begin_mask_stroke(mask).unwrap();
    for (x, y) in [(3, 3), (255, 191)] {
        let region = s.doc.mask_region(lease, x, y, 1, 1).unwrap();
        unsafe {
            *region.data = 0;
        }
        if x == 3 {
            // Screen refresh can happen several times before a replay snapshot.
            s.doc.compose();
        }
    }
    s.doc.finish();
    for step in ["Stroke", "Undo", "Redo", "Rename"] {
        match step {
            "Undo" => s.doc.undo(),
            "Redo" => s.doc.redo(),
            "Rename" => s.doc.rename_layer(0, "Ink".into()).unwrap(),
            _ => {}
        }
        let metadata_only = step == "Rename";
        s.revision += 1;
        let metadata = s.replay_metadata();
        let raw = s.doc.replay_mask_tiles.clone();
        let capture = |doc: &mut Document| {
            journal
                .capture(
                    doc,
                    metadata.clone(),
                    Source::Observed {
                        reason: step.into(),
                    },
                    true,
                    None,
                    true,
                )
                .unwrap()
        };
        assert_eq!(
            s.doc.replay_composite_tile_count(),
            if metadata_only { 0 } else { 5 }
        );
        let sparse = capture(&mut s.doc);
        let surface = |c: &Captured| {
            c.event
                .changes
                .iter()
                .filter(|change| change.layer == c.layers)
                .map(|change| change.tile)
                .collect::<Vec<_>>()
        };
        if metadata_only {
            assert!(sparse.event.changes.is_empty());
        } else {
            assert_eq!(surface(&sparse), [0, 13, 14, 18, 19]);
        }
        assert!(sparse.project_tiles.is_empty());
        assert_eq!(
            sparse.event.mask_changes.len(),
            if metadata_only { 0 } else { 2 }
        );
        let pixels = s.doc.composite.clone();
        s.doc.replay_mask_tiles = raw;
        s.doc.invalidate();
        let mut full = capture(&mut s.doc);
        assert_eq!(surface(&full).len(), 20);
        assert_eq!(s.doc.composite, pixels);
        full.event.elapsed_ms = sparse.event.elapsed_ms;
        let encode = |request| {
            Journal::encode(request, &journal.state, journal.head, journal.length).unwrap()
        };
        let sparse = encode(sparse);
        let full = encode(full);
        assert_eq!(sparse.event.after, full.event.after);
        assert_eq!(sparse.hash, full.hash);
        assert_eq!(sparse.bytes, full.bytes);
        journal.commit(sparse).unwrap();
    }
    assert_eq!(journal.verify(None).unwrap()["valid"], true);
}

#[test]
fn report_small_tile_hash_cost_without_a_machine_specific_threshold() {
    let block = Block {
        pixels: (0..TILE * TILE).map(|i| i as u32 * 7919).collect(),
    };
    let measure = |legacy| {
        let start = Instant::now();
        for _ in 0..64 {
            black_box(if legacy {
                legacy_digest(black_box(&block.pixels))
            } else {
                block.digest()
            });
        }
        start.elapsed().as_secs_f64() * 1000.
    };
    let old_ms = measure(true);
    let new_ms = measure(false);
    println!("replay tile hashing, 64 x {TILE}x{TILE} RGBA tiles, same SHA-256 bytes; legacy_ms={old_ms:.3}, batched_ms={new_ms:.3}. Excludes composition, compression, disk, UI and tablet latency.");
    assert_eq!(block.digest(), legacy_digest(&block.pixels));
}
