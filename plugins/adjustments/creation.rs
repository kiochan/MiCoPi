//! Capture an explicit selection once, before choosing a registered effect.
use super::*;
use crate::application::Action as DocumentAction;

#[derive(Clone)]
struct BindingDraft {
    revision: u64,
    layers: Vec<u64>,
    selection: Vec<u64>,
    review: bool,
}

impl Editor {
    fn capture_adjustment_sources(&self) -> BindingDraft {
        let selection = self.session.doc.selected_layer_ids();
        BindingDraft {
            revision: self.session.revision,
            layers: selection.clone(),
            selection,
            review: false,
        }
    }

    pub(super) fn adjustment_create_popup(
        &self,
        ui: &mut Ui,
        size: Vec2,
        pending: &mut Vec<DocumentAction>,
    ) {
        ui.push_id(("new-adjustment", self.session.doc.identity), |ui| {
            let key = ui.id().with("bound-layers");
            let (button, open) = egui::containers::menu::MenuButton::from_button(
                Button::new(tr("New Adjustment")).truncate().min_size(size),
            )
            .config(egui::containers::menu::MenuConfig::new()
                    .close_behavior(PopupCloseBehavior::CloseOnClickOutside))
            .ui(ui, |ui| {
                let a = &self.settings.ui;
                ui.set_max_width((a.control_height * 12.)
                    .min(ui.ctx().content_rect().width() - a.panel_padding * 4.)
                    .max(a.control_height * 4.));
                let mut draft = ui.data_mut(|d| d.get_temp::<BindingDraft>(key));
                let mut bound = draft.is_some();
                let count = draft.as_ref().map_or_else(
                    || (0..self.session.doc.layers.len()).filter(|&i| self.session.doc.layer_selected(i)).count(),
                    |value| value.layers.len(),
                );
                let label = shared_text(if draft.as_ref().is_some_and(|d| d.layers!=d.selection) {
                    "Bind Layers ({count})"
                }else{"Bind Selected Layers ({count})"}).replace("{count}", &count.to_string());
                let toggle = ui.checkbox(&mut bound, label);
                #[cfg(test)]
                ui.data_mut(|data| data.insert_temp(
                    Id::new(("adjustment-create-bind", self.session.doc.identity)), toggle.rect));
                if toggle.changed() {
                    draft = bound.then(|| self.capture_adjustment_sources());
                    ui.data_mut(|d| {
                        if let Some(value) = &draft { d.insert_temp(key, value.clone()); }
                        else { d.remove::<BindingDraft>(key); }
                    });
                }
                toggle.on_hover_ui(|ui| {
                    ui.label(shared_text("Apply the same adjustment to each selected layer. The adjustment appears at the top level."));
                    let doc = &self.session.doc;
                    for index in (0..doc.layers.len()).rev() {
                        let selected = draft.as_ref().map_or_else(
                            || doc.layer_selected(index),
                            |value| value.layers.contains(&doc.layer_id(index)),
                        );
                        if selected {ui.label(self.target_layer_title(index));}
                    }
                });
                if draft.as_ref().is_some_and(|d| d.revision != self.session.revision) {
                    ui.colored_label(ui.visuals().warn_fg_color, shared_text("Artwork changed. Check the selected layers before continuing."));
                    if ui.button(shared_text("Refresh Layer Targets")).clicked() {
                        let current = self.capture_adjustment_sources();
                        ui.data_mut(|d| d.insert_temp(key, current.clone()));
                        draft = Some(current);
                    }
                } else if let Some(value) = draft.as_mut() {
                    let mut changed=ui.toggle_value(&mut value.review, shared_text("Review Layers")).changed();
                    if value.review {
                        changed|=self.adjustment_layer_checks(ui,&mut value.layers);
                        super::targets::restore_order(&mut value.layers,&value.selection);
                        if value.layers!=value.selection && ui.small_button(shared_text("Restore Selected Layers")).clicked(){
                            value.layers.clone_from(&value.selection);
                            changed=true;
                        }
                    }
                    if value.layers.is_empty(){
                        ui.add(Label::new(shared_text("Choose a layer or turn off binding to adjust the layers below.")).wrap());
                    }
                    if changed {
                        ui.data_mut(|d|d.insert_temp(key,value.clone()));
                    }
                }
                let mask_key = Id::new(("adjustment-selection-mask",self.session.doc.identity));
                let has_selection = self.session.doc.selection().current.is_some();
                let mut mask = has_selection && ui.data_mut(|d|d.get_temp::<bool>(mask_key)).unwrap_or(false);
                if ui.add_enabled(has_selection,Checkbox::new(&mut mask,tr("Create Mask from Selection"))).changed() {
                    ui.data_mut(|d|d.insert_temp(mask_key,mask));
                }
                ui.add(Label::new(tr("The selection is copied once; later selection changes do not affect this mask.")).wrap());
                ui.separator();

                let current = draft.as_ref().is_none_or(|d| d.revision == self.session.revision && !d.layers.is_empty());
                let choice = ui.add_enabled_ui(current && !self.backend_contact_active(), |ui| {
                    ui.push_id(self.session.revision, |ui| self.adjustment_filter_choices(ui)).inner
                }).inner;
                if let Some(mut args) = choice {
                    if let Some(value) = &draft {
                        // Explicit IDs imply root placement, including when a
                        // nested group is being inspected. No intermediate edit.
                        args["target_layer_ids"] = json!(value.layers);
                    } else {
                        let (parent, index) = self.adjustment_placement_ui(ui.ctx());
                        args["parent_id"] = json!(parent);
                        args["index"] = json!(index);
                    }
                    if mask { args["mask_source"] = json!("selection"); }
                    let mut action = DocumentAction::new("adjustment.create", args);
                    action.expected_revision = draft.as_ref().map(|value| value.revision);
                    pending.push(action);
                    ui.data_mut(|d| d.remove::<BindingDraft>(key));
                    ui.close();
                }
            });
            button.on_hover_text(tr("New Adjustment")).on_disabled_hover_text(tr("Adjustment layers require a compatible compositor."));
            if open.is_none() {
                ui.data_mut(|d| d.remove::<BindingDraft>(key));
            }
        });
    }

