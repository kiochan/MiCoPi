//! Reuse an accepted deformation when reviewing the exact raster set.
//! All fallible work is private to the additions until the complete set passes.
use super::*;
use crate::plugins::{native::NativeLiquify, owner_affine::LayerOutput};

pub(super) fn copy_owner(s: &Session, id: u64, mask: Option<u64>) -> Result<LayerOutput, String> {
    let index = s
        .doc
        .layer_index(id)
        .ok_or("Liquify source layer disappeared")?;
    Ok((
        id,
        copied(&s.doc.layers[index].pixels)?,
        mask.map(|id| dense_mask(s, id).map(|p| (id, p)))
            .transpose()?,
    ))
}

pub(super) fn sample_region(
    s: &Session,
    field: &NativeLiquify,
    method: Method,
    region: abi::Region,
    layers: &mut [LayerOutput],
) -> Result<(), String> {
    let interpolation = u32::from(method != Method::Nearest);
    for (id, pixels, mask) in layers {
        let index = s
            .doc
            .layer_index(*id)
            .ok_or("Liquify source layer disappeared")?;
        field.pixels_frame_region(&s.doc.layers[index].pixels, interpolation, region, pixels)?;
        if let Some((id, SamplePlane::Dense(bytes))) = mask {
            field.mask_frame_region(s.doc.mask_plane(*id)?, interpolation, region, bytes)?;
        }
    }
    Ok(())
}

impl Draft {
    pub(super) fn affected_regions(&self, s: &Session) -> regions::Disjoint {
        let damage = if self.request.steps.is_empty() {
            [None; 4]
        } else {
            self.history
                .as_ref()
                .and_then(|h| h.applied_damage(self.request.steps.len()))
                .unwrap_or([
                    Some(abi::Region {
                        x: 0,
                        y: 0,
                        width: s.doc.width as u32,
                        height: s.doc.height as u32,
                    }),
                    None,
                    None,
                    None,
                ])
        };
        regions::disjoint(&damage)
    }
    /// A target review changes only the draft. The registered Apply action
    /// still carries exact IDs and the original source revision.
    pub(crate) fn retarget_layers(&mut self, s: &Session, ids: Vec<u64>) -> Result<bool, String> {
        self.check_source(s)?;
        if self.history_pending() || self.pending.iter().any(Option::is_some) {
            return Err("Finish the current Liquify stroke before changing layers.".into());
        }
        let field = self
            .field
            .as_ref()
            .ok_or("Retry the preview before changing layers.")?;
        let current = s.doc.validate_owner_transform_scope(&self.scope)?;
        if self.pairs != current
            || self.outputs.layers.len() != current.len()
            || !self
                .outputs
                .layers
                .iter()
                .zip(&current)
                .all(|((id, _, mask), pair)| (*id, mask.as_ref().map(|m| m.0)) == *pair)
        {
            return Err("Liquify captured owner scope changed; reopen the draft".into());
        }
        // The accepted transcript stays in its original allocation. It has
        // already passed validation and is independent of layer membership.
        let candidate = Request {
            document_identity: self.request.document_identity,
            document_revision: self.request.document_revision,
            layer_ids: ids,
            spacing: self.request.spacing,
            method: self.request.method,
            steps: Vec::new(),
        };
        let next = plan(s, &candidate)?.scope;
        if next == self.scope {
            return Ok(false);
        }
        let pairs = s.doc.validate_owner_transform_scope(&next)?;
        s.doc.owner_preview_cost(next.mask_ids())?;
        // Never hold two complete candidate sets. Include removed owners in
        // the transient byte check because they survive until the swap.
        let mut union = self.scope.layer_ids().to_vec();
        union.extend(
            next.layer_ids()
                .iter()
                .copied()
                .filter(|id| !self.scope.layer_ids().contains(id)),
        );
        s.doc.capture_owner_transform_scope(&union, None)?;

        let mut staged = Vec::with_capacity(pairs.len());
        for (id, mask) in &pairs {
            if !self.scope.layer_ids().contains(id) {
                staged.push(copy_owner(s, *id, *mask)?);
            }
        }
        let regions = self.affected_regions(s);
        if !staged.is_empty() {
            for region in regions.iter() {
                sample_region(s, field, self.request.method, *region, &mut staged)?;
            }
            for (id, pixels, _) in &staged {
                let i = s
                    .doc
                    .layer_index(*id)
                    .ok_or("Liquify source layer disappeared")?;
                s.doc.validate_layer_transform_pixels(i, pixels)?;
            }
        }

        // All remaining work is infallible. Preserve the RGBA and A8 vectors
        // for retained layers, even if the request changed their order.
        staged.extend(
            self.outputs
                .layers
                .drain(..)
                .filter(|(id, _, _)| next.layer_ids().contains(id)),
        );
        staged.sort_unstable_by_key(|(id, _, _)| next.layer_ids().iter().position(|v| v == id));
        self.outputs.layers = staged;
        // A removed mask may have feathered pixels outside the new scope.
        // Include its halo in both old pending damage and the active field.
        let removed_radius = s
            .doc
            .mask_state()
            .items
            .iter()
            .filter(|m| {
                self.scope.mask_ids().contains(&m.id)
                    && !next.mask_ids().contains(&m.id)
                    && m.enabled
                    && m.density > 0
            })
            .map(|m| m.feather_radius_px as usize)
            .max()
            .unwrap_or(0);
        for region in regions.iter() {
            self.preview_damage.insert([
                region.x as usize,
                region.y as usize,
                (region.x + region.width) as usize,
                (region.y + region.height) as usize,
            ]);
        }
        if removed_radius != 0 {
            let previous = std::mem::take(&mut self.preview_damage);
            for &[x, y, right, bottom] in previous.regions() {
                self.preview_damage.insert([
                    x.saturating_sub(removed_radius),
                    y.saturating_sub(removed_radius),
                    (right + removed_radius).min(s.doc.width),
                    (bottom + removed_radius).min(s.doc.height),
                ]);
            }
        }
        self.scope = next;
        self.pairs = pairs;
        self.request.layer_ids = candidate.layer_ids;
        Ok(true)
    }
}
