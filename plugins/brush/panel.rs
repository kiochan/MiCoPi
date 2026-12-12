//! Feature-owned presentation adapter; document changes use shared actions.
use super::panels::{parameter, section};
use super::*;
#[path = "pattern_ui.rs"]
mod pattern_ui;
#[path = "presets.rs"]
mod presets;
#[path = "pressure_ui.rs"]
mod pressure_ui;
#[path = "stroke_cards.rs"]
mod stroke_cards;
pub(super) const PRESSURE_PRESETS: [(u32, &str, f32); 3] = [
    (72, "Light touch", 0.65),
    (73, "Linear", 1.),
    (74, "Firm touch", 1.7),
];
#[path = "symmetry_ui.rs"]
mod symmetry_ui;
#[path = "tip_geometry.rs"]
pub(crate) mod tip_geometry;
#[path = "tip_outline.rs"]
pub(crate) mod tip_outline;
#[path = "tool_recall.rs"]
mod tool_recall;
pub(super) use tool_recall::ToolRecall;
#[path = "variation_ui.rs"]
mod variation_ui;
pub(super) const OPACITY_MODES: [crate::application::OpacityMode; 2] = [
    crate::application::OpacityMode::Dab,
    crate::application::OpacityMode::Stroke,
];
pub(super) fn opacity_mode_title(mode: crate::application::OpacityMode) -> &'static str {
    match mode {
        crate::application::OpacityMode::Dab => "Build Up",
        crate::application::OpacityMode::Stroke => "Per Stroke",
    }
}
impl Editor {
    fn brush_tip_ui(&mut self, ui: &mut Ui) {
        use crate::application::TipShape;
        let enabled = self.area_mode == 0 && matches!(self.tool, Tool::Brush | Tool::Eraser);
        ui.add_enabled_ui(enabled, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(tr("Tip Shape"));
                let mut shape = self.session.parameters.tip_shape;
                for (choice, title) in [(TipShape::Round, "Round"), (TipShape::Square, "Square")] {
                    let response = ui.selectable_value(&mut shape, choice, tr(title));
                    #[cfg(test)]
                    ui.data_mut(|data| {
                        data.insert_temp(
                            Id::new(("brush-tip-shape", title)),
                            (response.rect, response.enabled()),
                        )
                    });
                    if response.clicked() {
                        self.core("brush.set", serde_json::json!({"tip_shape":choice}));
                    }
                }
            });
            self.brush_pattern_ui(ui);
            let mut roundness = self.session.parameters.tip_roundness;
            let response = ui
                .scope(|ui| parameter(ui, "Roundness", &mut roundness, 0.25..=1., "%", true, false))
                .response;
            #[cfg(test)]
            ui.data_mut(|data| {
                data.insert_temp(
                    Id::new("brush-tip-roundness-control"),
                    (response.rect, response.enabled()),
                )
            });
            response.on_hover_text(tr(
                "Width of the tip's short side compared with its long side.",
            ));
            if roundness != self.session.parameters.tip_roundness {
                self.core("brush.set", serde_json::json!({"tip_roundness":roundness}));
            }
            let mut angle = self.session.parameters.tip_angle;
            let response = ui
                .scope(|ui| parameter(ui, "Angle", &mut angle, -180.0..=180., "°", false, false))
                .response;
            #[cfg(test)]
            ui.data_mut(|data| {
                data.insert_temp(
                    Id::new("brush-tip-angle-control"),
                    (response.rect, response.enabled()),
                )
            });
            response.on_hover_text(tr(
                "Rotate the tip clockwise on the canvas. Its angle stays fixed as you draw.",
            ));
            if angle != self.session.parameters.tip_angle {
                self.core("brush.set", serde_json::json!({"tip_angle":angle}));
            }
        })
        .response
        .on_disabled_hover_text(tr("Tip shape applies to Brush and Eraser."));
    }
    pub(super) fn brush_ui(&mut self, ui: &mut Ui) {
        self.area_ui(ui);
        let a = self.settings.ui.clone();
        let presets: Vec<_> = self
            .session
            .registry
            .tools
            .values()
            .filter(|t| t.preset)
            .collect();
        let idle = stroke_cards::idle(self, ui);
        let mut pick = None;
        let columns = if ui.available_width() >= (a.font_size * 3. + 8.) * 3. + a.item_spacing * 2.
        {
            3
        } else {
            2
        };
        let width = ((ui.available_width() - a.item_spacing * (columns - 1) as f32)
            / columns as f32)
            .max(40.);
        for row in presets.chunks(columns) {
            ui.horizontal(|ui| {
                for &tool in row {
                    let name = tool.title.strip_suffix(" Preset").unwrap_or(&tool.title);
                    let radius = tool.parameters["radius"].as_f64().unwrap_or(6.) as f32;
                    let (r, response) = ui.allocate_exact_size(
                        vec2(width, a.control_height * 2. + a.item_spacing),
                        Sense::click(),
                    );
                    if !ui.is_rect_visible(r) {
                        continue;
                    }
                    let colors = theme::Colors::new(&a);
                    let selected = self.session.selected_tool == tool.id;
                    ui.painter().rect_filled(
                        r,
                        a.corner_radius,
                        if selected {
                            colors.panel.lerp_to_gamma(colors.accent, 0.18)
                        } else if response.hovered() {
                            colors.border
                        } else {
                            colors.raised
                        },
                    );
                    let color = if selected { colors.accent } else { colors.text };
                    let inset = a.item_spacing + 2.;
                    let mark = Rect::from_center_size(
                        pos2(r.center().x, r.top() + a.control_height * 0.62),
                        vec2((r.width() - 2. * inset).max(1.), a.control_height * 1.12),
                    );
                    if !stroke_cards::paint(self, ui, Some(tool), mark, color, idle) {
                        // Keep the analytic fallback for providers without the optional callback.
                        let mut preview = egui::Mesh::default();
                        let span = (r.width() - inset * 2.).max(1.);
                        let amplitude = a.control_height * 0.12;
                        for n in 0..=24 {
                            let t = n as f32 / 24.;
                            let angle = t * std::f32::consts::TAU;
                            let center = pos2(
                                r.left() + inset + span * t,
                                r.top() + a.control_height * 0.62 + angle.sin() * amplitude,
                            );
                            let normal =
                                vec2(-angle.cos() * amplitude * std::f32::consts::TAU, span)
                                    .normalized();
                            let half = ((radius * 0.22).clamp(0.7, 5.)
                                * (t * std::f32::consts::PI).sin().max(0.).sqrt())
                            .max(0.25);
                            // A one-point transparent fringe provides antialiasing for
                            // thin pen previews as well as broad brush silhouettes.
                            preview.colored_vertex(
                                center + normal * (half + 1.),
                                Color32::TRANSPARENT,
                            );
                            preview.colored_vertex(center + normal * half, color);
                            preview.colored_vertex(center - normal * half, color);
                            preview.colored_vertex(
                                center - normal * (half + 1.),
                                Color32::TRANSPARENT,
                            );
                            if n > 0 {
                                let i = n * 4;
                                for strip in 0..3 {
                                    preview.add_triangle(i - 4 + strip, i - 3 + strip, i + strip);
                                    preview.add_triangle(i - 3 + strip, i + strip + 1, i + strip);
                                }
                            }
                        }
                        ui.painter().add(Shape::mesh(preview));
                    }
                    let title = WidgetText::from(
                        RichText::new(crate::i18n::translated_for(
                            self.session.registry.contribution_owner("tools", &tool.id),
                            name,
                        ))
                        .size(a.small_font_size)
                        .color(colors.muted),
                    )
                    .into_galley(
                        ui,
                        Some(TextWrapMode::Truncate),
                        (r.width() - 4.).max(0.),
                        TextStyle::Small,
                    );
                    ui.painter().with_clip_rect(r.shrink(2.)).galley(
                        pos2(
                            r.center().x - title.size().x * 0.5,
                            r.bottom() - a.item_spacing - title.size().y,
                        ),
                        title,
                        colors.muted,
                    );
                    let response = response.on_hover_text(tr_for(
                        self.session.registry.contribution_owner("tools", &tool.id),
                        &tool.title,
                    ));
                    if response.clicked() {
                        pick = Some(tool.id.clone());
                    }
                }
            });
        }
        if let Some(id) = pick {
            self.select_tool(&id);
        }
        self.user_brush_presets_ui(ui);
        section(ui, "Brush Tip", a.section_spacing);
        stroke_cards::current(self, ui);
        let mut diameter = self.radius * 2.;
        let size_control = ui
            .scope(|ui| parameter(ui, "Size", &mut diameter, 1.0..=400., " px", false, true))
            .response;
        if self.area_mode == 0 && matches!(self.tool, Tool::Brush | Tool::Eraser) {
            size_control.on_hover_ui(|ui| self.brush_adjust_hint(ui));
        }
        self.radius = diameter / 2.;
        self.brush_tip_ui(ui);
        self.brush_symmetry_ui(ui);
        parameter(ui, "Opacity", &mut self.opacity, 0.0..=1., "%", true, false);
        ui.add_enabled_ui(self.area_mode == 0 && matches!(self.tool, Tool::Brush | Tool::Eraser), |ui| {
        let mut flow = self.session.parameters.flow;
        let flow_response = ui.scope(|ui| parameter(ui, "Flow", &mut flow, 0.0..=1., "%", true, false)).response;
        #[cfg(test)]
        ui.data_mut(|data| data.insert_temp(Id::new("brush-flow-control"), flow_response.rect));
        flow_response.on_hover_text(tr("How quickly paint builds up as you draw."));
        if flow != self.session.parameters.flow {
            self.core("brush.set", serde_json::json!({"flow":flow}));
        }
        let mut limited = self.session.parameters.opacity_mode == crate::application::OpacityMode::Stroke;
        let response = ui.scope(|ui| {
            ui.style_mut().wrap_mode = Some(TextWrapMode::Wrap);
            ui.add(Checkbox::new(&mut limited, tr("Limit opacity per stroke")))
        }).inner;
        #[cfg(test)]
        ui.data_mut(|data| data.insert_temp(Id::new("brush-stroke-opacity-control"), response.rect));
        if response.changed() {
            self.core("brush.set", serde_json::json!({"opacity_mode":if limited {"stroke"} else {"dab"}}));
        }
        ui.add(Label::new(tr(if self.session.parameters.opacity_mode == crate::application::OpacityMode::Stroke {
            "Keep each stroke within Opacity; lift the pen to build another coat."
        } else {
            "Paint builds up as you pass over the same area."
        }).weak()).wrap());
        }).response.on_disabled_hover_text(tr("Flow and stroke opacity apply to Brush and Eraser."));
        parameter(
            ui,
            "Hardness",
            &mut self.hardness,
            0.0..=1.,
            "%",
            true,
            false,
        );
        section(ui, "Stroke", a.section_spacing);
        let mut spacing = self.session.parameters.spacing;
        parameter(ui, "Dab Spacing", &mut spacing, 0.01..=2., "%", true, false);
        if spacing != self.session.parameters.spacing {
            self.core(
                "brush.set",
                serde_json::json!({"spacing":crate::application::spacing_json(spacing)}),
            );
        }
        self.brush_variation_ui(ui);
        ui.collapsing(tr("Pressure Dynamics"), |ui| {
            ui.checkbox(&mut self.workspace.dynamics.size, tr("Pressure Size"));
            ui.checkbox(&mut self.workspace.dynamics.opacity, tr("Pressure Opacity"));
            let mut minimum = self.session.parameters.minimum_opacity;
            parameter(
                ui,
                "Minimum Opacity",
                &mut minimum,
                0.0..=1.,
                "%",
                true,
                false,
            );
            if minimum != self.session.parameters.minimum_opacity {
                self.core("brush.set", serde_json::json!({"minimum_opacity":minimum}));
            }
            parameter(
                ui,
                "Minimum Size",
                &mut self.workspace.dynamics.minimum,
                0.0..=1.,
                "%",
                true,
                false,
            );
            self.pressure_curve_ui(ui);
        });
        parameter(
            ui,
            "Stabilizer",
            &mut self.workspace.stabilizer,
            0.0..=1.,
            "%",
            true,
            false,
        );
        self.adaptive_stabilizer_ui(ui);
        if ui.button(tr("Pen and Stabilizer Settings…")).clicked() {
            self.core(
                "ui.dispatch",
                serde_json::json!({"id":"settings.search","value":"painting"}),
            );
        }
        section(ui, "Quick Sizes", a.section_spacing);
        ui.horizontal_wrapped(|ui| {
            for n in [1., 2., 3., 5., 8., 12., 20., 35., 60., 100.] {
                if ui
                    .add_sized(
                        [32., a.control_height],
                        Button::new(tr(format!("{n:.0}")))
                            .selected((self.radius * 2. - n).abs() < 0.1),
                    )
                    .clicked()
                {
                    self.radius = n / 2.;
                }
            }
        });
    }
}

#[cfg(test)]
#[path = "opacity_ui_tests.rs"]
mod opacity_ui_tests;

#[cfg(test)]
#[path = "tip_ui_tests.rs"]
mod tip_ui_tests;
