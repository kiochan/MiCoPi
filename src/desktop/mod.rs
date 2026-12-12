//! egui workbench. Painting and platform input remain independent of widget layout.
#[path = "../../plugins/adjustments/panel.rs"]
mod adjustments;
#[cfg(test)]
#[path = "../../tests/reference/apply_failure.rs"]
mod apply_failure;
mod area;
mod blend_modes;
#[path = "../../plugins/brush/panel.rs"]
mod brush;
#[path = "../../plugins/canvas/panel.rs"]
mod canvas;
#[path = "../../plugins/canvas/export.rs"]
mod canvas_export;
#[path = "../../plugins/canvas/geometry.rs"]
mod canvas_geometry;
#[path = "../../plugins/canvas/liquify.rs"]
mod canvas_liquify;
#[path = "../../plugins/canvas/movement.rs"]
mod canvas_movement;
#[path = "../../plugins/canvas/new_document.rs"]
mod canvas_new_document;
#[path = "../../plugins/canvas/selection.rs"]
mod canvas_selection;
#[path = "../../plugins/canvas/transform.rs"]
mod canvas_transform;
mod capture;
mod capture_writer;
#[path = "../../plugins/color/panel.rs"]
mod color;
mod commands;
mod diagnostics;
mod document_texture;
mod group_bar;
mod group_drop;
#[path = "../../plugins/native-paint/hsl_panel.rs"]
mod hsl_preview_ui;
#[path = "../../plugins/layers/panel.rs"]
mod layers;
mod native_windows;
#[path = "../../plugins/navigator/panel.rs"]
mod navigator;
#[path = "../../plugins/compositing/panel.rs"]
mod nodes;
mod panels;
#[path = "../../plugins/workbench/command_panel.rs"]
mod plugin_commands;
#[path = "../../plugins/workbench/preferences.rs"]
mod preferences;
mod preview_image;
#[path = "../../plugins/replay/panel.rs"]
mod replay;
mod schema;
#[path = "../../plugins/canvas/selection_gesture.rs"]
mod selection_gesture;
pub mod settings;
mod shell;
#[cfg(test)]
mod tests;
mod theme;
#[path = "../../plugins/toolbox/panel.rs"]
mod toolbox;
mod window_groups;
mod windows;
#[path = "../../plugins/workflows/panel.rs"]
mod workflow;
mod workspaces;

use crate::i18n::localize;
use crate::{
    engine::Brush,
    platform::windows::desktop_bridge::{Native, PenSample},
    ui::{
        keymap::Keymap,
        palette::Palette,
        shortcuts::{Action, OpacityInput},
        Workspace,
    },
};
use eframe::egui::{self, *};
#[cfg(test)]
use egui_dock::SurfaceIndex;
use egui_dock::{DockArea, DockState, NodeIndex};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use serde::{Deserialize, Serialize};
use settings::{Appearance, Settings};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Panel {
    Canvas,
    Tools,
    ToolOptions,
    Color,
    Brush,
    Navigator,
    Layers,
    Nodes,
    Workflow,
    Plugin(u32),
}
impl Panel {
    fn title(self) -> &'static str {
        match self {
            Self::Canvas => "Canvas",
            Self::Tools => "Tools",
            Self::ToolOptions => "Tool Options",
            Self::Color => "Color",
            Self::Brush => "Brush",
            Self::Navigator => "Navigator",
            Self::Layers => "Layers",
            Self::Nodes => "Node Editor",
            Self::Workflow => "Plugin Workflow",
            Self::Plugin(_) => "Plugins",
        }
    }
}
type Tool = crate::application::ToolKind;
fn tr(value: impl Into<WidgetText>) -> RichText {
    let value = value.into();
    if let WidgetText::RichText(ref rich) = value {
        let translated = crate::i18n::translated(rich.text());
        if translated == rich.text() {
            return (**rich).clone();
        }
        return RichText::new(translated);
    }
    RichText::new(crate::i18n::translated(value.text()))
}

fn tr_for(owner: Option<&str>, value: impl Into<WidgetText>) -> RichText {
    let value = value.into();
    let translated = crate::i18n::translated_for(owner, value.text());
    if let WidgetText::RichText(ref rich) = value {
        if translated == rich.text() {
            return (**rich).clone();
        }
    }
    RichText::new(translated.into_owned())
}

