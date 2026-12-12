//! Draft-local operations share the artist's configured shortcuts.
use super::*;
use crate::application::Session;

impl Draft {
    pub(super) fn editable(&self, session: &Session) -> bool {
        source_matches(self, session)
            && self.targets.is_none()
            && self.error.is_empty()
            && !self.native.is_released()
            && !self.native.history_pending()
    }

    pub(super) fn request_history(
        &mut self,
        session: &Session,
        direction: Direction,
        ctx: &Context,
    ) {
        if self.previous.is_some() || !self.editable(session) || !self.native.can_step(direction) {
            return;
        }
        if let Err(error) = self.native.start_history_step(session, direction) {
            self.preview_error = error;
        }
        ctx.request_repaint();
    }

    pub(super) fn poll_history(&mut self, session: &Session, ctx: &Context) {
        if !self.native.history_pending() {
            return;
        }
        match self.native.poll_history(session) {
            Ok(false) => ctx.request_repaint_after(Duration::from_millis(8)),
            Ok(true) => {
                self.interrupted = false;
                self.preview_error.clear();
                self.apply_error.clear();
                self.dirty = true;
                self.last_preview = Instant::now() - Duration::from_secs(1);
                // Detached canvases may have drawn before the menu this frame.
                ctx.request_repaint();
            }
            Err(error) => {
                self.preview_error = error;
                self.dirty = false;
                self.texture = None;
                self.display = DisplayCache::default();
            }
        }
    }

    fn change_radius(&mut self, increase: bool) {
        // Use the ordinary brush increments up to 200 px, followed by
        // coarser steps for the largest correction radii.
        let large = [
            200., 250., 300., 400., 500., 600., 800., 1000., 1250., 1500., 1750., 2048.,
        ];
        let value = if increase && self.radius >= 200. {
            large
                .into_iter()
                .find(|&r| r > self.radius)
                .unwrap_or(2048.)
        } else if !increase && self.radius > 200. {
            large
                .into_iter()
                .rev()
                .find(|&r| r < self.radius)
                .unwrap_or(200.)
        } else {
            crate::ui::shortcuts::brush_diameter(self.radius * 2., increase) / 2.
        };
        self.radius = value.clamp(self.native.request.spacing as f32, 2048.);
    }
}

impl Editor {
    pub(in crate::desktop) fn liquify_shortcut(action: Action) -> bool {
        matches!(
            action,
            Action::Undo
                | Action::Cancel
                | Action::Redo
                | Action::UiCommand(5 | 6)
                | Action::LargerBrush
                | Action::SmallerBrush
        )
    }
    pub(in crate::desktop) fn run_liquify_shortcut(&mut self, action: Action, ctx: &Context) {
        if action == Action::Cancel {
            if let Some(d) = &mut self.liquify {
                if d.targets.take().is_none() {
                    self.liquify = None;
                    self.pen_hover = None;
                }
                ctx.request_repaint();
            }
            return;
        }
        if self.backend_contact_active() {
            return;
        }
        let Some(d) = self.liquify.as_mut() else {
            return;
        };
        if !d.editable(&self.session) || d.previous.is_some() {
            return;
        }
        match action {
            Action::Undo | Action::UiCommand(5) => {
                d.request_history(&self.session, Direction::Undo, ctx)
            }
            Action::Redo | Action::UiCommand(6) => {
                d.request_history(&self.session, Direction::Redo, ctx)
            }
            Action::LargerBrush | Action::SmallerBrush => {
                d.change_radius(action == Action::LargerBrush);
                ctx.request_repaint();
            }
            _ => {}
        }
    }

    pub(super) fn liquify_history_buttons(
        &self,
        ui: &mut Ui,
        d: &Draft,
        idle: bool,
    ) -> Option<Direction> {
        let a = &self.settings.ui;
        let mut clicked = None;
        for (direction, id, label) in [
            (Direction::Undo, 5, "Undo Liquify Stroke"),
            (Direction::Redo, 6, "Redo Liquify Stroke"),
        ] {
            let enabled = idle && d.error.is_empty() && d.native.can_step(direction);
            let button = ui
                .add_enabled(
                    enabled,
                    Button::new(tr(theme::icon(theme::action_icon(id), a.icon_size)))
                        .min_size(vec2(a.control_height + 4., a.control_height)),
                )
                .on_hover_ui(|ui| {
                    ui.label(tr(label));
                    theme::keycaps(ui, &self.label(id));
                })
                .on_disabled_hover_text(tr(label));
            #[cfg(test)]
            ui.ctx().data_mut(|data| {
                data.insert_temp(
                    Id::new(if id == 5 {
                        "liquify-undo"
                    } else {
                        "liquify-redo"
                    }),
                    button.rect,
                )
            });
            if button.clicked() {
                clicked = Some(direction);
            }
        }
        clicked
    }
}
