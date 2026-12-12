//! Transient canvas gesture. A finished drag submits one normal brush.set.
use super::*;
use crate::ui::keymap::InputState;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Source {
    Pen,
    Mouse(PointerButton),
}

#[derive(Clone, Copy)]
pub(in crate::desktop) struct BrushAdjust {
    source: Source,
    viewport: ViewportId,
    document: u64,
    revision: u64,
    center: Pos2,
    scale: f32,
    initial: [f32; 2],
    values: [f32; 2],
    cancelled: bool,
}

impl BrushAdjust {
    fn drag(&mut self, pos: Pos2) {
        if self.cancelled || !pos.is_finite() {
            return;
        }
        let delta = (pos - self.center) / self.scale;
        // A small dead zone on each axis keeps tiny pen tremors from
        // changing hardness on a horizontal drag and vice versa.
        let travel = |d: f32| d.signum() * (d.abs() - 0.2).max(0.);
        let dx = travel(delta.x);
        let dy = travel(delta.y);
        let [radius, hardness] = self.initial;
        self.values = [
            if dx == 0. {
                radius
            } else {
                // Square-root travel gives small pens finer steps and keeps a
                // broad eraser within reach without depending on canvas zoom.
                let side = ((radius * 2.).sqrt() + dx * 1.6).clamp(1., 20.);
                (side * side * 2.).round() * 0.25
            },
            if dy == 0. {
                hardness
            } else {
                ((hardness - dy / 6.).clamp(0., 1.) * 100.).round() / 100.
            },
        ];
    }
}

impl Editor {
    pub(in crate::desktop) fn adjusting_brush(&self) -> bool {
        self.brush_adjust.is_some_and(|draft| !draft.cancelled)
    }

    pub(in crate::desktop) fn brush_adjust_hint(&self, ui: &mut Ui) {
        let keys = &self.settings.keys;
        ui.set_max_width(self.settings.ui.font_size * 21.);
        ui.style_mut().wrap_mode = Some(TextWrapMode::Wrap);
        let mut shown = false;
        for (i, command) in keys.commands().enumerate() {
            if !matches!(
                command.id,
                "hold.brush_adjust" | "hold.brush_adjust_secondary"
            ) {
                continue;
            }
            let binding = keys.label(i);
            if binding.is_empty() {
                continue;
            }
            ui.label(tr(command.title));
            theme::keycaps(ui, &binding);
            shown = true;
        }
        if shown {
            ui.label(tr(
                "Drag horizontally for size and vertically for hardness. Release to apply.",
            ));
        }
    }

    fn adjust_ready(&self) -> bool {
        !self.blocked
            && self.area_mode == 0
            && matches!(self.tool, Tool::Brush | Tool::Eraser)
            && !self.command_sync_blocked()
            && self.transform.is_none()
            && self.liquify.is_none()
            && self.selection_gesture.is_none()
            && self.movement_gesture.is_none()
            && self.area_drag.is_none()
            && !self.input_owned
            && !self.pen_active
            && !self.backend_contact_active()
    }

    fn adjust_current(&self, draft: &BrushAdjust) -> bool {
        !draft.cancelled
            && self.adjust_ready()
            && draft.document == self.session.doc.identity
            && draft.revision == self.session.revision
            && draft.initial == [self.radius, self.hardness]
    }

    pub(in crate::desktop) fn cancel_brush_adjust(&mut self) -> bool {
        if let Some(draft) = self.brush_adjust.as_mut() {
            // Swallow the matching release even after a command or Escape.
            draft.cancelled = true;
            return true;
        }
        false
    }

    pub(super) fn prepare_brush_adjust(&mut self, ctx: &Context) -> bool {
        let Some(draft) = self.brush_adjust else {
            return false;
        };
        if draft.viewport != ctx.viewport_id() || !ctx.input(|i| i.focused) || self.blocked {
            self.brush_adjust = None;
            return false;
        }
        if !self.adjust_current(&draft) {
            self.cancel_brush_adjust();
        }
        draft.source == Source::Pen
    }

    fn start_adjust(&mut self, ctx: &Context, source: Source, pos: Pos2) -> bool {
        if self.area_mode != 0 || !matches!(self.tool, Tool::Brush | Tool::Eraser) || self.blocked {
            return false;
        }
        if self.input_owned || self.pen_active || !pos.is_finite() || !ctx.input(|i| i.focused) {
            return true;
        }
        if matches!(source, Source::Mouse(_)) {
            self.pen_hover = None;
        }
        let values = [self.radius, self.hardness];
        self.brush_adjust = Some(BrushAdjust {
            source,
            viewport: ctx.viewport_id(),
            document: self.session.doc.identity,
            revision: self.session.revision,
            center: pos,
            scale: self.settings.ui.control_height.max(1.),
            initial: values,
            values,
            cancelled: !self.adjust_ready(),
        });
        true
    }

    fn finish_adjust(&mut self, pos: Pos2) {
        let Some(mut draft) = self.brush_adjust.take() else {
            return;
        };
        if !pos.is_finite() || !self.adjust_current(&draft) {
            return;
        }
        draft.drag(pos);
        if draft.values == draft.initial {
            return;
        }
        let [radius, hardness] = draft.values;
        if self.core_at_revision(
            "brush.set",
            serde_json::json!({"radius":radius,"hardness":hardness}),
            Some(draft.revision),
        ) {
            self.radius = self.session.parameters.radius;
            self.hardness = self.session.parameters.hardness;
        }
    }

