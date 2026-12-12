//! Scalar tip geometry shares native drawing, parameters, presets and outcomes.
use super::editing_tests::{call, check};
use super::*;
use crate::{
    configuration::Settings,
    engine::{
        document::Composition,
        raster_masks::PlaneView,
        replay::Journal,
        selection::{Mask, SelectionState},
        Document,
    },
    plugins::Registry,
};
use micopi_plugin_api as abi;
use serde_json::{json, Value};
use std::{path::PathBuf, sync::Arc};
const W: usize = 7;
const H: usize = 7;
const COLOR: u32 = 0x194f93;

fn fixture() -> Session {
    let mut s = Session::new(
        Registry::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("plugins")).unwrap(),
    )
    .unwrap();
    call(&mut s, "canvas.new", json!({"width":W,"height":H}));
    s
}
fn configure(s: &mut Session, extra: Value) {
    let mut args = json!({"radius":2.5,"opacity":1,"hardness":1,"flow":1,"opacity_mode":"dab",
        "color":"#194F93","stabilizer":0,"pressure_size":false,"pressure_opacity":false,
        "spacing":0.11,"tip_shape":"square","tip_roundness":0.5,"tip_angle":0});
    for (k, v) in extra.as_object().unwrap() {
        args[k] = v.clone();
    }
    call(s, "brush.set", args);
}
fn dab(s: &mut Session) {
    call(
        s,
        "canvas.stroke",
        json!({"points":[{"x":3.5,"y":3.5,"pressure":1,"pen":true,"time":100}]}),
    );
}
fn raw_mask(s: &Session, id: u64) -> Vec<u8> {
    let p = s.doc.mask_plane(id).unwrap();
    (0..W * H).map(|i| p.sample(i)).collect()
}
#[derive(Debug, PartialEq)]
struct Content {
    composition: Composition,
    pixels: Vec<Vec<u32>>,
    masks: Vec<(u64, Vec<u8>)>,
    surface: Vec<u32>,
    active: usize,
}
fn content(s: &Session) -> Content {
    Content {
        composition: s.doc.composition(),
        pixels: s.doc.layers.iter().map(|l| l.pixels.clone()).collect(),
        masks: s
            .doc
            .mask_state()
            .items
            .iter()
            .map(|m| (m.id, raw_mask(s, m.id)))
            .collect(),
        surface: s.doc.composite.clone(),
        active: s.doc.active,
    }
}
fn square() -> Vec<u32> {
    (0..W * H)
        .map(|i| {
            let (x, y) = (i % W, i / W);
            let a = if (1..=5).contains(&x) {
                match y {
                    2 | 4 => 191,
                    3 => 255,
                    _ => 0,
                }
            } else {
                0
            };
            if a == 0 {
                0
            } else {
                (a << 24) | COLOR
            }
        })
        .collect()
}
fn quarter<T: Copy>(source: &[T]) -> Vec<T> {
    (0..W * H)
        .map(|i| source[(H - 1 - i % W) * W + i / W])
        .collect()
}
fn outcome(s: &mut Session) {
    check(s);
    let bytes = s.journal.as_mut().unwrap().bytes(None).unwrap();
    let mut j = Journal::import(&bytes).unwrap();
    assert_eq!(j.verify(None).unwrap()["valid"], true);
    let state = j.preview(j.entries.len() - 1).unwrap();
    assert_eq!(state.metadata.parameters, s.parameters);
    let mut doc = Document::new(1, 1);
    state.restore_document(&mut doc);
    assert!(doc.renderer.is_none());
    assert_eq!(doc.composition(), s.doc.composition());
    assert_eq!(doc.composite, s.doc.composite);
    for m in &s.doc.mask_state().items {
        let plane = doc.mask_plane(m.id).unwrap();
        assert_eq!(
            (0..W * H).map(|i| plane.sample(i)).collect::<Vec<_>>(),
            raw_mask(s, m.id)
        );
    }
}

#[test]
fn brush_tip_defaults_are_explicit_public_state_but_omitted_from_legacy_wire() {
    let mut s = fixture();
    let legacy = serde_json::to_value(Parameters::default()).unwrap();
    for field in ["tip_shape", "tip_roundness", "tip_angle"] {
        assert!(legacy.get(field).is_none());
    }
    let state = s.parameter_state();
    assert_eq!(state["tip_shape"], "round");
    assert_eq!(state["tip_roundness"], 1.);
    assert_eq!(state["tip_angle"], 0.);
    let resource = call(
        &mut s,
        "context.read",
        json!({"resources":["painting.tool","plugins.registry"]}),
    );
    let tool = &resource["resources"]["painting.tool"]["value"];
    assert_eq!(tool["capabilities"]["tip_geometry"], true);
    let native = resource["resources"]["plugins.registry"]["value"]["native"]
        .as_array()
        .unwrap();
    assert_eq!(
        native.iter().find(|p| p["id"] == "painting").unwrap()["tool_options"]["tip_geometry"],
        true
    );
    assert_eq!(
        native.iter().find(|p| p["id"] == "compositing").unwrap()["tool_options"]["tip_geometry"],
        false
    );
    for field in ["tip_shape", "tip_roundness", "tip_angle"] {
        assert_eq!(tool["parameters"][field], state[field]);
    }
    let description = call(&mut s, "app.describe", json!({}));
    let schema = &description["resources"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == "painting.tool")
        .unwrap()["outputSchema"];
    crate::plugins::validate(schema, tool).unwrap();
    let nodes = s.registry.node_catalog();
    let params = &nodes["action.brush.set"].parameters_schema["properties"];
    assert_eq!(params["tip_shape"]["enum"], json!(["round", "square"]));
    assert_eq!(params["tip_roundness"]["minimum"], 0.25);
    assert_eq!(params["tip_angle"]["minimum"], -180);
    assert_eq!(params["tip_angle"]["maximum"], 180);
    assert_eq!(
        nodes["action.brush.angle.adjust"].parameters_schema["properties"]["delta_degrees"]
            ["maximum"],
        180
    );
    for bad in [
        json!({"tip_shape":"triangle"}),
        json!({"tip_roundness":0.249999999}),
        json!({"tip_roundness":1.00000001}),
        json!({"tip_angle":180.000001}),
        json!({"tip_angle":-180.000001}),
    ] {
        let before = s.parameters.clone();
        assert!(s.apply(Action::new("brush.set", bad)).is_err());
        assert_eq!(s.parameters, before);
    }
    outcome(&mut s);
}

