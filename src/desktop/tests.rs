use super::*;
use crate::platform::windows::desktop_bridge::{PenPhase, PenSample};
pub(super) fn studio() -> Studio {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/test-output/egui");
    std::fs::create_dir_all(&root).unwrap();
    let mut editor = Editor::new(root.join("nonexistent-test-settings.json"), None);
    editor.workspace = Workspace::default();
    let applied = editor.settings.ui.clone();
    Studio {
        pending_group_drag: None,
        capture_writer: Default::default(),
        pending_window_captures: Default::default(),
        native_windows: Default::default(),
        replay: replay::ReplayWindow::default(),
        action_server: None,
        from_core_ui: false,
        pending_captures: Default::default(),
        dock: default_dock(&applied, 1360.),
        editor,
        dock_before_focus: None,
        settings_open: false,
        settings_before: None,
        preferences: preferences::Preferences::default(),
        applied,
        layout_path: root.join("layout.json"),
        layouts: workspaces::Layouts::default(),
        layout_snapshot: String::new(),
        layout_changed: None,
        last_input_frame: None,
        preview: None,
        preview_frames: 0,
        screenshot_requested: false,
        allow_close: false,
        title: String::new(),
    }
}

#[test]
fn painting_defers_workspace_serialization_until_contact_release() {
    let mut app = studio();
    let ctx = Context::default();
    app.layout_snapshot = "not-yet-observed".into();
    app.layout_changed = Some(Instant::now() - Duration::from_secs(2));
    app.editor.input_owned = true;
    app.checkpoint_layout(&ctx);
    assert_eq!(app.layout_snapshot, "not-yet-observed");
    assert!(app.layout_changed.unwrap().elapsed() >= Duration::from_secs(2));
    app.editor.input_owned = false;
    app.last_input_frame = Some(Instant::now());
    app.checkpoint_layout(&ctx);
    assert_eq!(app.layout_snapshot, "not-yet-observed");
    app.last_input_frame = Some(Instant::now() - Duration::from_secs(1));
    app.checkpoint_layout(&ctx);
    assert!(app.last_input_frame.is_none());
    assert_eq!(app.layout_snapshot, encode_dock(&app.dock).unwrap());
    assert!(app.layout_changed.unwrap().elapsed() < Duration::from_millis(750));
}

