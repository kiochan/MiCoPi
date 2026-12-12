//! Isolated whole-owner preview: borrow untouched storage and derived caches.
use super::*;
use crate::engine::raster_masks::{PlaneView, SamplePlane};
use micopi_plugin_api as abi;

const COMPOSITE_LIMIT: usize = 64 * 1024 * 1024;
const EFFECT_LIMIT: usize = 64 * 1024 * 1024;

/// One bounded allocation of tightly packed regions in document coordinates.
/// A failed native callback never publishes an incomplete set of patches.
pub(crate) struct OwnerPreviewFrame {
    damage: DisplayDamage,
    pub(crate) pixels: Vec<u32>,
}

fn pixel_count([x, y, right, bottom]: [usize; 4]) -> usize {
    (right - x) * (bottom - y)
}

impl OwnerPreviewFrame {
    fn new(damage: DisplayDamage, area: usize) -> Result<Self, String> {
        let count = damage
            .regions()
            .iter()
            .copied()
            .map(pixel_count)
            .sum::<usize>();
        if count == 0 || count > area {
            return Err("Owner preview regions exceed the composite budget".into());
        }
        let mut pixels = Vec::new();
        pixels
            .try_reserve_exact(count)
            .map_err(|_| "Cannot reserve owner preview pixels")?;
        pixels.resize(count, 0);
        Ok(Self { damage, pixels })
    }

    fn render(
        &mut self,
        mut render: impl FnMut([usize; 4], &mut [u32]) -> Result<(), String>,
    ) -> Result<(), String> {
        let mut remaining = self.pixels.as_mut_slice();
        for &rect in self.damage.regions() {
            let (patch, rest) = remaining.split_at_mut(pixel_count(rect));
            render(rect, patch)?;
            remaining = rest;
        }
        Ok(())
    }

