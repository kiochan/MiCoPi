//! Contact-safe access to reproducible brush variation and pen response.
use super::*;
use crate::application::BrushVariation;
use serde_json::json;

impl Editor {
    fn dynamics_available(&self) -> bool {
        self.area_mode == 0
            && matches!(self.tool, Tool::Brush | Tool::Eraser)
            && !self.backend_contact_active()
            && crate::plugins::brush_tip::provider(&self.session)
                .is_ok_and(|p| p.supports_dynamics())
    }

    pub(super) fn adaptive_stabilizer_ui(&mut self, ui: &mut Ui) {
        let mut active = self.session.parameters.adaptive_stabilizer;
        let response = ui
            .add_enabled(
                self.dynamics_available(),
                Checkbox::new(&mut active, tr("Adaptive Stabilizer")),
            )
            .on_hover_text(tr("Follow fast strokes closely and smooth slow lines."));
        #[cfg(test)]
        ui.data_mut(|d| {
            d.insert_temp(
                Id::new("brush-adaptive"),
                (response.rect, response.enabled()),
            )
        });
        if response.changed() {
            self.core(
                if active {
                    "brush.stabilizer.adaptive"
                } else {
                    "brush.stabilizer.classic"
                },
                json!({}),
            );
        }
    }

    pub(super) fn brush_variation_ui(&mut self, ui: &mut Ui) {
        ui.add_enabled_ui(self.dynamics_available(), |ui| {
            let section = ui.collapsing(tr("Brush Variation"), |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (id, title) in [
                        ("brush.variation.off", "Off"),
                        ("brush.variation.soft", "Natural"),
                        ("brush.variation.scatter", "Scatter"),
                    ] {
                        let response = ui.button(tr(title));
                        #[cfg(test)]
                        ui.data_mut(|d| {
                            d.insert_temp(Id::new(id), (response.rect, response.enabled()))
                        });
                        if response.clicked() {
                            self.core(id, json!({}));
                        }
                    }
                });
                let mut next = self.session.parameters.variation;
                variations(ui, &mut next, self.tool == Tool::Brush);
                if next != self.session.parameters.variation {
                    self.core("brush.set", json!({"variation":next}));
                }
            });
            #[cfg(test)]
            ui.data_mut(|d| {
                d.insert_temp(
                    Id::new("brush-variation"),
                    (
                        section.header_response.rect,
                        section.header_response.enabled(),
                    ),
                )
            });
            let _ = section;
        });
    }
}
fn variations(ui: &mut Ui, variation: &mut BrushVariation, brush: bool) {
    for (field, title, high, suffix, percent, hint) in [
        (
            &mut variation.size,
            "Size Jitter",
            1.,
            "%",
            true,
            "Vary each stamp below its pressure-adjusted size.",
        ),
        (
            &mut variation.opacity,
            "Opacity Jitter",
            1.,
            "%",
            true,
            "Reduce individual stamp opacity by a varying amount.",
        ),
        (
            &mut variation.angle,
            "Angle Jitter",
            180.,
            "°",
            false,
            "Rotate the tip in either direction by up to this many degrees.",
        ),
        (
            &mut variation.scatter,
            "Scatter",
            2.,
            "%",
            true,
            "Spread stamps around the stroke by up to two brush radii.",
        ),
    ] {
        ui.scope(|ui| parameter(ui, title, field, 0. ..=high, suffix, percent, false))
            .response
            .on_hover_text(tr(hint));
    }
    ui.add_enabled_ui(brush, |ui| {
        parameter(
            ui,
            "Color Jitter",
            &mut variation.color,
            0. ..=1.,
            "%",
            true,
            false,
        );
    })
    .response
    .on_hover_text(tr(
        "Mix in the background swatch. Stroke opacity uses one tint per stroke.",
    ));
    ui.horizontal_wrapped(|ui| {
        ui.label(tr("Variation Seed"));
        ui.add(DragValue::new(&mut variation.seed).speed(1.));
        if ui.small_button(tr("Next Pattern")).clicked() {
            variation.seed = variation.seed.wrapping_add(1);
        }
    })
    .response
    .on_hover_text(tr(
        "Repeat a pattern with the same seed, starting point and stroke.",
    ));
    if variation.scatter > 0. {
        ui.add(Label::new(tr("Increase Dab Spacing to separate scattered marks.").weak()).wrap());
    }
}
