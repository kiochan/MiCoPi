//! Dragging changes only presentation until one revision-checked group.move.
use super::*;
use crate::engine::groups::{GroupItem, ItemKind};
use egui::DragAndDrop;

#[path = "drop_plan.rs"]
mod plan;
use plan::{Stack, Zone};

struct Drag {
    viewport: ViewportId,
    panel: Id,
    document: u64,
    revision: u64,
    items: Vec<GroupItem>,
    stack: Stack,
}

impl Drag {
    fn capture(editor: &Editor, ui: &Ui, source: GroupItem) -> Self {
        let doc = &editor.session.doc;
        let items = if source.kind == ItemKind::Layer
            && doc
                .layer_index(source.id)
                .is_some_and(|i| doc.layer_selected(i))
        {
            doc.selected_layer_ids()
                .into_iter()
                .map(GroupItem::layer)
                .collect()
        } else {
            vec![source]
        };
        let roots = doc.layer_stack_roots().map_or_else(
            || {
                (0..doc.layers.len())
                    .map(|i| GroupItem::layer(doc.layer_id(i)))
                    .collect()
            },
            |items| items.to_vec(),
        );
        let mut siblings = Vec::with_capacity(1 + doc.layer_groups().len());
        siblings.push((0, roots));
        siblings.extend(
            doc.layer_groups()
                .iter()
                .map(|g| (g.id, g.children.clone())),
        );
        let shared = doc
            .adjustments()
            .iter()
            .filter(|a| a.target_layer_ids.is_some())
            .map(|a| a.id)
            .collect();
        Self {
            viewport: ui.ctx().viewport_id(),
            panel: ui.id(),
            document: doc.identity,
            revision: editor.session.revision,
            items,
            stack: Stack { siblings, shared },
        }
    }

    fn available(&self, editor: &Editor, filtered: bool) -> Result<(), &'static str> {
        if self.document != editor.session.doc.identity || self.revision != editor.session.revision
        {
            return Err("The layer stack changed. Drag again.");
        }
        if filtered {
            return Err("Clear the layer filters before dragging.");
        }
        if !editor.session.doc.graph.linked {
            return Err("Groups require linked layer filters.");
        }
        if editor.backend_contact_active() || editor.input_owned || editor.contact_draft_modal() {
            return Err("Finish the current contact before editing groups");
        }
        Ok(())
    }
}

struct Row {
    item: GroupItem,
    rect: Rect,
    depth: usize,
}

impl Row {
    fn zone(&self, y: f32) -> Zone {
        let t = (y - self.rect.top()) / self.rect.height();
        if self.item.kind == ItemKind::Group && (0.25..0.75).contains(&t) {
            Zone::Inside
        } else if t < 0.5 {
            Zone::Above
        } else {
            Zone::Below
        }
    }
}

/// Keep row bounds only while dragging. This also handles a drag that starts
/// on a lower row and immediately moves up the stack in the same frame.
pub(in crate::desktop) struct Rows {
    rows: Vec<Row>,
    tracking: bool,
    filtered: bool,
}
impl Rows {
    pub(super) fn new(ui: &Ui, filtered: bool) -> Self {
        let clip = ui.clip_rect();
        let tracking = DragAndDrop::has_payload_of_type::<Drag>(ui.ctx())
            || (ui.ctx().dragged_id().is_some()
                && ui.input(|i| i.pointer.press_origin().is_some_and(|p| clip.contains(p))));
        Self {
            rows: Vec::new(),
            tracking,
            filtered,
        }
    }

    pub(in crate::desktop) fn row(
        &mut self,
        editor: &Editor,
        ui: &Ui,
        response: &Response,
        item: GroupItem,
        depth: usize,
        controls: &[Rect],
    ) {
        #[cfg(test)]
        ui.data_mut(|d| {
            d.insert_temp(
                Id::new(("stack-row", item.kind as u8, item.id)),
                response.rect,
            )
        });
        if response.drag_started_by(PointerButton::Primary)
            && ui
                .input(|i| i.pointer.press_origin())
                .is_some_and(|p| !controls.iter().any(|r| r.contains(p)))
            && !editor.backend_contact_active()
            && !editor.input_owned
            && !editor.contact_draft_modal()
        {
            DragAndDrop::set_payload(ui.ctx(), Drag::capture(editor, ui, item));
            self.tracking = true;
        }
        if self.tracking {
            self.rows.push(Row {
                item,
                rect: response.rect,
                depth,
            });
        }
    }

