//! Explicitly review a correction against newer pixels on the same canvas.
//! A failed refresh never authorizes Apply on the new revision.
use super::*;
use crate::engine::raster_masks::PlaneView;

impl Draft {
    pub(crate) fn same_canvas(&self, s: &Session) -> bool {
        self.request.document_identity == s.doc.identity
            && self.extent == [s.doc.width, s.doc.height]
    }

    pub(super) fn copy_current_sources(&mut self, s: &Session) -> Result<(), String> {
        for (id, pixels, mask) in &mut self.outputs.layers {
            let index = s
                .doc
                .layer_index(*id)
                .ok_or("Liquify source layer disappeared")?;
            let source = &s.doc.layers[index].pixels;
            if pixels.len() != source.len() {
                return Err("Liquify canvas size or document changed. Reopen Liquify.".into());
            }
            pixels.copy_from_slice(source);
            if let Some((id, SamplePlane::Dense(bytes))) = mask {
                match s.doc.mask_plane(*id)? {
                    PlaneView::Uniform(v) => bytes.fill(v),
                    PlaneView::Dense(raw) if raw.len() == bytes.len() => bytes.copy_from_slice(raw),
                    _ => return Err("Raster mask storage does not match the canvas".into()),
                }
            }
        }
        Ok(())
    }

    fn validate_refreshed_outputs(&self, s: &Session) -> Result<(), String> {
        for (id, pixels, _) in &self.outputs.layers {
            let index = s
                .doc
                .layer_index(*id)
                .ok_or("Liquify source layer disappeared")?;
            s.doc.validate_layer_transform_pixels(index, pixels)?;
        }
        Ok(())
    }

    fn resample_current(&mut self, s: &Session) -> Result<(), String> {
        self.copy_current_sources(s)?;
        let regions = self.affected_regions(s);
        let field = self
            .field
            .as_ref()
            .ok_or("Retry the preview before changing layers.")?;
        for region in regions.iter() {
            targets::sample_region(
                s,
                field,
                self.request.method,
                *region,
                &mut self.outputs.layers,
            )?;
        }
        self.validate_refreshed_outputs(s)
    }

    pub(crate) fn refresh_source(&mut self, s: &Session) -> Result<(), String> {
        super::super::owner_affine::require_idle(s).map_err(|e| e.to_string())?;
        if !self.same_canvas(s) {
            return Err("Liquify canvas size or document changed. Reopen Liquify.".into());
        }
        if self.history_pending() || self.pending.iter().any(Option::is_some) {
            return Err("Finish the current Liquify stroke before changing layers.".into());
        }
        let mut candidate = Request {
            document_identity: self.request.document_identity,
            document_revision: s.revision,
            layer_ids: self.request.layer_ids.clone(),
            spacing: self.request.spacing,
            method: self.request.method,
            steps: Vec::new(),
        };
        let next = plan(s, &candidate)?;
        if next.scope != self.scope
            || s.doc.validate_owner_transform_scope(&self.scope)? != self.pairs
        {
            return Err("Liquify captured owner scope changed; reopen the draft".into());
        }
        s.doc.owner_preview_cost(self.scope.mask_ids())?;
        if self.valid && self.field.is_some() {
            // The field only depends on document coordinates. Refill the
            // existing owner planes, then sample the active gesture prefix.
            if let Err(e) = self.resample_current(s) {
                self.release_working_set();
                return Err(e);
            }
            self.preview_effects = OwnerPreviewEffects::default();
            self.preview_damage = DisplayDamage::full(s.doc.width, s.doc.height);
            self.request.document_revision = s.revision;
        } else {
            // Apply and a failed history worker can release the native field.
            // Reconstruct from the original bounded transcript only on demand.
            self.release_working_set();
            candidate
                .steps
                .try_reserve_exact(self.request.steps.len())
                .map_err(|_| "Cannot reserve Liquify event transcript")?;
            candidate.steps.extend_from_slice(&self.request.steps);
            let mut rebuilt = Self::begin(s, candidate)?;
            if rebuilt.request.steps.len() != self.request.steps.len()
                || rebuilt.pairs != self.pairs
            {
                return Err("Liquify history no longer matches the original draft".into());
            }
            rebuilt.validate_refreshed_outputs(s)?;
            rebuilt.history = self.history.take();
            *self = rebuilt;
        }
        Ok(())
    }
}
