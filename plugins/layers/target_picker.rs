//! Explicit draft membership. No operation here changes document selection.
use super::*;

fn include(ids: &mut Vec<u64>, incoming: &[u64]) {
    for &id in incoming {
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
}

impl Editor {
    pub(in crate::desktop) fn liquify_target_available(&self, index: usize) -> bool {
        let doc = &self.session.doc;
        doc.layer_visible(index) && !doc.pixel_locked(index) && !doc.position_locked(index)
    }

    pub(super) fn liquify_target_button(
        &self,
        ui: &mut Ui,
        title: &str,
        ids: &[u64],
    ) -> Option<crate::application::Action> {
        if !self
            .session
            .registry
            .actions
            .contains_key("canvas.liquify.open")
        {
            return None;
        }
        let doc = &self.session.doc;
        let enabled = !ids.is_empty()
            && ids.iter().all(|id| {
                doc.layer_index(*id)
                    .is_some_and(|i| self.liquify_target_available(i))
            });
        let response = ui
            .add_enabled(enabled, Button::new(tr(title)).wrap())
            .on_disabled_hover_text(tr(
                "Show the target layers and unlock pixels and position to use Liquify.",
            ))
            .on_hover_ui(|ui| {
                ui.set_max_width(self.settings.ui.font_size * 22.);
                for &id in ids {
                    if let Some(i) = doc.layer_index(id) {
                        ui.add(Label::new(self.target_layer_title(i)).wrap());
                    }
                }
            });
        if response.clicked() {
            ui.close();
            return Some(crate::application::Action::new(
                "canvas.liquify.open",
                json!({"layer_ids":ids}),
            ));
        }
        None
    }

    /// Keep artist names intact. Show the parent for nested layers and add an
    /// identity suffix when names repeat.
    pub(in crate::desktop) fn target_layer_title(&self, index: usize) -> String {
        let doc = &self.session.doc;
        let parent = doc.layer_parent_id(index);
        let mut name = doc.layer_name(index);
        if (0..doc.layers.len()).any(|i| {
            i != index
                && (doc.custom_layer_name(i) == name
                    || (doc.custom_layer_name(i).is_empty() && doc.layer_name(i) == name))
        }) {
            name.push_str(&format!("  #{}", doc.layer_id(index)));
        }
        if let Some(group) = doc.layer_groups().iter().find(|g| g.id == parent) {
            format!("{} / {}", group.name, name)
        } else {
            name
        }
    }

    /// Add folders and the reciprocal raster links of the checked IDs only on
    /// explicit request. A later selection or link edit cannot widen a draft.
    pub(in crate::desktop) fn layer_target_additions(
        &self,
        ui: &mut Ui,
        ids: &mut Vec<u64>,
    ) -> bool {
        let doc = &self.session.doc;
        let previous_count = ids.len();
        if doc.has_groups() {
            ui.menu_button(tr("Add Group"), |ui| {
                ui.set_max_width(
                    (self.settings.ui.font_size * 20.).min(ui.ctx().content_rect().width() * 0.8),
                );
                ScrollArea::vertical()
                    .max_height(self.settings.ui.control_height * 8.)
                    .show(ui, |ui| {
                        for group in doc.layer_groups() {
                            let Ok(members) = doc.group_layer_ids(group.id) else {
                                continue;
                            };
                            if members.is_empty() {
                                continue;
                            }
                            let label = format!("{}  ·  {}", group.name, members.len());
                            let add = ui
                                .add_enabled(
                                    members.iter().any(|id| !ids.contains(id)),
                                    Button::new(label).wrap(),
                                )
                                .on_hover_ui(|ui| {
                                    for id in &members {
                                        if let Some(i) = doc.layer_index(*id) {
                                            ui.label(self.target_layer_title(i));
                                        }
                                    }
                                });
                            if add.clicked() {
                                include(ids, &members);
                                ui.close();
                            }
                        }
                    });
            });
        }
        if doc.has_layer_links() {
            let sets = doc.layer_link_sets();
            let can_add = sets.iter().any(|set| {
                set.iter().any(|id| ids.contains(id)) && set.iter().any(|id| !ids.contains(id))
            });
            let add = ui.add_enabled(can_add, Button::new(tr("Add Linked Layers")).wrap());
            #[cfg(test)]
            ui.data_mut(|d| d.insert_temp(Id::new("target-add-linked"), add.rect));
            if add.clicked() {
                for set in sets {
                    if set.iter().any(|id| ids.contains(id)) {
                        include(ids, &set);
                    }
                }
            }
        }
        previous_count != ids.len()
    }
}
