//! Exercise the real panel and native-backed selection path without OS input.
use super::tests::{label, native_multi, panel_frame};
use super::*;
use crate::application::ToolKind;

fn set_filter(app: &Studio, ctx: &Context, filter: LayerFilter) {
    ctx.data_mut(|d| d.insert_temp(LayerFilter::key(app.editor.session.doc.identity), filter));
}

fn click_button(app: &mut Studio, ctx: &Context, title: &str, time: f64) {
    let size = vec2(248., 1440.);
    let mut point = None;
    for n in 0..3 {
        let out = panel_frame(app, ctx, size, vec![], time + n as f64);
        point = out.shapes.iter().find_map(|s| label(&s.shape, title));
    }
    let pos = point.unwrap_or_else(|| panic!("missing button {title}"));
    assert!(Rect::from_min_size(Pos2::ZERO, size).contains(pos));
    let button = |pressed| Event::PointerButton {
        pos,
        pressed,
        button: PointerButton::Primary,
        modifiers: Modifiers::NONE,
    };
    panel_frame(
        app,
        ctx,
        size,
        vec![Event::PointerMoved(pos), button(true)],
        time + 3.,
    );
    // Keep press and release on separate frames inside egui's click window.
    panel_frame(app, ctx, size, vec![button(false)], time + 3.05);
}

#[test]
fn replacing_then_adding_matches_keeps_mask_focus_until_the_active_layer_is_excluded() {
    let (mut app, ids) = native_multi();
    let ctx = Context::default();
    assert!(app.editor.core(
        "mask.create",
        json!({"owner":{"kind":"layer","id":ids[2]},"select":false})
    ));
    assert!(app
        .editor
        .core("mask.target", json!({"target":{"kind":"mask","id":1}})));
    assert!(app.editor.core(
        "layer.set",
        json!({"layer_id":ids[0],"color_label":"blue","visible":false})
    ));
    assert!(app.editor.core(
        "layer.set",
        json!({"layer_id":ids[3],"color_label":"blue","pixel_locked":true})
    ));
    set_filter(
        &app,
        &ctx,
        LayerFilter {
            color: Some(LayerColor::Blue),
            ..Default::default()
        },
    );
    let count = app
        .editor
        .session
        .replay_journal(false)
        .unwrap()
        .entries
        .len();
    let rev = app.editor.session.revision;
    let history = app.editor.session.doc.history_bytes();
    click_button(&mut app, &ctx, "Add Matches", 0.);
    assert_eq!(app.editor.session.doc.selected_layer_ids(), ids);
    assert_eq!(app.editor.session.doc.active, 2);
    assert!(!app.editor.session.doc.mask_state().target.is_default());
    assert_eq!(app.editor.session.revision, rev + 1);
    click_button(&mut app, &ctx, "Select Matches", 5.);
    assert_eq!(
        app.editor.session.doc.selected_layer_ids(),
        [ids[0], ids[3]]
    );
    assert_eq!(app.editor.session.doc.active, 3);
    assert!(app.editor.session.doc.mask_state().target.is_default());
    assert!(!app.editor.session.doc.layers[0].visible);
    assert!(app.editor.session.doc.pixel_locked(3));
    click_button(&mut app, &ctx, "Clear Filters", 10.);
    assert_eq!(
        app.editor.session.doc.selected_layer_ids(),
        [ids[0], ids[3]]
    );
    assert_eq!(app.editor.session.revision, rev + 2);
    assert_eq!(app.editor.session.doc.history_bytes(), history);
    let journal = app.editor.session.replay_journal(false).unwrap();
    assert_eq!(journal.entries.len(), count + 2);
    assert_eq!(journal.verify(None).unwrap()["valid"], true);
}

