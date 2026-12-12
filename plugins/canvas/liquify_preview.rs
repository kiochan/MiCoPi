//! Bounded preview cadence and texture delivery for an isolated Liquify draft.
use super::*;
use crate::application::Session;

fn interval(cost: Duration) -> Duration {
    // Leave time for the canvas and packet pump even on slow composites.
    cost.saturating_mul(3)
        .clamp(Duration::from_millis(16), Duration::from_millis(100))
}

impl Draft {
    pub(super) fn refresh_preview(&mut self, s: &Session, ctx: &Context) {
        let delay = interval(self.preview_cost).saturating_sub(self.last_preview.elapsed());
        if !delay.is_zero() {
            ctx.request_repaint_after(delay);
            return;
        }
        let start = Instant::now();
        match self.upload_preview(s, ctx) {
            Ok(()) => {
                self.native.preview_presented();
                self.dirty = false;
                self.preview_cost = start.elapsed();
                self.last_preview = Instant::now();
            }
            Err(error) => self.preview_error = error,
        }
    }

    fn upload_preview(&mut self, s: &Session, ctx: &Context) -> Result<(), String> {
        self.native.restore_working_set(s)?;
        let size = [s.doc.width, s.doc.height];
        if self.texture.is_none() {
            // A CPU cache alone cannot satisfy a lost GPU image.
            self.display = DisplayCache::default();
        }
        let frame = self.native.preview_frame(s, self.display.can_patch(size))?;
        let mut uploads = Vec::new();
        for (bounds, pixels) in frame.patches() {
            match self.display.prepare_region(pixels, size, bounds) {
                Ok(Upload::Unchanged) => {}
                Ok(upload) => uploads.push(upload),
                Err(error) => {
                    // Nothing reached the renderer. Force the next attempt to
                    // repair even patches that already changed the CPU cache.
                    self.display = DisplayCache::default();
                    return Err(error);
                }
            }
        }
        for upload in uploads {
            match upload {
                Upload::Unchanged => {}
                Upload::Full(image) => {
                    if let Some(texture) = &mut self.texture {
                        texture.set(image, TextureOptions::LINEAR);
                    } else {
                        self.texture = Some(ctx.load_texture(
                            "liquify-preview",
                            image,
                            TextureOptions::LINEAR,
                        ));
                    }
                }
                Upload::Partial { origin, image } => {
                    self.texture
                        .as_mut()
                        .ok_or("Liquify preview texture was lost; cancel and reopen")?
                        .set_partial(origin, image, TextureOptions::LINEAR);
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fast_previews_update_early_and_costly_frames_leave_time_for_input() {
        assert_eq!(interval(Duration::ZERO), Duration::from_millis(16));
        assert_eq!(
            interval(Duration::from_millis(8)),
            Duration::from_millis(24)
        );
        assert_eq!(
            interval(Duration::from_millis(200)),
            Duration::from_millis(100)
        );
    }
}
