//! Turn direct raster matches into an explicit, stable selection.
use super::*;

pub(super) struct SearchRows {
    pub(super) rows: Arc<[usize]>,
    pub(super) groups: Option<Arc<groups::Data>>,
}

impl LayerFilter {
    pub(super) fn sanitize_query(&mut self) {
        self.query.retain(|c| !c.is_control());
        // The shared query contract counts bytes. TextEdit counts characters.
        while self.query.len() > 512 {
            self.query.pop();
        }
    }
}

impl Editor {
    pub(super) fn layer_search_rows(
        &mut self,
        ctx: &Context,
        filter: &LayerFilter,
    ) -> Result<SearchRows, String> {
        if self.session.doc.has_mixed_stack() {
            let result = self.group_query_ui(ctx, filter)?;
            Ok(SearchRows {
                rows: result.layers.clone(),
                groups: Some(result),
            })
        } else {
            Ok(SearchRows {
                rows: self.cached_layer_indices(ctx, filter)?,
                groups: None,
            })
        }
    }

    /// The mixed stack also contains ancestor and descendant context rows.
    /// Only a direct match can become the keyboard destination.
    pub(super) fn jump_to_layer_match(
        &mut self,
        ctx: &Context,
        rows: &[usize],
        groups: Option<&groups::Data>,
    ) -> bool {
        if self.layer_match_contact() {
            return false;
        }
        let index = if let Some(data) = groups {
            let Some(row) = data.rows.iter().find(|row| row.matched) else {
                return false;
            };
            match row.kind.as_str() {
                "group" => {
                    self.focus_group_ui(ctx, Some(row.id));
                    ctx.request_repaint();
                    return false;
                }
                "adjustment" => {
                    self.focus_adjustment_ui(ctx, Some(row.id));
                    ctx.request_repaint();
                    return false;
                }
                "layer" => self.session.doc.layer_index(row.id),
                _ => None,
            }
        } else {
            rows.last().copied()
        };
        index.is_some_and(|i| self.select_layer_matches(ctx, &[i], false))
    }

    pub(super) fn select_layer_matches(
        &mut self,
        ctx: &Context,
        matches: &[usize],
        append: bool,
    ) -> bool {
        if matches.is_empty() || self.layer_match_contact() {
            return false;
        }
        let doc = &self.session.doc;
        // The group query may be in ID order, while the panel displays the
        // reversed storage order. Choose the topmost match if focus must move.
        let ids: Vec<_> = (0..doc.layers.len())
            .filter(|&i| matches.contains(&i) || (append && doc.layer_selected(i)))
            .map(|i| doc.layer_id(i))
            .collect();
        if ids.is_empty() {
            return false;
        }
        let identity = doc.identity;
        let mut args = json!({"layer_ids": ids});
        if !ids.contains(&doc.layer_id(doc.active)) {
            // Explicit activation returns to pixels. Omitting it when the
            // active layer remains selected preserves an existing mask target.
            args["active_layer_id"] = json!(ids.last().unwrap());
        }
        let changed = ids != doc.selected_layer_ids();
        if changed
            && !self.core_at_revision("layer.selection.set", args, Some(self.session.revision))
        {
            return false;
        }
        self.focus_group_ui(ctx, None);
        ctx.data_mut(|data| data.remove::<LayerAnchor>(layer_anchor_key(identity)));
        ctx.request_repaint();
        changed
    }

    fn layer_match_contact(&self) -> bool {
        self.backend_contact_active() || self.input_owned || self.drawing || self.panning.is_some()
    }

    pub(super) fn layer_match_buttons(
        &mut self,
        ui: &mut Ui,
        matches: &[usize],
        filter: &mut LayerFilter,
    ) -> bool {
        let doc = &self.session.doc;
        let missing = matches.iter().any(|&i| !doc.layer_selected(i));
        let outside = (0..doc.layers.len()).any(|i| doc.layer_selected(i) && !matches.contains(&i));
        let inspection = self.focused_group_ui(ui.ctx()).is_some()
            || self.focused_adjustment_ui(ui.ctx()).is_some();
        let enabled = !matches.is_empty() && !self.layer_match_contact();
        // An external edit between press and release invalidates the button.
        let key = ("select-layer-matches", doc.identity, self.session.revision);
        let mut mode = None;
        // Earlier property controls can widen the parent past a narrow dock.
        // Keep the entire button row inside the visible panel, including CJK.
        let width = ui
            .available_width()
            .min((ui.clip_rect().right() - ui.next_widget_position().x).max(0.));
        ui.push_id(key, |ui| {
            ui.set_max_width(width);
            ui.horizontal_wrapped(|ui| {
                if ui.add_enabled(enabled && (missing || outside || inspection),
                    Button::new(tr("Select Matches")).small())
                    .on_hover_text(tr("Replace the selection with matching layers only. If needed, activate the topmost match."))
                    .clicked() {
                    mode = Some(false);
                }
                if ui.add_enabled(enabled && missing && outside,
                    Button::new(tr("Add Matches")).small())
                    .on_hover_text(tr("Keep the current selection and add matching layers."))
                    .clicked() {
                    mode = Some(true);
                }
                if ui.small_button(tr("Clear Filters")).clicked() {
                    *filter = LayerFilter::default();
                }
            });
        });
        mode.is_some_and(|append| self.select_layer_matches(ui.ctx(), matches, append))
    }
}
