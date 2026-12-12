//! Exercise actual keyboard events against the same panel artists use.
use super::{
    tests::{native_multi, panel_frame},
    *,
};

fn frame(app: &mut Studio, ctx: &Context, events: Vec<Event>) {
    let time = ctx.input(|i| i.time) + 1. / 60.;
    panel_frame(app, ctx, vec2(410., 1800.), events, time);
}
fn key(key: Key) -> Event {
    Event::Key {
        key,
        physical_key: Some(key),
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}
fn setup() -> (Studio, Context, Vec<u64>) {
    let (mut app, ids) = native_multi();
    app.editor.session.runtime = "desktop";
    let ctx = Context::default();
    frame(&mut app, &ctx, vec![]);
    (app, ctx, ids)
}
fn command(app: &mut Studio, ctx: &Context, id: &str) {
    app.editor.begin_plugin_command(id);
    assert_eq!(
        app.editor.session.ui_effects.back().map(|item| &item["id"]),
        Some(&json!(id)),
        "{}",
        app.editor.status
    );
    app.consume_ui_effects(ctx);
    frame(app, ctx, vec![]);
}
fn search(app: &mut Studio, ctx: &Context, query: &str) {
    command(app, ctx, "layer.find");
    let id = text_focus::search_key(app.editor.session.doc.identity);
    assert!(ctx.memory(|m| m.has_focus(id)));
    frame(app, ctx, vec![Event::Text(query.into())]);
}
#[test]
fn find_only_selects_on_enter_and_escape_keeps_the_other_filters() {
    let (mut app, ctx, ids) = setup();
    let identity = app.editor.session.doc.identity;
    let key_id = LayerFilter::key(identity);
    let revision = app.editor.session.revision;
    ctx.data_mut(|d| {
        d.insert_temp(
            key_id,
            LayerFilter {
                visible: Some(true),
                ..Default::default()
            },
        )
    });
    search(&mut app, &ctx, "L0");
    assert_eq!(app.editor.session.revision, revision);
    assert_eq!(app.editor.session.doc.selected_layer_ids(), ids[1..3]);
    frame(&mut app, &ctx, vec![key(Key::Escape)]);
    let filter = ctx.data_mut(|d| d.get_temp::<LayerFilter>(key_id)).unwrap();
    assert!(filter.query.is_empty());
    assert_eq!(filter.visible, Some(true));
    assert_eq!(app.editor.session.revision, revision);
    for (query, expected) in [("L0", ids[0]), ("L", ids[3]), ("missing", ids[3])] {
        let before = app.editor.session.revision;
        search(&mut app, &ctx, query);
        assert_eq!(app.editor.session.revision, before);
        frame(&mut app, &ctx, vec![key(Key::Enter)]);
        let doc = &app.editor.session.doc;
        assert_eq!(doc.layer_id(doc.active), expected);
        assert_eq!(doc.selected_layer_ids(), vec![expected]);
        assert_eq!(
            app.editor.session.revision,
            before + u64::from(query != "missing")
        );
    }
}
#[test]
fn candidate_confirmation_does_not_jump_to_a_layer() {
    let (mut app, ctx, ids) = setup();
    assert!(app
        .editor
        .core("layer.rename", json!({"layer_id":ids[0],"name":"線画"})));
    let revision = app.editor.session.revision;
    command(&mut app, &ctx, "layer.find");
    frame(&mut app, &ctx, vec![Event::Ime(ImeEvent::Enabled)]);
    frame(
        &mut app,
        &ctx,
        vec![Event::Ime(ImeEvent::Preedit("xi".into()))],
    );
    frame(
        &mut app,
        &ctx,
        vec![Event::Ime(ImeEvent::Commit("線".into())), key(Key::Enter)],
    );
    let id = text_focus::search_key(app.editor.session.doc.identity);
    assert!(ctx.memory(|m| m.has_focus(id)));
    assert_eq!(app.editor.session.revision, revision);
    frame(&mut app, &ctx, vec![key(Key::Enter)]);
    assert_eq!(app.editor.session.doc.selected_layer_ids(), vec![ids[0]]);
}

#[test]
fn enter_skips_context_but_only_inspects_folders_and_adjustments() {
    let (mut app, ctx, ids) = setup();
    assert!(app.editor.core(
        "group.create",
        json!({"members":[{"kind":"layer","id":ids[0]}],"name":"Hair folder"})
    ));
    assert!(app.editor.core("adjustment.create",json!({"node_type":"compositing.filter","parameters":{"filter":"invert","amount":0.5},"parent_id":0,"name":"Tone correction"})));
    let revision = app.editor.session.revision;
    let selection = app.editor.session.doc.selected_layer_ids();
    for (query, group, adjustment) in [
        ("Hair folder", Some(1u64), None),
        ("Tone correction", None, Some(1u64)),
    ] {
        search(&mut app, &ctx, query);
        frame(&mut app, &ctx, vec![key(Key::Enter)]);
        assert_eq!(app.editor.focused_group_ui(&ctx), group);
        assert_eq!(app.editor.focused_adjustment_ui(&ctx), adjustment);
        assert_eq!(app.editor.session.doc.selected_layer_ids(), selection);
        assert_eq!(app.editor.session.revision, revision);
        command(&mut app, &ctx, "layer.rename.focus");
        let name = if group.is_some() {
            "group-name"
        } else {
            "adjustment-name"
        };
        assert!(ctx.memory(|m| m.has_focus(Id::new((
            name,
            app.editor.session.doc.identity,
            1u64
        )))));
        frame(&mut app, &ctx, vec![key(Key::Escape)]);
    }
    search(&mut app, &ctx, "L0");
    frame(&mut app, &ctx, vec![key(Key::Enter)]);
    assert_eq!(app.editor.focused_group_ui(&ctx), None);
    assert_eq!(app.editor.focused_adjustment_ui(&ctx), None);
    assert_eq!(app.editor.session.doc.selected_layer_ids(), vec![ids[0]]);
}
#[test]
fn rename_replaces_the_whole_unicode_name_and_does_not_overwrite_external_edits() {
    let (mut app, ctx, ids) = setup();
    assert!(app
        .editor
        .core("layer.rename", json!({"name":"髪のベース"})));
    let revision = app.editor.session.revision;
    let name = Id::new(("layer-name", app.editor.session.doc.identity, ids[2]));
    for (draft, finish) in [("Cancel", Key::Escape), ("線画", Key::Enter)] {
        command(&mut app, &ctx, "layer.rename.focus");
        assert!(ctx.memory(|m| m.has_focus(name)));
        frame(&mut app, &ctx, vec![Event::Text(draft.into())]);
        assert_eq!(app.editor.session.revision, revision);
        frame(&mut app, &ctx, vec![key(finish)]);
    }
    assert_eq!(app.editor.session.revision, revision + 1);
    assert_eq!(app.editor.session.doc.layer_name(2), "線画");
    command(&mut app, &ctx, "layer.rename.focus");
    frame(&mut app, &ctx, vec![Event::Text("My draft".into())]);
    assert!(app
        .editor
        .core("layer.rename", json!({"name":"Newer name"})));
    frame(&mut app, &ctx, vec![key(Key::Enter)]);
    assert_eq!(app.editor.session.doc.layer_name(2), "Newer name");
    assert_eq!(app.editor.session.revision, revision + 2);
    assert_eq!(
        ctx.data_mut(|d| d.get_temp::<String>(name)).as_deref(),
        Some("My draft")
    );
}
#[test]
fn group_shortcut_focuses_the_new_folder_and_stale_focus_requests_expire() {
    let (mut app, ctx, _) = setup();
    let identity = app.editor.session.doc.identity;
    app.editor.begin_plugin_command("layer.find");
    app.editor.actions.push(Action::UiCommand(10200));
    app.run_actions(&ctx);
    app.consume_ui_effects(&ctx);
    frame(&mut app, &ctx, vec![]);
    let group = app.editor.focused_group_ui(&ctx).unwrap();
    assert!(ctx.memory(|m| m.has_focus(Id::new(("group-name", identity, group)))));
    let before = app.editor.session.revision;
    frame(&mut app, &ctx, vec![Event::Text("Hair".into())]);
    frame(&mut app, &ctx, vec![key(Key::Escape)]);
    assert_eq!(app.editor.session.revision, before);
    assert!(!ctx.memory(|m| m.has_focus(text_focus::search_key(identity))));
}
#[test]
fn a_detached_panel_receives_focus_even_before_native_window_registration() {
    let (mut app, ctx, _) = setup();
    ctx.set_embed_viewports(false);
    let slot = app.dock.find_tab(&Panel::Layers).unwrap();
    app.dock.remove_tab(slot);
    let surface = app.dock.add_window(vec![Panel::Layers]);
    let target = ViewportId::from_hash_of(("micopi-plugin-viewport", surface.0));
    app.editor.begin_plugin_command("layer.find");
    let out = ctx.run(RawInput::default(), |ctx| {
        ctx.show_viewport_deferred(target, ViewportBuilder::default(), |_, _| {});
        app.consume_ui_effects(ctx);
    });
    assert!(out.viewport_output[&target]
        .commands
        .iter()
        .any(|cmd| matches!(cmd, ViewportCommand::Focus)));
    let mut raw = RawInput {
        viewport_id: target,
        focused: true,
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(290., 1220.))),
        ..Default::default()
    };
    raw.viewports.insert(
        target,
        ViewportInfo {
            parent: Some(ViewportId::ROOT),
            ..Default::default()
        },
    );
    let _ = ctx.run(raw, |ctx| {
        CentralPanel::default().show(ctx, |ui| app.editor.layers_ui(ui));
        assert!(
            ctx.memory(|m| m.has_focus(text_focus::search_key(app.editor.session.doc.identity)))
        );
    });
}