#[test]
fn brush_tip_hard_square_matches_independent_rectangle_stencil_and_quarter_turn() {
    for angle in [0, 90, -90] {
        let mut s = fixture();
        configure(&mut s, json!({"tip_angle":angle}));
        let before = content(&s);
        let history = s.doc.history_bytes();
        dab(&mut s);
        let expected = if angle == 0 {
            square()
        } else {
            quarter(&square())
        };
        assert_eq!(s.doc.layers[0].pixels, expected);
        assert_eq!(s.doc.composite, expected);
        assert!(s.doc.history_bytes() > history);
        let painted = content(&s);
        call(&mut s, "history.undo", json!({}));
        assert_eq!(content(&s), before);
        call(&mut s, "history.redo", json!({}));
        assert_eq!(content(&s), painted);
        outcome(&mut s);
    }
    // Circle rotation is immaterial; retain the exact legacy radial pixels.
    let mut a = fixture();
    configure(&mut a, json!({"tip_shape":"round","tip_roundness":1}));
    dab(&mut a);
    let mut b = fixture();
    configure(
        &mut b,
        json!({"tip_shape":"round","tip_roundness":1,"tip_angle":137}),
    );
    dab(&mut b);
    assert_eq!(a.doc.layers[0].pixels, b.doc.layers[0].pixels);
}

#[test]
fn brush_tip_square_eraser_and_alpha_lock_preserve_existing_channel_contracts() {
    for erase in [false, true] {
        let mut s = fixture();
        let original = vec![0x80335988; W * H];
        s.doc.layers[0].pixels = original.clone();
        s.doc.replay_tiles.insert((0, 0));
        s.doc.invalidate();
        s.replay_boundary().unwrap();
        if erase {
            call(&mut s, "tool.select", json!({"tool":"eraser"}));
        } else {
            call(&mut s, "layer.set", json!({"alpha_locked":true}));
        }
        configure(&mut s, json!({}));
        let before = content(&s);
        dab(&mut s);
        let expected: Vec<_> = square()
            .iter()
            .map(|ink| {
                let amount = ink >> 24;
                if erase {
                    (original[0] & 0xffffff) | (((128 * (255 - amount) + 127) / 255) << 24)
                } else {
                    [0, 8, 16].into_iter().fold(0x80000000, |out, shift| {
                        out | (((((COLOR >> shift) & 255) * amount
                            + ((original[0] >> shift) & 255) * (255 - amount)
                            + 127)
                            / 255)
                            << shift)
                    })
                }
            })
            .collect();
        assert_eq!(s.doc.layers[0].pixels, expected);
        call(&mut s, "history.undo", json!({}));
        assert_eq!(content(&s), before);
        call(&mut s, "history.redo", json!({}));
        assert_eq!(s.doc.layers[0].pixels, expected);
        outcome(&mut s);
    }
}

#[test]
fn brush_tip_raw_a8_uses_q16_influence_and_selection_once_preserving_effect_metadata() {
    let mut s = fixture();
    let id = call(
        &mut s,
        "mask.create",
        json!({"owner":{"kind":"layer","id":1}}),
    )["mask_id"]
        .as_u64()
        .unwrap();
    call(
        &mut s,
        "mask.set",
        json!({"mask_id":id,"density":173,"feather_radius_px":1,"linked":false}),
    );
    s.doc
        .set_selection(SelectionState {
            current: Some(Mask::new(W, H, vec![128; W * H]).unwrap()),
            previous: Some(Mask::new(W, H, vec![79; W * H]).unwrap()),
        })
        .unwrap();
    s.replay_boundary().unwrap();
    configure(
        &mut s,
        json!({"color":"#000000","flow":0.25,"opacity_mode":"stroke","tip_angle":90}),
    );
    let metadata = s.doc.mask_state().clone();
    let selection = s.doc.selection().clone();
    let pixels = s.doc.layers[0].pixels.clone();
    dab(&mut s);
    let expected: Vec<_> = quarter(&square())
        .iter()
        .map(|p| match p >> 24 {
            255 => 223,
            191 => 231,
            _ => 255,
        })
        .collect();
    assert_eq!(raw_mask(&s, id), expected);
    assert_eq!(s.doc.layers[0].pixels, pixels);
    assert_eq!(s.doc.mask_state(), &metadata);
    assert_eq!(s.doc.selection(), &selection);
    call(&mut s, "history.undo", json!({}));
    assert_eq!(raw_mask(&s, id), vec![255; W * H]);
    call(&mut s, "history.redo", json!({}));
    assert_eq!(raw_mask(&s, id), expected);
    outcome(&mut s);
}

fn sample(phase: PointerPhase, i: u32) -> Pointer {
    Pointer {
        phase,
        x: 1.5 + (i % 4) as f32 * 0.6,
        y: 2.5 + (i % 3) as f32 * 0.2,
        pressure: 0.2 + (i % 5) as f32 * 0.2,
        time: 100 + i * 3,
        pen: true,
        eraser: false,
        tool_override: Some(ToolKind::Brush),
        view_x: Some(i as f32),
        view_y: Some(40.),
    }
}
fn transcript(s: &mut Session) -> Vec<Value> {
    let j = s.replay_journal(false).unwrap();
    let events = j.events(0, j.entries.len()).unwrap();
    let mut p: Vec<_> = events["events"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|e| e["source"]["samples"].as_array())
        .flatten()
        .cloned()
        .collect();
    p.extend(
        s.replay_samples
            .iter()
            .map(|p| serde_json::to_value(p).unwrap()),
    );
    p
}
#[test]
fn brush_tip_pressure_stabilization_and_chunked_typed_input_match_shared_stroke_execution() {
    let parameters = json!({"tip_shape":"round","tip_roundness":0.5,"tip_angle":30,"radius":3,"stabilizer":0.65,
        "pressure_size":true,"pressure_opacity":true,"pressure_gamma":1.5,"minimum_radius":0.25,"flow":0.25,"opacity_mode":"stroke"});
    compare_chunked_input(parameters);
}

#[test]
fn adaptive_textured_variation_matches_shared_strokes_across_replay_boundaries() {
    compare_chunked_input(json!({"radius":2.5,"tip_angle":22,"stabilizer":0.55,
        "pressure_size":true,"pressure_opacity":true,"pressure_gamma":1.5,"minimum_radius":0.25,
        "adaptive_stabilizer":true,"pressure_curve":[12,45,87],"texture":"paper","symmetry":"vertical","flow":0.55,
        "variation":{"size":0.4,"angle":44,"opacity":0.25,"scatter":0.5,"color":0.6,"seed":923}}));
}