#[test]
fn external_language_reload_refreshes_open_search_and_keeps_document_pixels() {
    fn has_text(shape: &Shape, value: &str) -> bool {
        match shape {
            Shape::Text(t) => t.galley.text() == value,
            Shape::Vec(v) => v.iter().any(|s| has_text(s, value)),
            _ => false,
        }
    }
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target/test-output/locales")
        .join(format!(
            "gui-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
    std::fs::create_dir_all(&root).unwrap();
    let file = root.join("zh-CN.json");
    std::fs::write(&file, r#"{"File":"External File"}"#).unwrap();
    let mut app = studio();
    let pixels = app.editor.session.doc.layers[0].pixels.clone();
    let history = app.editor.session.doc.history_bytes();
    app.editor.locales = Some(crate::i18n::HotReload::new(vec![root]));
    app.editor.settings.ui.language = crate::i18n::Language::Chinese;
    let ctx = Context::default();
    let output = frame(&mut app, &ctx, vec2(1360., 920.), vec![], 0.);
    assert!(output
        .shapes
        .iter()
        .any(|s| has_text(&s.shape, "External File")));
    let mut palette = Palette::new(
        crate::ui::palette::Mode::Commands,
        &app.editor.settings.keys,
    );
    palette.query("HotSwap123".into(), &app.editor.settings.keys);
    assert!(palette.results.is_empty());
    app.editor.palette = Some(palette);
    std::fs::write(&file, r#"{"File":"HotSwap123"}"#).unwrap();
    let start = Instant::now();
    loop {
        let output = frame(
            &mut app,
            &ctx,
            vec2(1360., 920.),
            vec![],
            start.elapsed().as_secs_f64() + 1.,
        );
        if output
            .shapes
            .iter()
            .any(|s| has_text(&s.shape, "HotSwap123"))
            && !app.editor.palette.as_ref().unwrap().results.is_empty()
        {
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(5));
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(!app.editor.palette.as_ref().unwrap().results.is_empty());
    assert_eq!(crate::i18n::text("File"), "HotSwap123");
    std::fs::write(
        &file,
        r#"{"File":"Rejected File","Layer {:02}":"Missing placeholder"}"#,
    )
    .unwrap();
    let start = Instant::now();
    loop {
        let output = frame(
            &mut app,
            &ctx,
            vec2(1360., 920.),
            vec![],
            start.elapsed().as_secs_f64() + 7.,
        );
        if app.editor.status.starts_with("Language Pack Not Loaded:") {
            assert!(output
                .shapes
                .iter()
                .any(|s| has_text(&s.shape, "HotSwap123")));
            assert_eq!(crate::i18n::text("File"), "HotSwap123");
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(5));
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(app.editor.session.doc.layers[0].pixels, pixels);
    assert_eq!(app.editor.session.doc.history_bytes(), history);
}

#[test]
fn configured_theme_survives_opposite_system_theme_on_first_frame() {
    for (name, system, dark) in [
        ("graphite", egui::Theme::Light, true),
        ("light", egui::Theme::Dark, false),
    ] {
        let ctx = Context::default();
        let mut appearance = Appearance::default();
        appearance.theme = name.into();
        theme::apply(&ctx, &appearance);
        let _ = ctx.run(
            RawInput {
                system_theme: Some(system),
                ..Default::default()
            },
            |ctx| {
                assert_eq!(ctx.style().visuals.dark_mode, dark);
                assert_eq!(
                    ctx.style().visuals.override_text_color,
                    Some(theme::Colors::new(&appearance).text)
                );
            },
        );
    }
}
pub(super) fn frame(
    app: &mut Studio,
    ctx: &Context,
    size: Vec2,
    events: Vec<Event>,
    time: f64,
) -> FullOutput {
    crate::i18n::set_language(app.editor.settings.ui.language);
    if !ctx.data_mut(|d| d.get_temp::<bool>(Id::new("test-fonts")).unwrap_or(false)) {
        theme::fonts(ctx);
        theme::apply(ctx, &app.editor.settings.ui);
        ctx.data_mut(|d| d.insert_temp(Id::new("test-fonts"), true));
    }
    ctx.run(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            time: Some(time),
            events,
            focused: true,
            ..Default::default()
        },
        |ctx| app.frame_ui(ctx),
    )
}
#[test]
fn all_languages_render_localized_menus_and_settings_without_changing_the_document() {
    fn contains(shape: &Shape, message: &str) -> bool {
        match shape {
            Shape::Text(text) => text.galley.job.text == message,
            Shape::Vec(shapes) => shapes.iter().any(|s| contains(s, message)),
            _ => false,
        }
    }
    let mut app = studio();
    let before = app.editor.session.doc.layers[0].pixels.clone();
    for locale in crate::i18n::Language::ALL {
        let ctx = Context::default();
        app.editor.settings.ui.language = locale;
        for (i, size) in [vec2(960., 680.), vec2(1700., 1150.)]
            .into_iter()
            .enumerate()
        {
            let out = frame(&mut app, &ctx, size, vec![], i as f64);
            assert!(
                out.shapes
                    .iter()
                    .any(|s| contains(&s.shape, &crate::i18n::text_in(locale, "File"))),
                "{}",
                locale.code()
            );
            assert!(out.shapes.iter().all(|s| s.clip_rect.is_finite()));
            assert!(app.editor.canvas.width() > 200. && app.editor.canvas.height() > 100.);
        }
        app.open_settings(Some(preferences::Category::Appearance));
        app.preferences.query = "ui.language".into();
        frame(&mut app, &ctx, vec2(1700., 1150.), vec![], 3.);
        let out = frame(&mut app, &ctx, vec2(1700., 1150.), vec![], 4.);
        assert!(out
            .shapes
            .iter()
            .any(|s| contains(&s.shape, &crate::i18n::text_in(locale, "Display Language"))));
        app.cancel_settings();
        assert_eq!(app.editor.session.doc.layers[0].pixels, before);
    }
    crate::i18n::set_language(crate::i18n::Language::English);
}
#[test]
fn dock_layout_has_one_canvas_and_roundtrips_groups_and_floating_panels() {
    let mut dock = default_dock(&Appearance::default(), 1360.);
    assert!(valid_dock(&dock));
    let brush = dock.find_tab(&Panel::Brush).unwrap();
    dock.remove_tab(brush);
    let (surface, node, _) = dock.find_tab(&Panel::Color).unwrap();
    dock.set_focused_node_and_surface((surface, node));
    dock.push_to_focused_leaf(Panel::Brush);
    assert_eq!(
        dock.find_tab(&Panel::Color).unwrap().1,
        dock.find_tab(&Panel::Brush).unwrap().1
    );
    let nav = dock.find_tab(&Panel::Navigator).unwrap();
    dock.remove_tab(nav);
    dock.add_window(vec![Panel::Navigator]);
    let restored: DockState<Panel> = serde_json::from_str(&encode_dock(&dock).unwrap()).unwrap();
    assert!(valid_dock(&restored));
    assert_ne!(
        restored.find_tab(&Panel::Navigator).unwrap().0,
        SurfaceIndex::main()
    );
    let mut duplicate = DockState::new(vec![Panel::Canvas, Panel::Canvas]);
    assert!(!valid_dock(&duplicate));
    duplicate
        .main_surface_mut()
        .push_to_first_leaf(Panel::Brush);
    assert!(!valid_dock(&duplicate));
}
#[test]
fn workbench_keeps_a_visible_canvas_across_sizes_themes_and_density() {
    let mut app = studio();
    let ctx = Context::default();
    theme::fonts(&ctx);
    for (index, (size, compact, theme_name)) in [
        (vec2(960., 680.), true, "graphite"),
        (vec2(1360., 920.), false, "light"),
        (vec2(1920., 1080.), false, "warm"),
    ]
    .into_iter()
    .enumerate()
    {
        app.editor.settings.ui = Appearance::default();
        if compact {
            app.editor.settings.ui.compact();
        }
        app.editor.settings.ui.theme = theme_name.into();
        app.dock = default_dock(&app.editor.settings.ui, size.x - 64.);
        for n in 0..3 {
            let output = frame(&mut app, &ctx, size, vec![], (index * 3 + n) as f64);
            assert!(output.shapes.iter().all(|s| s.clip_rect.is_finite()));
        }
        assert!(
            app.editor.canvas.width() > 280.,
            "{:?}: {:?}",
            size,
            app.editor.canvas
        );
        assert!(
            app.editor.canvas.height() > 350.,
            "{size:?}: {:?}, dock={}",
            app.editor.canvas,
            encode_dock(&app.dock).unwrap()
        );
        assert!(Rect::from_min_size(Pos2::ZERO, size).contains_rect(app.editor.canvas));
        app.settings_open = true;
        let _ = frame(&mut app, &ctx, size, vec![], 10. + index as f64);
        assert!(app.editor.blocked);
        app.settings_open = false;
    }
}
#[test]
fn mouse_strokes_use_canvas_coordinates_and_upload_only_changed_pixels() {
    let mut app = studio();
    let ctx = Context::default();
    theme::apply(&ctx, &app.editor.settings.ui);
    let size = vec2(1360., 920.);
    for t in 0..3 {
        let _ = frame(&mut app, &ctx, size, vec![], t as f64);
    }
    app.editor.workspace.stabilizer = 0.;
    let center = app.editor.image_rect.center();
    let down = Event::PointerButton {
        pos: center,
        button: PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    };
    let output = frame(
        &mut app,
        &ctx,
        size,
        vec![Event::PointerMoved(center), down],
        3.,
    );
    assert!(app.editor.drawing);
    let id = app.editor.texture.as_ref().unwrap().id();
    let delta = &output
        .textures_delta
        .set
        .iter()
        .find(|(texture, _)| *texture == id)
        .unwrap()
        .1;
    assert!(delta.pos.is_some());
    assert!(delta.image.size()[0] < app.editor.session.doc.width);
    let end = center + vec2(70., 0.);
    let _ = frame(
        &mut app,
        &ctx,
        size,
        vec![
            Event::PointerMoved(end),
            Event::PointerButton {
                pos: end,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            },
        ],
        3.1,
    );
    assert!(!app.editor.drawing);
    assert!(app.editor.session.doc.history_bytes() > 0);
    assert_ne!(app.editor.session.doc.layers[0].pixels[450 * 1200 + 600], 0);
    app.editor.session.doc.undo();
    assert!(app.editor.session.doc.layers[0]
        .pixels
        .iter()
        .all(|p| *p == 0));
}
#[test]
fn release_without_a_move_draws_the_last_segment_and_ignores_other_buttons() {
    let mut app = studio();
    let ctx = Context::default();
    let size = vec2(1360., 920.);
    for t in 0..3 {
        let _ = frame(&mut app, &ctx, size, vec![], t as f64);
    }
    let start = app.editor.image_rect.center();
    let end = start + vec2(90. * app.editor.zoom, 0.);
    let button = |pos, button, pressed| Event::PointerButton {
        pos,
        button,
        pressed,
        modifiers: Modifiers::NONE,
    };
    let _ = frame(
        &mut app,
        &ctx,
        size,
        vec![
            Event::PointerMoved(start),
            button(start, PointerButton::Primary, true),
            button(start, PointerButton::Middle, false),
        ],
        3.,
    );
    assert!(app.editor.drawing);
    let _ = frame(
        &mut app,
        &ctx,
        size,
        vec![button(end, PointerButton::Primary, false)],
        3.1,
    );
    assert!(!app.editor.drawing);
    let last = app.editor.session.last_pointer.unwrap();
    assert_eq!(last.phase, crate::application::PointerPhase::Up);
    assert!((last.x - 690.).abs() < 0.01);
    assert_ne!(app.editor.session.doc.layers[0].pixels[450 * 1200 + 685], 0);
    app.editor.session.doc.undo();
    assert!(app.editor.session.doc.layers[0]
        .pixels
        .iter()
        .all(|&p| p == 0));
}
#[test]
fn pen_drain_diagnostics_do_not_edit_painting_or_replay_state() {
    let mut app = studio();
    let before = app.editor.session.revision;
    let history = app.editor.session.doc.history_bytes();
    app.editor
        .note_pen_batch(crate::platform::windows::desktop_bridge::PenBatch {
            first: Some(Instant::now() - Duration::from_millis(12)),
            contacts: 91,
            discarded: 0,
            missing_history: 3,
        });
    app.editor.note_pen_batch(Default::default());
    let timing = app.editor.session.drawing_performance.snapshot();
    assert_eq!(timing["ink"]["queue"]["count"], 1);
    assert_eq!(timing["ink"]["queue"]["over_8ms"], 1);
    assert_eq!(timing["ink"]["packets"], 91);
    assert_eq!(timing["ink"]["missing_history"], 3);
    assert_eq!(app.editor.session.revision, before);
    assert_eq!(app.editor.session.doc.history_bytes(), history);
    assert!(app.editor.session.replay_samples.is_empty());
}

#[test]
fn pen_release_preserves_the_final_packet_and_pressure() {
    let mut app = studio();
    let ctx = Context::default();
    let size = vec2(1360., 920.);
    for t in 0..3 {
        let _ = frame(&mut app, &ctx, size, vec![], t as f64);
    }
    let center = app.editor.image_rect.center();
    let pen = PenSample {
        phase: PenPhase::Down,
        x: center.x * ctx.pixels_per_point(),
        y: center.y * ctx.pixels_per_point(),
        pressure: 0.75,
        eraser: false,
        time: 3000,
    };
    app.editor.packets = vec![
        pen,
        PenSample {
            phase: PenPhase::Up,
            pressure: 0.125,
            time: 3008,
            x: pen.x + 42.,
            ..pen
        },
    ];
    let _ = frame(&mut app, &ctx, size, vec![], 3.01);
    let last = app.editor.session.last_pointer.unwrap();
    assert_eq!(last.phase, crate::application::PointerPhase::Up);
    assert_eq!((last.pressure, last.time), (0.125, 3008));
    assert_eq!(last.view_x, Some((pen.x + 42.) / ctx.pixels_per_point()));
    assert!(!app.editor.pen_active && !app.editor.drawing);
    assert!(app.last_input_frame.is_some());
    assert_eq!(
        app.editor.session.drawing_performance.input_ui.snapshot()["count"],
        1
    );
    let _ = frame(&mut app, &ctx, size, vec![], 3.04);
    assert_eq!(
        app.editor.session.drawing_performance.input_ui.snapshot()["count"],
        1
    );
}
#[test]
fn ink_packets_keep_pressure_and_do_not_double_paint_promoted_mouse_events() {
    let mut app = studio();
    let ctx = Context::default();
    let size = vec2(1360., 920.);
    for t in 0..3 {
        let _ = frame(&mut app, &ctx, size, vec![], t as f64);
    }
    app.editor.workspace.stabilizer = 0.;
    app.editor.radius = 30.;
    let center = app.editor.image_rect.center();
    let ppp = ctx.pixels_per_point();
    let sample = PenSample {
        phase: PenPhase::Down,
        x: center.x * ppp,
        y: center.y * ppp,
        pressure: 0.2,
        eraser: false,
        time: 3000,
    };
    app.editor.packets = vec![sample];
    let _ = frame(
        &mut app,
        &ctx,
        size,
        vec![
            Event::PointerMoved(center),
            Event::PointerButton {
                pos: center,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
        ],
        3.,
    );
    assert!(app.editor.pen_active && app.editor.drawing);
    assert!((app.editor.pressure - 0.2).abs() < 0.001);
    let count = app.editor.session.doc.layers[0]
        .pixels
        .iter()
        .filter(|p| **p != 0)
        .count();
    assert!(count > 0 && count < 400, "pressure not applied: {count}");
    app.editor.packets = vec![PenSample {
        phase: PenPhase::Up,
        pressure: 0.,
        time: 3010,
        ..sample
    }];
    let _ = frame(&mut app, &ctx, size, vec![], 3.01);
    assert!(!app.editor.pen_active && !app.editor.drawing);
    assert_eq!(
        app.editor.session.doc.layers[0]
            .pixels
            .iter()
            .filter(|p| **p != 0)
            .count(),
        count
    );
}
#[test]
fn configured_shortcuts_dispatch_and_text_fields_block_global_tool_changes() {
    let mut app = studio();
    let ctx = Context::default();
    let size = vec2(1360., 920.);
    app.editor.settings.keys = Keymap::decode(r#"{"keybindings":{"tool.eraser":["F8"]}}"#).unwrap();
    for t in 0..3 {
        let _ = frame(&mut app, &ctx, size, vec![], t as f64);
    }
    let _ = frame(
        &mut app,
        &ctx,
        size,
        vec![Event::Key {
            key: Key::F8,
            physical_key: Some(Key::F8),
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }],
        3.,
    );
    assert!(app.editor.tool == Tool::Eraser);
    app.editor.open_palette(crate::ui::palette::Mode::Commands);
    let _ = frame(&mut app, &ctx, size, vec![Event::Text("b".into())], 4.);
    assert!(app.editor.tool == Tool::Eraser);
    assert!(app.editor.palette.is_some());
}

#[test]
fn layer_name_entry_commits_and_duplicate_shortcut_uses_the_shared_action() {
    let mut app = studio();
    let ctx = Context::default();
    let size = vec2(1360., 920.);
    for t in 0..3 {
        frame(&mut app, &ctx, size, vec![], t as f64);
    }
    let id = app.editor.session.doc.layer_id(0);
    let edit = Id::new(("layer-name", app.editor.session.doc.identity, id));
    ctx.memory_mut(|m| m.request_focus(edit));
    ctx.data_mut(|d| d.insert_temp(edit, "Ink 墨".to_string()));
    let key = |key, modifiers| Event::Key {
        key,
        physical_key: Some(key),
        pressed: true,
        repeat: false,
        modifiers,
    };
    frame(
        &mut app,
        &ctx,
        size,
        vec![key(Key::Enter, Modifiers::NONE)],
        3.,
    );
    assert_eq!(app.editor.session.doc.layer_name(0), "Ink 墨");
    ctx.memory_mut(|m| m.surrender_focus(edit));
    frame(&mut app, &ctx, size, vec![], 4.);
    frame(&mut app, &ctx, size, vec![key(Key::J, Modifiers::CTRL)], 5.);
    assert_eq!(app.editor.session.doc.layers.len(), 2);
    assert_eq!(app.editor.session.doc.layer_name(1), "Ink 墨");
    assert_ne!(app.editor.session.doc.layer_id(1), id);
    app.editor.core("history.undo", serde_json::json!({}));
    assert_eq!(app.editor.session.doc.layers.len(), 1);
    assert_eq!(app.editor.session.doc.layer_id(0), id);
}

#[test]
fn photoshop_merge_shortcuts_dispatch_shared_actions_and_keep_undo() {
    let mut app = studio();
    app.editor.session = crate::application::Session::new(
        crate::plugins::Registry::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("plugins"))
            .unwrap(),
    )
    .unwrap();
    let ctx = Context::default();
    let size = vec2(1360., 920.);
    assert!(app
        .editor
        .core("canvas.new", serde_json::json!({"width":12,"height":8})));
    assert!(app
        .editor
        .core("layer.fill_color", serde_json::json!({"color":"#225588"})));
    assert!(app.editor.core("layer.add", serde_json::json!({})));
    assert!(app
        .editor
        .core("layer.fill_color", serde_json::json!({"color":"#ff330088"})));
    app.editor.sync_from_session();
    for t in 0..3 {
        frame(&mut app, &ctx, size, vec![], t as f64);
    }
    let source = app.editor.session.doc.composition();
    let run = |app: &mut Studio, modifiers, time| {
        frame(
            app,
            &ctx,
            size,
            vec![Event::Key {
                key: Key::E,
                physical_key: Some(Key::E),
                pressed: true,
                repeat: false,
                modifiers,
            }],
            time,
        );
        frame(
            app,
            &ctx,
            size,
            vec![Event::Key {
                key: Key::E,
                physical_key: Some(Key::E),
                pressed: false,
                repeat: false,
                modifiers,
            }],
            time + 0.1,
        );
    };
    run(&mut app, Modifiers::CTRL, 4.);
    assert_eq!(app.editor.session.doc.layers.len(), 1);
    assert!(app.editor.core("history.undo", serde_json::json!({})));
    assert_eq!(app.editor.session.doc.composition(), source);
    run(
        &mut app,
        Modifiers {
            ctrl: true,
            shift: true,
            ..Modifiers::NONE
        },
        5.,
    );
    assert_eq!(app.editor.session.doc.layers.len(), 1);
    assert!(app.editor.core("history.undo", serde_json::json!({})));
    run(
        &mut app,
        Modifiers {
            ctrl: true,
            shift: true,
            alt: true,
            ..Modifiers::NONE
        },
        6.,
    );
    assert_eq!(app.editor.session.doc.layers.len(), 3);
    assert!(app.editor.core("history.undo", serde_json::json!({})));
    assert_eq!(app.editor.session.doc.composition().layers.len(), 2);
}

#[test]
fn alpha_lock_toggle_keeps_pending_names_and_color_shortcuts_keep_coverage() {
    fn label(shape: &Shape) -> Option<Pos2> {
        match shape {
            Shape::Text(t) if t.galley.job.text == "Lock Layer Transparency" => {
                Some(t.pos + t.galley.rect.center().to_vec2())
            }
            Shape::Vec(shapes) => shapes.iter().find_map(label),
            _ => None,
        }
    }
    let mut app = studio();
    app.editor.session = crate::application::Session::new(
        crate::plugins::Registry::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("plugins"))
            .unwrap(),
    )
    .unwrap();
    app.editor
        .core("canvas.new", serde_json::json!({"width":12,"height":8}));
    app.editor
        .core("layer.fill_color", serde_json::json!({"color":"#33669960"}));
    app.editor.core(
        "brush.set",
        serde_json::json!({"color":"#ff0000","background_color":"#00ff00","opacity":1}),
    );
    app.editor.sync_from_session();
    let ctx = Context::default();
    let size = vec2(1360., 920.);
    for t in 0..3 {
        frame(&mut app, &ctx, size, vec![], t as f64);
    }
    let id = Id::new((
        "layer-name",
        app.editor.session.doc.identity,
        app.editor.session.doc.layer_id(0),
    ));
    ctx.memory_mut(|m| m.request_focus(id));
    ctx.data_mut(|d| d.insert_temp(id, "Cutout".to_string()));
    let output = frame(&mut app, &ctx, size, vec![], 3.);
    let point = output.shapes.iter().find_map(|s| label(&s.shape)).unwrap();
    let pointer = |pressed| Event::PointerButton {
        pos: point,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    frame(
        &mut app,
        &ctx,
        size,
        vec![Event::PointerMoved(point), pointer(true), pointer(false)],
        4.,
    );
    assert_eq!(app.editor.session.doc.layer_name(0), "Cutout");
    assert!(app.editor.session.doc.alpha_locked(0));
    ctx.memory_mut(|m| {
        if let Some(id) = m.focused() {
            m.surrender_focus(id);
        }
    });
    frame(&mut app, &ctx, size, vec![], 5.);
    let key = |pressed, modifiers| Event::Key {
        key: Key::Backspace,
        physical_key: Some(Key::Backspace),
        pressed,
        repeat: false,
        modifiers,
    };
    frame(&mut app, &ctx, size, vec![key(true, Modifiers::ALT)], 6.);
    assert!(app.editor.session.doc.layers[0]
        .pixels
        .iter()
        .all(|p| *p == 0x60ff0000));
    frame(&mut app, &ctx, size, vec![key(false, Modifiers::ALT)], 7.);
    frame(&mut app, &ctx, size, vec![key(true, Modifiers::CTRL)], 8.);
    assert!(app.editor.session.doc.layers[0]
        .pixels
        .iter()
        .all(|p| *p == 0x6000ff00));
}

#[test]
fn merged_fill_gesture_samples_the_visible_stack_without_selecting_the_ink() {
    let mut app = studio();
    let editor = &mut app.editor;
    editor.session = crate::application::Session::new(
        crate::plugins::Registry::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("plugins"))
            .unwrap(),
    )
    .unwrap();
    editor.session.runtime = "desktop";
    let mut options = editor.session.fill_options();
    assert!(!options.sample_merged);
    assert_eq!(options.close_gap, 0);
    assert!(editor.core("canvas.new", serde_json::json!({"width":12,"height":8})));
    assert!(
        editor.core("native.checkerboard", serde_json::json!({"cell":3})),
        "{}",
        editor.status
    );
    let ink = editor.session.doc.layers[0].pixels.clone();
    assert!(editor.core("layer.add", serde_json::json!({})));
    editor.area_mode = 1;
    options.sample_merged = true;
    assert!(editor.core("painting.fill.options", serde_json::json!(options)));
    assert!(editor.area_down(pos2(0.5, 0.5)));
    assert_eq!(editor.session.doc.active, 1);
    assert_eq!(editor.session.doc.layers[0].pixels, ink);
    let pixels = &editor.session.doc.layers[1].pixels;
    assert_eq!(pixels.iter().filter(|&&p| p != 0).count(), 9);
    assert_ne!(pixels[0], 0);
    assert_eq!(pixels[3], 0);

    // Keep the gap preference while global fill omits the incompatible argument.
    assert!(editor.core("history.undo", serde_json::json!({})));
    options.close_gap = 2;
    options.contiguous = false;
    assert!(editor.core("painting.gaps.follow", serde_json::json!({})));
    assert!(editor.core("painting.fill.options", serde_json::json!(options)));
    assert!(editor.area_down(pos2(0.5, 0.5)));
    assert_ne!(editor.session.doc.layers[1].pixels[6], 0);
    assert_eq!(editor.session.fill_options().close_gap, 2);
    assert!(editor.session.follow_line_ends());
    assert_eq!(editor.session.doc.layers[0].pixels, ink);
}
#[test]
fn canvas_area_gestures_commit_once_cancel_and_guard_the_document_target() {
    let mut app = studio();
    let ctx = Context::default();
    let size = vec2(1360., 920.);
    app.editor.session = crate::application::Session::new(
        crate::plugins::Registry::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("plugins"))
            .unwrap(),
    )
    .unwrap();
    assert!(app
        .editor
        .core("canvas.new", serde_json::json!({"width":4,"height":3})));
    assert!(app.editor.core(
        "brush.set",
        serde_json::json!({"color":"#ff0000","background_color":"#0000ff","opacity":1})
    ));
    app.editor.sync_from_session();
    for t in 0..3 {
        frame(&mut app, &ctx, size, vec![], t as f64);
    }
    let position =
        |editor: &Editor, x: f32, y: f32| editor.image_rect.min + vec2(x, y) * editor.zoom;
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    app.editor.area_mode = 1;
    let a = position(&app.editor, 0.5, 1.5);
    let b = position(&app.editor, 3.5, 1.5);
    frame(
        &mut app,
        &ctx,
        size,
        vec![Event::PointerMoved(a), button(a, true), button(a, false)],
        3.,
    );
    assert!(app.editor.session.doc.layers[0]
        .pixels
        .iter()
        .all(|p| *p == 0xffff0000));
    assert!(app.editor.core("history.undo", serde_json::json!({})));
    assert!(app.editor.session.doc.layers[0]
        .pixels
        .iter()
        .all(|p| *p == 0));
    app.editor.area_mode = 2;
    frame(
        &mut app,
        &ctx,
        size,
        vec![button(a, true), Event::PointerMoved(b)],
        4.,
    );
    assert!(app.editor.area_drag.is_some());
    assert!(app.editor.session.doc.layers[0]
        .pixels
        .iter()
        .all(|p| *p == 0));
    frame(&mut app, &ctx, size, vec![button(b, false)], 5.);
    assert_eq!(app.editor.session.doc.layers[0].pixels[0], 0xffff0000);
    assert_eq!(app.editor.session.doc.layers[0].pixels[3], 0xff0000ff);
    app.editor.core("history.undo", serde_json::json!({}));
    frame(
        &mut app,
        &ctx,
        size,
        vec![
            button(a, true),
            Event::PointerMoved(b),
            Event::WindowFocused(false),
        ],
        6.,
    );
    frame(&mut app, &ctx, size, vec![button(b, false)], 7.);
    assert!(app.editor.session.doc.layers[0]
        .pixels
        .iter()
        .all(|p| *p == 0));
    frame(
        &mut app,
        &ctx,
        size,
        vec![button(a, true), Event::PointerMoved(b)],
        8.,
    );
    app.editor.core("layer.add", serde_json::json!({}));
    frame(&mut app, &ctx, size, vec![button(b, false)], 9.);
    assert!(app
        .editor
        .session
        .doc
        .layers
        .iter()
        .all(|l| l.pixels.iter().all(|p| *p == 0)));
}

#[test]
fn area_controls_and_shift_gesture_match_public_native_actions() {
    use crate::application::{Action as CoreAction, Session};
    let registry =
        crate::plugins::Registry::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("plugins"))
            .unwrap();
    let mut expected = Session::new(registry.clone()).unwrap();
    let mut app = studio();
    app.editor.session = Session::new(registry).unwrap();
    app.editor.session.runtime = "desktop";
    for s in [&mut expected, &mut app.editor.session] {
        s.apply(CoreAction::new(
            "canvas.new",
            serde_json::json!({"width":8,"height":8}),
        ))
        .unwrap();
        s.apply(CoreAction::new(
            "brush.set",
            serde_json::json!({"color":"#ff0000","background_color":"#0000ff","opacity":1}),
        ))
        .unwrap();
    }
    app.editor.sync_from_session();
    let ctx = Context::default();
    let size = vec2(1360., 920.);
    for t in 0..3 {
        frame(&mut app, &ctx, size, vec![], t as f64);
    }
    app.editor.area_mode = 2;
    app.editor.area_reverse = true;
    app.editor.area_transparent = true;
    app.editor.area_spread = "reflect";
    let start = pos2(1.5, 1.5);
    let end = pos2(6.5, 2.5);
    let screen = |p: Pos2| app.editor.image_rect.min + p.to_vec2() * app.editor.zoom;
    let (a, b) = (screen(start), screen(end));
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::SHIFT,
    };
    let _ = ctx.run(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            time: Some(3.),
            modifiers: Modifiers::SHIFT,
            events: vec![button(a, true), Event::PointerMoved(b)],
            focused: true,
            ..Default::default()
        },
        |ctx| app.frame_ui(ctx),
    );
    let (_, snapped) = app.editor.area_drag.unwrap();
    assert!((snapped.y - start.y).abs() < 0.0001);
    assert!((snapped.distance(start) - end.distance(start)).abs() < 0.0001);
    assert!(app.editor.session.doc.layers[0]
        .pixels
        .iter()
        .all(|p| *p == 0));
    let _ = ctx.run(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            time: Some(4.),
            modifiers: Modifiers::SHIFT,
            events: vec![button(b, false)],
            focused: true,
            ..Default::default()
        },
        |ctx| app.frame_ui(ctx),
    );
    expected.apply(CoreAction::new("layer.gradient",serde_json::json!({"x0":start.x,"y0":start.y,"x1":snapped.x,"y1":snapped.y,"start_color":"#ff0000","end_color":"#0000ff00","spread":"reflect","reverse":true}))).unwrap();
    assert_eq!(
        app.editor.session.doc.layers[0].pixels,
        expected.doc.layers[0].pixels
    );
    assert!(app.editor.area_drag.is_none());
    assert!(app
        .editor
        .core("native.checkerboard", serde_json::json!({"cell":2})));
    let original = app.editor.session.doc.layers[0].pixels.clone();
    app.editor.area_mode = 1;
    let mut options = app.editor.session.fill_options();
    options.contiguous = false;
    assert!(app
        .editor
        .core("painting.fill.options", serde_json::json!(options)));
    let p = app.editor.image_rect.min + vec2(0.5, 0.5) * app.editor.zoom;
    frame(
        &mut app,
        &ctx,
        size,
        vec![button(p, true), button(p, false)],
        5.,
    );
    for (actual, old) in app.editor.session.doc.layers[0]
        .pixels
        .iter()
        .zip(&original)
    {
        assert_eq!(
            *actual,
            if *old == original[0] {
                0xffff0000
            } else {
                *old
            }
        );
    }
    app.editor
        .core("canvas.new", serde_json::json!({"width":8,"height":8}));
    app.editor.sync_from_session();
    options.expand = -1;
    options.feather = 1;
    assert!(app
        .editor
        .core("painting.fill.options", serde_json::json!(options)));
    frame(&mut app, &ctx, size, vec![], 6.);
    let p = app.editor.image_rect.center();
    frame(
        &mut app,
        &ctx,
        size,
        vec![button(p, true), button(p, false)],
        7.,
    );
    expected
        .apply(CoreAction::new(
            "canvas.new",
            serde_json::json!({"width":8,"height":8}),
        ))
        .unwrap();
    expected.apply(CoreAction::new("layer.fill",serde_json::json!({"x":4,"y":4,"color":"#ff0000","contiguous":false,"expand":-1,"feather":1}))).unwrap();
    assert_eq!(
        app.editor.session.doc.layers[0].pixels,
        expected.doc.layers[0].pixels
    );
    assert_eq!(app.editor.session.doc.layers[0].pixels[0], 0x40ff0000);
}

