//! Explicit, one-shot symmetry placement. Ordinary strokes never grab guides.
use super::*;
use crate::application::SymmetryMode;
use serde_json::{json, Value};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Source {
    Pen,
    Mouse,
}

#[derive(Clone, Copy)]
struct Drag {
    source: Source,
    viewport: ViewportId,
    image: Rect,
    mirrors: [bool; 2],
}

#[derive(Clone, Copy)]
pub(in crate::desktop) struct SymmetryPlacement {
    document: u64,
    revision: u64,
    mode: SymmetryMode,
    position: Pos2,
    drag: Option<Drag>,
    cancelled: bool,
}

impl Editor {
    pub(in crate::desktop) fn placing_symmetry(&self) -> bool {
        self.symmetry_placement.is_some_and(|p| !p.cancelled)
    }

    pub(super) fn symmetry_placement_position(&self) -> Option<(SymmetryMode, Pos2, bool)> {
        let draft = self.symmetry_placement.filter(|d| !d.cancelled)?;
        let at = pos2(
            draft.position.x * self.session.doc.width as f32,
            draft.position.y * self.session.doc.height as f32,
        );
        Some((draft.mode, at, draft.drag.is_some()))
    }

    fn placement_idle(&self) -> bool {
        self.area_mode == 0
            && matches!(self.tool, Tool::Brush | Tool::Eraser)
            && !self.backend_contact_active()
            && !self.drawing
            && !self.input_owned
            && !self.pen_active
            && self.panning.is_none()
            && self.brush_adjust.is_none()
            && self.transform.is_none()
            && self.liquify.is_none()
            && self.area_drag.is_none()
            && self.movement_gesture.is_none()
            && self.selection_gesture.is_none()
    }

    pub(in crate::desktop) fn arm_symmetry_placement(&mut self, effect: &Value) {
        // A repeated shortcut must not steal an in-flight Down or revive a
        // cancelled drag that is still waiting for its matching Up.
        if self.symmetry_placement.is_some_and(|p| p.drag.is_some()) {
            return;
        }
        if effect["document_identity"].as_u64() != Some(self.session.doc.identity)
            || effect["revision"].as_u64() != Some(self.session.revision)
            || !self.placement_idle()
        {
            self.status = "Choose an idle Brush or Eraser to place symmetry axes.".into();
            return;
        }
        let p = &self.session.parameters;
        self.symmetry_placement = Some(SymmetryPlacement {
            document: self.session.doc.identity,
            revision: self.session.revision,
            mode: if p.symmetry.is_off() {
                SymmetryMode::Vertical
            } else {
                p.symmetry
            },
            position: pos2(p.symmetry_x, p.symmetry_y),
            drag: None,
            cancelled: false,
        });
        self.pen_hover = None;
    }

    pub(in crate::desktop) fn cancel_symmetry_placement(&mut self) -> bool {
        let Some(draft) = self.symmetry_placement.as_mut() else {
            return false;
        };
        if draft.drag.is_some() {
            // Swallow the matching Up without ending another client's contact.
            draft.cancelled = true;
        } else {
            self.symmetry_placement = None;
        }
        true
    }

    pub(super) fn prepare_symmetry_placement(&mut self, ctx: &Context) -> bool {
        let Some(draft) = self.symmetry_placement else {
            return false;
        };
        let view = &self.session.view;
        if let Some(drag) = draft.drag {
            if drag.viewport != ctx.viewport_id() || !ctx.input(|i| i.focused) {
                self.symmetry_placement = None;
                return drag.source == Source::Pen;
            }
            if drag.image != self.image_rect || drag.mirrors != [view.mirror_x, view.mirror_y] {
                self.cancel_symmetry_placement();
            }
        }
        if self.blocked
            || !self.placement_idle()
            || draft.document != self.session.doc.identity
            || draft.revision != self.session.revision
        {
            self.cancel_symmetry_placement();
        }
        draft.drag.is_some_and(|drag| drag.source == Source::Pen)
    }