pub(super) struct Editor {
    locales: Option<crate::i18n::HotReload>,
    headers: std::collections::HashMap<Panel, group_bar::HeaderLayout>,
    toolbar: Option<toolbox::Catalog>,
    command_form: Option<plugin_commands::CommandForm>,
    command_sync_suspended: bool,
    area_mode: u8,
    movement_gesture: Option<canvas_movement::Gesture>,
    transform: Option<canvas_transform::Draft>,
    liquify: Option<canvas_liquify::Draft>,
    selected_merge: Option<layers::SelectedMergeDraft>,
    selection_gesture: Option<selection_gesture::Gesture>,
    selection_combine: &'static str,
    area_radial: bool,
    area_spread: &'static str,
    area_reverse: bool,
    area_transparent: bool,
    area_drag: Option<(Pos2, Pos2)>,
    area_target: Option<(u64, u64, u64)>,
    plugin_nodes: std::collections::BTreeMap<String, crate::plugins::nodes::Resolved>,
    workflow: workflow::WorkflowEditor,
    nodes: nodes::GraphEditor,
    settings: Settings,
    workspace: Workspace,
    session: crate::application::Session,
    tool: Tool,
    ink: [u8; 3],
    background_ink: [u8; 3],
    recent_inks: color::RecentInks,
    tool_recall: brush::ToolRecall,
    radius: f32,
    opacity: f32,
    hardness: f32,
    zoom: f32,
    pan: Vec2,
    fit: bool,
    canvas: Rect,
    image_rect: Rect,
    texture: Option<TextureHandle>,
    selection_texture: Option<(crate::engine::selection::Mask, TextureHandle)>,
    wheel_texture: Option<TextureHandle>,
    wheel_key: Option<(usize, u32, u32)>,
    color_hue: f32,
    color_last: [u8; 3],
    wheel_drag: Option<bool>,
    drawing: bool,
    input_owned: bool,
    contact_button: Option<PointerButton>,
    straight_stroke: Option<canvas::StraightStroke>,
    brush_adjust: Option<canvas::BrushAdjust>,
    symmetry_placement: Option<canvas::SymmetryPlacement>,
    pen_active: bool,
    pen_eraser: bool,
    pressure: f32,
    pen_hover: Option<Pos2>,
    panning: Option<Pos2>,
    mouse_position: Option<Pos2>,
    packets: Vec<PenSample>,
    actions: Vec<Action>,
    status: String,
    palette: Option<Palette>,
    palette_focus: bool,
    palette_bounds: Rect,
    binding_draft: String,
    binding_index: Option<usize>,
    capture_binding: bool,
    opacity_input: OpacityInput,
    native: Option<Native>,
    blocked: bool,
    contact_draft_allowed: bool,
    new_canvas: Option<canvas_new_document::NewCanvasDraft>,
    export_draft: Option<canvas_export::Draft>,
    new_open: bool,
    geometry: Option<canvas_geometry::CanvasDialog>,
}
impl Editor {
    fn new(path: PathBuf, native: Option<Native>) -> Self {
        #[cfg(test)]
        let locales = {
            crate::i18n::load_test_catalogs();
            None
        };
        let loaded = Settings::load(path.clone());
        let (settings, mut status) = match loaded {
            Ok(s) => (s, "Ready · Start drawing".into()),
            Err(e) => (
                Settings::defaults(path.clone()),
                format!("Settings Not Loaded: {e}"),
            ),
        };
        #[cfg(not(test))]
        let registry = {
            let args: Vec<_> = std::env::args().collect();
            let root = args
                .iter()
                .position(|a| a == "--plugins")
                .and_then(|i| args.get(i + 1))
                .map(PathBuf::from)
                .unwrap_or_else(|| {
                    std::env::current_exe()
                        .unwrap()
                        .parent()
                        .unwrap()
                        .join("plugins")
                });
            crate::plugins::Registry::load_with_disabled(&root, &settings.plugins.disabled)
                .unwrap_or_else(|e| {
                    status = format!("Plugin Directory Unavailable; Using Built-in Manifests: {e}");
                    crate::plugins::Registry::bundled()
                })
        };
        #[cfg(test)]
        let registry = crate::plugins::Registry::bundled();
        let mut session = crate::application::Session::new(registry).unwrap_or_else(|e| {
            status = format!("Plugin Runtime Unavailable; Recovering Built-in Manifests: {e}");
            crate::application::Session::new(crate::plugins::Registry::bundled()).unwrap()
        });
        session.runtime = "desktop";
        session.system_clipboard = native
            .as_ref()
            .filter(|n| n.window_id() != 0)
            .map(|n| crate::platform::clipboard::for_window(n.window_id() as isize));
        let plugin_nodes = session.registry.node_catalog();
        #[cfg(not(test))]
        let locales = {
            let args: Vec<_> = std::env::args().collect();
            let directory = args
                .iter()
                .position(|a| a == "--locales-dir")
                .and_then(|i| args.get(i + 1))
                .map(PathBuf::from)
                .unwrap_or_else(|| std::env::current_exe().unwrap().with_file_name("locales"));
            Some(crate::i18n::HotReload::with_plugins(
                vec![directory, path.with_file_name("locales")],
                session.registry.locale_sources(),
            ))
        };
        let mut editor = Self {
            locales,
            headers: Default::default(),
            toolbar: None,
            command_form: None,
            command_sync_suspended: false,
            plugin_nodes,
            workflow: Default::default(),
            nodes: Default::default(),
            settings,
            workspace: Workspace::load(&path.with_file_name("MiCoPi.workspace.ini")),
            session,
            tool: Tool::Brush,
            ink: [51, 55, 67],
            background_ink: [255; 3],
            recent_inks: Default::default(),
            tool_recall: Default::default(),
            radius: 6.,
            opacity: 1.,
            hardness: 0.85,
            zoom: 1.,
            pan: Vec2::ZERO,
            fit: true,
            canvas: Rect::NOTHING,
            image_rect: Rect::NOTHING,
            texture: None,
            selection_texture: None,
            wheel_texture: None,
            wheel_key: None,
            color_hue: 0.,
            color_last: [0; 3],
            wheel_drag: None,
            drawing: false,
            input_owned: false,
            contact_button: None,
            straight_stroke: None,
            brush_adjust: None,
            symmetry_placement: None,
            area_mode: 0,
            movement_gesture: None,
            transform: None,
            liquify: None,
            selected_merge: None,
            selection_gesture: None,
            selection_combine: "replace",
            area_radial: false,
            area_spread: "pad",
            area_reverse: false,
            area_transparent: false,
            area_drag: None,
            area_target: None,
            pen_active: false,
            pen_eraser: false,
            pressure: 1.,
            pen_hover: None,
            panning: None,
            mouse_position: None,
            packets: Vec::with_capacity(128),
            actions: vec![],
            status,
            palette: None,
            palette_focus: false,
            palette_bounds: Rect::NOTHING,
            binding_draft: String::new(),
            binding_index: None,
            capture_binding: false,
            opacity_input: OpacityInput::default(),
            native,
            blocked: false,
            contact_draft_allowed: false,
            new_canvas: None,
            export_draft: None,
            new_open: false,
            geometry: None,
        };
        editor.session.settings_path = Some(editor.settings.path.clone());
        if let Err(error) = editor.session.load_profile_presets(&editor.settings) {
            editor.status = error.to_string();
        }
        editor
            .session
            .apply_selection_defaults(editor.settings.selection);
        editor
            .session
            .apply_movement_defaults(editor.settings.movement);
        editor.register_commands();
        editor.session.parameters.stabilizer = editor.workspace.stabilizer;
        editor.session.parameters.pressure_size = editor.workspace.dynamics.size;
        editor.session.parameters.pressure_opacity = editor.workspace.dynamics.opacity;
        editor.session.parameters.pressure_gamma = editor.workspace.dynamics.gamma;
        editor.session.parameters.minimum_radius = editor.workspace.dynamics.minimum;
        if editor.settings.has_painting_preferences() {
            editor
                .settings
                .painting
                .apply(&mut editor.session.parameters);
        } else {
            editor.settings.painting = crate::configuration::PaintingPreferences {
                stabilizer: editor.workspace.stabilizer,
                pressure_size: editor.workspace.dynamics.size,
                pressure_opacity: editor.workspace.dynamics.opacity,
                pressure_gamma: editor.workspace.dynamics.gamma,
                minimum_radius: editor.workspace.dynamics.minimum,
                ..Default::default()
            };
        }
        editor.sync_from_session();
        editor
    }
    fn brush(&self, pressure: f32, pen: bool) -> Brush {
        let b = Brush {
            radius: self.radius,
            opacity: self.opacity,
            hardness: self.hardness,
            color: u32::from_be_bytes([0, self.ink[0], self.ink[1], self.ink[2]]),
            erase: self.tool == Tool::Eraser || self.pen_eraser,
        };
        if pen {
            let p = &self.session.parameters;
            self.workspace.dynamics.apply_response(
                b,
                pressure,
                p.minimum_opacity,
                p.pressure_curve.response().as_ref(),
            )
        } else {
            b
        }
    }
    fn label(&self, id: u32) -> String {
        self.settings
            .keys
            .commands()
            .position(|c| c.ui == id)
            .map(|i| self.settings.keys.label(i))
            .unwrap_or_default()
    }
    fn hint(&self, id: u32) -> String {
        self.settings.keys.ui_hint(id).unwrap_or_default()
    }
    fn finish_stroke(&mut self) {
        // A guarded Move outline was admitted at idle and owns no native
        // contact. A later external stream must survive local cancellation.
        if !self.guarded_movement_pending() {
            if let Err(error) = self.session.finish_desktop_stroke() {
                self.status = error.to_string();
                self.sync_from_session();
            }
        }
        self.clear_local_contact();
    }
    fn clear_local_contact(&mut self) {
        self.movement_gesture = None;
        self.selection_gesture = None;
        self.area_drag = None;
        self.area_target = None;
        self.drawing = self.session.is_drawing();
        self.panning = None;
        self.input_owned = false;
        self.contact_button = None;
        self.straight_stroke = None;
    }
    fn core(&mut self, id: &str, args: serde_json::Value) -> bool {
        self.core_at_revision(id, args, None)
    }
    fn contact_draft_modal(&self) -> bool {
        self.geometry.is_some()
            || self.guarded_command_form()
            || self.command_palette_open()
            || self.guarded_transform_modal()
    }
    fn backend_contact_active(&self) -> bool {
        self.session.stroke.active() || self.session.pointer_checkpoint.is_some()
    }
    fn note_pen_batch(&mut self, batch: crate::platform::windows::desktop_bridge::PenBatch) {
        self.session.drawing_performance.observe_ink(
            batch.first.map(|arrival| arrival.elapsed()),
            batch.contacts,
            batch.discarded,
            batch.missing_history,
        );
    }
    fn backend_contact_stamp(&self) -> Option<(u64, Option<u64>)> {
        // A contact keeps its start revision while replay chunks are published.
        // A later recorded DOWN has a newer revision; replacement documents use a
        // distinct identity. Active unrecorded contacts retain a separate case.
        self.backend_contact_active().then(|| {
            (
                self.session.doc.identity,
                self.session
                    .pointer_checkpoint
                    .as_ref()
                    .map(|(saved, _)| saved.start_revision),
            )
        })
    }
    fn reconcile_command_contact(&mut self, previous: Option<(u64, Option<u64>)>) {
        if previous.is_some() && previous != self.backend_contact_stamp() {
            // A command may end the locally owned contact and start an external
            // one before returning. Clear only the old frontend ownership; the
            // replacement backend contact must keep its own pressure/input state.
            self.clear_local_contact();
            self.pen_active = false;
        }
    }
    fn command_sync_blocked(&self) -> bool {
        self.liquify.is_some()
            || self.command_sync_suspended
            || self.command_palette_open()
            || self.guarded_command_form()
            || self.guarded_transform_modal()
            || self
                .actions
                .iter()
                .any(|action| self.contact_guarded_ui_action(*action))
    }
    fn release_command_sync(&mut self) {
        if self.command_sync_suspended
            && !self.command_palette_open()
            && !self.guarded_command_form()
            && !self.guarded_transform_modal()
            && !self
                .actions
                .iter()
                .any(|action| self.contact_guarded_ui_action(*action))
        {
            // A cancelled inspection must not apply its stale local painting or
            // view draft on the next ordinary frame. Artist name drafts live in
            // the panel context and are independent of these visible fields.
            self.discard_command_sync();
        }
    }
    fn discard_command_sync(&mut self) {
        if self.command_sync_suspended {
            self.sync_parameters_view_from_session();
            self.command_sync_suspended = false;
        }
    }
    fn core_at_revision(
        &mut self,
        id: &str,
        args: serde_json::Value,
        expected_revision: Option<u64>,
    ) -> bool {
        let mut action = crate::application::Action::new(id, args);
        action.expected_revision = expected_revision;
        let previous = self.backend_contact_stamp();
        let departing = self.departing_paint_tool(id);
        let result = self.session.apply_desktop_control(action);
        self.reconcile_command_contact(previous);
        match result {
            Ok(value) => {
                if id == "brush.symmetry.place"
                    && self
                        .session
                        .ui_effects
                        .back()
                        .is_some_and(|e| e["id"] == "brush.symmetry.place")
                {
                    // A shortcut and a fresh Down can arrive in the same frame.
                    let effect = self.session.ui_effects.pop_back().unwrap();
                    self.arm_symmetry_placement(&effect);
                }
                if let Some(slot) = departing {
                    self.tool_recall.remember(slot);
                }
                let message = match id {
                    "brush.tip.capture" => {
                        self.hardness = self.session.parameters.hardness;
                        Some("Tip captured. Save the current brush to keep it.")
                    }
                    "brush.tip.clear" => Some("Sampled tip cleared"),
                    "selection.layer_alpha" => {
                        Some("Painted pixels selected. The painting layer is unchanged.")
                    }
                    "painting.reference.active" | "painting.reference.set" => {
                        Some("Line art pinned for Fill and Magic Wand.")
                    }
                    "painting.reference.clear" => Some("Line art reference cleared."),
                    "clipboard.system_copy" | "clipboard.system_copy_merged" => {
                        Some("Image copied to clipboard")
                    }
                    "clipboard.system_cut" => Some("Selected pixels cut to clipboard"),
                    "clipboard.system_paste" | "clipboard.system_paste_in_place" => {
                        Some("Image pasted")
                    }
                    _ => None,
                };
                if let Some(message) = message {
                    // Store English source messages so language/catalog changes
                    // apply at the existing status presentation boundary.
                    self.status = message.to_owned();
                    if value["result"]["system"]["warnings"]
                        .as_array()
                        .is_some_and(|v| !v.is_empty())
                    {
                        self.status = "Clipboard updated; optional formats were unavailable".into();
                    }
                }
                true
            }
            Err(e) => {
                if self.session.replay_error.is_some() {
                    self.tool_recall = Default::default();
                    self.sync_from_session();
                }
                self.status = e.to_string();
                false
            }
        }
    }
    fn save_settings(&mut self) -> Result<(), String> {
        self.settings.brush_presets = self.session.preset_library().clone();
        self.save_settings_document()
    }
    /// The settings editor may intentionally replace the typed library. Other
    /// preference saves first synchronize its current Session-owned snapshot.
    fn save_settings_document(&mut self) -> Result<(), String> {
        let encoded: serde_json::Value =
            serde_json::from_str(&self.settings.encode()?).map_err(|e| e.to_string())?;
        self.session
            .apply(crate::application::Action::new(
                "settings.update",
                serde_json::json!({"path":self.settings.path,"document":encoded}),
            ))
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
    fn select_tool(&mut self, id: &str) {
        self.push_gui_parameters();
        match self.paint_tool_request(id) {
            Ok(Some(args)) => {
                if !self.core("tool.select", args) {
                    return;
                }
            }
            Ok(None) => {}
            Err(error) => {
                self.status = error;
                return;
            }
        }
        self.movement_gesture = None;
        self.selection_gesture = None;
        self.area_mode = 0;
        self.area_drag = None;
        self.sync_from_session();
    }
    // Called at both frame boundaries. Leave the patch unallocated until a
    // visible scalar actually changes, including while a sampled tip is active.
    fn gui_parameter_patch(&self) -> Option<serde_json::Value> {
        use serde_json::{json, Value};
        let p = &self.session.parameters;
        let dynamics = &self.workspace.dynamics;
        let mut patch = Value::Null;
        for (key, value, current) in [
            ("radius", self.radius, p.radius),
            ("opacity", self.opacity, p.opacity),
            ("hardness", self.hardness, p.hardness),
            ("stabilizer", self.workspace.stabilizer, p.stabilizer),
            ("minimum_radius", dynamics.minimum, p.minimum_radius),
        ] {
            if value != current {
                patch[key] = json!(value);
            }
        }
        if dynamics.size != p.pressure_size {
            patch["pressure_size"] = json!(dynamics.size);
        }
        if dynamics.opacity != p.pressure_opacity {
            patch["pressure_opacity"] = json!(dynamics.opacity);
        }
        if dynamics.gamma != p.pressure_gamma {
            patch["pressure_gamma"] = json!(dynamics.gamma);
            // Only explicit gamma controls opt out of an active custom curve.
            if !p.pressure_curve.is_empty() {
                patch["pressure_curve"] = json!(p.pressure_curve);
            }
        }
        for (key, [r, g, b], current) in [
            ("color", self.ink, &p.color),
            ("background_color", self.background_ink, &p.background_color),
        ] {
            let rgb = u32::from_be_bytes([0, r, g, b]);
            if crate::application::parse_color(current).ok() != Some(rgb) {
                patch[key] = Value::String(format!("#{rgb:06X}"));
            }
        }
        (!patch.is_null()).then_some(patch)
    }
    fn push_gui_parameters(&mut self) {
        if self.command_sync_blocked() {
            return;
        }
        if let Some(patch) = self.gui_parameter_patch() {
            self.core("brush.set", patch);
        }
    }
    fn push_gui_view(&mut self) {
        if self.command_sync_blocked() {
            return;
        }
        self.push_gui_view_now();
    }
    fn push_gui_view_now(&mut self) {
        let view = crate::application::View {
            zoom: self.zoom,
            pan_x: self.pan.x,
            pan_y: self.pan.y,
            fit: self.fit,
            mirror_x: self.session.view.mirror_x,
            mirror_y: self.session.view.mirror_y,
        };
        if self.session.view != view {
            let before = self.session.revision;
            if self.core("view.set", serde_json::to_value(view).unwrap()) {
                if let Some(draft) = self.new_canvas.as_mut() {
                    draft.accept_local_view(
                        self.session.doc.identity,
                        before,
                        self.session.revision,
                    );
                }
                if let Some(draft) = self.geometry.as_mut() {
                    draft.accept_local_view(
                        self.session.doc.identity,
                        before,
                        self.session.revision,
                    );
                }
                if let Some(draft) = self.export_draft.as_mut() {
                    draft.accept_local_view(
                        self.session.doc.identity,
                        before,
                        self.session.revision,
                    );
                }
            }
        }
    }
    fn sync_from_session(&mut self) {
        self.tool = self.session.tool;
        self.sync_parameters_view_from_session();
        self.drawing = self.session.is_drawing();
        if self
            .texture
            .as_ref()
            .is_some_and(|t| t.size() != [self.session.doc.width, self.session.doc.height])
        {
            self.texture = None;
        }
    }
    fn sync_parameters_view_from_session(&mut self) {
        let p = &self.session.parameters;
        self.radius = p.radius;
        self.opacity = p.opacity;
        self.hardness = p.hardness;
        let color = crate::application::parse_color(&p.color).unwrap_or(0);
        self.ink = [(color >> 16) as u8, (color >> 8) as u8, color as u8];
        let color = crate::application::parse_color(&p.background_color).unwrap_or(0xffffff);
        self.background_ink = [(color >> 16) as u8, (color >> 8) as u8, color as u8];
        self.workspace.stabilizer = p.stabilizer;
        self.workspace.dynamics = crate::engine::input::Dynamics {
            size: p.pressure_size,
            opacity: p.pressure_opacity,
            gamma: p.pressure_gamma,
            minimum: p.minimum_radius,
        };
        self.zoom = self.session.view.zoom;
        self.pan = vec2(self.session.view.pan_x, self.session.view.pan_y);
        self.fit = self.session.view.fit;
    }
}

pub struct Studio {
    pending_group_drag: Option<Panel>,
    capture_writer: capture_writer::CaptureWriter,
    pending_window_captures:
        std::collections::HashMap<ViewportId, std::collections::VecDeque<capture::PendingCapture>>,
    native_windows: std::collections::BTreeMap<usize, native_windows::NativeWindow>,
    replay: replay::ReplayWindow,
    action_server: Option<crate::automation::ipc::Server>,
    from_core_ui: bool,
    pending_captures: std::collections::VecDeque<capture::PendingCapture>,
    editor: Editor,
    dock: DockState<Panel>,
    dock_before_focus: Option<DockState<Panel>>,
    settings_open: bool,
    settings_before: Option<Settings>,
    preferences: preferences::Preferences,
    applied: Appearance,
    layout_path: PathBuf,
    layouts: workspaces::Layouts,
    layout_snapshot: String,
    layout_changed: Option<Instant>,
    last_input_frame: Option<Instant>,
    preview: Option<capture::PendingCapture>,
    preview_frames: u32,
    screenshot_requested: bool,
    allow_close: bool,
    title: String,
}
pub fn default_dock(a: &Appearance, width: f32) -> DockState<Panel> {
    let mut dock = DockState::new(vec![Panel::Canvas]);
    let total = width.max(a.right_panel_width + 500.);
    let [center, right] = dock.main_surface_mut().split_right(
        NodeIndex::root(),
        1. - (a.right_panel_width / total).clamp(0.16, 0.38),
        vec![Panel::Navigator],
    );
    dock.main_surface_mut().split_below(
        right,
        0.32,
        vec![Panel::Layers, Panel::Brush, Panel::Color],
    );
    let [_, tools] = dock.main_surface_mut().split_above(
        center,
        (a.toolbox_height / 820.).clamp(0.10, 0.25),
        vec![Panel::Tools],
    );
    // An icon-only Tools strip, with the active tool's options beside it.
    let center_width = total - a.right_panel_width;
    dock.main_surface_mut().split_right(
        tools,
        (tools_strip_width(a) / center_width.max(1.)).clamp(0.15, 0.5),
        vec![Panel::ToolOptions],
    );
    dock
}
/// Width that fits a default horizontal row of tool icons inside a card.
pub(crate) fn tools_strip_width(a: &Appearance) -> f32 {
    7. * (a.control_height + 2. + a.item_spacing) + 2. * a.panel_padding + 8.
}
impl Studio {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let hwnd = cc
            .window_handle()
            .ok()
            .and_then(|h| match h.as_raw() {
                RawWindowHandle::Win32(h) => Some(h.hwnd.get()),
                _ => None,
            })
            .unwrap_or(0);
        let native = Native::new(hwnd, cc.egui_ctx.clone());
        let args: Vec<_> = std::env::args().collect();
        let path = args
            .iter()
            .position(|a| a == "--config-dir")
            .and_then(|i| args.get(i + 1))
            .map(|p| PathBuf::from(p).join("settings.json"))
            .unwrap_or_else(Keymap::path);
        let mut editor = Editor::new(path, Some(native));
        theme::sync_backdrop(&cc.egui_ctx, &editor.settings.ui, editor.native.as_ref());
        crate::i18n::set_language(editor.settings.ui.language);
        theme::fonts(&cc.egui_ctx);
        if !editor.session.registry.diagnostics.is_empty() {
            editor.status = format!(
                "{} Plugins Not Loaded; See plugins.list for Details",
                editor.session.registry.diagnostics.len()
            );
        }
        theme::apply(&cc.egui_ctx, &editor.settings.ui);
        let layout_path = editor.settings.path.with_file_name("workspace.egui.json");
        let loaded = workspaces::read(&layout_path).and_then(|text| {
            text.map(|text| workspaces::Layouts::decode(&text))
                .transpose()
        });
        let (mut layouts, saved_text) = match loaded {
            Ok(Some((layouts, text))) => (layouts, Some(text)),
            Ok(None) => (workspaces::Layouts::default(), None),
            Err(error) => {
                editor.status = format!("Workspace File Not Loaded: {error}");
                (workspaces::Layouts::blocked(error), None)
            }
        };
        let saved = saved_text.as_deref().and_then(decode_workspace);
        if saved
            .as_ref()
            .is_some_and(|(_, known)| !known.iter().any(|id| id == "toolbox"))
        {
            if let Some(text) = &saved_text {
                use std::io::Write;
                if let Ok(mut backup) = std::fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(layout_path.with_file_name("workspace.before-plugin-windows.json"))
                {
                    let _ = backup.write_all(text.as_bytes());
                }
            }
        }
        let known = saved.as_ref().map(|(_, known)| known.clone());
        let mut dock = saved.map(|(dock, _)| dock).unwrap_or_else(|| {
            default_dock(
                &editor.settings.ui,
                1360. - 48. - editor.settings.ui.outer_padding * 3.,
            )
        });
        reconcile_plugins(&mut dock, &editor.session.registry, known.as_deref());
        if saved_text.is_none() {
            if let Ok(text) = encode_workspace(&dock, &editor.session.registry) {
                if let Ok((initial, _)) = workspaces::Layouts::decode(&text) {
                    layouts.initialize_default(initial);
                }
            }
        }
        let layout_snapshot = encode_dock(&dock).unwrap_or_default();

