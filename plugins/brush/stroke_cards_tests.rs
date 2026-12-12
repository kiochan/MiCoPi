use super::*;
use crate::{
    desktop::tests::studio,
    i18n::{self, Language},
};
use serde_json::json;

fn controlled_queue(ctx: &Context, depth: usize) -> std::sync::mpsc::Receiver<Job> {
    let (sender, receiver) = sync_channel(depth);
    ctx.data_mut(|d| d.insert_temp(Id::new("brush-preview-worker"), Worker(Some(sender))));
    receiver
}

#[test]
fn jobs_do_not_block_or_publish_after_their_owner_goes_away() {
    let app = studio();
    let ctx = Context::default();
    let rx = controlled_queue(&ctx, 1);
    let old = submit(&app.editor, &ctx, Source::Current).unwrap();
    // Saturation defers the second card instead of waiting for free space.
    assert!(submit(&app.editor, &ctx, Source::Current).is_none());
    let first = rx.try_recv().unwrap();
    drop(old);
    assert!(first.reply.upgrade().is_none());
    first.run();
    let ticket = submit(&app.editor, &ctx, Source::Current).unwrap();
    rx.try_recv().unwrap().run();
    // During painting a completed result stays in CPU storage.
    assert!(ticket.texture(&ctx, false).is_none());
    assert!(ticket.uploaded.get().is_none());
    let id = ticket.texture(&ctx, true).unwrap().id();
    assert_eq!(ticket.texture(&ctx, false).unwrap().id(), id);
    assert!(ticket.completed.lock().unwrap().is_none());
    drop(rx);
    assert!(submit(&app.editor, &ctx, Source::Current)
        .unwrap()
        .uploaded
        .get()
        .unwrap()
        .is_none());
}

#[test]
fn refresh_cannot_replace_the_latest_sample_and_reuses_color_or_axis_changes() {
    let mut app = studio();
    let ctx = Context::default();
    let rx = controlled_queue(&ctx, 3);
    let editor = &mut app.editor;
    assert!(entry(editor, &ctx, None, false).is_none());
    let first = entry(editor, &ctx, None, true).unwrap();
    let obsolete = rx.try_recv().unwrap();
    assert!(editor.core(
        "brush.set",
        json!({"color":"#FFFFAE","background_color":"#AB1263","symmetry":"both","symmetry_y":0.2})
    ));
    assert!(Arc::ptr_eq(
        &first,
        &entry(editor, &ctx, None, true).unwrap()
    ));
    assert!(editor.core("brush.set", json!({"pressure_curve":[11,40,90]})));
    assert!(Arc::ptr_eq(
        &first,
        &entry(editor, &ctx, None, false).unwrap()
    ));
    let latest = entry(editor, &ctx, None, true).unwrap();
    let current = rx.try_recv().unwrap();
    assert!(!Arc::ptr_eq(&first, &latest));
    current.run();
    let id = latest.ticket.texture(&ctx, true).unwrap().id();
    obsolete.run();
    assert_eq!(
        entry(editor, &ctx, None, true)
            .unwrap()
            .ticket
            .texture(&ctx, true)
            .unwrap()
            .id(),
        id
    );
    assert!(rx.try_recv().is_err());
}

#[test]
fn explicit_builtin_parameters_do_not_invalidate_when_only_overridden_fields_change() {
    let mut app = studio();
    let ctx = Context::default();
    let rx = controlled_queue(&ctx, 2);
    let tool = app.editor.session.registry.tools["pencil"].clone();
    let first = entry(&app.editor, &ctx, Some(&tool), true).unwrap();
    assert!(app.editor.core(
        "brush.set",
        json!({"radius":91.0,"texture":"canvas","tip_angle":77.})
    ));
    let same = entry(&app.editor, &ctx, Some(&tool), true).unwrap();
    assert!(Arc::ptr_eq(&first, &same));
    assert!(app.editor.core("brush.set", json!({"spacing":1.5})));
    let different = entry(&app.editor, &ctx, Some(&tool), true).unwrap();
    assert!(!Arc::ptr_eq(&first, &different));
    assert_eq!(rx.try_iter().count(), 2);
}

#[test]
fn current_strip_fits_narrow_wide_and_cjk_and_never_switches_tools() {
    i18n::load_test_catalogs();
    let app = studio();
    let ctx = Context::default();
    let rx = controlled_queue(&ctx, 2);
    theme::fonts(&ctx);
    theme::apply(&ctx, &app.editor.settings.ui);
    let before = app.editor.session.revision;
    for language in Language::ALL {
        i18n::set_language(language);
        for width in [192., 244., 680.] {
            let _ = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 240.))),
                    focused: true,
                    ..Default::default()
                },
                |ctx| {
                    CentralPanel::default().show(ctx, |ui| current(&app.editor, ui));
                },
            );
            let strip = ctx
                .data_mut(|d| d.get_temp::<Rect>(Id::new("brush-preview-strip")))
                .unwrap();
            let fit = fit(strip);
            assert!(strip.left() >= 0. && strip.right() <= width && fit.is_positive());
            assert!((fit.width() - fit.height() * 4.).abs() < 0.001);
        }
    }
    i18n::set_language(Language::English);
    assert_eq!(app.editor.session.revision, before);
    assert_eq!(app.editor.session.selected_tool, "brush");
    assert_eq!(rx.try_iter().count(), 1);
}

#[test]
fn worker_result_matches_a_read_only_action_without_switching_the_tool() {
    let mut app = studio();
    let ctx = Context::default();
    let rx = controlled_queue(&ctx, 1);
    let ticket = submit(&app.editor, &ctx, Source::Tool("ink")).unwrap();
    let job = rx.try_recv().unwrap();
    let thread = std::thread::spawn(move || job.run());
    let response = app
        .editor
        .session
        .apply(crate::application::Action::new(
            "brush.preview",
            json!({"tool_id":"ink"}),
        ))
        .unwrap();
    thread.join().unwrap();
    let expected = crate::application::codec::decode_base64(
        response["result"]["data"].as_str().unwrap(),
        12288,
    )
    .unwrap();
    let image = ticket.completed.lock().unwrap().take().unwrap();
    assert_eq!(image.size, [192, 48]);
    assert!(image.pixels.iter().zip(expected).all(|(p, a)| p.a() == a));
    assert_eq!(app.editor.session.selected_tool, "brush");
}