fn compare_chunked_input(parameters: Value) {
    let mut typed = fixture();
    configure(&mut typed, parameters.clone());
    let before = content(&typed);
    typed.pointer(sample(PointerPhase::Down, 0)).unwrap();
    for i in 1..270 {
        typed.pointer(sample(PointerPhase::Move, i)).unwrap();
        if i % 31 == 0 {
            call(&mut typed, "canvas.state", json!({}));
            typed.replay_boundary().unwrap();
        }
    }
    let samples = transcript(&mut typed);
    assert_eq!(samples.len(), 270);
    assert!(typed.stroke.active());
    typed.pointer(sample(PointerPhase::Up, 269)).unwrap();
    assert_eq!(transcript(&mut typed).len(), 271);
    let mut shared = fixture();
    configure(&mut shared, parameters);
    let points: Vec<_> = (0..270)
        .map(|i| {
            let mut p = serde_json::to_value(sample(PointerPhase::Move, i)).unwrap();
            p.as_object_mut().unwrap().remove("phase");
            p
        })
        .collect();
    call(&mut shared, "canvas.stroke", json!({"points":points}));
    assert_eq!(typed.doc.layers[0].pixels, shared.doc.layers[0].pixels);
    assert!(typed.doc.layers[0].pixels.iter().any(|p| p >> 24 != 0));
    call(&mut typed, "history.undo", json!({}));
    assert_eq!(content(&typed), before);
    call(&mut typed, "history.redo", json!({}));
    outcome(&mut typed);
    outcome(&mut shared);
}

#[test]
fn brush_tip_missing_capability_rejects_before_down_and_angle_adjust_preserves_live_contact() {
    for masked in [false, true] {
        let mut s = fixture();
        let id = if masked {
            Some(
                call(
                    &mut s,
                    "mask.create",
                    json!({"owner":{"kind":"layer","id":1}}),
                )["mask_id"]
                    .as_u64()
                    .unwrap(),
            )
        } else {
            None
        };
        let native = Arc::get_mut(s.registry.native_plugins.get_mut("painting").unwrap()).unwrap();
        let features = native.replace_tool_options_features_for_test(0).unwrap();
        native.replace_tool_options_features_for_test(features & !abi::TOOL_OPTION_TIP_GEOMETRY);
        configure(&mut s, json!({}));
        let before = content(&s);
        let revision = s.revision;
        let history = s.doc.history_bytes();
        assert_eq!(
            s.pointer(sample(PointerPhase::Down, 0)).unwrap_err().code,
            "tool_options_unsupported"
        );
        assert_eq!(content(&s), before);
        assert_eq!(s.revision, revision);
        assert_eq!(s.doc.history_bytes(), history);
        assert!(s.pointer_checkpoint.is_none() && !s.stroke.active());
        if let Some(id) = id {
            assert!(matches!(
                s.doc.mask_plane(id).unwrap(),
                PlaneView::Uniform(255)
            ));
        }
        configure(
            &mut s,
            json!({"tip_shape":"round","tip_roundness":1,"tip_angle":0}),
        );
        s.pointer(sample(PointerPhase::Down, 0)).unwrap();
        s.doc.compose();
        let before = content(&s);
        let parameters = s.parameters.clone();
        let samples = transcript(&mut s);
        assert_eq!(
            s.apply(Action::new(
                "brush.angle.adjust",
                json!({"delta_degrees":15})
            ))
            .unwrap_err()
            .code,
            "tool_options_unsupported"
        );
        assert_eq!(content(&s), before);
        assert_eq!(s.parameters, parameters);
        assert!(s.stroke.active());
        assert_eq!(transcript(&mut s), samples);
        s.pointer(sample(PointerPhase::Up, 0)).unwrap();
        s.tool_instances.clear();
        Arc::get_mut(s.registry.native_plugins.get_mut("painting").unwrap())
            .unwrap()
            .replace_tool_options_features_for_test(features);
        outcome(&mut s);
    }
}

#[test]
fn brush_tip_angle_actions_wrap_and_atomic_journal_failures_restore_parameters_without_pixel_history(
) {
    let mut s = fixture();
    configure(&mut s, json!({"tip_angle":179}));
    let doc = content(&s);
    let history = s.doc.history_bytes();
    let revision = s.revision;
    let result = call(&mut s, "brush.angle.adjust", json!({"delta_degrees":1}));
    assert_eq!(result["parameters"]["tip_angle"], -180.);
    assert_eq!(result["revision"], revision + 1);
    assert_eq!(s.parameters.tip_angle, -180.);
    for (action, expected) in [
        ("brush.angle.counterclockwise", 179.),
        ("brush.angle.clockwise_coarse", -166.),
        ("brush.angle.counterclockwise_coarse", 179.),
    ] {
        call(&mut s, action, json!({}));
        assert_eq!(s.parameters.tip_angle, expected);
    }
    assert_eq!(content(&s), doc);
    assert_eq!(s.doc.history_bytes(), history);
    let params = s.parameters.clone();
    let public = s.state();
    let result = call(
        &mut s,
        "pipeline.run",
        json!({"atomic":true,"steps":[
        {"id":"angle","action":"brush.angle.adjust","args":{"delta_degrees":15}},
        {"id":"fail","action":"layer.select","args":{"index":15}}]}),
    );
    assert_eq!(result["rolled_back"], true);
    assert_eq!(s.parameters, params);
    assert_eq!(s.state(), public);
    assert_eq!(content(&s), doc);
    let head = s.journal.as_ref().unwrap().checkpoint().head_hash();
    s.journal.as_mut().unwrap().fail_next_write_after(7);
    assert!(s
        .apply(Action::new(
            "brush.angle.adjust",
            json!({"delta_degrees":15})
        ))
        .is_err());
    assert_eq!(s.parameters, params);
    assert_eq!(s.state(), public);
    assert_eq!(s.journal.as_ref().unwrap().checkpoint().head_hash(), head);
    s.replay_error = None;
    outcome(&mut s);
}

