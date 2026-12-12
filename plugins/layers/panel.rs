use super::panels::{icon_button, parameter};
use super::*;
use crate::engine::document::LayerColor;
use serde_json::{json, Value};
use std::{hash::Hasher, sync::Arc};

#[path = "arrangement.rs"]
mod arrangement;

#[path = "groups.rs"]
mod groups;
#[path = "links.rs"]
mod links;
#[path = "masks.rs"]
mod masks;
#[path = "merge_selected.rs"]
mod merge_selected;
#[cfg(test)]
#[path = "painted_pixel_tests.rs"]
mod painted_pixel_tests;
#[path = "painted_pixels.rs"]
mod painted_pixels;
#[path = "reorder.rs"]
pub(super) mod reorder;
#[path = "search.rs"]
mod search;
#[path = "target_picker.rs"]
mod target_picker;
#[path = "text_focus.rs"]
mod text_focus;
#[cfg(test)]
#[path = "text_focus_tests.rs"]
mod text_focus_tests;
pub(in crate::desktop) use merge_selected::SelectedMergeDraft;

/// Keep row interaction and layout independent of thumbnail visibility.
fn paint_thumbnail(ui: &Ui, rect: Rect, mut sample: impl FnMut(usize, usize) -> Option<Color32>) {
    if !ui.is_rect_visible(rect) {
        return;
    }
    let mut mesh = egui::Mesh::default();
    let size = rect.size() / 16.;
    for y in 0..16 {
        for x in 0..16 {
            if let Some(color) = sample(x, y) {
                let min = rect.min + vec2(x as f32 * size.x, y as f32 * size.y);
                mesh.add_colored_rect(Rect::from_min_size(min, size), color);
            }
        }
    }
    if !mesh.indices.is_empty() {
        ui.painter().add(Shape::mesh(mesh));
    }
}