#[test]
fn group_context_never_widens_shared_adjustment_targets() {
    let (mut app, ids) = native_multi();
    let ctx = Context::default();
    for index in [0, 3] {
        assert!(app.editor.core(
            "layer.rename",
            json!({"layer_id":ids[index],"name":format!("衣装 {index}")})
        ));
    }
    let create = |app: &mut Studio, members: Value, name: &str| {
        app.editor
            .session
            .apply(crate::application::Action::new(
                "group.create",
                json!({"members":members,"name":name}),
            ))
            .unwrap()["result"]["group_id"]
            .as_u64()
            .unwrap()
    };
    let inner = create(
        &mut app,
        json!([{"kind":"layer","id":ids[0]},{"kind":"layer","id":ids[1]}]),
        "Inside",
    );
    let outer = create(
        &mut app,
        json!([{"kind":"group","id":inner},{"kind":"layer","id":ids[2]}]),
        "衣装 Folder",
    );
    app.editor.focus_group_ui(&ctx, Some(outer));
    let filter = LayerFilter {
        query: "Folder".to_owned(),
        ..Default::default()
    };
    set_filter(&app, &ctx, filter);
    let revision = app.editor.session.revision;
    click_button(&mut app, &ctx, "Select Matches", 0.);
    assert_eq!(app.editor.session.revision, revision);
    assert_eq!(app.editor.focused_group_ui(&ctx), Some(outer));
    let filter = LayerFilter {
        query: "衣装".to_owned(),
        ..Default::default()
    };
    let result = app.editor.layer_search_rows(&ctx, &filter).unwrap();
    assert_eq!(result.rows.len(), 4);
    assert_eq!(result.groups.unwrap().matched_layers, [0, 3]);
    set_filter(&app, &ctx, filter);
    click_button(&mut app, &ctx, "Select Matches", 5.);
    assert_eq!(app.editor.focused_group_ui(&ctx), None);
    let targets = app.editor.session.doc.selected_layer_ids();
    assert_eq!(targets, [ids[0], ids[3]]);
    assert!(app.editor.core(
        "adjustment.create",
        json!({
            "node_type":"compositing.filter","parameters":{"filter":"invert","amount":1},
            "target_layer_ids":targets
        })
    ));
    assert_eq!(
        app.editor.session.doc.groups_state()["adjustments"][0]["target_layer_ids"],
        json!(targets)
    );
    assert!(app.editor.core("history.undo", json!({})));
    assert!(!app.editor.session.doc.has_adjustments());
    assert_eq!(app.editor.session.doc.selected_layer_ids(), targets);
}

#[test]
fn selected_filter_refreshes_and_active_contacts_keep_their_samples() {
    use super::group_delete_ui_tests::{assert_contact, down, finish, studio};
    let mut app = studio(true);
    let ctx = Context::default();
    let filter = LayerFilter {
        selected: Some(false),
        ..Default::default()
    };
    set_filter(&app, &ctx, filter.clone());
    let start = down(&mut app, ToolKind::Brush, true);
    let before = app.editor.session.doc.selected_layer_ids();
    let rev = app.editor.session.revision;
    click_button(&mut app, &ctx, "Add Matches", 0.);
    assert_contact(&app, ToolKind::Brush, true);
    assert_eq!(app.editor.session.revision, rev);
    assert_eq!(app.editor.session.doc.selected_layer_ids(), before);
    finish(&mut app, ToolKind::Brush, start);

    let (mut app, ids) = native_multi();
    let ctx = Context::default();
    set_filter(&app, &ctx, filter.clone());
    click_button(&mut app, &ctx, "Select Matches", 0.);
    assert_eq!(
        app.editor.session.doc.selected_layer_ids(),
        [ids[0], ids[3]]
    );
    assert_eq!(
        &*app.editor.layer_search_rows(&ctx, &filter).unwrap().rows,
        &[1, 2]
    );
}

#[test]
fn result_controls_fit_localized_narrow_and_wide_panels_without_selecting() {
    let old = crate::i18n::current();
    crate::i18n::load_test_catalogs();
    let (mut app, _) = native_multi();
    let before = app.editor.session.state();
    for language in crate::i18n::Language::ALL {
        app.editor.settings.ui.language = language;
        for width in [176., 460.] {
            let ctx = Context::default();
            let size = vec2(width, 1200.);
            set_filter(
                &app,
                &ctx,
                LayerFilter {
                    query: "L0".into(),
                    ..Default::default()
                },
            );
            for n in 0..2 {
                panel_frame(&mut app, &ctx, size, vec![], n as f64);
            }
            let out = panel_frame(&mut app, &ctx, size, vec![], 2.);
            for key in ["Select Matches", "Add Matches", "Clear Filters"] {
                let text = crate::i18n::text_in(language, key);
                let center = out
                    .shapes
                    .iter()
                    .find_map(|s| label(&s.shape, &text))
                    .unwrap_or_else(|| panic!("missing {text} in {language:?} at {width}"));
                assert!(
                    Rect::from_min_size(Pos2::ZERO, size).contains(center),
                    "{key} {language:?} at {width}"
                );
            }
        }
    }
    crate::i18n::set_language(old);
    assert_eq!(app.editor.session.state(), before);
}

#[test]
fn pasted_queries_respect_utf8_byte_limits_and_controls() {
    let mut filter = LayerFilter {
        query: format!("\t{}\n{}", "線".repeat(170), "한글"),
        ..Default::default()
    };
    filter.sanitize_query();
    assert_eq!(filter.query, "線".repeat(170));
    filter.query.push_str("ab");
    filter.sanitize_query();
    assert_eq!(filter.query.len(), 512);
    assert!(crate::application::layer_query::validate(&filter.args()).is_ok());
}
