//! Icon-only Tools strip and a separate Tool Options bar. All controls dispatch
//! registered actions; order and visibility come from `ui.tool_order` and
//! `ui.hidden_tools`.
use super::*;
use std::sync::Arc;
#[path = "sampling.rs"]
mod sampling;
#[cfg(test)]
#[path = "tool_options_tests.rs"]
mod tool_options_tests;

fn percent_drag(ui: &mut Ui, title: &str, value: &mut f32) -> bool {
    ui.weak(tr(title));
    let mut percent = *value * 100.;
    let response = ui.add(DragValue::new(&mut percent).range(0. ..=100.).suffix("%"));
    #[cfg(test)]
    ui.data_mut(|d| d.insert_temp(Id::new(("tool-options", title)), response.rect));
    if response.changed() {
        *value = percent / 100.;
        true
    } else {
        false
    }
}

/// One entry in the Tools strip: a registered tool or an area mode.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ToolbarItem {
    pub id: String,
    pub title: String,
    pub icon: char,
    /// Plugin whose locale scope translates the title; `None` for built-in modes.
    pub owner: Option<String>,
}
/// Stable until command registration or a change to the user's tool order.
/// Titles remain untranslated so hot reload and language changes apply at once.
pub(super) struct Catalog {
    order: Vec<String>,
    items: Arc<[ToolbarItem]>,
}

const FILL: &str = "fill";
const GRADIENT: &str = "gradient";
fn selection_mode(id: &str) -> Option<u8> {
    match id {
        "selection_rectangle" => Some(3),
        "selection_ellipse" => Some(4),
        "selection_lasso" => Some(5),
        "selection_polygon" => Some(6),
        "selection_wand" => Some(7),
        "move" => Some(8),
        _ => None,
    }
}

fn selection_icon(painter: &Painter, r: Rect, mode: u8, color: Color32) {
    let stroke = Stroke::new(1.5, color);
    match mode {
        8 => {
            let c = r.center();
            painter.line_segment([pos2(r.left(), c.y), pos2(r.right(), c.y)], stroke);
            painter.line_segment([pos2(c.x, r.top()), pos2(c.x, r.bottom())], stroke);
            for (tip, d) in [
                (pos2(r.left(), c.y), vec2(3., 0.)),
                (pos2(r.right(), c.y), vec2(-3., 0.)),
                (pos2(c.x, r.top()), vec2(0., 3.)),
                (pos2(c.x, r.bottom()), vec2(0., -3.)),
            ] {
                let n = vec2(-d.y, d.x) * 0.7;
                painter.line_segment([tip + d + n, tip], stroke);
                painter.line_segment([tip + d - n, tip], stroke);
            }
        }
        3 => {
            painter.rect_stroke(r, 0., stroke, StrokeKind::Inside);
        }
        7 => {
            let c = r.min + r.size() * vec2(0.75, 0.25);
            painter.line_segment([r.left_bottom(), c], stroke);
            for d in [vec2(0., 3.), vec2(3., 0.)] {
                painter.line_segment([c - d, c + d], stroke);
            }
        }
        4 => {
            painter.circle_stroke(r.center(), r.width().min(r.height()) * 0.5, stroke);
        }
        _ => {
            let points: &[[f32; 2]] = if mode == 5 {
                &[
                    [0., 0.5],
                    [0.15, 0.1],
                    [0.7, 0.],
                    [1., 0.4],
                    [0.7, 0.8],
                    [0.2, 0.85],
                    [0.15, 0.6],
                    [0.5, 0.55],
                    [0.4, 1.],
                ]
            } else {
                &[
                    [0., 0.],
                    [1., 0.2],
                    [0.8, 0.85],
                    [0.15, 0.7],
                    [0., 0.],
                    [0.4, 1.],
                ]
            };
            painter.add(egui::epaint::PathShape::line(
                points
                    .iter()
                    .map(|q| r.min + vec2(q[0] * r.width(), q[1] * r.height()))
                    .collect(),
                stroke,
            ));
        }
    }
}