#[cfg(test)]
#[test]
fn clipped_thumbnails_skip_all_samples_and_partially_visible_rows_still_paint() {
    let ctx = Context::default();
    let _ = ctx.run(RawInput::default(), |ctx| {
        CentralPanel::default().show(ctx, |ui| {
            let clip = Rect::from_min_size(pos2(20., 20.), vec2(100., 100.));
            ui.set_clip_rect(clip);
            let thumb = |y| Rect::from_min_size(pos2(30., y), vec2(24., 24.));
            paint_thumbnail(ui, thumb(130.), |_, _| panic!("sampled a clipped row"));
            let mut count = 0;
            paint_thumbnail(ui, thumb(110.), |_, _| {
                count += 1;
                Some(Color32::WHITE)
            });
            assert_eq!(count, 256);
        });
    });
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum LockFilter {
    #[default]
    Any,
    Locked,
    Unlocked,
    Pixels,
    Position,
    Transparency,
}
impl LockFilter {
    const ALL: [Self; 6] = [
        Self::Any,
        Self::Locked,
        Self::Unlocked,
        Self::Pixels,
        Self::Position,
        Self::Transparency,
    ];
    fn title(self) -> &'static str {
        match self {
            Self::Any => "Any Lock",
            Self::Locked => "Locked Layers",
            Self::Unlocked => "Unlocked Layers",
            Self::Pixels => "Pixel Locked",
            Self::Position => "Position Locked",
            Self::Transparency => "Transparency Locked",
        }
    }
}
#[derive(Clone, Default, PartialEq, Eq)]
struct LayerFilter {
    query: String,
    color: Option<LayerColor>,
    visible: Option<bool>,
    selected: Option<bool>,
    lock: LockFilter,
}
impl LayerFilter {
    fn key(identity: u64) -> Id {
        Id::new(("layer-filter", identity))
    }
    fn active(&self) -> bool {
        !self.query.is_empty()
            || self.color.is_some()
            || self.visible.is_some()
            || self.selected.is_some()
            || self.lock != LockFilter::Any
    }
    fn args(&self) -> Value {
        let mut args = json!({});
        if !self.query.is_empty() {
            args["query"] = json!(self.query);
        }
        if let Some(color) = self.color {
            args["color_label"] = json!(color);
        }
        if let Some(visible) = self.visible {
            args["visible"] = json!(visible);
        }
        if let Some(selected) = self.selected {
            args["selected"] = json!(selected);
        }
        match self.lock {
            LockFilter::Any => {}
            LockFilter::Locked => args["locked"] = json!(true),
            LockFilter::Unlocked => args["locked"] = json!(false),
            LockFilter::Pixels => args["pixel_locked"] = json!(true),
            LockFilter::Position => args["position_locked"] = json!(true),
            LockFilter::Transparency => args["alpha_locked"] = json!(true),
        }
        args
    }
}
#[derive(Clone)]
struct LayerQueryCache {
    filter: LayerFilter,
    metadata: u64,
    rows: Result<Arc<[usize]>, String>,
}
fn layer_fingerprint(editor: &Editor) -> u64 {
    let doc = &editor.session.doc;
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    hash.write_u64(doc.identity);
    hash.write_usize(doc.active);
    hash.write_usize(doc.layers.len());
    for (i, layer) in doc.layers.iter().enumerate() {
        hash.write_u64(doc.layer_id(i));
        let name = doc.custom_layer_name(i).as_bytes();
        hash.write_usize(name.len());
        hash.write(name);
        for value in [
            layer.visible as u8,
            layer.opacity,
            layer.mode as u8,
            doc.alpha_locked(i) as u8,
            doc.pixel_locked(i) as u8,
            doc.position_locked(i) as u8,
            doc.color_label(i) as u8,
            doc.layer_selected(i) as u8,
        ] {
            hash.write_u8(value);
        }
    }
    hash.finish()
}
#[derive(Clone)]
struct LayerAnchor {
    id: u64,
    active: u64,
    selected: Vec<u64>,
}
fn layer_anchor_key(identity: u64) -> Id {
    Id::new(("layer-selection-anchor", identity))
}
fn batch_action(command: &str, ids: &[u64], mut args: Value) -> crate::application::Action {
    if let Some(args) = args.as_object_mut() {
        args.remove("layer_id");
        args.remove("index");
    }
    crate::application::Action::new(
        "layer.batch",
        json!({"action":command,"layer_ids":ids,"args":args}),
    )
}
fn pending_name_draft(action: &crate::application::Action) -> bool {
    action.action == "layer.rename"
        || (action.action == "group.set"
            && action.args.get("name").is_some()
            && action.args.as_object().is_some_and(|args| {
                args.keys()
                    .all(|key| matches!(key.as_str(), "group_id" | "name"))
            }))
}
fn property_action(ids: &[u64], mut args: Value) -> Option<crate::application::Action> {
    if args.as_object().is_none_or(|args| args.is_empty()) {
        return None;
    }
    Some(if ids.len() > 1 {
        batch_action("layer.set", ids, args)
    } else {
        args["layer_id"] = json!(ids[0]);
        crate::application::Action::new("layer.set", args)
    })
}
#[derive(Clone, Copy, PartialEq, Eq)]
struct LayerProperties {
    alpha: bool,
    pixels: bool,
    position: bool,
    color: LayerColor,
}
impl LayerProperties {
    fn read(editor: &Editor, index: usize) -> Self {
        let doc = &editor.session.doc;
        Self {
            alpha: doc.alpha_locked(index),
            pixels: doc.pixel_locked(index),
            position: doc.position_locked(index),
            color: doc.color_label(index),
        }
    }
    #[cfg(test)]
    fn action(self, before: Self, id: u64) -> Option<crate::application::Action> {
        (self != before).then(|| crate::application::Action::new("layer.set", json!({"layer_id":id,
            "alpha_locked":self.alpha,"pixel_locked":self.pixels,"position_locked":self.position,"color_label":self.color})))
    }
}
fn label_color(color: LayerColor) -> Option<Color32> {
    Some(theme::rgb(match color {
        LayerColor::None => return None,
        LayerColor::Red => 0xe996a0,
        LayerColor::Orange => 0xe5b186,
        LayerColor::Yellow => 0xd9cc85,
        LayerColor::Green => 0x9ac8aa,
        LayerColor::Blue => 0x94b9e6,
        LayerColor::Violet => 0xb6a2dc,
        LayerColor::Gray => 0xa3a0aa,
    }))
}
fn layer_icon_side(a: &crate::configuration::Appearance) -> f32 {
    a.control_height.max(a.icon_size + a.panel_padding * 1.5)
}
fn layer_icon_button(
    a: &crate::configuration::Appearance,
    icon: char,
    selected: bool,
) -> Button<'static> {
    Button::new(theme::icon(icon, a.icon_size))
        .min_size(Vec2::splat(layer_icon_side(a)))
        .selected(selected)
        .frame_when_inactive(selected)
}
fn color_label_text(ui: &Ui, color: LayerColor) -> RichText {
    let text = ui.visuals().text_color();
    let tint = label_color(color)
        .map(|color| {
            if ui.visuals().dark_mode {
                color
            } else {
                color.lerp_to_gamma(text, 0.55)
            }
        })
        .unwrap_or(text);
    RichText::new(localize(color.title())).color(tint)
}
pub(in crate::desktop) fn layer_text(
    ui: &Ui,
    text: String,
    rect: Rect,
    font: FontId,
    color: Color32,
) {
    if rect.width() <= 0. {
        return;
    }
    let galley = WidgetText::from(RichText::new(text).font(font)).into_galley(
        ui,
        Some(TextWrapMode::Truncate),
        rect.width(),
        TextStyle::Body,
    );
    ui.painter()
        .with_clip_rect(ui.clip_rect().intersect(rect))
        .galley(
            pos2(rect.left(), rect.center().y - galley.size().y * 0.5),
            galley,
            color,
        );
}
impl Editor {
    fn layer_row_selection(
        &mut self,
        ctx: &Context,
        clicked: u64,
        visible: &[usize],
        modifiers: Modifiers,
    ) -> bool {
        let selected = self.session.doc.selected_layer_ids();
        let active = self.session.doc.layer_id(self.session.doc.active);
        let key = layer_anchor_key(self.session.doc.identity);
        let prior = ctx.data_mut(|data| data.get_temp::<LayerAnchor>(key));
        let visible_ids: Vec<_> = visible
            .iter()
            .map(|&i| self.session.doc.layer_id(i))
            .collect();
        let anchor = prior
            .filter(|anchor| {
                anchor.selected == selected
                    && anchor.active == active
                    && visible_ids.contains(&anchor.id)
            })
            .map(|anchor| anchor.id)
            .unwrap_or_else(|| {
                if visible_ids.contains(&active) {
                    active
                } else {
                    clicked
                }
            });
        let mut ids = selected.clone();
        let mut next_active = clicked;
        let mut next_anchor = clicked;
        if modifiers.shift {
            let Some(start) = visible_ids.iter().position(|id| *id == anchor) else {
                return false;
            };
            let Some(end) = visible_ids.iter().position(|id| *id == clicked) else {
                return false;
            };
            if !modifiers.ctrl {
                ids.clear();
            }
            for &id in &visible_ids[start.min(end)..=start.max(end)] {
                if !ids.contains(&id) {
                    ids.push(id);
                }
            }
            next_anchor = anchor;
        } else if modifiers.ctrl {
            if let Some(position) = ids.iter().position(|id| *id == clicked) {
                if ids.len() == 1 {
                    return true;
                }
                ids.remove(position);
                next_active = if active != clicked {
                    active
                } else {
                    let clicked_index = self.session.doc.layer_index(clicked).unwrap();
                    *ids.iter()
                        .min_by_key(|id| {
                            let i = self.session.doc.layer_index(**id).unwrap();
                            (i.abs_diff(clicked_index), i)
                        })
                        .unwrap()
                };
                next_anchor = next_active;
            } else {
                ids.push(clicked);
            }
        } else {
            ids = vec![clicked];
        }
        if self.input_owned || self.drawing || self.panning.is_some() {
            self.finish_stroke();
        }
        let revision = self.session.revision;
        let success = self.core_at_revision(
            "layer.selection.set",
            json!({"layer_ids":ids,"active_layer_id":next_active}),
            Some(revision),
        );
        if success {
            ctx.data_mut(|data| {
                data.insert_temp(
                    key,
                    LayerAnchor {
                        id: next_anchor,
                        active: self.session.doc.layer_id(self.session.doc.active),
                        selected: self.session.doc.selected_layer_ids(),
                    },
                )
            });
        }
        success
    }
    #[cfg(test)]
    fn dispatch_layer_pending(&mut self, pending: Vec<crate::application::Action>) {
        self.dispatch_layer_pending_ui(pending, None);
    }
    fn dispatch_layer_pending_ui(
        &mut self,
        pending: Vec<crate::application::Action>,
        ctx: Option<&Context>,
    ) {
        // A lost-focus name draft can precede a panel operation or a separately
        // queued menu command. Keep that draft inert while shared admission is
        // pending, or while a guarded argument dialog owns only a local draft.
        let active_contact =
            self.session.stroke.active() || self.session.pointer_checkpoint.is_some();
        let guarded_pending = pending.iter().find(|action| {
            !pending_name_draft(action)
                && self
                    .session
                    .registry
                    .command_contact_policy(&action.action)
                    .preserves_contact()
        });
        let local_input =
            active_contact || self.input_owned || self.drawing || self.panning.is_some();
        let defer_names = self.command_palette_open()
            || self.guarded_command_form()
            || ctx.is_some_and(|ctx| self.arrangement_menu_open(ctx))
            || local_input && ctx.is_some_and(|ctx| self.focused_adjustment_ui(ctx).is_some())
            || (local_input
                && (guarded_pending.is_some()
                    || self
                        .actions
                        .iter()
                        .any(|action| self.contact_guarded_ui_action(*action))
                    || self.contact_draft_modal()));
        if defer_names {
            if let Some(ctx) = ctx {
                for draft in &pending {
                    if draft.action == "layer.rename" {
                        let id = draft.args["layer_id"].as_u64().or_else(|| {
                            let index = draft.args["index"]
                                .as_u64()
                                .map_or(self.session.doc.active, |index| index as usize);
                            (index < self.session.doc.layers.len())
                                .then(|| self.session.doc.layer_id(index))
                        });
                        if let (Some(id), Some(name)) = (id, draft.args["name"].as_str()) {
                            self.remember_layer_draft(ctx, id, name);
                        }
                    }
                }
            }
        }
        if guarded_pending.is_some() {
            self.command_sync_suspended = true;
        }
        if active_contact {
            if let Some(action) = guarded_pending {
                self.core_at_revision(
                    &action.action,
                    action.args.clone(),
                    action.expected_revision,
                );
                self.release_command_sync();
                return;
            }
        }
        for mut action in pending {
            if defer_names && pending_name_draft(&action) {
                continue;
            }
            let property_args = if action.action == "layer.set" {
                Some(&action.args)
            } else if action.action == "layer.batch" && action.args["action"] == "layer.set" {
                action.args.get("args")
            } else {
                None
            };
            let unsupported_blend = property_args
                .and_then(|args| args.get("blend_mode"))
                .and_then(|mode| {
                    serde_json::from_value::<crate::engine::graph::BlendMode>(mode.clone()).ok()
                })
                .is_some_and(|mode| {
                    mode as u32 >= 8
                        && !super::blend_modes::allows(
                            super::blend_modes::supported(&self.session.doc),
                            mode,
                        )
                });
            let requires_idle = action.action.starts_with("group.")
                || action.action.starts_with("mask.")
                || action.action.starts_with("adjustment.")
                || matches!(
                    action.action.as_str(),
                    "layer.duplicate"
                        | "layer.delete"
                        | "layer.batch"
                        | "layer.merge"
                        | "layer.merge_selected"
                        | "layer.merge_selected.open"
                )
                || action.action == "layer.merge_visible" && self.session.doc.has_groups()
                || unsupported_blend;
            if !requires_idle
                && !self
                    .session
                    .registry
                    .command_contact_policy(&action.action)
                    .preserves_contact()
                && (self.input_owned || self.drawing || self.panning.is_some())
            {
                self.finish_stroke();
            }
            // A pending active-name commit may precede this explicit batch.
            // Capture its guard at dispatch, after the preceding local action.
            if action.action == "layer.batch" && action.expected_revision.is_none() {
                action.expected_revision = Some(self.session.revision);
            }
            let focus_result = matches!(
                action.action.as_str(),
                "layer.merge" | "layer.merge_selected"
            ) || (action.action == "layer.add"
                && action.args.get("below_layer_id").is_some());
            let success = if action.action.starts_with("adjustment.") {
                if let Some(ctx) = ctx {
                    self.dispatch_adjustment_ui(ctx, action)
                } else {
                    self.core_at_revision(&action.action, action.args, action.expected_revision)
                }
            } else if action.action.starts_with("group.") {
                if let Some(ctx) = ctx {
                    self.dispatch_group_ui(ctx, action)
                } else {
                    self.core_at_revision(&action.action, action.args, action.expected_revision)
                }
            } else {
                self.core_at_revision(&action.action, action.args, action.expected_revision)
            };
            if !success {
                break;
            }
            if focus_result {
                if let Some(ctx) = ctx {
                    self.focus_group_ui(ctx, None);
                }
                self.sync_from_session();
            }
        }
        self.release_command_sync();
    }
    fn filtered_layer_indices(&mut self, filter: &LayerFilter) -> Result<Vec<usize>, String> {
        let response = self
            .session
            .apply(crate::application::Action::new(
                "layer.query",
                filter.args(),
            ))
            .map_err(|error| error.message)?;
        let rows = response["result"]["layers"]
            .as_array()
            .ok_or("Invalid layer query result")?;
        rows.iter()
            .map(|row| {
                let index = row["index"].as_u64().ok_or("Invalid layer query result")? as usize;
                if index >= self.session.doc.layers.len()
                    || row["id"].as_u64() != Some(self.session.doc.layer_id(index))
                {
                    return Err("Invalid layer query result".into());
                }
                Ok(index)
            })
            .collect()
    }
    fn cached_layer_indices(
        &mut self,
        ctx: &Context,
        filter: &LayerFilter,
    ) -> Result<Arc<[usize]>, String> {
        let key = Id::new(("layer-query-cache", self.session.doc.identity));
        let metadata = layer_fingerprint(self);
        if let Some(cache) = ctx.data_mut(|d| d.get_temp::<Arc<LayerQueryCache>>(key)) {
            if cache.filter == *filter && cache.metadata == metadata {
                return cache.rows.clone();
            }
        }
        let rows = self.filtered_layer_indices(filter).map(Arc::from);
        ctx.data_mut(|d| {
            d.insert_temp(
                key,
                Arc::new(LayerQueryCache {
                    filter: filter.clone(),
                    metadata,
                    rows: rows.clone(),
                }),
            )
        });
        rows
    }
    fn layer_filters_ui(&mut self, ui: &mut Ui) -> Arc<[usize]> {
        let mut jump = false;
        let key = LayerFilter::key(self.session.doc.identity);
        let mut filter = ui
            .data_mut(|d| d.get_temp::<LayerFilter>(key))
            .unwrap_or_default();
        let a = &self.settings.ui;
        ui.horizontal(|ui| {
            let filter_width = layer_icon_side(a);
            let width =
                (ui.available_width() - filter_width - a.item_spacing).max(a.control_height);
            let id = text_focus::search_key(self.session.doc.identity);
            let focus = self.prepare_layer_field(ui, id, &filter.query);
            let response = ui
                .add_sized(
                    [width, a.control_height],
                    TextEdit::singleline(&mut filter.query)
                        .id(id)
                        .char_limit(512)
                        .desired_width(width)
                        .hint_text(crate::i18n::text("Find Layers")),
                )
                .on_hover_text(tr(
                    "Enter goes to the first match. Esc clears the search text.",
                ));
            if focus {
                response.scroll_to_me(Some(Align::Center));
            }
            if response.changed() {
                filter.sanitize_query();
            }
            if text_focus::field_key(ui, &response, Key::Escape) {
                filter.query.clear();
                response.surrender_focus();
            } else if response.lost_focus() && text_focus::field_key(ui, &response, Key::Enter) {
                jump = true;
            }
            egui::containers::menu::MenuButton::from_button(layer_icon_button(
                a,
                '\u{e152}',
                filter.active(),
            ))
            .ui(ui, |ui| {
                ui.label(tr("Filter Layers"));
                ui.add_space(a.item_spacing);
                ComboBox::from_id_salt("layer-filter-color")
                    .selected_text(
                        filter
                            .color
                            .map(|c| localize(c.title()))
                            .unwrap_or_else(|| localize("Any Color")),
                    )
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut filter.color, None, tr("Any Color"));
                        for color in LayerColor::ALL {
                            ui.selectable_value(&mut filter.color, Some(color), tr(color.title()));
                        }
                    });
                ComboBox::from_id_salt("layer-filter-visibility")
                    .selected_text(tr(match filter.visible {
                        None => "Any Visibility",
                        Some(true) => "Visible Layers",
                        Some(false) => "Hidden Layers",
                    }))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut filter.visible, None, tr("Any Visibility"));
                        ui.selectable_value(&mut filter.visible, Some(true), tr("Visible Layers"));
                        ui.selectable_value(&mut filter.visible, Some(false), tr("Hidden Layers"));
                    });
                ComboBox::from_id_salt("layer-filter-selected")
                    .selected_text(tr(match filter.selected {
                        None => "Any Selection",
                        Some(true) => "Selected Layers",
                        Some(false) => "Unselected Layers",
                    }))
                    .show_ui(ui, |ui| {
                        for (value, title) in [
                            (None, "Any Selection"),
                            (Some(true), "Selected Layers"),
                            (Some(false), "Unselected Layers"),
                        ] {
                            ui.selectable_value(&mut filter.selected, value, tr(title));
                        }
                    });
                ComboBox::from_id_salt("layer-filter-lock")
                    .selected_text(tr(filter.lock.title()))
                    .show_ui(ui, |ui| {
                        for lock in LockFilter::ALL {
                            ui.selectable_value(&mut filter.lock, lock, tr(lock.title()));
                        }
                    });
                if ui
                    .add_enabled(filter.active(), Button::new(tr("Clear Filters")))
                    .clicked()
                {
                    filter = LayerFilter::default();
                    ui.close();
                }
            })
            .0
            .on_hover_text(tr("Filter Layers"));
        });
        let queried_filter = filter.clone();
        let result = self.layer_search_rows(ui.ctx(), &filter);
        let mut selection_changed = false;
        match &result {
            Ok(search::SearchRows { rows, groups }) => {
                let matches = groups
                    .as_ref()
                    .map_or(rows.as_ref(), |data| data.matched_layers.as_slice());
                let selected = (0..self.session.doc.layers.len())
                    .filter(|&i| self.session.doc.layer_selected(i))
                    .count();
                let outside = (0..self.session.doc.layers.len())
                    .filter(|&i| self.session.doc.layer_selected(i) && !matches.contains(&i))
                    .count();
                if selected > 1 {
                    ui.weak(tr(format!("{} selected", selected)));
                }
                if outside > 0 {
                    ui.weak(tr(format!("{} selected outside this filter", outside)));
                }
                if filter.active() {
                    if let Some(data) = groups {
                        if self.session.doc.has_adjustments() {
                            ui.weak(crate::i18n::text("Matches: {layers} layers, {groups} groups, {adjustments} adjustments.")
                                    .replace("{layers}",&data.matched_layers.len().to_string()).replace("{groups}",&data.matched_groups.to_string()).replace("{adjustments}",&data.matched_adjustments.to_string()));
                        } else {
                            ui.weak(tr(format!(
                                "{} layers and {} groups match",
                                data.matched_layers.len(),
                                data.matched_groups
                            )));
                        }
                    } else {
                        ui.weak(tr(format!(
                            "{} of {} layers",
                            rows.len(),
                            self.session.doc.layers.len()
                        )));
                    }
                    if !matches.contains(&self.session.doc.active) {
                        ui.weak(tr("Active layer is outside this filter."));
                    }
                    selection_changed = self.layer_match_buttons(ui, matches, &mut filter);
                    if jump && filter == queried_filter {
                        selection_changed |=
                            self.jump_to_layer_match(ui.ctx(), rows, groups.as_deref());
                    }
                }
            }
            Err(error) => {
                ui.colored_label(ui.visuals().warn_fg_color, localize(error));
            }
        }
        ui.data_mut(|d| d.insert_temp(key, filter.clone()));
        let current = if selection_changed || filter != queried_filter {
            self.layer_search_rows(ui.ctx(), &filter)
        } else {
            result
        };
        current.map(|data| data.rows).unwrap_or_default()
    }
    fn layer_menu(&self, ui: &mut Ui, index: usize) -> Option<crate::application::Action> {
        use crate::application::Action;
        let mut action = None;
        let id = self.session.doc.layer_id(index);
        let pinned = self.session.line_art_reference() == Some(id);
        for (pin, label, tip) in [
            (
                false,
                "New Layer Below",
                "Add a blank layer directly below this layer in the same group.",
            ),
            (
                true,
                "New Flats Layer",
                "Use this layer as line art and add a blank layer underneath.",
            ),
        ] {
            if ui
                .add_enabled(
                    !self.backend_contact_active() && self.session.doc.can_add_layer(),
                    Button::new(tr(label)),
                )
                .on_hover_text(tr(tip))
                .clicked()
            {
                action = Some(Action::new(
                    "layer.add",
                    json!({"below_layer_id":id, "pin_line_art":pin}),
                ));
                ui.close();
            }
        }
        if ui
            .add_enabled(
                !self.backend_contact_active(),
                Button::new(tr(if pinned {
                    "Clear Line Art Reference"
                } else {
                    "Use as Line Art"
                })),
            )
            .on_hover_text(tr(
                "Use this layer for Fill and Magic Wand without switching the painting layer.",
            ))
            .clicked()
        {
            action = Some(if pinned {
                Action::new("painting.reference.clear", json!({}))
            } else {
                Action::new("painting.reference.set", json!({"layer_id":id}))
            });
            ui.close();
        }
        let count = self.session.doc.layers.len();
        let targets = if self.session.doc.layer_selected(index) {
            self.session.doc.selected_layer_ids()
        } else {
            vec![id]
        };
        let indices: Vec<_> = targets
            .iter()
            .map(|id| self.session.doc.layer_index(*id).unwrap())
            .collect();
        let multi = targets.len() > 1;
        if let Some(select) = self.painted_pixel_button(
            ui,
            if multi {
                "Select Pixels from Selected Layers"
            } else {
                "Select Painted Pixels"
            },
            &targets,
        ) {
            action = Some(select);
        }
        let lowest = *indices.iter().min().unwrap();
        let remaining = count - targets.len();
        let grouped = self.session.doc.has_mixed_stack();
        let group_up = if grouped {
            self.group_sibling_move_ui(&targets, true)
        } else {
            None
        };
        let group_down = if grouped {
            self.group_sibling_move_ui(&targets, false)
        } else {
            None
        };
        let pixels = indices.iter().any(|&i| self.session.doc.pixel_locked(i));
        let position = indices.iter().any(|&i| self.session.doc.position_locked(i));
        if self
            .session
            .registry
            .actions
            .contains_key("canvas.liquify.open")
        {
            if let Some(open) = self.liquify_target_button(ui, "Multi-layer Liquify…", &targets) {
                action = Some(open);
            }
            if let Ok(linked) = self.session.doc.linked_layer_ids(id) {
                if linked.len() > 1
                    && (linked.len() != targets.len()
                        || linked.iter().any(|id| !targets.contains(id)))
                {
                    if let Some(open) =
                        self.liquify_target_button(ui, "Liquify Linked Layers…", &linked)
                    {
                        action = Some(open);
                    }
                }
            }
        }
        if multi {
            ui.weak(tr(format!("{} selected", targets.len())));
            for (visible, title) in [
                (true, "Show Selected Layers"),
                (false, "Hide Selected Layers"),
            ] {
                if ui.button(tr(title)).clicked() {
                    action = property_action(&targets, json!({ "visible": visible }));
                    ui.close();
                }
            }
            if ui
                .add_enabled(
                    !pixels && indices.iter().all(|&i| !self.session.doc.alpha_locked(i)),
                    Button::new(tr("Clear Selected Layers")),
                )
                .clicked()
            {
                action = Some(batch_action("layer.clear", &targets, json!({})));
                ui.close();
            }
            ui.separator();
        }
        let protected = |i| self.session.doc.alpha_locked(i) || self.session.doc.pixel_locked(i);
        let visible: Vec<_> = (0..count)
            .filter(|&i| self.session.doc.layer_visible(i))
            .collect();
        let required_visible = if grouped { 1 } else { 2 };
        let merge_visible =
            visible.len() >= required_visible && visible.iter().all(|&i| !protected(i));
        for (command, title, args, enabled) in [
            (
                "layer.duplicate",
                if multi {
                    "Duplicate Selected Layers"
                } else {
                    "Duplicate Layer"
                },
                serde_json::json!({ "layer_id": id }),
                count + targets.len() <= 16,
            ),
            (
                if grouped { "group.move" } else { "layer.move" },
                if multi {
                    "Move Selected Layers Up"
                } else {
                    "Move Layer Up"
                },
                group_up.clone().unwrap_or_else(
                    || serde_json::json!({"layer_id":id,"to":(lowest+1).min(remaining)}),
                ),
                if grouped {
                    group_up.is_some()
                } else {
                    lowest < remaining
                },
            ),
            (
                if grouped { "group.move" } else { "layer.move" },
                if multi {
                    "Move Selected Layers Down"
                } else {
                    "Move Layer Down"
                },
                group_down.clone().unwrap_or_else(
                    || serde_json::json!({"layer_id":id,"to":lowest.saturating_sub(1)}),
                ),
                if grouped {
                    group_down.is_some()
                } else {
                    lowest > 0
                },
            ),
            (
                "layer.delete",
                if multi {
                    "Delete Selected Layers"
                } else {
                    "Delete Layer"
                },
                serde_json::json!({ "layer_id": id }),
                count > targets.len(),
            ),
        ] {
            if ui.add_enabled(enabled, Button::new(tr(title))).clicked() {
                action = Some(Action::new(command, args));
                ui.close();
            }
        }
        ui.separator();
        for (command, title, enabled) in [
            ("layer.via_copy", "Layer via Copy", count < 16 && !multi),
            (
                "layer.via_cut",
                "Layer via Cut",
                count < 16
                    && !multi
                    && self.session.doc.selection().current.is_some()
                    && !self.session.doc.alpha_locked(index)
                    && !pixels,
            ),
        ] {
            if ui
                .add_enabled(
                    enabled && self.session.registry.actions.contains_key(command),
                    Button::new(tr(title)),
                )
                .clicked()
            {
                action = Some(Action::new(
                    "pipeline.run",
                    serde_json::json!({"atomic":true,"steps":[
                        {"id":"select","action":"layer.select","args":{"layer_id":id}},
                        {"id":"transfer","action":command,"args":{}}
                    ]}),
                ));
                ui.close();
            }
        }
        ui.separator();
        for (command, title, args, enabled) in [
            (
                if multi {
                    "layer.merge_selected"
                } else {
                    "layer.merge_down"
                },
                if multi {
                    "Merge Selected Layers"
                } else {
                    "Merge Down"
                },
                if multi {
                    serde_json::json!({ "layer_ids": targets })
                } else {
                    serde_json::json!({ "layer_id": id })
                },
                multi || index > 0 && !protected(index) && !protected(index - 1),
            ),
            (
                "layer.merge_visible",
                "Merge Visible",
                serde_json::json!({}),
                merge_visible,
            ),
            (
                "layer.flatten",
                "Flatten Image",
                serde_json::json!({}),
                (0..count).all(|i| !protected(i)),
            ),
            (
                "layer.stamp_visible",
                "Stamp Visible",
                serde_json::json!({}),
                count < 16,
            ),
        ] {
            if ui
                .add_enabled(
                    enabled && self.session.registry.actions.contains_key(command),
                    Button::new(tr(title)),
                )
                .clicked()
            {
                action = Some(Action::new(command, args));
                ui.close();
            }
        }
        if multi
            && self
                .session
                .registry
                .actions
                .contains_key("layer.merge_selected.open")
            && ui.button(tr("Review Selected Merge…")).clicked()
        {
            action = Some(Action::new(
                "layer.merge_selected.open",
                json!({ "layer_ids": targets }),
            ));
            ui.close();
        }
        ui.separator();
        for (title, color) in [
            ("Fill with Foreground", &self.session.parameters.color),
            (
                "Fill with Background",
                &self.session.parameters.background_color,
            ),
        ] {
            if ui
                .add_enabled(
                    self.session
                        .registry
                        .actions
                        .contains_key("layer.fill_color")
                        && !pixels
                        && !multi,
                    Button::new(tr(title)),
                )
                .clicked()
            {
                action = Some(Action::new(
                    "pipeline.run",
                    serde_json::json!({"atomic":true,"steps":[
                        {"id":"select","action":"layer.select","args":{"layer_id":id}},
                        {"id":"fill","action":"layer.fill_color","args":{"color":color,"opacity":self.opacity}}
                    ]}),
                ));
                ui.close();
            }
        }
        ui.separator();
        for (command, title) in [
            ("layer.flip_horizontal", "Flip Layer Horizontally"),
            ("layer.flip_vertical", "Flip Layer Vertically"),
            ("layer.rotate_180", "Rotate Layer 180°"),
            ("layer.rotate_90_cw", "Rotate Layer 90° Clockwise"),
            ("layer.rotate_90_ccw", "Rotate Layer 90° Counterclockwise"),
        ] {
            if ui
                .add_enabled(
                    self.session.registry.actions.contains_key(command)
                        && !pixels
                        && !position
                        && (!multi
                            || matches!(
                                command,
                                "layer.flip_horizontal"
                                    | "layer.flip_vertical"
                                    | "layer.rotate_180"
                            )),
                    Button::new(tr(title)),
                )
                .clicked()
            {
                action = Some(Action::new(
                    "pipeline.run",
                    serde_json::json!({"atomic":true,"steps":[
                        {"id":"select","action":"layer.select","args":{"layer_id":id}},
                        {"id":"transform","action":command}
                    ]}),
                ));
                ui.close();
            }
        }
        ui.menu_button(tr("Offset Layer"), |ui| {
            let key=Id::new(("layer-offset",self.session.doc.identity,id));
            let mut offset=ui.data_mut(|d|d.get_temp::<(i32,i32)>(key)).unwrap_or_default();
            ui.horizontal(|ui| {
                ui.label("X"); ui.add(DragValue::new(&mut offset.0).range(-4096..=4096));
                ui.label("Y"); ui.add(DragValue::new(&mut offset.1).range(-4096..=4096));
            });
            ui.data_mut(|d|d.insert_temp(key,offset));
            if ui.add_enabled(self.session.registry.actions.contains_key("layer.translate") && !pixels && !position,Button::new(tr("Apply Offset"))).clicked() {
                action=Some(Action::new("pipeline.run",serde_json::json!({"atomic":true,"steps":[
                    {"id":"select","action":"layer.select","args":{"layer_id":id}},
                    {"id":"translate","action":"layer.translate","args":{"dx":offset.0,"dy":offset.1}}
                ]}))); ui.close();
            }
        });
        ui.separator();
        ui.menu_button(tr("Color Label"), |ui| {
            for color in LayerColor::ALL {
                let text = color_label_text(ui, color);
                if ui
                    .selectable_label(self.session.doc.color_label(index) == color, text)
                    .clicked()
                {
                    action = Some(Action::new(
                        "layer.set",
                        json!({"layer_id":id,"color_label":color}),
                    ));
                    ui.close();
                }
            }
        });
        if multi {
            if let Some(source) = &action {
                let (command, args) = if source.action == "pipeline.run" {
                    let last = source.args["steps"]
                        .as_array()
                        .and_then(|steps| steps.last());
                    last.and_then(|step| {
                        step["action"].as_str().map(|command| {
                            (
                                command,
                                step.get("args").cloned().unwrap_or_else(|| json!({})),
                            )
                        })
                    })
                    .unwrap_or(("", json!({})))
                } else {
                    (source.action.as_str(), source.args.clone())
                };
                if matches!(
                    command,
                    "layer.set"
                        | "layer.duplicate"
                        | "layer.delete"
                        | "layer.move"
                        | "layer.clear"
                        | "layer.flip_horizontal"
                        | "layer.flip_vertical"
                        | "layer.rotate_180"
                        | "layer.translate"
                ) {
                    action = Some(batch_action(command, &targets, args));
                }
            }
        }
        action
    }
    pub(super) fn layers_ui(&mut self, ui: &mut Ui) {
        let mut pending = Vec::new();
        let focus = self.focused_group_ui(ui.ctx());
        let inspection = focus.is_some() || self.focused_adjustment_ui(ui.ctx()).is_some();
        if inspection {
            self.dismiss_arrangement_ui(ui.ctx());
        }
        let targets = self.session.doc.selected_layer_ids();
        let target_indices: Vec<_> = targets
            .iter()
            .map(|id| self.session.doc.layer_index(*id).unwrap())
            .collect();
        ui.horizontal_wrapped(|ui| {
            if icon_button(ui, self, 42, false).clicked() {
                if let Some(parent) = focus {
                    pending.push(crate::application::Action::new(
                        "layer.add",
                        json!({ "parent_id": parent }),
                    ));
                } else {
                    self.actions.push(Action::NewLayer);
                }
            }
            if ui
                .add_enabled_ui(
                    !inspection
                        && target_indices.iter().all(|&i| {
                            !self.session.doc.pixel_locked(i) && !self.session.doc.alpha_locked(i)
                        }),
                    |ui| icon_button(ui, self, 43, false),
                )
                .inner
                .clicked()
            {
                if targets.len() > 1 {
                    pending.push(batch_action("layer.clear", &targets, json!({})));
                } else {
                    self.actions.push(Action::UiCommand(43));
                }
            }
            self.group_toolbar_ui(ui, &mut pending);
            self.adjustment_create_menu_ui(ui, &mut pending);
            if !inspection {
                self.layer_arrangement_ui(ui, &mut pending);
            }
            ui.add_enabled_ui(!inspection, |ui| {
                ui.menu_button(tr("···"), |ui| {
                    if let Some(action) = self.layer_menu(ui, self.session.doc.active) {
                        pending.push(action);
                    }
                })
            })
            .inner
            .response
            .on_hover_text(tr("Layer Actions"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.weak(tr(format!("{} / 16", self.session.doc.layers.len())));
            });
        });
        if !inspection {
            self.layer_link_controls_ui(ui, &mut pending, true);
        }
        let a = self.settings.ui.clone();
        if !self.adjustment_properties_ui(ui, &mut pending)
            && !self.group_properties_ui(ui, &mut pending)
        {
            let index = self.session.doc.active;
            let id = self.session.doc.layer_id(index);
            if targets.len() > 1 {
                ui.weak(tr("Active Layer Name"));
            }
            self.layer_name_ui(ui, index, &mut pending);
            ui.add_space(self.settings.ui.item_spacing);
            let before = LayerProperties::read(self, index);
            let alpha_mixed = target_indices
                .iter()
                .any(|&i| self.session.doc.alpha_locked(i) != before.alpha);
            let pixels_mixed = target_indices
                .iter()
                .any(|&i| self.session.doc.pixel_locked(i) != before.pixels);
            let position_mixed = target_indices
                .iter()
                .any(|&i| self.session.doc.position_locked(i) != before.position);
            let color_mixed = target_indices
                .iter()
                .any(|&i| self.session.doc.color_label(i) != before.color);
            let mut changes = json!({});
            let mut alpha = before.alpha && !alpha_mixed;
            ui.scope(|ui| {
                ui.style_mut().wrap_mode = Some(TextWrapMode::Wrap);
                if ui
                    .add(
                        Checkbox::new(&mut alpha, tr("Lock Layer Transparency"))
                            .indeterminate(alpha_mixed),
                    )
                    .changed()
                {
                    changes["alpha_locked"] = json!(alpha);
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.weak(tr("Layer Locks"));
                let pixel_hint = if pixels_mixed {
                    format!("{}\n{}", localize("Lock Pixels"), localize("Mixed Values"))
                } else {
                    localize("Lock Pixels").into_owned()
                };
                if ui
                    .add(layer_icon_button(
                        &a,
                        '\u{e899}',
                        before.pixels && !pixels_mixed,
                    ))
                    .on_hover_text(pixel_hint)
                    .clicked()
                {
                    changes["pixel_locked"] = json!(pixels_mixed || !before.pixels);
                }
                let position_hint = if position_mixed {
                    format!(
                        "{}\n{}",
                        localize("Lock Position"),
                        localize("Mixed Values")
                    )
                } else {
                    localize("Lock Position").into_owned()
                };
                if ui
                    .add(layer_icon_button(
                        &a,
                        '\u{e89f}',
                        before.position && !position_mixed,
                    ))
                    .on_hover_text(position_hint)
                    .clicked()
                {
                    changes["position_locked"] = json!(position_mixed || !before.position);
                }
                ComboBox::from_id_salt(("layer-color", id))
                    .width(a.control_height * 4.)
                    .truncate()
                    .selected_text(if color_mixed {
                        tr("Mixed Values")
                    } else {
                        color_label_text(ui, before.color)
                    })
                    .show_ui(ui, |ui| {
                        for color in LayerColor::ALL {
                            if ui
                                .selectable_label(
                                    !color_mixed && before.color == color,
                                    color_label_text(ui, color),
                                )
                                .clicked()
                            {
                                changes["color_label"] = json!(color);
                            }
                        }
                    })
                    .response
                    .on_hover_text(tr("Color Label"));
            });
            let mut mode = self.session.doc.layers[index].mode;
            let mode_mixed = target_indices
                .iter()
                .any(|&i| self.session.doc.layers[i].mode != mode);
            let mut mode_changed = false;
            let narrow = ui.available_width() < a.control_height * 9.;
            let blend = |ui: &mut Ui| {
                ui.weak(tr("Blend Mode"));
                ui.add_enabled_ui(
                    self.session.doc.graph.linked || !self.session.doc.graph.enabled,
                    |ui| {
                        if let Some(item) = super::blend_modes::combo(
                            ui,
                            "layer-blend",
                            mode,
                            mode_mixed,
                            if narrow {
                                ui.available_width().min(a.control_height * 6.)
                            } else {
                                a.control_height * 4.
                            },
                            super::blend_modes::supported(&self.session.doc),
                        )
                        .inner
                        {
                            mode = item;
                            mode_changed = true;
                        }
                    },
                );
            };
            if narrow {
                ui.vertical(blend);
            } else {
                ui.horizontal(blend);
            }
            if mode_changed {
                changes["blend_mode"] = json!(mode);
            }
            if ui
                .add(
                    Button::new(tr(RichText::new(localize("Node Editor…"))
                        .color(theme::Colors::new(&self.settings.ui).accent_text)))
                    .frame(false),
                )
                .clicked()
            {
                self.core("graph.open", serde_json::json!({}));
            }
            if self.session.doc.graph.enabled && !self.session.doc.graph.linked {
                ui.weak(tr(
                    "Node Graph Controls Compositing; Set Modes on Blend Nodes",
                ));
                if !self.session.doc.layer_is_rendered(self.session.doc.active) {
                    ui.colored_label(
                        ui.visuals().warn_fg_color,
                        tr("Current Layer Is Not Connected to the Output"),
                    );
                }
            }
            let mut opacity =
                self.session.doc.layers[self.session.doc.active].opacity as f32 / 255.;
            let previous = opacity;
            parameter(ui, "Opacity", &mut opacity, 0.0..=1., "%", true, false);
            if (opacity - previous).abs() > 0.0001 {
                changes["opacity"] = json!(opacity);
            }
            if target_indices.iter().any(|&i| {
                self.session.doc.layers[i].opacity != self.session.doc.layers[index].opacity
            }) {
                ui.weak(tr("Mixed opacity; edits apply to selected layers."));
            }
            if let Some(action) = property_action(&targets, changes) {
                pending.push(action);
            }
            ui.add_space(self.settings.ui.item_spacing);
        }
        self.mask_properties_ui(ui, &mut pending);
        let indices = self.layer_filters_ui(ui);
        ui.add_space(a.item_spacing);
        let colors = theme::Colors::new(&a);
        let name_height = a.font_size * 1.5;
        let detail_height = a.small_font_size * 1.5;
        let row_height = (a.control_height + a.panel_padding * 2.)
            .max(name_height + detail_height + a.item_spacing * 2.);
        let filter = ui
            .data_mut(|data| {
                data.get_temp::<LayerFilter>(LayerFilter::key(self.session.doc.identity))
            })
            .unwrap_or_default();
        let listing = if self.session.doc.has_mixed_stack() {
            match self.group_listing_ui(ui.ctx(), &filter) {
                Ok(listing) => Some(listing),
                Err(error) => {
                    ui.colored_label(ui.visuals().error_fg_color, localize(&error));
                    None
                }
            }
        } else {
            None
        };
        let visible_layers = listing
            .as_ref()
            .map(|listing| listing.layers.clone())
            .unwrap_or_else(|| indices.clone());
        if let Some(listing) = &listing {
            let collapsed = listing
                .data
                .layers
                .iter()
                .filter(|&&i| self.session.doc.layer_selected(i) && !visible_layers.contains(&i))
                .count();
            if collapsed > 0 {
                ui.weak(tr(format!("{} selected in collapsed groups", collapsed)));
            }
        }
        let count = listing
            .as_ref()
            .map_or(indices.len(), |tree| tree.entries.len());
        let mut drag = reorder::Rows::new(ui, filter.active());
        for pos in 0..count {
            let entry = if let Some(tree) = &listing {
                tree.entries[pos]
            } else {
                let index = indices[indices.len() - pos - 1];
                groups::DisplayEntry::Layer {
                    index,
                    depth: 0,
                    effective_visible: self.session.doc.layers[index].visible,
                }
            };
            let (index, depth, effective_visible) = match entry {
                groups::DisplayEntry::Group(i) => {
                    if let Some(listing) = &listing {
                        self.group_row_ui(
                            ui,
                            &listing.data.rows[i],
                            filter.active(),
                            &mut drag,
                            &mut pending,
                        );
                    }
                    continue;
                }
                groups::DisplayEntry::Adjustment {
                    id,
                    depth,
                    effective_visible,
                } => {
                    self.adjustment_row_ui(
                        ui,
                        id,
                        depth,
                        effective_visible,
                        &mut drag,
                        &mut pending,
                    );
                    continue;
                }
                groups::DisplayEntry::Layer {
                    index,
                    depth,
                    effective_visible,
                } => (index, depth, effective_visible),
            };
            let width = ui
                .available_width()
                .min((ui.clip_rect().right() - ui.next_widget_position().x).max(0.));
            let (_, r) = ui.allocate_space(vec2(width, row_height));
            let response = ui.interact(
                r,
                ui.id().with((
                    "layer-row",
                    self.session.doc.identity,
                    self.session.doc.layer_id(index),
                )),
                Sense::click_and_drag(),
            );
            ui.painter().rect_filled(
                r,
                self.settings.ui.corner_radius,
                if index == self.session.doc.active {
                    colors.tint(if colors.dark { 0.16 } else { 0.13 })
                } else if self.session.doc.layer_selected(index) {
                    colors.tint(if colors.dark { 0.08 } else { 0.06 })
                } else if response.hovered() {
                    colors.raised
                } else {
                    colors.panel
                },
            );
            if index == self.session.doc.active {
                ui.painter().rect_stroke(
                    r.shrink(0.5),
                    a.corner_radius,
                    Stroke::new(1., colors.accent.gamma_multiply(0.6)),
                    StrokeKind::Inside,
                );
            }
            let color = self.session.doc.color_label(index);
            if let Some(color) = label_color(color)
                .or_else(|| (index == self.session.doc.active).then_some(colors.accent))
            {
                ui.painter().rect_filled(
                    Rect::from_center_size(
                        pos2(r.left() + 1.5, r.center().y),
                        vec2(3., row_height - a.panel_padding * 2.),
                    ),
                    1.5,
                    color,
                );
            }
            let indent = (depth as f32 * (a.panel_padding + a.item_spacing))
                .min((width - a.control_height * 4.).max(0.));
            let eye = Rect::from_min_size(
                r.min
                    + vec2(
                        a.item_spacing + indent,
                        (row_height - a.control_height) * 0.5,
                    ),
                Vec2::splat(a.control_height),
            );
            let toggle = ui.interact(
                eye,
                ui.id().with((
                    "eye",
                    self.session.doc.identity,
                    self.session.doc.layer_id(index),
                )),
                Sense::click(),
            );
            let visible = self.session.doc.layers[index].visible;
            ui.painter().circle_stroke(
                eye.center(),
                4.,
                Stroke::new(
                    1.,
                    if visible && effective_visible {
                        colors.accent
                    } else {
                        colors.muted
                    },
                ),
            );
            if visible {
                ui.painter().circle_filled(
                    eye.center(),
                    2.,
                    if effective_visible {
                        colors.accent
                    } else {
                        colors.muted
                    },
                );
            }
            if visible && !effective_visible {
                toggle.clone().on_hover_text(tr("Hidden by a parent group"));
            }
            if toggle.clicked() {
                self.core(
                    "layer.set",
                    serde_json::json!({"layer_id":self.session.doc.layer_id(index),"visible":!visible}),
                );
            }
            let thumb_size =
                (a.control_height + a.panel_padding * 0.75).min(row_height - a.item_spacing * 2.);
            let thumb = Rect::from_min_size(
                pos2(
                    eye.right() + a.item_spacing,
                    r.center().y - thumb_size * 0.5,
                ),
                Vec2::splat(thumb_size),
            );
            let pixels_active = index == self.session.doc.active
                && self.session.doc.mask_state().target.is_default();
            self.paint_target_thumbnail_border(ui, thumb, pixels_active);
            ui.painter()
                .rect_filled(thumb, a.corner_radius * 0.5, Color32::from_gray(248));
            paint_thumbnail(ui, thumb, |x, y| {
                let px = x * self.session.doc.width / 16;
                let py = y * self.session.doc.height / 16;
                let p = self.session.doc.layers[index].pixels[py * self.session.doc.width + px];
                (p >> 24 != 0).then(|| {
                    Color32::from_rgba_unmultiplied(
                        (p >> 16) as u8,
                        (p >> 8) as u8,
                        p as u8,
                        (p >> 24) as u8,
                    )
                })
            });
            let pixel_response = ui
                .interact(
                    thumb,
                    ui.id().with((
                        "layer-pixels",
                        self.session.doc.identity,
                        self.session.doc.layer_id(index),
                    )),
                    Sense::click(),
                )
                .on_hover_ui(|ui| self.layer_pixel_hint(ui));
            #[cfg(test)]
            ui.data_mut(|data| {
                data.insert_temp(
                    Id::new((
                        "layer-pixels-control",
                        self.session.doc.identity,
                        self.session.doc.layer_id(index),
                    )),
                    thumb,
                )
            });
            let mask_rect = Rect::from_min_size(
                pos2(thumb.right() + a.item_spacing, thumb.top()),
                thumb.size(),
            );
            let mask_response = self.mask_thumbnail_ui(
                ui,
                crate::engine::raster_masks::MaskOwner::Layer {
                    id: self.session.doc.layer_id(index),
                },
                mask_rect,
                &mut pending,
            );
            let name = if self.session.doc.custom_layer_name(index).is_empty() {
                localize(format!("Layer {:02}", index + 1))
            } else {
                self.session.doc.layer_name(index)
            };
            let properties = LayerProperties::read(self, index);
            let text_left = mask_response
                .as_ref()
                .map_or(thumb.right(), |_| mask_rect.right())
                + a.panel_padding;
            let text_right = r.right() - a.panel_padding;
            let context_only = filter.active()
                && listing
                    .as_ref()
                    .is_some_and(|listing| !listing.data.matched_layers.contains(&index));
            layer_text(
                ui,
                name.clone(),
                Rect::from_min_max(
                    pos2(text_left, r.top() + a.item_spacing),
                    pos2(text_right, r.top() + a.item_spacing + name_height),
                ),
                if index == self.session.doc.active {
                    theme::strong(ui.ctx(), a.font_size)
                } else {
                    FontId::proportional(a.font_size)
                },
                if context_only {
                    colors.muted
                } else {
                    colors.text
                },
            );
            let badges = [
                (
                    self.session.line_art_reference() == Some(self.session.doc.layer_id(index)),
                    '\u{e3ae}',
                    "Line Art Reference",
                ),
                (properties.alpha, '\u{e3ec}', "Transparency Locked"),
                (properties.pixels, '\u{e899}', "Pixel Locked"),
                (properties.position, '\u{e89f}', "Position Locked"),
            ];
            let linked = self.session.doc.layer_is_linked(index);
            let badge_count =
                badges.iter().filter(|(enabled, _, _)| *enabled).count() + usize::from(linked);
            let badge_width = a.small_font_size + a.item_spacing;
            let badge_left = (text_right - badge_count as f32 * badge_width).max(text_left);
            layer_text(
                ui,
                format!(
                    "{} · {:.0}%",
                    crate::i18n::text(self.session.doc.layers[index].mode.title()),
                    self.session.doc.layers[index].opacity as f32 / 255. * 100.
                ),
                Rect::from_min_max(
                    pos2(text_left, r.bottom() - a.item_spacing - detail_height),
                    pos2(
                        (badge_left - a.item_spacing).max(text_left),
                        r.bottom() - a.item_spacing,
                    ),
                ),
                FontId::proportional(a.small_font_size),
                colors.muted,
            );
            for (n, (_, icon, _)) in badges.iter().filter(|(enabled, _, _)| *enabled).enumerate() {
                let rect = Rect::from_min_size(
                    pos2(
                        badge_left + n as f32 * badge_width,
                        r.bottom() - a.item_spacing - detail_height,
                    ),
                    vec2(badge_width, detail_height),
                );
                ui.painter()
                    .with_clip_rect(ui.clip_rect().intersect(r))
                    .text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        *icon,
                        FontId::new(a.small_font_size, FontFamily::Name("Material".into())),
                        colors.muted,
                    );
            }
            if linked {
                let rect = Rect::from_min_size(
                    pos2(
                        text_right - badge_width,
                        r.bottom() - a.item_spacing - detail_height,
                    ),
                    vec2(badge_width, detail_height),
                );
                links::chain(ui.painter(), rect.center(), a.small_font_size, colors.muted);
            }
            drag.row(
                self,
                ui,
                &response,
                crate::engine::groups::GroupItem::layer(self.session.doc.layer_id(index)),
                depth,
                &[
                    eye,
                    thumb,
                    mask_response.as_ref().map_or(Rect::NOTHING, |r| r.rect),
                ],
            );
            let response = response.on_hover_ui(|ui| {
                let mut hint = format!("{}\n{}", name, localize(properties.color.title()));
                if context_only {
                    hint.push('\n');
                    hint.push_str(&localize(
                        "Shown for group context. Excluded from matching layers.",
                    ));
                }
                if linked {
                    hint.push('\n');
                    hint.push_str(&localize("Linked for movement"));
                }
                for (_, _, title) in badges.iter().filter(|(enabled, _, _)| *enabled) {
                    hint.push('\n');
                    hint.push_str(&localize(*title));
                }
                hint.push('\n');
                hint.push_str(&localize(
                    "Click selects one layer. Ctrl toggles. Shift selects a visible range.",
                ));
                if index == self.session.doc.active {
                    hint.push('\n');
                    hint.push_str(&localize("Active painting layer"));
                }
                hint.push('\n');
                hint.push_str(&localize("Double-click the name to rename."));
                hint.push('\n');
                hint.push_str(&localize("Drag to reorder or move into a group."));
                ui.label(hint);
            });
            let alpha = self.painted_pixel_click(
                ui,
                &pixel_response,
                self.session.doc.layer_id(index),
                &mut pending,
            );
            if !alpha && pixel_response.clicked() && index == self.session.doc.active {
                self.focus_group_ui(ui.ctx(), None);
                pending.push(crate::application::Action::new(
                    "mask.target",
                    json!({"target":{"kind":"layer_pixels"}}),
                ));
            }
            if !alpha
                && (response.clicked() || pixel_response.clicked())
                && !toggle.clicked()
                && !mask_response
                    .as_ref()
                    .is_some_and(|response| response.clicked())
                && !(pixel_response.clicked() && index == self.session.doc.active)
            {
                self.focus_group_ui(ui.ctx(), None);
                let modifiers = ui.input(|input| input.modifiers);
                let selected = self.layer_row_selection(
                    ui.ctx(),
                    self.session.doc.layer_id(index),
                    &visible_layers,
                    modifiers,
                );
                if selected
                    && response.double_clicked()
                    && modifiers.is_none()
                    && !pixel_response.clicked()
                {
                    pending.push(crate::application::Action::new(
                        "layer.rename.focus",
                        json!({}),
                    ));
                }
            }
            response.context_menu(|ui| {
                if let Some(action) = self.layer_menu(ui, index) {
                    pending.push(action);
                }
            });
        }
        drag.finish(self, ui, &mut pending);
        self.end_layer_focus_pass(ui.ctx());
        self.dispatch_layer_pending_ui(pending, Some(ui.ctx()));
        if self
            .session
            .ui_effects
            .back()
            .is_some_and(|effect| effect["id"] == "layer.rename.focus")
        {
            ui.ctx().request_repaint_of(ViewportId::ROOT);
        }
    }
}