    fn placement_sample(
        &mut self,
        ctx: &Context,
        source: Source,
        phase: PenPhase,
        p: Pos2,
        on_canvas: impl FnOnce(Pos2) -> bool,
    ) -> bool {
        let Some(mut draft) = self.symmetry_placement.take() else {
            return false;
        };
        if draft.cancelled && matches!(phase, PenPhase::Down) {
            return false;
        }
        if draft.drag.is_some_and(|drag| drag.source != source) {
            self.symmetry_placement = Some(draft);
            return true;
        }
        if matches!(phase, PenPhase::Cancel | PenPhase::Leave) {
            if draft.drag.is_none() {
                self.symmetry_placement = Some(draft);
            }
            return true;
        }
        let inside = p.is_finite() && on_canvas(p);
        if matches!(phase, PenPhase::Down)
            && inside
            && self.image_rect.contains(p)
            && ctx.input(|i| i.focused)
        {
            draft.drag = Some(Drag {
                source,
                viewport: ctx.viewport_id(),
                image: self.image_rect,
                mirrors: [self.session.view.mirror_x, self.session.view.mirror_y],
            });
        }
        if !draft.cancelled && inside && (draft.drag.is_some() || self.image_rect.contains(p)) {
            let at = self.document_position(p);
            let mode = draft.mode;
            if matches!(mode, SymmetryMode::Vertical | SymmetryMode::Both) {
                draft.position.x = (at.x / self.session.doc.width as f32).clamp(0., 1.);
            }
            if matches!(mode, SymmetryMode::Horizontal | SymmetryMode::Both) {
                draft.position.y = (at.y / self.session.doc.height as f32).clamp(0., 1.);
            }
        }
        if matches!(phase, PenPhase::Up) && draft.drag.is_some() {
            if inside
                && !draft.cancelled
                && self.placement_idle()
                && draft.document == self.session.doc.identity
                && draft.revision == self.session.revision
            {
                let (x, y) = (draft.position.x, draft.position.y);
                let params = &self.session.parameters;
                if draft.mode != params.symmetry || x != params.symmetry_x || y != params.symmetry_y
                {
                    self.core_at_revision(
                        "brush.set",
                        json!({
                            "symmetry":draft.mode, "symmetry_x":x, "symmetry_y":y
                        }),
                        Some(draft.revision),
                    );
                }
            }
            ctx.request_repaint();
            return true;
        }
        self.symmetry_placement = Some(draft);
        true
    }

    pub(super) fn symmetry_pen_packet(
        &mut self,
        ctx: &Context,
        phase: PenPhase,
        p: Pos2,
        on_canvas: impl FnOnce(Pos2) -> bool,
    ) -> bool {
        if self.symmetry_placement.is_none() {
            return false;
        }
        self.placement_sample(ctx, Source::Pen, phase, p, on_canvas)
    }

    pub(super) fn symmetry_mouse_event(
        &mut self,
        ctx: &Context,
        event: &Event,
        on_canvas: impl FnOnce(Pos2) -> bool,
    ) -> bool {
        if self.symmetry_placement.is_none() {
            return false;
        }
        let (phase, p) = match *event {
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                ..
            } => (
                if pressed {
                    PenPhase::Down
                } else {
                    PenPhase::Up
                },
                pos,
            ),
            Event::PointerMoved(pos) => (PenPhase::Move, pos),
            Event::PointerButton {
                button: PointerButton::Secondary,
                pressed: true,
                ..
            } => return self.cancel_symmetry_placement(),
            Event::WindowFocused(false) | Event::PointerGone => (PenPhase::Cancel, Pos2::ZERO),
            Event::PointerButton { .. } | Event::MouseWheel { .. } => return true,
            _ => return false,
        };
        self.placement_sample(ctx, Source::Mouse, phase, p, on_canvas)
    }
}