    pub(crate) fn patches(&self) -> impl Iterator<Item = ([usize; 4], &[u32])> {
        let mut offset = 0;
        let pixels = &self.pixels;
        self.damage.regions().iter().map(move |&rect| {
            let start = offset;
            offset += pixel_count(rect);
            (rect, &pixels[start..offset])
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub(crate) struct OwnerPreviewCost {
    pub composite_bytes: usize,
    pub effect_bytes: usize,
    pub extra_bytes: usize,
}

enum PreparedMask<'a> {
    Borrowed(PlaneView<'a>),
    Owned(SamplePlane),
}
/// Derived bytes belong to one revision-guarded draft. The caller retains
/// all raw damage until the corresponding texture updates are submitted.
#[derive(Default)]
pub(crate) struct OwnerPreviewEffects {
    planes: Vec<(EffectKey, SamplePlane)>,
}

#[derive(PartialEq, Eq)]
struct EffectKey {
    document: u64,
    size: [usize; 2],
    id: u64,
    density: u8,
    radius: u16,
}

impl EffectKey {
    fn new(doc: &Document, mask: &crate::engine::raster_masks::MaskMetadata) -> Self {
        Self {
            document: doc.identity,
            size: [doc.width, doc.height],
            id: mask.id,
            density: mask.density,
            radius: mask.feather_radius_px,
        }
    }
}
impl PreparedMask<'_> {
    fn view(&self) -> PlaneView<'_> {
        match self {
            Self::Borrowed(view) => *view,
            Self::Owned(plane) => plane.view(),
        }
    }
}
fn identity(metadata: &crate::engine::raster_masks::MaskMetadata) -> bool {
    metadata.density == 255 && metadata.feather_radius_px == 0
}

impl Document {
    fn validate_owner_preview_source(&self) -> Result<usize, String> {
        self.validate_canvas_geometry_frame(self.width, self.height)?;
        let area = self
            .width
            .checked_mul(self.height)
            .ok_or("Owner preview dimensions overflow")?;
        if self.layers.iter().any(|layer| layer.pixels.len() != area)
            || self.composite.len() != area
        {
            return Err("Owner preview source storage does not match the canvas".into());
        }
        let composition = self.composition();
        composition.validate_layer_metadata()?;
        composition.validate_layer_selection(self.active)?;
        self.selection.validate(self.width, self.height)?;
        self.validate_mask_storage()?;
        self.ensure_graph_renderer()?;
        Ok(area)
    }

    /// Read-only worst-case extra storage. Changed masks may become dense even
    /// when their current source is uniform; untouched valid effects are borrowed.
    pub(crate) fn owner_preview_cost(&self, mask_ids: &[u64]) -> Result<OwnerPreviewCost, String> {
        let area = self.validate_owner_preview_source()?;
        if mask_ids.len() > crate::engine::raster_masks::MAX_MASKS
            || mask_ids.iter().enumerate().any(|(index, id)| {
                mask_ids[..index].contains(id)
                    || !self
                        .raster_masks
                        .items
                        .iter()
                        .any(|metadata| metadata.id == *id)
            })
        {
            return Err("Owner preview requires unique existing raster mask IDs".into());
        }
        let composite_bytes = area
            .checked_mul(4)
            .ok_or("Owner preview composite cost overflow")?;
        let mut effect_bytes = 0usize;
        for (slot, metadata) in self.raster_masks.items.iter().enumerate() {
            if !metadata.enabled || metadata.density == 0 || identity(metadata) {
                continue;
            }
            let changed = mask_ids.contains(&metadata.id);
            if !changed && self.effective_mask_view(slot).is_ok() {
                continue;
            }
            let bytes = if changed {
                area
            } else {
                match self.mask_planes[slot].samples.view() {
                    PlaneView::Uniform(255) => 0,
                    PlaneView::Uniform(_) => 1,
                    PlaneView::Dense(_) => area,
                }
            };
            effect_bytes = effect_bytes
                .checked_add(bytes)
                .ok_or("Owner preview effect cost overflow")?;
        }
        if composite_bytes > COMPOSITE_LIMIT || effect_bytes > EFFECT_LIMIT {
            return Err("Transform preview exceeds its separate composite or mask-effect memory limit; disable Preview to apply".into());
        }
        Ok(OwnerPreviewCost {
            composite_bytes,
            effect_bytes,
            extra_bytes: composite_bytes + effect_bytes,
        })
    }

    /// Only the temporary surface and necessary effective overrides are owned.
    /// This never prepares/mutates Document caches, metadata, history or pixels.
    pub(crate) fn preview_owner_transform<'a>(
        &'a self,
        layers: &[(u64, &'a [u32])],
        masks: &[(u64, PlaneView<'a>)],
    ) -> Result<Vec<u32>, String> {
        Ok(self
            .preview_owner_updates(layers, masks, None, None)?
            .pixels)
    }

    pub(crate) fn preview_owner_updates<'a>(
        &'a self,
        layers: &[(u64, &'a [u32])],
        masks: &[(u64, PlaneView<'a>)],
        damage: Option<&DisplayDamage>,
        effects: Option<&mut OwnerPreviewEffects>,
    ) -> Result<OwnerPreviewFrame, String> {
        self.preview_owner_pixels(layers, masks, true, None, damage, effects)
    }

    /// Color-only overrides retain position locks; all other validation and
    /// borrowed graph/mask composition are shared with geometric previews.
    pub(crate) fn preview_layer_color(
        &self,
        layer_id: u64,
        pixels: &[u32],
    ) -> Result<Vec<u32>, String> {
        Ok(self
            .preview_owner_pixels(&[(layer_id, pixels)], &[], false, None, None, None)?
            .pixels)
    }

    /// Render a validated candidate adjustment graph over immutable source owners.
    pub(super) fn preview_adjustment_plan(
        &self,
        plan: &super::group_editing::GroupPlan,
    ) -> Result<Vec<u32>, String> {
        Ok(self
            .preview_owner_pixels(&[], &[], false, Some(plan), None, None)?
            .pixels)
    }

    fn preview_owner_pixels<'a>(
        &'a self,
        layers: &[(u64, &'a [u32])],
        masks: &[(u64, PlaneView<'a>)],
        geometry: bool,
        candidate: Option<&super::group_editing::GroupPlan>,
        damage: Option<&DisplayDamage>,
        mut effects: Option<&mut OwnerPreviewEffects>,
    ) -> Result<OwnerPreviewFrame, String> {
        let mask_ids = masks.iter().map(|(id, _)| *id).collect::<Vec<_>>();
        let _cost = self.owner_preview_cost(&mask_ids)?;
        let area = self.width * self.height;
        let plan = candidate.map_or(self.plan.as_slice(), |p| p.plan.as_slice());
        let colors = match candidate {
            Some(p) => p.levels.as_ref(),
            None => self.levels_plan.as_ref(),
        };
        let masked_layers = candidate.map_or(&self.masked_layers, |p| &p.masked_layers);
        if layers.len() > MAX_LAYERS
            || layers
                .iter()
                .enumerate()
                .any(|(index, (id, _))| layers[..index].iter().any(|(other, _)| other == id))
        {
            return Err("Owner preview requires unique raster IDs".into());
        }
        for (id, pixels) in layers {
            let index = self
                .layer_index(*id)
                .ok_or("Owner preview layer does not exist")?;
            self.validate_layer_preview_pixels(index, pixels, geometry)?;
        }
        if masks
            .iter()
            .any(|(_, view)| matches!(view,PlaneView::Dense(samples) if samples.len()!=area))
        {
            return Err("Owner preview mask storage does not match the canvas".into());
        }
        let damage = self.owner_preview_regions(damage, &mask_ids, plan)?;
        // Take all scratch before callbacks. Failure discards every derived
        // byte, including partially written output. The next try is cold.
        let mut scratch = effects
            .as_deref_mut()
            .map(std::mem::take)
            .unwrap_or_default();
        scratch.planes.retain(|(key, _)| {
            masks
                .iter()
                .any(|(id, view)| key.id == *id && matches!(view, PlaneView::Dense(_)))
                && self.raster_masks.items.iter().any(|metadata| {
                    metadata.id == key.id
                        && metadata.enabled
                        && metadata.density != 0
                        && !identity(metadata)
                        && *key == EffectKey::new(self, metadata)
                })
        });
        let mut prepared = Vec::with_capacity(self.mask_planes.len());
        for (slot, metadata) in self.raster_masks.items.iter().enumerate() {
            if !metadata.enabled || metadata.density == 0 {
                prepared.push(PreparedMask::Borrowed(PlaneView::Uniform(255)));
                continue;
            }
            let replacement = masks
                .iter()
                .find(|(id, _)| *id == metadata.id)
                .map(|(_, view)| *view);
            if replacement.is_none() {
                if let Ok(view) = self.effective_mask_view(slot) {
                    prepared.push(PreparedMask::Borrowed(view));
                    continue;
                }
            }
            let raw = replacement.unwrap_or_else(|| self.mask_planes[slot].samples.view());
            if identity(metadata) || matches!(raw, PlaneView::Uniform(255)) {
                prepared.push(PreparedMask::Borrowed(raw));
                continue;
            }
            let key = EffectKey::new(self, metadata);
            let reuse = scratch.planes.iter().position(|(id, _)| *id == key);
            let (mut samples, mut dirty) = if let Some(i) = reuse {
                (scratch.planes.swap_remove(i).1, damage.clone())
            } else {
                let samples = match raw {
                    PlaneView::Uniform(_) => SamplePlane::Uniform(0),
                    PlaneView::Dense(_) => {
                        let mut bytes = Vec::new();
                        bytes
                            .try_reserve_exact(area)
                            .map_err(|_| "Cannot reserve preview mask effects")?;
                        bytes.resize(area, 0);
                        SamplePlane::Dense(bytes)
                    }
                };
                (samples, DisplayDamage::full(self.width, self.height))
            };
            super::mask_effects::evaluate_regions(
                self.renderer
                    .as_deref()
                    .ok_or("Compositor DLL is not loaded")?,
                super::mask_effects::descriptor(raw, self.width),
                metadata,
                [self.width, self.height],
                &mut samples,
                &mut dirty,
            )?;
            prepared.push(PreparedMask::Owned(samples));
        }
        let source = |index: usize| {
            layers
                .iter()
                .find(|(id, _)| *id == self.layer_id(index))
                .map_or(self.layers[index].pixels.as_slice(), |(_, pixels)| *pixels)
        };
        let mut frame = OwnerPreviewFrame::new(damage, area)?;
        if candidate.is_some() || self.requires_renderer() {
            let descriptors = prepared
                .iter()
                .map(|mask| super::mask_effects::descriptor(mask.view(), self.width))
                .collect::<Vec<_>>();
            let layers = self
                .layers
                .iter()
                .enumerate()
                .map(|(index, layer)| abi::CompositeLayer {
                    data: source(index).as_ptr(),
                    len: source(index).len(),
                    opacity: if self.has_raster_masks() && masked_layers[index] {
                        255
                    } else {
                        layer.opacity as u32
                    },
                    visible: layer.visible as u32,
                    mode: layer.mode as u32,
                })
                .collect::<Vec<_>>();
            let renderer = self
                .renderer
                .as_ref()
                .ok_or("Compositor DLL is not loaded")?;
            let nodes = if self.has_raster_masks()
                || candidate.is_some()
                || self.has_mixed_stack()
                || self.graph.enabled && (!self.graph.linked || self.graph.has_filters())
            {
                plan
            } else {
                &[]
            };
            frame.render(|[x, y, right, bottom], result| {
                let mut output = abi::Pixels {
                    data: result.as_mut_ptr(),
                    len: result.len(),
                    width: (right - x) as u32,
                    height: (bottom - y) as u32,
                    stride: (right - x) as u32,
                    origin_x: x as u32,
                    origin_y: y as u32,
                };
                renderer.render_color(
                    nodes,
                    &layers,
                    &descriptors,
                    colors.map_or(&[], |p| p.tables()),
                    colors.map_or(&[], |p| p.hsl()),
                    self.width as u32,
                    self.height as u32,
                    &mut output,
                )
            })?;
        } else {
            frame.render(|[left, top, right, _], result| {
                let w = right - left;
                for (line, row) in result.chunks_exact_mut(w).enumerate() {
                    let start = (top + line) * self.width + left;
                    for (layer, metadata) in
                        self.layers.iter().enumerate().filter(|(_, l)| l.visible)
                    {
                        let src = &source(layer)[start..start + w];
                        for (pixel, &word) in row.iter_mut().zip(src) {
                            *pixel = over(
                                *pixel,
                                (word & 0xffffff)
                                    | (((word >> 24) * metadata.opacity as u32 / 255) << 24),
                            );
                        }
                    }
                }
                Ok(())
            })?;
        }
        if let Some(effects) = effects {
            debug_assert!(scratch.planes.is_empty());
            for (metadata, mask) in self.raster_masks.items.iter().zip(prepared) {
                if let PreparedMask::Owned(plane @ SamplePlane::Dense(_)) = mask {
                    if mask_ids.contains(&metadata.id) {
                        scratch.planes.push((EffectKey::new(self, metadata), plane));
                    }
                }
            }
            *effects = scratch;
        }
        Ok(frame)
    }

    fn owner_preview_regions(
        &self,
        damage: Option<&DisplayDamage>,
        mask_ids: &[u64],
        plan: &[abi::CompositeNode],
    ) -> Result<DisplayDamage, String> {
        // Current blend, filter, mask and adjustment nodes are pointwise.
        // Unknown kernels must retain full-frame invalidation.
        let local = plan
            .iter()
            .all(|n| n.kind <= 13 && (n.kind != 1 || n.mode <= 4));
        let Some(raw) = damage.filter(|d| local && !d.regions().is_empty()) else {
            return Ok(DisplayDamage::full(self.width, self.height));
        };
        let radius = self
            .raster_masks
            .items
            .iter()
            .filter(|m| m.enabled && m.density > 0 && mask_ids.contains(&m.id))
            .map(|m| m.feather_radius_px as usize)
            .max()
            .unwrap_or(0);
        let mut out = DisplayDamage::default();
        for &rect in raw.regions() {
            let [x, y, right, bottom] = rect;
            if x >= right || y >= bottom || right > self.width || bottom > self.height {
                return Err("Invalid owner preview region".into());
            }
            out.insert(super::mask_effects::expand(
                rect,
                radius,
                self.width,
                self.height,
            ));
        }
        out.compact();
        Ok(out)
    }
}

#[cfg(test)]
#[path = "owner_preview_tests.rs"]
mod tests;