#[cfg(test)]
#[path = "owner_structure_ui_tests.rs"]
mod owner_structure_ui_tests;

#[cfg(test)]
#[path = "group_structure_ui_tests.rs"]
mod group_structure_ui_tests;

#[cfg(test)]
#[path = "group_delete_ui_tests.rs"]
mod group_delete_ui_tests;

#[cfg(test)]
#[path = "group_duplicate_ui_tests.rs"]
mod group_duplicate_ui_tests;

#[cfg(test)]
#[path = "contact_admission_ui_tests.rs"]
mod contact_admission_ui_tests;

#[cfg(test)]
#[path = "search_tests.rs"]
mod search_tests;

#[cfg(test)]
#[path = "reorder_tests.rs"]
mod reorder_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desktop::tests::studio;
    pub(super) fn panel_frame(
        app: &mut Studio,
        ctx: &Context,
        size: Vec2,
        events: Vec<Event>,
        time: f64,
    ) -> FullOutput {
        crate::i18n::set_language(app.editor.settings.ui.language);
        if !ctx.data_mut(|d| {
            d.get_temp::<bool>(Id::new("layer-test-fonts"))
                .unwrap_or_default()
        }) {
            theme::fonts(ctx);
            theme::apply(ctx, &app.editor.settings.ui);
            ctx.data_mut(|d| d.insert_temp(Id::new("layer-test-fonts"), true));
        }
        ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                events,
                time: Some(time),
                focused: true,
                ..Default::default()
            },
            |ctx| {
                CentralPanel::default()
                    .frame(Frame::NONE)
                    .show(ctx, |ui| app.editor.layers_ui(ui));
            },
        )
    }
    pub(super) fn label(shape: &Shape, text: &str) -> Option<Pos2> {
        match shape {
            Shape::Text(t) if t.galley.text() == text => Some(t.pos + t.galley.size() * 0.5),
            Shape::Vec(v) => v.iter().find_map(|s| label(s, text)),
            _ => None,
        }
    }
    fn layers() -> Studio {
        let mut app = studio();
        assert!(app
            .editor
            .core("canvas.new", json!({"width":12,"height":8})));
        assert!(app.editor.core("layer.rename", json!({"name":"Ink 墨"})));
        assert!(app.editor.core(
            "layer.set",
            json!({"color_label":"violet","pixel_locked":true})
        ));
        assert!(app.editor.core("layer.add", json!({})));
        assert!(app
            .editor
            .core("layer.rename", json!({"name":"Sketch 下描き"})));
        app
    }
    #[test]
    fn layers_filters_use_the_shared_query_without_selecting_hiding_or_recording() {
        let mut app = layers();
        let filter = LayerFilter {
            query: "iNk".into(),
            color: Some(LayerColor::Violet),
            visible: Some(true),
            selected: None,
            lock: LockFilter::Pixels,
        };
        let ctx = Context::default();
        ctx.data_mut(|d| {
            d.insert_temp(
                LayerFilter::key(app.editor.session.doc.identity),
                filter.clone(),
            )
        });
        let state = app.editor.session.state();
        let history = app.editor.session.doc.history_bytes();
        let pointers: Vec<_> = app
            .editor
            .session
            .doc
            .layers
            .iter()
            .map(|l| l.pixels.as_ptr())
            .collect();
        let events = app
            .editor
            .session
            .replay_journal(false)
            .unwrap()
            .entries
            .len();
        assert_eq!(app.editor.filtered_layer_indices(&filter).unwrap(), vec![0]);
        let mut output = panel_frame(&mut app, &ctx, vec2(244., 1000.), vec![], 0.);
        for n in 1..3 {
            output = panel_frame(&mut app, &ctx, vec2(244., 1000.), vec![], n as f64);
        }
        assert!(output.shapes.iter().any(|s| label(
            &s.shape,
            "Active layer is outside this filter."
        )
        .is_some()));
        assert!(output
            .shapes
            .iter()
            .any(|s| label(&s.shape, "Clear Filters").is_some()));
        assert_eq!(app.editor.session.state(), state);
        assert_eq!(app.editor.session.doc.active, 1);
        assert!(app.editor.session.doc.layers.iter().all(|l| l.visible));
        assert_eq!(app.editor.session.doc.history_bytes(), history);
        assert_eq!(
            app.editor
                .session
                .doc
                .layers
                .iter()
                .map(|l| l.pixels.as_ptr())
                .collect::<Vec<_>>(),
            pointers
        );
        assert_eq!(
            app.editor
                .session
                .replay_journal(false)
                .unwrap()
                .entries
                .len(),
            events
        );
        let p = output
            .shapes
            .iter()
            .find_map(|s| label(&s.shape, "Clear Filters"))
            .unwrap();
        panel_frame(
            &mut app,
            &ctx,
            vec2(244., 1000.),
            vec![
                Event::PointerMoved(p),
                Event::PointerButton {
                    pos: p,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                },
                Event::PointerButton {
                    pos: p,
                    button: PointerButton::Primary,
                    pressed: false,
                    modifiers: Modifiers::NONE,
                },
            ],
            3.,
        );
        assert!(!ctx
            .data_mut(
                |d| d.get_temp::<LayerFilter>(LayerFilter::key(app.editor.session.doc.identity))
            )
            .unwrap()
            .active());
        assert_eq!(
            app.editor
                .filtered_layer_indices(&LayerFilter::default())
                .unwrap(),
            vec![0, 1]
        );
        assert_eq!(app.editor.session.state(), state);
        assert_eq!(
            app.editor
                .session
                .replay_journal(false)
                .unwrap()
                .entries
                .len(),
            events
        );
        app.editor.register_commands();
        for query in [
            "Find Layers",
            "查找图层",
            "レイヤーを検索",
            "레이어 찾기",
            "layer.query",
        ] {
            let keys = &app.editor.settings.keys;
            let mut palette =
                crate::ui::palette::Palette::new(crate::ui::palette::Mode::Commands, keys);
            palette.query(query.into(), keys);
            assert!(
                palette
                    .results
                    .iter()
                    .any(|&i| keys.command(i).keywords == "layer.query"),
                "{query}"
            );
        }
    }
    #[test]
    fn layers_filter_cache_reuses_paint_results_and_invalidates_metadata_and_filter_changes() {
        let mut app = layers();
        let ctx = Context::default();
        let filter = LayerFilter {
            query: "Ink".into(),
            ..Default::default()
        };
        let first = app.editor.cached_layer_indices(&ctx, &filter).unwrap();
        assert_eq!(&*first, &[0]);
        let again = app.editor.cached_layer_indices(&ctx, &filter).unwrap();
        assert!(Arc::ptr_eq(&first, &again));
        // Remove the query action temporarily to detect an unwanted execution
        // during a repaint. Plugin contribution changes require restart in use.
        let query = app
            .editor
            .session
            .registry
            .actions
            .remove("layer.query")
            .unwrap();
        app.editor.session.doc.layers[1].pixels[0] = 0xff112233;
        let painted = app.editor.cached_layer_indices(&ctx, &filter).unwrap();
        assert!(Arc::ptr_eq(&first, &painted));
        app.editor
            .session
            .registry
            .actions
            .insert("layer.query".into(), query);
        let id = app.editor.session.doc.layer_id(0);
        assert!(app
            .editor
            .core("layer.rename", json!({"layer_id":id,"name":"Line"})));
        assert!(app
            .editor
            .cached_layer_indices(&ctx, &filter)
            .unwrap()
            .is_empty());
        let filter = LayerFilter {
            query: "Line".into(),
            color: Some(LayerColor::Violet),
            visible: Some(true),
            selected: None,
            lock: LockFilter::Pixels,
        };
        assert_eq!(
            &*app.editor.cached_layer_indices(&ctx, &filter).unwrap(),
            &[0]
        );
        assert!(app.editor.core("layer.move", json!({"layer_id":id,"to":1})));
        assert_eq!(
            &*app.editor.cached_layer_indices(&ctx, &filter).unwrap(),
            &[1]
        );
        assert!(app
            .editor
            .core("layer.set", json!({"layer_id":id,"visible":false})));
        assert!(app
            .editor
            .cached_layer_indices(&ctx, &filter)
            .unwrap()
            .is_empty());
        assert!(app.editor.core(
            "layer.set",
            json!({"layer_id":id,"visible":true,"color_label":"red"})
        ));
        assert!(app
            .editor
            .cached_layer_indices(&ctx, &filter)
            .unwrap()
            .is_empty());
        let mut filter = LayerFilter {
            color: Some(LayerColor::Red),
            ..filter
        };
        assert_eq!(
            &*app.editor.cached_layer_indices(&ctx, &filter).unwrap(),
            &[1]
        );
        assert!(app.editor.core(
            "layer.set",
            json!({"layer_id":id,"pixel_locked":false,"position_locked":true})
        ));
        assert!(app
            .editor
            .cached_layer_indices(&ctx, &filter)
            .unwrap()
            .is_empty());
        filter.lock = LockFilter::Position;
        assert_eq!(
            &*app.editor.cached_layer_indices(&ctx, &filter).unwrap(),
            &[1]
        );
        assert!(app
            .editor
            .core("canvas.new", json!({"width":12,"height":8})));
        assert!(app
            .editor
            .cached_layer_indices(&ctx, &filter)
            .unwrap()
            .is_empty());
    }
    #[test]
    fn layers_combined_properties_commit_one_event_and_restore_with_one_undo() {
        let mut app = layers();
        let index = app.editor.session.doc.active;
        let id = app.editor.session.doc.layer_id(index);
        let before = LayerProperties::read(&app.editor, index);
        let after = LayerProperties {
            alpha: true,
            pixels: true,
            position: true,
            color: LayerColor::Blue,
        };
        let action = after.action(before, id).unwrap();
        app.editor.session.replay_boundary().unwrap();
        let events = app
            .editor
            .session
            .replay_journal(false)
            .unwrap()
            .entries
            .len();
        let source = app.editor.session.doc.composition();
        let pixels = app.editor.session.doc.layers[index].pixels.clone();
        assert!(app.editor.core(&action.action, action.args.clone()));
        assert!(LayerProperties::read(&app.editor, index) == after);
        let journal = app.editor.session.replay_journal(false).unwrap();
        assert_eq!(journal.entries.len(), events + 1);
        assert_eq!(
            journal.events(events, 1).unwrap()["events"][0]["source"]["args"],
            action.args
        );
        assert!(app.editor.core("history.undo", json!({})));
        assert_eq!(app.editor.session.doc.composition(), source);
        assert!(LayerProperties::read(&app.editor, index) == before);
        assert_eq!(app.editor.session.doc.layers[index].pixels, pixels);
        assert!(app.editor.core("history.redo", json!({})));
        assert!(LayerProperties::read(&app.editor, index) == after);
        assert_eq!(
            app.editor
                .session
                .apply(crate::application::Action::new("replay.verify", json!({})))
                .unwrap()["result"]["valid"],
            true
        );
    }
    #[test]
    fn layers_filter_redraw_keeps_pending_rename_attached_to_its_stable_id() {
        let mut app = layers();
        let ctx = Context::default();
        let size = vec2(244., 1000.);
        for n in 0..3 {
            panel_frame(&mut app, &ctx, size, vec![], n as f64);
        }
        let id = app.editor.session.doc.layer_id(1);
        let edit = Id::new(("layer-name", app.editor.session.doc.identity, id));
        ctx.memory_mut(|m| m.request_focus(edit));
        ctx.data_mut(|d| {
            d.insert_temp(edit, "仕上げ Ink".to_string());
            d.insert_temp(
                LayerFilter::key(app.editor.session.doc.identity),
                LayerFilter {
                    query: "Ink 墨".into(),
                    ..Default::default()
                },
            );
        });
        for n in 0..2 {
            panel_frame(&mut app, &ctx, size, vec![], 3. + n as f64);
        }
        assert_eq!(app.editor.session.doc.layer_name(1), "Sketch 下描き");
        assert_eq!(
            ctx.data_mut(|d| d.get_temp::<String>(edit)).as_deref(),
            Some("仕上げ Ink")
        );
        panel_frame(
            &mut app,
            &ctx,
            size,
            vec![Event::Key {
                key: Key::Enter,
                physical_key: Some(Key::Enter),
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
            5.,
        );
        assert_eq!(app.editor.session.doc.layer_name(1), "仕上げ Ink");
        assert_eq!(app.editor.session.doc.layer_id(1), id);
        assert_eq!(app.editor.session.doc.layer_name(0), "Ink 墨");
        assert!(ctx.data_mut(|d| d.get_temp::<String>(edit)).is_none());
    }
    fn selected(app: &Studio) -> Vec<u64> {
        app.editor.session.doc.selected_layer_ids()
    }
    pub(super) fn native_multi() -> (Studio, Vec<u64>) {
        let mut app = studio();
        app.editor.session = crate::application::Session::new(
            crate::plugins::Registry::load(
                &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("plugins"),
            )
            .unwrap(),
        )
        .unwrap();
        assert!(app
            .editor
            .core("canvas.new", json!({"width":12,"height":8})));
        for i in 0..4 {
            if i > 0 {
                assert!(app.editor.core("layer.add", json!({})));
            }
            assert!(app
                .editor
                .core("layer.rename", json!({ "name": format!("L{i}") })));
            assert!(app.editor.core(
                "layer.fill_color",
                json!({ "color": format!("#{:06X}", 0x224466 + i * 0x110000) })
            ));
        }
        let ids = (0..4)
            .map(|i| app.editor.session.doc.layer_id(i))
            .collect::<Vec<_>>();
        assert!(app.editor.core(
            "layer.selection.set",
            json!({"layer_ids":[ids[1],ids[2]],"active_layer_id":ids[2]})
        ));
        (app, ids)
    }
    fn menu_choice(app: &mut Studio, title: &str) -> Option<crate::application::Action> {
        let index = app.editor.session.doc.active;
        menu_choice_at(app, title, index)
    }
    pub(super) fn menu_choice_at(
        app: &mut Studio,
        title: &str,
        index: usize,
    ) -> Option<crate::application::Action> {
        let ctx = Context::default();
        theme::fonts(&ctx);
        theme::apply(&ctx, &app.editor.settings.ui);
        let mut chosen = None;
        let mut point = None;
        for n in 0..4 {
            let events = if n == 3 {
                let p = point.unwrap();
                vec![
                    Event::PointerMoved(p),
                    Event::PointerButton {
                        pos: p,
                        button: PointerButton::Primary,
                        pressed: true,
                        modifiers: Modifiers::NONE,
                    },
                    Event::PointerButton {
                        pos: p,
                        button: PointerButton::Primary,
                        pressed: false,
                        modifiers: Modifiers::NONE,
                    },
                ]
            } else {
                vec![]
            };
            let output = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(460., 1400.))),
                    events,
                    time: Some(n as f64),
                    focused: true,
                    ..Default::default()
                },
                |ctx| {
                    CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                        if let Some(action) = app.editor.layer_menu(ui, index) {
                            chosen = Some(action);
                        }
                    });
                },
            );
            if n == 2 {
                point = output
                    .shapes
                    .iter()
                    .find_map(|shape| label(&shape.shape, title));
                assert!(point.is_some(), "missing menu action {title}");
            }
        }
        chosen
    }
    fn menu_click(app: &mut Studio, title: &str) -> crate::application::Action {
        menu_choice(app, title).unwrap_or_else(|| panic!("menu click did not dispatch {title}"))
    }
    #[test]
    fn linked_liquify_is_explicit_and_never_combines_with_the_row_selection() {
        let (mut app, ids) = native_multi();
        app.editor.session.runtime = "desktop";
        assert!(app.editor.core(
            "layer.links.set",
            json!({"layer_ids":[ids[0],ids[1]],"linked":true})
        ));
        let selection = app.editor.session.doc.selected_layer_ids();
        let revision = app.editor.session.revision;
        let action = menu_choice_at(&mut app, "Liquify Linked Layers…", 1).unwrap();
        assert_eq!(action.action, "canvas.liquify.open");
        assert_eq!(action.args, json!({"layer_ids":[ids[0],ids[1]]}));
        let ctx = Context::default();
        app.editor
            .dispatch_layer_pending_ui(vec![action], Some(&ctx));
        assert_eq!(
            app.editor.session.ui_effects.back().unwrap()["request"]["layer_ids"],
            json!([ids[0], ids[1]])
        );
        assert_eq!(app.editor.session.doc.selected_layer_ids(), selection);
        assert_eq!(app.editor.session.revision, revision);
    }

    #[test]
    fn liquify_menu_preserves_selection_and_only_targets_the_clicked_set() {
        let (mut app, ids) = native_multi();
        app.editor.session.runtime = "desktop";
        app.editor.register_commands();
        let title = "Multi-layer Liquify…";
        let initial = app.editor.session.doc.composition();
        let revision = app.editor.session.revision;
        let ctx = Context::default();
        for (index, targets) in [(1, vec![ids[1], ids[2]]), (0, vec![ids[0]])] {
            let open = menu_choice_at(&mut app, title, index).unwrap();
            assert_eq!(open.action, "canvas.liquify.open");
            assert_eq!(open.args, json!({"layer_ids":targets}));
            app.editor.dispatch_layer_pending_ui(vec![open], Some(&ctx));
            let effect = app.editor.session.ui_effects.back().unwrap();
            assert_eq!(effect["id"], "liquify.open");
            assert_eq!(effect["request"]["layer_ids"], json!(targets));
            app.consume_ui_effects(&ctx);
            assert!(app.editor.liquify.take().is_some(), "{}", app.editor.status);
            assert_eq!(app.editor.session.doc.composition(), initial);
            assert_eq!(
                app.editor.session.doc.selected_layer_ids(),
                [ids[1], ids[2]]
            );
            assert_eq!(app.editor.session.revision, revision);
        }
        let key = app
            .editor
            .settings
            .keys
            .resolve(
                b'X' as usize,
                crate::ui::keymap::CTRL | crate::ui::keymap::SHIFT,
            )
            .unwrap();
        app.editor.actions.push(key);
        app.run_actions(&ctx);
        assert!(app.editor.command_form.is_none());
        app.consume_ui_effects(&ctx);
        assert!(app.editor.liquify.take().is_some(), "{}", app.editor.status);
        assert_eq!(app.editor.session.revision, revision);
        assert!(app.editor.core(
            "layer.set",
            json!({"layer_id":ids[1],"position_locked":true})
        ));
        assert!(menu_choice_at(&mut app, title, 2).is_none());
        assert!(menu_choice_at(&mut app, title, 3).is_some());
        assert!(app
            .editor
            .core("layer.set", json!({"layer_id":ids[3],"visible":false})));
        assert!(menu_choice_at(&mut app, title, 3).is_none());
    }
    #[test]
    fn new_flats_from_a_multi_selection_targets_only_the_clicked_raster() {
        let (mut app, ids) = native_multi();
        app.editor.session.runtime = "desktop";
        let sibling = menu_click(&mut app, "New Layer Below");
        assert_eq!(sibling.action, "layer.add");
        assert_eq!(
            sibling.args,
            json!({"below_layer_id":ids[2],"pin_line_art":false})
        );
        let flats = menu_click(&mut app, "New Flats Layer");
        assert_eq!(
            flats.args,
            json!({"below_layer_id":ids[2],"pin_line_art":true})
        );
        let rev = app.editor.session.revision;
        app.editor.dispatch_layer_pending(vec![flats]);
        assert_eq!(app.editor.session.revision, rev + 1);
        assert_eq!(app.editor.session.line_art_reference(), Some(ids[2]));
        assert_eq!(app.editor.session.doc.layers.len(), 5);
        assert_eq!(app.editor.session.doc.active, 2);
        assert_eq!(app.editor.session.doc.layer_id(3), ids[2]);
        assert!(app.editor.core("history.undo", json!({})));
        assert_eq!(selected(&app), &ids[1..3]);
    }
    #[test]
    fn layers_ctrl_toggle_and_shift_ranges_keep_active_and_filter_boundaries_explicit() {
        let mut app = layers();
        assert!(app.editor.core("layer.add", json!({})));
        assert!(app.editor.core("layer.add", json!({})));
        let ids = (0..4)
            .map(|i| app.editor.session.doc.layer_id(i))
            .collect::<Vec<_>>();
        let ctx = Context::default();
        let all = [0, 1, 2, 3];
        let pixels = app
            .editor
            .session
            .doc
            .layers
            .iter()
            .map(|l| l.pixels.clone())
            .collect::<Vec<_>>();
        let history = app.editor.session.doc.history_bytes();
        assert!(app
            .editor
            .layer_row_selection(&ctx, ids[0], &all, Modifiers::NONE));
        assert_eq!(selected(&app), vec![ids[0]]);
        assert!(app
            .editor
            .layer_row_selection(&ctx, ids[2], &all, Modifiers::CTRL));
        assert_eq!(selected(&app), vec![ids[0], ids[2]]);
        assert_eq!(
            app.editor
                .session
                .doc
                .layer_id(app.editor.session.doc.active),
            ids[2]
        );
        assert!(app
            .editor
            .layer_row_selection(&ctx, ids[3], &all, Modifiers::SHIFT));
        assert_eq!(selected(&app), vec![ids[2], ids[3]]);
        let both = Modifiers {
            ctrl: true,
            shift: true,
            ..Modifiers::NONE
        };
        assert!(app.editor.layer_row_selection(&ctx, ids[0], &all, both));
        assert_eq!(selected(&app), ids);
        assert!(app
            .editor
            .layer_row_selection(&ctx, ids[0], &all, Modifiers::CTRL));
        assert_eq!(app.editor.session.doc.active, 1);
        for id in [ids[2], ids[3]] {
            assert!(app
                .editor
                .layer_row_selection(&ctx, id, &all, Modifiers::CTRL));
        }
        assert_eq!(selected(&app), vec![ids[1]]);
        assert!(app
            .editor
            .layer_row_selection(&ctx, ids[1], &all, Modifiers::CTRL));
        assert_eq!(selected(&app), vec![ids[1]]);
        let visible = [0, 2, 3];
        assert!(app
            .editor
            .layer_row_selection(&ctx, ids[0], &visible, Modifiers::NONE));
        assert!(app
            .editor
            .layer_row_selection(&ctx, ids[3], &visible, Modifiers::SHIFT));
        assert_eq!(selected(&app), vec![ids[0], ids[2], ids[3]]);
        assert!(app
            .editor
            .session
            .doc
            .layers
            .iter()
            .all(|layer| layer.visible));
        // An external selection invalidates the old gesture anchor. Add-range
        // keeps explicitly selected layers that are outside the current filter.
        assert!(app.editor.core(
            "layer.selection.set",
            json!({"layer_ids":[ids[0],ids[1]],"active_layer_id":ids[0]})
        ));
        assert!(app.editor.layer_row_selection(&ctx, ids[3], &visible, both));
        assert_eq!(selected(&app), ids);
        assert_eq!(
            app.editor
                .session
                .doc
                .layers
                .iter()
                .map(|l| l.pixels.clone())
                .collect::<Vec<_>>(),
            pixels
        );
        assert_eq!(app.editor.session.doc.history_bytes(), history);
    }
    #[test]
    fn layers_mixed_property_click_preserves_other_fields_and_commits_pending_active_name_first() {
        let mut app = layers();
        let ids = (0..2)
            .map(|i| app.editor.session.doc.layer_id(i))
            .collect::<Vec<_>>();
        assert!(app.editor.core("layer.set",json!({"layer_id":ids[0],"alpha_locked":true,"position_locked":true,"color_label":"red"})));
        assert!(app
            .editor
            .core("layer.set", json!({"layer_id":ids[1],"color_label":"blue"})));
        assert!(app.editor.core(
            "layer.selection.set",
            json!({"layer_ids":ids,"active_layer_id":ids[0]})
        ));
        let before = ids
            .iter()
            .map(|id| {
                LayerProperties::read(
                    &app.editor,
                    app.editor.session.doc.layer_index(*id).unwrap(),
                )
            })
            .collect::<Vec<_>>();
        let ctx = Context::default();
        let size = vec2(244., 1100.);
        for n in 0..3 {
            panel_frame(&mut app, &ctx, size, vec![], n as f64);
        }
        let edit = Id::new(("layer-name", app.editor.session.doc.identity, ids[0]));
        ctx.data_mut(|data| data.insert_temp(edit, "Finished Ink".to_owned()));
        ctx.memory_mut(|memory| memory.request_focus(edit));
        let output = panel_frame(&mut app, &ctx, size, vec![], 3.);
        let p = output
            .shapes
            .iter()
            .find_map(|shape| label(&shape.shape, "Lock Layer Transparency"))
            .unwrap();
        app.editor.session.replay_boundary().unwrap();
        let events = app
            .editor
            .session
            .replay_journal(false)
            .unwrap()
            .entries
            .len();
        panel_frame(
            &mut app,
            &ctx,
            size,
            vec![
                Event::PointerMoved(p),
                Event::PointerButton {
                    pos: p,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                },
                Event::PointerButton {
                    pos: p,
                    button: PointerButton::Primary,
                    pressed: false,
                    modifiers: Modifiers::NONE,
                },
            ],
            4.,
        );
        assert_eq!(app.editor.session.doc.layer_name(0), "Finished Ink");
        assert_eq!(app.editor.session.doc.layer_name(1), "Sketch 下描き");
        for (i, previous) in before.iter().enumerate() {
            let after = LayerProperties::read(&app.editor, i);
            assert!(after.alpha);
            assert_eq!(
                (after.pixels, after.position, after.color),
                (previous.pixels, previous.position, previous.color)
            );
        }
        let journal = app.editor.session.replay_journal(false).unwrap();
        assert_eq!(journal.entries.len(), events + 2);
        let recorded = journal.events(events, 2).unwrap();
        assert_eq!(recorded["events"][0]["source"]["action"], "layer.rename");
        assert_eq!(
            recorded["events"][1]["source"]["args"]["args"],
            json!({"alpha_locked":true})
        );
        assert!(app.editor.core("history.undo", json!({})));
        assert_eq!(app.editor.session.doc.layer_name(0), "Finished Ink");
        assert!(LayerProperties::read(&app.editor, 0) == before[0]);
        assert!(LayerProperties::read(&app.editor, 1) == before[1]);
        assert!(app.editor.core("history.undo", json!({})));
        assert_eq!(app.editor.session.doc.layer_name(0), "Ink 墨");
    }
    #[test]
    fn layers_batch_menu_clear_delete_reorder_and_duplicate_each_have_one_event_and_one_undo() {
        for (title, command) in [
            ("Clear Selected Layers", "layer.clear"),
            ("Delete Selected Layers", "layer.delete"),
            ("Move Selected Layers Up", "layer.move"),
            ("Move Selected Layers Down", "layer.move"),
            ("Duplicate Selected Layers", "layer.duplicate"),
        ] {
            let (mut app, ids) = native_multi();
            let before = app.editor.session.doc.composition();
            let pixels = app
                .editor
                .session
                .doc
                .layers
                .iter()
                .map(|layer| layer.pixels.clone())
                .collect::<Vec<_>>();
            let action = menu_click(&mut app, title);
            assert_eq!(action.action, "layer.batch");
            assert_eq!(action.args["action"], command);
            assert_eq!(action.args["layer_ids"], json!([ids[1], ids[2]]));
            app.editor.session.replay_boundary().unwrap();
            let events = app
                .editor
                .session
                .replay_journal(false)
                .unwrap()
                .entries
                .len();
            app.editor.dispatch_layer_pending(vec![action]);
            assert_eq!(
                app.editor
                    .session
                    .replay_journal(false)
                    .unwrap()
                    .entries
                    .len(),
                events + 1,
                "{title}: {}",
                app.editor.status
            );
            let order = (0..app.editor.session.doc.layers.len())
                .map(|i| app.editor.session.doc.layer_id(i))
                .collect::<Vec<_>>();
            match title {
                "Clear Selected Layers" => {
                    for i in [1, 2] {
                        assert!(app.editor.session.doc.layers[i]
                            .pixels
                            .iter()
                            .all(|p| *p == 0));
                    }
                }
                "Delete Selected Layers" => assert_eq!(order, vec![ids[0], ids[3]]),
                "Move Selected Layers Up" => {
                    assert_eq!(order, vec![ids[0], ids[3], ids[1], ids[2]])
                }
                "Move Selected Layers Down" => {
                    assert_eq!(order, vec![ids[1], ids[2], ids[0], ids[3]])
                }
                "Duplicate Selected Layers" => {
                    assert_eq!(order.len(), 6);
                    assert!(selected(&app).iter().all(|id| !ids.contains(id)));
                }
                _ => unreachable!(),
            }
            let allocated = app.editor.session.doc.composition().next_layer_id;
            assert!(app.editor.core("history.undo", json!({})), "{title}");
            let mut restored = app.editor.session.doc.composition();
            if command == "layer.duplicate" {
                // Undo removes the copies without reusing their stable IDs.
                assert_eq!(restored.next_layer_id, allocated);
                assert!(restored.next_layer_id > before.next_layer_id);
                restored.next_layer_id = before.next_layer_id;
            }
            assert_eq!(restored, before, "{title}");
            assert_eq!(
                app.editor
                    .session
                    .doc
                    .layers
                    .iter()
                    .map(|layer| layer.pixels.clone())
                    .collect::<Vec<_>>(),
                pixels,
                "{title}"
            );
        }
    }
    #[test]
    fn layers_pending_dispatch_preserves_explicit_revision_conflicts() {
        let mut app = layers();
        let ids = selected(&app);
        let mut action = batch_action("layer.set", &ids, json!({"visible":false}));
        action.expected_revision = Some(app.editor.session.revision.saturating_sub(1));
        let before = app.editor.session.state();
        app.editor.dispatch_layer_pending(vec![action]);
        assert_eq!(app.editor.session.state(), before);
        assert!(app.editor.status.contains("revision_conflict"));
    }
    fn contact_samples(editor: &mut Editor, start: usize) -> Vec<Value> {
        let journal = editor.session.replay_journal(false).unwrap();
        let events = journal
            .events(start, journal.entries.len() - start)
            .unwrap();
        let mut samples = events["events"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|event| event["source"]["kind"] == "pointer")
            .flat_map(|event| event["source"]["samples"].as_array().unwrap().clone())
            .collect::<Vec<_>>();
        samples.extend(
            serde_json::to_value(&editor.session.replay_samples)
                .unwrap()
                .as_array()
                .unwrap()
                .clone(),
        );
        samples
    }
    #[test]
    fn layers_pending_group_actions_keep_locally_owned_brush_and_hand_contacts_intact() {
        for tool in [Tool::Brush, Tool::Hand] {
            for (command, policy_change) in [
                ("group.merge", false),
                ("group.set", false),
                ("group.set", true),
                ("group.move", false),
                ("layer.merge_visible", false),
                ("layer.merge_selected", false),
                ("layer.merge", false),
            ] {
                let (mut app, ids) = native_multi();
                let group = app.editor.session.apply(crate::application::Action::new(
                    "group.create",
                    json!({"members":[{"kind":"layer","id":ids[1]},{"kind":"layer","id":ids[2]}],"name":"Contact guard"}),
                )).unwrap()["result"]["group_id"].as_u64().unwrap();
                let sample = crate::application::Pointer {
                    phase: crate::application::PointerPhase::Down,
                    x: 3.,
                    y: 3.,
                    pressure: 0.3,
                    time: 0,
                    pen: true,
                    eraser: false,
                    tool_override: Some(tool),
                    view_x: Some(300.),
                    view_y: Some(300.),
                };
                app.editor.session.pointer(sample).unwrap();
                app.editor.sync_from_session();
                app.editor.input_owned = true;
                app.editor.pen_active = true;
                app.editor.pressure = sample.pressure;
                app.editor.pen_hover = Some(pos2(300., 300.));
                app.editor.panning = (tool == Tool::Hand).then_some(pos2(300., 300.));
                assert!(app.editor.session.stroke.active());
                assert!(app.editor.session.pointer_checkpoint.is_some());
                assert_eq!(app.editor.drawing, tool == Tool::Brush);
                let ctx = Context::default();
                app.editor.focus_group_ui(&ctx, Some(group));
                let action = match command {
                    "group.set" => crate::application::Action::new(
                        command,
                        if policy_change {
                            json!({"group_id":group,"compositing":"pass_through"})
                        } else {
                            json!({"group_id":group,"opacity":0.5})
                        },
                    ),
                    "group.move" => crate::application::Action::new(
                        command,
                        json!({"items":[{"kind":"group","id":group}],"parent_id":0,"index":0}),
                    ),
                    "layer.merge_visible" => menu_click(&mut app, "Merge Visible"),
                    "layer.merge_selected" => menu_click(&mut app, "Merge Selected Layers"),
                    "layer.merge" => crate::application::Action::new(command, json!({})),
                    _ => crate::application::Action::new(command, json!({ "group_id": group })),
                };
                let state = app.editor.session.state();
                let pixels = app
                    .editor
                    .session
                    .doc
                    .layers
                    .iter()
                    .map(|layer| layer.pixels.clone())
                    .collect::<Vec<_>>();
                let history = app.editor.session.doc.history_bytes();
                let samples = serde_json::to_value(&app.editor.session.replay_samples).unwrap();
                let last = serde_json::to_value(app.editor.session.last_pointer).unwrap();
                let panning = app.editor.panning;
                let pen = (
                    app.editor.pen_active,
                    app.editor.pen_eraser,
                    app.editor.pressure,
                    app.editor.pen_hover,
                );
                let events = app
                    .editor
                    .session
                    .replay_journal(false)
                    .unwrap()
                    .entries
                    .len();
                app.editor
                    .dispatch_layer_pending_ui(vec![action], Some(&ctx));
                assert!(
                    app.editor.status.contains("stroke_active"),
                    "{tool:?}/{command}: {}",
                    app.editor.status
                );
                assert_eq!(app.editor.session.state(), state, "{tool:?}/{command}");
                assert_eq!(
                    app.editor
                        .session
                        .doc
                        .layers
                        .iter()
                        .map(|layer| layer.pixels.clone())
                        .collect::<Vec<_>>(),
                    pixels
                );
                assert_eq!(app.editor.session.doc.history_bytes(), history);
                // The journal may flush a partial pointer chunk to audit this rejected action.
                // Recorded and still-pending samples together must retain every pressure point.
                assert_eq!(
                    serde_json::json!(contact_samples(&mut app.editor, events)),
                    samples
                );
                assert_eq!(
                    serde_json::to_value(app.editor.session.last_pointer).unwrap(),
                    last
                );
                let journal = app.editor.session.replay_journal(false).unwrap();
                let recorded = journal
                    .events(events, journal.entries.len() - events)
                    .unwrap();
                assert_eq!(
                    recorded["events"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .filter(|event| event["source"]["action"] == command)
                        .count(),
                    1
                );
                assert!(recorded["events"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|event| event["source"]["kind"] == "pointer")
                    .all(|event| event["source"]["complete"] == false));
                assert!(app.editor.input_owned);
                assert_eq!(app.editor.drawing, tool == Tool::Brush);
                assert_eq!(app.editor.panning, panning);
                assert_eq!(
                    (
                        app.editor.pen_active,
                        app.editor.pen_eraser,
                        app.editor.pressure,
                        app.editor.pen_hover
                    ),
                    pen
                );
                assert!(app.editor.session.stroke.active());
                assert!(app.editor.session.pointer_checkpoint.is_some());
                assert_eq!(app.editor.focused_group_ui(&ctx), Some(group));
                app.editor
                    .session
                    .pointer(crate::application::Pointer {
                        phase: crate::application::PointerPhase::Move,
                        x: 5.,
                        pressure: 0.85,
                        time: 20,
                        ..sample
                    })
                    .unwrap();
                assert!(app.editor.session.stroke.active());
                let continued = contact_samples(&mut app.editor, events);
                assert_eq!(continued.len(), 2);
                assert_eq!(continued[0], serde_json::to_value(sample).unwrap());
                assert_eq!(
                    app.editor.session.replay_samples.last().unwrap().pressure,
                    0.85
                );
                app.editor
                    .session
                    .pointer(crate::application::Pointer {
                        phase: crate::application::PointerPhase::Up,
                        x: 6.,
                        pressure: 0.4,
                        time: 40,
                        ..sample
                    })
                    .unwrap();
                assert!(!app.editor.session.stroke.active());
                assert!(app.editor.session.pointer_checkpoint.is_none());
                let completed = contact_samples(&mut app.editor, events);
                assert_eq!(completed.len(), 3);
                assert_eq!(completed[0], continued[0]);
                assert_eq!(completed[1], continued[1]);
                assert_eq!(completed[2]["phase"], "up");
                assert_eq!(completed[2]["pressure"], serde_json::json!(0.4f32));
            }
        }
    }
    #[test]
    fn layers_selected_merge_menu_uses_explicit_noncontiguous_ids_and_optional_review() {
        let (mut app, ids) = native_multi();
        app.editor.session.runtime = "desktop";
        assert!(app.editor.core(
            "layer.selection.set",
            json!({"layer_ids":[ids[2],ids[0]],"active_layer_id":ids[2]})
        ));
        let before = app.editor.session.doc.composition();
        let review = menu_click(&mut app, "Review Selected Merge…");
        assert_eq!(review.action, "layer.merge_selected.open");
        assert_eq!(review.args, json!({"layer_ids":[ids[0],ids[2]]}));
        app.editor
            .dispatch_layer_pending_ui(vec![review], Some(&Context::default()));
        assert_eq!(app.editor.session.doc.composition(), before);
        assert_eq!(
            app.editor.session.ui_effects.back().unwrap()["value"]["layer_ids"],
            json!([ids[0], ids[2]])
        );
        let action = menu_click(&mut app, "Merge Selected Layers");
        assert_eq!(action.action, "layer.merge_selected");
        assert_eq!(action.args, json!({"layer_ids":[ids[0],ids[2]]}));
        let preserved = app.editor.session.doc.layers
            [app.editor.session.doc.layer_index(ids[1]).unwrap()]
        .pixels
        .clone();
        let revision = app.editor.session.revision;
        app.editor
            .dispatch_layer_pending_ui(vec![action], Some(&Context::default()));
        assert_eq!(
            app.editor.session.revision,
            revision + 1,
            "{}",
            app.editor.status
        );
        assert_eq!(app.editor.session.doc.layers.len(), 3);
        assert_eq!(
            app.editor
                .session
                .doc
                .layer_id(app.editor.session.doc.active),
            ids[2]
        );
        assert_eq!(
            app.editor.session.doc.layers[app.editor.session.doc.layer_index(ids[1]).unwrap()]
                .pixels,
            preserved
        );
    }
    #[test]
    fn layers_merge_visible_menu_accepts_grouped_singletons_and_ignores_ancestor_hidden_locks() {
        for singleton in [true, false] {
            let (mut app, ids) = native_multi();
            let members = if singleton {
                vec![ids[1]]
            } else {
                vec![ids[1], ids[2]]
            };
            let group = app.editor.session.apply(crate::application::Action::new(
                "group.create",json!({"members":members.iter().map(|id|json!({"kind":"layer","id":id})).collect::<Vec<_>>(),"name":"Visibility"})
            )).unwrap()["result"]["group_id"].as_u64().unwrap();
            if singleton {
                for id in [ids[0], ids[2], ids[3]] {
                    assert!(app
                        .editor
                        .core("layer.set", json!({"layer_id":id,"visible":false})));
                }
                assert!(app
                    .editor
                    .core("group.set", json!({"group_id":group,"opacity":0.5})));
                assert!(app.editor.core("layer.select", json!({"layer_id":ids[1]})));
            } else {
                for id in &members {
                    assert!(app.editor.core(
                        "layer.set",
                        json!({"layer_id":id,"pixel_locked":true,"alpha_locked":true})
                    ));
                }
                assert!(app
                    .editor
                    .core("group.set", json!({"group_id":group,"visible":false})));
                assert!(app.editor.core("layer.select", json!({"layer_id":ids[0]})));
            }
            let effective: Vec<_> = (0..app.editor.session.doc.layers.len())
                .filter(|i| app.editor.session.doc.layer_visible(*i))
                .map(|i| app.editor.session.doc.layer_id(i))
                .collect();
            assert_eq!(
                effective,
                if singleton {
                    vec![ids[1]]
                } else {
                    vec![ids[0], ids[3]]
                }
            );
            let hidden = if singleton {
                vec![]
            } else {
                members
                    .iter()
                    .map(|id| {
                        let i = app.editor.session.doc.layer_index(*id).unwrap();
                        (
                            *id,
                            app.editor.session.doc.layers[i].pixels.clone(),
                            LayerProperties::read(&app.editor, i),
                        )
                    })
                    .collect::<Vec<_>>()
            };
            let action = menu_click(&mut app, "Merge Visible");
            assert_eq!(action.action, "layer.merge_visible");
            assert_eq!(action.args, json!({}));
            let revision = app.editor.session.revision;
            app.editor.session.replay_boundary().unwrap();
            let events = app
                .editor
                .session
                .replay_journal(false)
                .unwrap()
                .entries
                .len();
            app.editor
                .dispatch_layer_pending_ui(vec![action], Some(&Context::default()));
            assert_eq!(
                app.editor.session.revision,
                revision + 1,
                "{}",
                app.editor.status
            );
            assert_eq!(
                app.editor
                    .session
                    .replay_journal(false)
                    .unwrap()
                    .entries
                    .len(),
                events + 1
            );
            let target = *effective.last().unwrap();
            assert_eq!(
                app.editor
                    .session
                    .doc
                    .layer_id(app.editor.session.doc.active),
                target
            );
            assert_eq!(
                app.editor
                    .session
                    .doc
                    .layer_parent_id(app.editor.session.doc.active),
                0
            );
            if singleton {
                assert_eq!(
                    app.editor.session.doc.layers[app.editor.session.doc.active].opacity,
                    255
                );
            }
            for (id, pixels, properties) in hidden {
                let index = app.editor.session.doc.layer_index(id).unwrap();
                assert_eq!(app.editor.session.doc.layers[index].pixels, pixels);
                assert!(LayerProperties::read(&app.editor, index) == properties);
            }
        }
    }
    #[test]
    fn layers_merge_visible_menu_still_disables_consumed_locks_and_flat_singletons() {
        let (mut app, ids) = native_multi();
        for id in [ids[0], ids[2], ids[3]] {
            assert!(app
                .editor
                .core("layer.set", json!({"layer_id":id,"visible":false})));
        }
        assert!(menu_choice(&mut app, "Merge Visible").is_none());
        app.editor
            .session
            .apply(crate::application::Action::new(
                "group.create",
                json!({"members":[{"kind":"layer","id":ids[1]}],"name":"Protected"}),
            ))
            .unwrap();
        for lock in ["pixel_locked", "alpha_locked"] {
            let mut args = json!({"layer_id":ids[1]});
            args[lock] = json!(true);
            assert!(app.editor.core("layer.set", args));
            assert!(menu_choice(&mut app, "Merge Visible").is_none());
            let mut args = json!({"layer_id":ids[1]});
            args[lock] = json!(false);
            assert!(app.editor.core("layer.set", args));
        }
    }
    #[test]
    fn unsupported_new_blend_property_drafts_do_not_finish_local_brush_or_hand_contacts() {
        struct Legacy(Arc<dyn crate::engine::graph::Renderer>);
        impl crate::engine::graph::Renderer for Legacy {
            fn supports_transparent(&self) -> bool {
                self.0.supports_transparent()
            }
            fn render(
                &self,
                nodes: &[micopi_plugin_api::CompositeNode],
                layers: &[micopi_plugin_api::CompositeLayer],
                width: u32,
                height: u32,
                output: &mut micopi_plugin_api::Pixels,
            ) -> Result<(), String> {
                self.0.render(nodes, layers, width, height, output)
            }
        }
        for tool in [Tool::Brush, Tool::Hand] {
            for batch in [false, true] {
                let (mut app, ids) = native_multi();
                let original = app.editor.session.doc.renderer.clone().unwrap();
                app.editor.session.doc.renderer = Some(Arc::new(Legacy(original)));
                let sample = crate::application::Pointer {
                    phase: crate::application::PointerPhase::Down,
                    x: 3.,
                    y: 3.,
                    pressure: 0.3,
                    time: 0,
                    pen: true,
                    eraser: false,
                    tool_override: Some(tool),
                    view_x: Some(300.),
                    view_y: Some(300.),
                };
                app.editor.session.pointer(sample).unwrap();
                app.editor.sync_from_session();
                app.editor.input_owned = true;
                app.editor.pen_active = true;
                app.editor.pressure = sample.pressure;
                app.editor.panning = (tool == Tool::Hand).then_some(pos2(300., 300.));
                let state = app.editor.session.state();
                let pixels = app
                    .editor
                    .session
                    .doc
                    .layers
                    .iter()
                    .map(|layer| layer.pixels.clone())
                    .collect::<Vec<_>>();
                let history = app.editor.session.doc.history_bytes();
                let events = app
                    .editor
                    .session
                    .replay_journal(false)
                    .unwrap()
                    .entries
                    .len();
                let action = if batch {
                    batch_action("layer.set", &ids[1..=2], json!({"blend_mode":"color_burn"}))
                } else {
                    crate::application::Action::new(
                        "layer.set",
                        json!({"layer_id":ids[2],"blend_mode":"color_burn"}),
                    )
                };
                app.editor
                    .dispatch_layer_pending_ui(vec![action], Some(&Context::default()));
                assert!(
                    app.editor
                        .status
                        .contains("The compositor does not support this blend mode"),
                    "{}",
                    app.editor.status
                );
                assert_eq!(app.editor.session.state(), state);
                assert_eq!(
                    app.editor
                        .session
                        .doc
                        .layers
                        .iter()
                        .map(|layer| layer.pixels.clone())
                        .collect::<Vec<_>>(),
                    pixels
                );
                assert_eq!(app.editor.session.doc.history_bytes(), history);
                assert!(app.editor.session.stroke.active());
                assert!(app.editor.session.pointer_checkpoint.is_some());
                assert!(app.editor.input_owned && app.editor.pen_active);
                assert_eq!(app.editor.drawing, tool == Tool::Brush);
                assert_eq!(
                    app.editor.panning,
                    (tool == Tool::Hand).then_some(pos2(300., 300.))
                );
                assert_eq!(app.editor.pressure, 0.3);
                assert_eq!(
                    contact_samples(&mut app.editor, events),
                    vec![serde_json::to_value(sample).unwrap()]
                );
                app.editor
                    .session
                    .pointer(crate::application::Pointer {
                        phase: crate::application::PointerPhase::Move,
                        x: 5.,
                        pressure: 0.9,
                        time: 20,
                        ..sample
                    })
                    .unwrap();
                assert!(app.editor.session.stroke.active());
                app.editor
                    .session
                    .pointer(crate::application::Pointer {
                        phase: crate::application::PointerPhase::Up,
                        x: 6.,
                        pressure: 0.4,
                        time: 40,
                        ..sample
                    })
                    .unwrap();
                let samples = contact_samples(&mut app.editor, events);
                assert_eq!(samples.len(), 3);
                assert_eq!(samples[1]["pressure"], json!(0.9f32));
                assert_eq!(samples[2]["phase"], "up");
                assert!(!app.editor.session.stroke.active());
            }
        }
    }
    #[test]
    fn layers_new_selection_and_batch_controls_keep_external_hand_contacts_intact() {
        let (mut app, ids) = native_multi();
        assert!(app.editor.core("tool.select", json!({"tool":"hand"})));
        assert!(app.editor.core(
            "canvas.pointer",
            json!({"phase":"down","x":2,"y":2,"time":0})
        ));
        let state = app.editor.session.state();
        assert!(!app.editor.layer_row_selection(
            &Context::default(),
            ids[0],
            &[0, 1, 2, 3],
            Modifiers::NONE
        ));
        assert_eq!(app.editor.session.state(), state);
        app.editor.dispatch_layer_pending(vec![batch_action(
            "layer.clear",
            &[ids[1], ids[2]],
            json!({}),
        )]);
        assert_eq!(app.editor.session.state(), state);
        assert!(app.editor.session.stroke.active());
        assert!(app.editor.session.pointer_checkpoint.is_some());
        assert!(app
            .editor
            .core("canvas.pointer", json!({"phase":"up","x":2,"y":2,"time":1})));
    }
    #[test]
    fn layer_icon_controls_keep_square_targets_when_a_font_glyph_is_unavailable() {
        let ctx = Context::default();
        let a = crate::configuration::Appearance::default();
        theme::fonts(&ctx);
        theme::apply(&ctx, &a);
        // Exercise a missing-glyph path without depending on the shipped subset.
        let missing = char::from_u32(0x10ffff).unwrap();
        let mut rects = [Rect::NOTHING; 2];
        let mut clicked = false;
        for frame in 0..4 {
            let events = if frame == 3 {
                let p = rects[0].max - vec2(2., 2.);
                vec![
                    Event::PointerMoved(p),
                    Event::PointerButton {
                        pos: p,
                        button: PointerButton::Primary,
                        pressed: true,
                        modifiers: Modifiers::NONE,
                    },
                    Event::PointerButton {
                        pos: p,
                        button: PointerButton::Primary,
                        pressed: false,
                        modifiers: Modifiers::NONE,
                    },
                ]
            } else {
                vec![]
            };
            let _ = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(176., 200.))),
                    events,
                    time: Some(frame as f64),
                    focused: true,
                    ..Default::default()
                },
                |ctx| {
                    assert!(!ctx.fonts_mut(|fonts| fonts.has_glyph(
                        &FontId::new(a.icon_size, FontFamily::Name("Material".into())),
                        missing
                    )));
                    CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                        ui.horizontal(|ui| {
                            let response = ui.add(layer_icon_button(&a, missing, false));
                            rects[0] = response.rect;
                            clicked |= response.clicked();
                            rects[1] = egui::containers::menu::MenuButton::from_button(
                                layer_icon_button(&a, missing, false),
                            )
                            .ui(ui, |ui| {
                                ui.label("Filters");
                            })
                            .0
                            .rect;
                        });
                    });
                },
            );
            for rect in rects {
                assert!(
                    rect.width() >= layer_icon_side(&a) && rect.height() >= layer_icon_side(&a),
                    "{rect:?}"
                );
            }
        }
        assert!(
            clicked,
            "the outer corner of the square target must receive input"
        );
    }
    #[test]
    fn layers_names_filters_and_properties_fit_narrow_cjk_panels() {
        let old_language = crate::i18n::current();
        let name = "原稿下描き 레이어 Inking ".repeat(7);
        for language in crate::i18n::Language::ALL {
            for width in [176., 244., 480.] {
                let mut app = layers();
                app.editor.settings.ui.language = language;
                assert!(app.editor.core("layer.rename", json!({ "name": name })));
                assert!(app.editor.core("layer.set",json!({"alpha_locked":true,"pixel_locked":true,"position_locked":true,"color_label":"green"})));
                let ids = (0..app.editor.session.doc.layers.len())
                    .map(|i| app.editor.session.doc.layer_id(i))
                    .collect::<Vec<_>>();
                assert!(app.editor.core("layer.selection.set",json!({"layer_ids":ids,"active_layer_id":app.editor.session.doc.layer_id(app.editor.session.doc.active)})));
                let state = app.editor.session.state();
                let ctx = Context::default();
                let size = vec2(width, 1100.);
                for n in 0..3 {
                    panel_frame(&mut app, &ctx, size, vec![], n as f64);
                }
                let output = panel_frame(&mut app, &ctx, size, vec![], 3.);
                let find = crate::i18n::text_in(language, "Find Layers");
                let p = output
                    .shapes
                    .iter()
                    .find_map(|s| label(&s.shape, &find))
                    .unwrap();
                assert!(
                    Rect::from_min_size(Pos2::ZERO, size).contains(p),
                    "{language:?} search outside {width}"
                );
                for (code, minimum) in [('\u{e3ec}', 1), ('\u{e899}', 2), ('\u{e89f}', 2)] {
                    let count=output.shapes.iter().filter(|shape|matches!(&shape.shape,Shape::Text(text)
                        if text.galley.text()==code.to_string() && text.galley.job.sections.iter().all(|section|section.format.font_id.family==FontFamily::Name("Material".into())))).count();
                    assert!(count >= minimum, "{language:?}: Material badge {code}");
                }
                let shape=output.shapes.iter().find(|s|matches!(&s.shape,Shape::Text(t) if t.galley.text()==name && t.galley.elided)).expect("long row name must be elided");
                let Shape::Text(t) = &shape.shape else {
                    unreachable!()
                };
                let bounds = t.galley.rect.translate(t.pos.to_vec2());
                assert!(
                    shape.clip_rect.contains_rect(bounds),
                    "{language:?}: name clip {bounds:?} vs {:?}",
                    shape.clip_rect
                );
                assert!(
                    Rect::from_min_size(Pos2::ZERO, size).contains_rect(bounds),
                    "{language:?}: name overflow at {width}"
                );
                assert_eq!(app.editor.session.state(), state);
            }
        }
        crate::i18n::set_language(old_language);
    }
}
