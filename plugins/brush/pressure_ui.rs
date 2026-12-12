//! Edit gamma or a three-point pen response. The strip previews relative tip width
//! and opacity before dab spacing, Flow or layer blending.
use super::*;
use std::sync::Arc;

const STEPS: usize = 32;

fn gamma_at(plot: Rect, point: Pos2) -> f32 {
    // At either endpoint all curves coincide. Keep the inverse away from
    // both singularities even if the drag leaves the widget.
    let x = ((point.x - plot.left()) / plot.width()).clamp(0.05, 0.95);
    let y = ((plot.bottom() - point.y) / plot.height()).clamp(0.000001, 1.);
    ((y.ln() / x.ln()).clamp(0.25, 4.) * 100.).round() / 100.
}

fn curve(gamma: f32) -> [f32; STEPS + 1] {
    std::array::from_fn(|i| (i as f32 / STEPS as f32).powf(gamma))
}

fn response_at(value: f32, enabled: bool, floor: f32) -> f32 {
    if enabled {
        floor + (1. - floor) * value
    } else {
        1.
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Preview {
    plot: Rect,
    gamma: f32,
    points: Option<[u8; 3]>,
    size: bool,
    minimum_size: f32,
    opacity: bool,
    minimum_opacity: f32,
    brush_opacity: f32,
    color: Color32,
}

type PlotLine = [Pos2; STEPS + 1];

impl Preview {
    // Keep just one preview per context. The live pen marker is independent
    // so incoming pressure cannot rebuild the curve or the ribbon mesh.
    fn cached(self, ctx: &Context) -> (PlotLine, Arc<egui::Mesh>) {
        let id = Id::new("brush-pressure-preview");
        ctx.data_mut(|data| {
            if let Some((key, line, strip)) = data.get_temp::<(Self, PlotLine, Arc<egui::Mesh>)>(id)
            {
                if key == self {
                    return (line, strip);
                }
            }
            let (line, strip) = self.build();
            data.insert_temp(id, (self, line, strip.clone()));
            (line, strip)
        })
    }

    fn build(self) -> (PlotLine, Arc<egui::Mesh>) {
        let plot = self.plot;
        let samples = match self.points.and_then(|points| {
            micopi_plugin_api::PressureResponse::from_percent(points.map(u32::from))
        }) {
            Some(mapping) => std::array::from_fn(|i| mapping.sample(i as f32 / STEPS as f32)),
            None => curve(self.gamma),
        };
        let mut line = [Pos2::ZERO; STEPS + 1];
        let mut strip = egui::Mesh::default();
        strip.vertices.reserve(samples.len() * 4);
        strip.indices.reserve(STEPS * 18);
        let center = plot.bottom() + plot.height() * 0.2;
        for (i, &v) in samples.iter().enumerate() {
            let x = plot.left() + plot.width() * (i as f32 / STEPS as f32);
            line[i] = pos2(x, plot.bottom() - v * plot.height());
            let radius = response_at(v, self.size, self.minimum_size) * plot.height() * 0.1;
            let alpha = if i == 0 {
                0.
            } else {
                self.brush_opacity * response_at(v, self.opacity, self.minimum_opacity)
            };
            let ink = self.color.gamma_multiply(alpha);
            strip.colored_vertex(pos2(x, center - radius - 1.), Color32::TRANSPARENT);
            strip.colored_vertex(pos2(x, center - radius), ink);
            strip.colored_vertex(pos2(x, center + radius), ink);
            strip.colored_vertex(pos2(x, center + radius + 1.), Color32::TRANSPARENT);
            if i > 0 {
                for j in 0..3 {
                    let n = i as u32 * 4 + j;
                    strip.add_triangle(n - 4, n - 3, n);
                    strip.add_triangle(n - 3, n + 1, n);
                }
            }
        }
        (line, Arc::new(strip))
    }
}

// A drag only edits this small local draft. Never feed an intervening preset,
// document change or canceled drag back into the session on pointer release.
#[derive(Clone, Copy)]
struct CurveDraft {
    source: (u64, u64),
    points: [u8; 3],
    handle: usize,
}

impl CurveDraft {
    fn new(source: (u64, u64), points: [u8; 3], plot: Rect, pos: Pos2) -> Self {
        let handle = ((pos.x - plot.left()) * 4. / plot.width())
            .round()
            .clamp(1., 3.) as usize
            - 1;
        Self {
            source,
            points,
            handle,
        }
    }
    fn adjust(&mut self, plot: Rect, pos: Pos2) {
        let value = ((plot.bottom() - pos.y) * 100. / plot.height()).round() as u8;
        let [a, b, c] = self.points;
        let (lo, hi) = [(0, b), (a, c), (b, 100)][self.handle];
        self.points[self.handle] = value.clamp(lo, hi);
    }
}

fn edit_points(
    ui: &Ui,
    response: &Response,
    plot: Rect,
    source: (u64, u64),
    points: [u8; 3],
) -> Option<(CurveDraft, bool)> {
    let id = response.id.with("pressure-curve-drag");
    let (active, pressed, down, origin) = ui.input(|i| {
        (
            i.focused && !i.key_pressed(Key::Escape),
            i.pointer.button_pressed(PointerButton::Primary),
            i.pointer.primary_down(),
            i.pointer.press_origin(),
        )
    });
    let mut draft = ui.data_mut(|d| d.get_temp::<CurveDraft>(id));
    let released = response.clicked_by(PointerButton::Primary)
        || response.drag_stopped_by(PointerButton::Primary);
    if pressed {
        draft = if response.is_pointer_button_down_on()
            || response.clicked_by(PointerButton::Primary)
        {
            origin
                .or_else(|| response.interact_pointer_pos())
                .map(|pos| CurveDraft::new(source, points, plot, pos))
        } else {
            None
        };
    }
    if !active || (!down && !released) || draft.is_some_and(|d| d.source != source) {
        draft = None;
    }
    if let Some(mut current) = draft {
        if let Some(pos) = response.interact_pointer_pos() {
            current.adjust(plot, pos);
        }
        if !released {
            ui.data_mut(|d| d.insert_temp(id, current));
            return Some((current, false));
        }
        draft = Some(current);
    }
    ui.data_mut(|d| d.remove::<CurveDraft>(id));
    draft.map(|d| (d, true))
}

impl Editor {
    pub(in crate::desktop) fn choose_pressure_gamma(&mut self, gamma: f32) {
        if !self.backend_contact_active()
            && self.core(
                "brush.set",
                serde_json::json!({"pressure_gamma":gamma,"pressure_curve":[]}),
            )
        {
            self.workspace.dynamics.gamma = gamma;
        }
    }

    pub(super) fn pressure_curve_ui(&mut self, ui: &mut Ui) {
        let a = &self.settings.ui;
        let colors = theme::Colors::new(a);
        let editable = !self.backend_contact_active() && !self.command_sync_blocked();
        let mut gamma = self.workspace.dynamics.gamma;
        let initial = self.session.parameters.pressure_curve.points();
        let mut points = initial;
        let mut pending = None;
        let mut reset = false;
        ui.add_enabled_ui(editable, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(tr("Pressure Curve"));
                if points.is_some() {
                    return;
                }
                let remaining = ui.available_size_before_wrap().x;
                if remaining > 5. * a.control_height {
                    ui.spacing_mut().slider_width = remaining - 3. * a.control_height;
                    ui.add(
                        Slider::new(&mut gamma, 0.25..=4.)
                            .show_value(false)
                            .fixed_decimals(2),
                    );
                }
                ui.add(
                    DragValue::new(&mut gamma)
                        .range(0.25..=4.)
                        .speed(0.01)
                        .fixed_decimals(2),
                );
            });
            ui.horizontal_wrapped(|ui| {
                for (id, label, value) in PRESSURE_PRESETS {
                    let response =
                        ui.selectable_label(points.is_none() && gamma == value, tr(label));
                    #[cfg(test)]
                    ui.data_mut(|data| {
                        data.insert_temp(Id::new(("pressure-preset", id)), response.rect)
                    });
                    if response.clicked() {
                        self.actions.push(Action::UiCommand(id));
                    }
                }
                let toggle = ui.selectable_label(points.is_some(), tr("Custom"));
                #[cfg(test)]
                ui.data_mut(|d| d.insert_temp(Id::new("pressure-custom"), toggle.rect));
                if toggle.clicked() {
                    if points.is_some() {
                        pending = Some(("brush.pressure.gamma", serde_json::json!({})));
                    } else {
                        let seed = crate::application::PressureCurve::gamma_points(gamma);
                        pending = Some(("brush.set", serde_json::json!({"pressure_curve":seed})));
                    }
                }
            });
        });

        let pad = a.item_spacing.max(4.);
        let height = a.control_height * if points.is_some() { 6. } else { 4. } + 2. * pad;
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
        let inner = rect.shrink(pad);
        if !inner.is_positive() {
            return;
        }
        let plot = Rect::from_min_max(
            inner.min,
            pos2(inner.right(), inner.bottom() - a.control_height),
        );
        let response = ui.interact(
            plot.expand(pad.min(5.)),
            ui.id().with("pressure-plot"),
            if editable {
                Sense::click_and_drag()
            } else {
                Sense::hover()
            },
        );
        #[cfg(test)]
        ui.data_mut(|data| data.insert_temp(Id::new("pressure-plot"), plot));
        let mut selected = None;
        if editable {
            if response.double_clicked() {
                reset = true;
                gamma = 1.;
                points = None;
            } else if let Some(knots) = points {
                let source = (self.session.doc.identity, self.session.revision);
                if let Some((draft, released)) = edit_points(ui, &response, plot, source, knots) {
                    points = Some(draft.points);
                    selected = Some(draft.handle);
                    if released && points != initial {
                        pending = Some((
                            "brush.set",
                            serde_json::json!({"pressure_curve":draft.points}),
                        ));
                    }
                }
            } else if response.clicked() || response.dragged_by(PointerButton::Primary) {
                if let Some(p) = response.interact_pointer_pos() {
                    gamma = gamma_at(plot, p);
                }
            }
        }
        if !editable || points.is_none() {
            ui.data_mut(|d| d.remove::<CurveDraft>(response.id.with("pressure-curve-drag")));
        }
        if ui.is_rect_visible(rect) {
            let focus = if let Some(i) = selected {
                (i + 1) as f32 / 4.
            } else if self.pen_active {
                self.pressure.clamp(0., 1.)
            } else {
                response
                    .hover_pos()
                    .map_or(0.5, |p| ((p.x - plot.left()) / plot.width()).clamp(0., 1.))
            };
            if editable {
                response
                    .on_hover_cursor(CursorIcon::Crosshair)
                    .on_hover_text(tr(if points.is_some() {
                        "Drag a point up or down. Double-click for linear response."
                    } else {
                        "Drag the curve to adjust pressure. Double-click for linear response."
                    }));
            }
            let painter = ui.painter_at(rect);
            painter.rect_filled(rect, a.corner_radius, colors.raised);
            for t in [0.25, 0.5, 0.75] {
                let x = plot.left() + t * plot.width();
                let y = plot.bottom() - t * plot.height();
                painter.line_segment(
                    [pos2(x, plot.top()), pos2(x, plot.bottom())],
                    Stroke::new(1., colors.border),
                );
                painter.line_segment(
                    [pos2(plot.left(), y), pos2(plot.right(), y)],
                    Stroke::new(1., colors.border),
                );
            }
            painter.line_segment(
                [plot.left_bottom(), plot.right_top()],
                Stroke::new(1., colors.muted),
            );
            let dynamics = self.workspace.dynamics;
            let (line, strip) = Preview {
                plot,
                gamma,
                points,
                size: dynamics.size,
                minimum_size: dynamics.minimum,
                opacity: dynamics.opacity,
                minimum_opacity: self.session.parameters.minimum_opacity,
                brush_opacity: self.opacity,
                color: colors.text,
            }
            .cached(ui.ctx());
            painter.add(Shape::mesh(strip));
            painter.add(Shape::line(line.to_vec(), Stroke::new(2., colors.accent)));
            let x = plot.left() + focus * plot.width();
            let step = focus * STEPS as f32;
            let i = (step as usize).min(STEPS - 1);
            let y = egui::lerp(line[i].y..=line[i + 1].y, step - i as f32);
            painter.line_segment(
                [pos2(x, y), pos2(x, inner.bottom())],
                Stroke::new(1., colors.accent),
            );
            if points.is_some() {
                for i in 0..3 {
                    let pos = line[(i + 1) * STEPS / 4];
                    let radius = if selected == Some(i) {
                        pad.min(5.)
                    } else {
                        pad.min(5.) * 0.85
                    };
                    painter.circle_filled(pos, radius, colors.accent);
                    painter.circle_filled(pos, radius * 0.55, colors.accent_text);
                }
            }
            if points.is_none() || (selected.is_none() && self.pen_active) {
                painter.circle_filled(pos2(x, y), pad.min(5.), colors.accent);
                painter.circle_filled(pos2(x, y), pad.min(5.) * 0.5, colors.accent_text);
            }
        }
        if let Some(knots) = points {
            ui.horizontal_wrapped(|ui| {
                for (i, output) in knots.into_iter().enumerate() {
                    ui.weak(format!("{}% → {}%", (i + 1) * 25, output));
                }
            });
            ui.add_enabled_ui(editable, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (title, action) in [
                        ("Tapered ink", "brush.pressure.taper"),
                        ("Light hand", "brush.pressure.light"),
                    ] {
                        let button = ui.button(tr(title));
                        #[cfg(test)]
                        ui.data_mut(|d| d.insert_temp(Id::new(action), button.rect));
                        if button.clicked() {
                            pending = Some((action, serde_json::json!({})));
                        }
                    }
                });
            });
        }
        if reset {
            self.choose_pressure_gamma(1.);
        } else {
            self.workspace.dynamics.gamma = gamma;
            if let Some((action, args)) = pending {
                self.core(action, args);
            }
        }
    }
}

#[cfg(test)]
#[path = "pressure_ui_tests.rs"]
mod tests;
