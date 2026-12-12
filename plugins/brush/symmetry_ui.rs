//! Presentation controls dispatch the same scalar operation as automation.
use super::*;
impl Editor {
    pub(super) fn brush_symmetry_ui(&mut self, ui: &mut Ui) {
        let enabled = self.area_mode == 0
            && matches!(self.tool, Tool::Brush | Tool::Eraser)
            && !self.session.stroke.active()
            && self.session.pointer_checkpoint.is_none()
            && crate::plugins::brush_tip::provider(&self.session)
                .is_ok_and(|p| p.supports_symmetry());
        ui.add_enabled_ui(enabled, |ui| {
            let response = ui.collapsing(tr("Brush Symmetry"), |ui| {
                let mut mode = self.session.parameters.symmetry;
                ui.horizontal_wrapped(|ui| {
                    for candidate in crate::application::SymmetryMode::ALL {
                        let response = ui.selectable_value(&mut mode, candidate, tr(candidate.title()));
                        #[cfg(test)]
                        ui.data_mut(|data| data.insert_temp(
                            Id::new(("brush-symmetry-mode", candidate.title())),
                            (response.rect, response.enabled()),
                        ));
                    }
                });
                let mut patch = serde_json::Map::new();
                if mode != self.session.parameters.symmetry {
                    patch.insert("symmetry".into(), serde_json::json!(mode));
                }
                if self.session.registry.actions.contains_key("brush.symmetry.place") {
                    if self.placing_symmetry() {
                        let button = ui.button(tr("Cancel"));
                        #[cfg(test)]
                        ui.data_mut(|data| data.insert_temp(Id::new("brush-symmetry-cancel"), (button.rect, button.enabled())));
                        if button.clicked() {
                            self.cancel_symmetry_placement();
                        }
                    } else {
                        let button = ui.button(tr("Place on Canvas"));
                        #[cfg(test)]
                        ui.data_mut(|data| data.insert_temp(Id::new("brush-symmetry-place"), (button.rect, button.enabled())));
                        if button.on_hover_ui(|ui| {
                            ui.set_max_width(self.settings.ui.font_size * 21.);
                            ui.add(Label::new(tr("Tap or drag to place. Right-click to cancel.")).wrap());
                            if mode.is_off() {
                                ui.add(Label::new(tr("Placing an axis turns on vertical symmetry.")).wrap());
                            }
                            let keys = &self.settings.keys;
                            if let Some(i) = keys.commands().position(|c| c.id == "plugin.brush.symmetry.place") {
                                theme::keycaps(ui, &keys.label(i));
                            }
                        }).clicked() {
                            self.core("brush.symmetry.place", serde_json::json!({}));
                        }
                    }
                }
                for (id, title, current) in [
                    ("symmetry_x", "Symmetry X Anchor", self.session.parameters.symmetry_x),
                    ("symmetry_y", "Symmetry Y Anchor", self.session.parameters.symmetry_y),
                ] {
                    let mut value = current;
                    let response = ui.scope(|ui| parameter(ui, title, &mut value, 0. ..=1., "%", true, false)).response;
                    #[cfg(test)]
                    ui.data_mut(|data| data.insert_temp(
                        Id::new(("brush-symmetry-anchor", id)),
                        (response.rect, response.enabled()),
                    ));
                    if value != current { patch.insert(id.into(), serde_json::json!(value)); }
                }
                let reset = ui.button(tr("Center Symmetry Axes"));
                #[cfg(test)]
                ui.data_mut(|data| data.insert_temp(Id::new("brush-symmetry-reset"), (reset.rect, reset.enabled())));
                if reset.clicked() {
                    patch.insert("symmetry_x".into(), serde_json::json!(0.5));
                    patch.insert("symmetry_y".into(), serde_json::json!(0.5));
                }
                ui.add(Label::new(tr("Axes use document coordinates. Overlapping marks share the selected opacity mode.")).wrap());
                if !patch.is_empty() { self.core("brush.set", serde_json::Value::Object(patch)); }
            });
            #[cfg(test)]
            ui.data_mut(|data| data.insert_temp(Id::new("brush-symmetry-header"), response.header_response.rect));
        }).response.on_disabled_hover_text(tr("Symmetry needs a supporting Brush or Eraser and idle input."));
    }
}

#[cfg(test)]
#[path = "symmetry_ui_tests.rs"]
mod tests;