impl Editor {
    /// Every available Tools-strip entry in its default order, ignoring settings.
    pub(crate) fn toolbar_catalog(&self) -> Vec<ToolbarItem> {
        let rank = |kind: Tool| match kind {
            Tool::Brush => 0,
            Tool::Eraser => 1,
            Tool::Picker => 9,
            Tool::Hand => 10,
            Tool::Zoom => 11,
        };
        // Registry tools are already keyed by ID. The stable rank sort below
        // preserves that order without cloning editable tool parameters.
        let mut items: Vec<(u8, ToolbarItem)> = self
            .session
            .registry
            .tools
            .values()
            .filter(|t| !t.preset)
            .map(|t| {
                (
                    rank(t.kind),
                    ToolbarItem {
                        icon: theme::action_icon(match t.kind {
                            Tool::Brush => 10,
                            Tool::Eraser => 11,
                            Tool::Picker => 12,
                            Tool::Hand => 13,
                            Tool::Zoom => 14,
                        }),
                        owner: self
                            .session
                            .registry
                            .contribution_owner("tools", &t.id)
                            .map(str::to_owned),
                        id: t.id.clone(),
                        title: t.title.clone(),
                    },
                )
            })
            .collect();
        for (rank, id, action, title, icon) in [
            (0, "move", "canvas.move", "Move Tool", '\u{e3c2}'),
            (7, FILL, "layer.fill", "Flood Fill", '\u{e23a}'),
            (8, GRADIENT, "layer.gradient", "Gradient", '\u{e3e9}'),
            (
                2,
                "selection_rectangle",
                "selection.shape",
                "Rectangular Marquee",
                '\u{e3c2}',
            ),
            (
                3,
                "selection_ellipse",
                "selection.shape",
                "Elliptical Marquee",
                '\u{e3c2}',
            ),
            (
                6,
                "selection_wand",
                "selection.wand",
                "Magic Wand",
                '\u{e3c2}',
            ),
            (4, "selection_lasso", "selection.shape", "Lasso", '\u{e3c2}'),
            (
                5,
                "selection_polygon",
                "selection.shape",
                "Polygonal Lasso",
                '\u{e3c2}',
            ),
        ] {
            if self.session.registry.actions.contains_key(action) {
                items.push((
                    rank,
                    ToolbarItem {
                        id: id.into(),
                        title: title.into(),
                        icon,
                        owner: None,
                    },
                ));
            }
        }
        items.sort_by_key(|(rank, _)| *rank);
        items.into_iter().map(|(_, item)| item).collect()
    }
    /// The catalog arranged by `ui.tool_order`; hidden entries are kept so the
    /// settings editor can list them.
    pub(crate) fn toolbar_ordered(&self) -> Vec<ToolbarItem> {
        let mut rest = self.toolbar_catalog();
        let mut ordered = vec![];
        for id in &self.settings.ui.tool_order {
            if let Some(index) = rest.iter().position(|item| &item.id == id) {
                ordered.push(rest.remove(index));
            }
        }
        ordered.extend(rest);
        ordered
    }
    fn frame_toolbar(&mut self) -> Arc<[ToolbarItem]> {
        if let Some(catalog) = &self.toolbar {
            if catalog.order == self.settings.ui.tool_order {
                return Arc::clone(&catalog.items);
            }
        }
        let items: Arc<[ToolbarItem]> = self.toolbar_ordered().into();
        self.toolbar = Some(Catalog {
            order: self.settings.ui.tool_order.clone(),
            items: Arc::clone(&items),
        });
        items
    }

    fn toolbar_tool_id(&self) -> &str {
        let id = self.session.selected_tool.as_str();
        if let Some(tool) = self.session.registry.tools.get(id).filter(|t| t.preset) {
            match tool.kind {
                Tool::Brush => return "brush",
                Tool::Eraser => return "eraser",
                _ => {}
            }
        }
        id
    }

    fn tool_options_title(&self, item: &ToolbarItem) -> RichText {
        let id = self.session.selected_tool.as_str();
        if self.area_mode == 0 && item.id != id {
            let registry = &self.session.registry;
            if let Some(preset) = registry.tools.get(id).filter(|t| t.preset) {
                let name = preset
                    .title
                    .strip_suffix(" Preset")
                    .unwrap_or(&preset.title);
                return tr_for(registry.contribution_owner("tools", id), name);
            }
        }
        tr_for(item.owner.as_deref(), item.title.as_str())
    }