    // Only the chosen provider needs an owned JSON request. In particular,
    // menu layout never clones all registered Curves/Levels schemas.
    fn adjustment_filter_choices(&self, ui: &mut Ui) -> Option<Value> {
        let mut choice = None;
        for def in self
            .plugin_nodes
            .values()
            .filter(|def| filter_definition(def))
        {
            let title = crate::i18n::translated_for(Some(&def.owner), &def.title).into_owned();
            if levels_definition(def)
                || curves_definition(def)
                || hsl_definition(def)
                || quantization_definition(def)
            {
                let supported = self.session.doc.renderer.as_ref().is_some_and(|r| {
                    if quantization_definition(def) {
                        r.supports_quantization()
                    } else if hsl_definition(def) {
                        r.supports_hsl()
                    } else if curves_definition(def) {
                        r.supports_curves()
                    } else {
                        r.supports_levels()
                    }
                });
                if ui.add_enabled(supported, Button::new(title)).clicked() {
                    choice = Some(json!({"node_type":def.id,"parameters":def.defaults}));
                }
                continue;
            }

            let mut show = |ui: &mut Ui| {
                for filter in Filter::ALL {
                    let Some(amount) = allowed(def, filter) else {
                        continue;
                    };
                    let button = ui.button(tr(filter.title()));
                    #[cfg(test)]
                    ui.data_mut(|data| {
                        data.insert_temp(
                            Id::new(("adjustment-create-choice", def.id.as_str(), filter as u32)),
                            button.rect,
                        )
                    });
                    if button.clicked() {
                        choice = Some(json!({"node_type":def.id,
                            "parameters":crate::plugins::adjustments::parameters(filter,amount)}));
                    }
                }
            };
            if def.id == "compositing.filter" {
                show(ui);
            } else {
                ui.menu_button(title, show);
            }
        }
        choice
    }
}