#[test]
fn command_palette_stays_inside_the_window_at_both_densities() {
    let mut app = studio();
    let ctx = Context::default();
    for size in [vec2(960., 680.), vec2(1360., 920.)] {
        for mode in [
            crate::ui::palette::Mode::Commands,
            crate::ui::palette::Mode::Bindings,
        ] {
            app.editor.open_palette(mode);
            for n in 0..4 {
                let _ = frame(&mut app, &ctx, size, vec![], 20. + n as f64);
            }
            let bounds = app.editor.palette_bounds;
            assert!(
                bounds.is_finite() && bounds.width() < size.x - 32.,
                "{bounds:?}"
            );
            assert!(
                Rect::from_min_size(Pos2::ZERO, size).contains_rect(bounds),
                "{bounds:?}"
            );
        }
    }
}

#[test]
fn installing_a_panel_adds_it_once_without_reopening_closed_known_panels() {
    let mut registry = crate::plugins::Registry::bundled();
    registry.panels.insert(
        "test.panel".into(),
        crate::plugins::PanelDefinition {
            id: "test.panel".into(),
            title: "Test".into(),
            builtin: None,
            buttons: vec![],
        },
    );
    let mut dock = default_dock(&Appearance::default(), 1360.);
    let location = dock.find_tab(&Panel::Color).unwrap();
    dock.remove_tab(location);
    let known = ["color", "brush", "navigator", "layers"]
        .iter()
        .map(|s| s.to_string())
        .collect::<Vec<_>>();
    reconcile_plugins(&mut dock, &registry, Some(&known));
    let panel = Panel::Plugin(crate::plugins::panel_key("test.panel"));
    assert!(dock.find_tab(&Panel::Color).is_none());
    assert!(dock.find_tab(&panel).is_some());
    let (mut dock, known) = decode_workspace(&encode_workspace(&dock, &registry).unwrap()).unwrap();
    let location = dock.find_tab(&panel).unwrap();
    dock.remove_tab(location);
    reconcile_plugins(&mut dock, &registry, Some(&known));
    assert!(dock.find_tab(&panel).is_none());
}
#[test]
fn settings_center_search_json_preview_cancel_and_shortcut_entry_share_one_window() {
    let mut app = studio();
    let ctx = Context::default();
    let size = vec2(1360., 920.);
    app.editor.session.parameters.stabilizer = 0.8;
    app.editor.sync_from_session();
    app.editor.actions.push(Action::ShowShortcuts);
    app.run_actions(&ctx);
    assert!(app.settings_open);
    assert!(app.editor.palette.is_none());
    assert_eq!(app.preferences.category, preferences::Category::Keys);
    app.preferences.query = "pressure_gamma".into();
    app.preferences.category = preferences::Category::All;
    for i in 0..3 {
        let _ = frame(&mut app, &ctx, size, vec![], i as f64);
    }
    assert!(app.editor.blocked);
    let original = app.editor.settings.encode().unwrap();
    let changed = app.editor.settings.keys.changed(0, vec![]).unwrap();
    app.editor.settings.keys = changed;
    app.editor.settings.ui.panel_padding = 24.;
    let _ = frame(
        &mut app,
        &ctx,
        size,
        vec![Event::Key {
            key: Key::Escape,
            physical_key: Some(Key::Escape),
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }],
        4.,
    );
    assert!(!app.settings_open);
    assert_eq!(app.editor.session.parameters.stabilizer, 0.8);
    assert_eq!(app.editor.settings.encode().unwrap(), original);
    app.preferences.query.clear();
    for (i, size) in [vec2(580., 640.), vec2(960., 680.), vec2(1360., 920.)]
        .into_iter()
        .enumerate()
    {
        app.open_settings(None);
        for n in 0..3 {
            let output = frame(&mut app, &ctx, size, vec![], (10 + i * 3 + n) as f64);
            assert!(output.shapes.iter().all(|s| s.clip_rect.is_finite()));
            if n > 0 {
                let bounds = app.preferences.bounds.unwrap();
                assert!(
                    Rect::from_min_size(Pos2::ZERO, size).contains_rect(bounds),
                    "settings {bounds:?} outside {size:?}"
                );
            }
        }
    }
}
#[test]
fn zoom_strip_sits_below_the_stage_and_zooms_the_view() {
    let mut app = studio();
    let ctx = Context::default();
    let size = vec2(1360., 920.);
    for t in 0..3 {
        frame(&mut app, &ctx, size, vec![], t as f64);
    }
    let a = app.editor.settings.ui.clone();
    let canvas = app.editor.canvas;
    let strip_height = (a.control_height + 2.).round();
    let inner = Rect::from_min_size(
        pos2(canvas.left(), canvas.bottom()),
        vec2(canvas.width(), strip_height),
    )
    .shrink2(vec2(a.panel_padding * 0.5, 3.));
    // The zoom-in button sits just left of the percentage field.
    let p = pos2(
        inner.right() - 58. - 2. - (inner.height() + 2.) * 0.5,
        inner.center().y,
    );
    let before = app.editor.zoom;
    for (i, pressed) in [true, false].into_iter().enumerate() {
        frame(
            &mut app,
            &ctx,
            size,
            vec![
                Event::PointerMoved(p),
                Event::PointerButton {
                    pos: p,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ],
            4. + i as f64 * 0.1,
        );
    }
    frame(&mut app, &ctx, size, vec![], 5.);
    assert!(!app.editor.fit);
    assert!(
        (app.editor.zoom / before - 1.25).abs() < 0.01,
        "{before} -> {}",
        app.editor.zoom
    );
    assert_eq!(app.editor.canvas.bottom(), canvas.bottom());
}
#[test]
fn tools_strip_follows_configured_order_and_visibility() {
    let mut app = studio();
    let ids = |items: Vec<crate::desktop::toolbox::ToolbarItem>| {
        items.into_iter().map(|i| i.id).collect::<Vec<_>>()
    };
    let default = ids(app.editor.toolbar_ordered());
    assert_eq!(default.first().map(String::as_str), Some("brush"));
    // Area modes appear only when the painting plugin registers their actions.
    let actions = &app.editor.session.registry.actions;
    assert_eq!(
        default.iter().any(|id| id == "fill"),
        actions.contains_key("layer.fill")
    );
    assert_eq!(
        default.iter().any(|id| id == "gradient"),
        actions.contains_key("layer.gradient")
    );
    app.editor.settings.ui.tool_order = vec!["zoom".into(), "missing".into(), "eraser".into()];
    let ordered = ids(app.editor.toolbar_ordered());
    assert_eq!(&ordered[..2], ["zoom", "eraser"]);
    assert_eq!(ordered.len(), default.len());
    app.editor.settings.ui.hidden_tools = vec!["gradient".into()];
    let ctx = Context::default();
    for t in 0..3 {
        frame(&mut app, &ctx, vec2(1360., 920.), vec![], t as f64);
    }
    // Tools and its options are separate panels in the default layout.
    let dock = default_dock(&Appearance::default(), 1296.);
    let (tools, options) = (
        dock.find_tab(&Panel::Tools).unwrap(),
        dock.find_tab(&Panel::ToolOptions).unwrap(),
    );
    assert_ne!((tools.0, tools.1), (options.0, options.1));
}

#[test]
fn mirrored_selection_preview_commands_use_canvas_coordinates_and_leave_brush_active() {
    let mut app = studio();
    let editor = &mut app.editor;
    editor.session.runtime = "desktop";
    assert!(editor.core("canvas.new", serde_json::json!({"width":104,"height":84})));
    assert!(editor.core(
        "selection.shape",
        serde_json::json!({"kind":"rectangle","x":2,"y":1,"width":20,"height":16})
    ));
    let ctx = Context::default();
    editor.refresh_selection(&ctx);
    let id = editor.selection_cache.texture().unwrap().id();
    let tool = editor.session.selected_tool.clone();
    let history = editor.session.doc.history_bytes();
    for (x, y) in [(true, false), (true, true), (false, true), (false, false)] {
        editor.session.view.mirror_x = x;
        editor.session.view.mirror_y = y;
        editor.refresh_selection(&ctx);
        assert_eq!(editor.selection_cache.texture().unwrap().id(), id);
        let uv = editor.canvas_uv();
        assert_eq!(uv.min.x > uv.max.x, x);
        assert_eq!(uv.min.y > uv.max.y, y);
    }
    let revision = editor.session.revision;
    for (command, visible) in [
        ("view.selection_overlay", true),
        ("view.selection_edges", false),
        ("view.selection_edges", true),
    ] {
        editor.begin_plugin_command(command);
        editor.refresh_selection(&ctx);
        assert_eq!(editor.selection_cache.texture().is_some(), visible);
        assert!(editor.command_form.is_none());
        assert_eq!(editor.session.revision, revision);
        assert_eq!(editor.session.doc.history_bytes(), history);
        assert_eq!(editor.session.selected_tool, tool);
    }
}

#[test]
fn selection_commands_update_cached_overlay_without_mutating_artwork() {
    let mut app = studio();
    app.editor.session = crate::application::Session::new(
        crate::plugins::Registry::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("plugins"))
            .unwrap(),
    )
    .unwrap();
    let ctx = Context::default();
    assert!(app
        .editor
        .core("canvas.new", serde_json::json!({"width":128,"height":96})));
    let pixels = app.editor.session.doc.layers[0].pixels.clone();
    app.editor.actions.push(Action::UiCommand(10150));
    app.run_actions(&ctx);
    app.editor.refresh_selection(&ctx);
    let id = app.editor.selection_cache.texture().unwrap().id();
    app.editor.refresh_selection(&ctx);
    assert_eq!(app.editor.selection_cache.texture().unwrap().id(), id);
    app.editor.actions.push(Action::UiCommand(10151));
    app.run_actions(&ctx);
    app.editor.refresh_selection(&ctx);
    assert!(app.editor.selection_cache.texture().is_none());
    app.editor.actions.push(Action::UiCommand(10152));
    app.run_actions(&ctx);
    app.editor.refresh_selection(&ctx);
    assert!(app.editor.selection_cache.texture().is_some());
    app.editor.actions.push(Action::UiCommand(10153));
    app.run_actions(&ctx);
    assert!(app
        .editor
        .session
        .doc
        .selection()
        .current
        .as_ref()
        .unwrap()
        .coverage()
        .iter()
        .all(|v| *v == 0));
    assert_eq!(app.editor.session.doc.layers[0].pixels, pixels);
}