#[test]
fn brush_tip_presets_round_trip_optional_geometry_and_legacy_twelve_value_records_reset_it() {
    let mut s = fixture();
    let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!(
        "target/test-output/brush-tips/{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&directory).unwrap();
    let path = directory.join("settings.json");
    let settings = Settings::defaults(path.clone());
    settings.save().unwrap();
    s.settings_path = Some(path.clone());
    s.load_profile_presets(&settings).unwrap();
    let bitmap = codec::base64(&[158; 4096]);
    configure(
        &mut s,
        json!({"tip_angle":30,"tip_bitmap":bitmap,"texture":"canvas","texture_depth":0.625,"texture_scale":3,
            "variation":{"size":0.5,"opacity":0.2,"scatter":0.4,"angle":45,"color":0.7,"seed":44},"adaptive_stabilizer":true}),
    );
    let mut parameters = s.parameter_state();
    parameters.as_object_mut().unwrap().remove("color");
    parameters
        .as_object_mut()
        .unwrap()
        .remove("background_color");
    let id = call(
        &mut s,
        "brush.presets.upsert",
        json!({"name":"Flat nib","owner":"painting","tool_id":"brush","parameters":parameters}),
    )["preset_id"]
        .as_u64()
        .unwrap();
    let bundle = directory.join("tip-bundle.json");
    call(
        &mut s,
        "brush.presets.export",
        json!({"path":bundle,"preset_ids":[id]}),
    );
    let wire: Value = serde_json::from_slice(&std::fs::read(&bundle).unwrap()).unwrap();
    assert_eq!(wire["items"][0]["parameters"]["tip_shape"], "square");
    assert_eq!(wire["items"][0]["parameters"]["tip_roundness"], 0.5);
    assert_eq!(wire["items"][0]["parameters"]["tip_angle"], 30.);
    assert_eq!(wire["items"][0]["parameters"]["tip_bitmap"], bitmap);
    assert_eq!(wire["items"][0]["parameters"]["texture"], "canvas");
    let imported = call(&mut s, "brush.presets.import", json!({"path":bundle}))["imported_ids"][0]
        .as_u64()
        .unwrap();
    parameters.as_object_mut().unwrap().retain(|key, _| {
        crate::configuration::brush_presets::REQUIRED_PARAMETER_KEYS.contains(&key.as_str())
    });
    assert_eq!(parameters.as_object().unwrap().len(), 12);
    let legacy = call(
        &mut s,
        "brush.presets.upsert",
        json!({"name":"Legacy round","owner":"painting","tool_id":"brush","parameters":parameters}),
    )["preset_id"]
        .as_u64()
        .unwrap();
    call(&mut s, "brush.presets.apply", json!({"preset_id":legacy}));
    assert!(!s.parameters.has_custom_dynamics());
    assert!(!s.parameters.has_custom_pattern());
    assert_eq!(s.parameters.tip_shape, TipShape::Round);
    assert_eq!(s.parameters.tip_roundness, 1.);
    assert_eq!(s.parameters.tip_angle, 0.);
    call(&mut s, "brush.presets.apply", json!({"preset_id":imported}));
    assert!(s.parameters.adaptive_stabilizer);
    assert_eq!(s.parameters.variation.seed, 44);
    assert_eq!(s.parameters.variation.angle, 45.);
    assert_eq!(s.parameters.tip_bitmap.encoded(), bitmap);
    assert_eq!(
        (
            s.parameters.texture,
            s.parameters.texture_scale,
            s.parameters.texture_depth
        ),
        (Texture::Canvas, 3, 0.625)
    );
    assert_eq!(s.parameters.tip_shape, TipShape::Square);
    assert_eq!(s.parameters.tip_angle, 30.);
    let fg = s.parameters.color.clone();
    let bg = s.parameters.background_color.clone();
    call(&mut s, "tool.select", json!({"tool":"brush"}));
    assert_eq!(s.parameters.tip_bitmap.encoded(), bitmap);
    assert_eq!(s.parameters.tip_shape, TipShape::Square);
    call(&mut s, "tool.select", json!({"tool":"ink"}));
    assert!(s.parameters.adaptive_stabilizer);
    assert!(s.parameters.variation.is_default());
    assert!(!s.parameters.has_custom_pattern());
    assert_eq!(s.parameters.tip_shape, TipShape::Round);
    assert_eq!(s.parameters.tip_roundness, 1.);
    assert_eq!(s.parameters.tip_angle, 0.);
    assert_eq!(s.parameters.color, fg);
    assert_eq!(s.parameters.background_color, bg);
    outcome(&mut s);
}

#[test]
fn brush_tip_project_and_dll_free_replay_keep_nondefault_geometry_and_exact_painted_outcomes() {
    let mut s = fixture();
    configure(
        &mut s,
        json!({"tip_angle":90,"tip_bitmap":codec::base64(&[240;4096]),"texture":"paper","texture_depth":0.75,
            "adaptive_stabilizer":true,"variation":{"size":0.4,"angle":18,"seed":923}}),
    );
    dab(&mut s);
    let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!(
        "target/test-output/brush-tips-project/{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&directory).unwrap();
    let path = directory.join("flat-tip.mcp");
    call(&mut s, "document.save", json!({"path":path}));
    let mut opened = fixture();
    call(&mut opened, "document.open", json!({"path":path}));
    assert_eq!(content(&opened), content(&s));
    assert_eq!(opened.parameters.tip_shape, TipShape::Square);
    assert_eq!(opened.parameters.tip_roundness, 0.5);
    assert_eq!(opened.parameters.tip_angle, 90.);
    assert_eq!(opened.parameters.tip_bitmap, s.parameters.tip_bitmap);
    assert_eq!(opened.parameters.texture, Texture::Paper);
    assert_eq!(opened.parameters.texture_depth, 0.75);
    assert!(opened.parameters.adaptive_stabilizer);
    assert_eq!(opened.parameters.variation, s.parameters.variation);
    outcome(&mut s);
    outcome(&mut opened);
}

#[test]
fn pattern_validation_state_and_settings_remain_portable_and_keep_legacy_defaults() {
    let mut s = fixture();
    let initial = s.parameter_state();
    let saved = json!(s.parameters);
    for (key, default) in [
        ("tip_bitmap", json!("")),
        ("texture", json!("none")),
        ("texture_depth", json!(1.)),
        ("texture_scale", json!(1)),
    ] {
        assert_eq!(initial[key], default);
        assert!(saved.get(key).is_none());
    }
    let bitmap = codec::base64(&[128; 4096]);
    let args =
        json!({"tip_bitmap":bitmap,"texture":"paper","texture_depth":0.5,"texture_scale":2.0});
    call(&mut s, "brush.set", args.clone());
    let source = s.parameters.tip_bitmap.clone();
    call(&mut s, "brush.set", json!({"radius":14}));
    assert!(std::ptr::eq(
        source.pixels(),
        s.parameters.tip_bitmap.pixels()
    ));
    let settings = Settings::decode(&json!({"painting":args}).to_string(), PathBuf::new()).unwrap();
    let mut current = Parameters::default();
    settings.painting.apply(&mut current);
    assert_eq!(current.tip_bitmap, source);
    assert_eq!(current.texture_scale, 2);
    assert_eq!(current.texture, Texture::Paper);
    let reset = Settings::defaults(PathBuf::new())
        .painting
        .parameter_patch()
        .unwrap();
    assert!(!current.patched(&reset).unwrap().has_custom_pattern());
    let state = call(
        &mut s,
        "context.read",
        json!({"resources":["painting.tool"]}),
    );
    let tool = &state["resources"]["painting.tool"]["value"];
    crate::plugins::validate(&pipeline::resource_schema("painting.tool"), tool).unwrap();
    assert_eq!(tool["parameters"]["tip_bitmap"], bitmap);
    assert_eq!(tool["capabilities"]["pattern"], true);
    let mut bad_bits = bitmap.clone();
    bad_bits.replace_range(5461..5462, "B");
    let rev = s.revision;
    let before = s.parameters.clone();
    for bad in [
        json!({"tip_bitmap":bad_bits}),
        json!({"tip_bitmap":bitmap.clone()+"A"}),
        json!({"tip_bitmap":codec::base64(&[0;4096])}),
        json!({"tip_bitmap":"abc"}),
        json!({"tip_bitmap":codec::base64(&[255;4097])}),
        json!({"texture":"silk"}),
        json!({"texture_scale":1.5}),
        json!({"texture_scale":0}),
        json!({"texture_scale":9}),
        json!({"texture_depth":1.00000001}),
        json!({"texture_depth":-0.01}),
    ] {
        assert!(s.apply(Action::new("brush.set", bad.clone())).is_err());
        assert!(Settings::decode(&json!({"painting":bad}).to_string(), PathBuf::new()).is_err());
        assert_eq!(s.parameters, before);
        assert_eq!(s.revision, rev);
    }
    outcome(&mut s);
}

#[test]
fn pattern_bitmap_and_document_dots_match_rgba_and_mask_stencils_with_one_undo() {
    for masked in [false, true] {
        let mut s = fixture();
        let mask = masked.then(|| {
            call(
                &mut s,
                "mask.create",
                json!({"owner":{"kind":"layer","id":1}}),
            )["mask_id"]
                .as_u64()
                .unwrap()
        });
        configure(
            &mut s,
            json!({"tip_roundness":1,"tip_bitmap":codec::base64(&[128;4096]),"texture":"dots","color":"#000000"}),
        );
        let before = content(&s);
        dab(&mut s);
        let expected: Vec<u8> = (0..W * H)
            .map(|i| {
                let dx = (i % W) as i32 - 3;
                let dy = (i / W) as i32 - 3;
                if dx * dx + dy * dy <= 6 {
                    128
                } else {
                    0
                }
            })
            .collect();
        if let Some(id) = mask {
            assert_eq!(
                raw_mask(&s, id),
                expected.iter().map(|&v| 255 - v).collect::<Vec<_>>()
            );
        } else {
            assert_eq!(
                s.doc.layers[0].pixels,
                expected
                    .iter()
                    .map(|&v| (v as u32) << 24)
                    .collect::<Vec<_>>()
            );
        }
        let painted = content(&s);
        call(&mut s, "history.undo", json!({}));
        assert_eq!(content(&s), before);
        call(&mut s, "history.redo", json!({}));
        assert_eq!(content(&s), painted);
        outcome(&mut s);
    }
}

#[test]
fn pattern_disabled_provider_rejects_before_down_but_can_still_use_analytic_tips() {
    let mut s = fixture();
    let plugin = Arc::get_mut(s.registry.native_plugins.get_mut("painting").unwrap()).unwrap();
    let original = plugin.replace_tool_options_features_for_test(0).unwrap();
    plugin.replace_tool_options_features_for_test(original & !abi::TOOL_OPTION_PATTERN);
    assert_eq!(
        s.apply(Action::new("brush.tip.capture", json!({})))
            .unwrap_err()
            .code,
        "tool_options_unsupported"
    );
    for patch in [
        json!({"texture":"paper"}),
        json!({"texture":"none","tip_bitmap":codec::base64(&[128;4096])}),
    ] {
        configure(&mut s, patch);
        let before = content(&s);
        let rev = s.revision;
        assert_eq!(
            s.pointer(sample(PointerPhase::Down, 0)).unwrap_err().code,
            "tool_options_unsupported"
        );
        assert_eq!(s.revision, rev);
        assert_eq!(content(&s), before);
        assert!(s.pointer_checkpoint.is_none() && !s.stroke.active());
    }
    configure(&mut s, json!({"texture":"none","tip_bitmap":""}));
    dab(&mut s);
    assert_eq!(s.doc.layers[0].pixels, square());
}

#[test]
fn adaptive_stabilizer_skips_empty_down_and_closes_at_the_real_pen_lift() {
    let mut s = fixture();
    configure(
        &mut s,
        json!({"radius":0.5,"tip_roundness":1,"pressure_opacity":true,"stabilizer":1.0}),
    );
    call(&mut s, "brush.stabilizer.adaptive", json!({}));
    let before = content(&s);
    for (phase, x, pressure, time) in [
        (PointerPhase::Down, 0.5, 0., 0),
        (PointerPhase::Move, 4.5, 1., 4),
        (PointerPhase::Up, 6.5, 0., 8),
    ] {
        s.pointer(Pointer {
            phase,
            x,
            y: 3.5,
            pressure,
            time,
            ..sample(phase, 0)
        })
        .unwrap();
    }
    let row = &s.doc.layers[0].pixels[3 * W..4 * W];
    assert_eq!(&row[..4], &[0; 4]);
    assert_eq!(row[4] >> 24, 255);
    assert!(row[6] >> 24 > 0);
    call(&mut s, "history.undo", json!({}));
    assert_eq!(content(&s), before);
    call(&mut s, "history.redo", json!({}));
    call(&mut s, "brush.stabilizer.classic", json!({}));
    assert!(!s.parameters.adaptive_stabilizer);
    outcome(&mut s);
}

#[test]
fn variation_uses_shared_schema_and_resets_without_changing_swatches_or_legacy_bytes() {
    let mut s = fixture();
    let legacy = json!(s.parameters);
    for key in ["adaptive_stabilizer", "variation"] {
        assert!(legacy.get(key).is_none());
    }
    let original = s.parameters.clone();
    let rev = s.revision;
    for bad in [
        json!({"variation":{"size":1.00000001}}),
        json!({"variation":{"angle":181}}),
        json!({"variation":{"opacity":-0.01}}),
        json!({"variation":{"scatter":2.1}}),
        json!({"variation":{"seed":4294967296u64}}),
        json!({"variation":{"seed":1.5}}),
        json!({"variation":{"color":1.2}}),
        json!({"variation":{"pressure":true}}),
        json!({"adaptive_stabilizer":"adaptive"}),
    ] {
        assert!(s.apply(Action::new("brush.set", bad.clone())).is_err());
        assert!(Settings::decode(&json!({"painting":bad}).to_string(), PathBuf::new()).is_err());
        assert_eq!(s.revision, rev);
        assert_eq!(s.parameters, original);
    }
    let patch = json!({"adaptive_stabilizer":true,"variation":{"size":0.4,"opacity":0.1,"color":1.,"angle":180.,"scatter":0.6,"seed":4294967295u64}});
    let setting = Settings::decode(&json!({"painting":patch}).to_string(), PathBuf::new()).unwrap();
    let mut current = original.clone();
    setting.painting.apply(&mut current);
    call(&mut s, "brush.set", patch);
    assert_eq!(current, s.parameters);
    assert_eq!(s.parameters.variation.seed, u32::MAX);
    let state = call(
        &mut s,
        "context.read",
        json!({"resources":["painting.tool"]}),
    );
    let tool = &state["resources"]["painting.tool"]["value"];
    crate::plugins::validate(&pipeline::resource_schema("painting.tool"), tool).unwrap();
    assert_eq!(tool["capabilities"]["dynamics"], true);
    assert_eq!(tool["parameters"]["adaptive_stabilizer"], true);
    assert_eq!(tool["parameters"]["variation"]["seed"], u32::MAX);
    call(&mut s, "brush.variation.soft", json!({}));
    assert_eq!(s.parameters.variation.scatter, 0.);
    assert_eq!(s.parameters.variation.angle, 8.);
    call(&mut s, "brush.variation.scatter", json!({}));
    assert!(s.parameters.variation.scatter > 1.);
    call(&mut s, "brush.variation.off", json!({}));
    call(&mut s, "brush.stabilizer.classic", json!({}));
    assert_eq!(s.parameters, original);
    outcome(&mut s);
}

#[test]
fn three_point_pressure_is_shared_by_the_tool_presets_settings_and_automation() {
    use crate::configuration::brush_presets::PresetParameters;
    let mut s = fixture();
    let original = s.parameters.clone();
    let rev = s.revision;
    for value in [
        json!([5]),
        json!([5, 90]),
        json!([5, 66, 34]),
        json!([0, 5, 90, 90]),
        json!([15, 60.5, 90]),
        json!([0, 5, 102]),
        json!(null),
    ] {
        let args = json!({"pressure_curve":value});
        assert!(s.apply(Action::new("brush.set", args.clone())).is_err());
        assert!(Settings::decode(&json!({"painting":args}).to_string(), PathBuf::new()).is_err());
        assert_eq!(s.parameters, original);
        assert_eq!(s.revision, rev);
    }
    let patch = json!({"pressure_gamma":2,"pressure_curve":[6,75,92],"minimum_radius":0.2,"pressure_size":true,"pressure_opacity":true,"minimum_opacity":0.2});
    let settings =
        Settings::decode(&json!({"painting":patch}).to_string(), PathBuf::new()).unwrap();
    let mut restored = original.clone();
    settings.painting.apply(&mut restored);
    call(&mut s, "brush.set", patch);
    assert_eq!(s.parameters, restored);
    assert_eq!(
        settings.painting.parameter_patch().unwrap()["pressure_curve"],
        json!([6, 75, 92])
    );
    let preset = PresetParameters::capture(&s.parameters).unwrap();
    let saved = preset.value().unwrap();
    assert_eq!(saved["pressure_curve"], json!([6, 75, 92]));
    assert_eq!(
        PresetParameters::decode_value(&saved)
            .unwrap()
            .apply_to(&original)
            .unwrap(),
        restored
    );
    let response = s.parameters.brush(false, 0.5, true);
    assert!((response.radius - restored.radius * 0.8).abs() < 0.0001);
    assert!((response.opacity - restored.opacity * 0.8).abs() < 0.0001);
    assert_eq!(s.parameters.brush(false, 0., true).opacity, 0.);
    assert_eq!(
        s.parameters.brush(false, 0.5, false).opacity,
        restored.opacity
    );
    let state = call(
        &mut s,
        "context.read",
        json!({"resources":["painting.tool"]}),
    );
    let tool = &state["resources"]["painting.tool"]["value"];
    crate::plugins::validate(&pipeline::resource_schema("painting.tool"), tool).unwrap();
    assert_eq!(tool["capabilities"]["pressure_curve"], true);
    assert_eq!(tool["parameters"]["pressure_curve"], json!([6, 75, 92]));
    call(&mut s, "brush.pressure.taper", json!({}));
    assert_eq!(s.parameters.pressure_curve.points(), Some([12, 45, 87]));
    call(&mut s, "brush.pressure.gamma", json!({}));
    assert!(s.parameters.pressure_curve.is_empty());
    assert_eq!(s.parameters.pressure_gamma, 2.);
    call(&mut s, "brush.pressure.light", json!({}));
    call(&mut s, "brush.set", json!({"radius":3}));
    assert_eq!(s.parameters.pressure_curve.points(), Some([43, 69, 87]));
    call(&mut s, "brush.set", json!({"pressure_gamma":1.5}));
    assert!(s.parameters.pressure_curve.is_empty());
    outcome(&mut s);
}

#[test]
fn curved_mid_pressure_applies_the_same_opacity_floor_to_rgba_and_raw_mask() {
    for masked in [false, true] {
        let mut s = fixture();
        let mask = masked.then(|| {
            call(
                &mut s,
                "mask.create",
                json!({"owner":{"kind":"layer","id":1}}),
            )["mask_id"]
                .as_u64()
                .unwrap()
        });
        configure(
            &mut s,
            json!({"pressure_opacity":true,"pressure_gamma":3.0,"pressure_curve":[10,75,90],"minimum_opacity":0.2,"color":"#000000"}),
        );
        let before = content(&s);
        call(
            &mut s,
            "canvas.stroke",
            json!({"points":[{"x":3.5,"y":3.5,"pressure":0.5,"pen":true,"time":100}]}),
        );
        let center = 3 * W + 3;
        if let Some(id) = mask {
            assert_eq!(raw_mask(&s, id)[center], 51);
        } else {
            assert_eq!(s.doc.layers[0].pixels[center] >> 24, 204);
        }
        let after = content(&s);
        call(&mut s, "history.undo", json!({}));
        assert_eq!(content(&s), before);
        call(&mut s, "history.redo", json!({}));
        assert_eq!(content(&s), after);
        outcome(&mut s);
    }
}

#[test]
fn preview_matches_a_real_native_contact_and_shares_no_document_pixels() {
    for capped in [false, true] {
        let mut s = fixture();
        call(&mut s, "canvas.new", json!({"width":192,"height":48}));
        configure(
            &mut s,
            json!({
                "radius":9,"pressure_size":true,"pressure_opacity":true,
                "pressure_curve":[16,55,80],"minimum_opacity":0.2,"stabilizer":0.35,
                "adaptive_stabilizer":true,"texture":"canvas","texture_depth":0.75,
                "tip_bitmap":codec::base64(&[188;4096]),"tip_angle":28,"flow":0.4,
                "variation":{"opacity":0.2,"scatter":0.3,"angle":29,"seed":105},
                "opacity_mode":if capped{"stroke"}else{"dab"}
            }),
        );
        let original = s.parameters.clone();
        let before = content(&s);
        let rev = s.revision;
        let history = s.doc.history_bytes();
        let sample = call(&mut s, "brush.preview", json!({}));
        assert_eq!(sample["tool_id"], "brush");
        assert_eq!(sample["width"], 192);
        assert_eq!(sample["height"], 48);
        assert_eq!(sample["format"], "a8");
        assert_eq!(sample["radius"].as_f64(), Some(6.));
        let coverage = codec::decode_base64(sample["data"].as_str().unwrap(), 12288).unwrap();
        assert_eq!(coverage.len(), 192 * 48);
        assert!(coverage.iter().any(|&a| a != 0));
        assert_eq!(
            call(
                &mut s,
                "brush.preview",
                json!({"overrides":{"symmetry":"both"}})
            ),
            sample
        );
        assert_eq!(s.revision, rev);
        assert_eq!(s.parameters, original);
        assert_eq!(content(&s), before);
        assert_eq!(s.doc.history_bytes(), history);
        call(&mut s, "brush.set", json!({"radius":6}));
        for i in 0..=48 {
            let t = i as f32 / 48.;
            let weight = 4. * t * (1. - t);
            let x = 14. + 164. * t;
            let y = 24. + 19. * weight * (1. - 2. * t);
            s.pointer(Pointer {
                phase: match i {
                    0 => PointerPhase::Down,
                    48 => PointerPhase::Up,
                    _ => PointerPhase::Move,
                },
                x,
                y,
                pressure: 0.04 + 0.96 * weight,
                time: 8 * i,
                view_x: Some(x),
                view_y: Some(y),
                pen: true,
                eraser: false,
                tool_override: None,
            })
            .unwrap();
        }
        let actual = s.doc.layers[0]
            .pixels
            .iter()
            .map(|&px| (px >> 24) as u8)
            .collect::<Vec<_>>();
        assert_eq!(
            actual.iter().zip(&coverage).position(|(a, b)| a != b),
            None,
            "capped = {capped}"
        );
        call(&mut s, "history.undo", json!({}));
        assert_eq!(content(&s), before);
        outcome(&mut s);
    }
}

#[test]
fn preview_reads_the_requested_preset_without_finishing_live_contacts_or_switching_tools() {
    use crate::configuration::brush_presets::PresetParameters;
    let mut s = fixture();
    configure(&mut s, json!({"pressure_curve":[17,45,91],"flow":0.3}));
    let captured = PresetParameters::capture(&s.parameters).unwrap();
    let id = s
        .brush_presets
        .insert("Flats".into(), "painting".into(), "brush".into(), captured)
        .unwrap();
    let saved = call(&mut s, "brush.preview", json!({}));
    call(
        &mut s,
        "brush.set",
        json!({"flow":1,"pressure_gamma":2,"radius":23}),
    );
    s.pointer(sample(PointerPhase::Down, 0)).unwrap();
    let checkpoint = s.revision;
    let original = s.parameters.clone();
    let history = s.doc.history_bytes();
    let observed = call(
        &mut s,
        "brush.preview",
        json!({"preset_id":id,"expected_library_token":1}),
    );
    assert_eq!(saved, observed);
    assert_ne!(
        saved,
        call(&mut s, "brush.preview", json!({"tool_id":"pencil"}))
    );
    let erase = call(
        &mut s,
        "brush.preview",
        json!({"tool_id":"eraser","overrides":{"flow":0}}),
    );
    assert_eq!(erase["tool_id"], "eraser");
    assert_eq!(erase["data"], codec::base64(&[0; 192 * 48]));
    for (args, code) in [
        (json!({"tool_id":"hand"}), "brush_preview"),
        (json!({"tool_id":"missing"}), "unknown_tool"),
        (json!({"tool_id":"ink","preset_id":id}), "invalid_arguments"),
        (json!({"preset_id":4294}), "unknown_preset"),
        (
            json!({"preset_id":id,"expected_library_token":2}),
            "preset_library_changed",
        ),
        (
            json!({"overrides":{"pressure_curve":[90,40,55]}}),
            "invalid_arguments",
        ),
    ] {
        assert_eq!(
            s.apply(Action::new("brush.preview", args))
                .unwrap_err()
                .code,
            code
        );
    }
    assert!(s.stroke.active() && s.pointer_checkpoint.is_some());
    assert_eq!(s.revision, checkpoint);
    assert_eq!(s.doc.history_bytes(), history);
    assert_eq!(s.parameters, original);
    assert_eq!(s.selected_tool, "brush");
    s.pointer(sample(PointerPhase::Up, 1)).unwrap();
    outcome(&mut s);
}

#[test]
fn pressure_curve_provider_gate_rejects_before_down_then_accepts_gamma() {
    let mut s = fixture();
    let native = Arc::get_mut(s.registry.native_plugins.get_mut("painting").unwrap()).unwrap();
    let original = native.replace_tool_options_features_for_test(0).unwrap();
    native.replace_tool_options_features_for_test(original & !abi::TOOL_OPTION_PRESSURE_CURVE);
    configure(&mut s, json!({"pressure_curve":[12,45,87]}));
    let before = content(&s);
    let revision = s.revision;
    assert_eq!(
        s.pointer(sample(PointerPhase::Down, 0)).unwrap_err().code,
        "tool_options_unsupported"
    );
    assert_eq!(s.revision, revision);
    assert_eq!(content(&s), before);
    assert!(!s.stroke.active() && s.pointer_checkpoint.is_none());
    call(&mut s, "brush.pressure.gamma", json!({}));
    dab(&mut s);
    assert_eq!(s.doc.layers[0].pixels, square());
}

#[test]
fn variation_provider_gate_precedes_drawing_and_does_not_change_default_strokes() {
    let mut s = fixture();
    let native = Arc::get_mut(s.registry.native_plugins.get_mut("painting").unwrap()).unwrap();
    let original = native.replace_tool_options_features_for_test(0).unwrap();
    native.replace_tool_options_features_for_test(original & !abi::TOOL_OPTION_DYNAMICS);
    for patch in [
        json!({"adaptive_stabilizer":true}),
        json!({"adaptive_stabilizer":false,"variation":{"size":0.2}}),
    ] {
        configure(&mut s, patch);
        let before = content(&s);
        let rev = s.revision;
        assert_eq!(
            s.pointer(sample(PointerPhase::Down, 0)).unwrap_err().code,
            "tool_options_unsupported"
        );
        assert!(!s.stroke.active() && s.pointer_checkpoint.is_none());
        assert_eq!(s.revision, rev);
        assert_eq!(content(&s), before);
    }
    call(&mut s, "brush.variation.off", json!({}));
    dab(&mut s);
    assert_eq!(s.doc.layers[0].pixels, square());
}

#[test]
fn capture_reads_only_the_active_raster_and_publishes_one_reversible_parameter_revision() {
    let mut s = fixture();
    configure(
        &mut s,
        json!({"tip_roundness":1,"radius":0.5,"opacity":0.5,"color":"#000000"}),
    );
    dab(&mut s);
    let art = content(&s);
    let history = s.doc.history_bytes();
    let before = s.revision;
    let captured = call(&mut s, "brush.tip.capture", json!({"source":"ink"}));
    assert_eq!(captured["revision"], before + 1);
    assert_eq!(s.revision, before + 1);
    assert_eq!(captured["tip_bitmap"], codec::base64(&[128; 4096]));
    assert_eq!(s.parameters.tip_bitmap.pixels(), &[128; 4096]);
    assert_eq!(s.parameters.tip_shape, TipShape::Square);
    assert_eq!(s.parameters.tip_roundness, 1.);
    assert_eq!(s.parameters.hardness, 1.);
    assert_eq!(s.parameters.opacity, 0.5);
    assert_eq!(content(&s), art);
    assert_eq!(s.doc.history_bytes(), history);
    let nodes = s.registry.node_catalog();
    assert_eq!(
        nodes["action.brush.tip.capture"].parameters_schema["properties"]["source"]["enum"],
        json!(["alpha", "ink", "selection"])
    );
    call(&mut s, "history.undo", json!({}));
    assert!(s.doc.layers[0].pixels.iter().all(|&p| p == 0));
    assert_eq!(s.parameters.tip_bitmap.pixels(), &[128; 4096]);
    call(&mut s, "brush.set", json!({"opacity":1}));
    dab(&mut s);
    assert_eq!(content(&s), art);
    call(&mut s, "brush.tip.clear", json!({}));
    assert!(s.parameters.tip_bitmap.is_empty());
    assert_eq!(s.parameters.tip_shape, TipShape::Round);
    outcome(&mut s);
}

#[test]
fn capture_preserves_selection_pixels_prior_tip_and_contact_on_empty_or_failed_edits() {
    let mut s = fixture();
    configure(
        &mut s,
        json!({"tip_bitmap":codec::base64(&[111;4096]),"tip_angle":30}),
    );
    let before = s.state();
    for (source, code) in [
        ("alpha", "empty_brush_tip"),
        ("ink", "empty_brush_tip"),
        ("selection", "no_selection"),
    ] {
        assert_eq!(
            s.apply(Action::new("brush.tip.capture", json!({"source":source})))
                .unwrap_err()
                .code,
            code
        );
        assert_eq!(s.state(), before);
    }
    let mut selected = vec![0; W * H];
    selected[W + 2] = 190;
    s.doc
        .set_selection(SelectionState {
            current: Some(Mask::new(W, H, selected).unwrap()),
            previous: None,
        })
        .unwrap();
    s.replay_boundary().unwrap();
    let selection = s.doc.selection().clone();
    let before = s.parameters.clone();
    let art = content(&s);
    let result = call(
        &mut s,
        "pipeline.run",
        json!({"atomic":true,"steps":[
            {"id":"sample","action":"brush.tip.capture","args":{"source":"selection"}},
            {"id":"fail","action":"layer.select","args":{"index":15}}
        ]}),
    );
    assert_eq!(result["rolled_back"], true);
    assert_eq!(s.parameters, before);
    assert_eq!(content(&s), art);
    let rev = s.revision;
    s.journal.as_mut().unwrap().fail_next_write_after(7);
    assert!(s
        .apply(Action::new(
            "brush.tip.capture",
            json!({"source":"selection"})
        ))
        .is_err());
    assert_eq!(s.revision, rev);
    assert_eq!(s.parameters, before);
    s.replay_error = None;
    call(&mut s, "brush.tip.capture", json!({"source":"selection"}));
    assert_eq!(s.parameters.tip_bitmap.pixels(), &[190; 4096]);
    assert_eq!(s.doc.selection(), &selection);
    assert_eq!(content(&s), art);
    s.pointer(sample(PointerPhase::Down, 0)).unwrap();
    assert_eq!(
        s.apply(Action::new(
            "brush.tip.capture",
            json!({"source":"selection"})
        ))
        .unwrap_err()
        .code,
        "stroke_active"
    );
    assert!(s.stroke.active());
    s.pointer(sample(PointerPhase::Up, 1)).unwrap();
    outcome(&mut s);
}