        let preview = args
            .iter()
            .position(|a| a == "--preview")
            .and_then(|i| args.get(i + 1))
            .map(PathBuf::from);
        let preview_keys = args.iter().any(|a| a == "--preview-bindings");
        let settings_open = args.iter().any(|a| a == "--preview-settings") || preview_keys;
        let mut preferences = preferences::Preferences::default();
        if preview_keys {
            preferences.category = preferences::Category::Keys;
        }
        let applied = editor.settings.ui.clone();
        editor.push_gui_parameters();
        let action_server = if preview.is_none() {
            let context = cc.egui_ctx.clone();
            match crate::automation::ipc::Server::start(
                editor.settings.path.with_file_name("session.json"),
                move || context.request_repaint_of(ViewportId::ROOT),
            ) {
                Ok(server) => Some(server),
                Err(error) => {
                    editor.status = format!("Local Action Service Did Not Start: {error}");
                    None
                }
            }
        } else {
            None
        };
        Self {
            action_server,
            pending_group_drag: None,
            capture_writer: Default::default(),
            pending_window_captures: Default::default(),
            native_windows: Default::default(),
            replay: replay::ReplayWindow::default(),
            from_core_ui: false,
            pending_captures: Default::default(),
            editor,
            dock,
            dock_before_focus: None,
            settings_open,
            settings_before: None,
            preferences,
            applied,
            layout_path,
            layouts,
            layout_snapshot,
            layout_changed: None,
            last_input_frame: None,
            preview: preview.map(|path| capture::PendingCapture::new(path, None)),
            preview_frames: 0,
            screenshot_requested: false,
            allow_close: false,
            title: String::new(),
        }
    }
    fn consume_ui_effects(&mut self, ctx: &Context) {
        let effects = std::mem::take(&mut self.editor.session.ui_effects);
        for effect in effects {
            match effect["id"].as_str() {
                Some("workspace.named") => {
                    let operation = effect["operation"].as_str().unwrap_or_default();
                    let result = self.apply_named_workspace(operation, &effect["value"]);
                    self.editor.session.ui["workspaces.result"] = match result {
                        Ok(()) => {
                            serde_json::json!({"status":"applied","operation":operation,"name":effect["value"]["name"]})
                        }
                        Err(error) => {
                            self.editor.status = error.clone();
                            serde_json::json!({"status":"failed","operation":operation,"name":effect["value"]["name"],"error":error})
                        }
                    };
                    ctx.request_repaint();
                }
                Some("canvas.export.open") => {
                    self.editor.open_export_options(effect["value"].clone())
                }
                Some("application.window") => match effect["value"].as_str() {
                    Some("minimize") => ctx.send_viewport_cmd(ViewportCommand::Minimized(true)),
                    Some("maximize") => ctx.send_viewport_cmd(ViewportCommand::Maximized(true)),
                    Some("restore") => {
                        ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                        ctx.send_viewport_cmd(ViewportCommand::Maximized(false));
                    }
                    _ => {}
                },
                Some("window.drop") => {
                    let panel = effect["value"]["panel"]
                        .as_str()
                        .and_then(|id| self.editor.session.registry.panels.get(id))
                        .map(contributed_panel);
                    if let Some((surface, _, _)) = panel
                        .and_then(|p| self.dock.find_tab(&p))
                        .filter(|(s, _, _)| !s.is_main())
                    {
                        self.request_group_drop_hint(
                            ctx,
                            surface.0,
                            (
                                effect["value"]["x"].as_i64().unwrap() as i32,
                                effect["value"]["y"].as_i64().unwrap() as i32,
                            ),
                            effect["value"]["target"]
                                .as_str()
                                .and_then(|id| self.editor.session.registry.panels.get(id))
                                .map(contributed_panel),
                        );
                    } else {
                        self.editor.session.ui["windows.drop"] =
                            serde_json::json!({"status":"no_source"});
                    }
                }
                Some("window.capture") => {
                    self.queue_native_capture(&effect["value"]);
                    ctx.request_repaint();
                }
                Some("window.layout") => {
                    let result = decode_workspace(&effect["value"].to_string());
                    if let Some((mut dock, _)) = result {
                        let known = self
                            .editor
                            .session
                            .registry
                            .panels
                            .keys()
                            .cloned()
                            .collect::<Vec<_>>();
                        reconcile_plugins(&mut dock, &self.editor.session.registry, Some(&known));
                        self.reset_window_input();
                        self.dock = dock;
                        self.dock_before_focus = None;
                        self.layout_changed = Some(Instant::now());
                        self.editor.session.ui["windows.result"] =
                            serde_json::json!({"status":"applied","operation":"layout"});
                        self.report_windows();
                    } else {
                        self.editor.session.ui["windows.result"] =
                            serde_json::json!({"status":"failed","error":"Invalid window layout"});
                    }
                }
                Some("window.command") => {
                    let result = self.apply_window_command(ctx, &effect["value"]);
                    self.editor.session.ui["windows.result"] = match result {
                        Ok(()) => serde_json::json!({"status":"applied","request":effect["value"]}),
                        Err(error) => {
                            self.editor.status = error.clone();
                            serde_json::json!({"status":"failed","error":error,"request":effect["value"]})
                        }
                    };
                    self.report_windows();
                }
                Some("nodes.open") => {
                    self.focus_panel(if effect["value"]["mode"] == "workflow" {
                        Panel::Workflow
                    } else {
                        Panel::Nodes
                    });
                }
                Some("layer.find" | "layer.rename.focus") => self.receive_layer_focus(ctx, &effect),
                Some("group.inspect") => {
                    if effect["document_identity"].as_u64()
                        == Some(self.editor.session.doc.identity)
                    {
                        if let Some(id) = effect["value"]
                            .as_u64()
                            .filter(|id| self.editor.session.doc.group_layer_ids(*id).is_ok())
                        {
                            self.editor.focus_group_ui(ctx, Some(id));
                            self.focus_panel(Panel::Layers);
                        }
                    }
                }
                Some("adjustment.inspect") => {
                    if effect["document_identity"].as_u64()
                        == Some(self.editor.session.doc.identity)
                    {
                        if let Some(id) = effect["value"]
                            .as_u64()
                            .filter(|id| self.editor.session.doc.adjustment(*id).is_ok())
                        {
                            self.editor.focus_adjustment_ui(ctx, Some(id));
                            self.focus_panel(Panel::Layers);
                        }
                    }
                }
                Some("layer.merge_selected.open") => {
                    if let (Some(identity), Some(revision)) = (
                        effect["document_identity"].as_u64(),
                        effect["revision"].as_u64(),
                    ) {
                        if identity == self.editor.session.doc.identity {
                            self.editor.open_selected_merge(
                                effect["value"].clone(),
                                identity,
                                revision,
                            );
                        }
                    }
                }
                Some("replay.open") => {
                    self.editor.finish_stroke();
                    self.replay.open = true;
                    self.replay.refresh = true;
                }
                Some("command") => {
                    match serde_json::from_value::<Action>(effect["value"].clone()) {
                        Ok(action) => {
                            self.from_core_ui = true;
                            self.editor.actions.push(action);
                            self.run_actions(ctx);
                            self.from_core_ui = false;
                        }
                        Err(e) => self.editor.status = format!("Invalid UI Action: {e}"),
                    }
                }
                Some("painting.mode") => {
                    if let Some(mode) = match effect["value"].as_str() {
                        Some("brush") => Some(0),
                        Some("fill") => Some(1),
                        Some("gradient") => Some(2),
                        Some("selection_rectangle") => Some(3),
                        Some("selection_ellipse") => Some(4),
                        Some("selection_lasso") => Some(5),
                        Some("selection_polygon") => Some(6),
                        Some("selection_wand") => Some(7),
                        Some("move") => Some(8),
                        _ => None,
                    } {
                        self.editor.finish_stroke();
                        self.editor.select_tool("brush");
                        self.editor.area_mode = mode;
                    }
                }
                Some("transform.open") => self.editor.open_transform(),
                Some("liquify.open") => self.editor.receive_liquify(&effect),
                Some("brush.symmetry.place") => self.editor.arm_symmetry_placement(&effect),
                Some("hsl.open") => self.editor.receive_hsl_draft(&effect),
                Some("tonal.open") => self.editor.receive_tonal_draft(&effect),
                Some("grayscale.open") => self.editor.receive_grayscale_draft(&effect),
                Some("threshold.open") => self.editor.receive_quantization_draft(&effect, false),
                Some("posterize.open") => self.editor.receive_quantization_draft(&effect, true),
                Some("transform.parameters") => {
                    if effect.get("document_identity").is_some_and(|value| {
                        value.as_u64() != Some(self.editor.session.doc.identity)
                    }) || effect
                        .get("revision")
                        .is_some_and(|value| value.as_u64() != Some(self.editor.session.revision))
                    {
                        self.editor.status = "Document changed; reopen Free Transform.".into();
                        continue;
                    }
                    match crate::plugins::owner_affine::decode(effect["value"].clone()) {
                        Ok((mut params, ids, mask)) => {
                            if ids.is_none()
                                && mask.is_none()
                                && self.editor.transform.is_some()
                                && !self.editor.guarded_transform_modal()
                            {
                                // Legacy parameter updates retain the existing draft's source.
                                params.target = Some(crate::plugins::movement::resolved_target(
                                    &self.editor.session,
                                    params
                                        .target
                                        .unwrap_or(self.editor.session.movement_options().target),
                                ));
                                if let Some(draft) = &mut self.editor.transform {
                                    draft.params = params;
                                }
                            } else {
                                self.editor
                                    .open_transform_parameters(params, ids.as_deref(), mask);
                            }
                        }
                        Err(error) => self.editor.status = error.to_string(),
                    }
                }
                Some("selection.options") | Some("movement.options") => self.editor.finish_stroke(),
                Some("selection.combine") => {
                    if let Some(mode) = match effect["value"].as_str() {
                        Some("replace") => Some("replace"),
                        Some("add") => Some("add"),
                        Some("subtract") => Some("subtract"),
                        Some("intersect") => Some("intersect"),
                        _ => None,
                    } {
                        self.editor.finish_stroke();
                        self.editor.selection_combine = mode;
                    }
                }
                Some("settings.search") => {
                    self.open_settings(None);
                    self.preferences.query = effect["value"].as_str().unwrap_or("").into();
                    self.preferences.category = preferences::Category::All;
                }
                Some("settings.close") if self.settings_open => self.cancel_settings(),
                Some("brush.preset.applied") => {
                    if effect["document_identity"].as_u64()
                        == Some(self.editor.session.doc.identity)
                        && effect["value"].as_str()
                            == Some(self.editor.session.selected_tool.as_str())
                        && !self.editor.session.stroke.active()
                        && self.editor.session.pointer_checkpoint.is_none()
                    {
                        self.editor.area_mode = 0;
                        self.editor.area_drag = None;
                        self.editor.movement_gesture = None;
                        self.editor.selection_gesture = None;
                        self.editor.input_owned = false;
                        self.editor.pen_active = false;
                        self.editor.panning = None;
                        self.editor.sync_from_session();
                    }
                }
                Some("brush.presets.changed") => {
                    if effect["value"]
                        .as_str()
                        .is_some_and(|path| PathBuf::from(path) == self.editor.settings.path)
                    {
                        match Settings::load(self.editor.settings.path.clone()) {
                            Ok(latest) => {
                                self.editor.settings.rebase_original(&latest);
                                self.editor.settings.brush_presets =
                                    self.editor.session.preset_library().clone();
                                if let Some(before) = &mut self.settings_before {
                                    before.rebase_original(&latest);
                                    before.brush_presets =
                                        self.editor.session.preset_library().clone();
                                }
                                if self.settings_open {
                                    match serde_json::from_str::<serde_json::Value>(&self.preferences.json) {
                                        Ok(mut document) if document.is_object()=> {
                                            if let Ok(library)=crate::configuration::brush_presets::canonical_value(self.editor.session.preset_library()) {
                                                document["brush_presets"]=library;
                                                if let Ok(text)=serde_json::to_string_pretty(&document) {self.preferences.json=text+"\n";}
                                            }
                                        }
                                        _=>self.editor.status="Preset library updated; the invalid settings JSON draft was kept".into(),
                                    }
                                }
                                ctx.request_repaint();
                            }
                            Err(error) => self.editor.status = error,
                        }
                    }
                }
                Some("settings.reload") => {
                    if effect["value"]
                        .as_str()
                        .is_some_and(|p| PathBuf::from(p) == self.editor.settings.path)
                    {
                        match Settings::load(self.editor.settings.path.clone()) {
                            Ok(settings) => {
                                let painting_changed =
                                    self.editor.settings.painting != settings.painting;
                                if let Err(error) =
                                    self.editor.session.load_profile_presets(&settings)
                                {
                                    self.editor.status = error.to_string();
                                    continue;
                                }
                                if self.settings_open {
                                    self.settings_before = Some(settings.clone());
                                    self.preferences.selection_before = Some(settings.selection);
                                    self.editor.core("ui.dispatch", serde_json::json!({"id":"selection.options","value":settings.selection}));
                                    self.preferences.painting_before =
                                        Some(settings.painting.clone());
                                    self.preferences.json = settings.encode().unwrap_or_default();
                                }
                                if effect["selection_changed"] == true
                                    || self.editor.session.selection_defaults != settings.selection
                                    || self.editor.settings.movement != settings.movement
                                {
                                    self.editor.finish_stroke();
                                }
                                self.editor
                                    .session
                                    .apply_selection_defaults(settings.selection);
                                self.editor
                                    .session
                                    .apply_movement_defaults(settings.movement);
                                if painting_changed {
                                    settings.painting.apply(&mut self.editor.session.parameters);
                                }
                                self.editor.sync_from_session();
                                self.editor.settings = settings;
                                self.editor.register_commands();
                                ctx.request_repaint();
                            }
                            Err(e) => self.editor.status = e,
                        }
                    }
                }
                Some("close") => {
                    if effect["value"] == true {
                        self.allow_close = true;
                        self.save_layout();
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                    } else {
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                    }
                }
                Some("screenshot") => {
                    if let Some(path) = effect["value"].as_str() {
                        self.queue_root_capture(PathBuf::from(path), effect["request_id"].as_u64());
                        ctx.request_repaint();
                    }
                }
                _ => {}
            }
        }
    }
    fn panel_available(&self, panel: Panel) -> bool {
        self.editor
            .session
            .registry
            .panels
            .values()
            .any(|p| contributed_panel(p) == panel)
    }
    fn reset_layout(&mut self, width: f32) {
        self.dock_before_focus = None;
        self.dock = default_dock(&self.editor.settings.ui, width);
        reconcile_plugins(&mut self.dock, &self.editor.session.registry, None);
    }
    fn focus_panel(&mut self, panel: Panel) {
        if !self.panel_available(panel) {
            self.editor.status = "Panel Plugin Disabled".into();
            return;
        }
        self.layout_changed = Some(Instant::now());
        if let Some(before) = self.dock_before_focus.take() {
            self.dock = before;
        }
        if let Some((s, n, t)) = self.dock.find_tab(&panel) {
            self.dock.set_active_tab((s, n, t));
            self.dock.set_focused_node_and_surface((s, n));
        } else {
            if matches!(panel, Panel::Nodes | Panel::Workflow) {
                if let Some((surface, node, _)) = self.dock.find_tab(&Panel::Canvas) {
                    self.dock[surface].split_below(node, 0.42, vec![panel]);
                    return;
                }
            }
            self.dock.main_surface_mut().push_to_focused_leaf(panel);
        }
    }
    fn save_layout(&mut self) {
        if self.preview.is_some() {
            return;
        }
        match self.persist_workspaces() {
            Ok(()) => {
                self.layout_changed = None;
            }
            Err(e) => self.editor.status = format!("Layout Save Failed: {e}"),
        }
    }
    fn painting_active(&self) -> bool {
        self.editor.backend_contact_active()
            || self.editor.adjusting_brush()
            || self.editor.input_owned
            || self.editor.drawing
            || self.editor.pen_active
    }
    fn checkpoint_layout(&mut self, ctx: &Context) {
        // Pen input, including detached canvas contacts, outranks workspace JSON and disk I/O.
        if self.painting_active() {
            return;
        }
        // A short tap can start and finish in the same frame. Give the next
        // stroke a chance to arrive before serializing even a clean workspace.
        if let Some(last) = self.last_input_frame {
            if let Some(remaining) = Duration::from_millis(250).checked_sub(last.elapsed()) {
                ctx.request_repaint_after(remaining);
                return;
            }
            self.last_input_frame = None;
        }
        let snapshot =
            encode_dock(self.dock_before_focus.as_ref().unwrap_or(&self.dock)).unwrap_or_default();
        if snapshot != self.layout_snapshot {
            self.layout_snapshot = snapshot;
            self.layout_changed = Some(Instant::now());
        }
        if let Some(then) = self.layout_changed {
            if then.elapsed() > Duration::from_millis(750)
                && !ctx.input(|i| i.pointer.any_down())
                && !self
                    .native_windows
                    .values()
                    .any(|w| w.native.as_ref().is_some_and(Native::is_sizing))
            {
                // Coalesce splitter/window drags into one registered presentation command.
                let layout = encode_workspace(
                    self.dock_before_focus.as_ref().unwrap_or(&self.dock),
                    &self.editor.session.registry,
                );
                if let Ok(layout) = layout {
                    if self.editor.core("workspace.layout.apply",serde_json::json!({"layout":serde_json::from_str::<serde_json::Value>(&layout).unwrap()})) {
                        if self.editor.session.ui_effects.back().is_some_and(|v|v["id"]=="window.layout") { self.editor.session.ui_effects.pop_back(); }
                        self.editor.session.ui["windows.result"]=serde_json::json!({"status":"applied","operation":"layout"});
                        self.report_windows();
                    }
                }
                self.save_layout();
            } else {
                ctx.request_repaint_after(Duration::from_millis(800));
            }
        }
    }
    fn frame_ui(&mut self, ctx: &Context) {
        let frame_start = Instant::now();
        let prior_input = self.editor.session.drawing_performance.input_count();
        let mut diagnostics_changed = false;
        let contact = self.editor.backend_contact_stamp();
        if let Err(error) = self.editor.session.advance_replay_writer() {
            self.editor.reconcile_command_contact(contact);
            self.editor.tool_recall = Default::default();
            self.editor.sync_from_session();
            self.editor.status = error.to_string();
        }
        if !self.painting_active() || self.editor.session.ui.get("workspaces.actual").is_none() {
            self.report_workspaces();
        }
        self.editor.push_gui_parameters();
        self.editor.push_gui_view();
        let previous = self.editor.backend_contact_stamp();
        if let Some(server) = &self.action_server {
            if server.poll(&mut self.editor.session) > 0 {
                self.editor.reconcile_command_contact(previous);
                self.editor.sync_from_session();
                self.editor.status = "Ready to Paint".into();
            }
        }
        crate::i18n::set_language(self.editor.settings.ui.language);
        if let Some(errors) = self.editor.locales.as_ref().and_then(|l| l.poll()) {
            if !errors.is_empty() {
                self.editor.status = format!("Language Pack Not Loaded: {}", errors.join("; "));
            } else if self.editor.status.starts_with("Language Pack Not Loaded:") {
                self.editor.status = "Ready to Paint".into();
            }
            self.editor.workflow.fit();
            self.editor.nodes.fit();
            if let Some(palette) = &mut self.editor.palette {
                palette.refresh(&self.editor.settings.keys);
            }
            ctx.request_repaint();
        }
        if self.editor.locales.is_some() {
            ctx.request_repaint_after(Duration::from_millis(500));
        }
        if self.applied != self.editor.settings.ui {
            diagnostics_changed = true;
            if self.applied.language != self.editor.settings.ui.language {
                theme::fonts(ctx);
                self.editor.workflow.fit();
                self.editor.nodes.fit();
            }
            theme::apply(ctx, &self.editor.settings.ui);
            self.applied = self.editor.settings.ui.clone();
            ctx.request_repaint();
            if let Some(native) = &self.editor.native {
                let mut t = crate::ui::Theme::preset(if self.applied.theme == "graphite" {
                    2
                } else {
                    0
                });
                t.selected = u32::from_be_bytes([
                    0,
                    theme::Colors::new(&self.applied).border.r(),
                    theme::Colors::new(&self.applied).border.g(),
                    theme::Colors::new(&self.applied).border.b(),
                ]);
                native.appearance(t, self.applied.theme == "graphite");
            }
        }
        diagnostics_changed |=
            theme::sync_backdrop(ctx, &self.editor.settings.ui, self.editor.native.as_ref());
        if let Some(native) = &self.editor.native {
            let batch = native.drain_canvas_pen(&mut self.editor.packets);
            if self
                .dock
                .find_tab(&Panel::Canvas)
                .is_some_and(|(s, _, _)| s.is_main())
            {
                self.editor.note_pen_batch(batch);
            } else {
                self.editor.packets.clear();
            }
        }
        self.consume_ui_effects(ctx);
        if self.dock.find_tab(&Panel::Canvas).is_none() {
            self.editor.packets.clear();
            self.editor.brush_adjust = None;
            self.editor.symmetry_placement = None;
            self.editor.canvas = Rect::NOTHING;
            self.editor.image_rect = Rect::NOTHING;
        }
        self.editor.shortcuts(ctx);
        self.run_actions(ctx);
        self.editor.blocked = self.settings_open
            || self.editor.palette.is_some()
            || self.editor.new_open
            || self.editor.geometry.is_some()
            || self.editor.export_draft.is_some()
            || self.editor.transform.is_some()
            || self.editor.liquify.is_some()
            || self.editor.command_form.is_some()
            || self.replay.open;
        self.editor.contact_draft_allowed = self.editor.contact_draft_modal()
            && !self.settings_open
            && (self.editor.palette.is_none() || self.editor.command_palette_open())
            && !self.editor.new_open
            && self.editor.export_draft.is_none()
            && (self.editor.transform.is_none() || self.editor.guarded_transform_modal())
            && (self.editor.command_form.is_none() || self.editor.guarded_command_form())
            && !self.replay.open;
        if self.editor.blocked
            && !self.editor.contact_draft_allowed
            && self.editor.movement_gesture.is_some()
        {
            self.editor.finish_stroke();
        }
        self.editor.headers.clear();
        self.draw_shell(ctx);
        let a = self.editor.settings.ui.clone();
        let colors = theme::Colors::for_context(ctx, &a);
        if self.dock.translations.tab_context_menu.close_button != crate::i18n::text("Hide Window")
        {
            self.dock.translations.tab_context_menu.close_button =
                localize("Hide Window").into_owned();
        }
        if self.dock.translations.tab_context_menu.eject_button != crate::i18n::text("Float Window")
        {
            self.dock.translations.tab_context_menu.eject_button =
                localize("Float Window").into_owned();
        }
        let main_docking_bounds = ctx.available_rect();
        ctx.data_mut(|d| d.insert_temp(Id::new("native-group-main-bounds"), main_docking_bounds));
        // Render the main tree independently; detached trees belong to real OS viewports.
        let separate = !ctx.embed_viewports();
        let mut main = DockState::new(vec![]);
        if separate {
            std::mem::swap(main.main_surface_mut(), self.dock.main_surface_mut());
            main.translations = self.dock.translations.clone();
        }
        CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(colors.background)
                    .inner_margin(Margin::same(a.outer_padding as i8)),
            )
            .show(ctx, |ui| {
                // Card shadows are known only after layout; reserve their slot beneath the dock.
                let shadows = ui.painter().add(Shape::Noop);
                let style = native_windows::dock_style(ctx, &a);
                let can_float = self.dock.iter_surfaces().filter(|s| !s.is_empty()).count() < 32;
                DockArea::new(if separate { &mut main } else { &mut self.dock })
                    .id(Id::new("micopi-workspace"))
                    .style(style)
                    .draggable_tabs(false)
                    .show_close_buttons(false)
                    .show_leaf_close_all_buttons(false)
                    .show_leaf_collapse_buttons(false)
                    .show_inside(
                        ui,
                        &mut panels::Viewer {
                            editor: &mut self.editor,
                            can_float,
                            native: None,
                            single_leaf: false,
                            focused: self.dock_before_focus.is_some(),
                        },
                    );
                let radius = theme::card_radius(&a);
                let soft = Shadow {
                    offset: [0, 1],
                    blur: 6,
                    spread: 0,
                    color: colors.shadow.gamma_multiply(0.7),
                };
                let cards: Vec<Shape> = self
                    .editor
                    .headers
                    .values()
                    .map(|h| soft.as_shape(h.card, radius).into())
                    .collect();
                ui.painter().set(shadows, Shape::Vec(cards));
                let rects: Vec<Rect> = self.editor.headers.values().map(|h| h.card).collect();
                group_bar::splitter_handles(ui, &rects, &a);
                // The title mark and status dot align with the outermost card edge.
                if let Some(left) = self
                    .editor
                    .headers
                    .values()
                    .map(|h| h.card.left())
                    .min_by(f32::total_cmp)
                {
                    ctx.data_mut(|d| d.insert_temp(Id::new("workspace-card-left"), left));
                }
            });
        if separate {
            std::mem::swap(main.main_surface_mut(), self.dock.main_surface_mut());
            self.absorb_native_surfaces(main);
            self.render_native_windows(ctx);
        }
        let area = ctx.content_rect();
        let area_changed = ctx.data_mut(|data| {
            let key = Id::new("reported-plugin-window-area");
            let changed = data.get_temp::<Rect>(key) != Some(area);
            if changed {
                data.insert_temp(key, area);
            }
            changed
        });
        if self.editor.session.ui.get("windows.actual").is_none()
            || (self.layout_changed.is_some() && !self.painting_active())
            || area_changed
        {
            self.report_windows();
        }
        if diagnostics_changed || self.editor.session.desktop_diagnostics.is_none() {
            self.report_diagnostics();
        }
        self.settings_window(ctx);
        self.editor.plugin_command_window(ctx);
        self.replay_window(ctx);
        self.editor.palette_ui(ctx);
        self.new_document_window(ctx);
        self.editor.canvas_geometry_window(ctx);
        self.editor.export_window(ctx);
        self.editor.transform_window(ctx);
        self.editor.liquify_window(ctx);
        self.editor.selected_merge_window(ctx);
        self.run_actions(ctx);
        let framework_focused = ctx.input(|i| i.focused);
        if let Some(diagnostics) = self.editor.session.desktop_diagnostics.as_mut() {
            if diagnostics["framework_focused"].as_bool() != Some(framework_focused) {
                diagnostics["framework_focused"] = serde_json::json!(framework_focused);
            }
        }
        if !framework_focused
            && self.editor.input_owned
            && self
                .dock
                .find_tab(&Panel::Canvas)
                .is_some_and(|(s, _, _)| s.is_main())
        {
            self.editor.finish_stroke();
            self.editor.pen_active = false;
        }
        self.editor.release_command_sync();
        self.editor.push_gui_parameters();
        self.editor.push_gui_view();
        let timings = &mut self.editor.session.drawing_performance;
        if timings.input_count() != prior_input {
            let now = Instant::now();
            timings.input_ui.observe(now.duration_since(frame_start));
            self.last_input_frame = Some(now);
        }
    }
}
fn encode_dock(dock: &DockState<Panel>) -> Result<String, String> {
    // Runtime rectangles use infinity before their first layout. They are recomputed
    // every frame and must never be written as JSON nulls in a saved workspace.
    let mut saved = dock.clone();
    saved.translations = egui_dock::Translations::english();
    for (_, node) in saved.iter_all_nodes_mut() {
        match node {
            egui_dock::Node::Leaf(leaf) => {
                leaf.rect = Rect::ZERO;
                leaf.viewport = Rect::ZERO;
            }
            egui_dock::Node::Horizontal(split) | egui_dock::Node::Vertical(split) => {
                split.rect = Rect::ZERO
            }
            _ => {}
        }
    }
    serde_json::to_string_pretty(&saved).map_err(|e| e.to_string())
}
fn contributed_panel(p: &crate::plugins::PanelDefinition) -> Panel {
    match p.builtin.as_deref() {
        Some("canvas") => Panel::Canvas,
        Some("tools") => Panel::Tools,
        Some("tool_options") => Panel::ToolOptions,
        Some("color") => Panel::Color,
        Some("brush") => Panel::Brush,
        Some("navigator") => Panel::Navigator,
        Some("layers") => Panel::Layers,
        Some("nodes") => Panel::Nodes,
        Some("workflow") => Panel::Workflow,
        _ => Panel::Plugin(crate::plugins::panel_key(&p.id)),
    }
}
fn decode_workspace(text: &str) -> Option<(DockState<Panel>, Vec<String>)> {
    if text.len() > 1024 * 1024 {
        return None;
    }
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    if value.get("version").is_some_and(|v| v != 1) {
        return None;
    }
    let known = value
        .get("known_panels")
        .and_then(|v| serde_json::from_value::<Vec<String>>(v.clone()).ok())
        .unwrap_or_else(|| {
            ["color", "brush", "navigator", "layers"]
                .iter()
                .map(|s| s.to_string())
                .collect()
        });
    let dock: DockState<Panel> =
        serde_json::from_value(value.get("dock").unwrap_or(&value).clone()).ok()?;
    valid_dock(&dock).then_some((dock, known))
}
fn encode_workspace(
    dock: &DockState<Panel>,
    registry: &crate::plugins::Registry,
) -> Result<String, String> {
    let dock: serde_json::Value =
        serde_json::from_str(&encode_dock(dock)?).map_err(|e| e.to_string())?;
    serde_json::to_string_pretty(&serde_json::json!({"version":1,"dock":dock,"known_panels":registry.panels.keys().collect::<Vec<_>>()})).map_err(|e|e.to_string())
}
fn reconcile_plugins(
    dock: &mut DockState<Panel>,
    registry: &crate::plugins::Registry,
    known: Option<&[String]>,
) {
    if known.is_some_and(|ids| !ids.iter().any(|id| id == "toolbox"))
        && registry.panels.contains_key("toolbox")
    {
        // Upgrade the former broad left sidebar once; preserve closed/floating panels.
        for panel in [Panel::Color, Panel::Brush] {
            if let Some(location) = dock.find_tab(&panel).filter(|(s, _, _)| s.is_main()) {
                dock.remove_tab(location);
                if let Some((s, n, _)) = dock.find_tab(&Panel::Layers) {
                    dock.set_focused_node_and_surface((s, n));
                    dock.push_to_focused_leaf(panel);
                } else if dock.main_surface().is_empty() {
                    dock.push_to_first_leaf(panel);
                } else {
                    dock.main_surface_mut()
                        .split_right(NodeIndex::root(), 0.75, vec![panel]);
                }
            }
        }
        if dock.find_tab(&Panel::Tools).is_none() {
            if dock.main_surface().is_empty() {
                dock.push_to_first_leaf(Panel::Tools);
            } else {
                dock.main_surface_mut()
                    .split_above(NodeIndex::root(), 0.15, vec![Panel::Tools]);
            }
        }
    }
    // Tool options split out of the Tools window; give older layouts the new panel once.
    if known.is_some_and(|ids| !ids.iter().any(|id| id == "tool-options"))
        && registry.panels.contains_key("tool-options")
        && dock.find_tab(&Panel::ToolOptions).is_none()
    {
        if let Some((s, n, _)) = dock.find_tab(&Panel::Tools) {
            dock[s].split_right(n, 0.3, vec![Panel::ToolOptions]);
        } else if dock.main_surface().is_empty() {
            dock.push_to_first_leaf(Panel::ToolOptions);
        } else {
            dock.main_surface_mut()
                .split_above(NodeIndex::root(), 0.12, vec![Panel::ToolOptions]);
        }
    }
    let panels: Vec<_> = registry.panels.values().map(contributed_panel).collect();
    let remove: Vec<_> = dock
        .iter_all_tabs()
        .map(|(_, p)| *p)
        .filter(|p| !panels.contains(p))
        .collect();
    for p in remove {
        if let Some(location) = dock.find_tab(&p) {
            dock.remove_tab(location);
        }
    }
    for definition in registry.panels.values() {
        let panel = contributed_panel(definition);
        let new = known.is_none_or(|ids| !ids.contains(&definition.id));
        if new
            && !matches!(panel, Panel::Nodes | Panel::Workflow)
            && dock.find_tab(&panel).is_none()
        {
            if let Some((surface, node, _)) = dock.find_tab(&Panel::Layers) {
                let active = match &dock[surface][node] {
                    egui_dock::Node::Leaf(leaf) => Some(leaf.active),
                    _ => None,
                };
                dock.set_focused_node_and_surface((surface, node));
                dock.push_to_focused_leaf(panel);
                if let Some(active) = active {
                    dock.set_active_tab((surface, node, active));
                }
            } else {
                dock.push_to_focused_leaf(panel);
            }
        }
    }
}
fn valid_dock(dock: &DockState<Panel>) -> bool {
    if !matches!(
        dock.iter_surfaces().next(),
        Some(egui_dock::Surface::Main(_))
    ) || dock.iter_surfaces().count() > 32
    {
        return false;
    }
    for surface in dock.iter_surfaces() {
        if surface.is_empty() {
            continue;
        }
        let nodes: Vec<_> = surface.iter_nodes().collect();
        if nodes.is_empty() && matches!(surface, egui_dock::Surface::Main(_)) {
            continue;
        }
        if nodes.is_empty() || nodes.len() > 128 {
            return false;
        }
        let mut todo = vec![0];
        let mut visited = vec![false; nodes.len()];
        while let Some(index) = todo.pop() {
            if index >= nodes.len() || visited[index] {
                return false;
            }
            visited[index] = true;
            match nodes[index] {
                egui_dock::Node::Leaf(leaf) => {
                    if leaf.tabs.is_empty()
                        || leaf.active.0 >= leaf.tabs.len()
                        || !leaf.scroll.is_finite()
                    {
                        return false;
                    }
                }
                egui_dock::Node::Horizontal(split) | egui_dock::Node::Vertical(split) => {
                    if !split.fraction.is_finite() || !(0.0..=1.0).contains(&split.fraction) {
                        return false;
                    }
                    todo.extend([index * 2 + 1, index * 2 + 2]);
                }
                egui_dock::Node::Empty => return false,
            }
        }
        if nodes
            .iter()
            .enumerate()
            .any(|(i, node)| !visited[i] && !matches!(node, egui_dock::Node::Empty))
        {
            return false;
        }
    }
    let tabs: Vec<_> = dock.iter_all_tabs().map(|(_, p)| *p).collect();
    tabs.iter().filter(|p| **p == Panel::Canvas).count() <= 1
        && tabs.len() <= 128
        && tabs.iter().enumerate().all(|(i, p)| !tabs[..i].contains(p))
}
impl eframe::App for Studio {
    fn clear_color(&self, _visuals: &Visuals) -> [f32; 4] {
        [0.; 4]
    }
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.poll_captures(ctx);
        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_close {
            if self.editor.session.doc.dirty {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                self.editor.actions.push(Action::UiCommand(19999));
            } else {
                self.save_layout();
                let _ = self.editor.workspace.save(
                    &self
                        .editor
                        .settings
                        .path
                        .with_file_name("MiCoPi.workspace.ini"),
                );
            }
        }
        self.frame_ui(ctx);
        if self.editor.session.replay_writer_busy() {
            // Also publish or report failure when the pen is held motionless.
            ctx.request_repaint_after(Duration::from_millis(16));
        }
        self.checkpoint_layout(ctx);
        let name = self
            .editor
            .session
            .file
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| crate::i18n::text("Untitled").into());
        let title = format!(
            "{}{} — MiCoPi",
            if self.editor.session.doc.dirty {
                "* "
            } else {
                ""
            },
            name
        );
        if self.title != title {
            self.title = title.clone();
            ctx.send_viewport_cmd(ViewportCommand::Title(title));
        }
        if self.preview.is_some() {
            self.preview_frames += 1;
            if self.preview_frames >= 8 && !self.screenshot_requested {
                self.request_preview_capture(ctx);
                self.screenshot_requested = true;
            }
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.editor.finish_stroke();
        let _ = self.editor.session.replay_flush(true, None);
        self.save_layout();
        let _ = self.editor.workspace.save(
            &self
                .editor
                .settings
                .path
                .with_file_name("MiCoPi.workspace.ini"),
        );
    }
}
pub fn run() -> eframe::Result {
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Glow,
        viewport: ViewportBuilder::default()
            .with_title("MiCoPi")
            .with_inner_size([1360., 920.])
            .with_min_inner_size([960., 680.])
            .with_decorations(false)
            .with_transparent(true),
        ..Default::default()
    };
    eframe::run_native(
        "MiCoPi",
        options,
        Box::new(|cc| Ok(Box::new(Studio::new(cc)))),
    )
}

