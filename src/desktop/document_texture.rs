//! Shared dirty-region texture cache for independent canvas and navigator views.
use super::*;
impl Editor {
    pub(super) fn refresh_texture(&mut self, ctx: &Context) {
        let doc = &mut self.session.doc;
        let size = [doc.width, doc.height];
        // Undo and equal-area rotations can change dimensions before adapter sync.
        if self.texture.as_ref().is_some_and(|t| t.size() != size) {
            self.texture = None;
        }
        let fresh = self.texture.is_none();
        if !fresh && !doc.needs_display_update() {
            return;
        }
        let start = Instant::now();
        let damage = doc.take_display_damage(fresh);
        let prepared = Instant::now();
        // Convert directly into egui's owned upload. Do not retain another
        // full canvas on the CPU between strokes or rebuild it for the navigator.
        for &[x0, y0, x1, y1] in damage.regions() {
            let mut pixels = Vec::with_capacity((x1 - x0) * (y1 - y0));
            for y in y0..y1 {
                pixels.extend(doc.display_row(y, x0..x1).map(preview_image::opaque));
            }
            let image = ColorImage::new([x1 - x0, y1 - y0], pixels);
            if let Some(texture) = &mut self.texture {
                texture.set_partial([x0, y0], image, TextureOptions::LINEAR);
            } else {
                debug_assert_eq!([x0, y0, x1, y1], [0, 0, doc.width, doc.height]);
                self.texture = Some(ctx.load_texture("document", image, TextureOptions::LINEAR));
            }
        }
        self.session.drawing_performance.display.observe(
            prepared.duration_since(start),
            prepared.elapsed(),
            damage.regions(),
            size,
            doc.render_error.is_some(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn check_uploads(editor: &Editor, ctx: &Context, fresh: bool) -> Vec<[usize; 4]> {
        let doc = &editor.session.doc;
        let id = editor.texture.as_ref().unwrap().id();
        let mut regions = Vec::new();
        let delta = ctx.tex_manager().write().take_delta();
        for (_, upload) in delta.set.into_iter().filter(|(texture, _)| *texture == id) {
            assert_eq!(upload.pos.is_none(), fresh);
            let [x0, y0] = upload.pos.unwrap_or([0, 0]);
            let egui::ImageData::Color(image) = upload.image;
            let [w, h] = image.size;
            assert_eq!(image.pixels.len(), w * h);
            for y in y0..y0 + h {
                for x in x0..x0 + w {
                    let bg = if (x / 12 + y / 12) % 2 == 0 {
                        0xfffdfdfd
                    } else {
                        0xfff3f5f7
                    };
                    let p = crate::engine::over(bg, doc.composite[doc.width * y + x]);
                    let expected = Color32::from_rgb((p >> 16) as u8, (p >> 8) as u8, p as u8);
                    assert_eq!(image.pixels[(y - y0) * w + x - x0], expected);
                }
            }
            regions.push([x0, y0, x0 + w, y0 + h]);
        }
        regions.sort_unstable();
        regions
    }

    #[test]
    fn shared_texture_consumes_only_new_damage_in_document_coordinates() {
        let mut app = crate::desktop::tests::studio();
        let editor = &mut app.editor;
        editor.session.doc = crate::engine::Document::new(89, 65);
        let ctx = Context::default();
        editor.refresh_texture(&ctx);
        let id = editor.texture.as_ref().unwrap().id();
        assert_eq!(check_uploads(editor, &ctx, true), [[0, 0, 89, 65]]);
        let brush = crate::engine::Brush {
            radius: 3.,
            opacity: 0.51,
            hardness: 0.72,
            color: 0xff278bc4,
            erase: false,
        };
        for (x, y) in [(12., 12.), (72., 48.)] {
            editor.session.doc.begin(x, y, brush);
            editor.session.doc.finish();
            editor.session.doc.compose();
        }
        let before = editor.session.revision;
        editor.refresh_texture(&ctx);
        assert_eq!(editor.texture.as_ref().unwrap().id(), id);
        assert_eq!(
            check_uploads(editor, &ctx, false),
            [[8, 8, 16, 16], [68, 44, 76, 52]]
        );
        let counts = editor.session.drawing_performance.snapshot();
        assert_eq!(counts["display"]["regions"], 3);
        assert_eq!(counts["display"]["full"], 1);
        assert_eq!(counts["display"]["pixels"], 89 * 65 + 128);
        editor.refresh_texture(&ctx);
        assert!(check_uploads(editor, &ctx, false).is_empty());
        assert_eq!(editor.session.drawing_performance.snapshot(), counts);
        assert_eq!(editor.session.revision, before);
        editor.texture = None;
        editor.refresh_texture(&ctx);
        assert_ne!(editor.texture.as_ref().unwrap().id(), id);
        assert_eq!(check_uploads(editor, &ctx, true), [[0, 0, 89, 65]]);
    }

    #[test]
    fn texture_size_tracks_unsynchronized_undo_and_equal_area_rotation() {
        let mut app = crate::desktop::tests::studio();
        app.editor.session = crate::application::Session::new(
            crate::plugins::Registry::load(
                &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("plugins"),
            )
            .unwrap(),
        )
        .unwrap();
        let ctx = Context::default();
        app.editor
            .core("canvas.new", serde_json::json!({"width":12,"height":8}));
        app.editor.refresh_texture(&ctx);
        let first = app.editor.texture.as_ref().unwrap().id();
        app.editor.core(
            "canvas.image_size",
            serde_json::json!({"width":6,"method":"area"}),
        );
        app.editor.refresh_texture(&ctx);
        assert_eq!(app.editor.texture.as_ref().unwrap().size(), [6, 4]);
        assert_ne!(app.editor.texture.as_ref().unwrap().id(), first);
        app.editor.actions.push(Action::Undo);
        app.run_actions(&ctx);
        app.editor.refresh_texture(&ctx);
        assert_eq!(app.editor.texture.as_ref().unwrap().size(), [12, 8]);
        assert_eq!(check_uploads(&app.editor, &ctx, true), [[0, 0, 12, 8]]);
        app.editor
            .core("canvas.rotate_90_cw", serde_json::json!({}));
        app.editor.refresh_texture(&ctx);
        assert_eq!(app.editor.texture.as_ref().unwrap().size(), [8, 12]);
        assert_eq!(check_uploads(&app.editor, &ctx, true), [[0, 0, 8, 12]]);
        let id = app.editor.texture.as_ref().unwrap().id();
        app.editor
            .core("layer.fill_color", serde_json::json!({"color":"#336699"}));
        app.editor.refresh_texture(&ctx);
        assert_eq!(app.editor.texture.as_ref().unwrap().id(), id);
        app.editor.actions.push(Action::Undo);
        app.run_actions(&ctx);
        app.editor.actions.push(Action::Undo);
        app.run_actions(&ctx);
        app.editor.refresh_texture(&ctx);
        assert_eq!(app.editor.texture.as_ref().unwrap().size(), [12, 8]);
    }
}
