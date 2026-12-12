//! Reuse successful graph compilation checks between consecutive strokes.
//! Exact metadata comparisons also catch direct changes to public source
//! fields. A renderer replacement or a newly installed plan always starts cold.
use super::*;
use crate::engine::{groups::GroupTree, raster_masks::MaskState};
use std::sync::Weak;

/// At most one small source snapshot per masked or adjusted document. No
/// pixels, coverage planes, prepared tables, history or plugin loans live here.
pub(super) struct Source {
    size: [usize; 2],
    renderer: Weak<dyn Renderer>,
    graph: Graph,
    groups: Option<GroupTree>,
    next_group_id: u64,
    metadata: Vec<LayerMetadata>,
    modes: Vec<BlendMode>,
    opacities: Vec<u8>,
    masks: MaskState,
}

impl Source {
    fn capture(doc: &Document, renderer: &Arc<dyn Renderer>) -> Self {
        Self {
            size: [doc.width, doc.height],
            renderer: Arc::downgrade(renderer),
            graph: doc.graph.clone(),
            groups: doc.groups.clone(),
            next_group_id: doc.next_group_id,
            metadata: doc.layer_metadata.clone(),
            modes: doc.layers.iter().map(|l| l.mode).collect(),
            opacities: doc.layers.iter().map(|l| l.opacity).collect(),
            masks: doc.raster_masks.clone(),
        }
    }

    fn matches(&self, doc: &Document) -> bool {
        self.size == [doc.width, doc.height]
            && doc.renderer.as_ref().is_some_and(|renderer| {
                self.renderer
                    .upgrade()
                    .is_some_and(|saved| Arc::ptr_eq(&saved, renderer))
            })
            && self.next_group_id == doc.next_group_id
            && self.metadata == doc.layer_metadata
            && self.masks == doc.raster_masks
            && self.modes.len() == doc.layers.len()
            && doc
                .layers
                .iter()
                .enumerate()
                .all(|(i, layer)| self.modes[i] == layer.mode && self.opacities[i] == layer.opacity)
            && self.groups == doc.groups
            && self.graph == doc.graph
    }
}

impl Document {
    /// Returns true on a warm check. Keep live capabilities (even for hidden
    /// definitions) and raw storage validation at every contact. A pixel edit
    /// changes neither the generated instructions nor their input metadata.
    pub(crate) fn ensure_paint_renderer(&mut self) -> Result<bool, String> {
        if let Some(source) = self.paint_admission.as_deref().filter(|s| s.matches(self)) {
            self.validate_mask_plane_layout()?;
            self.ensure_color_support(&self.graph, true)?;
            self.ensure_adjustment_support(self.groups.as_ref(), true)?;
            if self.has_raster_masks() {
                self.ensure_raster_mask_renderer()?;
                self.ensure_raster_mask_properties(self.mask_state())?;
            }
            self.ensure_stack_renderer(&source.modes)?;
            return Ok(true);
        }

        self.ensure_graph_renderer()?;
        self.paint_admission = self
            .renderer
            .as_ref()
            .map(|renderer| Box::new(Source::capture(self, renderer)));
        Ok(false)
    }
}