#[cfg(test)]
mod clipboard_presentation_tests {
    use super::*;
    struct PartialClipboard;
    impl crate::platform::clipboard::SystemClipboard for PartialClipboard {
        fn status(&self) -> Result<serde_json::Value, String> {
            unreachable!()
        }
        fn read(&self) -> Result<crate::platform::clipboard::ReadImage, String> {
            unreachable!()
        }
        fn write(
            &self,
            _: &crate::platform::clipboard::View<'_>,
            _: &[u8],
        ) -> Result<serde_json::Value, String> {
            Ok(
                serde_json::json!({"scope":"windows","png":true,"dibv5":false,"origin_metadata":false,"warnings":["fixture fallback unavailable"]}),
            )
        }
    }
    #[test]
    fn successful_primary_copy_surfaces_optional_publication_warnings() {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("target/test-output/clipboard-presentation/settings.json");
        let mut editor = Editor::new(path, None);
        editor.session.registry = crate::plugins::Registry::load(
            &std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("plugins"),
        )
        .unwrap();
        editor.session.system_clipboard = Some(Box::new(PartialClipboard));
        assert!(editor.core("canvas.new", serde_json::json!({"width":2,"height":2})));
        assert!(editor.core("clipboard.system_copy", serde_json::json!({})));
        assert!(editor.session.clipboard.is_some());
        assert_eq!(
            editor.status,
            "Clipboard updated; optional formats were unavailable"
        );
        let journal = editor.session.replay_journal(false).unwrap();
        let last = journal.entries.len() - 1;
        let event = journal.events(last, 1).unwrap();
        assert_eq!(
            event["events"][0]["source"]["context"]["system"]["publication"]["warnings"][0],
            "fixture fallback unavailable"
        );
    }
}

#[cfg(test)]
mod canvas_geometry_command_tests;