    pub(super) fn finish(
        self,
        editor: &Editor,
        ui: &Ui,
        pending: &mut Vec<crate::application::Action>,
    ) {
        if !self.tracking {
            return;
        }
        let ctx = ui.ctx();
        let Some(drag) = DragAndDrop::payload::<Drag>(ctx) else {
            return;
        };
        if drag.viewport != ctx.viewport_id() || drag.panel != ui.id() {
            return;
        }
        let (focused, position, released, down) = ui.input(|i| {
            (
                i.focused,
                i.pointer.interact_pos(),
                i.pointer.primary_released(),
                i.pointer.primary_down(),
            )
        });
        if !focused || (!down && !released) {
            DragAndDrop::clear_payload(ctx);
            return;
        }
        let Some(p) = position else {
            return;
        };
        let Some(first) = self.rows.first() else {
            return;
        };
        let a = &editor.settings.ui;
        let gap = ui.spacing().item_spacing.y * 0.5;
        let last = self.rows.last().unwrap();
        let bounds = Rect::from_min_max(first.rect.min, last.rect.max)
            .expand2(vec2(0., gap))
            .intersect(ui.clip_rect());
        if !bounds.contains(p) || !ui.rect_contains_pointer(bounds) {
            return;
        }
        if down && !released {
            let edge = (a.control_height * 0.9).min(bounds.height() * 0.22);
            let above = (ui.clip_rect().top() + edge - p.y).max(0.);
            let below = (p.y + edge - ui.clip_rect().bottom()).max(0.);
            let speed = (above - below) * ui.input(|i| i.stable_dt.min(0.05)) * 16.;
            if speed.abs() > 0.01 {
                ui.scroll_with_delta_animation(
                    vec2(0., speed),
                    egui::style::ScrollAnimation::none(),
                );
                ctx.request_repaint();
            }
        }
        let Some(index) = self
            .rows
            .iter()
            .position(|row| p.y <= row.rect.bottom() + gap)
        else {
            return;
        };
        let target = &self.rows[index];
        let zone = target.zone(p.y);
        let placement = drag
            .available(editor, self.filtered)
            .and_then(|_| drag.stack.destination(&drag.items, target.item, zone));
        if released {
            DragAndDrop::clear_payload(ctx);
            if let Ok(dest) = placement {
                let mut action = crate::application::Action::new(
                    "group.move",
                    json!({
                        "items":drag.items,"parent_id":dest.parent,"index":dest.index
                    }),
                );
                action.expected_revision = Some(drag.revision);
                pending.push(action);
            }
            return;
        }
        let c = theme::Colors::new(a);
        for row in &self.rows {
            if drag.items.contains(&row.item) {
                ui.painter()
                    .rect_filled(row.rect, a.corner_radius, c.accent.gamma_multiply(0.12));
            }
        }
        let valid = placement.is_ok();
        let color = if valid {
            c.accent
        } else {
            ui.visuals().error_fg_color
        };
        ctx.set_cursor_icon(if valid {
            CursorIcon::Grabbing
        } else {
            CursorIcon::NotAllowed
        });
        let rect = target.rect;
        if zone == Zone::Inside || !valid {
            ui.painter().rect_stroke(
                rect.shrink(0.75),
                a.corner_radius,
                Stroke::new(1.5, color),
                StrokeKind::Inside,
            );
        } else {
            let left = rect.left()
                + (target.depth as f32 * (a.panel_padding + a.item_spacing))
                    .min(rect.width() * 0.5);
            // Below an expanded folder means below its entire visible subtree.
            let y = if zone == Zone::Above {
                rect.top() - gap
            } else {
                self.rows[index + 1..]
                    .iter()
                    .take_while(|row| row.depth > target.depth)
                    .last()
                    .unwrap_or(target)
                    .rect
                    .bottom()
                    + gap
            };
            ui.painter().line_segment(
                [pos2(left, y), pos2(rect.right(), y)],
                Stroke::new(2., color),
            );
            ui.painter()
                .circle_filled(pos2(left, y), a.item_spacing.clamp(2., 4.), color);
        }
        let title = match placement {
            Err(error) => localize(error).into_owned(),
            Ok(_) => {
                let text = localize(match zone {
                    Zone::Inside => "Move into group",
                    Zone::Above => "Move above",
                    Zone::Below => "Move below",
                });
                if drag.items.len() > 1 {
                    format!("{} · {}", text, drag.items.len())
                } else {
                    text.into_owned()
                }
            }
        };
        let offset = a.item_spacing.max(2.);
        let text_color = if valid { c.text } else { color };
        let width = (rect.width() - 2. * a.panel_padding).max(1.);
        let galley = ui.painter().layout(
            title,
            FontId::proportional(a.small_font_size),
            text_color,
            width,
        );
        let height = (galley.size().y + offset * 2.).max(a.control_height);
        let y = if p.y + height + offset * 2. < ui.clip_rect().bottom() {
            p.y + offset * 2.
        } else {
            p.y - height - offset * 2.
        };
        let label = Rect::from_min_size(
            pos2(rect.left(), y.max(ui.clip_rect().top())),
            vec2(rect.width(), height),
        );
        ui.painter().rect_filled(label, a.corner_radius, c.raised);
        ui.painter().rect_stroke(
            label,
            a.corner_radius,
            Stroke::new(1., color),
            StrokeKind::Inside,
        );
        ui.painter().galley(
            pos2(
                label.left() + a.panel_padding,
                label.center().y - galley.size().y * 0.5,
            ),
            galley,
            text_color,
        );
    }
}
