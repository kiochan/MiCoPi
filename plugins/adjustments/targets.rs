//! Bound-source controls for both creation and non-destructive edits.
use super::*;

/// A draft stores exact IDs in the artist's original order. Toggling one
/// layer off and on must not make an otherwise unchanged edit dirty.
pub(super) fn restore_order(ids: &mut [u64], original: &[u64]) {
    if ids != original && ids.len() == original.len() && ids.iter().all(|id| original.contains(id))
    {
        ids.copy_from_slice(original);
    }
}

impl Editor {
    /// Only the surrounding artwork may have changed. Never overwrite another
    /// edit to this controller or resolve a missing layer by name or position.
    pub(super) fn can_refresh_shared_draft(&self, id: u64, draft: &Draft) -> bool {
        let doc = &self.session.doc;
        draft.value.target_layer_ids.as_ref().is_some_and(|ids| {
            doc.adjustment_parent_id(id) == Ok(0)
                && doc.adjustment(id).is_ok_and(|item| item == &draft.source)
                && ids.iter().all(|id| doc.layer_index(*id).is_some())
        })
    }

    pub(super) fn adjustment_layer_checks(&self, ui: &mut Ui, ids: &mut Vec<u64>) -> bool {
        let doc = &self.session.doc;
        let mut changed = false;
        if doc.has_groups() || doc.has_layer_links() {
            ui.horizontal_wrapped(|ui| {
                changed |= self.layer_target_additions(ui, ids);
            });
        }
        let a = &self.settings.ui;
        ScrollArea::vertical()
            .id_salt(("adjustment-target-list", doc.identity))
            .max_height(a.control_height * 5.)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.style_mut().wrap_mode = Some(TextWrapMode::Wrap);
                for index in (0..doc.layers.len()).rev() {
                    let layer = doc.layer_id(index);
                    let mut selected = ids.contains(&layer);
                    let response = ui
                        .push_id(layer, |ui| {
                            ui.checkbox(&mut selected, self.target_layer_title(index))
                        })
                        .inner;
                    #[cfg(test)]
                    ui.data_mut(|d| {
                        d.insert_temp(
                            Id::new(("adjustment-picked-layer", doc.identity, layer)),
                            response.rect,
                        )
                    });
                    if response.changed() {
                        if selected {
                            ids.push(layer);
                        } else {
                            ids.retain(|id| *id != layer);
                        }
                        changed = true;
                    }
                }
            });
        changed
    }
}