    pub(super) fn adjust_pen_packet(
        &mut self,
        ctx: &Context,
        phase: PenPhase,
        p: Pos2,
        held: InputState,
        on_canvas: impl FnOnce(Pos2) -> bool,
    ) -> bool {
        if phase == PenPhase::Down {
            // A real new contact recovers if the previous source lost its release.
            self.brush_adjust = None;
            if held.brush_adjust && on_canvas(p) && self.start_adjust(ctx, Source::Pen, p) {
                self.pen_hover = Some(p);
                return true;
            }
            return false;
        }
        let Some(draft) = &mut self.brush_adjust else {
            return false;
        };
        if draft.source != Source::Pen {
            return false;
        }
        match phase {
            PenPhase::Move => draft.drag(p),
            PenPhase::Up => {
                self.pen_hover = Some(p);
                self.finish_adjust(p);
            }
            PenPhase::Cancel | PenPhase::Leave => {
                self.brush_adjust = None;
                self.pen_hover = None;
            }
            _ => {}
        }
        true
    }

    pub(super) fn adjust_mouse_event(
        &mut self,
        ctx: &Context,
        event: &Event,
        held: InputState,
        on_canvas: impl FnOnce(Pos2) -> bool,
    ) -> bool {
        match *event {
            Event::PointerButton {
                pos,
                button,
                pressed: true,
                modifiers,
            } => {
                if let Some(draft) = self.brush_adjust {
                    if draft.source != Source::Mouse(button) && !draft.cancelled {
                        return true;
                    }
                    self.brush_adjust = None;
                }
                // A quick click and modifier release may arrive in the same frame.
                let held = ctx.input(|i| {
                    if modifiers == i.modifiers {
                        return held;
                    }
                    self.settings
                        .keys
                        .held(commands::mod_bits(modifiers), |key| {
                            commands::vk_to_key(key).is_some_and(|key| i.key_down(key))
                        })
                });
                let requested = match button {
                    PointerButton::Primary => held.brush_adjust,
                    PointerButton::Secondary => held.brush_adjust_secondary,
                    _ => false,
                };
                requested && on_canvas(pos) && self.start_adjust(ctx, Source::Mouse(button), pos)
            }
            Event::PointerMoved(pos) if self.brush_adjust.is_some() => {
                self.pen_hover = None;
                self.mouse_position = Some(pos);
                self.brush_adjust.as_mut().unwrap().drag(pos);
                true
            }
            Event::PointerButton {
                pos,
                button,
                pressed: false,
                ..
            } if self.brush_adjust.is_some() => {
                if self
                    .brush_adjust
                    .is_some_and(|d| d.source == Source::Mouse(button))
                {
                    self.finish_adjust(pos);
                }
                true
            }
            Event::PointerGone | Event::WindowFocused(false) if self.brush_adjust.is_some() => {
                self.brush_adjust = None;
                true
            }
            Event::MouseWheel { .. } if self.brush_adjust.is_some() => true,
            _ => false,
        }
    }

    pub(super) fn paint_brush_adjust(
        &self,
        ctx: &Context,
        painter: &Painter,
        c: &theme::Colors,
    ) -> bool {
        let Some(draft) = self.brush_adjust.filter(|d| !d.cancelled) else {
            return false;
        };
        let [radius, hardness] = draft.values;
        let center = draft.center;
        let screen_radius = radius * self.zoom;
        self.paint_symmetry_cursors(ctx, painter, center, screen_radius);
        ctx.set_cursor_icon(CursorIcon::None);
        let a = &self.settings.ui;
        let pad = a.panel_padding.max(3.);
        let gap = a.item_spacing.max(2.);
        let font = FontId::proportional(a.font_size);
        let diameter = radius * 2.;
        let value = if diameter.fract() == 0. {
            format!("{diameter:.0}")
        } else {
            format!("{diameter:.1}")
        };
        let rows = [
            (localize("Size"), format!("{value} px")),
            (localize("Hardness"), format!("{:.0}%", hardness * 100.)),
        ]
        .map(|(key, value)| {
            (
                painter.layout_no_wrap(key.to_string(), font.clone(), c.muted),
                painter.layout_no_wrap(value, font.clone(), c.accent_text),
            )
        });
        let row_height = rows
            .iter()
            .map(|(label, val)| label.size().y.max(val.size().y))
            .fold(0., f32::max);
        let width = rows
            .iter()
            .map(|(label, val)| label.size().x + gap * 3. + val.size().x)
            .fold(0., f32::max);
        let size = vec2(width + 2. * pad, row_height * 2. + gap + 2. * pad);
        let limits = painter.clip_rect().shrink(gap);
        let offset = screen_radius.clamp(pad, draft.scale * 2.) + pad;
        let mut min = center + vec2(offset, pad);
        if min.x + size.x > limits.right() {
            min.x = center.x - offset - size.x;
        }
        min = min.max(limits.min).min((limits.max - size).max(limits.min));
        let rect = Rect::from_min_size(min, size);
        let bg = Color32::from_rgb(c.raised.r(), c.raised.g(), c.raised.b());
        painter.rect(
            rect,
            a.corner_radius,
            bg,
            Stroke::new(1., c.border),
            StrokeKind::Inside,
        );
        for (i, (label, value)) in rows.into_iter().enumerate() {
            let y = rect.top() + pad + i as f32 * (row_height + gap);
            painter.galley(pos2(rect.left() + pad, y), label, c.muted);
            painter.galley(
                pos2(rect.right() - pad - value.size().x, y),
                value,
                c.accent_text,
            );
        }
        true
    }
}
