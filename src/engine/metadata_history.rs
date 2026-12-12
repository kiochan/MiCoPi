//! Small reversible edits which never change the rendered image.
//! Use the full composition path for masks, stack changes or visual properties.
use super::*;
use crate::engine::{document_info, raster_masks::PaintTarget, selection, transform, workflow};

#[derive(Clone)]
pub(super) enum CompositionChange {
    Image(Composition),
    Metadata(MetadataEdit),
}

#[derive(Clone)]
pub(super) struct MetadataEdit {
    change: MetadataChange,
    selected: Vec<u64>,
    target: PaintTarget,
}

/// Each variant stores only the values swapped by that operation. In particular,
/// changing a label must not charge a full live selection to history again.
#[derive(Clone)]
pub(super) enum MetadataChange {
    Selection(selection::SelectionState),
    Resolution(document_info::Info),
    Workflow(workflow::Graph),
    LastTransform(Option<transform::Recipe>),
    Layer(usize, LayerMetadata),
    Links(Vec<LayerMetadata>),
    GroupName(u64, String),
    AdjustmentName(u64, String),
    MaskLink(u64, bool),
}

impl MetadataChange {
    fn exchange(&mut self, doc: &mut Document) {
        use std::mem::swap;
        match self {
            Self::Selection(value) => swap(value, &mut doc.selection),
            Self::Resolution(value) => swap(value, &mut doc.document_info),
            Self::Workflow(value) => swap(value, &mut doc.workflow),
            Self::LastTransform(value) => swap(value, &mut doc.last_transform),
            Self::Layer(index, item) => {
                let current = &mut doc.layer_metadata[*index];
                debug_assert_eq!(current.id, item.id);
                swap(item, current);
            }
            Self::Links(items) => {
                debug_assert!(items
                    .iter()
                    .map(|m| m.id)
                    .eq(doc.layer_metadata.iter().map(|m| m.id)));
                swap(items, &mut doc.layer_metadata);
            }
            Self::GroupName(id, name) => {
                let item = doc
                    .groups
                    .as_mut()
                    .expect("Group history owns a tree")
                    .group_mut(*id)
                    .expect("Group history owns this group");
                swap(name, &mut item.name);
            }
            Self::AdjustmentName(id, name) => {
                let item = doc
                    .groups
                    .as_mut()
                    .expect("Adjustment history owns a tree")
                    .adjustments
                    .iter_mut()
                    .find(|item| item.id == *id)
                    .expect("Adjustment history owns this adjustment");
                swap(name, &mut item.name);
            }
            Self::MaskLink(id, linked) => {
                let item = doc
                    .raster_masks
                    .items
                    .iter_mut()
                    .find(|item| item.id == *id)
                    .expect("Mask history owns this mask");
                swap(linked, &mut item.linked);
            }
        }
        // Layer and node inspectors use this generation to reject stale drafts.
        // Names and locks do not alter any compiled image instructions.
        if matches!(
            self,
            Self::Layer(..)
                | Self::Links(..)
                | Self::GroupName(..)
                | Self::AdjustmentName(..)
                | Self::MaskLink(..)
        ) {
            doc.groups_revision = doc.groups_revision.wrapping_add(1);
        }
    }
}

impl MetadataEdit {
    pub(super) fn bytes(&self) -> usize {
        use MetadataChange::*;
        std::mem::size_of::<Self>()
            + self.selected.len() * 8
            + match &self.change {
                Selection(state) => state.memory_bytes(),
                Resolution(_) | LastTransform(_) | MaskLink(..) => 0,
                Workflow(graph) => graph.bytes(),
                Layer(_, item) => item.memory_bytes(),
                Links(items) => items.iter().map(LayerMetadata::memory_bytes).sum(),
                GroupName(_, name) | AdjustmentName(_, name) => name.len(),
            }
    }

    pub(super) fn swap(&mut self, doc: &mut Document) {
        self.change.exchange(doc);
        // Keep the focus behavior of a composition Undo after non-undoable
        // changes to the selected rows or paint target.
        std::mem::swap(&mut self.selected, &mut doc.selected_layer_ids);
        std::mem::swap(&mut self.target, &mut doc.raster_masks.target);
        doc.normalize_layer_selection();
    }
}

impl Document {
    /// The caller validates the replacement first. Do not clear an outstanding
    /// drawing region, display upload or renderer error when publishing it.
    pub(super) fn commit_metadata(&mut self, mut change: MetadataChange) {
        self.finish();
        change.exchange(self);
        let saved = MetadataEdit {
            change,
            selected: self.selected_layer_ids.clone(),
            target: self.raster_masks.target,
        };
        self.stroke = Some(Edit {
            layer: self.active,
            tiles: BTreeMap::new(),
            mask_tiles: BTreeMap::new(),
            mask_change: None,
            metadata_bytes: saved.bytes(),
            composition: Some(CompositionChange::Metadata(saved)),
            layer_change: None,
            group: None,
        });
        self.finish();
    }
}

#[cfg(test)]
#[path = "metadata_history_tests.rs"]
mod tests;