    fn toolbar_selected(&self, id: &str) -> bool {
        if let Some(mode) = selection_mode(id) {
            return self.area_mode == mode;
        }
        match id {
            FILL => self.area_mode == 1,
            GRADIENT => self.area_mode == 2,
            _ => self.area_mode == 0 && self.toolbar_tool_id() == id,
        }
    }
    fn toolbar_activate(&mut self, id: &str) {
        if selection_mode(id).is_some() {
            self.core(&format!("toolbox.mode.{id}"), serde_json::json!({}));
            return;
        }
        match id {
            FILL => {
                self.core("toolbox.mode.fill", serde_json::json!({}));
            }
            GRADIENT => {
                self.core("toolbox.mode.gradient", serde_json::json!({}));
            }
            _ => self.select_tool(id),
        }
    }
    pub(super) fn toolbox_ui(&mut self, ui: &mut Ui) {
        let items = self.frame_toolbar();
        let size = self.settings.ui.control_height + 2.;
        let horizontal = ui.available_width() >= ui.available_height();
        let buttons = |ui: &mut Ui, editor: &mut Editor| {
            ui.spacing_mut().item_spacing = Vec2::splat(editor.settings.ui.item_spacing);
            for item in items.iter() {
                let a = &editor.settings.ui;
                if a.hidden_tools.contains(&item.id) {
                    continue;
                }
                let selected = editor.toolbar_selected(&item.id);
                let selection = selection_mode(&item.id);
                let response = ui
                    .add_sized(
                        [size, size],
                        Button::new(if selection.is_some() {
                            RichText::new("")
                        } else {
                            tr(theme::icon(item.icon, a.icon_size))
                        })
                        .frame_when_inactive(selected)
                        .corner_radius(a.corner_radius)
                        .selected(selected),
                    )
                    .on_hover_ui(|ui| {
                        ui.label(tr_for(item.owner.as_deref(), &item.title));
                        let (id, gesture) = match item.id.as_str() {
                            "brush" => (10, ""),
                            "eraser" => (11, "hold.erase"),
                            "picker" => (12, "hold.pick"),
                            "hand" => (13, "hold.pan"),
                            "zoom" => (14, "hold.zoom"),
                            _ => return,
                        };
                        let shortcuts = editor.label(id);
                        if !shortcuts.is_empty() {
                            theme::keycaps(ui, &shortcuts);
                        }
                        if let Some((index, command)) = crate::ui::keymap::COMMANDS
                            .iter()
                            .enumerate()
                            .find(|(_, c)| c.id == gesture)
                        {
                            let hold = editor.settings.keys.label(index);
                            if !hold.is_empty() {
                                ui.label(tr(command.title));
                                theme::keycaps(ui, &hold);
                            }
                        }
                    });
                if let Some(mode) = selection {
                    let inset = (a.item_spacing * 0.5).clamp(2., 6.);
                    let r = Rect::from_center_size(
                        response.rect.center(),
                        Vec2::splat(a.icon_size.min((size - inset * 2.).max(1.))),
                    );
                    selection_icon(ui.painter(), r, mode, ui.visuals().text_color());
                }
                if response.clicked() {
                    editor.toolbar_activate(&item.id);
                }
            }
        };
        // Scroll only along the strip so the cross axis stays bounded for centring.
        let hidden = egui::scroll_area::ScrollBarVisibility::AlwaysHidden;
        if horizontal {
            ScrollArea::horizontal()
                .auto_shrink([false, false])
                .scroll_bar_visibility(hidden)
                .show(ui, |ui| ui.horizontal_centered(|ui| buttons(ui, self)));
        } else {
            ScrollArea::vertical()
                .auto_shrink([false, false])
                .scroll_bar_visibility(hidden)
                .show(ui, |ui| ui.vertical_centered(|ui| buttons(ui, self)));
        }
    }
    /// Options for the active tool: its identity, then size, opacity and stabilizer.
    pub(super) fn tool_options_ui(&mut self, ui: &mut Ui) {
        let items = self.frame_toolbar();
        let c = theme::Colors::new(&self.settings.ui);
        let active = items.iter().find(|item| self.toolbar_selected(&item.id));
        let body = |ui: &mut Ui, editor: &mut Editor| {
            let a = &editor.settings.ui;
            let icon_size = a.icon_size;
            let control_height = a.control_height;
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            ui.spacing_mut().item_spacing.x = a.item_spacing * 1.5;
            if let Some(item) = active {
                if let Some(mode) = selection_mode(&item.id) {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(a.icon_size), Sense::hover());
                    selection_icon(ui.painter(), r, mode, c.accent_text);
                } else {
                    ui.label(tr(theme::icon(item.icon, a.icon_size).color(c.accent_text)));
                }
                ui.label(
                    editor
                        .tool_options_title(item)
                        .font(theme::strong(ui.ctx(), a.font_size)),
                );
                ui.separator();
            }
            if editor.area_mode == 8 {
                editor.movement_options_ui(ui);
                return;
            }
            if editor.area_mode == 1 {
                editor.fill_controls(ui, true);
                if percent_drag(ui, "Opacity", &mut editor.opacity) {
                    editor.push_gui_parameters();
                }
                return;
            }
            if editor.area_mode >= 3 {
                for (mode, title) in [
                    ("replace", "New Selection"),
                    ("add", "Add to Selection"),
                    ("subtract", "Subtract from Selection"),
                    ("intersect", "Intersect Selection"),
                ] {
                    let selected = editor.selection_combine == mode;
                    let response = ui
                        .add_sized(
                            Vec2::splat(control_height),
                            Button::new("").selected(selected),
                        )
                        .on_hover_text(tr(title));
                    response.widget_info(|| {
                        egui::WidgetInfo::selected(
                            egui::WidgetType::SelectableLabel,
                            true,
                            selected,
                            crate::i18n::text(title),
                        )
                    });
                    let r = response.rect.shrink(6.);
                    let color = if selected {
                        c.accent_text
                    } else {
                        ui.visuals().text_color()
                    };
                    let stroke = Stroke::new(1., color);
                    if mode == "replace" {
                        ui.painter().rect_stroke(r, 0., stroke, StrokeKind::Inside);
                    } else {
                        let first = Rect::from_min_size(r.min, r.size() * 0.7);
                        let second = Rect::from_min_max(r.max - r.size() * 0.7, r.max);
                        ui.painter()
                            .rect_stroke(first, 0., stroke, StrokeKind::Inside);
                        ui.painter()
                            .rect_stroke(second, 0., stroke, StrokeKind::Inside);
                        if mode == "intersect" {
                            ui.painter().rect_filled(first.intersect(second), 0., color);
                        } else {
                            let center = second.right_top();
                            ui.painter().line_segment(
                                [center - vec2(2., 0.), center + vec2(2., 0.)],
                                stroke,
                            );
                            if mode == "add" {
                                ui.painter().line_segment(
                                    [center - vec2(0., 2.), center + vec2(0., 2.)],
                                    stroke,
                                );
                            }
                        }
                    }
                    if response.clicked() {
                        editor.core(&format!("toolbox.selection.{mode}"), serde_json::json!({}));
                    }
                }
                if editor.area_mode == 7 {
                    let mut options = editor.session.selection_sampling();
                    let before = options;
                    ui.separator();
                    ui.weak(tr("Tolerance"))
                        .on_hover_text(tr("Selection Tolerance"));
                    ui.add(DragValue::new(&mut options.tolerance).range(0..=255));
                    ui.checkbox(&mut options.contiguous, tr("Contiguous"));
                    editor.sampling_source_ui(ui, &mut options.sample_merged, true, false);
                    if options != before {
                        editor.core(
                            "toolbox.selection.options",
                            serde_json::to_value(options).unwrap(),
                        );
                    }
                }
                ui.menu_button(RichText::new("…").size(icon_size), |ui| {
                    if editor.area_mode == 7 {
                        let options = editor.session.selection_sampling();
                        for (id, title) in [
                            ("selection.grow", "Grow Selection"),
                            ("selection.similar", "Select Similar"),
                        ] {
                            if ui
                                .add_enabled(
                                    editor.session.doc.selection().current.is_some(),
                                    Button::new(tr(title)),
                                )
                                .clicked()
                            {
                                let args = editor.session.sampling_args(
                                    serde_json::json!({"tolerance":options.tolerance}),
                                    options.sample_merged,
                                );
                                editor.core(id, args);
                                ui.close();
                            }
                        }
                        ui.separator();
                    }
                    for (id, title) in [
                        ("selection.expand", "Expand Selection"),
                        ("selection.contract", "Contract Selection"),
                        ("selection.feather", "Feather Selection"),
                        ("selection.smooth", "Smooth Selection"),
                    ] {
                        if ui
                            .add_enabled(
                                editor.session.doc.selection().current.is_some(),
                                Button::new(tr(title)),
                            )
                            .clicked()
                        {
                            editor.begin_plugin_command(id);
                            ui.close();
                        }
                    }
                })
                .response
                .on_hover_text(tr("Selection Actions"));

                ui.label(tr(theme::icon('\u{e312}', icon_size).color(c.muted)))
                    .on_hover_text(tr(if editor.area_mode == 7 {
                        "Click to select a color. Shift adds, Alt subtracts, Shift+Alt intersects."
                    } else if editor.area_mode == 6 {
                        "Click vertices; Enter or double-click to finish. Esc cancels."
                    } else {
                        "Drag to select. Shift adds, Alt subtracts, Shift+Alt intersects."
                    }));
                return;
            }
            let mut size = editor.radius * 2.;
            let title = ui.weak(tr("Size"));
            let size_response = ui.add(DragValue::new(&mut size).range(1. ..=400.).suffix(" px"));
            #[cfg(test)]
            ui.data_mut(|d| d.insert_temp(Id::new("tool-options-diameter"), size_response.rect));
            if size_response.changed() {
                editor.radius = size / 2.;
                editor.push_gui_parameters();
            }
            if editor.area_mode == 0 && matches!(editor.tool, Tool::Brush | Tool::Eraser) {
                title.on_hover_ui(|ui| editor.brush_adjust_hint(ui));
                size_response.on_hover_ui(|ui| editor.brush_adjust_hint(ui));
            }
            if percent_drag(ui, "Opacity", &mut editor.opacity) {
                editor.push_gui_parameters();
            }
            if percent_drag(ui, "Stabilizer", &mut editor.workspace.stabilizer) {
                editor.push_gui_parameters();
            }
        };
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| ui.horizontal_wrapped(|ui| body(ui, self)));
    }
}