#[test]
fn image_menu_long_titles_and_keycaps_fit_without_executing_geometry() {
    fn texts(shape: &Shape, out: &mut Vec<(String, Rect)>) {
        match shape {
            Shape::Text(t) => out.push((
                t.galley.text().into(),
                t.galley.rect.translate(t.pos.to_vec2()),
            )),
            Shape::Vec(v) => v.iter().for_each(|s| texts(s, out)),
            _ => {}
        }
    }
    for size in [vec2(960., 680.), vec2(1700., 1150.)] {
        let mut app = studio();
        app.editor.settings.keys = crate::ui::keymap::Keymap::decode(
            r#"{"keybindings":{"canvas.rotate_90_ccw":"Ctrl+Alt+Shift+F12","plugin.canvas.liquify.open":"F11"}}"#,
        )
        .unwrap();
        app.editor.register_commands();
        let original = app.editor.session.doc.composition();
        let ctx = Context::default();
        frame(&mut app, &ctx, size, vec![], 0.);
        let out = frame(&mut app, &ctx, size, vec![], 1.);
        let mut labels = vec![];
        for s in &out.shapes {
            texts(&s.shape, &mut labels);
        }
        let point = labels
            .iter()
            .find(|(s, _)| s == "Image")
            .unwrap()
            .1
            .center();
        frame(&mut app, &ctx, size, vec![Event::PointerMoved(point)], 1.5);
        for (time, pressed) in [(2., true), (2.05, false)] {
            frame(
                &mut app,
                &ctx,
                size,
                vec![
                    Event::PointerMoved(point),
                    Event::PointerButton {
                        pos: point,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ],
                time,
            );
        }
        frame(&mut app, &ctx, size, vec![], 4.);
        let out = frame(&mut app, &ctx, size, vec![], 5.);
        labels.clear();
        for s in &out.shapes {
            texts(&s.shape, &mut labels);
        }
        let title = labels
            .iter()
            .find(|(s, _)| s == "Rotate Canvas 90° Counterclockwise")
            .expect("Image popup title")
            .1;
        let key = labels
            .iter()
            .find(|(s, r)| s == "F12" && (r.center().y - title.center().y).abs() < 15.)
            .expect("custom keycap")
            .1;
        assert!(title.right() < key.left());
        assert!(key.right() < size.x);
        let liquify = labels
            .iter()
            .find(|(s, _)| s == "Multi-layer Liquify…")
            .expect("Liquify in Image")
            .1;
        let shortcut = labels
            .iter()
            .find(|(s, r)| s == "F11" && (r.center().y - liquify.center().y).abs() < 15.)
            .expect("plugin binding")
            .1;
        assert!(liquify.right() < shortcut.left() && shortcut.right() < size.x);
        assert_eq!(app.editor.session.doc.composition(), original);
    }
}
